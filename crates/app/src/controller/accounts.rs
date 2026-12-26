//! Signing in and out.

use std::sync::Arc;

use tracing::{error, info, warn};
use tvdash_core::models::{AccountStatus, SignInState, SourceKind};
use tvdash_core::{secrets, AppEvent, SecretKey};
use tvdash_media::jellyfin::{Auth, JellyfinClient};
use tvdash_media::MediaError;
use tvdash_media::plex::{DiscoveredServer, PlexAccount, PlexClient};

use super::{Controller, Internal, PLEX_PIN_POLL, QUICK_CONNECT_POLL, QUICK_CONNECT_TIMEOUT};

impl Controller {
    pub(super) async fn init_jellyfin(&mut self) {
        let cfg = &self.config.jellyfin;
        match (read_secret(SecretKey::JellyfinToken).await, cfg.user_id.is_empty()) {
            (Some(token), false) => {
                let auth = Auth { token, user_id: cfg.user_id.clone() };
                match JellyfinClient::new(&cfg.server_url, &cfg.device_id, Some(auth)) {
                    Ok(c) => self.jellyfin = Some(Arc::new(c)),
                    Err(e) => {
                        self.emit(AppEvent::Account(SourceKind::Jellyfin, AccountStatus::Unreachable(e.to_string())))
                    }
                }
            }
            _ => self.emit(AppEvent::Account(SourceKind::Jellyfin, AccountStatus::NotSetUp)),
        }
    }

    pub(super) async fn init_plex(&mut self) {
        let cfg = &self.config.plex;
        match (read_secret(SecretKey::PlexToken).await, cfg.server_url.is_empty()) {
            (Some(token), false) => match PlexClient::new(&cfg.server_url, &token, &cfg.client_id) {
                Ok(c) => self.plex = Some(Arc::new(c)),
                Err(e) => self.emit(AppEvent::Account(SourceKind::Plex, AccountStatus::Unreachable(e.to_string()))),
            },
            _ => self.emit(AppEvent::Account(SourceKind::Plex, AccountStatus::NotSetUp)),
        }
    }

    pub(super) async fn init_tautulli(&mut self) {
        let url = self.config.tautulli.url.trim().to_owned();
        if url.is_empty() {
            self.tautulli = None;
            self.emit(AppEvent::Tautulli { configured: false, url: String::new() });
            return;
        }
        let key = tokio::task::spawn_blocking(|| secrets::get(SecretKey::TautulliApiKey))
            .await
            .ok()
            .and_then(|r| r.ok())
            .flatten()
            .unwrap_or_default();
        self.tautulli = tvdash_media::tautulli::TautulliClient::new(&url, &key).ok();
        self.emit(AppEvent::Tautulli { configured: self.tautulli.is_some(), url });
    }

    pub(super) async fn set_tautulli(&mut self, url: String, api_key: String) {
        let url = url.trim().trim_end_matches('/').to_owned();
        let api_key = api_key.trim().to_owned();
        self.update_config(|c| c.tautulli.url = url.clone());
        if !api_key.is_empty() {
            let k = api_key.clone();
            let _ = tokio::task::spawn_blocking(move || secrets::set(SecretKey::TautulliApiKey, &k)).await;
        }
        self.init_tautulli().await;
        self.init_events().await;
        self.toast(if self.tautulli.is_some() { "Tautulli saved" } else { "Tautulli URL saved (API key needed)" });
    }

    pub(super) async fn clear_tautulli(&mut self) {
        self.tautulli = None;
        self.update_config(|c| c.tautulli.url.clear());
        let _ = tokio::task::spawn_blocking(|| secrets::delete(SecretKey::TautulliApiKey)).await;
        self.emit(AppEvent::Tautulli { configured: false, url: String::new() });
        self.toast("Tautulli disconnected");
    }

    // ── Accounts ────────────────────────────────────────────────────

