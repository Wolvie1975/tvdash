//! Browse all. A row belongs to exactly one letter, even when the row is short.
//! Keep only two visible rows and one faded preview row in the Slint model.
use std::{cell::RefCell, time::Duration};
use slint::{Model, Timer, TimerMode};
use tvdash_core::{Command, models::MediaItem};

use super::*;
use crate::{BeamPoster, Library, bridge::{self, browse::{self as data, LETTERS, Sequence}}, format};

const COLS: usize = 5;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Row {
    letter: usize,
    offset: usize,
}

impl Row {
    fn len(self, seq: &Sequence) -> usize {
        seq.counts[self.letter].saturating_sub(self.offset).min(COLS)
    }

    fn next(self, seq: &Sequence) -> Option<Self> {
        if self.offset + COLS < seq.counts[self.letter] {
            return Some(Self { offset: self.offset + COLS, ..self });
        }
        // All is a standalone sample. Never join it to the alphabet.
        if self.letter == 0 { return None; }
        let letter = (self.letter + 1..LETTERS.len()).find(|&i| seq.counts[i] > 0)?;
        Some(Self { letter, offset: 0 })
    }

    fn previous(self, seq: &Sequence, start: usize) -> Option<Self> {
        if self.offset > 0 {
            return Some(Self { offset: self.offset - COLS, ..self });
        }
        let letter = (start..self.letter).rev().find(|&i| seq.counts[i] > 0)?;
        Some(Self { letter, offset: (seq.counts[letter] - 1) / COLS * COLS })
    }

    fn item(self, seq: &Sequence, col: usize) -> Option<&MediaItem> {
        seq.pages[self.letter].as_ref()?.get(self.offset + col)
    }
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Focus {
    #[default]
    Grid,
    Fan,
    Movies,
    Tv,
    Back,
}

#[derive(Default)]
struct Browser {
    focus: Focus,
    // The first row after an explicit jump goes up to the media switch.
    start: usize,
    row: Row,
    second: bool,
    col: usize,
    // The fan leads the list by 250 ms while turning.
    letter: usize,
    timer: Timer,
    wheel: f32,
    asked: Vec<String>,
}

thread_local! {
    static RT: RefCell<Browser> = RefCell::default();
}

impl Browser {
    fn rows(&self, seq: &Sequence) -> [Option<Row>; 3] {
        let top = if self.second { self.row.previous(seq, self.start).unwrap_or(self.row) } else { self.row };
        let next = top.next(seq);
        [Some(top), next, next.and_then(|r| r.next(seq))]
    }

    fn jump(&mut self) {
        self.timer.stop();
        if self.row.letter == self.letter { return; }
        self.start = self.letter;
        self.row = Row { letter: self.letter, offset: 0 };
        self.second = false;
        self.col = 0;
    }

    fn move_row(&mut self, seq: &Sequence, down: bool, tv: bool) {
        let next = if down { self.row.next(seq) } else { self.row.previous(seq, self.start) };
        if let Some(row) = next {
            self.row = row;
            self.letter = row.letter;
            self.col = self.col.min(row.len(seq).saturating_sub(1));
            self.second = down;
        } else {
            self.focus = if down { Focus::Fan } else if tv { Focus::Tv } else { Focus::Movies };
        }
    }

