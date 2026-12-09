//! One running tvdash per user, reachable on `$XDG_RUNTIME_DIR/tvdash.sock`
//! (Windows: the named pipe `\\.\pipe\tvdash-<user>`).
//!
//! `tvdash --home` (bound to a GNOME keyboard shortcut) sends `home` to the
//! running app, which reaches it even while mpv or the browser has focus. A
//! second plain `tvdash` finds the socket answering and exits instead of
//! starting a second copy.

use std::{
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};
use tvdash_core::models::SourceKind;

use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWrite, BufReader as TokioBufReader};
use tracing::{debug, info, warn};

/// Messages the socket understands, one per line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    /// Back to Home: stop playback / close the browser, show the Home screen.
    Home,
    /// Just checking whether an instance is running.
    Ping,
    /// Sleep timer command: `sleep <60|end|now|off|status>`.
    Sleep(String),
    /// Weather alert test: `weather-test <takeover|card|advisory|clear>`.
    WeatherTest(String),
    /// Ticker: `ticker <toggle|show|hide|status>`.
    Ticker(String),
}

impl Message {
    fn write_to(&self, w: &mut impl Write) -> std::io::Result<()> {
        match self {
            Self::Home => writeln!(w, "home"),
            Self::Ping => writeln!(w, "ping"),
            Self::Sleep(arg) => writeln!(w, "sleep {arg}"),
            Self::WeatherTest(kind) => writeln!(w, "weather-test {kind}"),
            Self::Ticker(arg) => writeln!(w, "ticker {arg}"),
        }
    }

    fn parse(line: &str) -> Option<Self> {
        let trimmed = line.trim();
        if trimmed == "home" {
            Some(Self::Home)
        } else if trimmed == "ping" {
            Some(Self::Ping)
        } else if let Some(rest) = trimmed.strip_prefix("sleep") {
            let arg = rest.trim();
            if arg.is_empty() {
                Some(Self::Sleep("status".into()))
            } else {
                Some(Self::Sleep(arg.to_owned()))
            }
        } else if let Some(rest) = trimmed.strip_prefix("ticker") {
            let arg = rest.trim();
            Some(Self::Ticker(if arg.is_empty() { "status".into() } else { arg.to_owned() }))
        } else if let Some(rest) = trimmed.strip_prefix("weather-test") {
            let kind = rest.trim();
            if kind.is_empty() {
                Some(Self::WeatherTest("takeover".into()))
            } else {
                Some(Self::WeatherTest(kind.to_owned()))
            }
        } else {
            None
        }
    }
}

#[cfg(unix)]
pub fn socket_path() -> PathBuf {
    let dir = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    dir.join("tvdash.sock")
}

/// Named pipes are machine-wide, so the user name keeps one instance per user.
#[cfg(windows)]
pub fn socket_path() -> PathBuf {
    let user = std::env::var("USERNAME").unwrap_or_else(|_| "user".into());
    let user: String = user.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    PathBuf::from(format!(r"\\.\pipe\tvdash-{user}"))
}

/// Send `msg` to a running instance. `Ok(true)` = it answered.
pub fn send(path: &Path, msg: Message) -> std::io::Result<bool> {
    Ok(exchange(path, &msg)?.is_some_and(|reply| reply.trim() == "ok"))
}

/// Send `msg` to a running instance and return its single-line reply (`Ok(None)` if not running).
pub fn send_reply(path: &Path, msg: Message) -> std::io::Result<Option<String>> {
    exchange(path, &msg)
}

/// Write `msg` and read one reply line; `Ok(None)` if nothing is listening.
#[cfg(unix)]
fn exchange(path: &Path, msg: &Message) -> std::io::Result<Option<String>> {
    use std::os::unix::net::UnixStream;
    let mut stream = match UnixStream::connect(path) {
        Ok(s) => s,
        Err(e) if matches!(e.kind(), std::io::ErrorKind::NotFound | std::io::ErrorKind::ConnectionRefused) => {
            return Ok(None);
        }
        Err(e) => return Err(e),
    };
    stream.set_read_timeout(Some(Duration::from_secs(2)))?;
    msg.write_to(&mut stream)?;
    let mut reply = String::new();
    BufReader::new(stream).read_line(&mut reply)?;
    Ok(Some(reply.trim_end_matches(['\r', '\n']).to_owned()))
}

