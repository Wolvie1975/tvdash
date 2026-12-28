//! Posters, backdrops and artwork, and what the screensaver draws from them.

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use tokio::sync::mpsc::UnboundedSender;
use tracing::warn;
use tvdash_core::AppEvent;
use tvdash_core::models::{MediaItem, RgbaImage, SourceKind};
use tvdash_media::{MediaError, MediaSource};

use super::{Controller, LARGE_POSTER_HEIGHT, POSTER_HEIGHT, SAVER_POSTER_HEIGHT};

/// Backdrops for cards and pages. 16:9 art comes out at 1300 × 731.
pub(crate) const BACKDROP_W: u32 = 1300;
const BACKDROP_H: u32 = 660;

/// Largest backdrop to keep: 4K.
const FULL_BACKDROP_MAX: (u32, u32) = (3840, 2160);

/// The display is above 1440p.
static LARGE_POSTERS: AtomicBool = AtomicBool::new(false);

/// Returns whether that changed anything.
pub(super) fn set_large_posters(on: bool) -> bool {
    LARGE_POSTERS.swap(on, Ordering::Relaxed) != on
}

/// How high to ask for `item`'s poster. Cast photos are shown small everywhere.
fn poster_height(item: &MediaItem) -> u32 {
    if LARGE_POSTERS.load(Ordering::Relaxed) && !item.id.starts_with("person:") {
        LARGE_POSTER_HEIGHT
    } else {
        POSTER_HEIGHT
    }
}

impl Controller {
    pub(super) fn load_saver_pool(&self, generation: u64, size: usize) {
        let pool_size = size.max(1);
        self.saver_generation.fetch_max(generation, Ordering::Relaxed);
        let Some(plex) = self.plex.clone() else {
            self.emit(AppEvent::SaverPool { generation, items: Vec::new() });
            return;
        };
        let events = self.events.clone();
        let saver_gen = self.saver_generation.clone();

        tokio::spawn(async move {
            let sections: Vec<_> =
                plex.sections().await.unwrap_or_default().into_iter().filter(|s| s.kind == "movie").collect();
            if sections.is_empty() {
                let _ = events.send(AppEvent::SaverPool { generation, items: Vec::new() });
                return;
            }
            let counts: Vec<u32> = sections.iter().map(|s| s.item_count).collect();
            let shares = section_shares(&counts, pool_size);

            let mut seen = HashSet::new();
            let mut items = Vec::with_capacity(pool_size);
            for (sec, share) in sections.iter().zip(shares) {
                if share == 0 {
                    continue;
                }
                if saver_gen.load(Ordering::Relaxed) > generation {
                    return;
                }
                // Ask a little extra so filtering out movies missing poster/runtime still reaches `share`.
                let ask = (share + (share / 4).max(4)) as u32;
                let fetched = match plex.random_movies(&sec.key, ask).await {
                    Ok(v) => v,
                    Err(e) => {
                        warn!(section = %sec.key, error = %e, "saver random movies failed");
                        continue;
                    }
                };
                for m in fetched {
                    if m.kind == tvdash_core::models::MediaKind::Movie
                        && m.poster.is_some()
                        && m.duration_ms.unwrap_or(0) > 0
                        && seen.insert(m.id.clone())
                    {
                        items.push(m);
                    }
                }
            }
            {
                use rand::seq::SliceRandom;
                items.shuffle(&mut rand::thread_rng());
            }
            items.truncate(pool_size);
            if saver_gen.load(Ordering::Relaxed) > generation {
                return;
            }
            // Fallback (F1/F2): if random list omitted directors/summary, enrich via items_by_keys.
            let need_enrich = items.iter().all(|m| m.extra.directors.is_empty())
                || items.iter().all(|m| m.summary.as_deref().unwrap_or("").is_empty());
            if need_enrich && !items.is_empty() {
                let keys: Vec<String> = items.iter().map(|m| m.id.clone()).collect();
                let mut by_id = std::collections::HashMap::new();
                for chunk in keys.chunks(40) {
                    if saver_gen.load(Ordering::Relaxed) > generation {
                        return;
                    }
                    if let Ok(full) = plex.items_by_keys(chunk).await {
                        for it in full {
                            by_id.insert(it.id.clone(), it);
                        }
                    }
                }
                for m in &mut items {
                    if let Some(full) = by_id.remove(&m.id) {
                        if m.summary.as_deref().unwrap_or("").is_empty() {
                            m.summary = full.summary;
                        }
                        if m.extra.directors.is_empty() {
                            m.extra.directors = full.extra.directors;
                        }
                        if m.extra.collections.is_empty() {
                            m.extra.collections = full.extra.collections;
                        }
                        if m.extra.characters.is_empty() {
                            m.extra.characters = full.extra.characters;
                        }
                        if m.extra.cast.is_empty() {
                            m.extra.cast = full.extra.cast;
                        }
                        if m.extra.genres.is_empty() {
                            m.extra.genres = full.extra.genres;
                        }
                        if m.extra.content_rating.is_none() {
                            m.extra.content_rating = full.extra.content_rating;
                        }
                    }
                }
            }
            let _ = events.send(AppEvent::SaverPool { generation, items: items.clone() });

            static SAVER_POSTER_SEM: std::sync::LazyLock<tokio::sync::Semaphore> =
                std::sync::LazyLock::new(|| tokio::sync::Semaphore::new(4));
            let source: Arc<dyn MediaSource> = plex;
            for item in items {
                let (source, events, saver_gen) = (source.clone(), events.clone(), saver_gen.clone());
                tokio::spawn(async move {
                    let Ok(_permit) = SAVER_POSTER_SEM.acquire().await else { return };
                    if saver_gen.load(Ordering::Relaxed) > generation {
                        return;
                    }
                    let decoded = match source.poster(&item, SAVER_POSTER_HEIGHT).await {
                        Ok(bytes) => tokio::task::spawn_blocking(move || decode(&bytes)).await.ok().flatten(),
                        Err(e) => {
                            warn!(title = %item.title, error = %e, "saver poster fetch failed");
                            None
                        }
                    };
                    if saver_gen.load(Ordering::Relaxed) > generation {
                        return;
                    }
                    if let Some(image) = decoded {
                        let _ = events.send(AppEvent::SaverPoster { generation, item_id: item.id, image });
                    }
                });
            }
        });
    }

