//! Float Apps (docs/float-dock/float-dock-build-spec.md §8): the last 4 used as big cards, everything
//! else A–Z below. Fills `FloatState.apps`, which is also where the focus targets come from.

use chrono::Utc;
use slint::{Color, ComponentHandle, Model, ModelRc, VecModel};

use super::Target;
use crate::focus::{Dir, Rect};
use crate::{AppsPage, Dash, FloatAppItem, FloatState, HomeState, LaptopWindow};
use crate::words;

const CARDS: usize = 4;
const COLS: usize = 8;
const TOP: f32 = 106.0;
/// First A–Z row under the cards. Without cards it starts at `TOP`.
const GRID_Y: f32 = 572.0;
/// A tile with its name and last used is 238 high.
const ROW_PITCH: f32 = 262.0;
/// Rows that fit once the cards have scrolled away.
const FULL_ROWS: usize = 2;

/// Where everything is, before scrolling.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Layout {
    cards: usize,
    rest: usize,
}

impl Layout {
    fn rows(self) -> usize {
        self.rest.div_ceil(COLS)
    }

    fn grid_y(self) -> f32 {
        if self.cards > 0 { GRID_Y } else { TOP }
    }

    fn rect(self, i: usize) -> Rect {
        if i < self.cards {
            return Rect { x: 110.0 + i as f32 * 431.0, y: TOP, w: 407.0, h: 370.0 };
        }
        let k = i - self.cards;
        Rect {
            x: 125.0 + (k % COLS) as f32 * 214.0,
            y: self.grid_y() + (k / COLS) as f32 * ROW_PITCH,
            w: 170.0,
            h: 170.0,
        }
    }

    /// The page scrolls in steps. Step 0 is the top: the cards and one row, or two rows without
    /// cards. After that two rows show, one further down per step.
    fn last_step(self) -> usize {
        if self.cards > 0 { self.rows().saturating_sub(1) } else { self.rows().saturating_sub(FULL_ROWS) }
    }

    fn scroll(self, step: usize) -> f32 {
        if step == 0 {
            return 0.0;
        }
        let first = if self.cards > 0 { step - 1 } else { step };
        self.grid_y() + first as f32 * ROW_PITCH - TOP
    }

    /// The step nearest to `step` that shows target `i` in full.
    fn step_for(self, step: usize, i: usize) -> usize {
        if i < self.cards {
            return 0;
        }
        let row = (i - self.cards) / COLS;
        let (lo, hi) = if self.cards > 0 { (row, row + 1) } else { ((row + 1).saturating_sub(FULL_ROWS), row) };
        step.clamp(lo, hi).min(self.last_step())
    }

    /// ◀ ▶ stay in their row; the nearest-tile search would jump to another one at its end.
    fn sideways(self, i: usize, dir: Dir) -> usize {
        let (start, end) = if i < self.cards {
            (0, self.cards)
        } else {
            let start = self.cards + (i - self.cards) / COLS * COLS;
            (start, (start + COLS).min(self.cards + self.rest))
        };
        match dir {
            Dir::Left => i.saturating_sub(1).max(start),
            Dir::Right => (i + 1).min(end.saturating_sub(1)),
            _ => i,
        }
    }
}

/// Order on the page: up to 4 by last use, then the rest in `all`'s order (A–Z). Indexes into `all`.
fn order(all: &[String], recent: &[String]) -> (Vec<usize>, usize) {
    let mut out: Vec<usize> = Vec::with_capacity(all.len());
    for id in recent {
        if out.len() == CARDS {
            break;
        }
        // Hidden or removed apps can still be in the history.
        if let Some(i) = all.iter().position(|a| a == id)
            && !out.contains(&i)
        {
            out.push(i);
        }
    }
    let cards = out.len();
    let rest: Vec<usize> = (0..all.len()).filter(|i| !out.contains(i)).collect();
    out.extend(rest);
    (out, cards)
}

/// Near-white and near-black say nothing as a wash: those apps keep the plain background.
fn washes(c: Color) -> bool {
    let (lo, hi) = (c.red().min(c.green()).min(c.blue()), c.red().max(c.green()).max(c.blue()));
    hi >= 48 && lo <= 208
}

