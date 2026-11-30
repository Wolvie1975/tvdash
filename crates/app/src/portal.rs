//! Desktop integration: the system dark/light preference and keeping the
//! screen awake while video plays.
//!
//! - Linux: `org.freedesktop.portal.Settings` color-scheme and `org.freedesktop.portal.Inhibit`.
//! - Windows: the `AppsUseLightTheme` registry value and a `PowerRequestDisplayRequired` power request.
//! - Elsewhere: no-ops.

pub use imp::{IdleInhibit, watch_color_scheme};

#[cfg(target_os = "linux")]
mod imp {
    use futures_util::StreamExt;
    use tokio::sync::mpsc::UnboundedSender;
    use tracing::{debug, warn};
    use tvdash_core::AppEvent;
    use zbus::zvariant::OwnedValue;

    #[zbus::proxy(
        interface = "org.freedesktop.portal.Settings",
        default_service = "org.freedesktop.portal.Desktop",
        default_path = "/org/freedesktop/portal/desktop"
    )]
    trait PortalSettings {
        fn read_one(&self, namespace: &str, key: &str) -> zbus::Result<OwnedValue>;

        #[zbus(signal)]
        fn setting_changed(&self, namespace: String, key: String, value: OwnedValue) -> zbus::Result<()>;
    }

    /// XDG color-scheme: 1 = PreferDark, 2 = PreferLight, 0 = NoPreference.
    fn is_dark(val: &OwnedValue) -> Option<bool> {
        let code: u32 = val.downcast_ref().ok()?;
        Some(code != 2)
    }

    /// Read the initial system color scheme and watch for changes.
    pub async fn watch_color_scheme(events: UnboundedSender<AppEvent>) {
        let conn = match zbus::Connection::session().await {
            Ok(c) => c,
            Err(e) => {
                debug!(error = %e, "no session D-Bus for portal color-scheme");
                return;
            }
        };
        let proxy = match PortalSettingsProxy::new(&conn).await {
            Ok(p) => p,
            Err(e) => {
                debug!(error = %e, "no portal Settings proxy");
                return;
            }
        };

        if let Ok(val) = proxy.read_one("org.freedesktop.appearance", "color-scheme").await
            && let Some(dark) = is_dark(&val)
        {
            let _ = events.send(AppEvent::SystemColorScheme(dark));
        }

        let mut changes = match proxy.receive_setting_changed().await {
            Ok(s) => s,
            Err(e) => {
                warn!(error = %e, "couldn't subscribe to portal SettingChanged");
                return;
            }
        };

        while let Some(sig) = changes.next().await {
            let Ok(args) = sig.args() else { continue };
            if args.namespace == "org.freedesktop.appearance"
                && args.key == "color-scheme"
                && let Some(dark) = is_dark(&args.value)
            {
                let _ = events.send(AppEvent::SystemColorScheme(dark));
            }
        }
    }

    /// Inhibits GNOME's screen blanking/idle via `org.freedesktop.portal.Inhibit`
    /// while video is playing on the TV. Dropping it (or calling `release`) closes
    /// the portal request handle.
    pub struct IdleInhibit {
        conn: zbus::Connection,
        request_path: zbus::zvariant::OwnedObjectPath,
    }

    impl IdleInhibit {
        /// Request an idle inhibit (`flags = 8`). Returns `None` if the portal isn't available.
        pub async fn acquire(reason: &str) -> Option<Self> {
            let conn = zbus::Connection::session().await.ok()?;
            let mut options: std::collections::HashMap<&str, zbus::zvariant::Value<'_>> =
                std::collections::HashMap::new();
            options.insert("reason", zbus::zvariant::Value::from(reason));
            let reply = conn
                .call_method(
                    Some("org.freedesktop.portal.Desktop"),
                    "/org/freedesktop/portal/desktop",
                    Some("org.freedesktop.portal.Inhibit"),
                    "Inhibit",
                    &("", 8u32, options),
                )
                .await
                .ok()?;
            let request_path: zbus::zvariant::OwnedObjectPath = reply.body().deserialize().ok()?;
            debug!(path = %request_path, "portal idle inhibit acquired");
            Some(Self { conn, request_path })
        }

        pub async fn release(self) {
            let _ = self
                .conn
                .call_method(
                    Some("org.freedesktop.portal.Desktop"),
                    self.request_path.as_str(),
                    Some("org.freedesktop.portal.Request"),
                    "Close",
                    &(),
                )
                .await;
            debug!(path = %self.request_path, "portal idle inhibit released");
        }
    }
}

