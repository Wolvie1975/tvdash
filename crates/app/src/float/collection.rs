//! Float's page of one collection (docs/float-dock/float-dock-build-spec.md §7.2): its movies as
//! posters, decades to jump to, and a panel about the movie in focus.
//!
//! Targets, in this order: `back`, `order`, `hide`, `dec:<decade>`, `item:<id>`, `btn:play`,
//! `btn:page`. The page starts on the next movie to watch (`start`).

use std::cell::RefCell;

use slint::ComponentHandle;

use super::collections::{by_release, by_title, up_next};
use super::nav::{self, Go, Group};
use super::{Target, detail, titles};
use crate::bridge::float_collections as data;
use crate::bridge::float_detail::Loaded;
use crate::bridge::float_library::Title;
use crate::focus::{Dir, Rect};
use crate::tv_nav::{self, decode_dir, is_back};
use crate::{FloatButtonItem, FloatDecadeItem, FloatPosterItem, FloatState, GnomeNav, LaptopWindow, format};

const COLS: usize = 6;
const ROWS: usize = 2;
const PITCH_Y: f32 = 274.0;
const CHIP_Y: f32 = 122.0;
const CHIP_LINE: f32 = 56.0;
/// The posters end here, and so do the decades and the buttons above them.
const RIGHT: f32 = 1218.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Order {
    #[default]
    Release,
    Title,
    Plex,
}

impl Order {
    fn next(self) -> Self {
        match self {
            Order::Release => Order::Title,
            Order::Title => Order::Plex,
            Order::Plex => Order::Release,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Order::Release => "Order: Release date",
            Order::Title => "Order: A–Z",
            Order::Plex => "Order: Collection",
        }
    }
}

struct Decade {
    start: u32,
    count: usize,
    /// Its first movie on the page.
    first: usize,
    x: f32,
    y: f32,
    w: f32,
}

#[derive(Default)]
struct Coll {
    key: String,
    order: Order,
    hide: bool,
    /// Every movie in the chosen order, and the ones on the page.
    all: Vec<String>,
    movies: Vec<Title>,
    decades: Vec<Decade>,
    /// The movie the panel is about.
    sel: String,
    step: usize,
    /// Open on this movie instead of the next one to watch.
    start: Option<String>,
    /// Just opened: scroll to the focused movie.
    settle: bool,
}

thread_local! {
    static P: RefCell<Coll> = RefCell::new(Coll::default());
}

/// A collection opens: from the top, on `movie` when it's opened from that movie's page.
pub(super) fn opened(movie: Option<String>) {
    P.set(Coll { start: movie, settle: true, ..Default::default() });
}

/// Back from a movie's page: what's watched may have changed. Opening already loads it.
pub(super) fn entered(laptop: &LaptopWindow) {
    let key = tv_nav::collection_key();
    if P.with_borrow(|p| p.key == key && !p.settle) {
        laptop.global::<GnomeNav>().invoke_preview_collection(key.into());
    }
}

/// Decades with movies, in order, laid out in as many lines as they need.
fn decades(movies: &[Title]) -> Vec<Decade> {
    let mut out: Vec<Decade> = Vec::new();
    for (i, t) in movies.iter().enumerate() {
        let Some(start) = t.item.extra.year.map(|y| y / 10 * 10) else { continue };
        match out.iter_mut().find(|d| d.start == start) {
            Some(d) => d.count += 1,
            None => out.push(Decade { start, count: 1, first: i, x: 0.0, y: 0.0, w: 0.0 }),
        }
    }
    if out.len() < 2 {
        return Vec::new();
    }
    let (mut x, mut y) = (110.0, CHIP_Y);
    for d in &mut out {
        d.w = 100.0 + 10.0 * d.count.to_string().len() as f32;
        if x + d.w > RIGHT {
            (x, y) = (110.0, y + CHIP_LINE);
        }
        (d.x, d.y) = (x, y);
        x += d.w + 10.0;
    }
    out
}

