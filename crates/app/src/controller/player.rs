//! The player: mpv in its own window, or drawn in ours.

use tvdash_player::libmpv::Embedded;
use tvdash_player::mpv::{Mpv, MpvEvent};

/// What plays a Plex item: mpv in its own window, or libmpv drawing
/// inside the tvdash window (TV-only layout).
pub(super) enum Player {
    Window(Mpv),
    InWindow(Embedded),
}

impl Player {
    pub(super) async fn next_event(&mut self) -> Option<MpvEvent> {
        match self {
            Self::Window(m) => m.next_event().await,
            Self::InWindow(e) => e.next_event().await,
        }
    }

    pub(super) async fn set_pause(&mut self, paused: bool) -> Result<(), String> {
        match self {
            Self::Window(m) => m.set_pause(paused).await.map_err(|e| e.to_string()),
            Self::InWindow(e) => e.set_pause(paused).map_err(|e| e.to_string()),
        }
    }

    pub(super) async fn seek(&mut self, secs: i64) -> Result<(), String> {
        match self {
            Self::Window(m) => m.seek(secs).await.map_err(|e| e.to_string()),
            Self::InWindow(e) => e.seek(secs).map_err(|e| e.to_string()),
        }
    }

    pub(super) async fn seek_to(&mut self, secs: u64) -> Result<(), String> {
        match self {
            Self::Window(m) => m.seek_to(secs).await.map_err(|e| e.to_string()),
            Self::InWindow(e) => e.seek_to(secs).map_err(|e| e.to_string()),
        }
    }

    pub(super) async fn cycle_audio(&mut self) -> Result<(), String> {
        match self {
            Self::Window(m) => m.cycle_audio().await.map_err(|e| e.to_string()),
            Self::InWindow(e) => e.cycle_audio().map_err(|e| e.to_string()),
        }
    }

    pub(super) async fn cycle_sub(&mut self) -> Result<(), String> {
        match self {
            Self::Window(m) => m.cycle_sub().await.map_err(|e| e.to_string()),
            Self::InWindow(e) => e.cycle_sub().map_err(|e| e.to_string()),
        }
    }

    pub(super) async fn set_audio(&mut self, id: i64) -> Result<(), String> {
        match self {
            Self::Window(m) => m.set_audio(id).await.map_err(|e| e.to_string()),
            Self::InWindow(e) => e.set_audio(id).map_err(|e| e.to_string()),
        }
    }

    pub(super) async fn set_sub(&mut self, id: i64) -> Result<(), String> {
        match self {
            Self::Window(m) => m.set_sub(id).await.map_err(|e| e.to_string()),
            Self::InWindow(e) => e.set_sub(id).map_err(|e| e.to_string()),
        }
    }

    pub(super) async fn add_volume(&mut self, delta: i64) -> Result<(), String> {
        match self {
            Self::Window(m) => m.add_volume(delta).await.map_err(|e| e.to_string()),
            Self::InWindow(e) => e.add_volume(delta).map_err(|e| e.to_string()),
        }
    }

    pub(super) async fn set_volume(&mut self, volume: f64) -> Result<(), String> {
        match self {
            Self::Window(m) => m.set_volume(volume).await.map_err(|e| e.to_string()),
            Self::InWindow(e) => e.set_volume(volume).map_err(|e| e.to_string()),
        }
    }

    pub(super) async fn show_text(&mut self, text: &str, duration_ms: Option<u32>) -> Result<(), String> {
        match self {
            Self::Window(m) => m.show_text(text, duration_ms).await.map_err(|e| e.to_string()),
            Self::InWindow(e) => e.show_text(text, duration_ms).map_err(|e| e.to_string()),
        }
    }

    pub(super) async fn quit(self) {
        match self {
            Self::Window(m) => m.quit().await,
            Self::InWindow(e) => e.quit().await,
        }
    }

    pub(super) fn in_window(&self) -> bool {
        matches!(self, Self::InWindow(_))
    }

    /// Raise subtitles to clear the ticker. Only video in the window has a ticker over it.
    pub(super) fn set_sub_margin_y(&self, margin: i64) -> Result<(), String> {
        match self {
            Self::Window(_) => Ok(()),
            Self::InWindow(e) => e.set_sub_margin_y(margin).map_err(|e| e.to_string()),
        }
    }
}
