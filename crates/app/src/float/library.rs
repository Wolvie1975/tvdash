//! Float Library (docs/float-dock/float-dock-build-spec.md §5.1–5.2): the focused title over its
//! backdrop with one shelf below, and See all, the same page with the whole shelf as a grid.
//!
//! Targets, in this order: `poster:<id>`, `see-all`, then the tabs `tab:movies`, `tab:tv`,
//! `tab:browse`, `watch`, the shelves `chip:<n>` and the title's `btn:play|start|page`. The posters
//! come first, so the page starts there. With Watching now open there are only its `watch:<n>` rows.

use std::cell::RefCell;
use std::time::Duration;

use slint::{ComponentHandle, Model, Timer, TimerMode};
use tvdash_core::Command;

use super::nav::{self, Go, Grid, Group};
use super::{Target, browse, titles};
use crate::bridge::float_library::{self as data, Title};
use crate::focus::{Dir, Rect};
use crate::tv_nav::{self, decode_dir, is_back};
use crate::{FloatChipItem, FloatState, LaptopWindow, Library, LibraryLanding};
use crate::words;

/// Posters in the single row, next to See all.
const ROW: usize = 9;
const COLS: usize = 10;
const PITCH_X: f32 = 172.0;
const TABS: [(&str, &str); 3] = [("tab:movies", words::MOVIES), ("tab:tv", words::TV_SERIES), ("tab:browse", words::BROWSE_ALL)];
const MOVIE_SHELVES: [&str; 3] = [words::CONTINUE_WATCHING, words::RECENTLY_ADDED, words::RECENTLY_RELEASED];
const TV_SHELVES: [&str; 3] = [words::CONTINUE_WATCHING, words::START_WATCHING, words::RECENTLY_RELEASED];
/// Rest of the pointer on a shelf before it opens, so the way up to the buttons doesn't change it.
const CHIP_OPENS: Duration = Duration::from_millis(350);

#[derive(Default)]
struct Lib {
    /// See all.
    all: bool,
    /// Watching now is open.
    watching: bool,
    tv: bool,
    shelf: usize,
    titles: Vec<Title>,
    /// The title the page is about: the poster last focused on this shelf.
    key: String,
    /// The shelf the pointer rests on.
    chip: Option<usize>,
    chip_timer: Timer,
}

impl Lib {
    fn hero(&self) -> usize {
        self.titles.iter().position(|t| titles::key(t) == self.key).unwrap_or(0)
    }
}

thread_local! {
    static LIB: RefCell<Lib> = RefCell::new(Lib::default());
}

/// What the focus targets depend on.
#[derive(Debug, Clone, Default)]
struct View {
    all: bool,
    /// Rows of Watching now when it's open.
    rows: Option<usize>,
    posters: Vec<String>,
    /// How many titles See all has; 0 without that card.
    see_all: usize,
    chips: Vec<(usize, String)>,
    shelf: usize,
    tv: bool,
    watching: i32,
    buttons: Vec<(String, f32)>,
    hero: usize,
}

fn poster_rect(all: bool, i: usize) -> Rect {
    if all {
        Grid { n: 0, cols: COLS, pitch_x: PITCH_X }.rect(i)
    } else {
        Rect { x: 110.0 + i as f32 * PITCH_X, y: 610.0, w: nav::POSTER_W, h: 226.0 }
    }
}

