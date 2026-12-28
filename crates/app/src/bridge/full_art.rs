//! Backdrops sized to the display, for the title that fills the screen. The normal ones
//! (`UiState::backdrops`) show first, and stay when there is nothing sharper.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use slint::{ComponentHandle, Image};
use tokio::sync::mpsc::UnboundedSender;
use tvdash_core::Command;
use tvdash_core::models::{MediaItem, RgbaImage, SourceKind};

use super::{UiState, home, movie, to_image};
use crate::image_cache::{FULL_BACKDROP_CAP, FixedImageCache};
use crate::{LaptopWindow, LibraryLanding, ShowPageState, dashboards};

type Key = (SourceKind, String);

/// Ask again for one that never came (offline, or the server has nothing larger).
const RETRY_AFTER: Duration = Duration::from_secs(10 * 60);

#[derive(Default)]
pub(super) struct FullArt {
    images: FixedImageCache<Key, FULL_BACKDROP_CAP>,
    asked: HashMap<Key, Instant>,
    /// Home's title. Its art stays while others come and go.
    hero: Option<Key>,
}

impl FullArt {
    pub(super) fn get(&mut self, key: &Key) -> Option<Image> {
        self.images.get(key)
    }

    pub(super) fn peek(&self, key: &Key) -> Option<&Image> {
        self.images.peek(key)
    }

    pub(super) fn set_hero(&mut self, item: Option<&MediaItem>) {
        self.hero = item.map(|i| (i.source, i.id.clone()));
    }

    /// Fetch `item`'s backdrop at the window's size, if the dashboard shows it full screen.
    pub(super) fn ask(
        &mut self,
        laptop: &LaptopWindow,
        item: &MediaItem,
        tv_layout: bool,
        tx: Option<&UnboundedSender<Command>>,
    ) {
        let Some(tx) = tx else { return };
        if !tv_layout || !dashboards::current(laptop).sharp_backdrops() {
            return;
        }
        // Physical pixels, whatever the desktop's scale.
        let size = laptop.window().size();
        if size.width <= crate::controller::BACKDROP_W {
            return;
        }
        let key = (item.source, item.id.clone());
        self.asked.retain(|_, at| at.elapsed() < RETRY_AFTER);
        if self.images.contains(&key) || self.asked.contains_key(&key) {
            return;
        }
        self.asked.insert(key, Instant::now());
        let _ = tx.send(Command::LoadFullBackdrop { item: item.clone(), width: size.width, height: size.height });
    }

    fn store(&mut self, key: Key, image: Image) {
        if let Some(hero) = &self.hero {
            self.images.get(hero); // most recently used: the last to go
        }
        for gone in self.images.insert(key, image) {
            self.asked.remove(&gone);
        }
    }
}

/// It arrived: swap it in where its title is on screen, without another cross-fade.
pub(super) fn on_full_backdrop(
    s: &mut UiState,
    laptop: &LaptopWindow,
    source: SourceKind,
    item_id: String,
    image: &RgbaImage,
) {
    let key = (source, item_id);
    let img = to_image(image);
    s.full_art.store(key.clone(), img.clone());

    if s.full_art.hero.as_ref() == Some(&key) {
        home::refresh_home_state(s, laptop);
    }
    if s.lib_focused_key.as_ref() == Some(&key) {
        let ll = laptop.global::<LibraryLanding>();
        if ll.get_backdrop_show_b() {
            ll.set_backdrop_b(img.clone());
        } else {
            ll.set_backdrop_a(img.clone());
        }
        ll.set_has_backdrop(true);
    }
    let sp = laptop.global::<ShowPageState>();
    if sp.get_open() && sp.get_rating_key().as_str() == key.1 {
        sp.set_backdrop(img.clone());
        sp.set_has_backdrop(true);
    }
    movie::on_full_backdrop(s, laptop, &key, img);
}
