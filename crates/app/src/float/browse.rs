//! Float Browse all (docs/float-dock/float-dock-build-spec.md §5.3): 10 random picks or one letter,
//! the focused title above them, and the A–Z bar on the right.
//!
//! Targets, in this order: `poster:<id>`, `br:back`, `br:movies`, `br:tv`, the title's
//! `btn:play|start|page`, and `br:bar`. Slint also sends `letter:<n>` for a letter on the bar.

use std::cell::RefCell;
use std::time::Duration;

use slint::{ComponentHandle, Model, Timer, TimerMode};

use super::nav::{self, Go, Grid, Group};
use super::{Target, library, titles};
use crate::bridge::float_library::{self as data, Title};
use crate::focus::{Dir, Rect};
use crate::orbit::letters::LETTERS;
use crate::tv_nav::{self, decode_dir, is_back, is_ok};
use crate::{Browse, FloatLetterItem, FloatState, LaptopWindow, Library};

const PITCH_X: f32 = 170.0;
const BAR: Rect = Rect { x: 1746.0, y: 58.0, w: 64.0, h: 782.0 };
/// Rest on a letter before its titles load.
const LOAD_AFTER: Duration = Duration::from_millis(250);

#[derive(Default)]
struct Br {
    titles: Vec<Title>,
    /// The title the page is about: the poster last focused.
    key: String,
    load: Timer,
}

impl Br {
    fn hero(&self) -> usize {
        self.titles.iter().position(|t| titles::key(t) == self.key).unwrap_or(0)
    }
}

thread_local! {
    static BR: RefCell<Br> = RefCell::new(Br::default());
}

fn grid(letter: usize, n: usize) -> Grid {
    // All leaves the right half to the title's art.
    Grid { n, cols: if letter == 0 { 5 } else { 9 }, pitch_x: PITCH_X }
}

fn layout(letter: usize, posters: &[String], tv: bool, buttons: Vec<(String, f32)>, hero: usize) -> (Vec<Target>, Vec<Group>) {
    let g = grid(letter, posters.len());
    let mut t: Vec<Target> =
        posters.iter().enumerate().map(|(i, key)| Target { id: format!("poster:{key}"), rect: g.rect(i) }).collect();
    let head = t.len();
    t.push(Target { id: "br:back".into(), rect: Rect { x: 110.0, y: 50.0, w: 130.0, h: 52.0 } });
    t.push(Target { id: "br:movies".into(), rect: Rect { x: 1372.0, y: 50.0, w: 110.0, h: 54.0 } });
    t.push(Target { id: "br:tv".into(), rect: Rect { x: 1486.0, y: 50.0, w: 136.0, h: 54.0 } });
    let btn = t.len();
    t.extend(nav::pills_to(buttons, 1622.0, 144.0, 60.0, 10.0));
    let groups = vec![
        Group::row(head, 3, head + 1 + usize::from(tv)),
        Group::row(btn, t.len() - btn, btn),
        Group { first: 0, len: g.n, cols: g.cols, entry: hero },
    ];
    t.push(Target { id: "br:bar".into(), rect: BAR });
    (t, groups)
}

/// ▶ at the end of a row goes to the bar, ◀ from there to the title's poster.
fn bar_nav(bar: usize, posters: usize, hero: usize, i: usize, dir: Dir, go: Go) -> Option<usize> {
    match dir {
        Dir::Left if i == bar => Some(if posters > 0 { hero } else { 0 }),
        Dir::Right if i != bar && go == Go::End => Some(bar),
        _ => None,
    }
}

/// The next letter with titles; the same one at the ends.
fn next_letter(counts: &[i32], from: usize, down: bool) -> usize {
    // Before All has loaded nothing is known about the letters.
    let known = counts.iter().skip(1).any(|n| *n > 0);
    let has = |i: &usize| !known || *i == 0 || counts.get(*i).is_none_or(|n| *n > 0);
    let next = if down { (from + 1..LETTERS.len()).find(has) } else { (0..from).rev().find(has) };
    next.unwrap_or(from)
}

fn current(laptop: &LaptopWindow) -> (Vec<Target>, Vec<Group>) {
    let fs = laptop.global::<FloatState>();
    let posters: Vec<String> = fs.get_lib_posters().iter().map(|p| p.key.to_string()).collect();
    let letter = laptop.global::<Browse>().get_letter().max(0) as usize;
    let hero = BR.with_borrow(|b| b.hero());
    layout(letter, &posters, fs.get_lib_tv(), titles::button_widths(fs.get_lib_buttons().iter()), hero)
}

pub(super) fn page_targets(laptop: &LaptopWindow) -> Vec<Target> {
    current(laptop).0
}