impl Coll {
    fn sel_index(&self) -> usize {
        self.movies.iter().position(|t| titles::key(t) == self.sel).unwrap_or(0)
    }

    /// First row of posters: below the decades.
    fn top(&self) -> f32 {
        self.decades.last().map_or(130.0, |d| d.y + 74.0)
    }

    fn poster_rect(&self, i: usize) -> Rect {
        let (col, row) = ((i % COLS) as f32, (i / COLS) as f32);
        Rect { x: 110.0 + col * 188.0, y: self.top() + row * PITCH_Y, w: 168.0, h: 252.0 }
    }

    fn last_step(&self) -> usize {
        self.movies.len().div_ceil(COLS).saturating_sub(ROWS)
    }

    fn show_movie(&mut self, i: usize) {
        self.step = nav::step_for(self.step, i / COLS, ROWS).min(self.last_step());
    }

    /// The decade of the focused movie, or of the first one on screen after scrolling away from it.
    fn decade(&self) -> usize {
        let sel = self.sel_index();
        let seen = (self.step..self.step + ROWS).contains(&(sel / COLS));
        let year = self.movies.get(if seen { sel } else { self.step * COLS }).and_then(|t| t.item.extra.year);
        self.decades.iter().position(|d| year.is_some_and(|y| y / 10 * 10 == d.start)).unwrap_or(0)
    }

    fn targets(&self) -> Vec<Target> {
        let mut t = vec![Target { id: "back".into(), rect: Rect { x: 110.0, y: 50.0, w: 200.0, h: 52.0 } }];
        let top = [("order", self.order.label()), ("hide", hide_label(self.hide))];
        let top = top.into_iter().map(|(id, l)| (id.to_string(), nav::pill_w(l, 17.0, 20.0))).collect();
        t.extend(nav::pills_to(top, RIGHT, 52.0, 48.0, 10.0));
        t.extend(self.decades.iter().map(|d| Target {
            id: format!("dec:{}", d.start),
            rect: Rect { x: d.x, y: d.y, w: d.w, h: 46.0 },
        }));
        t.extend(self.movies.iter().enumerate().map(|(i, m)| Target {
            id: format!("item:{}", titles::key(m)),
            rect: self.poster_rect(i),
        }));
        if let Some(m) = self.movies.get(self.sel_index()) {
            let buttons = buttons(m).into_iter().map(|(id, l)| (id.to_string(), nav::pill_w(l, 20.0, 30.0))).collect();
            t.extend(nav::pills(buttons, 1278.0, 374.0, 60.0, 10.0));
        }
        t
    }

    fn go(&self, i: usize, dir: Dir) -> Go {
        let dec = 3;
        let item = dec + self.decades.len();
        let btn = item + self.movies.len();
        let sel = item + self.sel_index();
        if i >= btn {
            return match dir {
                Dir::Left if i > btn => Go::To(i - 1),
                Dir::Left => Go::To(sel),
                Dir::Right if i == btn => Go::To(i + 1),
                Dir::Right | Dir::Up => Go::End,
                Dir::Down => Go::Below,
            };
        }
        let groups = [
            Group::row(0, dec, 0),
            Group::row(dec, self.decades.len(), dec + self.decade()),
            Group { first: item, len: self.movies.len(), cols: COLS, entry: sel },
        ];
        match nav::go(&groups, i, dir) {
            Go::End if dir == Dir::Right && !self.movies.is_empty() => Go::To(btn),
            go => go,
        }
    }
}

fn hide_label(hide: bool) -> &'static str {
    if hide { "Show watched" } else { "Hide watched" }
}

fn buttons(t: &Title) -> [(&'static str, &'static str); 2] {
    [("btn:play", if titles::started(&t.item) { "Resume" } else { "Play" }), ("btn:page", "Movie page")]
}

pub(super) fn page_targets() -> Vec<Target> {
    P.with_borrow(Coll::targets)
}

/// Where focus goes when the page opens.
pub(super) fn start() -> usize {
    P.with_borrow(|p| if p.movies.is_empty() { 0 } else { 3 + p.decades.len() + p.sel_index() })
}