/// Write `msg` and read one reply line; `Ok(None)` if nothing is listening.
#[cfg(windows)]
fn exchange(path: &Path, msg: &Message) -> std::io::Result<Option<String>> {
    /// `ERROR_PIPE_BUSY`: every server instance is serving someone else.
    const PIPE_BUSY: i32 = 231;
    let deadline = Instant::now() + Duration::from_secs(2);
    let pipe = loop {
        match std::fs::OpenOptions::new().read(true).write(true).open(path) {
            Ok(f) => break f,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) if e.raw_os_error() == Some(PIPE_BUSY) && Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(e) => return Err(e),
        }
    };
    msg.write_to(&mut &pipe)?;
    let mut reply = String::new();
    BufReader::new(&pipe).read_line(&mut reply)?;
    Ok(Some(reply.trim_end_matches(['\r', '\n']).to_owned()))
}

type OnMessage = std::sync::Arc<dyn Fn(Message) -> Option<String> + Send + Sync>;

/// Listen for messages; `on_message` runs for each one (on the tokio runtime) and
/// optionally returns a custom single-line reply (default `"ok"`).
/// A stale socket file from a crashed run is replaced. Call inside a runtime.
#[cfg(unix)]
pub fn listen(path: PathBuf, on_message: impl Fn(Message) -> Option<String> + Send + Sync + 'static) -> std::io::Result<()> {
    if path.exists() {
        // Nobody answered before we got here (main checks), so it's stale.
        let _ = std::fs::remove_file(&path);
    }
    let listener = tokio::net::UnixListener::bind(&path)?;
    info!(path = %path.display(), "listening for tvdash --home");
    let on_message: OnMessage = std::sync::Arc::new(on_message);
    tokio::spawn(async move {
        loop {
            let (stream, _) = match listener.accept().await {
                Ok(s) => s,
                Err(e) => {
                    warn!(error = %e, "instance socket accept failed");
                    continue;
                }
            };
            tokio::spawn(serve(stream, on_message.clone()));
        }
    });
    Ok(())
}

/// Windows: serve the named pipe. Creating the first instance fails if another
/// tvdash already owns the pipe. Call inside a runtime.
#[cfg(windows)]
pub fn listen(path: PathBuf, on_message: impl Fn(Message) -> Option<String> + Send + Sync + 'static) -> std::io::Result<()> {
    use tokio::net::windows::named_pipe::ServerOptions;
    let mut server = ServerOptions::new().first_pipe_instance(true).create(&path)?;
    info!(path = %path.display(), "listening for tvdash --home");
    let on_message: OnMessage = std::sync::Arc::new(on_message);
    tokio::spawn(async move {
        loop {
            if let Err(e) = server.connect().await {
                warn!(error = %e, "instance pipe connect failed");
                continue;
            }
            // Have the next instance ready before serving this client.
            let next = match ServerOptions::new().create(&path) {
                Ok(s) => s,
                Err(e) => {
                    warn!(error = %e, "couldn't create the next instance pipe; stopped listening");
                    return;
                }
            };
            let connected = std::mem::replace(&mut server, next);
            tokio::spawn(serve(connected, on_message.clone()));
        }
    });
    Ok(())
}

/// Read one message line, reply with one line.
async fn serve(stream: impl AsyncRead + AsyncWrite + Send + 'static, on_message: OnMessage) {
    let (read, mut write) = tokio::io::split(stream);
    let mut line = String::new();
    if TokioBufReader::new(read).read_line(&mut line).await.is_err() {
        return;
    }
    let reply = match Message::parse(&line) {
        Some(m) => {
            debug!(message = ?m, "instance socket");
            match on_message(m) {
                Some(custom) => format!("{custom}\n"),
                None => "ok\n".to_owned(),
            }
        }
        None => "unknown\n".to_owned(),
    };
    use tokio::io::AsyncWriteExt;
    let _ = write.write_all(reply.as_bytes()).await;
    let _ = write.flush().await;
}

pub fn runtime_dir() -> PathBuf {
    let base = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join("tvdash")
}

pub fn runtime_state_path() -> PathBuf {
    runtime_dir().join("state.json")
}

/// Persisted across a layout re-exec (or crash) so mpv and the browser can be
/// reattached without interrupting playback.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RuntimeState {
    pub mpv_socket: Option<String>,
    pub browser_pid: Option<i32>,
    pub browser_site: Option<String>,
    pub plex_rating_key: Option<String>,
    pub source: Option<SourceKind>,
    pub item_id: Option<String>,
    pub item_title: Option<String>,
    pub sleep: crate::sleep::Sleep,
}