/// The targets and their rows from top to bottom.
fn layout(v: &View) -> (Vec<Target>, Vec<Group>) {
    if let Some(n) = v.rows {
        let row = |i: usize| Rect { x: 560.0, y: 184.0 + i as f32 * 108.0, w: 800.0, h: 96.0 };
        let t = (0..n).map(|i| Target { id: format!("watch:{i}"), rect: row(i) }).collect();
        return (t, vec![Group { first: 0, len: n, cols: 1, entry: 0 }]);
    }
    let mut t: Vec<Target> = v
        .posters
        .iter()
        .enumerate()
        .map(|(i, key)| Target { id: format!("poster:{key}"), rect: poster_rect(v.all, i) })
        .collect();
    let posters = t.len();
    if v.see_all > 0 {
        t.push(Target { id: "see-all".into(), rect: poster_rect(false, ROW) });
    }

    let mut tabs: Vec<_> = TABS.iter().map(|(id, label)| (id.to_string(), nav::pill_w(label, 19.0, 26.0))).collect();
    if v.watching > 0 {
        tabs.push(("watch".into(), nav::pill_w(&format!("{} · 2", words::WATCHING_NOW), 17.0, 27.0)));
    }
    let tab0 = t.len();
    t.extend(nav::pills(tabs, 110.0, 50.0, 52.0, 10.0));
    let tab = tab0 + usize::from(v.tv);

    let chip0 = t.len();
    let chips = v.chips.iter().map(|(i, label)| (format!("chip:{i}"), nav::pill_w(label, 17.0, 20.0))).collect();
    t.extend(if v.all { nav::pills_to(chips, 1810.0, 53.0, 46.0, 10.0) } else { nav::pills(chips, 110.0, 544.0, 46.0, 10.0) });
    let chip = chip0 + v.chips.iter().position(|(i, _)| *i == v.shelf).unwrap_or(0);

    let btn0 = t.len();
    t.extend(if v.all {
        nav::pills_to(v.buttons.clone(), 1810.0, 146.0, 60.0, 10.0)
    } else {
        nav::pills(v.buttons.clone(), 110.0, 425.0, 64.0, 12.0)
    });

    let tabs = Group::row(tab0, chip0 - tab0, tab);
    let chips = Group::row(chip0, btn0 - chip0, chip);
    let buttons = Group::row(btn0, t.len() - btn0, btn0);
    let groups = if v.all {
        // The shelves are on the tabs' line here.
        let top = Group::row(tab0, btn0 - tab0, if v.chips.is_empty() { tab } else { chip });
        vec![top, buttons, Group { first: 0, len: posters, cols: COLS, entry: v.hero }]
    } else {
        // The title can be one that only See all shows: that card stands for it.
        vec![tabs, buttons, chips, Group::row(0, tab0, v.hero.min(tab0.saturating_sub(1)))]
    };
    (t, groups)
}

fn view(laptop: &LaptopWindow) -> View {
    let fs = laptop.global::<FloatState>();
    let ll = laptop.global::<LibraryLanding>();
    LIB.with_borrow(|lib| View {
        all: lib.all,
        rows: lib.watching.then(|| ll.get_watching_now_rows().row_count()),
        posters: fs.get_lib_posters().iter().map(|p| p.key.to_string()).collect(),
        see_all: fs.get_lib_see_all().max(0) as usize,
        chips: fs.get_lib_chips().iter().map(|c| (c.shelf as usize, format!("{} {}", c.label, c.count))).collect(),
        shelf: lib.shelf,
        tv: lib.tv,
        watching: ll.get_watching_now_count(),
        buttons: titles::button_widths(fs.get_lib_buttons().iter()),
        hero: lib.hero(),
    })
}

pub(super) fn page_targets(laptop: &LaptopWindow) -> Vec<Target> {
    layout(&view(laptop)).0
}

/// Leaving the Library: the next visit starts on the landing.
pub(super) fn reset() {
    LIB.with_borrow_mut(|lib| {
        (lib.all, lib.watching) = (false, false);
        lib.chip_timer.stop();
    });
}

