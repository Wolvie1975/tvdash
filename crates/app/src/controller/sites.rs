//! Streaming sites and the browser they open in.

use tracing::{error, info, warn};
use tvdash_core::AppEvent;
use tvdash_core::config::{encode_component, expand_home, StreamingSite};
use tvdash_core::events::Service;
use tvdash_core::models::Geometry;
use tvdash_player::browser::{is_brave, Browser, BrowserOptions};

use super::Controller;

impl Controller {
    /// The profile folder the streaming browser actually uses: `[browser] profile_dir`, or its
    /// `-edge` sibling when Brave made that one and the browser is now Edge or Chrome.
    fn browser_profile(&self, binary: &str) -> std::path::PathBuf {
        tvdash_player::browser::effective_profile(binary, &expand_home(&self.config.browser.profile_dir))
    }

    pub(super) async fn clear_browser_profile(&mut self) {
        self.close_browser().await;
        let dir = self.browser_profile(&tvdash_player::browser::resolve_binary(&self.config.browser.binary));
        let home = directories::BaseDirs::new().map(|b| b.home_dir().to_path_buf());
        if !safe_to_delete(&dir, home.as_deref()) {
            error!(dir = %dir.display(), "refusing to delete suspicious browser profile path");
            self.toast(format!("Not deleting {}: check [browser] profile_dir", dir.display()));
            return;
        }
        match std::fs::remove_dir_all(&dir) {
            Ok(()) => info!(dir = %dir.display(), "browser profile deleted"),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                self.toast(format!("Couldn't delete the browser profile: {e}"));
                return;
            }
        }
        self.state.streaming_opened.clear();
        self.streaming_changed();
        self.toast("Browser profile cleared: streaming sites are signed out");
    }

    // ── Streaming browser ───────────────────────────────────────────

    fn browser_geometry(&self) -> Option<Geometry> {
        match (self.config.browser.position_override(), self.tv_geometry) {
            (Some((x, y)), Some(g)) => Some(Geometry { x, y, ..g }),
            (Some((x, y)), None) => Some(Geometry { x, y, width: 1920, height: 1080 }),
            (None, g) => g,
        }
    }

    pub(super) fn fill_providers(&mut self, fills: Vec<(String, Vec<u32>)>) {
        let mut named = Vec::new();
        self.update_config(|c| {
            for (name, ids) in fills {
                if let Some(site) = c.streaming.iter_mut().find(|s| s.name == name && s.tmdb_providers.is_empty()) {
                    site.tmdb_providers = ids;
                    named.push(name);
                }
            }
        });
        if !named.is_empty() {
            info!(sites = ?named, "matched TMDB providers by name");
            self.emit_sites();
        }
    }

    pub(super) fn emit_sites(&self) {
        self.emit(AppEvent::Sites(self.config.streaming.clone()));
        self.watch.logos(&self.config.streaming);
    }

    pub(super) fn save_site(&mut self, index: Option<usize>, site: StreamingSite) {
        let site = StreamingSite {
            name: site.name.trim().to_owned(),
            url: site.url.trim().to_owned(),
            search_url: site.search_url.map(|u| u.trim().to_owned()).filter(|u| !u.is_empty()),
            ..site
        };
        let name = site.name.clone();
        match index {
            Some(i) if i < self.config.streaming.len() => {
                let old = self.config.streaming[i].name.clone();
                self.update_config(|c| c.streaming[i] = site);
                // Keep "opened N days ago" across a rename.
                if old != name
                    && let Some(t) = self.state.streaming_opened.remove(&old)
                {
                    self.state.streaming_opened.insert(name.clone(), t);
                    self.streaming_changed();
                }
                self.toast(format!("Saved {name}"));
            }
            Some(i) => warn!(index = i, "save site: no such entry"),
            None => {
                self.update_config(|c| c.streaming.push(site));
                self.toast(format!("Added {name}"));
            }
        }
        self.emit_sites();
    }

    pub(super) async fn remove_site(&mut self, index: usize, clear_cookies: bool) {
        if index >= self.config.streaming.len() {
            return;
        }
        let site = self.config.streaming[index].clone();
        if self.browser.as_ref().is_some_and(|b| b.site == site.name) {
            self.close_browser().await;
        }
        self.update_config(|c| {
            c.streaming.remove(index);
        });
        if self.state.streaming_opened.remove(&site.name).is_some() {
            self.streaming_changed();
        }
        self.emit_sites();
        match site.domain().filter(|_| clear_cookies) {
            // The cookie store is encrypted and locked while the browser runs, so
            // open the browser's own settings for that site and let you clear it there.
            Some(domain) => {
                self.clear_tv().await;
                let url = format!("chrome://settings/content/all?searchSubpage={}", encode_component(domain));
                if self.launch_browser(&format!("{} cookies", site.name), &url).await {
                    self.emit(AppEvent::LongToast(format!(
                        "Removed {}. On the TV, delete its stored data, then press Close browser.",
                        site.name
                    )));
                }
            }
            None => self.toast(format!("Removed {}", site.name)),
        }
    }

    /// Start the TV browser on `url`. Returns false (with a toast) if it couldn't start.
    pub(super) async fn launch_browser(&mut self, label: &str, url: &str) -> bool {
        let opts = self.browser_options();
        match Browser::launch(&opts, label, url).await {
            Ok(b) => {
                self.browser = Some(b);
                self.save_runtime_state();
                self.update_inhibit().await;
                self.emit(AppEvent::Browser(Some(label.to_owned())));
                self.health(Service::Browser, Ok(format!("opened {label}")));
                true
            }
            Err(e) => {
                error!(error = %e, "couldn't start the browser");
                self.health(Service::Browser, Err(e.to_string()));
                self.toast(format!("Couldn't open {label}: {e}"));
                false
            }
        }
    }

    fn browser_options(&self) -> BrowserOptions {
        let binary = tvdash_player::browser::resolve_binary(&self.config.browser.binary);
        BrowserOptions {
            profile_dir: self.browser_profile(&binary),
            binary,
            use_xwayland: self.config.browser.use_xwayland,
            geometry: self.browser_geometry(),
            fullscreen: !self.windowed,
        }
    }

    pub(super) async fn open_site(&mut self, index: usize) {
        let Some(site) = self.config.streaming.get(index).cloned() else {
            warn!(index, "open site: no such streaming entry");
            return;
        };
        self.clear_tv().await;
        if !self.launch_browser(&site.name, &site.url).await {
            return;
        }
        let service_id = crate::brand::service_id(&site.name);
        let now = chrono::Utc::now().timestamp();
        self.update_config(|c| crate::recent::push_recent(&mut c.tv.recent, &service_id, now));
        self.emit(AppEvent::RecentServices(self.config.tv.recent.clone()));
        self.publish_quick();
        let opts = self.browser_options();

        if self.state.mark_opened(&site.name, chrono::Utc::now()) {
            let widevine = if is_brave(&opts.binary) {
                " If Brave asks to enable Widevine, choose Enable (once per profile)."
            } else {
                ""
            };
            self.emit(AppEvent::LongToast(format!(
                "First time on {}: sign in on the TV with this laptop's mouse and keyboard. It stays signed in.{widevine}",
                site.name
            )));
        }
        self.streaming_changed();
    }

    /// Nothing on the TV: stop mpv and close the browser.
    pub(super) async fn clear_tv(&mut self) {
        self.stop_playback().await;
        self.close_browser().await;
    }

    /// Save the "opened" times and show them in Settings › Streaming.
    pub(super) fn streaming_changed(&self) {
        self.save_state();
        self.emit(AppEvent::Streaming(self.state.streaming_opened.clone()));
    }

    pub(super) async fn close_browser(&mut self) {
        if let Some(b) = self.browser.take() {
            b.close().await;
            self.save_runtime_state();
            self.update_inhibit().await;
            self.emit(AppEvent::Browser(None));
            self.publish_quick();
        }
    }

    pub(super) async fn on_browser_exited(&mut self) {
        let Some(b) = self.browser.take() else { return };
        if b.exited_immediately()
            && let Some(next) = self.follow_restarted_browser(&b.site).await
        {
            info!(site = %b.site, pid = ?next.pid(), "browser restarted itself; following its new process");
            b.detach();
            self.browser = Some(next);
            self.save_runtime_state();
            return;
        }
        self.save_runtime_state();
        self.update_inhibit().await;
        self.emit(AppEvent::Browser(None));
        self.publish_quick();
        if b.exited_immediately() {
            warn!(site = %b.site, "browser exited at once; another instance probably owns the profile");
            self.toast("The browser handed off to a window that was already open. Close it and try again.");
        } else {
            info!(site = %b.site, "browser closed on the TV");
        }
        drop(b); // signals any helpers left in its process group
    }

    /// Edge exits right after launch on a new profile and carries on in a fresh process (and a
    /// browser that handed the URL to its own running copy looks the same). Find the process that
    /// owns tvdash's profile, waiting up to 5 s for it to appear.
    async fn follow_restarted_browser(&self, site: &str) -> Option<Browser> {
        if !cfg!(windows) {
            return None; // no owner lookup there
        }
        let binary = tvdash_player::browser::resolve_binary(&self.config.browser.binary);
        let profile = self.browser_profile(&binary);
        for _ in 0..20 {
            if let Some(pid) = Browser::profile_owner(&profile)
                && let Some(b) = Browser::reconnect(pid, site.to_owned())
            {
                return Some(b);
            }
            tokio::time::sleep(std::time::Duration::from_millis(250)).await;
        }
        None
    }
}

/// Refuse to delete anything that could be a real directory rather than our
/// browser profile: `/`, `/home`, `$HOME` itself, or anything shallower.
pub(super) fn safe_to_delete(dir: &std::path::Path, home: Option<&std::path::Path>) -> bool {
    let deep_enough = dir.is_absolute() && dir.components().count() >= 4;
    let is_home_or_parent = home.is_some_and(|h| h.starts_with(dir));
    deep_enough && !is_home_or_parent
}
