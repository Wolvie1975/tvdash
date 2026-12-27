//! Collections, and one collection (docs/windows/windows-build-spec.md §5.8, §5.9). The first has a
//! button for each, with the movies of the one in focus fanned out above. The second has the movies
//! as posters, and the one in focus large beside them.

use std::cell::RefCell;
use std::ops::Range;
use std::time::Duration;

use slint::{ComponentHandle, Model, Timer, TimerMode};

use super::pages::target;
use super::{View, pictures};
use crate::bridge::float_collections as data;
use crate::bridge::float_detail::Loaded;
use crate::bridge::float_library::{Title, bar, started, watched};
use crate::focus::Dir;
use crate::model::update;
use crate::nav::rows::step_for;
use crate::nav::{Target, decades::decades};
use crate::{
    CollectionCardData, LaptopWindow, Library, TvUi, WindowsButtonItem, WindowsDecadeItem, WindowsRowItem, WindowsState, format,
    tv_nav, words,
};

/// Rest on a collection before its movies load.
const LOAD_AFTER: Duration = Duration::from_millis(250);
/// Buttons in a row, and the rows that fit.
const COLS: usize = 6;
const ROWS: usize = 4;
/// Posters that fit in the fan.
const FAN: usize = 7;
/// Posters in a row, the rows that fit at most, and from one row to the next.
const MOVIE_COLS: usize = 5;
const MOVIE_ROWS: usize = 3;
const PITCH: f32 = 269.0;
/// The panel with the posters: its content is between these, and ends above the last one.
const LEFT: f32 = 895.0;
const RIGHT: f32 = 1775.0;
const BOTTOM: f32 = 1030.0;

#[derive(Default)]
struct List {
    cards: Vec<CollectionCardData>,
    /// The collection last focused.
    sel: String,
    /// The first row on screen.
    top: usize,
    /// It loaded on this visit: what's watched may have changed since the last one.
    asked: bool,
    timer: Timer,
}

impl List {
    fn at(&self) -> usize {
        self.cards.iter().position(|c| c.rating_key == self.sel.as_str()).unwrap_or(0)
    }

    fn clamp(&mut self) {
        self.top = self.top.min(self.cards.len().div_ceil(COLS).saturating_sub(ROWS));
    }
}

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
            Order::Release => words::ORDER_RELEASE,
            Order::Title => words::ORDER_TITLE,
            Order::Plex => words::ORDER_COLLECTION,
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
struct One {
    key: String,
    /// Open on this movie instead of the next one to watch.
    start: Option<String>,
    order: Order,
    hide: bool,
    /// The ones on the page.
    movies: Vec<Title>,
    decades: Vec<Decade>,
    /// The movie last focused: the page is about it.
    sel: String,
    /// The first row on screen.
    top: usize,
    /// Bring the movie on screen once the page is filled.
    settle: bool,
}

/// The buttons over the page, and the ones of the movie.
const HEADER: [&str; 3] = ["back", "order", "hide"];
const BUTTONS: [&str; 2] = ["resume", "page"];

impl One {
    fn at(&self) -> usize {
        self.movies.iter().position(|t| t.item.id == self.sel).unwrap_or(0)
    }

    fn id(&self, i: usize) -> Option<String> {
        self.movies.get(i).map(|t| format!("item:{}", t.item.id))
    }

    /// Where the posters start: below the decades.
    fn posters_y(&self) -> f32 {
        self.decades.last().map_or(167.0, |d| d.y + 66.0)
    }

    fn rows(&self) -> usize {
        // A row has no gap below it.
        (((BOTTOM - self.posters_y() + 16.0) / PITCH) as usize).min(MOVIE_ROWS)
    }

    fn clamp(&mut self) {
        self.top = self.top.min(self.movies.len().div_ceil(MOVIE_COLS).saturating_sub(self.rows()));
    }

    fn reveal(&mut self) {
        self.top = step_for(self.top, self.at() / MOVIE_COLS, self.rows());
        self.clamp();
    }

    /// The decade of the movie.
    fn decade(&self) -> Option<usize> {
        let year = self.movies.get(self.at()).and_then(|t| t.item.extra.year);
        let at = self.decades.iter().position(|d| year.is_some_and(|y| y / 10 * 10 == d.start));
        at.or((!self.decades.is_empty()).then_some(0))
    }