/// Fill the page. Keeps what's on screen while the app state is busy.
pub(super) fn sync(laptop: &LaptopWindow) {
    let Some(s) = data::shelves(laptop) else { return };
    let fs = laptop.global::<FloatState>();
    let rows = laptop.global::<LibraryLanding>().get_watching_now_rows().row_count();
    let n = s.titles.len();
    let (all, watching) = LIB.with_borrow_mut(|lib| {
        // Another shelf: the title last focused there. A title that's gone: the one in its place.
        let other = (lib.tv, lib.shelf) != (s.tv, s.shelf);
        if other || !s.titles.iter().any(|t| titles::key(t) == lib.key) {
            lib.key = s.titles.get(s.cell.min(n.saturating_sub(1))).map(|t| titles::key(t).to_string()).unwrap_or_default();
        }
        (lib.tv, lib.shelf) = (s.tv, s.shelf);
        lib.titles = s.titles;
        // The last stream ended.
        lib.watching &= rows > 0;
        (lib.all, lib.watching)
    });

    let see_all = !all && n > COLS;
    let shown = if see_all { ROW } else { n };
    LIB.with_borrow(|lib| titles::show_posters(laptop, &lib.titles[..shown], |i| poster_rect(all, i)));
    let names = if s.tv { TV_SHELVES } else { MOVIE_SHELVES };
    let chips = (0..3)
        .filter(|i| s.counts[*i] > 0)
        .map(|i| FloatChipItem { shelf: i as i32, label: names[i].into(), count: s.counts[i] as i32 })
        .collect();
    titles::update(fs.get_lib_chips(), chips, |m| fs.set_lib_chips(m));
    fs.set_lib_see_all(if see_all { n as i32 } else { 0 });
    fs.set_lib_all(all);
    fs.set_lib_watching(watching);
    fs.set_lib_tv(s.tv);
    fs.set_lib_shelf(s.shelf as i32);
    show_hero(laptop);
}

fn show_hero(laptop: &LaptopWindow) {
    LIB.with_borrow(|lib| {
        let i = lib.hero();
        titles::show_hero(laptop, lib.titles.get(i), lib.all);
        titles::follow_art(laptop, &lib.titles, i);
    });
}

/// Focus is on `id`: a poster becomes the page's title.
pub(super) fn on_focus(laptop: &LaptopWindow, id: &str) {
    let Some(key) = id.strip_prefix("poster:") else { return };
    let moved = LIB.with_borrow_mut(|lib| {
        if lib.key == key {
            return None;
        }
        lib.key = key.into();
        Some((lib.shelf, lib.hero()))
    });
    if let Some((shelf, cell)) = moved {
        data::remember_cell(laptop, shelf, cell);
        show_hero(laptop);
    }
}

/// See all: bring target `i` on screen (`None`: only stay inside the page). Returns the new step.
pub(super) fn sync_scroll(laptop: &LaptopWindow, step: usize, i: Option<usize>) -> usize {
    let fs = laptop.global::<FloatState>();
    LIB.with_borrow(|lib| {
        if !lib.all {
            titles::ask_posters(&lib.titles[..lib.titles.len().min(COLS)]);
            fs.set_lib_scroll(0.0);
            return 0;
        }
        let g = Grid { n: lib.titles.len(), cols: COLS, pitch_x: PITCH_X };
        let step = i.filter(|i| *i < g.n).map_or(step, |i| g.step_for(step, i)).min(g.last_step());
        titles::ask_posters(&lib.titles[g.window(step)]);
        fs.set_lib_scroll(step as f32 * nav::ROW_PITCH);
        step
    })
}

