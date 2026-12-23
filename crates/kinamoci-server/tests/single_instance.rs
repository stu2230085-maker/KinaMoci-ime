//! 本物のサーバー(`kinamoci-server`)と `kinamoci-ctl` を、プロセスとして動かす通しの確認。
//!
//! - 同時に何個も起動しても、1 つだけが残る(2 つが、管理用と IME 用のパイプを分け合って、両方とも終了する、ということが起きない)
//! - `kinamoci-ctl status` / `stop` の出力と終了コード
//!
//! パイプ/ソケットの名前と、ログ・設定の置き場所は、テストごとに別(本物のサーバーや、この PC の設定・ログには、触らない)。

#![cfg(any(windows, unix))]

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

struct Env {
    root: PathBuf,
    control: String,
    ime: String,
}

impl Env {
    fn new(name: &str) -> Env {
        let id = std::process::id();
        let root = std::env::temp_dir().join(format!("kinamoci-single-{id}-{name}"));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("data")).unwrap();
        #[cfg(windows)]
        let (control, ime) = (
            format!(r"\\.\pipe\kinamoci-test-{id}-{name}-control"),
            format!(r"\\.\pipe\kinamoci-test-{id}-{name}-ime"),
        );
        #[cfg(unix)]
        let (control, ime) = (
            root.join("run")
                .join("control.sock")
                .to_string_lossy()
                .into_owned(),
            root.join("run")
                .join("ime.sock")
                .to_string_lossy()
                .into_owned(),
        );
        Env { root, control, ime }
    }

    fn server(&self) -> Child {
        Command::new(env!("CARGO_BIN_EXE_kinamoci-server"))
            .arg("--pipe")
            .arg(&self.control)
            .arg("--ime-pipe")
            .arg(&self.ime)
            .arg("--data-dir")
            .arg(self.root.join("data"))
            .arg("--settings")
            .arg(self.root.join("settings.json"))
            .env("LOCALAPPDATA", &self.root)
            .env("APPDATA", &self.root)
            .env("XDG_CONFIG_HOME", &self.root)
            .env("XDG_DATA_HOME", &self.root)
            .env("XDG_STATE_HOME", &self.root)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("kinamoci-server を起動できません")
    }

    fn ctl(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_kinamoci-ctl"))
            .args(args)
            .arg("--pipe")
            .arg(&self.control)
            .output()
            .expect("kinamoci-ctl を起動できません")
    }

    fn text(output: &Output) -> String {
        String::from_utf8_lossy(&output.stdout).trim().to_string()
    }
}

