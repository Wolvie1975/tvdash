//! Library, Browse all's letters, and the titles of one letter (docs/windows/windows-build-spec.md
//! §5.4, §5.5). A shelf and a letter work the same: one row of eight, and ▼ brings the next one.

use std::cell::RefCell;
use std::time::Duration;

use slint::{ComponentHandle, Model, Timer, TimerMode};
use tvdash_core::events::Command;
use tvdash_core::models::{MediaItem, MediaKind, SourceKind};

use super::View;
use super::pages::target;
use crate::bridge::browse::LETTERS;
use crate::bridge::float_library::{self as data, Title};
use crate::bridge;
use crate::focus::Dir;
use crate::model::update;
use crate::nav::Target;
use crate::up_next::short_meta;
use crate::{Browse, LaptopWindow, Library, LibraryLanding, UpNextCard, WindowsLetterItem, WindowsState, format, tv_nav, words};

/// Titles in a row.
const ROW: usize = 8;
/// Letters in a row.
const COLS: usize = 7;
/// Rest on a title before its picture appears.
const ART_AFTER: Duration = Duration::from_millis(250);
/// The wheel brings one row at a time.
const WHEEL_EVERY: Duration = Duration::from_millis(250);
const MOVIE_SHELVES: [&str; 3] = [words::CONTINUE_WATCHING, words::RECENTLY_ADDED, words::RECENTLY_RELEASED];
const TV_SHELVES: [&str; 3] = [words::CONTINUE_WATCHING, words::START_WATCHING, words::RECENTLY_RELEASED];

#[derive(Default)]
struct Lib {
    /// A letter is open. `Browse` knows which one.
    letter: bool,
    /// Movies or TV, and the shelf.
    shelf: (bool, usize),
    /// All of the shelf or the letter.
    titles: Vec<Title>,
    /// The title last focused. Its row is the one on screen.
    key: String,
    /// The title the picture is of, or will be.
    art: Option<MediaItem>,
    /// Focus rested on it: its picture shows as soon as it's there.
    settled: bool,
    timer: Timer,
    /// Posters last asked for.
    asked: Vec<String>,
    /// Runs after a turn of the wheel.
    wheel: Timer,
}

impl Lib {
    fn at(&self) -> usize {
        self.titles.iter().position(|t| t.item.id == self.key).unwrap_or(0)
    }

    fn row(&self) -> &[Title] {
        self.titles.chunks(ROW).nth(self.at() / ROW).unwrap_or_default()
    }
}

thread_local! {
    static LIB: RefCell<Lib> = RefCell::default();
}

pub(super) fn has(view: View) -> bool {
    matches!(view, View::Library | View::Letters | View::Letter)
}

pub(super) fn view(laptop: &LaptopWindow) -> View {
    match (laptop.global::<Library>().get_browse_all(), LIB.with_borrow(|l| l.letter)) {
        (false, _) => View::Library,
        (true, false) => View::Letters,
        (true, true) => View::Letter,
    }
}

/// Another section is open: the next visit starts on the shelves.
pub(super) fn leave(laptop: &LaptopWindow) {
    laptop.global::<Library>().set_browse_all(false);
    LIB.with_borrow_mut(|l| l.letter = false);
}

fn is_tv(laptop: &LaptopWindow) -> bool {
    laptop.global::<Library>().get_media_tab() == "tv"
}

fn tab(laptop: &LaptopWindow) -> &'static str {
    if is_tv(laptop) { "tab:tv" } else { "tab:movies" }
}

fn open_letter(laptop: &LaptopWindow) -> usize {
    (laptop.global::<Browse>().get_letter().max(0) as usize).min(LETTERS.len() - 1)
}

// ---- What can have focus ----

/// The buttons over the list, from left to right.
fn header(view: View) -> &'static [&'static str] {
    match view {
        View::Letters => &["library", "tab:movies", "tab:tv"],
        View::Letter => &["back"],
        _ => &["tab:movies", "tab:tv", "browse"],
    }
}