impl RuntimeState {
    pub fn load(path: &Path) -> Option<Self> {
        let text = std::fs::read_to_string(path).ok()?;
        serde_json::from_str(&text).ok()
    }

    pub fn save(&self, path: &Path) {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(body) = serde_json::to_string(self) {
            let tmp = path.with_extension("json.tmp");
            if std::fs::write(&tmp, body).is_ok() {
                let _ = std::fs::rename(tmp, path);
            }
        }
    }

    pub fn clear(path: &Path) {
        let _ = std::fs::remove_file(path);
    }
}

/// Exclusive instance lock in `$XDG_RUNTIME_DIR/tvdash/tvdash.lock`.
pub struct LockGuard {
    path: PathBuf,
}

impl Drop for LockGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

/// Acquire the instance lock, waiting up to `wait` for an exiting previous
/// instance (e.g. during a layout re-exec) to release it.
pub fn acquire_lock(wait: Duration) -> Option<LockGuard> {
    let dir = runtime_dir();
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("tvdash.lock");
    let deadline = Instant::now() + wait;
    loop {
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut f) => {
                let _ = writeln!(f, "{}", std::process::id());
                return Some(LockGuard { path });
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                if Instant::now() >= deadline {
                    // Stale only if the holder doesn't answer on the socket *and* its process
                    // is gone: a first start can take longer than `wait` to open the socket.
                    let holder = std::fs::read_to_string(&path).ok().and_then(|s| s.trim().parse::<u32>().ok());
                    if !matches!(send(&socket_path(), Message::Ping), Ok(true)) && !holder.is_some_and(process_alive) {
                        let _ = std::fs::remove_file(&path);
                        continue;
                    }
                    return None;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(_) => return None,
        }
    }
}

/// Whether a process with this id is still running.
fn process_alive(pid: u32) -> bool {
    if pid == std::process::id() {
        return false;
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::{
            Foundation::{CloseHandle, STILL_ACTIVE},
            System::Threading::{GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
        };
        // SAFETY: plain Win32 calls on a handle we open and close here.
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if h.is_null() {
                return false;
            }
            let mut code = 0u32;
            let ok = GetExitCodeProcess(h, &mut code) != 0;
            CloseHandle(h);
            ok && code == STILL_ACTIVE as u32
        }
    }
    #[cfg(target_os = "linux")]
    {
        std::path::Path::new("/proc").join(pid.to_string()).exists()
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = pid;
        false
    }
}

/// Remove the socket file on exit (Windows pipes go away with the process).
pub fn cleanup(path: &Path) {
    #[cfg(unix)]
    let _ = std::fs::remove_file(path);
    #[cfg(not(unix))]
    let _ = path;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[tokio::test(flavor = "multi_thread")]
    async fn home_reaches_the_running_instance() {
        #[cfg(unix)]
        let path = std::env::temp_dir().join(format!("tvdash-sock-{}", std::process::id()));
        #[cfg(windows)]
        let path = PathBuf::from(format!(r"\\.\pipe\tvdash-test-{}", std::process::id()));
        assert!(!send(&path, Message::Ping).unwrap(), "nothing running yet");
        #[cfg(unix)]
        std::fs::write(&path, b"stale").unwrap(); // a crashed run left its socket behind
        let got = Arc::new(Mutex::new(Vec::new()));
        let g = got.clone();
        listen(path.clone(), move |m| {
            g.lock().unwrap().push(m);
            None
        })
        .unwrap();
        let p = path.clone();
        let answered =
            tokio::task::spawn_blocking(move || (send(&p, Message::Ping), send(&p, Message::Home))).await.unwrap();
        assert!(answered.0.unwrap() && answered.1.unwrap());
        assert_eq!(*got.lock().unwrap(), [Message::Ping, Message::Home]);
        cleanup(&path);
    }

    #[test]
    fn ticker_line_round_trips() {
        assert_eq!(Message::parse("ticker"), Some(Message::Ticker("status".into())));
        assert_eq!(Message::parse("ticker toggle\n"), Some(Message::Ticker("toggle".into())));
        let mut buf = Vec::new();
        Message::Ticker("hide".into()).write_to(&mut buf).unwrap();
        assert_eq!(Message::parse(std::str::from_utf8(&buf).unwrap()), Some(Message::Ticker("hide".into())));
    }
}
