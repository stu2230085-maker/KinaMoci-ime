//! kinamoci-server: KinaMoci のサーバー(別プロセス)。
//!
//! 使い方(普段は、DLL がバックグラウンドで起動する。手で動かすときの例):
//! ```text
//! cargo run -p kinamoci-server -- --data-dir build     # リポジトリの build/ の辞書で動かす(標準の設定ファイルとパイプ名)
//! cargo run -p kinamoci-server -- --data-dir build --settings C:\x\settings.json --pipe \\.\pipe\kinamoci-test-control --ime-pipe \\.\pipe\kinamoci-test-ime
//! ```
//! 辞書(`base-mozc.kmdic`・`sudachi.kmdic`)と連接表(`mozc.kmcon`)は、`--data-dir` で指定する。指定しなければ、実行ファイルの隣の
//! `..\data\`、なければ `data\` を使う。読み込みは別のスレッドで行い、その間も、管理用パイプには答える(`engine` が `loading`)。
//! 起動したら、まず、名前付きミューテックスで「ユーザーごとに 1 つだけ」に絞る(取れなければ、何もせずに終了する)。
//! 状態を見る・止めるのは、`kinamoci-ctl status` / `kinamoci-ctl stop`(コンソール用の別の実行ファイル)。
//! ログは `%LOCALAPPDATA%\KinaMoci\log\server.log`。
//! リリースビルドは、コンソールの窓を出さない(デバッグビルドは、出す)。

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(any(windows, unix))]
fn default_data_dir() -> std::path::PathBuf {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(std::path::Path::to_path_buf))
        .unwrap_or_default();
    let mut candidates = vec![exe_dir.join("..").join("data"), exe_dir.join("data")];
    #[cfg(target_os = "macos")]
    {
        // .app バンドル内(Contents/MacOS/kinamoci-server -> Contents/Resources/data)
        candidates.insert(0, exe_dir.join("..").join("Resources").join("data"));
    }
    #[cfg(unix)]
    {
        candidates.push(
            exe_dir
                .join("..")
                .join("share")
                .join("kinamoci")
                .join("data"),
        );
        if let Some(user_data) = kinamoci_ipc::settings::data_dir() {
            candidates.push(user_data.join("data"));
        }
        candidates.push(std::path::PathBuf::from("/usr/local/share/kinamoci/data"));
        candidates.push(std::path::PathBuf::from("/usr/share/kinamoci/data"));
    }
    for dir in &candidates {
        if dir.is_dir() {
            return dir.clone();
        }
    }
    exe_dir.join("data")
}