    fn decade_id(&self, i: usize) -> Option<String> {
        self.decades.get(i).map(|d| format!("decade:{}", d.start))
    }

    /// Go to the first movie of a decade, as far up as the page goes.
    fn jump(&mut self, start: &str) {
        let first = self.decades.iter().find(|d| d.start.to_string() == start).map(|d| d.first);
        if let Some(first) = first {
            self.sel = self.movies[first].item.id.clone();
            self.top = first / MOVIE_COLS;
            self.clamp();
        }
    }

    /// Where an arrow goes. `None`: nowhere on the page.
    fn step(&self, id: &str, dir: Dir) -> Option<String> {
        let movie = || self.id(self.at());
        let decade = || self.decade().and_then(|i| self.decade_id(i));
        let button = |i: usize| (!self.movies.is_empty()).then(|| BUTTONS[i].to_owned());
        if let Some(i) = HEADER.iter().position(|h| *h == id) {
            return match dir {
                Dir::Left => i.checked_sub(1).map(|i| HEADER[i].to_owned()),
                Dir::Right => HEADER.get(i + 1).map(|h| (*h).to_owned()).or_else(decade).or_else(movie),
                Dir::Down => button(0),
                Dir::Up => None,
            };
        }
        if let Some(i) = BUTTONS.iter().position(|b| *b == id) {
            return match dir {
                Dir::Left => i.checked_sub(1).and_then(button),
                Dir::Right if i + 1 < BUTTONS.len() => button(i + 1),
                Dir::Right => movie(),
                Dir::Up => Some(HEADER[0].to_owned()),
                Dir::Down => None,
            };
        }
        if let Some(start) = id.strip_prefix("decade:") {
            let i = self.decades.iter().position(|d| d.start.to_string() == start)?;
            return match dir {
                Dir::Left if i == 0 => Some(HEADER[2].to_owned()),
                Dir::Left => self.decade_id(i - 1),
                Dir::Right => self.decade_id(i + 1),
                Dir::Down => movie(),
                Dir::Up => None,
            };
        }
        let at = self.movies.iter().position(|t| id.strip_prefix("item:") == Some(&t.item.id))?;
        let to = in_grid(self.movies.len(), at, MOVIE_COLS, dir).and_then(|i| self.id(i));
        to.or_else(|| match dir {
            Dir::Left => button(0),
            Dir::Up => decade().or_else(|| Some(HEADER[2].to_owned())),
            _ => None,
        })
    }
}

/// From item `at` of `n`, in rows of `cols`. A last row that's shorter can be reached from all of the
/// one above.
fn in_grid(n: usize, at: usize, cols: usize, dir: Dir) -> Option<usize> {
    match dir {
        Dir::Left => (at % cols > 0).then(|| at - 1),
        Dir::Right => ((at + 1) % cols > 0 && at + 1 < n).then_some(at + 1),
        Dir::Up => at.checked_sub(cols),
        Dir::Down => (at / cols < n.saturating_sub(1) / cols).then(|| (at + cols).min(n - 1)),
    }
}

thread_local! {
    static L: RefCell<List> = RefCell::default();
    static O: RefCell<One> = RefCell::default();
}

pub(super) fn has(view: View) -> bool {
    matches!(view, View::Collections | View::Collection)
}

/// A collection opens, from a movie's page on that movie.
pub(super) fn opened(movie: Option<String>) {
    O.set(One { start: movie, ..Default::default() });
}

/// The page is on screen again: what's watched may have changed. Opening one loads it already.
pub(super) fn entered(laptop: &LaptopWindow, view: View) {
    if view == View::Collections {
        L.with_borrow_mut(|l| l.asked = false);
        return;
    }
    if O.with_borrow(|o| !o.key.is_empty()) {
        laptop.global::<Library>().invoke_preview_collection(tv_nav::collection_key().into());
    }
}

// ---- What can have focus ----

