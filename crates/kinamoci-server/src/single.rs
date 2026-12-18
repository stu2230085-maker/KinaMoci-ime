//! サーバーを、ユーザーごとに 1 つだけにする。
//! Windows では名前付きミューテックス、Unix ではロックファイル(`flock`)で、起動した直後に 1 つだけを通す。
//!
//! パイプ/ソケットは 2 本(管理用・IME 用)あるので、2 つのサーバーが同時に起動すると、
//! 片方が管理用を、もう片方が IME 用を取って、**両方とも**終了しうる。
//! そこで、**辞書も、パイプ/ソケットも、触る前に**、ここで 1 つに絞る。取れなかった側は、何もせずに終了する。

/// [`acquire`] の結果。
#[derive(Debug)]
pub enum Acquire {
    /// 最初の 1 つになった。この値を、サーバーが終わるまで持っておくこと
    Acquired(SingleInstance),
    /// すでに、ほかのサーバーが動いている。何もせずに終了すること
    AlreadyRunning,
}

#[cfg(windows)]
mod platform {
    use std::io;

    use windows::Win32::Foundation::{
        CloseHandle, ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, GetLastError, HANDLE,
    };
    use windows::Win32::System::Threading::{
        CreateMutexW, OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE,
    };
    use windows::core::{HRESULT, PCWSTR};

    use super::Acquire;

    /// 名前の、後ろの部分の最大の長さ(前の `Local\KinaMoci-server-` と合わせて、Windows の上限 MAX_PATH(260)に収める)。
    const MAX_NAME: usize = 200;

    /// 管理用パイプの名前(`\\.\pipe\…`)から、ミューテックスの名前を作る。
    ///
    /// 英数字と `-` 以外は、`_` に直す(`\` は、名前に使えない)。同じパイプ名からは、いつも同じ名前になる。
    pub fn mutex_name_for(control_pipe: &str) -> String {
        let clean: String = control_pipe
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        // 長すぎるときは、終わりの方(ユーザーごとに違う部分)を残す
        let tail = if clean.len() > MAX_NAME {
            &clean[clean.len() - MAX_NAME..]
        } else {
            &clean[..]
        };
        format!("Local\\KinaMoci-server-{tail}")
    }

    fn wide_z(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// 1 つだけの印。持っている間(プロセスが終わるまで)、ほかのサーバーは起動できない。
    #[derive(Debug)]
    pub struct SingleInstance {
        handle: HANDLE,
    }

    impl Drop for SingleInstance {
        fn drop(&mut self) {
            // SAFETY: `handle` は、`CreateMutexW` が返した、この値だけが持つハンドル
            let _ = unsafe { CloseHandle(self.handle) };
        }
    }

    /// 名前を取る。すでにあれば(ほかのサーバーが動いていれば)、`AlreadyRunning`。
    pub fn acquire(name: &str) -> io::Result<Acquire> {
        let wide = wide_z(name);
        // SAFETY: `wide` は 0 で終わる文字列。そのほかは、値の引数だけ
        match unsafe { CreateMutexW(None, false, PCWSTR(wide.as_ptr())) } {
            Ok(handle) => {
                // 名前がすでにあるときは、成功のまま、このエラーが残る(直後に読むこと)
                // SAFETY: 引数なしで、直前のエラーを読むだけ
                let exists = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
                if exists {
                    // SAFETY: 上で得たハンドル。この値だけが持つ
                    let _ = unsafe { CloseHandle(handle) };
                    Ok(Acquire::AlreadyRunning)
                } else {
                    Ok(Acquire::Acquired(SingleInstance { handle }))
                }
            }
            Err(e) if e.code() == HRESULT::from_win32(ERROR_ACCESS_DENIED.0) => {
                Ok(Acquire::AlreadyRunning)
            }
            Err(e) => Err(io::Error::other(e)),
        }
    }

    /// その名前のミューテックスが、いまあるか(=その名前のサーバーが、まだ動いているか)。取らずに、あるかだけを見る。
    pub fn is_running(name: &str) -> bool {
        let wide = wide_z(name);
        // SAFETY: `wide` は 0 で終わる文字列
        match unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, PCWSTR(wide.as_ptr())) } {
            Ok(handle) => {
                // SAFETY: 上で開いたハンドル
                let _ = unsafe { CloseHandle(handle) };
                true
            }
            // あるが、開けない(昇格したプロセスが作った)
            Err(e) => e.code() == HRESULT::from_win32(ERROR_ACCESS_DENIED.0),
        }
    }
}

#[cfg(unix)]
mod platform {
    use std::fs::{File, OpenOptions, TryLockError};
    use std::io;
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;

    use super::Acquire;

    /// 管理用ソケットのパスから、ロックファイルのパスを作る。
    pub fn mutex_name_for(control_pipe: &str) -> String {
        format!("{control_pipe}.lock")
    }