/// From the Library's tab: 10 new picks.
pub(super) fn open(laptop: &LaptopWindow) {
    start_over(laptop);
    laptop.global::<Library>().invoke_set_browse_all(true);
    super::enter(laptop);
}

fn start_over(laptop: &LaptopWindow) {
    BR.with_borrow_mut(|b| {
        b.key.clear();
        b.load.stop();
    });
    data::reset_browse();
    laptop.global::<Browse>().set_letter(0);
}

fn close(laptop: &LaptopWindow) {
    BR.with_borrow(|b| b.load.stop());
    laptop.global::<Library>().invoke_set_browse_all(false);
    library::sync(laptop);
    super::focus_id(laptop, "tab:browse");
}

/// "2026 · 10 random picks, new each visit", "1999 · 7 of 27"
fn line(t: &Title, letter: usize, i: usize, n: usize) -> String {
    let what = match letter {
        0 if n >= 10 => format!("{n} random picks, new each visit"),
        _ => format!("{} of {n}", i + 1),
    };
    titles::year(t).into_iter().chain([what]).collect::<Vec<_>>().join(" · ")
}

/// Fill the page. Keeps what's on screen while the app state is busy.
pub(super) fn sync(laptop: &LaptopWindow) {
    let Some(list) = data::browse(laptop) else { return };
    let (fs, br) = (laptop.global::<FloatState>(), laptop.global::<Browse>());
    let letter = br.get_letter().max(0) as usize;
    BR.with_borrow_mut(|b| {
        b.titles = list;
        let key = b.titles.get(b.hero()).map(|t| titles::key(t).to_string()).unwrap_or_default();
        b.key = key;
        let g = grid(letter, b.titles.len());
        titles::show_posters(laptop, &b.titles, |i| g.rect(i));
    });
    let counts: Vec<i32> = br.get_letter_counts().iter().collect();
    let known = counts.iter().skip(1).any(|n| *n > 0);
    let letters = LETTERS
        .iter()
        .enumerate()
        .map(|(i, l)| FloatLetterItem { label: (*l).into(), empty: known && i > 0 && counts.get(i) == Some(&0) })
        .collect();
    titles::update(fs.get_br_letters(), letters, |m| fs.set_br_letters(m));
    fs.set_lib_tv(laptop.global::<Library>().get_media_tab() == "tv");
    show_hero(laptop);
}

fn show_hero(laptop: &LaptopWindow) {
    let letter = laptop.global::<Browse>().get_letter().max(0) as usize;
    BR.with_borrow(|b| {
        let i = b.hero();
        let t = b.titles.get(i);
        titles::show_hero(laptop, t, true);
        let line = t.map(|t| line(t, letter, i, b.titles.len())).unwrap_or_default();
        laptop.global::<FloatState>().set_lib_line(line.into());
        titles::follow_art(laptop, &b.titles, i);
    });
}

/// Focus is on `id`: a poster becomes the page's title.
pub(super) fn on_focus(laptop: &LaptopWindow, id: &str) {
    let Some(key) = id.strip_prefix("poster:") else { return };
    let moved = BR.with_borrow_mut(|b| std::mem::replace(&mut b.key, key.into()) != key);
    if moved {
        show_hero(laptop);
    }
}

/// Bring target `i` on screen (`None`: only stay inside the page). Returns the new step.
pub(super) fn sync_scroll(laptop: &LaptopWindow, step: usize, i: Option<usize>) -> usize {
    let letter = laptop.global::<Browse>().get_letter().max(0) as usize;
    BR.with_borrow(|b| {
        let g = grid(letter, b.titles.len());
        let step = i.filter(|i| *i < g.n).map_or(step, |i| g.step_for(step, i)).min(g.last_step());
        titles::ask_posters(&b.titles[g.window(step)]);
        laptop.global::<FloatState>().set_lib_scroll(step as f32 * nav::ROW_PITCH);
        step
    })
}

/// Move the bar to `i`. Its titles load after a short rest, or at once with `now`.
pub(super) fn letter(laptop: &LaptopWindow, i: usize, now: bool) {
    let br = laptop.global::<Browse>();
    let empty = laptop.global::<FloatState>().get_br_letters().row_data(i).is_none_or(|l| l.empty);
    let same = br.get_letter() == i as i32;
    if empty || (same && !now) {
        return;
    }
    if !same {
        crate::bridge::browse::set_letter_immediate(laptop, i);
    }
    if now {
        load(laptop);
        return;
    }
    let weak = laptop.as_weak();
    BR.with_borrow(|b| {
        b.load.start(TimerMode::SingleShot, LOAD_AFTER, move || {
            if let Some(l) = weak.upgrade() {
                load(&l);
            }
        });
    });
}