    pub(super) async fn sign_out(&mut self, kind: SourceKind) {
        if let Some(task) = self.sign_in.remove(&kind) {
            task.abort();
        }
        if self.playback.as_ref().is_some_and(|p| p.status.item.source == kind) {
            self.stop_playback().await;
        }
        let key = match kind {
            SourceKind::Jellyfin => SecretKey::JellyfinToken,
            SourceKind::Plex => SecretKey::PlexToken,
        };
        if let Err(e) = tokio::task::spawn_blocking(move || secrets::delete(key)).await.unwrap_or(Ok(())) {
            warn!(error = %e, "couldn't remove token from the keyring");
        }
        match kind {
            SourceKind::Jellyfin => {
                self.jellyfin = None;
                self.update_config(|c| c.jellyfin.user_id.clear());
            }
            SourceKind::Plex => {
                self.plex = None;
                self.update_config(|c| c.plex.server_url.clear());
            }
        }
        self.watch.forget(kind);
        info!(source = kind.label(), "signed out");
        self.emit(AppEvent::Server(kind, None));
        self.emit(AppEvent::ContinueWatching(kind, Vec::new()));
        self.emit(AppEvent::RecentlyAdded(kind, Vec::new()));
        self.emit(AppEvent::Account(kind, AccountStatus::NotSetUp));
        self.poll_sessions();
        self.toast(format!("Signed out of {}", kind.label()));
    }

    pub(super) fn jellyfin_password(&mut self, username: String, password: String) {
        let cfg = self.config.jellyfin.clone();
        self.spawn_sign_in(
            SourceKind::Jellyfin,
            |_| async move {
                let client = JellyfinClient::new(&cfg.server_url, &cfg.device_id, None).map_err(|e| e.to_string())?;
                client.authenticate_by_name(&username, &password).await.map_err(|e| match e {
                    MediaError::Unauthorized => "wrong username or password".into(),
                    e => e.to_string(),
                })
            },
            Internal::JellyfinSignedIn,
        );
    }

    /// Run a sign-in flow for `kind`, replacing one already running. Reports
    /// Starting, passes `flow` a callback that shows a code, then hands success
    /// back to the controller as `done(..)` or reports the failure.
    pub(super) fn spawn_sign_in<T, Fut>(
        &mut self,
        kind: SourceKind,
        flow: impl FnOnce(Box<dyn Fn(String) + Send + Sync>) -> Fut,
        done: fn(T) -> Internal,
    ) where
        T: Send + 'static,
        Fut: Future<Output = Result<T, String>> + Send + 'static,
    {
        if let Some(old) = self.sign_in.remove(&kind) {
            old.abort();
        }
        let (events, internal) = (self.events.clone(), self.internal.clone());
        let send = move |s| {
            let _ = events.send(AppEvent::SignIn(kind, s));
        };
        send(SignInState::Starting);
        let show = send.clone();
        let flow = flow(Box::new(move |code| show(SignInState::Code(code))));
        let task = tokio::spawn(async move {
            match flow.await {
                Ok(v) => {
                    let _ = internal.send(done(v));
                }
                Err(e) => {
                    warn!(source = kind.label(), error = %e, "sign-in failed");
                    send(SignInState::Failed(e));
                }
            }
        });
        self.sign_in.insert(kind, task);
    }

    // ── Sign-in ─────────────────────────────────────────────────────

    pub(super) async fn on_jellyfin_signed_in(&mut self, auth: Auth) {
        self.sign_in.remove(&SourceKind::Jellyfin);
        let token = auth.token.clone();
        let stored = tokio::task::spawn_blocking(move || secrets::set(SecretKey::JellyfinToken, &token)).await;
        if !matches!(stored, Ok(Ok(()))) {
            error!(?stored, "couldn't store the Jellyfin token in the keyring");
            self.toast("Signed in, but the token couldn't be saved to the keyring");
        }
        let user_id = auth.user_id.clone();
        self.update_config(|c| c.jellyfin.user_id = user_id);
        let cfg = &self.config.jellyfin;
        match JellyfinClient::new(&cfg.server_url, &cfg.device_id, Some(auth)) {
            Ok(c) => {
                self.jellyfin = Some(Arc::new(c));
                info!("Jellyfin signed in");
                self.emit(AppEvent::SignIn(SourceKind::Jellyfin, SignInState::Done));
                self.emit(AppEvent::Server(SourceKind::Jellyfin, Some(self.config.jellyfin.server_url.clone())));
                self.emit(AppEvent::Account(SourceKind::Jellyfin, AccountStatus::Connected));
                self.refresh();
            }
            Err(e) => self.emit(AppEvent::SignIn(SourceKind::Jellyfin, SignInState::Failed(e.to_string()))),
        }
    }