    /// 1 つだけの印。持っている間(プロセスが終わるまで)、ほかのサーバーは起動できない。
    #[derive(Debug)]
    pub struct SingleInstance {
        _file: File,
    }

    /// ロックファイルを取る。すでにほかのサーバーが持っていれば `AlreadyRunning`。
    pub fn acquire(name: &str) -> io::Result<Acquire> {
        let path = Path::new(name);
        if let Some(dir) = path.parent()
            && !dir.as_os_str().is_empty()
            && !dir.exists()
        {
            std::fs::create_dir_all(dir)?;
            let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700));
        }
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)?;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
        match file.try_lock() {
            Ok(()) => Ok(Acquire::Acquired(SingleInstance { _file: file })),
            Err(TryLockError::WouldBlock) => Ok(Acquire::AlreadyRunning),
            Err(TryLockError::Error(e)) => Err(e),
        }
    }

    /// そのロックファイルを、いま誰かが握っているか(=その名前のサーバーが、まだ動いているか)。
    pub fn is_running(name: &str) -> bool {
        let Ok(file) = OpenOptions::new().read(true).write(true).open(name) else {
            return false;
        };
        match file.try_lock() {
            Ok(()) => {
                let _ = file.unlock();
                false
            }
            Err(TryLockError::WouldBlock) => true,
            Err(TryLockError::Error(_)) => false,
        }
    }
}

pub use platform::{SingleInstance, acquire, is_running, mutex_name_for};

#[cfg(test)]
mod tests {
    use super::*;

    fn unique(name: &str) -> String {
        #[cfg(windows)]
        {
            mutex_name_for(&format!(
                r"\\.\pipe\kinamoci-test-{}-{name}-control",
                std::process::id()
            ))
        }
        #[cfg(unix)]
        {
            let path = std::env::temp_dir().join(format!(
                "kinamoci-single-test-{}-{name}-control.sock",
                std::process::id()
            ));
            let lock = mutex_name_for(&path.to_string_lossy());
            let _ = std::fs::remove_file(&lock);
            lock
        }
    }

    #[cfg(windows)]
    #[test]
    fn the_name_has_no_backslash_after_the_prefix_and_is_stable() {
        let a = mutex_name_for(r"\\.\pipe\kinamoci-S-1-5-21-1-2-3-1001-control");
        // `\\.\pipe\` の 4 つの `\` と `.` が、`_` になる
        assert_eq!(
            a,
            "Local\\KinaMoci-server-____pipe_kinamoci-S-1-5-21-1-2-3-1001-control"
        );
        assert!(!a["Local\\".len()..].contains('\\'));
        assert_eq!(
            a,
            mutex_name_for(r"\\.\pipe\kinamoci-S-1-5-21-1-2-3-1001-control")
        );
        // 別のパイプ名は、別の名前
        assert_ne!(
            a,
            mutex_name_for(r"\\.\pipe\kinamoci-S-1-5-21-1-2-3-1002-control")
        );
    }

    #[cfg(windows)]
    #[test]
    fn a_very_long_pipe_name_is_cut_but_keeps_its_end() {
        let long = format!(r"\\.\pipe\{}-S-1-5-21-9-control", "x".repeat(400));
        let name = mutex_name_for(&long);
        assert!(name.len() < 260);
        assert!(name.ends_with("S-1-5-21-9-control"));
    }

    #[test]
    fn only_the_first_acquire_succeeds_and_dropping_it_frees_the_name() {
        let name = unique("acquire");
        assert!(!is_running(&name));
        let first = match acquire(&name).unwrap() {
            Acquire::Acquired(guard) => guard,
            Acquire::AlreadyRunning => panic!("最初は、取れるはず"),
        };
        assert!(is_running(&name));
        assert!(matches!(acquire(&name).unwrap(), Acquire::AlreadyRunning));
        // 断られた側が、名前を消してしまわない
        assert!(is_running(&name));
        drop(first);
        assert!(!is_running(&name));
        assert!(matches!(acquire(&name).unwrap(), Acquire::Acquired(_)));
    }

    #[test]
    fn different_names_do_not_interfere() {
        let (a, b) = (unique("a"), unique("b"));
        let first = acquire(&a).unwrap();
        let second = acquire(&b).unwrap();
        assert!(matches!(first, Acquire::Acquired(_)));
        assert!(matches!(second, Acquire::Acquired(_)));
    }

    #[test]
    fn is_running_does_not_create_the_name() {
        let name = unique("peek");
        assert!(!is_running(&name));
        assert!(!is_running(&name));
        // 見ただけでは、名前ができていない(サーバーの起動を、邪魔しない)
        assert!(matches!(acquire(&name).unwrap(), Acquire::Acquired(_)));
    }
}
