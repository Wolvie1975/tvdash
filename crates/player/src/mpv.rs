//! mpv full screen on the TV, controlled over its JSON IPC socket (M2).
//!
//! ```text
//! mpv --fullscreen --input-ipc-server=$XDG_RUNTIME_DIR/tvdash-mpv.sock \
//!     --fs-screen-name=HDMI-A-1 --force-window=yes --keep-open=no <url>
//! ```
//!
//! mpv's window covers the TV window, so the playback overlay (title, progress,
//! end time) is drawn with mpv's own OSD via [`Mpv::show_text`].

use std::{path::PathBuf, process::Stdio, time::Duration};

use serde_json::{Value, json};
use thiserror::Error;
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    process::{Child, Command},
    sync::mpsc,
};
use tracing::{debug, warn};

#[cfg(unix)]
type IpcStream = tokio::net::UnixStream;
#[cfg(windows)]
type IpcStream = tokio::net::windows::named_pipe::NamedPipeClient;
type OwnedReadHalf = tokio::io::ReadHalf<IpcStream>;
type OwnedWriteHalf = tokio::io::WriteHalf<IpcStream>;

#[cfg(unix)]
async fn ipc_connect(path: &std::path::Path) -> std::io::Result<IpcStream> {
    tokio::net::UnixStream::connect(path).await
}

#[cfg(windows)]
async fn ipc_connect(path: &std::path::Path) -> std::io::Result<IpcStream> {
    tokio::net::windows::named_pipe::ClientOptions::new().open(path)
}

#[derive(Debug, Error)]
pub enum MpvError {
    #[error("{binary} isn't installed. Install mpv, or set [player] mpv in config.toml")]
    NotInstalled { binary: String },
    #[error("couldn't start mpv ({binary}): {source}")]
    Spawn {
        binary: String,
        #[source]
        source: std::io::Error,
    },
    #[error("mpv exited before its IPC socket was ready ({0})")]
    ExitedEarly(String),
    #[error("timed out waiting for mpv's IPC socket")]
    SocketTimeout,
    #[error("mpv IPC: {0}")]
    Ipc(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, MpvError>;

/// Path of the IPC socket: `$XDG_RUNTIME_DIR/tvdash-mpv.sock`.
#[cfg(unix)]
pub fn socket_path() -> PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("tvdash-mpv.sock")
}

/// Windows: mpv serves its JSON IPC on a named pipe, `\\.\pipe\tvdash-mpv-<user>`.
#[cfg(windows)]
pub fn socket_path() -> PathBuf {
    let user = std::env::var("USERNAME").unwrap_or_else(|_| "user".into());
    let user: String = user.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    PathBuf::from(format!(r"\\.\pipe\tvdash-mpv-{user}"))
}

#[derive(Debug, Clone)]
pub struct MpvOptions {
    pub binary: String,
    /// Connector name of the TV (`--fs-screen-name`); `None` = mpv's default.
    pub screen_name: Option<String>,
    pub title: String,
    /// Resume point.
    pub start_ms: Option<u64>,
    /// False for development on one display.
    pub fullscreen: bool,
}

/// One audio or subtitle track reported by mpv's `track-list`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackInfo {
    /// mpv track ID (`>= 1`, or `0` for subtitle "Off").
    pub id: i64,
    pub label: String,
    pub selected: bool,
}

/// Something mpv told us.
#[derive(Debug, Clone, PartialEq)]
pub enum MpvEvent {
    /// Playback position in seconds.
    Position(f64),
    /// Duration in seconds (known once the file is loaded).
    Duration(f64),
    Paused(bool),
    /// Available audio and subtitle tracks + which is active.
    Tracks {
        audio: Vec<TrackInfo>,
        sub: Vec<TrackInfo>,
    },
    /// The file finished or was stopped; `reason` is mpv's (`eof`, `stop`, `quit`, `error`).
    Ended {
        reason: String,
    },
    /// mpv quit / the IPC connection closed. Always the last event.
    Exited,
    /// An error mpv logged, e.g. a video decoder it couldn't start.
    Error {
        prefix: String,
        text: String,
    },
}