/// Fill the page. Keeps what's on screen while the app state is busy.
pub(super) fn sync(laptop: &LaptopWindow) {
    let key = tv_nav::collection_key();
    let Some(loaded) = data::movies(&key) else { return };
    let fs = laptop.global::<FloatState>();
    // Back from another collection: this one is built again.
    if P.with_borrow(|p| !p.key.is_empty() && p.key != key) {
        opened(None);
    }
    let (heading, mut movies, empty) = match loaded {
        Loaded::Ready((title, movies)) => (title, movies, ""),
        Loaded::Loading => (String::new(), Vec::new(), "Loading…"),
        Loaded::Failed => (String::new(), Vec::new(), "Couldn't load this collection. Go back and open it again."),
    };
    let watched = movies.iter().filter(|t| titles::watched(t)).count();
    let total = movies.len();
    P.with_borrow_mut(|p| {
        p.key = key;
        match p.order {
            Order::Release => by_release(&mut movies),
            Order::Title => by_title(&mut movies),
            Order::Plex => {}
        }
        p.all = movies.iter().map(|t| titles::key(t).to_string()).collect();
        if p.hide {
            movies.retain(|t| !titles::watched(t));
        }
        p.movies = movies;
        p.decades = if p.order == Order::Release { decades(&p.movies) } else { Vec::new() };
        if !p.movies.iter().any(|t| titles::key(t) == p.sel) {
            let from = p.start.take().and_then(|k| p.movies.iter().position(|t| titles::key(t) == k));
            let i = from.or_else(|| up_next(&p.movies)).unwrap_or(0);
            p.sel = p.movies.get(i).map(|t| titles::key(t).to_string()).unwrap_or_default();
            p.show_movie(i);
        }
        fs.set_col_order(p.order.label().into());
        fs.set_col_hide(hide_label(p.hide).into());
        fs.set_col_top(p.top());
        let empty = if total > 0 && p.movies.is_empty() { "You've watched all of them" } else { empty };
        fs.set_col_empty(empty.into());
        let posters = p.movies.iter().enumerate().map(|(i, t)| {
            let r = p.poster_rect(i);
            FloatPosterItem {
                key: titles::key(t).into(),
                title: t.item.title.as_str().into(),
                note: titles::year(t).unwrap_or_default().into(),
                has_poster: t.poster.is_some(),
                poster: t.poster.clone().unwrap_or_default(),
                progress: titles::bar(t),
                watched: titles::watched(t),
                x: r.x,
                y: r.y,
                h: r.h,
            }
        });
        titles::update(fs.get_col_posters(), posters.collect(), |m| fs.set_col_posters(m));
    });
    fs.set_col_back(detail::back_label(tv_nav::page_below()).into());
    fs.set_col_heading(heading.into());
    fs.set_col_note(if total > 0 { format!("{watched} of {total} watched") } else { String::new() }.into());
    fill_panel(laptop);
}

/// "Up next", "Watched", "43 min left" or nothing.
fn tag(t: &Title, next: bool) -> String {
    let left = t.item.duration_ms.zip(t.item.resume_ms.filter(|p| *p > 0)).map(|(d, p)| d.saturating_sub(p));
    match left {
        _ if next => "Up next".into(),
        Some(left) => format!("{} left", format::length(left)),
        None if titles::watched(t) => "Watched".into(),
        None => String::new(),
    }
}