pub(super) fn targets(laptop: &LaptopWindow, view: View) -> Vec<Target> {
    let ws = laptop.global::<WindowsState>();
    let y = if view == View::Letters { 159.0 } else { 623.0 };
    let place = |(i, id): (usize, &&str)| {
        let x = if *id == "browse" { 1619.0 } else { 145.0 + i as f32 * 150.0 };
        target(*id, x, y, 138.0, 52.0)
    };
    let mut out: Vec<Target> = header(view).iter().enumerate().map(place).collect();
    if view == View::Letters {
        let letters = ws.get_letters();
        out.extend(letters.iter().enumerate().filter(|(_, l)| !l.dim).map(|(i, l)| {
            target(l.id, 145.0 + (i % COLS) as f32 * 234.8, 227.0 + (i / COLS) as f32 * 201.0, 221.0, 187.0)
        }));
    } else {
        let titles = ws.get_lib_titles();
        let card = |(i, c): (usize, UpNextCard)| target(format!("item:{}", c.key), 145.0 + i as f32 * 205.8, 729.0, 190.0, 272.0);
        out.extend(titles.iter().enumerate().map(card));
    }
    out
}

/// Where a page that was just opened starts.
pub(super) fn start(laptop: &LaptopWindow, view: View) -> String {
    match view {
        View::Letters => format!("letter:{}", open_letter(laptop)),
        _ => title_id().unwrap_or_else(|| if view == View::Letter { "back" } else { tab(laptop) }.to_owned()),
    }
}

/// The title last focused.
fn title_id() -> Option<String> {
    LIB.with_borrow(|l| l.titles.get(l.at()).map(|t| format!("item:{}", t.item.id)))
}

/// Where an arrow goes. It can bring another row. `by_rows` is the nearest letter. `None`: nowhere on the page.
pub(super) fn step(laptop: &LaptopWindow, view: View, id: &str, dir: Dir, by_rows: Option<String>) -> Option<String> {
    let header = header(view);
    if let Some(i) = header.iter().position(|h| *h == id) {
        return match dir {
            Dir::Left => i.checked_sub(1).map(|i| header[i].to_owned()),
            Dir::Right => header.get(i + 1).map(|h| (*h).to_owned()),
            Dir::Down if view == View::Letters => Some(start(laptop, view)),
            Dir::Down => title_id(),
            Dir::Up => None,
        };
    }
    if view == View::Letters {
        return by_rows.or_else(|| (dir == Dir::Up).then(|| tab(laptop).to_owned()));
    }
    match dir {
        Dir::Left | Dir::Right => LIB.with_borrow(|l| {
            let row = l.row();
            let at = row.iter().position(|t| id.strip_prefix("item:") == Some(&t.item.id))?;
            let to = if dir == Dir::Left { at.checked_sub(1)? } else { at + 1 };
            row.get(to).map(|t| format!("item:{}", t.item.id))
        }),
        Dir::Down => turn(laptop, view, true),
        Dir::Up => turn(laptop, view, false)
            .or_else(|| Some(if view == View::Letter { "back" } else { tab(laptop) }.to_owned())),
    }
}

/// Bring the next or the previous row. Returns the title that gets focus.
fn turn(laptop: &LaptopWindow, view: View, down: bool) -> Option<String> {
    if view == View::Letter {
        LIB.with_borrow_mut(|l| {
            let (at, last) = (l.at(), l.titles.len().checked_sub(1)?);
            let to = match down {
                true if at / ROW < last / ROW => (at + ROW).min(last),
                false if at >= ROW => at - ROW,
                _ => return None,
            };
            l.key = l.titles[to].item.id.clone();
            Some(())
        })?;
    } else {
        let s = data::shelves(laptop)?;
        let has = |i: &usize| s.counts[*i] > 0;
        let to = if down { (s.shelf + 1..s.counts.len()).find(has) } else { (0..s.shelf).rev().find(has) }?;
        laptop.global::<LibraryLanding>().invoke_rail_selected(to as i32);
        fill(laptop, view);
    }
    title_id()
}

/// The wheel turned on the page. Returns the title that gets focus.
pub(super) fn wheel(laptop: &LaptopWindow, view: View, delta: f32) -> Option<String> {
    let due = LIB.with_borrow(|l| !l.wheel.running());
    if delta == 0.0 || !due || view == View::Letters {
        return None;
    }
    LIB.with_borrow(|l| l.wheel.start(TimerMode::SingleShot, WHEEL_EVERY, || {}));
    turn(laptop, view, delta < 0.0)
}

// ---- What the pages show ----

/// Fill the page. Keeps what's there while the app state is busy.
pub(super) fn fill(laptop: &LaptopWindow, view: View) {
    let ws = laptop.global::<WindowsState>();
    ws.set_lib_view(match view {
        View::Letters => "letters",
        View::Letter => "letter",
        _ => "library",
    }.into());
    match view {
        View::Letters => fill_letters(laptop),
        View::Letter => fill_letter(laptop),
        _ => fill_shelf(laptop),
    }
}

