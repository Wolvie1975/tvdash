//! Shared foundation for tvdash: configuration, keyring-backed secrets,
//! the data models the UI renders, and the event/command types that flow
//! between background tasks and the UI thread.

pub mod config;
pub mod events;
pub mod layout;
pub mod models;
pub mod secrets;
pub mod sports_store;
pub mod state;

pub use config::{Config, LoadedConfig};
pub use events::{AppEvent, Command, SleepSnapshot};
pub use layout::{Decision, DeckUnplugged, DmiInfo, Layout, LayoutSetting};
pub use secrets::SecretKey;

/// Application name, used for the config dir, keyring service and HTTP headers.
pub const APP_NAME: &str = "tvdash";
/// Application version, sent to Plex/Jellyfin as the client version.
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Base directory for logs and other state (the app's own folder goes under it):
/// `$XDG_STATE_HOME` or `~/.local/state` on Linux, `%LOCALAPPDATA%` on Windows.
pub fn state_base_dir() -> Option<std::path::PathBuf> {
    #[cfg(windows)]
    return directories::BaseDirs::new().map(|b| b.data_local_dir().to_path_buf());
    #[cfg(not(windows))]
    return std::env::var_os("XDG_STATE_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| directories::BaseDirs::new().map(|b| b.home_dir().join(".local/state")));
}