/// The panel and the art behind the page.
fn fill_panel(laptop: &LaptopWindow) {
    let fs = laptop.global::<FloatState>();
    P.with_borrow(|p| {
        let i = p.sel_index();
        let t = p.movies.get(i);
        fs.set_col_panel(t.is_some());
        if let Some(t) = t {
            let e = &t.item.extra;
            let genres = e.genres.iter().take(2).cloned().collect::<Vec<_>>().join(", ");
            let line: Vec<String> = titles::year(t).into_iter().chain(Some(genres).filter(|g| !g.is_empty())).collect();
            fs.set_col_title(t.item.title.as_str().into());
            fs.set_col_line(line.join(" · ").into());
            fs.set_col_tag(tag(t, up_next(&p.movies) == Some(i)).into());
            fs.set_col_summary(t.item.summary.as_deref().unwrap_or_default().trim().into());
            fs.set_col_star(e.cast.iter().take(2).cloned().collect::<Vec<_>>().join(", ").into());
            let at = p.all.iter().position(|k| k == titles::key(t)).unwrap_or(0);
            fs.set_col_pos(format!("{} of {}", at + 1, p.all.len()).into());
            fs.set_col_has_art(t.poster.is_some());
            fs.set_col_art(t.poster.clone().unwrap_or_default());
            let b = buttons(t).into_iter().map(|(id, l)| FloatButtonItem { id: id.into(), label: l.into() });
            titles::update(fs.get_col_buttons(), b.collect(), |m| fs.set_col_buttons(m));
        }
        titles::follow_art(laptop, &p.movies, i);
    });
    publish_scroll(laptop);
}

fn publish_scroll(laptop: &LaptopWindow) {
    let fs = laptop.global::<FloatState>();
    P.with_borrow_mut(|p| {
        p.step = p.step.min(p.last_step());
        fs.set_col_scroll(p.step as f32 * PITCH_Y);
        let end = ((p.step + ROWS + 2) * COLS).min(p.movies.len());
        titles::ask_posters(&p.movies[(p.step * COLS).min(end)..end]);
        let cur = p.decade();
        let chips = p.decades.iter().enumerate().map(|(i, d)| FloatDecadeItem {
            id: format!("dec:{}", d.start).into(),
            label: format!("{}s", d.start).into(),
            count: d.count as i32,
            selected: i == cur,
            x: d.x,
            y: d.y,
            w: d.w,
        });
        titles::update(fs.get_col_decades(), chips.collect(), |m| fs.set_col_decades(m));
    });
}

pub(super) fn wheel(laptop: &LaptopWindow, up: bool) {
    P.with_borrow_mut(|p| p.step = if up { p.step.saturating_sub(1) } else { p.step + 1 });
    publish_scroll(laptop);
}

/// Focus is on `id`: a poster becomes the panel's movie.
pub(super) fn on_focus(laptop: &LaptopWindow, id: &str) {
    let Some(key) = id.strip_prefix("item:") else { return };
    let moved = P.with_borrow_mut(|p| {
        let moved = p.sel != key;
        p.sel = key.into();
        let settle = std::mem::take(&mut p.settle);
        if settle {
            let i = p.sel_index();
            p.show_movie(i);
        }
        moved || settle
    });
    if moved {
        fill_panel(laptop);
    }
}

/// Remote keys on the page. `None`: not handled here.
pub(super) fn key(laptop: &LaptopWindow, idx: usize, text: &str) -> Option<bool> {
    if is_back(text) {
        return None;
    }
    if super::is_play(text) {
        activate(laptop, "btn:play");
        return Some(true);
    }
    let dir = decode_dir(text)?;
    match P.with_borrow(|p| p.go(idx, dir)) {
        Go::To(i) => {
            let id = page_targets().get(i).map(|t| t.id.clone()).unwrap_or_default();
            P.with_borrow_mut(|p| {
                let item = 3 + p.decades.len();
                if id.starts_with("item:") {
                    p.show_movie(i - item);
                }
            });
            super::focus_index(laptop, i);
            publish_scroll(laptop);
            // Coming up from the posters lands on the current decade: only ◀ ▶ go to another one.
            if id.starts_with("dec:") && matches!(dir, Dir::Left | Dir::Right) {
                activate(laptop, &id);
            }
        }
        Go::Below => super::to_dock(laptop),
        Go::End => {}
    }
    Some(true)
}

/// Another order or filter: the same movie stays selected and on screen.
fn change(laptop: &LaptopWindow, f: impl FnOnce(&mut Coll)) {
    P.with_borrow_mut(f);
    super::sync_page(laptop);
    P.with_borrow_mut(|p| {
        let i = p.sel_index();
        p.show_movie(i);
    });
    publish_scroll(laptop);
}