/// The arrows go by name, not by place.
pub(super) fn targets(view: View) -> Vec<Target> {
    let ids: Vec<String> = if view == View::Collections {
        L.with_borrow(|l| l.cards.iter().map(|c| format!("coll:{}", c.rating_key)).collect())
    } else {
        O.with_borrow(|o| {
            let fixed = |ids: &[&str]| ids.iter().map(|id| (*id).to_owned()).collect::<Vec<_>>();
            let decades = (0..o.decades.len()).filter_map(|i| o.decade_id(i));
            let movies = (0..o.movies.len()).filter_map(|i| o.id(i));
            let buttons = if o.movies.is_empty() { Vec::new() } else { fixed(&BUTTONS) };
            fixed(&HEADER).into_iter().chain(decades).chain(movies).chain(buttons).collect()
        })
    };
    ids.into_iter().map(|id| target(id, 0.0, 0.0, 1.0, 1.0)).collect()
}

/// Where a page that was just opened starts.
pub(super) fn start(view: View) -> String {
    if view == View::Collections {
        return L.with_borrow(|l| format!("coll:{}", l.sel));
    }
    O.with_borrow(|o| o.id(o.at())).unwrap_or_else(|| HEADER[0].to_owned())
}

/// Where an arrow goes. `None`: nowhere on the page.
pub(super) fn step(view: View, id: &str, dir: Dir) -> Option<String> {
    if view == View::Collections {
        return L.with_borrow_mut(|l| {
            let at = l.cards.iter().position(|c| id.strip_prefix("coll:") == Some(c.rating_key.as_str()))?;
            let to = in_grid(l.cards.len(), at, COLS, dir)?;
            l.top = step_for(l.top, to / COLS, ROWS);
            Some(format!("coll:{}", l.cards[to].rating_key))
        });
    }
    O.with_borrow_mut(|o| {
        let to = o.step(id, dir)?;
        if let Some(movie) = to.strip_prefix("item:") {
            o.sel = movie.to_owned();
            o.reveal();
        } else if let Some(decade) = to.strip_prefix("decade:")
            && id.starts_with("decade:")
        {
            // Coming up from the posters lands on their decade: only ◀ ▶ go to another one.
            o.jump(decade);
        }
        Some(to)
    })
}

/// The wheel scrolls the list, and focus stays.
pub(super) fn wheel(laptop: &LaptopWindow, view: View, down: bool) {
    let turned = |top: usize| if down { top + 1 } else { top.saturating_sub(1) };
    if view == View::Collections {
        L.with_borrow_mut(|l| {
            l.top = turned(l.top);
            l.clamp();
        });
    } else {
        O.with_borrow_mut(|o| {
            o.top = turned(o.top);
            o.clamp();
        });
    }
    show_scroll(laptop, view);
}

fn show_scroll(laptop: &LaptopWindow, view: View) {
    let ws = laptop.global::<WindowsState>();
    if view == View::Collections {
        ws.set_col_top(L.with_borrow(|l| l.top) as i32);
        return;
    }
    O.with_borrow(|o| {
        ws.set_col_top(o.top as i32);
        // Those of the next row too.
        pictures::ask_posters(o.movies.iter().skip(o.top * MOVIE_COLS).take((o.rows() + 1) * MOVIE_COLS));
    });
}

// ---- What the pages show ----

/// Fill the page. Keeps what's there while the app state is busy.
pub(super) fn fill(laptop: &LaptopWindow, view: View) {
    if view == View::Collections {
        pictures::page(laptop, "collections");
        fill_list(laptop);
    } else {
        pictures::page(laptop, "collection");
        fill_one(laptop);
    }
}

/// The page is about what has focus, or what last had it.
pub(super) fn show(laptop: &LaptopWindow, view: View, focused: Option<&str>) {
    if view == View::Collections {
        show_list(laptop, focused);
    } else {
        show_one(laptop, focused);
    }
    show_scroll(laptop, view);
}

fn row_item(t: &Title, next: bool) -> WindowsRowItem {
    WindowsRowItem {
        id: format!("item:{}", t.item.id).into(),
        title: t.item.title.as_str().into(),
        note: t.item.extra.year.map(|y| y.to_string()).unwrap_or_default().into(),
        has_art: t.poster.is_some(),
        art: t.poster.clone().unwrap_or_default(),
        progress: bar(t),
        watched: watched(t),
        next,
        ..Default::default()
    }
}