// Observer IDs for `observe_property`.
const OBS_TIME_POS: u64 = 1;
const OBS_PAUSE: u64 = 2;
const OBS_DURATION: u64 = 3;
const OBS_TRACK_LIST: u64 = 4;

fn lang_name(code: &str) -> String {
    match code.trim().to_ascii_lowercase().as_str() {
        "en" | "eng" => "English".into(),
        "ja" | "jpn" => "Japanese".into(),
        "es" | "spa" => "Spanish".into(),
        "fr" | "fre" | "fra" => "French".into(),
        "de" | "ger" | "deu" => "German".into(),
        "it" | "ita" => "Italian".into(),
        "pt" | "por" => "Portuguese".into(),
        "ko" | "kor" => "Korean".into(),
        "zh" | "chi" | "zho" => "Chinese".into(),
        "ru" | "rus" => "Russian".into(),
        "ar" | "ara" => "Arabic".into(),
        "hi" | "hin" => "Hindi".into(),
        "nl" | "dut" | "nld" => "Dutch".into(),
        "sv" | "swe" => "Swedish".into(),
        "pl" | "pol" => "Polish".into(),
        "und" | "" => String::new(),
        other => other.to_ascii_uppercase(),
    }
}

/// Parse mpv's `track-list` JSON array into `(audio, sub)` track lists.
/// Subtitles always start with an `"Off"` entry (`id = 0`).
pub fn parse_track_list(v: &Value) -> (Vec<TrackInfo>, Vec<TrackInfo>) {
    let mut audio = Vec::new();
    let mut sub_items = Vec::new();
    let Some(arr) = v.as_array() else {
        return (audio, vec![TrackInfo { id: 0, label: "Off".into(), selected: true }]);
    };

    for item in arr {
        let kind = item.get("type").and_then(Value::as_str).unwrap_or("");
        if kind != "audio" && kind != "sub" {
            continue;
        }
        let Some(id) = item.get("id").and_then(Value::as_i64) else { continue };
        let selected = item.get("selected").and_then(Value::as_bool).unwrap_or(false);
        let lang = item.get("lang").and_then(Value::as_str).map(lang_name).unwrap_or_default();
        let title = item.get("title").and_then(Value::as_str).map(str::trim).unwrap_or("");
        let forced = item.get("forced").and_then(Value::as_bool).unwrap_or(false);

        let mut parts = Vec::new();
        if !lang.is_empty() {
            parts.push(lang.clone());
        }
        if !title.is_empty() && !title.eq_ignore_ascii_case(&lang) {
            parts.push(title.to_owned());
        }
        if forced && !title.to_ascii_lowercase().contains("forced") {
            parts.push("Forced".into());
        }
        let label = if parts.is_empty() {
            format!("Track {id}")
        } else {
            parts.join(" · ")
        };

        let info = TrackInfo { id, label, selected };
        if kind == "audio" {
            audio.push(info);
        } else {
            sub_items.push(info);
        }
    }

    let any_sub_sel = sub_items.iter().any(|t| t.selected);
    let mut sub = Vec::with_capacity(sub_items.len() + 1);
    sub.push(TrackInfo { id: 0, label: "Off".into(), selected: !any_sub_sel });
    sub.extend(sub_items);
    (audio, sub)
}

