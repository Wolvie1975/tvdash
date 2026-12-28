//! An alphabetic, circular tray. Selection changes immediately, network requests
//! wait for the tray to rest, and a reply can only populate its own slide.
use std::{cell::RefCell, time::Duration};

use slint::{Model, Timer, TimerMode};
use tvdash_core::Command;

use super::*;
use crate::{BeamSlide, BeamSlot, CollectionCardData, Library, tint};
use crate::bridge::{collection_pages as data, library_pages};

#[derive(Default)]
struct Tray {
    cards: Vec<CollectionCardData>,
    index: usize,
    open: bool,
    timer: Timer,
    settled: bool,
    waiting: bool,
    fallback: String,
    wheel: f32,
}

thread_local! {
    static RT: RefCell<Tray> = RefCell::default();
}

pub(super) fn leave() {
    RT.with_borrow_mut(|t| {
        t.timer.stop();
        t.settled = false;
        t.waiting = false;
        t.wheel = 0.;
    });
}

fn sort_key(name: &str) -> String {
    let name = name.trim().to_lowercase();
    ["the ", "an ", "a "].iter().find_map(|a| name.strip_prefix(a).map(str::to_owned)).unwrap_or(name)
}

fn count(n: usize) -> String {
    format!("{n} {}", if n == 1 { "movie" } else { "movies" })
}

fn step(n: usize) -> f32 {
    // With even counts one side has an extra slot. Leave room for its outer edge.
    172. / (2 * (n.min(60) / 2) + 1) as f32
}

fn color(key: &str) -> slint::Color {
    let (_, hue) = data::artwork(key);
    tint::hsl(hue.degrees, 0.16 + hue.saturation * 0.55, 0.55)
}

fn slide(card: &CollectionCardData) -> BeamSlide {
    let (art, _) = data::artwork(&card.rating_key);
    BeamSlide {
        key: card.rating_key.clone(),
        title: card.title.clone(),
        meta: count(card.child_count.max(0) as usize).into(),
        cover: card.poster.clone(),
        art: art.unwrap_or_default(),
        tint: color(&card.rating_key),
    }
}

impl Tray {
    fn at(&self, delta: i32) -> &CollectionCardData {
        &self.cards[(self.index as i32 + delta).rem_euclid(self.cards.len() as i32) as usize]
    }

    fn schedule(&mut self, l: &LaptopWindow) {
        self.settled = false;
        self.waiting = false;
        self.fallback.clear();
        let weak = l.as_weak();
        self.timer.start(TimerMode::SingleShot, Duration::from_millis(250), move || {
            if let Some(l) = weak.upgrade() && l.global::<TvUi>().get_screen() == "collections"
                && crate::dashboards::current(&l).info().ui == INFO.ui
            {
                request(&l);
            }
        });
    }

    fn publish(&mut self, l: &LaptopWindow) -> Option<String> {
        let state = l.global::<BeamState>();
        let n = self.cards.len();
        let len = n.min(60) as i32;
        let slots: Vec<_> = (0..len).map(|i| {
            let offset = i - len / 2;
            BeamSlot { offset, tint: color(&self.at(offset).rating_key) }
        }).collect();
        if !state.get_tray().iter().eq(slots.iter().cloned()) {
            state.set_tray(ModelRc::new(VecModel::from(slots)));
        }
        state.set_tray_step(step(n));
        state.set_previous_slide(if n > 1 { slide(self.at(-1)) } else { BeamSlide::default() });
        state.set_following_slide(if n > 1 { slide(self.at(1)) } else { BeamSlide::default() });
        let mut current = slide(self.at(0));
        let mut can_play = self.at(0).child_count > 0;
        let mut next = String::new();
        let mut cards = Vec::new();
        if self.settled && let Some(mut preview) = data::preview(&current.key) {
            let movies = &mut preview.movies;
            movies.sort_by_key(|t| t.item.extra.year.unwrap_or(u32::MAX));
            let years = || movies.iter().filter_map(|t| t.item.extra.year);
            let span = match (years().min(), years().max()) {
                (Some(a), Some(b)) if a != b => format!(" · {a} – {b}"),
                (Some(a), _) => format!(" · {a}"),
                _ => String::new(),
            };
            current.meta = format!("{}{span} · {} watched", count(movies.len()), preview.watched).into();
            can_play = !movies.is_empty();
            let i = movies.iter().position(|t| Some(&t.item.id) == preview.next.as_ref()).unwrap_or(0);
            if let Some(t) = movies.get(i) {
                next.clone_from(&t.item.id);
                if current.art.size().width == 0 && t.item.extra.art.is_some() {
                    let ask = self.fallback != next;
                    self.fallback.clone_from(&next);
                    current.art = library_pages::art(l, &t.item, &[], ask).flatten().unwrap_or_default();
                }
                let first = i.saturating_sub(3).min(movies.len().saturating_sub(7));
                cards = movies.iter().skip(first).take(7).map(library::poster).collect();
            }
        }
        if !state.get_slide_movies().iter().eq(cards.iter().cloned()) {
            state.set_slide_movies(ModelRc::new(VecModel::from(cards)));
        }
        if !can_play { self.open = true; self.waiting = false; }
        state.set_slide_play(can_play);
        state.set_slide_next(next.as_str().into());
        state.set_slide(current);
        let id = if tv_nav::dock_focused() { "" } else if self.open { "open" } else { "play" };
        state.set_focus_id(id.into());
        tv_nav::set_focused_tile(l, self.index);
        if self.waiting && !next.is_empty() {
            self.waiting = false;
            return Some(next);
        }
        None
    }
}