fn fill_shelf(laptop: &LaptopWindow) {
    let Some(s) = data::shelves(laptop) else { return };
    let ws = laptop.global::<WindowsState>();
    LIB.with_borrow_mut(|l| {
        l.letter = false;
        // Another shelf: the title last focused there. A title that's gone: the one in its place.
        let other = std::mem::replace(&mut l.shelf, (s.tv, s.shelf)) != (s.tv, s.shelf);
        if other || !s.titles.iter().any(|t| t.item.id == l.key) {
            let cell = s.cell.min(s.titles.len().saturating_sub(1));
            l.key = s.titles.get(cell).map(|t| t.item.id.clone()).unwrap_or_default();
        }
        l.titles = s.titles;
    });
    let name = (if s.tv { TV_SHELVES } else { MOVIE_SHELVES })[s.shelf];
    let shelves = s.counts.iter().filter(|n| **n > 0).count();
    let place = s.counts[..s.shelf].iter().filter(|n| **n > 0).count();
    ws.set_lib_kicker(if shelves > 0 { name } else { "" }.into());
    ws.set_lib_heading(if shelves > 0 { name } else { "" }.into());
    ws.set_lib_pager(pager(place, shelves).into());
    ws.set_lib_numbered(s.tv && s.shelf == 1);
    ws.set_lib_empty("Nothing here yet".into());
    show_row(laptop);
}

fn fill_letter(laptop: &LaptopWindow) {
    let Some(titles) = data::browse(laptop) else { return };
    let ws = laptop.global::<WindowsState>();
    let (n, letter) = (titles.len(), open_letter(laptop));
    let row = LIB.with_borrow_mut(|l| {
        l.titles = titles;
        l.key = l.titles.get(l.at()).map(|t| t.item.id.clone()).unwrap_or_default();
        l.at() / ROW
    });
    let tv = is_tv(laptop);
    ws.set_lib_kicker(if tv { words::TV_SERIES } else { words::MOVIES }.into());
    ws.set_lib_heading(match (n, letter) {
        (0, _) => String::new(),
        (_, 0) => all_line(n, tv),
        _ => format!("{} · {}", LETTERS[letter], count(n, tv)),
    }.into());
    ws.set_lib_pager(pager(row, n.div_ceil(ROW)).into());
    ws.set_lib_numbered(false);
    // Only a letter with titles can be opened.
    ws.set_lib_empty(words::LOADING.into());
    show_row(laptop);
}

/// The counts of the letters, once they're there. They come with All.
fn known(counts: &[i32]) -> bool {
    counts.iter().skip(1).any(|n| *n > 0)
}

fn fill_letters(laptop: &LaptopWindow) {
    let ws = laptop.global::<WindowsState>();
    let counts: Vec<i32> = laptop.global::<Browse>().get_letter_counts().iter().collect();
    let (known, tv) = (known(&counts), is_tv(laptop));
    let letters = LETTERS.iter().enumerate().map(|(i, label)| {
        let n = counts.get(i).copied().unwrap_or(0).max(0) as usize;
        WindowsLetterItem {
            id: format!("letter:{i}").into(),
            label: (*label).into(),
            line: match (i, n) {
                (0, _) => all_line(if n == 0 { 10 } else { n }, tv),
                (_, 0) => String::new(),
                _ => count(n, tv),
            }.into(),
            dim: known && i > 0 && n == 0,
        }
    });
    update(ws.get_letters(), letters.collect(), |m| ws.set_letters(m));
}

/// "84 movies"
fn count(n: usize, tv: bool) -> String {
    let what = if tv { "show" } else { "movie" };
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}

/// All is ten of them, unless there are fewer.
fn all_line(n: usize, tv: bool) -> String {
    if n >= 10 { "10 random picks".to_owned() } else { count(n, tv) }
}

/// "1 of 3"
pub(super) fn pager(place: usize, n: usize) -> String {
    if n > 1 { format!("{} of {n}", place + 1) } else { String::new() }
}