fn items(laptop: &LaptopWindow) -> Vec<FloatAppItem> {
    laptop.global::<FloatState>().get_apps().iter().collect()
}

fn layout(items: &[FloatAppItem]) -> Layout {
    let cards = items.iter().filter(|a| a.big).count();
    Layout { cards, rest: items.len() - cards }
}

/// The page's focus targets, unscrolled: `sync_scroll` brings the focused one on screen.
pub(super) fn page_targets(laptop: &LaptopWindow) -> Vec<Target> {
    let items = items(laptop);
    let l = layout(&items);
    items.iter().enumerate().map(|(i, a)| Target { id: format!("app:{}", a.id), rect: l.rect(i) }).collect()
}

/// Fill the page. Keeps what's on screen while the app state is busy.
pub(super) fn sync(laptop: &LaptopWindow) {
    let Some(recent) = crate::bridge::try_recent_apps() else { return };
    let fs = laptop.global::<FloatState>();
    let all: Vec<_> = laptop.global::<AppsPage>().get_apps().iter().collect();
    let ids: Vec<String> = all.iter().map(|a| a.id.to_string()).collect();
    let used: Vec<String> = recent.iter().map(|(id, _)| id.clone()).collect();
    let (order, cards) = order(&ids, &used);
    let l = Layout { cards, rest: order.len() - cards };
    let now = Utc::now().timestamp();
    let new: Vec<FloatAppItem> = order
        .into_iter()
        .enumerate()
        .map(|(i, k)| {
            let (a, r) = (&all[k], l.rect(i));
            let at = recent.iter().find(|(id, _)| *id == ids[k]).map(|(_, at)| *at);
            FloatAppItem {
                id: a.id.clone(),
                name: a.name.clone(),
                meta: at.map(|t| crate::format::last_used(t, now)).unwrap_or_default().into(),
                logo: a.logo.clone(),
                has_logo: a.has_logo,
                color: a.color,
                ink: a.text_color,
                big: i < cards,
                x: r.x,
                y: r.y,
            }
        })
        .collect();

    // Change only the rows that differ, so nothing is rebuilt under the pointer.
    let old = fs.get_apps();
    if old.row_count() == new.len() {
        for (i, item) in new.into_iter().enumerate() {
            if old.row_data(i).as_ref() != Some(&item) {
                old.set_row_data(i, item);
            }
        }
    } else {
        fs.set_apps(ModelRc::new(VecModel::from(new)));
    }

    fs.set_apps_grid_y(l.grid_y());
    fs.set_apps_rest(l.rest > 0);
    let which = if cards > 0 { "Everything else" } else { words::ALL_APPS };
    fs.set_apps_grid_label(format!("{which} · A–Z").into());
    let browser = laptop.global::<Dash>().get_browser_name();
    let browser = if browser.is_empty() { "the browser" } else { browser.as_str() };
    fs.set_apps_how(format!("Full screen in {browser} · F12 or the pill comes back").into());
}

/// Bring target `i` on screen (`None`: only stay inside the page). Returns the new step.
pub(super) fn sync_scroll(laptop: &LaptopWindow, step: usize, i: Option<usize>) -> usize {
    let l = layout(&items(laptop));
    let step = i.map_or(step, |i| l.step_for(step, i)).min(l.last_step());
    laptop.global::<FloatState>().set_apps_scroll(l.scroll(step));
    step
}

/// The background takes the focused app's colour; it stays while the dock has focus.
pub(super) fn sync_wash(laptop: &LaptopWindow, i: usize) {
    let fs = laptop.global::<FloatState>();
    let color = fs.get_apps().row_data(i).map(|a| a.color).filter(|c| washes(*c));
    if let Some(c) = color {
        fs.set_apps_wash(c);
    }
    fs.set_apps_wash_on(color.is_some());
}

/// Where ◀ ▶ go. `None` for the other directions.
pub(super) fn sideways(laptop: &LaptopWindow, i: usize, dir: Dir) -> Option<usize> {
    let l = layout(&items(laptop));
    (matches!(dir, Dir::Left | Dir::Right) && i < l.cards + l.rest).then(|| l.sideways(i, dir))
}

