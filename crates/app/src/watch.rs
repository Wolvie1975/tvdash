//! Where to watch, owned by the controller: the TMDB client and token, the
//! availability cache, the library's TMDB IDs, service logos for the tiles.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use tokio::{
    sync::{Semaphore, mpsc::UnboundedSender},
    task::{JoinHandle, JoinSet},
};
use tracing::{debug, info, warn};
use tvdash_core::{
    AppEvent, SecretKey,
    config::{StreamingSite, expand_home},
    events::Service,
    models::{AccountStatus, MediaItem, MediaKind, RgbaImage, SourceKind},
    secrets,
};
use tvdash_discover::{Cache, Endpoints, LibraryKey, Offers, Tmdb, TmdbError};
use tvdash_media::MediaSource;

use crate::controller::{Internal, decode};

/// How often the library's TMDB IDs are re-read.
const LIBRARY_EVERY: Duration = Duration::from_secs(30 * 60);
const POSTER_SIZE: &str = "w185";
/// 780 × 439.
const WIDE_SIZE: &str = "w780";

type Library = Arc<Mutex<HashMap<SourceKind, HashMap<LibraryKey, MediaItem>>>>;

/// Backdrops from TMDB for titles the server has none for: the client and the
/// library's TMDB IDs, shared with the backdrop fetch (None without a token).
static ART: Mutex<Option<(Arc<Tmdb>, Library)>> = Mutex::new(None);
pub const BACKDROP_SIZE: &str = "w1280";
/// As uploaded, up to 3840 × 2160.
pub const BACKDROP_ORIGINAL: &str = "original";

/// A movie's or show's backdrop from TMDB, matched by TMDB ID when the library
/// has it, else by title and year. None without a token or a match.
pub async fn tmdb_backdrop(item: &MediaItem, size: &str) -> Option<Vec<u8>> {
    let is_tv = match item.kind {
        MediaKind::Movie => false,
        MediaKind::Series => true,
        _ => return None,
    };
    let (tmdb, library) = ART.lock().unwrap().clone()?;
    let id = library
        .lock()
        .unwrap()
        .get(&item.source)
        .and_then(|m| m.iter().find(|((tv, _), i)| *tv == is_tv && i.id == item.id).map(|((_, id), _)| *id));
    let path = match id {
        Some(id) => tmdb.backdrop_path(is_tv, id).await,
        None => tmdb.find_backdrop(is_tv, &item.title, item.extra.year).await,
    };
    let path = match path {
        Ok(Some(p)) => p,
        Ok(None) => return None,
        Err(e) => {
            debug!(title = %item.title, error = %e, "no TMDB backdrop");
            return None;
        }
    };
    tmdb.image(size, &path).await.ok()
}

pub struct Watch {
    events: UnboundedSender<AppEvent>,
    /// Back to the controller: provider IDs matched for sites that had none.
    internal: Option<UnboundedSender<Internal>>,
    pub(crate) endpoints: Endpoints,
    /// Token to use instead of the keyring (tests).
    pub(crate) token_override: Option<String>,
    tmdb: Option<Arc<Tmdb>>,
    cache: Option<Arc<Cache>>,
    library: Library,
    library_built: Option<Instant>,
    search: Option<JoinHandle<()>>,
}

impl Watch {
    pub fn new(events: UnboundedSender<AppEvent>, cache_path: Option<PathBuf>) -> Self {
        let cache = cache_path.and_then(|p| match Cache::open(&p) {
            Ok(c) => Some(Arc::new(c)),
            Err(e) => {
                warn!(path = %p.display(), error = %e, "no Where to watch cache");
                None
            }
        });
        Self {
            events,
            internal: None,
            endpoints: Endpoints::default(),
            token_override: None,
            tmdb: None,
            cache,
            library: Library::default(),
            library_built: None,
            search: None,
        }
    }

    pub fn set_internal(&mut self, internal: UnboundedSender<Internal>) {
        self.internal = Some(internal);
    }

    /// Swap the client, keeping the backdrop fetch's copy in step.
    fn set_tmdb(&mut self, tmdb: Option<Arc<Tmdb>>) {
        *ART.lock().unwrap() = tmdb.clone().map(|t| (t, self.library.clone()));
        self.tmdb = tmdb;
    }

    fn emit(&self, e: AppEvent) {
        let _ = self.events.send(e);
    }

    /// Pick up the stored token; fetch tile logos if there is one.
    pub async fn init(&mut self, sites: &[StreamingSite]) {
        let token = match self.token_override.clone() {
            Some(t) => Some(t),
            None => {
                tokio::task::spawn_blocking(|| secrets::get(SecretKey::TmdbToken).ok().flatten()).await.ok().flatten()
            }
        };
        match token.filter(|t| !t.trim().is_empty()) {
            Some(t) => {
                self.set_tmdb(Some(Arc::new(Tmdb::new(&t, self.endpoints.clone()))));
                self.emit(AppEvent::Tmdb(AccountStatus::Connected));
                self.logos(sites);
            }
            None => {
                self.emit(AppEvent::Tmdb(AccountStatus::NotSetUp));
                self.logos(sites); // logo overrides only
            }
        }
    }

