//! The GNOME custom shortcut that sends `tvdash --home` on F12 (Linux).
//! Same keys and values as the copy-paste script in docs/tvdash-tv-only-build.md §6.3.

use tokio::process::Command;

const SCHEMA: &str = "org.gnome.settings-daemon.plugins.media-keys";
const PATH: &str = "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/tvdash-home/";

async fn gsettings(args: &[&str]) -> Result<String, String> {
    let out = Command::new("gsettings").args(args).output().await.map_err(|e| format!("gsettings: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_owned())
    }
}

/// Whether the shortcut is in GNOME's custom-keybindings list. `None`: couldn't ask.
pub async fn installed() -> Option<bool> {
    gsettings(&["get", SCHEMA, "custom-keybindings"]).await.ok().map(|list| list.contains(PATH))
}

/// The custom-keybindings list with ours added, or `None` if it's already there.
pub fn with_ours(list: &str) -> Option<String> {
    let list = list.trim();
    if list.contains(PATH) {
        return None;
    }
    let inner = list.trim_start_matches("@as").trim().trim_start_matches('[').trim_end_matches(']').trim();
    Some(if inner.is_empty() { format!("['{PATH}']") } else { format!("[{inner}, '{PATH}']") })
}

/// Add the F12 shortcut (keeps existing custom shortcuts).
pub async fn install() -> Result<(), String> {
    let list = gsettings(&["get", SCHEMA, "custom-keybindings"]).await?;
    if let Some(new) = with_ours(&list) {
        gsettings(&["set", SCHEMA, "custom-keybindings", &new]).await?;
    }
    let schema = format!("{SCHEMA}.custom-keybinding:{PATH}");
    let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_else(|_| "tvdash".into());
    let command = format!("'{exe}' --home");
    gsettings(&["set", &schema, "name", "tvdash home"]).await?;
    gsettings(&["set", &schema, "command", &command]).await?;
    gsettings(&["set", &schema, "binding", "F12"]).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_to_keybinding_list() {
        assert_eq!(with_ours("@as []").as_deref(), Some(format!("['{PATH}']").as_str()));
        assert_eq!(with_ours("['/a/']").as_deref(), Some(format!("['/a/', '{PATH}']").as_str()));
        assert_eq!(with_ours(&format!("['{PATH}']")), None);
    }
}