/// OK or a click on a target.
pub(super) fn activate(laptop: &LaptopWindow, id: &str) {
    if let Some(app) = id.strip_prefix("app:") {
        laptop.global::<HomeState>().invoke_launch_app(app.into());
    } else {
        super::no_action(id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::focus;

    fn ids(s: &[&str]) -> Vec<String> {
        s.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn last_four_used_then_the_rest_a_to_z() {
        let all = ids(&["a", "b", "c", "d", "e", "f"]);
        // Removed apps and repeats in the history don't take a card.
        assert_eq!(order(&all, &ids(&["e", "gone", "b", "e", "f", "a", "c"])), (vec![4, 1, 5, 0, 2, 3], 4));
        assert_eq!(order(&all, &ids(&["d"])), (vec![3, 0, 1, 2, 4, 5], 1));
        assert_eq!(order(&all, &[]), (vec![0, 1, 2, 3, 4, 5], 0));
        assert_eq!(order(&[], &ids(&["a"])), (vec![], 0));
    }

    fn layouts() -> impl Iterator<Item = Layout> {
        (0..=CARDS).flat_map(|cards| (0..30).map(move |rest| Layout { cards, rest }))
    }

    #[test]
    fn focused_target_is_always_fully_on_screen() {
        for l in layouts() {
            for i in 0..l.cards + l.rest {
                for from in 0..=l.last_step() {
                    let r = l.rect(i);
                    let y = r.y - l.scroll(l.step_for(from, i));
                    // A tile's name and last used are part of it.
                    let h = if i < l.cards { r.h } else { 238.0 };
                    assert!(y >= TOP && y + h <= 842.0, "{l:?} target {i} from step {from}: y {y}");
                    assert!(r.x >= 110.0 && r.x + r.w <= 1810.0);
                }
            }
        }
        // The usual 12 apps never scroll.
        assert_eq!(Layout { cards: 4, rest: 8 }.last_step(), 0);
        // One step at a time, and no jump while the target already shows.
        let l = Layout { cards: 4, rest: 24 };
        assert_eq!([4, 12, 20].map(|i| l.step_for(0, i)), [0, 1, 2]);
        assert_eq!((l.step_for(2, 12), l.step_for(1, 4), l.step_for(1, 0)), (2, 1, 0));
    }

    #[test]
    fn every_target_can_be_reached() {
        for l in layouts() {
            let n = l.cards + l.rest;
            let rects: Vec<Rect> = (0..n).map(|i| l.rect(i)).collect();
            let mut seen = vec![false; n];
            let mut todo: Vec<usize> = (0..n.min(1)).collect();
            while let Some(i) = todo.pop() {
                if std::mem::replace(&mut seen[i], true) {
                    continue;
                }
                todo.extend([Dir::Left, Dir::Right].map(|d| l.sideways(i, d)));
                todo.extend([Dir::Up, Dir::Down].into_iter().filter_map(|d| focus::next(&rects, i, d)));
            }
            assert!(seen.iter().all(|s| *s), "{l:?}");
        }
    }

    #[test]
    fn sideways_stays_in_the_row() {
        let l = Layout { cards: 2, rest: 10 };
        assert_eq!((l.sideways(0, Dir::Left), l.sideways(0, Dir::Right), l.sideways(1, Dir::Right)), (0, 1, 1));
        assert_eq!((l.sideways(2, Dir::Left), l.sideways(9, Dir::Right)), (2, 9));
        assert_eq!((l.sideways(10, Dir::Left), l.sideways(10, Dir::Right), l.sideways(11, Dir::Right)), (10, 11, 11));
    }

    #[test]
    fn black_and_white_apps_do_not_wash() {
        let c = Color::from_rgb_u8;
        assert!(!washes(c(0x0F, 0x0F, 0x10)) && !washes(c(0xF1, 0xF1, 0xF1)));
        assert!(washes(c(0x12, 0x40, 0x8F)) && washes(c(0xE5, 0x09, 0x14)) && washes(c(0xF4, 0x75, 0x21)));
    }
}