/// A collection's button. How much is watched is certain once its movies loaded.
fn button_item(c: &CollectionCardData, seen: Option<(usize, usize)>) -> WindowsRowItem {
    let n = c.child_count.max(0) as usize;
    let (seen, n) = seen.unwrap_or(((c.progress * n as f32).round() as usize, n));
    let all = n > 0 && seen >= n;
    let part = seen > 0 && !all;
    WindowsRowItem {
        id: format!("coll:{}", c.rating_key).into(),
        title: c.title.clone(),
        note: if all { String::new() } else if part { format!("{seen} of {n}") } else { n.to_string() }.into(),
        has_art: c.has_poster,
        art: c.poster.clone(),
        progress: if part { seen as f32 / n as f32 } else { 0.0 },
        watched: all,
        ..Default::default()
    }
}

fn fill_list(laptop: &LaptopWindow) {
    let ws = laptop.global::<WindowsState>();
    let mut cards: Vec<CollectionCardData> = laptop.global::<Library>().get_collections().iter().collect();
    cards.sort_by_cached_key(|c| data::sort_key(&c.title));
    let (load_now, items) = L.with_borrow_mut(|l| {
        if !cards.iter().any(|c| c.rating_key == l.sel.as_str()) {
            l.sel = cards.first().map(|c| c.rating_key.to_string()).unwrap_or_default();
        }
        l.cards = cards;
        l.clamp();
        let items: Vec<_> = l.cards.iter().map(|c| button_item(c, data::seen(&c.rating_key))).collect();
        (!l.asked && !l.sel.is_empty(), items)
    });
    if load_now {
        load(laptop);
    }
    ws.set_col_heading(match items.len() {
        0 => String::new(),
        1 => "1 collection".to_owned(),
        n => format!("{n} collections, A–Z"),
    }.into());
    ws.set_col_empty(if items.is_empty() { words::LOADING } else { "" }.into());
    update(ws.get_col_cards(), items, |m| ws.set_col_cards(m));
}

/// Ask for the movies of the collection in focus.
fn load(laptop: &LaptopWindow) {
    let key = L.with_borrow_mut(|l| {
        l.timer.stop();
        l.asked = true;
        l.sel.clone()
    });
    laptop.global::<Library>().invoke_preview_collection(key.into());
}

fn rest_on(laptop: &LaptopWindow, key: &str) {
    let (weak, key) = (laptop.as_weak(), key.to_owned());
    L.with_borrow(|l| {
        l.timer.start(TimerMode::SingleShot, LOAD_AFTER, move || {
            if let Some(laptop) = weak.upgrade()
                && laptop.global::<TvUi>().get_screen() == "collections"
                && L.with_borrow(|l| l.sel == key)
            {
                load(&laptop);
            }
        });
    });
}

/// Which movies the fan shows, and how many it leaves out. With too many it starts one before `next`.
fn fan(n: usize, next: Option<usize>) -> (Range<usize>, usize) {
    if n <= FAN {
        return (0..n, 0);
    }
    let shown = FAN - 1;
    let from = next.unwrap_or(0).saturating_sub(1).min(n - shown);
    (from..from + shown, n - shown)
}