fn load(laptop: &LaptopWindow) {
    BR.with_borrow(|b| b.load.stop());
    super::scroll_to_top();
    data::load_browse(laptop);
    // A letter from this visit is there already.
    tv_nav::sync(laptop);
}

/// Remote keys on the page. `None`: not handled here.
pub(super) fn key(laptop: &LaptopWindow, idx: usize, text: &str) -> Option<bool> {
    if is_back(text) {
        close(laptop);
        return Some(true);
    }
    let (targets, groups) = current(laptop);
    let bar = targets.len() - 1;
    let br = laptop.global::<Browse>();
    let at = br.get_letter().max(0) as usize;
    if idx == bar && is_ok(text) {
        letter(laptop, at, true);
        return Some(true);
    }
    if super::is_play(text) && targets.get(idx).is_some_and(|t| t.id.starts_with("poster:")) {
        with_hero(|t| titles::play(laptop, t, true));
        return Some(true);
    }
    let dir = decode_dir(text)?;
    if idx == bar && matches!(dir, Dir::Up | Dir::Down) {
        let counts: Vec<i32> = br.get_letter_counts().iter().collect();
        letter(laptop, next_letter(&counts, at, dir == Dir::Down), false);
        return Some(true);
    }
    let go = nav::go(&groups, idx, dir);
    let (posters, hero) = BR.with_borrow(|b| (b.titles.len(), b.hero()));
    match (bar_nav(bar, posters, hero, idx, dir, go), go) {
        (Some(i), _) | (None, Go::To(i)) => super::focus_index(laptop, i),
        (None, Go::Below) => super::to_dock(laptop),
        (None, Go::End) => {}
    }
    Some(true)
}

fn with_hero(f: impl FnOnce(&Title)) {
    // `f` can open a page, which syncs this one.
    let t = BR.with_borrow(|b| b.titles.get(b.hero()).cloned());
    if let Some(t) = t {
        f(&t);
    }
}

/// OK or a click on a target.
pub(super) fn activate(laptop: &LaptopWindow, id: &str) {
    let lib = laptop.global::<Library>();
    match id {
        "br:back" => close(laptop),
        "br:movies" | "br:tv" => {
            let tab = &id["br:".len()..];
            if lib.get_media_tab() != tab {
                start_over(laptop);
                super::scroll_to_top();
                lib.invoke_set_media_tab(tab.into());
                tv_nav::sync(laptop);
            }
        }
        "br:bar" => {}
        _ if id.starts_with("poster:") => with_hero(|t| titles::open(laptop, t)),
        _ => with_hero(|t| titles::press(laptop, t, id)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_target_can_be_reached_and_none_overlap() {
        for (letter, n) in [(0, 0), (0, 3), (0, 10), (5, 0), (5, 1), (5, 9), (5, 27), (5, 200)] {
            for tv in [false, true] {
                let labels = [("btn:play", "Resume S12 E10"), ("btn:start", "From start"), ("btn:page", "Movie page")];
                let buttons = labels.iter().take(if n > 0 { 3 } else { 0 });
                let buttons = buttons.map(|(id, l)| (id.to_string(), nav::pill_w(l, 22.0, 47.0))).collect();
                let posters: Vec<String> = (0..n).map(|i| i.to_string()).collect();
                let (t, g) = layout(letter, &posters, tv, buttons, 0);
                let bar = t.len() - 1;
                let grid = grid(letter, n);
                let y = |i: usize| {
                    let step = if i < n { grid.step_for(0, i) } else { 0 };
                    t[i].rect.y - step as f32 * nav::ROW_PITCH
                };
                nav::tests::check(&t, |i, dir| bar_nav(bar, n, 0, i, dir, nav::go(&g, i, dir)), &g, y);
            }
        }
    }

    #[test]
    fn letters_without_titles_are_skipped() {
        let mut counts = vec![0; LETTERS.len()];
        (counts[0], counts[2], counts[5]) = (40, 3, 9);
        assert_eq!(next_letter(&counts, 0, true), 2);
        assert_eq!(next_letter(&counts, 2, true), 5);
        assert_eq!((next_letter(&counts, 5, true), next_letter(&counts, 2, false), next_letter(&counts, 0, false)), (5, 0, 0));
        // Nothing known yet: one by one.
        assert_eq!(next_letter(&[], 0, true), 1);
        assert_eq!(next_letter(&[40], 27, true), 27);
    }

    #[test]
    fn the_line_says_where_you_are() {
        let t = titles::tests::movie("1", 0, 0);
        assert_eq!(line(&t, 0, 3, 10), "2019 · 10 random picks, new each visit");
        assert_eq!(line(&t, 13, 6, 27), "2019 · 7 of 27");
    }
}