    pub(super) fn load_saver_art(&self, generation: u64, item: MediaItem) {
        self.saver_generation.fetch_max(generation, Ordering::Relaxed);
        let Some(plex) = self.plex.clone() else {
            self.emit(AppEvent::SaverArt {
                generation,
                item_id: item.id,
                backdrop: None,
                mosaics: Vec::new(),
                item: None,
            });
            return;
        };
        let events = self.events.clone();
        let saver_gen = self.saver_generation.clone();

        tokio::spawn(async move {
            static SAVER_ART_SEM: std::sync::LazyLock<tokio::sync::Semaphore> =
                std::sync::LazyLock::new(|| tokio::sync::Semaphore::new(4));
            let Ok(_permit) = SAVER_ART_SEM.acquire().await else { return };
            if saver_gen.load(Ordering::Relaxed) > generation {
                return;
            }
            let source: Arc<dyn MediaSource> = plex.clone();
            let decoded = match source.backdrop(&item, 1920, 1080, true).await {
                Ok(bytes) => tokio::task::spawn_blocking(move || decode_saver_art(&bytes)).await.ok().flatten(),
                Err(e) => {
                    warn!(title = %item.title, error = %e, "saver backdrop fetch failed");
                    None
                }
            };
            // Spec F1: if `/all?sort=random` omitted Genre or Role, fetch full metadata for this movie.
            let enriched = if decoded.is_some()
                && (item.extra.genres.is_empty()
                    || item.extra.cast.is_empty()
                    || item.summary.as_deref().unwrap_or("").is_empty())
            {
                plex.items_by_keys(std::slice::from_ref(&item.id)).await.ok().and_then(|mut v| v.pop())
            } else {
                None
            };
            if saver_gen.load(Ordering::Relaxed) > generation {
                return;
            }
            let (backdrop, mosaics) = match decoded {
                Some((bd, mos)) => (Some(bd), mos),
                None => (None, Vec::new()),
            };
            let _ = events.send(AppEvent::SaverArt { generation, item_id: item.id, backdrop, mosaics, item: enriched });
        });
    }