impl Drop for Env {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// `condition` が true になるまで待つ。
fn wait_until(limit: Duration, mut condition: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + limit;
    while Instant::now() < deadline {
        if condition() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    condition()
}

fn alive(children: &mut [Child]) -> usize {
    let mut count = 0;
    for child in children.iter_mut() {
        if matches!(child.try_wait(), Ok(None)) {
            count += 1;
        }
    }
    count
}

fn kill_all(children: &mut [Child]) {
    for child in children {
        let _ = child.kill();
        let _ = child.wait();
    }
}

#[test]
fn many_servers_started_at_once_leave_exactly_one() {
    // タイミングに依存するので、何回かくり返す
    for round in 0..3 {
        let env = Env::new(&format!("many{round}"));
        let mut children: Vec<Child> = (0..8).map(|_| env.server()).collect();

        // 1 つが、つなげるようになる
        assert!(
            wait_until(Duration::from_secs(20), || env
                .ctl(&["status"])
                .status
                .code()
                == Some(0)),
            "round {round}: 動いているサーバーが、つながらない"
        );
        // 残りは、すべて終了する(両方のパイプを、分け合って、全部が終わってしまうことがない)
        assert!(
            wait_until(Duration::from_secs(10), || alive(&mut children) == 1),
            "round {round}: 動いているサーバーは、1 つのはず(いま {})",
            alive(&mut children)
        );
        // 少し待っても、増えも減りもしない
        std::thread::sleep(Duration::from_millis(500));
        assert_eq!(alive(&mut children), 1, "round {round}");
        assert_eq!(env.ctl(&["status"]).status.code(), Some(0), "round {round}");

        let stop = env.ctl(&["stop"]);
        assert_eq!(stop.status.code(), Some(0), "round {round}");
        assert_eq!(Env::text(&stop), "stopped");
        assert!(
            wait_until(Duration::from_secs(5), || alive(&mut children) == 0),
            "round {round}: stop のあと、プロセスが残っている"
        );
        kill_all(&mut children);
    }
}

#[test]
fn a_second_server_exits_by_itself_and_the_first_keeps_working() {
    let env = Env::new("second");
    let mut first = env.server();
    assert!(wait_until(Duration::from_secs(20), || env
        .ctl(&["status"])
        .status
        .code()
        == Some(0)));

    let mut second = env.server();
    assert!(
        wait_until(Duration::from_secs(10), || matches!(
            second.try_wait(),
            Ok(Some(_))
        )),
        "2 つ目は、自分で終了するはず"
    );
    assert!(matches!(first.try_wait(), Ok(None)), "1 つ目は、動いたまま");
    assert_eq!(env.ctl(&["status"]).status.code(), Some(0));

    assert_eq!(env.ctl(&["stop"]).status.code(), Some(0));
    assert!(wait_until(Duration::from_secs(5), || matches!(
        first.try_wait(),
        Ok(Some(_))
    )));
    // 止まったあとは、また、起動できる
    let mut again = env.server();
    assert!(wait_until(Duration::from_secs(20), || env
        .ctl(&["status"])
        .status
        .code()
        == Some(0)));
    assert!(matches!(again.try_wait(), Ok(None)));
    assert_eq!(env.ctl(&["stop"]).status.code(), Some(0));
    assert!(wait_until(Duration::from_secs(5), || matches!(
        again.try_wait(),
        Ok(Some(_))
    )));
}

#[test]
fn ctl_reports_a_missing_server_and_prints_plain_ascii() {
    let env = Env::new("missing");
    let status = env.ctl(&["status"]);
    assert_eq!(status.status.code(), Some(3));
    assert_eq!(Env::text(&status), "not running");
    let json = env.ctl(&["status", "--json"]);
    assert_eq!(json.status.code(), Some(3));
    assert_eq!(Env::text(&json), r#"{"state":"not_running"}"#);
    // 動いていなければ、stop は、成功(もともと止まっている)
    let stop = env.ctl(&["stop"]);
    assert_eq!(stop.status.code(), Some(0));
    assert_eq!(Env::text(&stop), "not running");
    // 使い方の間違い
    assert_eq!(env.ctl(&[]).status.code(), Some(2));
    assert_eq!(env.ctl(&["bogus"]).status.code(), Some(2));
}

#[test]
fn ctl_status_output_has_no_user_data() {
    let env = Env::new("output");
    let mut server = env.server();
    assert!(wait_until(Duration::from_secs(20), || env
        .ctl(&["status"])
        .status
        .code()
        == Some(0)));

    let line = Env::text(&env.ctl(&["status"]));
    assert!(line.starts_with("running version="), "{line}");
    assert!(line.contains(" engine="), "{line}");
    assert!(line.contains(" uptime_secs="), "{line}");
    assert!(line.is_ascii(), "{line}");
    // 設定のパス(ユーザー名を含みうる)を、出さない
    assert!(!line.contains(&*env.root.to_string_lossy()), "{line}");

    let json: serde_json::Value =
        serde_json::from_str(&Env::text(&env.ctl(&["status", "--json"]))).unwrap();
    assert_eq!(json["state"], "running");
    assert!(json["server_version"].is_string());
    assert!(json["uptime_secs"].is_u64());
    assert!(json.get("settings").is_none());
    assert!(!json.to_string().contains(&*env.root.to_string_lossy()));

    assert_eq!(env.ctl(&["stop"]).status.code(), Some(0));
    assert!(wait_until(Duration::from_secs(5), || matches!(
        server.try_wait(),
        Ok(Some(_))
    )));
}

#[test]
fn stop_gives_up_when_the_server_does_not_answer() {
    // パイプ/ソケットはあるが、何も答えない(固まったサーバーの代わり)。stop は、時間切れで失敗を返す
    let env = Env::new("stuck");
    #[cfg(windows)]
    let _guard = {
        use std::os::windows::io::FromRawHandle;
        use windows::Win32::Storage::FileSystem::PIPE_ACCESS_DUPLEX;
        use windows::Win32::System::Pipes::{
            CreateNamedPipeW, PIPE_READMODE_BYTE, PIPE_TYPE_BYTE, PIPE_WAIT,
        };
        use windows::core::PCWSTR;

        let wide: Vec<u16> = env.control.encode_utf16().chain(Some(0)).collect();
        // SAFETY: `wide` は 0 で終わる文字列。属性は、既定
        let handle = unsafe {
            CreateNamedPipeW(
                PCWSTR(wide.as_ptr()),
                PIPE_ACCESS_DUPLEX,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
                4,
                4096,
                4096,
                0,
                None,
            )
        };
        // SAFETY: いま作った、有効なハンドル。`File` が、持ち主になる(閉じるのも)
        unsafe { std::fs::File::from_raw_handle(handle.0) }
    };
    #[cfg(unix)]
    let _guard = {
        kinamoci_ipc::pipe::ensure_private_dir(&env.root.join("run")).unwrap();
        std::os::unix::net::UnixListener::bind(&env.control).unwrap()
    };

    let started = Instant::now();
    let output = env.ctl(&["stop", "--wait-ms", "500"]);
    assert_eq!(output.status.code(), Some(1));
    let message = String::from_utf8_lossy(&output.stderr);
    assert!(message.contains("does not answer"), "{message}");
    // 固まっていても、ずっとは待たない
    assert!(started.elapsed() < Duration::from_secs(15));
    let _ = Path::new(&env.root);
}

#[cfg(unix)]
#[test]
fn sigterm_stops_server_cleanly_and_saves_learning() {
    use kinamoci_dict::{ConnectionBuilder, DictionaryBuilder, Entry};
    use kinamoci_ipc::ime::{ImeClient, Key, Modifiers};

    let env = Env::new("sigterm");
    let conn_bytes =
        ConnectionBuilder::from_text(include_str!("../../../data/testdict/mini-connection.tsv"))
            .unwrap()
            .build()
            .unwrap();
    let conn = kinamoci_dict::Connection::from_bytes(conn_bytes.clone()).unwrap();
    let mut dict = DictionaryBuilder::new(conn.pos_system_id());
    for line in include_str!("../../../data/testdict/mini.tsv").lines() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let f: Vec<&str> = line.split('\t').collect();
        dict.add(
            f[0],
            Entry::new(
                f[4],
                f[1].parse().unwrap(),
                f[2].parse().unwrap(),
                f[3].parse().unwrap(),
            ),
        )
        .unwrap();
    }
    std::fs::write(env.root.join("data/mozc.kmcon"), conn_bytes).unwrap();
    std::fs::write(env.root.join("data/base-mozc.kmdic"), dict.build().unwrap()).unwrap();

    let learning_path = env.root.join("learning.tsv");
    let mut server = Command::new(env!("CARGO_BIN_EXE_kinamoci-server"))
        .arg("--pipe")
        .arg(&env.control)
        .arg("--ime-pipe")
        .arg(&env.ime)
        .arg("--data-dir")
        .arg(env.root.join("data"))
        .arg("--settings")
        .arg(env.root.join("settings.json"))
        .arg("--learning")
        .arg(&learning_path)
        .env("XDG_CONFIG_HOME", &env.root)
        .env("XDG_DATA_HOME", &env.root)
        .env("XDG_STATE_HOME", &env.root)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("kinamoci-server を起動できません");

    assert!(wait_until(Duration::from_secs(20), || {
        let out = env.ctl(&["status"]);
        out.status.code() == Some(0) && Env::text(&out).contains("engine=running")
    }));

    let mut ime = ImeClient::connect_to(&env.ime, Duration::from_secs(2)).unwrap();
    ime.hello("sigterm-test", "0", None).unwrap();
    let session = ime.create_session().unwrap();
    for ch in "kyouha".chars() {
        ime.send_key(session, Key::Char { ch }, Modifiers::default())
            .unwrap();
    }
    ime.send_key(session, Key::Space, Modifiers::default())
        .unwrap();
    ime.send_key(session, Key::Enter, Modifiers::default())
        .unwrap();
    drop(ime);

    // SAFETY: テスト自身が起動した子プロセスに SIGTERM を送る
    let rc = unsafe { libc::kill(server.id() as libc::pid_t, libc::SIGTERM) };
    assert_eq!(rc, 0);

    assert!(
        wait_until(Duration::from_secs(5), || matches!(
            server.try_wait(),
            Ok(Some(_))
        )),
        "SIGTERM でサーバーが終了しません"
    );
    let status = server.wait().unwrap();
    assert_eq!(status.code(), Some(0));
    assert!(!Path::new(&env.control).exists());
    assert!(!Path::new(&env.ime).exists());
    let saved = std::fs::read_to_string(&learning_path).expect("学習ファイルが保存されるはず");
    assert!(saved.contains("今日は"), "{saved}");
}

#[cfg(unix)]
#[test]
fn ime_pipe_failure_causes_nonzero_exit_code() {
    use std::os::unix::fs::PermissionsExt;

    let env = Env::new("ime-fail");
    let bad_dir = env.root.join("bad-ime");
    std::fs::create_dir_all(&bad_dir).unwrap();
    std::fs::set_permissions(&bad_dir, std::fs::Permissions::from_mode(0o755)).unwrap();

    let mut server = Command::new(env!("CARGO_BIN_EXE_kinamoci-server"))
        .arg("--pipe")
        .arg(&env.control)
        .arg("--ime-pipe")
        .arg(bad_dir.join("ime.sock"))
        .arg("--data-dir")
        .arg(env.root.join("data"))
        .arg("--settings")
        .arg(env.root.join("settings.json"))
        .env("XDG_CONFIG_HOME", &env.root)
        .env("XDG_DATA_HOME", &env.root)
        .env("XDG_STATE_HOME", &env.root)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("kinamoci-server を起動できません");

    assert!(
        wait_until(Duration::from_secs(10), || matches!(
            server.try_wait(),
            Ok(Some(_))
        )),
        "run_ime の失敗後にサーバーが終了しません"
    );
    let status = server.wait().unwrap();
    assert_ne!(status.code(), Some(0));
}
