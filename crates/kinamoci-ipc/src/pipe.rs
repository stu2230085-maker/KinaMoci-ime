//! パイプの名前。ユーザーの SID を入れて、別のユーザーのサーバーと混ざらないようにする。

/// 管理用パイプの名前(`\\.\pipe\kinamoci-<SID>-control`)。
pub fn control_pipe_path_for(sid: &str) -> String {
    format!(r"\\.\pipe\kinamoci-{sid}-control")
}

/// IME 用パイプの名前(`\\.\pipe\kinamoci-<SID>-ime`)。中身は、あとの PR で決める。
pub fn ime_pipe_path_for(sid: &str) -> String {
    format!(r"\\.\pipe\kinamoci-{sid}-ime")
}

/// ログインしているユーザーの SID(`S-1-5-21-…` の形)。
#[cfg(windows)]
pub fn current_user_sid() -> std::io::Result<String> {
    use windows::Win32::Foundation::{HANDLE, HLOCAL, LocalFree};
    use windows::Win32::Security::Authorization::ConvertSidToStringSidW;
    use windows::Win32::Security::{GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser};
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    use windows::core::PWSTR;

    let to_io = |e: windows::core::Error| std::io::Error::from_raw_os_error(e.code().0 & 0xFFFF);
    let mut token = HANDLE::default();
    // SAFETY: 自分のプロセスのハンドル(疑似ハンドル)と、有効な書き込み先を渡す
    unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) }.map_err(to_io)?;

    // まず、必要な長さを求める(失敗するのが正常)
    let mut needed = 0u32;
    // SAFETY: `token` は開いたトークン。長さだけを求める呼び出し(バッファは渡さない)
    let _ = unsafe { GetTokenInformation(token, TokenUser, None, 0, &mut needed) };
    let mut buffer = vec![0u8; needed as usize];
    // SAFETY: `buffer` は `needed` バイトの有効な書き込み先
    let result = unsafe {
        GetTokenInformation(
            token,
            TokenUser,
            Some(buffer.as_mut_ptr().cast()),
            needed,
            &mut needed,
        )
    };
    // SAFETY: `token` は、上で開いたハンドル
    let _ = unsafe { windows::Win32::Foundation::CloseHandle(token) };
    result.map_err(to_io)?;

    // SAFETY: `GetTokenInformation` が、`TOKEN_USER` を `buffer` の先頭に書いた
    let user = unsafe { &*buffer.as_ptr().cast::<TOKEN_USER>() };
    let mut text = PWSTR::null();
    // SAFETY: `user.User.Sid` は、`buffer` の中の有効な SID。`text` は有効な書き込み先
    unsafe { ConvertSidToStringSidW(user.User.Sid, &mut text) }.map_err(to_io)?;
    // SAFETY: `ConvertSidToStringSidW` が、0 で終わる文字列を `text` に確保した
    let sid = unsafe { text.to_string() }
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e));
    // SAFETY: `text` は、`ConvertSidToStringSidW` が `LocalAlloc` で確保したもの
    let _ = unsafe { LocalFree(Some(HLOCAL(text.0.cast()))) };
    sid
}

/// このユーザーの、管理用パイプの名前。
#[cfg(windows)]
pub fn control_pipe_path() -> std::io::Result<String> {
    current_user_sid().map(|sid| control_pipe_path_for(&sid))
}

/// このユーザーの、IME 用パイプの名前。
#[cfg(windows)]
pub fn ime_pipe_path() -> std::io::Result<String> {
    current_user_sid().map(|sid| ime_pipe_path_for(&sid))
}

/// Unix での実行時ディレクトリ(`$XDG_RUNTIME_DIR/kinamoci`、なければ `/tmp/kinamoci-<uid>`)。
///
/// macOS では `std::env::temp_dir()` が `$TMPDIR` (`/var/folders/...`) を返し、
/// InputMethodKit・ターミナル間で異なる場合や Unix ソケットのパス長上限(104 バイト)に近づくため、
/// 常に `/tmp/kinamoci-<uid>` を使う。
#[cfg(unix)]
pub fn runtime_dir() -> std::path::PathBuf {
    if let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR").filter(|v| !v.is_empty()) {
        return std::path::PathBuf::from(dir).join("kinamoci");
    }
    let suffix = current_user_tag();
    #[cfg(target_os = "macos")]
    {
        std::path::PathBuf::from("/tmp").join(format!("kinamoci-{suffix}"))
    }
    #[cfg(not(target_os = "macos"))]
    {
        std::env::temp_dir().join(format!("kinamoci-{suffix}"))
    }
}

#[cfg(unix)]
fn current_user_tag() -> String {
    use std::os::unix::fs::MetadataExt;
    // Linux では /proc/self の所有者 UID が自分の実効 UID に一致する(外部クレート・unsafe 不要)
    if let Ok(meta) = std::fs::metadata("/proc/self") {
        return meta.uid().to_string();
    }
    // macOS 等(/proc がない環境)では $HOME の所有者 UID を使う(ユーザー名を含めず、geteuid() と一致させる)
    if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty())
        && let Ok(meta) = std::fs::metadata(home)
    {
        return meta.uid().to_string();
    }
    std::env::var("USER")
        .ok()
        .filter(|u| {
            !u.is_empty()
                && u.chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        })
        .unwrap_or_else(|| "user".to_string())
}

/// このユーザーの、管理用ソケットのパス(Unix)。
#[cfg(unix)]
pub fn control_pipe_path() -> std::io::Result<String> {
    Ok(runtime_dir()
        .join("control.sock")
        .to_string_lossy()
        .into_owned())
}

/// このユーザーの、IME 用ソケットのパス(Unix)。
#[cfg(unix)]
pub fn ime_pipe_path() -> std::io::Result<String> {
    Ok(runtime_dir()
        .join("ime.sock")
        .to_string_lossy()
        .into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pipe_names_include_the_sid() {
        assert_eq!(
            control_pipe_path_for("S-1-5-21-1-2-3-1001"),
            r"\\.\pipe\kinamoci-S-1-5-21-1-2-3-1001-control"
        );
        assert_eq!(
            ime_pipe_path_for("S-1-5-21-1-2-3-1001"),
            r"\\.\pipe\kinamoci-S-1-5-21-1-2-3-1001-ime"
        );
    }

    #[cfg(windows)]
    #[test]
    fn current_user_sid_looks_like_a_sid() {
        let sid = current_user_sid().unwrap();
        assert!(sid.starts_with("S-1-"), "{sid}");
        assert!(control_pipe_path().unwrap().contains(&sid));
    }

    #[cfg(unix)]
    #[test]
    fn unix_socket_paths_end_with_expected_filenames() {
        let control = control_pipe_path().unwrap();
        let ime = ime_pipe_path().unwrap();
        assert!(control.ends_with("/control.sock"), "{control}");
        assert!(ime.ends_with("/ime.sock"), "{ime}");
        assert_ne!(control, ime);
    }
}