    pub(super) async fn on_plex_signed_in(&mut self, account_token: String, server: DiscoveredServer) {
        self.sign_in.remove(&SourceKind::Plex);
        // Owned servers use the account token; shared ones get their own. Keep the
        // one that works against this server.
        let token = if server.access_token.is_empty() { account_token } else { server.access_token.clone() };
        let to_store = token.clone();
        if !matches!(
            tokio::task::spawn_blocking(move || secrets::set(SecretKey::PlexToken, &to_store)).await,
            Ok(Ok(()))
        ) {
            error!("couldn't store the Plex token in the keyring");
            self.toast("Signed in, but the token couldn't be saved to the keyring");
        }
        let url = server.url.clone();
        self.update_config(|c| c.plex.server_url = url);
        match PlexClient::new(&server.url, &token, &self.config.plex.client_id) {
            Ok(c) => {
                self.plex = Some(Arc::new(c));
                info!(server = %server.name, url = %server.url, "Plex signed in");
                self.emit(AppEvent::SignIn(SourceKind::Plex, SignInState::Done));
                self.emit(AppEvent::Server(SourceKind::Plex, Some(server.url.clone())));
                self.emit(AppEvent::Account(SourceKind::Plex, AccountStatus::Connected));
                self.toast(format!("Plex server: {}", server.name));
                self.refresh();
            }
            Err(e) => self.emit(AppEvent::SignIn(SourceKind::Plex, SignInState::Failed(e.to_string()))),
        }
    }
}

pub(super) fn account_status(e: &MediaError) -> AccountStatus {
    match e {
        MediaError::Unauthorized => AccountStatus::Expired,
        other => AccountStatus::Unreachable(other.to_string()),
    }
}

pub(super) async fn jellyfin_quick_connect(
    server_url: &str,
    device_id: &str,
    show_code: impl Fn(String),
) -> tvdash_media::Result<Auth> {
    let client = JellyfinClient::new(server_url, device_id, None)?;
    let qc = client.quick_connect_initiate().await?;
    show_code(qc.code.clone());
    let deadline = tokio::time::Instant::now() + QUICK_CONNECT_TIMEOUT;
    loop {
        tokio::time::sleep(QUICK_CONNECT_POLL).await;
        if client.quick_connect_approved(&qc.secret).await? {
            break;
        }
        if tokio::time::Instant::now() > deadline {
            return Err(MediaError::Protocol("the code expired — try again".into()));
        }
    }
    client.authenticate_with_quick_connect(&qc.secret).await
}

pub(super) async fn plex_pin_sign_in(
    account_url: &str,
    client_id: &str,
    show_code: impl Fn(String),
) -> tvdash_media::Result<(String, DiscoveredServer)> {
    let account = PlexAccount::new(account_url, client_id)?;
    let pin = account.create_pin().await?;
    show_code(pin.code.clone());
    let deadline = tokio::time::Instant::now() + pin.expires_in;
    let token = loop {
        tokio::time::sleep(PLEX_PIN_POLL).await;
        if let Some(token) = account.check_pin(pin.id).await? {
            break token;
        }
        if tokio::time::Instant::now() > deadline {
            return Err(MediaError::Protocol("the code expired — try again".into()));
        }
    };
    let server = account.discover(&token).await?;
    Ok((token, server))
}

async fn read_secret(key: SecretKey) -> Option<String> {
    match tokio::task::spawn_blocking(move || secrets::get(key)).await {
        Ok(Ok(v)) => v,
        Ok(Err(e)) => {
            warn!(key = key.as_str(), error = %e, "couldn't read from the keyring");
            None
        }
        Err(e) => {
            warn!(error = %e, "keyring task failed");
            None
        }
    }
}