    /// Check a token with TMDB, then store it (empty = remove).
    pub async fn set_token(&mut self, token: String, sites: &[StreamingSite]) {
        let token = token.trim().to_owned();
        if token.is_empty() {
            let _ = tokio::task::spawn_blocking(|| secrets::delete(SecretKey::TmdbToken)).await;
            self.set_tmdb(None);
            self.emit(AppEvent::Tmdb(AccountStatus::NotSetUp));
            self.logos(sites); // only the overrides are left
            return;
        }
        let tmdb = Tmdb::new(&token, self.endpoints.clone());
        if let Err(e) = tmdb.check().await {
            let why = match e {
                TmdbError::Unauthorized => "TMDB didn't accept that token. Use the API Read Access Token.".into(),
                e => e.to_string(),
            };
            self.emit(AppEvent::Tmdb(AccountStatus::Unreachable(why)));
            return;
        }
        if self.token_override.is_none() {
            let t = token.clone();
            match tokio::task::spawn_blocking(move || secrets::set(SecretKey::TmdbToken, &t)).await {
                Ok(Ok(())) => {}
                Ok(Err(e)) => {
                    self.emit(AppEvent::Tmdb(AccountStatus::Unreachable(format!("couldn't save it: {e}"))));
                    return;
                }
                Err(e) => warn!(error = %e, "keyring task failed"),
            }
        }
        info!("TMDB token saved");
        self.set_tmdb(Some(Arc::new(tmdb)));
        self.emit(AppEvent::Tmdb(AccountStatus::Connected));
        self.emit(AppEvent::Toast("TMDB connected: Where to watch is ready".into()));
        self.logos(sites);
    }

    /// Re-read every source's TMDB IDs (at most every 30 min unless `force`).
    pub fn refresh_library(&mut self, sources: Vec<Arc<dyn MediaSource>>, force: bool) {
        if self.tmdb.is_none() || (!force && self.library_built.is_some_and(|t| t.elapsed() < LIBRARY_EVERY)) {
            return;
        }
        self.library_built = Some(Instant::now());
        for source in sources {
            let library = self.library.clone();
            tokio::spawn(async move {
                let kind = source.kind();
                match source.tmdb_library().await {
                    Ok(items) => {
                        let map: HashMap<LibraryKey, MediaItem> = items
                            .into_iter()
                            .filter(|(_, i)| matches!(i.kind, MediaKind::Movie | MediaKind::Series))
                            .map(|(id, i)| ((i.kind == MediaKind::Series, id), i))
                            .collect();
                        debug!(source = kind.label(), titles = map.len(), "library TMDB IDs");
                        library.lock().unwrap().insert(kind, map);
                    }
                    Err(e) => warn!(source = kind.label(), error = %e, "couldn't read library TMDB IDs"),
                }
            });
        }
    }

    /// Forget a signed-out source's titles.
    pub fn forget(&mut self, kind: SourceKind) {
        self.library.lock().unwrap().remove(&kind);
    }

    fn library_snapshot(&self) -> HashMap<LibraryKey, MediaItem> {
        let lib = self.library.lock().unwrap();
        lib.get(&SourceKind::Plex).map(|m| m.iter().map(|(k, v)| (*k, v.clone())).collect()).unwrap_or_default()
    }