fn show_row(laptop: &LaptopWindow) {
    let ws = laptop.global::<WindowsState>();
    let ask = LIB.with_borrow_mut(|l| {
        let cards = l.row().iter().map(|t| UpNextCard {
            key: t.item.id.as_str().into(),
            title: t.item.title.as_str().into(),
            meta: short_meta(&t.item).into(),
            thumb: t.poster.clone().unwrap_or_default(),
            has_thumb: t.poster.is_some(),
            progress: progress(&t.item),
            up_next: false,
        });
        update(ws.get_lib_titles(), cards.collect(), |m| ws.set_lib_titles(m));
        // Those of the next row too. A letter can have more titles than the cache holds.
        let first = l.at() / ROW * ROW;
        let missing = l.titles.iter().skip(first).take(2 * ROW).filter(|t| t.poster.is_none());
        let missing: Vec<MediaItem> = missing.map(|t| t.item.clone()).collect();
        let ids: Vec<String> = missing.iter().map(|i| i.id.clone()).collect();
        let new = !ids.is_empty() && l.asked != ids;
        l.asked = ids;
        new.then_some(missing)
    });
    if let Some(items) = ask {
        data::send(Command::FetchPosters(items));
    }
}

fn started(item: &MediaItem) -> bool {
    item.resume_ms.unwrap_or(0) > 0
}

fn progress(item: &MediaItem) -> f32 {
    if started(item) { item.progress().unwrap_or(0.0) } else { 0.0 }
}

/// "2024 · 2 h 46 min · 1 h 12 min left", "S2 E5 · “Trojan's Horse” · 48 min left", "2019 · 3 seasons"
fn line(item: &MediaItem) -> String {
    let mut parts = Vec::new();
    let left = format::time_left(item).filter(|_| started(item));
    let length = item.duration_ms.filter(|d| *d > 0).map(format::length);
    if item.kind == MediaKind::Episode {
        parts.extend(item.episode_label.as_ref().map(|l| l.replace(" · ", " ")));
        parts.extend(item.subtitle.as_ref().filter(|s| !s.is_empty()).map(|s| format!("“{s}”")));
        parts.extend(left.or(length));
    } else {
        parts.extend(item.extra.year.map(|y| y.to_string()));
        if item.kind == MediaKind::Series {
            let seasons = item.extra.child_count.filter(|n| *n > 0);
            parts.extend(seasons.map(|n| format!("{n} {}", if n == 1 { "season" } else { "seasons" })));
        } else {
            parts.extend(length);
        }
        parts.extend(left);
    }
    parts.join(" · ")
}

/// The page is about the title with focus, or the one that last had it.
pub(super) fn show(laptop: &LaptopWindow, view: View, focused: Option<&str>) {
    if view == View::Letters {
        return;
    }
    let ws = laptop.global::<WindowsState>();
    let moved = LIB.with_borrow_mut(|l| {
        let key = focused.and_then(|id| id.strip_prefix("item:")).filter(|k| *k != l.key)?;
        let at = l.titles.iter().position(|t| t.item.id == key)?;
        l.key = key.to_owned();
        Some((l.shelf.1, at))
    });
    if let Some((shelf, cell)) = moved.filter(|_| view == View::Library) {
        data::remember_cell(laptop, shelf, cell);
    }
    let item = LIB.with_borrow(|l| l.titles.get(l.at()).map(|t| t.item.clone()));
    ws.set_lib_title(item.as_ref().map(|i| i.title.as_str()).unwrap_or_default().into());
    ws.set_lib_line(item.as_ref().map(line).unwrap_or_default().into());
    ws.set_lib_progress(item.as_ref().map(progress).unwrap_or(0.0));
    // A letter that's loading keeps the last picture: another one would come in the middle of the zoom.
    if item.is_some() || view != View::Letter {
        follow_art(laptop, item);
    }
}

// ---- The picture behind the page ----

/// It follows the title once focus rests on it.
fn follow_art(laptop: &LaptopWindow, item: Option<MediaItem>) {
    let Some(item) = item else {
        LIB.with_borrow_mut(|l| {
            l.art = None;
            l.timer.stop();
        });
        laptop.global::<WindowsState>().set_lib_has_art(false);
        return;
    };
    let old = LIB.with_borrow(|l| l.art.as_ref().map(|a| ((a.source, &a.id) == (item.source, &item.id), l.settled)));
    match old {
        Some((true, false)) => {}
        // It may have arrived.
        Some((true, true)) => show_art(laptop, false),
        _ => {
            let weak = laptop.as_weak();
            LIB.with_borrow_mut(|l| {
                (l.art, l.settled) = (Some(item), false);
                l.timer.start(TimerMode::SingleShot, ART_AFTER, move || {
                    if let Some(l) = weak.upgrade() {
                        show_art(&l, true);
                    }
                });
            });
            // Nothing is there to keep until then.
            if old.is_none() {
                show_art(laptop, true);
            }
        }
    }
}