pub fn build_args(opts: &MpvOptions, socket: &std::path::Path, url: &str) -> Vec<String> {
    let mut args = vec![
        format!("--input-ipc-server={}", socket.display()),
        "--force-window=yes".into(),
        "--keep-open=no".into(),
        "--idle=no".into(),
        "--really-quiet".into(),
        "--cursor-autohide=always".into(),
        format!("--title={}", opts.title),
        format!("--force-media-title={}", opts.title),
        // Overlay styling for TV distance (bottom-left, large).
        "--osd-font-size=44".into(),
        "--osd-border-size=2".into(),
        "--osd-align-x=left".into(),
        "--osd-align-y=bottom".into(),
        "--osd-margin-x=72".into(),
        "--osd-margin-y=64".into(),
        "--osd-duration=5000".into(),
    ];
    if opts.fullscreen {
        args.push("--fullscreen".into());
        if let Some(screen) = &opts.screen_name {
            args.push(format!("--fs-screen-name={screen}"));
        }
    }
    if let Some(ms) = opts.start_ms.filter(|&ms| ms > 0) {
        args.push(format!("--start={:.3}", ms as f64 / 1000.0));
    }
    args.push("--".into());
    args.push(url.into());
    args
}

/// Parse one line from the IPC socket into an event we care about.
pub fn parse_line(line: &str) -> Option<MpvEvent> {
    let v: Value = serde_json::from_str(line).ok()?;
    match v.get("event")?.as_str()? {
        "property-change" => {
            let data = v.get("data")?;
            match v.get("name")?.as_str()? {
                "time-pos" => data.as_f64().map(MpvEvent::Position),
                "duration" => data.as_f64().map(MpvEvent::Duration),
                "pause" => data.as_bool().map(MpvEvent::Paused),
                "track-list" => {
                    let (audio, sub) = parse_track_list(data);
                    Some(MpvEvent::Tracks { audio, sub })
                }
                _ => None,
            }
        }
        "end-file" => {
            Some(MpvEvent::Ended { reason: v.get("reason").and_then(Value::as_str).unwrap_or("unknown").to_owned() })
        }
        "shutdown" => Some(MpvEvent::Exited),
        "log-message" if v.get("level").and_then(Value::as_str) == Some("error") => Some(MpvEvent::Error {
            prefix: v.get("prefix").and_then(Value::as_str).unwrap_or_default().to_owned(),
            text: v.get("text").and_then(Value::as_str).unwrap_or_default().trim().to_owned(),
        }),
        _ => None,
    }
}

/// A running mpv. Dropping an owned instance kills the process unless [`Mpv::detach`] is called.
pub struct Mpv {
    child: Option<Child>,
    writer: OwnedWriteHalf,
    events: mpsc::UnboundedReceiver<MpvEvent>,
    exited: bool,
}

fn spawn_ipc_reader(read: OwnedReadHalf, tx: mpsc::UnboundedSender<MpvEvent>) {
    tokio::spawn(async move {
        let mut lines = BufReader::new(read).lines();
        loop {
            match lines.next_line().await {
                Ok(Some(line)) => {
                    if let Some(ev) = parse_line(&line) {
                        let last = ev == MpvEvent::Exited;
                        if tx.send(ev).is_err() || last {
                            return;
                        }
                    } else {
                        debug!(line, "mpv ipc");
                    }
                }
                Ok(None) => break,
                Err(e) => {
                    warn!(error = %e, "mpv IPC read failed");
                    break;
                }
            }
        }
        let _ = tx.send(MpvEvent::Exited);
    });
}

impl Mpv {
    /// Start mpv on `url` and connect to its IPC socket.
    pub async fn spawn(opts: &MpvOptions, url: &str) -> Result<Self> {
        let socket = socket_path();
        #[cfg(unix)]
        let _ = std::fs::remove_file(&socket); // stale socket from a crash

        let mut child = Command::new(&opts.binary)
            .args(build_args(opts, &socket, url))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::inherit())
            .kill_on_drop(true)
            .spawn()
            .map_err(|source| match source.kind() {
                std::io::ErrorKind::NotFound => MpvError::NotInstalled { binary: opts.binary.clone() },
                _ => MpvError::Spawn { binary: opts.binary.clone(), source },
            })?;