#[cfg(any(windows, unix))]
fn main() {
    use std::sync::Arc;
    use std::time::Duration;

    use kinamoci_server::log;
    use kinamoci_server::pipe::{PipeError, run, run_ime, wake_pipes};
    use kinamoci_server::single::{self, Acquire};
    use kinamoci_server::state::ServerState;

    let args: Vec<String> = std::env::args().skip(1).collect();
    let value_of = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };

    log::init(log::default_path());
    // 落ちたら、場所だけを記録する(中身には、打った文字が入ることがあるので、書かない)。
    // 接続ごとのスレッドが落ちると、DLL からは「応答の前に、接続が閉じられました」としか見えない
    std::panic::set_hook(Box::new(|info| {
        let at = info
            .location()
            .map(|l| format!("{}:{}", l.file(), l.line()))
            .unwrap_or_default();
        log::write(&format!("panicked at {at}"));
    }));
    let version = env!("CARGO_PKG_VERSION");
    let settings_path = value_of("--settings")
        .map(std::path::PathBuf::from)
        .or_else(kinamoci_ipc::settings::default_path);
    let pipe_path = match value_of("--pipe") {
        Some(path) => path,
        None => match kinamoci_ipc::pipe::control_pipe_path() {
            Ok(path) => path,
            Err(e) => {
                log!("cannot determine the pipe name: {e}");
                eprintln!("パイプの名前を決められません: {e}");
                std::process::exit(1);
            }
        },
    };
    let ime_pipe_path = match value_of("--ime-pipe") {
        Some(path) => path,
        None => match kinamoci_ipc::pipe::ime_pipe_path() {
            Ok(path) => path,
            Err(e) => {
                log!("cannot determine the IME pipe name: {e}");
                eprintln!("IME 用パイプの名前を決められません: {e}");
                std::process::exit(1);
            }
        },
    };
    // ユーザーごとに 1 つだけ: **辞書もパイプも触る前に**、排他ロックで絞る。
    // 2 つが同時に起動したとき、片方が管理用を、もう片方が IME 用を取って、両方とも終了するのを防ぐ。
    // 取れなかった側は、何もせずに終了する。この値は、終了するまで持っておく(`_single`)
    let _single = match single::acquire(&single::mutex_name_for(&pipe_path)) {
        Ok(Acquire::Acquired(guard)) => Some(guard),
        Ok(Acquire::AlreadyRunning) => {
            log!("another server is already running; exiting");
            eprintln!("サーバーは、すでに動いています");
            return;
        }
        Err(e) => {
            // ロックを作れなくても、止まらない(待ち受け側が 2 つ目を断る)
            log!("cannot create the single-instance lock: {e}; continuing without it");
            None
        }
    };
    let data_dir = value_of("--data-dir")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(default_data_dir);
    log!(
        "starting: version={version} pid={} pipe={pipe_path} ime-pipe={ime_pipe_path} settings={settings_path:?} data={}",
        std::process::id(),
        data_dir.display()
    );

    let state = Arc::new(ServerState::new(version, settings_path));
    state.start_engine_loading(data_dir);
    if let Some(path) = value_of("--user-dictionary")
        .map(std::path::PathBuf::from)
        .or_else(kinamoci_server::userdict_store::default_path)
    {
        state.load_user_dictionary(path);
    }
    if let Some(path) = value_of("--learning")
        .map(std::path::PathBuf::from)
        .or_else(kinamoci_server::learning_store::default_path)
    {
        state.load_learning(path);
        state.start_learning_saver();
    }
    if let Some(path) = value_of("--typo-log")
        .map(std::path::PathBuf::from)
        .or_else(kinamoci_server::typo_store::default_path)
    {
        state.set_typo_log_path(path);
    }
    for warning in &state.status().settings.warnings {
        log!("settings: {} {}", warning.key, warning.message);
    }

    // 保険: 設定ファイルの更新時刻を 1 秒ごとに見て、変わっていたら読み直す(本筋は、設定画面からの ReloadSettings)
    let watcher_state = Arc::clone(&state);
    std::thread::spawn(move || {
        while !watcher_state.shutdown_requested() {
            std::thread::sleep(Duration::from_secs(1));
            if watcher_state.poll_file_change() {
                log!("settings file changed on disk; reloaded");
            }
        }
    });

    // IME 用パイプ/ソケットは、別のスレッドで待ち受ける。止まったら(失敗したら)、サーバー全体を止める
    let ime_state = Arc::clone(&state);
    std::thread::spawn(move || {
        if let Err(e) = run_ime(&ime_pipe_path, Arc::clone(&ime_state)) {
            log!("IME pipe server failed: {e}");
            ime_state.request_shutdown();
            // 管理用パイプ/ソケットの待ち受けを起こして、終了させる
            wake_pipes(&ime_state.pipe_paths());
        }
    });

    let result = run(&pipe_path, Arc::clone(&state));
    // 止まるときに、まだ書いていない学習を書く
    if state.save_learning() {
        log!("learning saved at shutdown");
    }
    match result {
        Ok(()) => log!("stopped"),
        Err(PipeError::AlreadyRunning) => {
            log!("another server is already running; exiting");
            eprintln!("サーバーは、すでに動いています");
        }
        Err(e) => {
            log!("pipe server failed: {e}");
            eprintln!("失敗しました: {e}");
            std::process::exit(1);
        }
    }
}

#[cfg(not(any(windows, unix)))]
fn main() {
    eprintln!("kinamoci-server は、この OS にまだ対応していません");
    std::process::exit(1);
}