#[cfg(windows)]
mod imp {
    use std::time::Duration;

    use tokio::sync::mpsc::UnboundedSender;
    use tracing::debug;
    use tvdash_core::AppEvent;
    use windows_sys::Win32::{
        Foundation::{CloseHandle, ERROR_SUCCESS, HANDLE, INVALID_HANDLE_VALUE},
        System::{
            Power::{PowerClearRequest, PowerCreateRequest, PowerRequestDisplayRequired, PowerSetRequest},
            Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW},
            Threading::{POWER_REQUEST_CONTEXT_SIMPLE_STRING, REASON_CONTEXT, REASON_CONTEXT_0},
        },
    };

    /// How often the registry is re-read; Windows has no cheap async change signal.
    const POLL: Duration = Duration::from_secs(10);

    /// `POWER_REQUEST_CONTEXT_VERSION` from `minwinbase.h`.
    const POWER_REQUEST_CONTEXT_VERSION: u32 = 0;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// `HKCU\...\Themes\Personalize\AppsUseLightTheme`: 0 = dark, 1 = light.
    fn system_is_dark() -> Option<bool> {
        let key = wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
        let value = wide("AppsUseLightTheme");
        let mut data: u32 = 0;
        let mut size = std::mem::size_of::<u32>() as u32;
        // SAFETY: both strings are NUL-terminated and `data`/`size` describe a u32 buffer.
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                value.as_ptr(),
                RRF_RT_REG_DWORD,
                std::ptr::null_mut(),
                (&mut data as *mut u32).cast(),
                &mut size,
            )
        };
        (status == ERROR_SUCCESS).then_some(data == 0)
    }

    /// Send the system color scheme now and whenever it changes.
    pub async fn watch_color_scheme(events: UnboundedSender<AppEvent>) {
        let mut last = None;
        let mut tick = tokio::time::interval(POLL);
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            tick.tick().await;
            let dark = system_is_dark();
            if dark.is_some() && dark != last {
                last = dark;
                if events.send(AppEvent::SystemColorScheme(dark.unwrap_or(true))).is_err() {
                    return;
                }
            }
        }
    }

    /// Keeps the display on while video plays on the TV (a `PowerRequestDisplayRequired`
    /// power request, which isn't tied to a thread). Dropping it or calling `release`
    /// ends the request.
    pub struct IdleInhibit {
        /// The power request `HANDLE`, stored as an integer so the struct is `Send`.
        handle: isize,
    }

    impl IdleInhibit {
        pub async fn acquire(reason: &str) -> Option<Self> {
            let mut reason = wide(reason);
            let context = REASON_CONTEXT {
                Version: POWER_REQUEST_CONTEXT_VERSION,
                Flags: POWER_REQUEST_CONTEXT_SIMPLE_STRING,
                Reason: REASON_CONTEXT_0 { SimpleReasonString: reason.as_mut_ptr() },
            };
            // SAFETY: `context` and the string it points to outlive the call; Windows copies them.
            let handle: HANDLE = unsafe { PowerCreateRequest(&context) };
            if handle.is_null() || handle == INVALID_HANDLE_VALUE {
                debug!("PowerCreateRequest failed");
                return None;
            }
            // SAFETY: `handle` is a valid power request handle from PowerCreateRequest.
            if unsafe { PowerSetRequest(handle, PowerRequestDisplayRequired) } == 0 {
                // SAFETY: as above; closed once.
                unsafe { CloseHandle(handle) };
                debug!("PowerSetRequest failed");
                return None;
            }
            debug!("display-required power request set");
            Some(Self { handle: handle as isize })
        }

        pub async fn release(self) {
            drop(self);
        }
    }

    impl Drop for IdleInhibit {
        fn drop(&mut self) {
            let handle = self.handle as HANDLE;
            // SAFETY: the handle came from PowerCreateRequest and is cleared and closed exactly once.
            unsafe {
                PowerClearRequest(handle, PowerRequestDisplayRequired);
                CloseHandle(handle);
            }
            debug!("display-required power request cleared");
        }
    }
}

#[cfg(not(any(target_os = "linux", windows)))]
mod imp {
    use tokio::sync::mpsc::UnboundedSender;
    use tvdash_core::AppEvent;

    /// No system color-scheme source on this platform yet.
    pub async fn watch_color_scheme(_events: UnboundedSender<AppEvent>) {}

    /// No idle inhibit on this platform yet.
    pub struct IdleInhibit;

    impl IdleInhibit {
        pub async fn acquire(_reason: &str) -> Option<Self> {
            None
        }

        pub async fn release(self) {}
    }
}