/// Remote keys on the page. `None`: not handled here.
pub(super) fn key(laptop: &LaptopWindow, idx: usize, text: &str) -> Option<bool> {
    let v = view(laptop);
    let (targets, groups) = layout(&v);
    let id = targets.get(idx).map(|t| t.id.as_str()).unwrap_or_default();
    if is_back(text) {
        if v.rows.is_some() {
            close_watching(laptop);
        } else if v.all {
            see_all(laptop, false);
        } else if id.starts_with("tab:") || id == "watch" {
            return None;
        } else {
            super::focus_id(laptop, TABS[usize::from(v.tv)].0);
        }
        return Some(true);
    }
    if super::is_play(text) && id.starts_with("poster:") {
        with_hero(|t| titles::play(laptop, t, true));
        return Some(true);
    }
    match nav::go(&groups, idx, decode_dir(text)?) {
        Go::To(i) => {
            super::focus_index(laptop, i);
            if let Some(n) = targets.get(i).and_then(|t| chip_of(&t.id)) {
                select(laptop, n);
            }
        }
        Go::Below if v.rows.is_none() => super::to_dock(laptop),
        Go::Below | Go::End => {}
    }
    Some(true)
}

fn chip_of(id: &str) -> Option<usize> {
    id.strip_prefix("chip:")?.parse().ok()
}

fn with_hero(f: impl FnOnce(&Title)) {
    // `f` can open a page, which syncs this one.
    let t = LIB.with_borrow(|lib| lib.titles.get(lib.hero()).cloned());
    if let Some(t) = t {
        f(&t);
    }
}

/// Show another shelf. Focus stays on its chip.
fn select(laptop: &LaptopWindow, shelf: usize) {
    if LIB.with_borrow(|lib| lib.shelf == shelf) {
        return;
    }
    laptop.global::<LibraryLanding>().invoke_rail_selected(shelf as i32);
    super::sync_page(laptop);
}

/// The pointer moved on `id`: a shelf opens after a short rest.
pub(super) fn hovered(laptop: &LaptopWindow, id: &str) {
    let chip = chip_of(id);
    LIB.with_borrow_mut(|lib| {
        let same = lib.chip == chip && lib.chip_timer.running();
        lib.chip = chip;
        let Some(n) = chip.filter(|n| *n != lib.shelf) else {
            lib.chip_timer.stop();
            return;
        };
        if same {
            return;
        }
        let weak = laptop.as_weak();
        lib.chip_timer.start(TimerMode::SingleShot, CHIP_OPENS, move || {
            if let Some(l) = weak.upgrade()
                && l.global::<FloatState>().get_page_focus() == format!("chip:{n}")
            {
                select(&l, n);
            }
        });
    });
}

/// Into See all or back to the row, on the same poster.
fn see_all(laptop: &LaptopWindow, on: bool) {
    let key = LIB.with_borrow_mut(|lib| {
        lib.all = on;
        lib.titles.get(lib.hero()).map(|t| titles::key(t).to_string()).unwrap_or_default()
    });
    sync(laptop);
    if !super::focus_id(laptop, &format!("poster:{key}")) {
        super::focus_id(laptop, "see-all");
    }
}

fn close_watching(laptop: &LaptopWindow) {
    LIB.with_borrow_mut(|lib| lib.watching = false);
    sync(laptop);
    super::focus_id(laptop, "watch");
}

