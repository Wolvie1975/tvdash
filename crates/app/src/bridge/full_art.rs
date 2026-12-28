//! Backdrops sized to the display, for the title that fills the screen. The normal ones
//! (`UiState::backdrops`) show first, and stay when there is nothing sharper.

use std::cell::RefCell;
use std::collections::HashMap;
use std::time::{Duration, Instant};

use slint::{ComponentHandle, Image, Timer, TimerMode};
use tokio::sync::mpsc::UnboundedSender;
use tvdash_core::Command;
use tvdash_core::models::{MediaItem, RgbaImage, SourceKind};

use super::{STATE, UiState, home, movie, to_image};
use crate::image_cache::{FULL_BACKDROP_CAP, FixedImageCache};
use crate::{Browse, LaptopWindow, LibraryLanding, ShowPageState};

type Key = (SourceKind, String);

/// Ask again for one that never came (offline, or the server has nothing larger).
const RETRY_AFTER: Duration = Duration::from_secs(10 * 60);

/// Rest on a title this long before its large backdrop is fetched.
const REST: Duration = Duration::from_millis(400);

thread_local! {
    static RESTING: RefCell<(Option<Key>, Timer)> = RefCell::default();
}

/// Focus is on `item`, on a page that changes its art without waiting. Safe to call on every sync.
pub fn rest_on(laptop: &LaptopWindow, item: &MediaItem) {
    let key = (item.source, item.id.clone());
    let (weak, item) = (laptop.as_weak(), item.clone());
    RESTING.with_borrow_mut(|(on, timer)| {
        if timer.running() && on.as_ref() == Some(&key) {
            return;
        }
        *on = Some(key);
        timer.start(TimerMode::SingleShot, REST, move || {
            if let Some(l) = weak.upgrade() {
                STATE.with_borrow_mut(|s| s.full_art.ask(&l, &item, s.cmd_tx.as_ref()));
            }
        });
    });
}

/// The large backdrop of `item`, if it's here.
pub fn sharp(item: &MediaItem) -> Option<Image> {
    STATE.with(|cell| cell.try_borrow().ok()?.full_art.peek(&(item.source, item.id.clone())).cloned())
}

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

    /// Fetch `item`'s backdrop at the window's size, once.
    pub(super) fn ask(
        &mut self,
        laptop: &LaptopWindow,
        item: &MediaItem,
        tx: Option<&UnboundedSender<Command>>,
    ) {
        let Some(tx) = tx else { return };
        // With two screens this window is the control panel, without full-screen art.
        if crate::tv_nav::current(laptop) != tvdash_core::Layout::Tv {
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
    let browse = laptop.global::<Browse>();
    if browse.get_preview_key().as_str() == key.1 {
        browse.set_preview_art(img.clone());
    }
    let sp = laptop.global::<ShowPageState>();
    if sp.get_open() && sp.get_rating_key().as_str() == key.1 {
        sp.set_backdrop(img.clone());
        sp.set_has_backdrop(true);
    }
    movie::on_full_backdrop(s, laptop, &key, img);
}
