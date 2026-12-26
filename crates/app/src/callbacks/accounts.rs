//! Accounts, first start, the Plex server and artwork.

use slint::ComponentHandle;
use tracing::warn;
use tvdash_core::Command;
use tvdash_core::models::SourceKind;

use crate::{bridge, Accounts, Artwork, LaptopWindow, Library, Nav, Server, Setup};
use super::parse_source;

pub(super) fn wire_server(laptop: &LaptopWindow, send: impl Fn(Command) + Clone + 'static) {
    let server = laptop.global::<Server>();

    let s = send.clone();
    server.on_open(move || {
        s(Command::ServerRefresh { refresh_libraries: true });
        s(Command::ServerRefreshActivities);
    });

    let s = send.clone();
    server.on_refresh(move || s(Command::ServerRefresh { refresh_libraries: false }));

    let s = send.clone();
    server.on_refresh_activities(move || s(Command::ServerRefreshActivities));

    let s = send.clone();
    server.on_cancel_activity(move |uuid| s(Command::ServerCancelActivity(uuid.to_string())));

    let s = send.clone();
    server.on_terminate(move |session_id, reason| {
        s(Command::ServerTerminate { session_id: session_id.to_string(), reason: reason.to_string() })
    });

    let s = send.clone();
    server.on_scan_all(move || s(Command::ServerScan { index: None }));

    let s = send.clone();
    server.on_scan_section(move |index| s(Command::ServerScan { index: Some(index as usize) }));
}

pub(super) fn wire_artwork(laptop: &LaptopWindow, send: impl Fn(Command) + Clone + 'static) {
    let artwork = laptop.global::<Artwork>();
    let weak_request = laptop.as_weak();
    let s = send.clone();
    artwork.on_request(move |backdrop| {
        let Some(laptop) = weak_request.upgrade() else { return };
        let Some(item) = bridge::selected() else { return };
        let artwork = laptop.global::<Artwork>();
        artwork.set_open(true);
        artwork.set_backdrop(backdrop);
        artwork.set_loading(true);
        artwork.set_error("".into());
        s(Command::FetchArtwork { item, backdrop });
    });

    let weak_set = laptop.as_weak();
    let s = send.clone();
    artwork.on_set(move |key| {
        let Some(laptop) = weak_set.upgrade() else { return };
        let Some(item) = bridge::selected() else { return };
        let backdrop = laptop.global::<Artwork>().get_backdrop();
        laptop.global::<Artwork>().set_open(false);
        s(Command::SetArtwork { item, key: key.to_string(), backdrop });
    });

    let weak_refresh = laptop.as_weak();
    let s = send.clone();
    artwork.on_refresh(move || {
        if let Some(item) = bridge::selected() {
            if let Some(laptop) = weak_refresh.upgrade() {
                laptop.global::<Library>().set_metadata_refreshing(true);
            }
            s(Command::RefreshMetadata(item));
        }
    });

    let weak_close = laptop.as_weak();
    artwork.on_close(move || {
        if let Some(laptop) = weak_close.upgrade() {
            laptop.global::<Artwork>().set_open(false);
        }
    });
}

pub(super) fn wire_accounts(laptop: &LaptopWindow, send: impl Fn(Command) + Clone + 'static) {
    let acc = laptop.global::<Accounts>();

    let s = send.clone();
    acc.on_action(move |id, action| {
        let cmd = match (id.as_str(), action.as_str(), parse_source(&id)) {
            (_, "sign-in", Some(kind)) => Command::SignIn(kind),
            (_, "sign-out", Some(kind)) => Command::SignOut(kind),
            (_, "cancel", Some(kind)) => Command::CancelSignIn(kind),
            (_, "retry", _) => Command::Refresh,
            ("tmdb", "remove", _) => Command::SetTmdbToken(String::new()),
            ("tautulli", "remove", _) => Command::ClearTautulli,
            ("events", "remove", _) => Command::SetEventsPassword(None),
            _ => {
                warn!(%id, %action, "unknown account action");
                return;
            }
        };
        s(cmd);
    });

    let (weak, s) = (laptop.as_weak(), send.clone());
    acc.on_submit(move |id, value| {
        if id == "tmdb" && !value.trim().is_empty() {
            s(Command::SetTmdbToken(value.to_string()));
        } else if id == "jellyfin" {
            let url = value.trim().trim_end_matches('/').to_string();
            if url.starts_with("http://") || url.starts_with("https://") {
                s(Command::JellyfinServer(url));
                if let Some(l) = weak.upgrade() {
                    l.global::<Accounts>().set_editing("".into());
                }
            } else if let Some(l) = weak.upgrade() {
                l.global::<Accounts>().set_edit_error("Enter a URL starting with http:// or https://".into());
            }
        } else if id == "tautulli" {
            let trimmed = value.trim();
            if let Some((url, key)) = trimmed.split_once('|').or_else(|| trimmed.split_once(' ')) {
                let url = url.trim().to_string();
                let api_key = key.trim().to_string();
                if !url.is_empty() && !api_key.is_empty() {
                    s(Command::SetTautulli { url, api_key });
                    if let Some(l) = weak.upgrade() {
                        l.global::<Accounts>().set_editing("".into());
                    }
                }
            } else if let Some(l) = weak.upgrade() {
                l.global::<Accounts>().set_edit_error("Enter: http://host:8181 | API_KEY".into());
            }
        } else if id == "events" {
            let pw = value.trim().to_string();
            if !pw.is_empty() {
                s(Command::SetEventsPassword(Some(pw)));
                if let Some(l) = weak.upgrade() {
                    l.global::<Accounts>().set_editing("".into());
                }
            } else if let Some(l) = weak.upgrade() {
                l.global::<Accounts>().set_edit_error("Enter the SQL Server password".into());
            }
        }
    });

    let s = send.clone();
    acc.on_open_site(move |i| s(Command::OpenSite(i as usize)));

    let s = send.clone();
    acc.on_clear_profile(move || s(Command::ClearBrowserProfile));

    let weak = laptop.as_weak();
    acc.on_run_setup(move || {
        if let Some(l) = weak.upgrade() {
            crate::setup::start(&l);
        }
    });
}

pub(super) fn wire_setup(laptop: &LaptopWindow, send: impl Fn(Command) + Clone + 'static) {
    let setup = laptop.global::<Setup>();

    let (weak, s) = (laptop.as_weak(), send.clone());
    setup.on_sign_in(move |source| {
        let Some(kind) = parse_source(&source) else { return };
        if kind == SourceKind::Jellyfin
            && let Some(l) = weak.upgrade()
        {
            s(Command::JellyfinServer(l.global::<Setup>().get_jellyfin_url().to_string()));
        }
        s(Command::SignIn(kind));
    });

    let s = send.clone();
    setup.on_cancel(move |source| {
        if let Some(kind) = parse_source(&source) {
            s(Command::CancelSignIn(kind));
        }
    });

    let (weak, s) = (laptop.as_weak(), send.clone());
    setup.on_jellyfin_password(move |username, password| {
        if let Some(l) = weak.upgrade() {
            s(Command::JellyfinServer(l.global::<Setup>().get_jellyfin_url().to_string()));
        }
        s(Command::JellyfinPassword { username: username.to_string(), password: password.to_string() });
    });

    let weak = laptop.as_weak();
    setup.on_finish(move || {
        send(Command::SetupFinished);
        if let Some(l) = weak.upgrade() {
            l.global::<Nav>().set_page("home".into());
        }
    });
}