/// OK or a click on a target.
pub(super) fn activate(laptop: &LaptopWindow, id: &str) {
    match id {
        "back" => {
            tv_nav::go_back(laptop);
        }
        "order" => change(laptop, |p| p.order = p.order.next()),
        "hide" => change(laptop, |p| p.hide = !p.hide),
        _ => {
            if let Some(d) = id.strip_prefix("dec:").and_then(|d| d.parse::<u32>().ok()) {
                // Scroll to its first movie, as far up as the page goes.
                P.with_borrow_mut(|p| {
                    if let Some(first) = p.decades.iter().find(|x| x.start == d).map(|x| x.first) {
                        p.sel = titles::key(&p.movies[first]).to_string();
                        p.step = (first / COLS).min(p.last_step());
                    }
                });
                fill_panel(laptop);
                return;
            }
            let item = id.strip_prefix("item:");
            let t = P.with_borrow(|p| {
                let i = item.map_or(Some(p.sel_index()), |k| p.movies.iter().position(|t| titles::key(t) == k));
                i.and_then(|i| p.movies.get(i)).cloned()
            });
            if let Some(t) = t {
                titles::press(laptop, &t, if item.is_some() { "btn:page" } else { id });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::titles::tests::movie;
    use super::*;

    fn film(i: usize, year: u32, seen: bool) -> Title {
        let mut t = movie(&format!("m{i}"), 0, u32::from(seen));
        t.item.extra.year = Some(year);
        t
    }

    fn coll(movies: Vec<Title>) -> Coll {
        Coll { decades: decades(&movies), movies, sel: "m0".into(), ..Default::default() }
    }

    #[test]
    fn every_target_can_be_reached_and_none_overlap() {
        // One decade, James Bond, and 12 decades with 240 movies.
        for (n, every) in [(1, 1), (5, 1), (6, 1), (25, 2), (240, 1)] {
            let span = if n == 240 { 2 } else { 1 };
            let make = || coll((0..n).map(|i| film(i, 1905 + (i * every / span) as u32, false)).collect());
            let c = make();
            let item = 3 + c.decades.len();
            let t = c.targets();
            let go = |i: usize, dir| match c.go(i, dir) {
                Go::To(i) => Some(i),
                _ => None,
            };
            let y = |i: usize| {
                let mut c = make();
                if (item..item + n).contains(&i) {
                    c.show_movie(i - item);
                    t[i].rect.y - c.step as f32 * PITCH_Y
                } else {
                    t[i].rect.y
                }
            };
            nav::tests::check(&t, go, &[], y);
        }
        assert_eq!(coll((0..240).map(|i| film(i, 1905 + i as u32 / 2, false)).collect()).top(), 252.0);
    }

    #[test]
    fn decades_point_at_their_first_movie() {
        let mut c = coll([1962, 1963, 1971, 1973, 1974, 1977, 1979, 1981, 2021].iter().enumerate().map(|(i, y)| film(i, *y, false)).collect());
        let got: Vec<_> = c.decades.iter().map(|d| (d.start, d.count, d.first)).collect();
        assert_eq!(got, [(1960, 2, 0), (1970, 5, 2), (1980, 1, 7), (2020, 1, 8)]);
        c.sel = "m7".into();
        assert_eq!(c.decade(), 2);
        // One decade needs no buttons, and the posters move up.
        let one = coll(vec![film(0, 1991, false), film(1, 1999, false)]);
        assert!(one.decades.is_empty() && one.top() == 130.0);
    }

    #[test]
    fn the_tag_says_what_is_next() {
        assert_eq!(tag(&movie("a", 30, 0), true), "Up next");
        assert_eq!(tag(&movie("a", 30, 0), false), "1 h 30 min left");
        assert_eq!((tag(&movie("a", 0, 1), false), tag(&movie("a", 0, 0), false)), ("Watched".into(), String::new()));
    }
}