    fn focus_id(&self) -> String {
        match self.focus {
            Focus::Grid => format!("card:{}", usize::from(self.second) * COLS + self.col),
            Focus::Fan => "fan".into(),
            Focus::Movies => "movies".into(),
            Focus::Tv => "tv".into(),
            Focus::Back => "back".into(),
        }
    }
}

pub(super) fn active(l: &LaptopWindow) -> bool {
    l.global::<BeamState>().get_browsing()
}

fn is_tv(l: &LaptopWindow) -> bool {
    l.global::<Library>().get_media_tab() == "tv"
}

pub(super) fn open(l: &LaptopWindow) {
    library::leave();
    RT.set(Browser::default());
    let state = l.global::<BeamState>();
    state.set_alphabet(ModelRc::new(VecModel::from(LETTERS.map(Into::into).to_vec())));
    state.set_browsing(true);
    data::begin_sequence(is_tv(l));
    sync(l);
}

pub(super) fn leave(l: &LaptopWindow) {
    RT.set(Browser::default());
    data::end_sequence();
    let state = l.global::<BeamState>();
    state.set_browsing(false);
    state.set_browse_cards(ModelRc::default());
}

fn close(l: &LaptopWindow) {
    leave(l);
    library::sync(l);
    library::point(l, "shelf:3", false);
}

fn metadata(item: &MediaItem) -> String {
    let year = item.extra.year.map(|y| y.to_string());
    let first = [year, item.extra.content_rating.clone()].into_iter().flatten().collect::<Vec<_>>().join(" · ");
    let duration = item.extra.child_count.map(|n| format!("{n} {}", if n == 1 { "season" } else { "seasons" }))
        .or_else(|| item.duration_ms.map(format::length)).unwrap_or_default();
    let genres = item.extra.genres.iter().take(3).cloned().collect::<Vec<_>>().join(", ");
    [first, duration, genres].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n")
}

pub(super) fn sync(l: &LaptopWindow) {
    let Some(seq) = data::sequence() else { return };
    let state = l.global::<BeamState>();
    RT.with_borrow_mut(|b| {
        // The server's count can change before the corresponding titles arrive.
        let letter = b.row.letter;
        let count = seq.counts[letter];
        let loading = seq.pages[letter].is_none();
        if !loading {
            b.row.offset = b.row.offset.min(count.saturating_sub(1) / COLS * COLS);
            b.col = b.col.min(b.row.len(&seq).saturating_sub(1));
            if count == 0 && b.focus == Focus::Grid { b.focus = Focus::Fan; }
        }
        let rows = b.rows(&seq);
        let mut cards = vec![BeamPoster::default(); COLS * 3];
        let mut missing = Vec::new();
        let mut ids = Vec::new();
        for (i, row) in rows.into_iter().enumerate() {
            let Some(row) = row else { continue };
            if seq.pages[row.letter].is_none() {
                data::request_page(row.letter);
                continue;
            }
            for j in 0..row.len(&seq) {
                let Some(item) = row.item(&seq, j) else { continue };
                let poster = data::sequence_poster(item);
                if poster.is_none() {
                    if !b.asked.contains(&item.id) { missing.push(item.clone()); }
                    ids.push(item.id.clone());
                }
                cards[i * COLS + j] = BeamPoster {
                    key: item.id.as_str().into(),
                    title: item.title.as_str().into(),
                    year: item.extra.year.map(|y| y.to_string()).unwrap_or_default().into(),
                    has_poster: poster.is_some(),
                    poster: poster.unwrap_or_default(),
                    ..Default::default()
                };
            }
        }
        b.asked = ids;
        if !missing.is_empty() { bridge::send_command(Command::FetchPosters(missing)); }
        let old = state.get_browse_cards();
        if old.row_count() != cards.len() {
            state.set_browse_cards(ModelRc::new(VecModel::from(cards)));
        } else {
            for (i, card) in cards.into_iter().enumerate() {
                if old.row_data(i).as_ref() != Some(&card) { old.set_row_data(i, card); }
            }
        }
        let enabled: Vec<_> = (0..LETTERS.len()).map(|i| i == 0 || seq.counts[i] > 0).collect();
        if !state.get_enabled_letters().iter().eq(enabled.iter().copied()) {
            state.set_enabled_letters(ModelRc::new(VecModel::from(enabled)));
        }
        let index = usize::from(b.second) * COLS + b.col;
        state.set_browse_loading(loading);
        state.set_letter(b.letter as i32);
        state.set_browse_index(index as i32);
        let selected = b.row.item(&seq, b.col);
        state.set_browse_meta(selected.map(metadata).unwrap_or_default().into());
        let mut visible = rows[..2].iter().flatten().filter(|r| r.letter == letter);
        let first = visible.next().map_or(0, |r| r.offset);
        let last = visible.next().map_or(first, |r| r.offset) + COLS;
        let total = if letter == 0 { seq.total.max(count) } else { count };
        let noun = if is_tv(l) { "shows" } else { "movies" };
        let range = if count > 0 { format!("{}–{} of {total} {noun}", first + 1, last.min(count)) } else { String::new() };
        state.set_browse_range(range.into());
        state.set_browse_size(((last.min(count) - first) as f32 / count.max(1) as f32).min(1.));
        state.set_browse_offset(first as f32 / count.saturating_sub(last.min(count) - first).max(1) as f32);
        state.set_focus_id(if tv_nav::dock_focused() { "".into() } else { b.focus_id().into() });
        tv_nav::set_focused_tile(l, index);
    });
}

fn turn(l: &LaptopWindow, i: usize, now: bool) {
    let Some(seq) = data::sequence() else { return };
    if i >= LETTERS.len() || (i != 0 && seq.counts[i] == 0) { return; }
    RT.with_borrow_mut(|b| {
        b.focus = Focus::Fan;
        if !now && b.letter == i { return; }
        b.letter = i;
        if now {
            b.jump();
        } else {
            let weak = l.as_weak();
            b.timer.start(TimerMode::SingleShot, Duration::from_millis(250), move || {
                if let Some(l) = weak.upgrade() && active(&l)
                    && crate::dashboards::current(&l).info().ui == INFO.ui
                    && l.global::<TvUi>().get_screen() == "library"
                {
                    RT.with_borrow_mut(Browser::jump);
                    sync(&l);
                }
            });
        }
    });
    sync(l);
}

fn activate(l: &LaptopWindow) {
    let Some(seq) = data::sequence() else { return };
    let lib = l.global::<Library>();
    let focus = RT.with_borrow(|b| b.focus);
    match focus {
        Focus::Back => close(l),
        Focus::Movies | Focus::Tv => {
            let tab = if focus == Focus::Tv { "tv" } else { "movies" };
            if lib.get_media_tab() != tab {
                lib.invoke_set_media_tab(tab.into());
                RT.set(Browser { focus, ..Default::default() });
                data::begin_sequence(is_tv(l));
            }
            sync(l);
        }
        Focus::Fan => {
            RT.with_borrow_mut(|b| { b.jump(); b.focus = Focus::Grid; });
            sync(l);
        }
        Focus::Grid => {
            let key = RT.with_borrow(|b| b.row.item(&seq, b.col).map(|item| item.id.clone()));
            if let Some(key) = key {
                if is_tv(l) { lib.invoke_open_show(key.into()); } else { lib.invoke_open_movie(key.into()); }
            }
        }
    }
}

pub(super) fn point(l: &LaptopWindow, id: &str, click: bool) {
    if !click && !tv_nav::dock_focused() {
        let state = l.global::<BeamState>();
        let current = state.get_focus_id();
        if current == id || (current == "fan" && id == format!("letter:{}", state.get_letter())) { return; }
    }
    if tv_nav::dock_focused() { tv_nav::leave_dock(l); }
    if let Some(i) = id.strip_prefix("letter:").and_then(|s| s.parse().ok()) {
        turn(l, i, click);
        return;
    }
    let Some(seq) = data::sequence() else { return };
    RT.with_borrow_mut(|b| {
        b.timer.stop();
        if let Some(i) = id.strip_prefix("card:").and_then(|s| s.parse::<usize>().ok())
            && i < 2 * COLS && let Some(row) = b.rows(&seq)[i / COLS]
            && row.item(&seq, i % COLS).is_some()
        {
            b.row = row;
            b.col = i % COLS;
            b.second = i >= COLS;
            b.focus = Focus::Grid;
        } else {
            b.focus = match id {
                "movies" => Focus::Movies,
                "tv" => Focus::Tv,
                "back" => Focus::Back,
                _ => return,
            };
        }
        b.letter = b.row.letter;
    });
    sync(l);
    if click { activate(l); }
}

pub(super) fn key(l: &LaptopWindow, text: &str) -> Option<bool> {
    if is_back(text) { close(l); return Some(true); }
    if is_ok(text) { activate(l); return Some(true); }
    if let Some(i) = LETTERS.iter().position(|s| s.eq_ignore_ascii_case(text)) {
        turn(l, i, true);
        return Some(true);
    }
    let dir = decode_dir(text)?;
    let seq = data::sequence()?;
    let (focus, at) = RT.with_borrow(|b| (b.focus, b.letter));
    if focus == Focus::Fan {
        match dir {
            Dir::Up => activate(l),
            Dir::Down => return Some(Beam.open_menu(l)),
            Dir::Left if at == 0 => point(l, "back", false),
            Dir::Left => turn(l, (0..at).rev().find(|&i| seq.counts[i] > 0).unwrap_or(0), false),
            Dir::Right => {
                if let Some(i) = (at+1..LETTERS.len()).find(|&i| seq.counts[i] > 0) { turn(l, i, false); }
            }
        }
        return Some(true);
    }
    if focus == Focus::Back && dir == Dir::Down { return Some(Beam.open_menu(l)); }
    RT.with_borrow_mut(|b| {
        match (focus, dir) {
            (Focus::Grid, Dir::Left) if b.col == 0 => b.focus = Focus::Fan,
            (Focus::Grid, Dir::Left) => b.col -= 1,
            (Focus::Grid, Dir::Right) if b.col + 1 < b.row.len(&seq) => b.col += 1,
            (Focus::Grid, Dir::Up | Dir::Down) => b.move_row(&seq, dir == Dir::Down, is_tv(l)),
            (Focus::Movies, Dir::Left) => b.focus = Focus::Back,
            (Focus::Movies, Dir::Right) => b.focus = Focus::Tv,
            (Focus::Tv, Dir::Left) => b.focus = Focus::Movies,
            (Focus::Movies | Focus::Tv, Dir::Down) => b.focus = Focus::Grid,
            (Focus::Back, Dir::Up) => b.focus = Focus::Movies,
            (Focus::Back, Dir::Right) => b.focus = Focus::Fan,
            _ => {}
        }
    });
    sync(l);
    Some(true)
}

pub(super) fn wheel(l: &LaptopWindow, delta: f32) -> bool {
    if tv_nav::dock_focused() { return false; }
    let Some(seq) = data::sequence() else { return false };
    RT.with_borrow_mut(|b| {
        if b.wheel * delta < 0. { b.wheel = 0.; }
        b.wheel += delta;
        if b.wheel.abs() < 40. { return; }
        let down = b.wheel < 0.;
        b.wheel = 0.;
        b.jump();
        b.focus = Focus::Grid;
        b.move_row(&seq, down, is_tv(l));
    });
    sync(l);
    true
}
