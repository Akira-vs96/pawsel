use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

#[cfg(target_os = "linux")]
use std::path::PathBuf;

pub enum SingleInstanceOutcome {
    Primary(SingleInstanceGuard),
    AlreadyRunningNotified,
}

pub struct SingleInstanceGuard {
    activation_requested: Arc<AtomicBool>,
    #[cfg(target_os = "linux")]
    socket_path: Option<PathBuf>,
}

impl SingleInstanceGuard {
    pub fn take_activation_request(&self) -> bool {
        self.activation_requested.swap(false, Ordering::AcqRel)
    }
}

#[cfg(target_os = "linux")]
impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        if let Some(path) = self.socket_path.take() {
            let _ = std::fs::remove_file(path);
        }
    }
}

pub fn acquire(request_open: bool) -> SingleInstanceOutcome {
    #[cfg(target_os = "linux")]
    {
        acquire_at(default_socket_path(), request_open)
    }
    #[cfg(target_os = "windows")]
    {
        acquire_windows(request_open)
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = request_open;
        SingleInstanceOutcome::Primary(SingleInstanceGuard {
            activation_requested: Arc::new(AtomicBool::new(false)),
        })
    }
}

fn sanitize_user(raw: Option<String>) -> String {
    let cleaned: String = raw
        .unwrap_or_default()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    if cleaned.is_empty() {
        "default".to_string()
    } else {
        cleaned
    }
}

#[cfg(target_os = "linux")]
fn default_socket_path() -> PathBuf {
    if let Some(runtime_dir) = std::env::var_os("XDG_RUNTIME_DIR") {
        let dir = PathBuf::from(runtime_dir);
        if dir.is_dir() {
            return dir.join("pawsel-single-instance.sock");
        }
    }
    let user = sanitize_user(
        std::env::var("USER")
            .or_else(|_| std::env::var("LOGNAME"))
            .ok(),
    );
    std::env::temp_dir().join(format!("pawsel-single-instance-{user}.sock"))
}

#[cfg(target_os = "linux")]
fn notify_unix(socket_path: &std::path::Path, request_open: bool) -> bool {
    use std::io::Write;
    use std::os::unix::net::UnixStream;

    match UnixStream::connect(socket_path) {
        Ok(mut stream) => {
            let payload: &[u8] = if request_open { b"OPEN\n" } else { b"PING\n" };
            let _ = stream.write_all(payload);
            let _ = stream.flush();
            true
        }
        Err(_) => false,
    }
}

#[cfg(target_os = "linux")]
pub fn acquire_at(socket_path: PathBuf, request_open: bool) -> SingleInstanceOutcome {
    use std::io::{ErrorKind, Read};
    use std::os::unix::net::UnixListener;

    if notify_unix(&socket_path, request_open) {
        return SingleInstanceOutcome::AlreadyRunningNotified;
    }

    if socket_path.exists() {
        let _ = std::fs::remove_file(&socket_path);
    }

    let listener = match UnixListener::bind(&socket_path) {
        Ok(l) => l,
        Err(err) if err.kind() == ErrorKind::AddrInUse => {
            if notify_unix(&socket_path, request_open) {
                return SingleInstanceOutcome::AlreadyRunningNotified;
            }
            log::warn!(
                "Single-instance socket {} is busy ({err}); continuing as primary",
                socket_path.display()
            );
            return SingleInstanceOutcome::Primary(SingleInstanceGuard {
                activation_requested: Arc::new(AtomicBool::new(false)),
                socket_path: None,
            });
        }
        Err(err) => {
            log::warn!(
                "Failed to bind single-instance socket {}: {err}; continuing without IPC",
                socket_path.display()
            );
            return SingleInstanceOutcome::Primary(SingleInstanceGuard {
                activation_requested: Arc::new(AtomicBool::new(false)),
                socket_path: None,
            });
        }
    };

    let activation_requested = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&activation_requested);
    let _ = std::thread::Builder::new()
        .name("pawsel-ipc".to_string())
        .spawn(move || {
            for conn in listener.incoming() {
                let Ok(mut stream) = conn else {
                    continue;
                };
                let mut buf = [0u8; 32];
                if let Ok(n) = stream.read(&mut buf)
                    && buf[..n].starts_with(b"OPEN")
                {
                    flag.store(true, Ordering::Release);
                }
            }
        });

    SingleInstanceOutcome::Primary(SingleInstanceGuard {
        activation_requested,
        socket_path: Some(socket_path),
    })
}