fn show_list(laptop: &LaptopWindow, focused: Option<&str>) {
    let ws = laptop.global::<WindowsState>();
    if let Some(key) = focused.and_then(|id| id.strip_prefix("coll:"))
        && L.with_borrow_mut(|l| std::mem::replace(&mut l.sel, key.to_owned()) != key)
    {
        rest_on(laptop, key);
    }
    let card = L.with_borrow(|l| l.cards.get(l.at()).cloned());
    let Some(card) = card else {
        ws.set_col_title("".into());
        ws.set_col_line("".into());
        ws.set_col_next("".into());
        ws.set_col_progress(0.0);
        ws.set_col_more("".into());
        update(ws.get_col_fan(), Vec::new(), |m| ws.set_col_fan(m));
        pictures::follow(laptop, &[], 0);
        return;
    };
    let Some(loaded) = data::movies(&card.rating_key) else { return };
    let n = card.child_count.max(0) as usize;
    let (line, next, progress, posters, more) = match loaded {
        Loaded::Ready((_, mut movies)) => {
            data::by_release(&mut movies);
            let next = data::up_next(&movies);
            let (range, more) = fan(movies.len(), next);
            let posters = range.clone().map(|i| row_item(&movies[i], next == Some(i))).collect();
            pictures::ask_posters(movies[range].iter());
            pictures::follow(laptop, &movies, next.unwrap_or(0));
            let seen = movies.iter().filter(|t| watched(t)).count();
            let progress = if seen < movies.len() { seen as f32 / movies.len() as f32 } else { 0.0 };
            (data::line(&movies), next.map(|i| next_line(&movies[i])).unwrap_or_default(), progress, posters, more)
        }
        // Empty cards, not the last collection's.
        Loaded::Loading => {
            let (range, more) = fan(n, None);
            (data::count(n), String::new(), 0.0, vec![WindowsRowItem::default(); range.len()], more)
        }
        Loaded::Failed => ("Couldn't load this collection".to_owned(), String::new(), 0.0, Vec::new(), 0),
    };
    ws.set_col_title(card.title);
    ws.set_col_line(line.into());
    ws.set_col_next(next.into());
    ws.set_col_progress(progress);
    ws.set_col_more(if more > 0 { format!("+{more} more") } else { String::new() }.into());
    update(ws.get_col_fan(), posters, |m| ws.set_col_fan(m));
}

/// "Next: Prometheus (2012)"
fn next_line(t: &Title) -> String {
    match t.item.extra.year {
        Some(y) => format!("Next: {} ({y})", t.item.title),
        None => format!("Next: {}", t.item.title),
    }
}

/// The decades over the posters, in as many lines as they need. Only when there is something to skip.
fn decade_buttons(movies: &[Title]) -> Vec<Decade> {
    let years: Vec<_> = movies.iter().map(|t| t.item.extra.year).collect();
    let found = decades(&years);
    if movies.len() <= 8 || found.len() < 2 {
        return Vec::new();
    }
    let (mut x, mut y) = (LEFT, 159.0);
    found
        .into_iter()
        .map(|(start, count, first)| {
            let w = 98.0 + 11.0 * count.to_string().len() as f32;
            if x + w > RIGHT {
                (x, y) = (LEFT, y + 56.0);
            }
            let d = Decade { start, count, first, x, y, w };
            x += w + 10.0;
            d
        })
        .collect()
}

fn fill_one(laptop: &LaptopWindow) {
    let ws = laptop.global::<WindowsState>();
    let key = tv_nav::collection_key();
    let Some(loaded) = data::movies(&key) else { return };
    // Back from another collection: this one is built again.
    if O.with_borrow(|o| !o.key.is_empty() && o.key != key) {
        opened(None);
    }
    let (title, mut movies, empty) = match loaded {
        Loaded::Ready((title, movies)) => (title, movies, "Nothing here yet"),
        Loaded::Loading => (String::new(), Vec::new(), words::LOADING),
        Loaded::Failed => (String::new(), Vec::new(), "Couldn't load this collection. Go back and open it again."),
    };
    let (total, seen) = (movies.len(), movies.iter().filter(|t| watched(t)).count());
    O.with_borrow_mut(|o| {
        o.key = key;
        match o.order {
            Order::Release => data::by_release(&mut movies),
            Order::Title => data::by_title(&mut movies),
            Order::Plex => {}
        }
        if o.hide {
            movies.retain(|t| !watched(t));
        }
        o.decades = if o.order == Order::Release { decade_buttons(&movies) } else { Vec::new() };
        o.movies = movies;
        if !o.movies.is_empty() && !o.movies.iter().any(|t| t.item.id == o.sel) {
            let from = o.start.take().filter(|k| o.movies.iter().any(|t| t.item.id == *k));
            o.sel = from.unwrap_or_else(|| o.movies[data::up_next(&o.movies).unwrap_or(0)].item.id.clone());
            o.settle = true;
        }
        if std::mem::take(&mut o.settle) {
            o.reveal();
        }
        o.clamp();

        let next = data::up_next(&o.movies);
        let posters = o.movies.iter().enumerate().map(|(i, t)| row_item(t, next == Some(i)));
        update(ws.get_col_posters(), posters.collect(), |m| ws.set_col_posters(m));
        let chips = o.decades.iter().map(|d| WindowsDecadeItem {
            id: format!("decade:{}", d.start).into(),
            label: format!("{}s", d.start).into(),
            count: d.count as i32,
            x: d.x,
            y: d.y,
            w: d.w,
        });
        update(ws.get_col_decades(), chips.collect(), |m| ws.set_col_decades(m));
        ws.set_col_posters_y(o.posters_y());
        ws.set_col_order(o.order.label().into());
        ws.set_col_hide(if o.hide { words::SHOW_WATCHED } else { words::HIDE_WATCHED }.into());
        let empty = if total > 0 { "You've watched all of them" } else { empty };
        ws.set_col_empty(if o.movies.is_empty() { empty } else { "" }.into());
    });
    ws.set_col_heading(if total > 0 { format!("{title} · {seen} of {total} watched") } else { title }.into());
    let back = if tv_nav::page_below() == "collections" { words::COLLECTIONS } else { words::BACK };
    ws.set_col_back(format!("‹ {back}").into());
}

