//! 時間切れ付きの、パイプ/ソケットのクライアント側(Windows は名前付きパイプ、Unix は Unix ドメインソケット)。
//!
//! 読み書きが相手無応答で固まらないように、1 回ごとに時間切れを付ける(既定 3 秒)。
//! 時間切れになった接続は、途中まで読んだかもしれないので、つなぎ直すこと
//! ([`crate::client::ControlClient`] は、そのあとの呼び出しを `Disconnected` にする)。

use std::time::Duration;

/// 読み書き 1 回の、時間切れの既定値。
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(3);

#[cfg(windows)]
mod platform {
    use std::io::{self, Read, Write};
    use std::time::{Duration, Instant};

    use windows::Win32::Foundation::{
        CloseHandle, ERROR_IO_PENDING, ERROR_PIPE_BUSY, GENERIC_READ, GENERIC_WRITE, HANDLE,
        STATUS_PENDING, WAIT_OBJECT_0, WAIT_TIMEOUT,
    };
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, FILE_FLAG_OVERLAPPED, FILE_SHARE_NONE, OPEN_EXISTING, ReadFile, WriteFile,
    };
    use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
    use windows::Win32::System::Threading::{CreateEventW, ResetEvent, WaitForSingleObject};
    use windows::core::{HRESULT, PCWSTR};

    /// パイプにつながるまで(ほかの接続で、パイプが埋まっているとき)待つ、最大の時間。
    const BUSY_WAIT: Duration = Duration::from_millis(500);

    fn to_io(e: windows::core::Error) -> io::Error {
        // HRESULT の下位 16 ビットが、Win32 のエラーコード
        io::Error::from_raw_os_error(e.code().0 & 0xFFFF)
    }

    /// 時間切れ付きのパイプ。`Read` + `Write`。
    pub struct PipeStream {
        handle: HANDLE,
        /// 非同期 I/O の終わりを知らせる、イベント(手動リセット)
        event: HANDLE,
        timeout: Duration,
    }

    // SAFETY: HANDLE は、カーネルのオブジェクトを指す値で、スレッドをまたいで使ってよい。
    // このハンドルは、`&mut self` を通してしか使わないので、同時に 2 つの I/O を走らせることはない
    unsafe impl Send for PipeStream {}

    impl PipeStream {
        /// パイプに、時間切れ付きでつなぐ。サーバーがなければ `NotFound`。ほかの接続で埋まっているときは、500 ミリ秒まで待つ。
        pub fn connect_to(path: &str, timeout: Duration) -> io::Result<PipeStream> {
            let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
            let started = Instant::now();
            let handle = loop {
                // SAFETY: `wide` は 0 で終わる文字列。そのほかは、値の引数だけ
                let result = unsafe {
                    CreateFileW(
                        PCWSTR(wide.as_ptr()),
                        GENERIC_READ.0 | GENERIC_WRITE.0,
                        FILE_SHARE_NONE,
                        None,
                        OPEN_EXISTING,
                        FILE_FLAG_OVERLAPPED,
                        None,
                    )
                };
                match result {
                    Ok(handle) => break handle,
                    Err(e) => {
                        let error = to_io(e);
                        if error.raw_os_error() == Some(ERROR_PIPE_BUSY.0 as i32)
                            && started.elapsed() < BUSY_WAIT
                        {
                            std::thread::sleep(Duration::from_millis(10));
                        } else {
                            return Err(error);
                        }
                    }
                }
            };
            // SAFETY: 名前も属性もない、手動リセットのイベントを作るだけ
            let event = match unsafe { CreateEventW(None, true, false, PCWSTR::null()) } {
                Ok(event) => event,
                Err(e) => {
                    // SAFETY: `handle` は、上で開いたハンドル
                    let _ = unsafe { CloseHandle(handle) };
                    return Err(to_io(e));
                }
            };
            Ok(PipeStream {
                handle,
                event,
                timeout,
            })
        }

        /// 読み書き 1 回ごとの、時間切れ。
        pub fn set_timeout(&mut self, timeout: Duration) {
            self.timeout = timeout;
        }

        pub fn timeout(&self) -> Duration {
            self.timeout
        }

        fn new_overlapped(&self) -> io::Result<OVERLAPPED> {
            // SAFETY: `self.event` は、有効なイベントのハンドル
            unsafe { ResetEvent(self.event) }.map_err(to_io)?;
            Ok(OVERLAPPED {
                hEvent: self.event,
                ..OVERLAPPED::default()
            })
        }

        /// 始めた非同期 I/O(`started` は、その呼び出しの結果)が終わるまで、時間切れまで待つ。転送したバイト数を返す。
        /// 時間切れなら、取り消して、終わるのを待ってから(バッファを、もう使わないと確かめてから)`TimedOut` を返す。
        /// 待つこと自体が失敗したときも、同じように、取り消しが終わってから、そのエラーを返す。
        fn finish(
            &self,
            overlapped: &mut OVERLAPPED,
            started: windows::core::Result<()>,
        ) -> io::Result<usize> {
            match started {
                Ok(()) => {}
                Err(e) if e.code() == HRESULT::from_win32(ERROR_IO_PENDING.0) => {}
                Err(e) => return Err(to_io(e)),
            }
            let millis = self.timeout.as_millis().min(u128::from(u32::MAX - 1)) as u32;
            // SAFETY: `self.event` は、有効なイベントのハンドル
            let wait = unsafe { WaitForSingleObject(self.event, millis) };
            if wait != WAIT_OBJECT_0 {
                let error = if wait == WAIT_TIMEOUT {
                    io::Error::new(
                        io::ErrorKind::TimedOut,
                        "管理用パイプの応答が、時間内に返りませんでした",
                    )
                } else {
                    io::Error::last_os_error()
                };
                self.cancel(overlapped);
                // 取り消す前に終わっていたときは、成功として返す
                let mut transferred = 0u32;
                // SAFETY: `overlapped` は、終わった I/O のもの。`transferred` は有効な書き込み先
                return match unsafe {
                    GetOverlappedResult(self.handle, overlapped, &mut transferred, false)
                } {
                    Ok(()) => Ok(transferred as usize),
                    Err(_) => Err(error),
                };
            }
            let mut transferred = 0u32;
            // SAFETY: `overlapped` は、終わった I/O のもの。`transferred` は有効な書き込み先
            unsafe { GetOverlappedResult(self.handle, overlapped, &mut transferred, false) }
                .map_err(to_io)?;
            Ok(transferred as usize)
        }

        /// 走っている I/O を取り消し、終わるまで戻らない。終わる前に戻ると、Windows が、解放した `overlapped` やバッファに書く。
        fn cancel(&self, overlapped: &mut OVERLAPPED) {
            // SAFETY: `overlapped` は、いま走っている I/O のもの。`handle` は、その I/O を始めたハンドル
            let _ = unsafe { CancelIoEx(self.handle, Some(overlapped)) };
            let mut transferred = 0u32;
            // SAFETY: 同上。`transferred` は有効な書き込み先
            let _ = unsafe { GetOverlappedResult(self.handle, overlapped, &mut transferred, true) };
            // 上の待ちも、イベントを使うので、失敗することがある。終わったことを、状態の欄で確かめる(取り消しは、すぐ終わる)
            // SAFETY: `Internal` は、I/O が終わったときに、Windows が書き換える。有効な場所を、毎回読み直す
            while unsafe { std::ptr::read_volatile(&raw const overlapped.Internal) }
                == STATUS_PENDING.0 as usize
            {
                std::thread::sleep(Duration::from_millis(1));
            }
        }
    }

    impl Read for PipeStream {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if buf.is_empty() {
                return Ok(0);
            }
            let mut overlapped = self.new_overlapped()?;
            // SAFETY: `buf` と `overlapped` は、`finish` が I/O の終わり(または、取り消しの完了)を待つまで、生きている
            let started = unsafe { ReadFile(self.handle, Some(buf), None, Some(&mut overlapped)) };
            self.finish(&mut overlapped, started)
        }
    }

    impl Write for PipeStream {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            if buf.is_empty() {
                return Ok(0);
            }
            let mut overlapped = self.new_overlapped()?;
            // SAFETY: `buf` と `overlapped` は、`finish` が I/O の終わり(または、取り消しの完了)を待つまで、生きている
            let started = unsafe { WriteFile(self.handle, Some(buf), None, Some(&mut overlapped)) };
            self.finish(&mut overlapped, started)
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl Drop for PipeStream {
        fn drop(&mut self) {
            // SAFETY: 2 つとも、`connect_to` で作った、まだ閉じていないハンドル
            unsafe {
                let _ = CloseHandle(self.handle);
                let _ = CloseHandle(self.event);
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use windows::Win32::Foundation::INVALID_HANDLE_VALUE;
        use windows::Win32::Storage::FileSystem::PIPE_ACCESS_DUPLEX;
        use windows::Win32::System::Pipes::{
            CreateNamedPipeW, PIPE_READMODE_BYTE, PIPE_TYPE_BYTE, PIPE_WAIT,
        };
        use windows::Win32::System::Threading::{
            CREATE_EVENT_MANUAL_RESET, CreateEventExW, EVENT_MODIFY_STATE,
        };

        /// 待つこと自体が失敗しても、I/O が走ったまま、バッファと `OVERLAPPED` を手放さない。
        #[test]
        fn a_failed_wait_does_not_leave_the_io_running() {
            let path = format!(r"\\.\pipe\kinamoci-ipc-test-{}-wait", std::process::id());
            let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
            // SAFETY: `wide` は 0 で終わる文字列。そのほかは、値の引数だけ
            let server = unsafe {
                CreateNamedPipeW(
                    PCWSTR(wide.as_ptr()),
                    PIPE_ACCESS_DUPLEX,
                    PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
                    1,
                    4096,
                    4096,
                    0,
                    None,
                )
            };
            assert_ne!(server, INVALID_HANDLE_VALUE);
            let mut stream = PipeStream::connect_to(&path, Duration::from_millis(200)).unwrap();
            // 待つ権利(SYNCHRONIZE)のないイベントに替える。`WaitForSingleObject` は、WAIT_FAILED を返す
            // SAFETY: 名前も属性もないイベントを作り、前のイベントを閉じるだけ
            unsafe {
                let event = CreateEventExW(
                    None,
                    PCWSTR::null(),
                    CREATE_EVENT_MANUAL_RESET,
                    EVENT_MODIFY_STATE.0,
                )
                .unwrap();
                CloseHandle(std::mem::replace(&mut stream.event, event)).unwrap();
            }
            // 直っていないときに、走ったままの I/O が、解放した場所に書かないように、わざと解放しない
            let buffer: &'static mut [u8] = Box::leak(Box::new([0u8; 16]));
            let overlapped = Box::leak(Box::new(stream.new_overlapped().unwrap()));
            // SAFETY: どちらも解放されない。相手は何も書かないので、読み取りは終わらない
            let started =
                unsafe { ReadFile(stream.handle, Some(buffer), None, Some(&mut *overlapped)) };
            let result = stream.finish(overlapped, started);
            assert!(result.is_err(), "{result:?}");
            assert_ne!(
                overlapped.Internal, STATUS_PENDING.0 as usize,
                "読み取りが、まだ走っている"
            );
            // SAFETY: 上で作った、まだ閉じていないハンドル
            unsafe { CloseHandle(server) }.unwrap();
        }
    }
}

#[cfg(unix)]
mod platform {
    use std::io::{self, Read, Write};
    use std::os::unix::net::UnixStream;
    use std::time::Duration;

    pub struct PipeStream {
        stream: UnixStream,
        timeout: Duration,
    }

    impl PipeStream {
        pub fn connect_to(path: &str, timeout: Duration) -> io::Result<PipeStream> {
            let stream = UnixStream::connect(path)?;
            stream.set_read_timeout(Some(timeout))?;
            stream.set_write_timeout(Some(timeout))?;
            Ok(PipeStream { stream, timeout })
        }

        pub fn set_timeout(&mut self, timeout: Duration) {
            self.timeout = timeout;
            let _ = self.stream.set_read_timeout(Some(timeout));
            let _ = self.stream.set_write_timeout(Some(timeout));
        }

        pub fn timeout(&self) -> Duration {
            self.timeout
        }
    }

    fn map_timeout(e: io::Error) -> io::Error {
        if e.kind() == io::ErrorKind::WouldBlock {
            io::Error::new(
                io::ErrorKind::TimedOut,
                "サーバーの応答が、時間内に返りませんでした",
            )
        } else {
            e
        }
    }

    impl Read for PipeStream {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            self.stream.read(buf).map_err(map_timeout)
        }
    }

    impl Write for PipeStream {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.stream.write(buf).map_err(map_timeout)
        }

        fn flush(&mut self) -> io::Result<()> {
            self.stream.flush().map_err(map_timeout)
        }
    }
}

pub use platform::PipeStream;