#[cfg(target_os = "windows")]
fn acquire_windows(request_open: bool) -> SingleInstanceOutcome {
    use std::ffi::OsStr;
    use std::io::Write;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr;
    use std::time::Duration;

    use windows_sys::Win32::Foundation::{
        ERROR_PIPE_CONNECTED, GetLastError, HANDLE, INVALID_HANDLE_VALUE,
    };
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_INBOUND, ReadFile,
    };
    use windows_sys::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE,
        PIPE_TYPE_BYTE, PIPE_WAIT,
    };

    let user = sanitize_user(std::env::var("USERNAME").ok());
    let pipe_name = format!(r"\\.\pipe\pawsel-single-instance-{user}");
    let wide: Vec<u16> = OsStr::new(&pipe_name)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    let pipe = unsafe {
        CreateNamedPipeW(
            wide.as_ptr(),
            PIPE_ACCESS_INBOUND | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
            1,
            0,
            64,
            0,
            ptr::null(),
        )
    };

    if pipe != INVALID_HANDLE_VALUE {
        let activation_requested = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&activation_requested);
        let raw_pipe = pipe as usize;
        let _ = std::thread::Builder::new()
            .name("pawsel-ipc".to_string())
            .spawn(move || {
                let pipe = raw_pipe as HANDLE;
                loop {
                    let connected = unsafe { ConnectNamedPipe(pipe, ptr::null_mut()) != 0 }
                        || unsafe { GetLastError() } == ERROR_PIPE_CONNECTED;
                    if connected {
                        let mut buf = [0u8; 32];
                        let mut read = 0u32;
                        let ok = unsafe {
                            ReadFile(
                                pipe,
                                buf.as_mut_ptr(),
                                buf.len() as u32,
                                &mut read,
                                ptr::null_mut(),
                            ) != 0
                        };
                        if ok && buf[..read as usize].starts_with(b"OPEN") {
                            flag.store(true, Ordering::Release);
                        }
                        unsafe {
                            DisconnectNamedPipe(pipe);
                        }
                    } else {
                        std::thread::sleep(Duration::from_millis(50));
                    }
                }
            });

        return SingleInstanceOutcome::Primary(SingleInstanceGuard {
            activation_requested,
        });
    }

    let payload: &[u8] = if request_open { b"OPEN\n" } else { b"PING\n" };
    for _ in 0..10 {
        if let Ok(mut file) = std::fs::OpenOptions::new().write(true).open(&pipe_name) {
            let _ = file.write_all(payload);
            let _ = file.flush();
            return SingleInstanceOutcome::AlreadyRunningNotified;
        }
        std::thread::sleep(Duration::from_millis(30));
    }

    log::warn!("Single-instance pipe {pipe_name} is busy; assuming Pawsel is already running");
    SingleInstanceOutcome::AlreadyRunningNotified
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn temp_sock(label: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        std::env::temp_dir().join(format!(
            "pawsel-test-{label}-{}-{nanos}.sock",
            std::process::id()
        ))
    }

    fn wait_for_activation(guard: &SingleInstanceGuard, timeout: Duration) -> bool {
        let start = Instant::now();
        while start.elapsed() < timeout {
            if guard.take_activation_request() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        false
    }

    #[test]
    fn second_launch_open_notifies_primary() {
        let sock = temp_sock("open");
        let primary = match acquire_at(sock.clone(), true) {
            SingleInstanceOutcome::Primary(g) => g,
            SingleInstanceOutcome::AlreadyRunningNotified => panic!("expected primary"),
        };
        assert!(!primary.take_activation_request());

        let second = acquire_at(sock.clone(), true);
        assert!(matches!(
            second,
            SingleInstanceOutcome::AlreadyRunningNotified
        ));
        assert!(wait_for_activation(&primary, Duration::from_millis(500)));
        assert!(!primary.take_activation_request());
        drop(primary);
        assert!(!sock.exists());
    }

    #[test]
    fn second_launch_background_does_not_open_manager() {
        let sock = temp_sock("bg");
        let primary = match acquire_at(sock.clone(), true) {
            SingleInstanceOutcome::Primary(g) => g,
            SingleInstanceOutcome::AlreadyRunningNotified => panic!("expected primary"),
        };

        let second = acquire_at(sock, false);
        assert!(matches!(
            second,
            SingleInstanceOutcome::AlreadyRunningNotified
        ));
        std::thread::sleep(Duration::from_millis(80));
        assert!(!primary.take_activation_request());
    }

    #[test]
    fn stale_socket_file_is_recovered() {
        let sock = temp_sock("stale");
        std::fs::write(&sock, b"stale").expect("write stale file");

        let primary = acquire_at(sock.clone(), true);
        assert!(matches!(primary, SingleInstanceOutcome::Primary(_)));
        drop(primary);
        assert!(!sock.exists());
    }
}