    pub(super) fn fetch_artwork(&self, item: MediaItem, backdrop: bool) {
        if item.source != SourceKind::Plex {
            self.toast("Artwork editing is only available for Plex items");
            return;
        }
        let Some(plex) = self.plex.as_ref() else {
            self.toast("Plex isn't connected");
            return;
        };
        let admin = match plex.admin() {
            Ok(admin) => admin,
            Err(error) => {
                self.toast(format!("Plex admin API isn't available: {error}"));
                return;
            }
        };
        let events = self.events.clone();
        tokio::spawn(async move {
            let result = async {
                let choices = if backdrop { admin.backs(&item.id).await? } else { admin.posters(&item.id).await? };
                let mut output = Vec::with_capacity(choices.len());
                for choice in choices {
                    let image_key = choice.thumb.as_deref().unwrap_or(&choice.key);
                    let bytes = admin.artwork_thumbnail(image_key, backdrop).await?;
                    let image = tokio::task::spawn_blocking(move || decode(&bytes))
                        .await
                        .map_err(|error| MediaError::Protocol(format!("decoding artwork thumbnail: {error}")))?
                        .ok_or_else(|| MediaError::Protocol("couldn't decode artwork thumbnail".into()))?;
                    output.push(tvdash_core::models::ArtworkChoice {
                        key: choice.key,
                        provider: choice.provider.unwrap_or_else(|| "Plex".into()),
                        selected: choice.selected,
                        image: Some(image),
                    });
                }
                Ok::<_, MediaError>(output)
            }
            .await
            .map_err(|error| error.to_string());
            let _ = events.send(AppEvent::ArtworkChoices { item_id: item.id, backdrop, result });
        });
    }

    pub(super) async fn set_artwork(&self, item: MediaItem, key: &str, backdrop: bool) {
        let Some(plex) = self.plex.as_ref() else {
            self.toast("Plex isn't connected");
            return;
        };
        let admin = match plex.admin() {
            Ok(admin) => admin,
            Err(error) => {
                self.toast(format!("Plex admin API isn't available: {error}"));
                return;
            }
        };
        let result =
            if backdrop { admin.set_backdrop(&item.id, key).await } else { admin.set_poster(&item.id, key).await };
        match result {
            Ok(()) => {
                self.toast(if backdrop { "Backdrop updated" } else { "Poster updated" });
                self.refresh();
                if !backdrop && let Some(source) = self.source_for(SourceKind::Plex) {
                    let events = self.events.clone();
                    let item_id = item.id.clone();
                    let id = item.id.clone();
                    let plex = plex.clone();
                    tokio::spawn(async move {
                        match plex.item(&id).await {
                            Ok(Some(updated)) => match source.poster(&updated, poster_height(&updated)).await {
                                Ok(bytes) => match tokio::task::spawn_blocking(move || decode_poster(&bytes)).await {
                                    Ok(Some(image)) => {
                                        let _ =
                                            events.send(AppEvent::Poster { source: SourceKind::Plex, item_id, image });
                                    }
                                    Ok(None) => warn!(item = %id, "couldn't decode updated poster"),
                                    Err(error) => warn!(error = %error, "poster decode task failed"),
                                },
                                Err(error) => warn!(error = %error, "couldn't reload updated poster"),
                            },
                            Ok(None) => warn!(item = %id, "Plex returned no metadata after changing poster"),
                            Err(error) => warn!(error = %error, "couldn't reload item after changing poster"),
                        }
                    });
                }
            }
            Err(error) => self.toast(format!("Couldn't update artwork: {error}")),
        }
    }
}

/// Cast and crew photos are fetched like posters, under `person:<url>`.
pub(super) fn photo_items<'a>(people: impl Iterator<Item = &'a tvdash_core::events::Person>) -> Vec<MediaItem> {
    people
        .filter_map(|p| p.thumb.as_ref().map(|url| (p, url)))
        .map(|(p, url)| MediaItem {
            source: SourceKind::Plex,
            id: format!("person:{url}"),
            kind: tvdash_core::models::MediaKind::Other,
            title: p.name.clone(),
            subtitle: None,
            episode_label: None,
            duration_ms: None,
            resume_ms: None,
            poster: Some(url.clone()),
            summary: None,
            extra: Default::default(),
        })
        .collect()
}