/// "1965 · Next to watch", "1965 · 43 min left", "1965 · Watched"
fn state_line(t: &Title, next: bool) -> String {
    let state = if started(&t.item) {
        format::time_left(&t.item)
    } else if next {
        Some("Next to watch".to_owned())
    } else {
        watched(t).then(|| words::WATCHED.to_owned())
    };
    t.item.extra.year.map(|y| y.to_string()).into_iter().chain(state).collect::<Vec<_>>().join(" · ")
}

fn show_one(laptop: &LaptopWindow, focused: Option<&str>) {
    let ws = laptop.global::<WindowsState>();
    O.with_borrow_mut(|o| {
        if let Some(key) = focused.and_then(|id| id.strip_prefix("item:")) {
            o.sel = key.to_owned();
        }
        let at = o.at();
        let movie = o.movies.get(at);
        let next = data::up_next(&o.movies) == Some(at);
        ws.set_col_title(movie.map(|t| t.item.title.as_str()).unwrap_or_default().into());
        ws.set_col_line(movie.map(|t| state_line(t, next)).unwrap_or_default().into());
        ws.set_col_decade(o.decade().and_then(|i| o.decade_id(i)).unwrap_or_default().into());
        let buttons = movie.map(|t| [if started(&t.item) { words::RESUME } else { words::PLAY }, words::MOVIE_PAGE]);
        let buttons = buttons.into_iter().flatten().zip(BUTTONS);
        let buttons = buttons.map(|(label, id)| WindowsButtonItem { id: id.into(), label: label.into() });
        update(ws.get_col_buttons(), buttons.collect(), |m| ws.set_col_buttons(m));
        pictures::follow(laptop, &o.movies, at);
    });
}

// ---- OK ----