/// OK or a click on a target.
pub(super) fn activate(laptop: &LaptopWindow, id: &str) {
    let lib = laptop.global::<Library>();
    match id {
        "watch-close" => close_watching(laptop),
        "tab:movies" | "tab:tv" => {
            let tab = &id["tab:".len()..];
            if lib.get_media_tab() != tab {
                lib.invoke_set_media_tab(tab.into());
                tv_nav::sync(laptop);
            }
        }
        "tab:browse" => browse::open(laptop),
        "see-all" => see_all(laptop, true),
        "watch" => {
            LIB.with_borrow_mut(|lib| lib.watching = true);
            data::send(Command::RefreshSessions);
            sync(laptop);
            super::focus_index(laptop, 0);
        }
        _ => {
            if let Some(n) = chip_of(id) {
                select(laptop, n);
            } else if let Some(i) = id.strip_prefix("watch:").and_then(|n| n.parse().ok()) {
                close_watching(laptop);
                laptop.global::<LibraryLanding>().invoke_select_watching_now(i);
            } else if id.starts_with("poster:") {
                with_hero(|t| titles::open(laptop, t));
            } else {
                with_hero(|t| titles::press(laptop, t, id));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a_view(all: bool, n: usize, shelves: usize, buttons: usize, watching: bool) -> View {
        let see_all = if !all && n > COLS { n } else { 0 };
        let labels = ["Resume S12 E10", "From start", "Movie page"];
        View {
            all,
            rows: None,
            posters: (0..if see_all > 0 { ROW } else { n }).map(|i| i.to_string()).collect(),
            see_all,
            chips: (0..shelves).map(|i| (i, format!("{} 60", TV_SHELVES[i]))).collect(),
            shelf: shelves.saturating_sub(1),
            tv: true,
            watching: i32::from(watching),
            buttons: ["btn:play", "btn:start", "btn:page"][..buttons]
                .iter()
                .zip(labels)
                .map(|(id, l)| (id.to_string(), nav::pill_w(l, 22.0, 47.0)))
                .collect(),
            hero: 0,
        }
    }

    #[test]
    fn every_target_can_be_reached_and_none_overlap() {
        for all in [false, true] {
            for n in [0, 1, 9, 10, 11, 60] {
                for shelves in 0..=3 {
                    for buttons in 0..=3 {
                        for watching in [false, true] {
                            // A shelf with titles has a chip, and a title has buttons.
                            if (n > 0) != (shelves > 0) || (n > 0) != (buttons > 0) {
                                continue;
                            }
                            let v = a_view(all, n, shelves, buttons, watching);
                            let (t, g) = layout(&v);
                            let grid = Grid { n, cols: COLS, pitch_x: PITCH_X };
                            let y = |i: usize| {
                                let step = if all && i < n { grid.step_for(0, i) } else { 0 };
                                t[i].rect.y - step as f32 * nav::ROW_PITCH
                            };
                            // Targets of a scrolled grid don't overlap the header before scrolling either.
                            nav::tests::check(&t, |_, _| None, &g, y);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_landing_goes_row_shelves_buttons_tabs() {
        let mut v = a_view(false, 24, 3, 3, true);
        v.hero = 4;
        let (t, g) = layout(&v);
        let walk = |from: &str, dir: Dir| {
            let i = t.iter().position(|t| t.id == from).unwrap();
            match nav::go(&g, i, dir) {
                Go::To(i) => t[i].id.clone(),
                other => format!("{other:?}"),
            }
        };
        assert_eq!(walk("poster:4", Dir::Up), "chip:2");
        assert_eq!(walk("chip:2", Dir::Up), "btn:play");
        assert_eq!(walk("btn:start", Dir::Up), "tab:tv");
        assert_eq!(walk("tab:browse", Dir::Right), "watch");
        assert_eq!(walk("tab:movies", Dir::Down), "btn:play");
        assert_eq!(walk("btn:page", Dir::Down), "chip:2");
        // Back to the poster the page is about, and past the ninth to See all.
        assert_eq!(walk("chip:0", Dir::Down), "poster:4");
        assert_eq!(walk("poster:8", Dir::Right), "see-all");
        assert_eq!((walk("see-all", Dir::Right), walk("see-all", Dir::Down)), ("End".into(), "Below".into()));
        v.hero = 14;
        let (t, g) = layout(&v);
        let chip = t.iter().position(|t| t.id == "chip:0").unwrap();
        assert_eq!(nav::go(&g, chip, Dir::Down), Go::To(ROW));
    }

    #[test]
    fn watching_now_has_only_its_rows() {
        let v = View { rows: Some(6), ..a_view(false, 24, 3, 3, true) };
        let (t, g) = layout(&v);
        assert_eq!(t.iter().map(|t| t.id.as_str()).collect::<Vec<_>>()[..2], ["watch:0", "watch:1"]);
        nav::tests::check(&t, |_, _| None, &g, |i| t[i].rect.y);
    }
}