    /// Search and rank; results are re-sent as availability arrives.
    pub fn search(&mut self, query: String, sites: Vec<StreamingSite>) {
        if let Some(old) = self.search.take() {
            old.abort();
        }
        let query = query.trim().to_owned();
        if query.is_empty() {
            return;
        }
        let Some(tmdb) = self.tmdb.clone() else {
            let error = Some("Add your TMDB token in Settings › Accounts to use Where to watch.".into());
            self.emit(AppEvent::WatchResults { query, hits: Vec::new(), error });
            return;
        };
        let (events, cache, library) = (self.events.clone(), self.cache.clone(), self.library_snapshot());
        self.search = Some(tokio::spawn(async move {
            let hits = match tmdb.search(&query).await {
                Ok(h) => {
                    let note = format!("search “{query}”: {} results", h.len());
                    let _ = events.send(AppEvent::Health { service: Service::Tmdb, result: Ok(note) });
                    h
                }
                Err(e) => {
                    let _ = events.send(AppEvent::Health { service: Service::Tmdb, result: Err(e.to_string()) });
                    let status = if matches!(e, TmdbError::Unauthorized) {
                        AccountStatus::Expired
                    } else {
                        AccountStatus::Connected
                    };
                    let _ = events.send(AppEvent::Tmdb(status));
                    let _ = events.send(AppEvent::WatchResults { query, hits: Vec::new(), error: Some(e.to_string()) });
                    return;
                }
            };
            let mut offers: Vec<Option<Offers>> = vec![None; hits.len()];
            let send = |offers: &[Option<Offers>]| {
                let mut ranked: Vec<_> = hits
                    .iter()
                    .zip(offers)
                    .map(|(h, o)| (h.rank, tvdash_discover::watch_hit(h, o.as_ref(), &sites, &library)))
                    .collect();
                tvdash_discover::rank(&mut ranked);
                let hits = ranked.into_iter().map(|(_, h)| h).collect();
                let _ = events.send(AppEvent::WatchResults { query: query.clone(), hits, error: None });
            };
            send(&offers);

            // Posters and wide art, each one after another in the background.
            for (wide, size) in [(false, POSTER_SIZE), (true, WIDE_SIZE)] {
                let (tmdb, events) = (tmdb.clone(), events.clone());
                let wanted: Vec<_> = hits
                    .iter()
                    .filter_map(|h| {
                        let path = if wide { &h.backdrop_path } else { &h.poster_path };
                        Some((h.tmdb_id, h.is_tv, path.clone()?))
                    })
                    .collect();
                tokio::spawn(async move {
                    for (tmdb_id, is_tv, path) in wanted {
                        if let Some(image) = tmdb.image(size, &path).await.ok().and_then(|b| decode(&b)) {
                            let _ = events.send(AppEvent::WatchPoster { tmdb_id, is_tv, wide, image });
                        }
                    }
                });
            }

            // Availability, a few at a time; each answer moves its title into a group.
            let limit = Arc::new(Semaphore::new(tvdash_discover::CONCURRENCY));
            let mut set = JoinSet::new();
            for (i, h) in hits.iter().enumerate() {
                let (tmdb, cache, limit) = (tmdb.clone(), cache.clone(), limit.clone());
                let (is_tv, id) = (h.is_tv, h.tmdb_id);
                set.spawn(async move {
                    let _permit = limit.acquire_owned().await;
                    (i, tmdb.availability(cache.as_deref(), is_tv, id).await)
                });
            }
            while let Some(Ok((i, result))) = set.join_next().await {
                offers[i] = Some(result.unwrap_or_else(|e| {
                    warn!(error = %e, "availability lookup failed");
                    Offers::default()
                }));
                send(&offers);
            }
        }));
    }

    /// Load each site's local `logo` file override if set (bundled SVGs in
    /// `assets/logos/` are used otherwise), and match TMDB provider IDs for
    /// Where to watch when a site has none.
    pub fn logos(&self, sites: &[StreamingSite]) {
        let (events, cache, sites) = (self.events.clone(), self.cache.clone(), sites.to_vec());
        let (tmdb, internal) = (self.tmdb.clone(), self.internal.clone());
        tokio::spawn(async move {
            let providers = match &tmdb {
                None => Vec::new(),
                Some(tmdb) => match tmdb.providers(cache.as_deref()).await {
                    Ok(p) => p,
                    Err(e) => {
                        warn!(error = %e, "couldn't load the TMDB provider list");
                        let _ = events.send(AppEvent::Health { service: Service::Tmdb, result: Err(e.to_string()) });
                        Vec::new()
                    }
                },
            };
            let fills: Vec<(String, Vec<u32>)> = sites
                .iter()
                .filter(|s| s.tmdb_providers.is_empty())
                .filter_map(|s| {
                    let ids: Vec<u32> =
                        tvdash_discover::match_providers(&s.name, &providers).iter().map(|p| p.provider_id).collect();
                    (!ids.is_empty()).then(|| (s.name.clone(), ids))
                })
                .collect();
            if !fills.is_empty()
                && let Some(tx) = &internal
            {
                // The controller saves them and asks for logos again.
                let _ = tx.send(Internal::FillProviders(fills));
                return;
            }
            let mut logos = Vec::new();
            for site in sites {
                if let Some(file) = &site.logo
                    && let Some(img) = logo_file(&expand_home(file)).await
                {
                    logos.push((site.name, img));
                }
            }
            let _ = events.send(AppEvent::SiteLogos(logos));
        });
    }

    /// Provider IDs for a site name (the editor's Find button).
    pub fn find_providers(&self, name: String) {
        let Some(tmdb) = self.tmdb.clone() else {
            self.emit(AppEvent::Toast("Add your TMDB token in Settings › Accounts first.".into()));
            return;
        };
        let (events, cache) = (self.events.clone(), self.cache.clone());
        tokio::spawn(async move {
            match tmdb.providers(cache.as_deref()).await {
                Ok(list) => {
                    let found = tvdash_discover::match_providers(&name, &list);
                    let ids = found.iter().map(|p| p.provider_id).collect();
                    let names = found.iter().map(|p| p.provider_name.clone()).collect();
                    let _ = events.send(AppEvent::ProviderMatches { name, ids, names });
                }
                Err(e) => {
                    let _ = events.send(AppEvent::Toast(format!("Couldn't load TMDB's providers: {e}")));
                }
            }
        });
    }
}

/// A site's own logo file (`logo = "…"` in the config).
async fn logo_file(path: &Path) -> Option<RgbaImage> {
    match tokio::fs::read(path).await {
        Ok(bytes) => decode(&bytes),
        Err(e) => {
            warn!(path = %path.display(), error = %e, "couldn't read the logo file");
            None
        }
    }
}