pub(super) fn collection_poster_items(collections: &[tvdash_core::models::CollectionInfo]) -> Vec<MediaItem> {
    collections
        .iter()
        .filter(|c| c.thumb.is_some())
        .map(|c| MediaItem {
            source: SourceKind::Plex,
            id: c.rating_key.clone(),
            kind: tvdash_core::models::MediaKind::Other,
            title: c.title.clone(),
            subtitle: None,
            episode_label: None,
            duration_ms: None,
            resume_ms: None,
            poster: c.thumb.clone(),
            summary: None,
            extra: Default::default(),
        })
        .collect()
}

pub(super) fn fetch_posters(
    source: Arc<dyn MediaSource>,
    items: Vec<MediaItem>,
    requested: Arc<Mutex<HashSet<(SourceKind, String)>>>,
    events: UnboundedSender<AppEvent>,
) {
    static POSTER_SEM: std::sync::LazyLock<tokio::sync::Semaphore> =
        std::sync::LazyLock::new(|| tokio::sync::Semaphore::new(4));

    for item in items.into_iter().filter(|i| i.poster.is_some()) {
        let key = (item.source, item.id.clone());
        if !requested.lock().unwrap().insert(key.clone()) {
            continue;
        }
        let (source, requested, events) = (source.clone(), requested.clone(), events.clone());
        tokio::spawn(async move {
            let Ok(_permit) = POSTER_SEM.acquire().await else { return };
            let decoded = loop {
                let height = poster_height(&item);
                let decoded = match source.poster(&item, height).await {
                    Ok(bytes) => tokio::task::spawn_blocking(move || decode_poster(&bytes)).await.ok().flatten(),
                    Err(e) => {
                        warn!(title = %item.title, error = %e, "poster fetch failed");
                        None
                    }
                };
                // The size changed meanwhile: this one must not replace the right one.
                if height == poster_height(&item) {
                    break decoded;
                }
            };
            match decoded {
                Some(image) => {
                    let _ = events.send(AppEvent::Poster { source: item.source, item_id: item.id, image });
                }
                None => {
                    requested.lock().unwrap().remove(&key); // retry on next refresh
                }
            }
        });
    }
}

pub(super) fn fetch_backdrops(
    source: Arc<dyn MediaSource>,
    items: Vec<MediaItem>,
    requested: Arc<Mutex<HashSet<(SourceKind, String)>>>,
    events: UnboundedSender<AppEvent>,
) {
    static BD_SEM: std::sync::LazyLock<tokio::sync::Semaphore> =
        std::sync::LazyLock::new(|| tokio::sync::Semaphore::new(4));

    for item in items {
        if item.extra.art.is_none() && item.poster.is_none() {
            continue;
        }
        let key = (item.source, item.id.clone());
        if !requested.lock().unwrap().insert(key.clone()) {
            continue;
        }
        let (source, requested, events) = (source.clone(), requested.clone(), events.clone());
        tokio::spawn(async move {
            let Ok(_permit) = BD_SEM.acquire().await else { return };
            // The server's art, else TMDB's backdrop, else the poster blurred.
            let art = match source.backdrop(&item, BACKDROP_W, BACKDROP_H, true).await {
                Ok(bytes) => Some(bytes),
                Err(_) => crate::watch::tmdb_backdrop(&item, crate::watch::BACKDROP_SIZE).await,
            };
            let decoded = match art {
                Some(bytes) => tokio::task::spawn_blocking(move || decode(&bytes)).await.ok().flatten(),
                None => match source.poster(&item, 450).await {
                    Ok(bytes) => tokio::task::spawn_blocking(move || decode_blurred(&bytes)).await.ok().flatten(),
                    Err(_) => None,
                },
            };
            match decoded {
                Some(image) => {
                    let _ = events.send(AppEvent::Backdrop { source: item.source, item_id: item.id, image });
                }
                None => {
                    requested.lock().unwrap().remove(&key);
                }
            }
        });
    }
}