        let stream = connect(&mut child, &socket).await?;
        let (read, writer) = tokio::io::split(stream);

        let (tx, events) = mpsc::unbounded_channel();
        spawn_ipc_reader(read, tx);

        let mut mpv = Self { child: Some(child), writer, events, exited: false };
        mpv.init_observers().await?;
        Ok(mpv)
    }

    /// Reconnect to an already-running mpv instance via its IPC socket.
    pub async fn reconnect(socket: &std::path::Path) -> Result<Self> {
        let stream = ipc_connect(socket).await?;
        let (read, writer) = tokio::io::split(stream);
        let (tx, events) = mpsc::unbounded_channel();
        spawn_ipc_reader(read, tx);

        let mut mpv = Self { child: None, writer, events, exited: false };
        mpv.init_observers().await?;
        Ok(mpv)
    }

    async fn init_observers(&mut self) -> Result<()> {
        self.command(json!(["observe_property", OBS_TIME_POS, "time-pos"])).await?;
        self.command(json!(["observe_property", OBS_PAUSE, "pause"])).await?;
        self.command(json!(["observe_property", OBS_DURATION, "duration"])).await?;
        self.command(json!(["observe_property", OBS_TRACK_LIST, "track-list"])).await?;
        // Errors only (e.g. "Failed to initialize a decoder for codec 'hevc'").
        self.command(json!(["request_log_messages", "error"])).await?;
        Ok(())
    }

    /// Keep mpv running after tvdash exits (e.g. during a layout re-exec).
    pub fn detach(mut self) {
        if let Some(child) = self.child.take() {
            std::mem::forget(child);
        }
    }

    /// Next event; `None` after [`MpvEvent::Exited`] has been returned.
    pub async fn next_event(&mut self) -> Option<MpvEvent> {
        if self.exited {
            return None;
        }
        let ev = self.events.recv().await.unwrap_or(MpvEvent::Exited);
        if ev == MpvEvent::Exited {
            self.exited = true;
        }
        Some(ev)
    }

    async fn command(&mut self, args: Value) -> Result<()> {
        let mut line = json!({ "command": args }).to_string();
        line.push('\n');
        self.writer.write_all(line.as_bytes()).await?;
        Ok(())
    }

    pub async fn set_pause(&mut self, paused: bool) -> Result<()> {
        self.command(json!(["set_property", "pause", paused])).await
    }

    pub async fn seek(&mut self, seconds: i64) -> Result<()> {
        self.command(json!(["seek", seconds, "relative"])).await
    }

    pub async fn seek_to(&mut self, seconds: u64) -> Result<()> {
        self.command(json!(["seek", seconds, "absolute"])).await
    }

    pub async fn cycle_audio(&mut self) -> Result<()> {
        self.command(json!(["cycle", "audio"])).await
    }

    pub async fn cycle_sub(&mut self) -> Result<()> {
        self.command(json!(["cycle", "sub"])).await
    }

    pub async fn set_audio(&mut self, id: i64) -> Result<()> {
        self.command(json!(["set_property", "aid", id])).await
    }

    pub async fn set_sub(&mut self, id: i64) -> Result<()> {
        if id <= 0 {
            self.command(json!(["set_property", "sid", "no"])).await
        } else {
            self.command(json!(["set_property", "sid", id])).await
        }
    }

    pub async fn add_volume(&mut self, delta: i64) -> Result<()> {
        self.command(json!(["add", "volume", delta])).await
    }

    pub async fn set_volume(&mut self, volume: f64) -> Result<()> {
        self.command(json!(["set_property", "volume", volume])).await
    }

    /// OSD text on the TV; `duration_ms: None` keeps it up until replaced.
    pub async fn show_text(&mut self, text: &str, duration_ms: Option<u32>) -> Result<()> {
        // mpv has no "forever"; a day is close enough for a paused overlay.
        let ms = duration_ms.unwrap_or(86_400_000);
        self.command(json!(["show-text", text, ms])).await
    }

    /// Ask mpv to quit, then make sure the process is gone.
    pub async fn quit(mut self) {
        let _ = self.command(json!(["quit"])).await;
        if let Some(mut child) = self.child.take() {
            match tokio::time::timeout(Duration::from_secs(3), child.wait()).await {
                Ok(_) => {}
                Err(_) => {
                    warn!("mpv didn't quit; killing it");
                    let _ = child.kill().await;
                }
            }
        } else {
            let _ = tokio::time::timeout(Duration::from_secs(3), async {
                while let Some(ev) = self.events.recv().await {
                    if ev == MpvEvent::Exited {
                        break;
                    }
                }
            })
            .await;
        }
    }
}

