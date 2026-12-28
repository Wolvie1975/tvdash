//! The picture behind a page, and the posters on it.

use std::cell::RefCell;
use std::time::Duration;

use slint::{ComponentHandle, Timer, TimerMode};
use tvdash_core::events::Command;
use tvdash_core::models::MediaItem;

use crate::bridge::library_pages::{self as data, Title};
use crate::{LaptopWindow, WindowsState};

/// Rest on a title before its picture appears.
const ART_AFTER: Duration = Duration::from_millis(250);

#[derive(Default)]
struct Art {
    /// The page the picture is behind.
    page: &'static str,
    /// The title the picture is of, or will be, and the ones beside it.
    item: Option<MediaItem>,
    near: Vec<MediaItem>,
    /// Focus rested on it: its picture shows as soon as it's there.
    settled: bool,
    timer: Timer,
}

thread_local! {
    static ART: RefCell<Art> = RefCell::default();
    /// Posters last asked for.
    static ASKED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// `page` is on screen: the picture of another page goes.
pub(super) fn page(laptop: &LaptopWindow, page: &'static str) {
    if ART.with_borrow_mut(|a| std::mem::replace(&mut a.page, page) != page) {
        clear(laptop);
    }
}

fn clear(laptop: &LaptopWindow) {
    ART.with_borrow_mut(|a| {
        a.item = None;
        a.timer.stop();
    });
    laptop.global::<WindowsState>().set_has_art(false);
}

/// The picture follows title `at` once focus rests on it.
pub(super) fn follow(laptop: &LaptopWindow, titles: &[Title], at: usize) {
    let Some(item) = titles.get(at).map(|t| t.item.clone()) else { return clear(laptop) };
    let near = [at.checked_sub(1), Some(at + 1)].into_iter().flatten().filter_map(|i| titles.get(i));
    let near = near.map(|t| t.item.clone()).collect();
    let old = ART.with_borrow_mut(|a| {
        a.near = near;
        a.item.as_ref().map(|i| ((i.source, &i.id) == (item.source, &item.id), a.settled))
    });
    match old {
        Some((true, false)) => {}
        // It may have arrived.
        Some((true, true)) => show(laptop, false),
        _ => {
            let weak = laptop.as_weak();
            ART.with_borrow_mut(|a| {
                (a.item, a.settled) = (Some(item), false);
                a.timer.start(TimerMode::SingleShot, ART_AFTER, move || {
                    if let Some(l) = weak.upgrade() {
                        show(&l, true);
                    }
                });
            });
            // Nothing is there to keep until then.
            if old.is_none() {
                show(laptop, true);
            }
        }
    }
}

/// `ask` fetches it when it isn't there, and those of the titles beside it.
fn show(laptop: &LaptopWindow, ask: bool) {
    let Some((item, near)) = ART.with_borrow_mut(|a| {
        a.settled = true;
        a.timer.stop();
        Some((a.item.clone()?, a.near.clone()))
    }) else {
        return;
    };
    let ws = laptop.global::<WindowsState>();
    let Some(art) = data::art(laptop, &item, &near, ask) else { return };
    ws.set_has_art(art.is_some());
    if let Some(art) = art {
        ws.set_art(art);
    }
}

/// Ask for the posters that aren't there. Only for what's on screen or next: a page can have more
/// titles than the cache holds.
pub(super) fn ask_posters<'a>(titles: impl Iterator<Item = &'a Title>) {
    let missing: Vec<MediaItem> = titles.filter(|t| t.poster.is_none()).map(|t| t.item.clone()).collect();
    let ids: Vec<String> = missing.iter().map(|i| i.id.clone()).collect();
    let new = ASKED.with_borrow_mut(|a| {
        let new = !ids.is_empty() && *a != ids;
        *a = ids;
        new
    });
    if new {
        data::send(Command::FetchPosters(missing));
    }
}