/// `item`'s backdrop at `w` × `h` (4K at most). Nothing is sent when there is none larger than
/// the normal one, which then stays.
pub(super) fn fetch_full_backdrop(
    source: Arc<dyn MediaSource>,
    item: MediaItem,
    (w, h): (u32, u32),
    events: UnboundedSender<AppEvent>,
) {
    // One at a time: decoding 4K takes a lot of memory.
    static FULL_SEM: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(1);
    let (w, h) = (w.min(FULL_BACKDROP_MAX.0), h.min(FULL_BACKDROP_MAX.1));
    tokio::spawn(async move {
        let Ok(_permit) = FULL_SEM.acquire().await else { return };
        let bytes = match source.backdrop(&item, w, h, false).await {
            Ok(bytes) => Some(bytes),
            Err(_) => crate::watch::tmdb_backdrop(&item, crate::watch::BACKDROP_ORIGINAL).await,
        };
        let Some(bytes) = bytes else { return };
        let image = tokio::task::spawn_blocking(move || decode_covering(&bytes, w, h)).await.ok().flatten();
        if let Some(image) = image.filter(|i| i.width > BACKDROP_W) {
            let _ = events.send(AppEvent::FullBackdrop { source: item.source, item_id: item.id, image });
        }
    });
}

/// Decode, and shrink to the smallest size that still covers `w` × `h`. Never enlarges.
pub(crate) fn decode_covering(bytes: &[u8], w: u32, h: u32) -> Option<RgbaImage> {
    let img = image::load_from_memory(bytes).ok()?;
    let scale = (w as f64 / img.width() as f64).max(h as f64 / img.height() as f64);
    let img = if scale < 1.0 {
        let to = |n: u32| ((n as f64 * scale).round() as u32).max(1);
        img.resize_exact(to(img.width()), to(img.height()), image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let rgba = img.into_rgba8();
    Some(RgbaImage { width: rgba.width(), height: rgba.height(), pixels: rgba.into_raw() })
}

/// A poster, or an episode's still or an extra's picture: those cover the poster's box, so they come
/// much wider than they're shown. They keep the normal height.
fn decode_poster(bytes: &[u8]) -> Option<RgbaImage> {
    let image = decode(bytes)?;
    if image.width <= image.height || image.height <= POSTER_HEIGHT {
        return Some(image);
    }
    let width = (image.width as u64 * POSTER_HEIGHT as u64 / image.height as u64) as u32;
    let wide = image::RgbaImage::from_raw(image.width, image.height, image.pixels)?;
    let small = image::imageops::resize(&wide, width, POSTER_HEIGHT, image::imageops::FilterType::Triangle);
    Some(RgbaImage { width: small.width(), height: small.height(), pixels: small.into_raw() })
}

pub(crate) fn decode_blurred(bytes: &[u8]) -> Option<RgbaImage> {
    let img = image::load_from_memory(bytes).ok()?;
    let small = img.thumbnail(320, 320);
    let blurred = image::imageops::blur(&small, 16.0);
    Some(RgbaImage { width: blurred.width(), height: blurred.height(), pixels: blurred.into_raw() })
}

pub(crate) fn decode_sports_logo(bytes: &[u8]) -> Option<RgbaImage> {
    let img = image::load_from_memory(bytes).ok()?;
    let resized = if img.width() > 128 || img.height() > 128 {
        img.resize(128, 128, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let rgba = resized.to_rgba8();
    Some(RgbaImage { width: rgba.width(), height: rgba.height(), pixels: rgba.into_raw() })
}

pub(crate) fn decode(bytes: &[u8]) -> Option<RgbaImage> {
    match image::load_from_memory(bytes) {
        Ok(img) => {
            let rgba = img.to_rgba8();
            Some(RgbaImage { width: rgba.width(), height: rgba.height(), pixels: rgba.into_raw() })
        }
        Err(e) => {
            warn!(error = %e, "poster decode failed");
            None
        }
    }
}

/// Split `total` across movie sections proportionally to `counts` (largest-remainder),
/// falling back to an even split when all counts are zero.
pub(crate) fn section_shares(counts: &[u32], total: usize) -> Vec<usize> {
    let n = counts.len();
    if n == 0 || total == 0 {
        return vec![0; n];
    }
    let sum: u64 = counts.iter().map(|&c| c as u64).sum();
    if sum == 0 {
        let base = total / n;
        let rem = total % n;
        return (0..n).map(|i| base + usize::from(i < rem)).collect();
    }
    let mut shares = vec![0usize; n];
    let mut remainders = Vec::with_capacity(n);
    let mut used = 0usize;
    for (i, &c) in counts.iter().enumerate() {
        let num = c as u64 * total as u64;
        let q = (num / sum) as usize;
        let r = num % sum;
        shares[i] = q;
        used += q;
        remainders.push((r, i));
    }
    remainders.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    for &(_, i) in remainders.iter().take(total.saturating_sub(used)) {
        shares[i] += 1;
    }
    shares
}

/// Box-average `src` down to `dst_w × dst_h` RGBA8 pixels.
pub(crate) fn box_mosaic(src: &RgbaImage, dst_w: u32, dst_h: u32) -> RgbaImage {
    if src.width == 0 || src.height == 0 || dst_w == 0 || dst_h == 0 {
        return RgbaImage { width: dst_w, height: dst_h, pixels: vec![0; (dst_w * dst_h * 4) as usize] };
    }
    let sw = src.width as u64;
    let sh = src.height as u64;
    let dw = dst_w as u64;
    let dh = dst_h as u64;
    let mut pixels = Vec::with_capacity((dst_w * dst_h * 4) as usize);
    for dy in 0..dh {
        let y0 = (dy * sh / dh) as u32;
        let y1 = (((dy + 1) * sh) / dh).max(y0 as u64 + 1).min(sh) as u32;
        for dx in 0..dw {
            let x0 = (dx * sw / dw) as u32;
            let x1 = (((dx + 1) * sw) / dw).max(x0 as u64 + 1).min(sw) as u32;
            let (mut r, mut g, mut b, mut a) = (0u64, 0u64, 0u64, 0u64);
            for y in y0..y1 {
                let row = (y * src.width) as usize;
                for x in x0..x1 {
                    let off = (row + x as usize) * 4;
                    r += src.pixels[off] as u64;
                    g += src.pixels[off + 1] as u64;
                    b += src.pixels[off + 2] as u64;
                    a += src.pixels[off + 3] as u64;
                }
            }
            let count = ((x1 - x0) * (y1 - y0)) as u64;
            pixels.push((r / count) as u8);
            pixels.push((g / count) as u8);
            pixels.push((b / count) as u8);
            pixels.push((a / count) as u8);
        }
    }
    RgbaImage { width: dst_w, height: dst_h, pixels }
}

/// Decode a 1920×1080 backdrop and build the 4 Guess mosaics (16×9, 32×18, 64×36, 128×72).
pub(crate) fn decode_saver_art(bytes: &[u8]) -> Option<(RgbaImage, Vec<RgbaImage>)> {
    let backdrop = decode(bytes)?;
    let m128 = box_mosaic(&backdrop, 128, 72);
    let m64 = box_mosaic(&m128, 64, 36);
    let m32 = box_mosaic(&m64, 32, 18);
    let m16 = box_mosaic(&m32, 16, 9);
    Some((backdrop, vec![m16, m32, m64, m128]))
}

#[cfg(test)]
mod tests {
    use super::{decode_covering, decode_poster};

    fn png(w: u32, h: u32) -> Vec<u8> {
        let mut out = std::io::Cursor::new(Vec::new());
        image::RgbImage::new(w, h).write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    }

    #[test]
    fn large_posters_stay_large_and_wide_stills_do_not() {
        let size = |w, h| decode_poster(&png(w, h)).map(|i| (i.width, i.height));
        assert_eq!(size(540, 810), Some((540, 810)));
        assert_eq!(size(1440, 810), Some((853, 480)));
        assert_eq!(size(853, 480), Some((853, 480)));
        assert!(decode_poster(b"not an image").is_none());
    }

    #[test]
    fn full_backdrops_shrink_to_cover_and_never_grow() {
        let size = |w, h| decode_covering(&png(w, h), 256, 144).map(|i| (i.width, i.height));
        assert_eq!(size(384, 216), Some((256, 144)));
        // Taller than 16:9: the width still covers.
        assert_eq!(size(512, 384), Some((256, 192)));
        assert_eq!(size(128, 72), Some((128, 72)));
        assert!(decode_covering(b"not an image", 256, 144).is_none());
    }
}