/// `ask` fetches it when it isn't there, and those of the titles beside it.
fn show_art(laptop: &LaptopWindow, ask: bool) {
    let Some((item, near)) = LIB.with_borrow_mut(|l| {
        l.settled = true;
        l.timer.stop();
        let at = l.at();
        let near = [at.checked_sub(1), Some(at + 1)].into_iter().flatten().filter_map(|i| l.titles.get(i));
        Some((l.art.clone()?, near.map(|t| t.item.clone()).collect::<Vec<_>>()))
    }) else {
        return;
    };
    let ws = laptop.global::<WindowsState>();
    let Some(art) = data::art(&item, &near, ask) else { return };
    ws.set_lib_has_art(art.is_some());
    if let Some(art) = art {
        ws.set_lib_art(art);
    }
}

// ---- OK ----

/// Browse all, with ten new picks.
pub(super) fn browse(laptop: &LaptopWindow) {
    start_over(laptop);
    LIB.with_borrow_mut(|l| l.letter = false);
    laptop.global::<Library>().invoke_set_browse_all(true);
    tv_nav::set_focused_tile(laptop, 0);
}

fn start_over(laptop: &LaptopWindow) {
    bridge::clear_browse_visit();
    data::reset_browse();
    laptop.global::<Browse>().set_letter(0);
    laptop.global::<Browse>().set_letter_counts(Default::default());
}

/// OK or a click on `id`. Returns what gets focus, if that isn't `id` or the start of a new page.
pub(super) fn activate(laptop: &LaptopWindow, id: &str) -> Option<String> {
    let lib = laptop.global::<Library>();
    let (what, key) = id.split_once(':').unwrap_or((id, ""));
    match what {
        "tab" if lib.get_media_tab() != key => {
            if lib.get_browse_all() {
                start_over(laptop);
            }
            lib.invoke_set_media_tab(key.into());
        }
        "tab" => {}
        "browse" => browse(laptop),
        "library" => {
            lib.invoke_set_browse_all(false);
            return Some("browse".to_owned());
        }
        "back" => {
            LIB.with_borrow_mut(|l| {
                l.letter = false;
                l.key.clear();
            });
            return Some(format!("letter:{}", open_letter(laptop)));
        }
        "letter" => {
            let letter = key.parse().unwrap_or(0);
            let counts: Vec<i32> = laptop.global::<Browse>().get_letter_counts().iter().collect();
            // Asking for a letter before the counts are there would throw them away.
            if letter > 0 && !known(&counts) {
                return None;
            }
            LIB.with_borrow_mut(|l| {
                l.letter = true;
                l.key.clear();
            });
            data::clear_browse();
            bridge::browse::set_letter_immediate(laptop, letter);
            data::load_browse(laptop);
            tv_nav::set_focused_tile(laptop, 0);
        }
        _ => {
            // Opening a page syncs this one.
            let title = LIB.with_borrow(|l| l.titles.iter().find(|t| t.item.id == key).map(|t| t.item.clone()));
            match title {
                // Only Plex titles have a page.
                Some(item) if item.source != SourceKind::Plex => data::send(Command::Play(item)),
                Some(item) if item.kind == MediaKind::Movie => lib.invoke_open_movie(item.id.into()),
                Some(item) => lib.invoke_open_show(item.id.into()),
                None => {}
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn library_texts() {
        let mut it = bridge::tests::item(SourceKind::Plex, "1", "Dune: Part Two");
        it.extra.year = Some(2024);
        assert_eq!((line(&it).as_str(), progress(&it)), ("2024 · 2 h · 1 h left", 0.5));
        it.resume_ms = Some(0);
        assert_eq!((line(&it).as_str(), progress(&it)), ("2024 · 2 h", 0.0));
        (it.kind, it.duration_ms, it.extra.child_count) = (MediaKind::Series, None, Some(3));
        assert_eq!(line(&it), "2024 · 3 seasons");
        (it.kind, it.duration_ms, it.resume_ms) = (MediaKind::Episode, Some(7_200_000), Some(3_600_000));
        (it.subtitle, it.episode_label) = (Some("Trojan's Horse".into()), Some("S2 · E5".into()));
        assert_eq!(line(&it), "S2 E5 · “Trojan's Horse” · 1 h left");

        assert_eq!((count(1, false), count(84, false), count(2, true)), ("1 movie".into(), "84 movies".into(), "2 shows".into()));
        assert_eq!((all_line(10, false), all_line(4, true)), ("10 random picks".into(), "4 shows".into()));
        assert_eq!((pager(0, 3), pager(0, 1), pager(0, 0)), ("1 of 3".into(), String::new(), String::new()));
    }
}