/// OK or a click on `id`. Opening a page syncs this one, so nothing stays borrowed.
pub(super) fn activate(laptop: &LaptopWindow, id: &str) {
    let lib = laptop.global::<Library>();
    let (what, key) = id.split_once(':').unwrap_or((id, ""));
    let movie = || O.with_borrow(|o| o.movies.get(o.at()).map(|t| t.item.id.clone()));
    match what {
        "coll" => lib.invoke_open_collection(key.into()),
        "back" => {
            tv_nav::go_back(laptop);
        }
        // The same movie stays on screen.
        "order" => O.with_borrow_mut(|o| (o.order, o.settle) = (o.order.next(), true)),
        "hide" => O.with_borrow_mut(|o| (o.hide, o.settle) = (!o.hide, true)),
        "decade" => O.with_borrow_mut(|o| o.jump(key)),
        "item" => lib.invoke_open_movie(key.into()),
        "resume" => {
            if let Some(id) = movie() {
                lib.invoke_play_key(id.into(), true);
            }
        }
        "page" => {
            if let Some(id) = movie() {
                lib.invoke_open_movie(id.into());
            }
        }
        _ => debug_assert!(false, "nothing for {id}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn film(i: usize, year: u32) -> Title {
        let mut item = crate::bridge::tests::item(tvdash_core::models::SourceKind::Plex, &format!("m{i}"), &format!("Film {i}"));
        (item.resume_ms, item.extra.year) = (None, Some(year));
        Title { item, show: None, poster: None }
    }

    fn one(n: usize, every: usize) -> One {
        let movies: Vec<Title> = (0..n).map(|i| film(i, 1962 + (i / every) as u32)).collect();
        One { decades: decade_buttons(&movies), movies, sel: "m0".into(), ..Default::default() }
    }

    #[test]
    fn the_fan_starts_before_the_next_movie() {
        assert_eq!((fan(2, Some(1)), fan(7, None), fan(0, None)), ((0..2, 0), (0..7, 0), (0..0, 0)));
        assert_eq!((fan(8, None), fan(8, Some(0)), fan(8, Some(7))), ((0..6, 2), (0..6, 2), (2..8, 2)));
        assert_eq!((fan(25, Some(3)), fan(25, Some(24))), ((2..8, 19), (19..25, 19)));
    }

    #[test]
    fn a_grid_ends_at_its_edges() {
        let go = |at, dir| in_grid(8, at, 6, dir);
        assert_eq!((go(0, Dir::Left), go(5, Dir::Right), go(7, Dir::Right)), (None, None, None));
        assert_eq!((go(5, Dir::Down), go(6, Dir::Down), go(7, Dir::Up), go(3, Dir::Up)), (Some(7), None, Some(1), None));
        assert_eq!((in_grid(6, 2, 6, Dir::Down), in_grid(1, 0, 6, Dir::Down)), (None, None));
    }

    #[test]
    fn decades_only_when_they_help() {
        // Few movies, or all from one decade.
        assert!(one(8, 1).decades.len() + one(12, 12).decades.len() == 0);
        let bond = one(25, 1);
        assert_eq!((bond.decades.len(), bond.posters_y(), bond.rows()), (3, 225.0, 3));
        // A second line leaves room for two rows.
        let long = one(100, 1);
        assert_eq!((long.decades.len(), long.posters_y(), long.rows()), (11, 281.0, 2));
        assert!(long.decades.iter().all(|d| d.x >= LEFT && d.x + d.w <= RIGHT));
        assert_eq!(one(5, 1).posters_y(), 167.0);
    }

    #[test]
    fn arrows_in_a_collection() {
        let mut o = one(25, 1);
        let go = |o: &One, id: &str, dir| o.step(id, dir).unwrap_or_default();
        assert_eq!((go(&o, "back", Dir::Right), go(&o, "hide", Dir::Right)), ("order".into(), "decade:1960".into()));
        assert_eq!((go(&o, "order", Dir::Down), go(&o, "resume", Dir::Up)), ("resume".into(), "back".into()));
        assert_eq!((go(&o, "page", Dir::Right), go(&o, "item:m0", Dir::Left)), ("item:m0".into(), "resume".into()));
        assert_eq!((go(&o, "decade:1960", Dir::Left), go(&o, "decade:1960", Dir::Up)), ("hide".into(), String::new()));
        o.jump("1980");
        assert_eq!((o.sel.as_str(), o.top, go(&o, "decade:1980", Dir::Down)), ("m18", 2, "item:m18".into()));
        assert_eq!(go(&o, "item:m2", Dir::Up), "decade:1980");
        let few = one(3, 1);
        assert_eq!((go(&few, "item:m1", Dir::Up), go(&few, "hide", Dir::Right)), ("hide".into(), "item:m0".into()));
        let none = One::default();
        assert_eq!((go(&none, "back", Dir::Down), go(&none, "hide", Dir::Right)), (String::new(), String::new()));
    }

    #[test]
    fn collection_texts() {
        let card = |n, progress| CollectionCardData { child_count: n, progress, ..Default::default() };
        let note = |c, seen| {
            let i = button_item(&c, seen);
            (i.note.to_string(), i.watched, i.progress)
        };
        assert_eq!(note(card(4, 0.0), None), ("4".into(), false, 0.0));
        assert_eq!(note(card(4, 0.25), None), ("1 of 4".into(), false, 0.25));
        assert_eq!(note(card(4, 0.0), Some((4, 4))), (String::new(), true, 0.0));
        let mut t = film(1, 1965);
        assert_eq!((state_line(&t, true), state_line(&t, false)), ("1965 · Next to watch".into(), "1965".into()));
        assert_eq!(next_line(&t), "Next: Film 1 (1965)");
        t.item.extra.view_count = Some(1);
        assert_eq!(state_line(&t, false), "1965 · Watched");
    }
}