async fn connect(child: &mut Child, socket: &std::path::Path) -> Result<IpcStream> {
    for _ in 0..100 {
        if let Some(status) = child.try_wait()? {
            return Err(MpvError::ExitedEarly(status.to_string()));
        }
        if let Ok(stream) = ipc_connect(socket).await {
            return Ok(stream);
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let _ = child.kill().await;
    Err(MpvError::SocketTimeout)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts() -> MpvOptions {
        MpvOptions {
            binary: "mpv".into(),
            screen_name: Some("HDMI-A-1".into()),
            title: "Show".into(),
            start_ms: Some(90_500),
            fullscreen: true,
        }
    }

    #[test]
    fn args_include_screen_start_and_url_last() {
        let a = build_args(&opts(), std::path::Path::new("/run/x.sock"), "http://h/v");
        assert!(a.contains(&"--input-ipc-server=/run/x.sock".to_string()));
        assert!(a.contains(&"--fullscreen".to_string()));
        assert!(a.contains(&"--fs-screen-name=HDMI-A-1".to_string()));
        assert!(a.contains(&"--start=90.500".to_string()));
        assert_eq!(&a[a.len() - 2..], ["--", "http://h/v"]);
    }

    #[test]
    fn windowed_args_skip_fullscreen() {
        let o = MpvOptions { fullscreen: false, start_ms: None, ..opts() };
        let a = build_args(&o, std::path::Path::new("/s"), "u");
        assert!(!a.iter().any(|x| x.starts_with("--fs") || x == "--fullscreen" || x.starts_with("--start")));
    }

    #[test]
    fn parses_events() {
        assert_eq!(
            parse_line(r#"{"event":"property-change","id":1,"name":"time-pos","data":12.5}"#),
            Some(MpvEvent::Position(12.5))
        );
        assert_eq!(
            parse_line(r#"{"event":"property-change","id":2,"name":"pause","data":true}"#),
            Some(MpvEvent::Paused(true))
        );
        assert_eq!(
            parse_line(r#"{"event":"property-change","id":1,"name":"time-pos"}"#),
            None,
            "no data before the file loads"
        );
        assert_eq!(
            parse_line(r#"{"event":"end-file","reason":"eof","playlist_entry_id":1}"#),
            Some(MpvEvent::Ended { reason: "eof".into() })
        );
        assert_eq!(parse_line(r#"{"event":"shutdown"}"#), Some(MpvEvent::Exited));
        assert_eq!(
            parse_line(
                r#"{"event":"log-message","prefix":"vd","level":"error","text":"Failed to initialize a decoder for codec 'h264'.\n"}"#
            ),
            Some(MpvEvent::Error {
                prefix: "vd".into(),
                text: "Failed to initialize a decoder for codec 'h264'.".into()
            })
        );
        assert_eq!(parse_line(r#"{"event":"log-message","prefix":"cplayer","level":"info","text":"x"}"#), None);
        assert_eq!(parse_line(r#"{"request_id":0,"error":"success"}"#), None);
        assert_eq!(parse_line("garbage"), None);
    }
}