fn request(l: &LaptopWindow) {
    let key = RT.with_borrow_mut(|t| {
        t.timer.stop();
        t.settled = true;
        t.cards.get(t.index).map(|c| c.rating_key.clone())
    });
    let Some(key) = key else { return };
    if data::artwork(&key).0.is_none() {
        library_pages::send(Command::PrefetchCollectionArt(key.to_string()));
    }
    l.global::<Library>().invoke_preview_collection(key);
    sync(l);
}

pub(super) fn sync(l: &LaptopWindow) {
    let lib = l.global::<Library>();
    let state = l.global::<BeamState>();
    let mut cards: Vec<_> = lib.get_collections().iter().collect();
    cards.sort_by_cached_key(|c| sort_key(&c.title));
    let play = RT.with_borrow_mut(|t| {
        if cards.is_empty() {
            *t = Tray::default();
            state.set_slide(BeamSlide::default());
            state.set_tray(ModelRc::default());
            state.set_focus_id("".into());
            return None;
        }
        let selected = t.cards.get(t.index).and_then(|old| cards.iter().position(|c| c.rating_key == old.rating_key));
        t.index = selected.unwrap_or(0);
        t.cards = cards;
        if selected.is_none() || (!t.settled && !t.timer.running()) {
            t.schedule(l);
        }
        if tv_nav::dock_focused() { t.waiting = false; }
        t.publish(l)
    });
    if let Some(key) = play { lib.invoke_play_key(key.into(), true); }
}

fn turn(l: &LaptopWindow, delta: i32) {
    RT.with_borrow_mut(|t| {
        let n = t.cards.len() as i32;
        if n <= 1 || delta % n == 0 { return; }
        t.index = (t.index as i32 + delta).rem_euclid(n) as usize;
        t.schedule(l);
        let state = l.global::<BeamState>();
        state.set_tray_turn(state.get_tray_turn().wrapping_add(delta.signum()));
    });
    sync(l);
}

pub(super) fn point(l: &LaptopWindow, id: &str, click: bool) {
    let state = l.global::<BeamState>();
    if state.get_slide().key.is_empty() { return; }
    if let Some(delta) = id.strip_prefix("turn:").and_then(|s| s.parse::<i32>().ok()) {
        if click {
            if tv_nav::dock_focused() { tv_nav::leave_dock(l); }
            turn(l, delta);
        }
        return;
    }
    if !matches!(id, "play" | "open") || (!click && state.get_focus_id() == id) { return; }
    if tv_nav::dock_focused() { tv_nav::leave_dock(l); }
    RT.with_borrow_mut(|t| { t.open = id == "open"; t.waiting = false; });
    sync(l);
    if !click { return; }
    let lib = l.global::<Library>();
    if id == "open" {
        lib.invoke_open_collection(state.get_slide().key);
    } else if !state.get_slide_next().is_empty() {
        lib.invoke_play_key(state.get_slide_next(), true);
    } else if state.get_slide_play() {
        RT.with_borrow_mut(|t| t.waiting = true);
        if !RT.with_borrow(|t| t.settled) { request(l); }
    }
}

pub(super) fn key(l: &LaptopWindow, text: &str) -> Option<bool> {
    let state = l.global::<BeamState>();
    if is_back(text) || state.get_slide().key.is_empty() { return Some(Beam.open_menu(l)); }
    if is_ok(text) {
        point(l, &state.get_focus_id(), true);
    } else if text.len() == 1 && text.as_bytes()[0].is_ascii_alphabetic() {
        let delta = RT.with_borrow(|t| t.cards.iter().position(|c| sort_key(&c.title).starts_with(&text.to_lowercase()))
            .map(|i| i as i32 - t.index as i32));
        if let Some(delta) = delta { turn(l, delta); }
    } else {
        match decode_dir(text)? {
            Dir::Left if state.get_focus_id() == "open" && state.get_slide_play() => point(l, "play", false),
            Dir::Right if state.get_focus_id() == "play" => point(l, "open", false),
            Dir::Up | Dir::Left => turn(l, -1),
            Dir::Down | Dir::Right => turn(l, 1),
        }
    }
    Some(true)
}

pub(super) fn wheel(l: &LaptopWindow, delta: f32) -> bool {
    if tv_nav::dock_focused() { return false; }
    let change = RT.with_borrow_mut(|t| {
        if t.wheel * delta < 0. { t.wheel = 0.; }
        t.wheel += delta;
        if t.wheel.abs() < 40. { return 0; }
        let change = if t.wheel > 0. { -1 } else { 1 };
        t.wheel = 0.;
        change
    });
    if change != 0 { turn(l, change); }
    true
}
