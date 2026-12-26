//! Where a section's options go, and how the remote moves through them.

use super::rows::Row;
use crate::focus::{Dir, Rect};
use crate::nav::{Target, scroll::Window};

/// ‹ Settings and the section's name, above the options.
pub const HEADER: f32 = 84.0;
const BACK: (f32, f32) = (190.0, 60.0);
pub const ROW_H: f32 = 88.0;
pub const GAP: f32 = 12.0;
const PAD: f32 = 28.0;
const BTN_H: f32 = 56.0;
/// The text field starts after its label.
const FIELD_X: f32 = 360.0;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Button {
    pub id: String,
    pub label: String,
    pub primary: bool,
}

/// An option before it has a place.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Item {
    pub row: Row,
    pub h: f32,
    /// 0–1, 0 hides the bar.
    pub progress: f32,
    pub dim: bool,
    /// Left to right; the main one is last.
    pub buttons: Vec<Button>,
}

impl From<Row> for Item {
    fn from(mut row: Row) -> Self {
        let two = [(&mut row.b2_id, &mut row.b2, false), (&mut row.b1_id, &mut row.b1, row.b1_primary)];
        let buttons = two
            .into_iter()
            .filter(|(id, ..)| !id.is_empty())
            .map(|(id, label, primary)| Button { id: std::mem::take(id), label: std::mem::take(label), primary })
            .collect();
        let h = if row.kind == "head" { 48.0 } else { ROW_H };
        Self { row, h, buttons, ..Default::default() }
    }
}

impl Item {
    pub fn button(mut self, id: String, label: &str) -> Self {
        self.buttons.push(Button { id, label: label.into(), primary: false });
        self
    }
}

/// An option in its place, before scrolling.
#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    pub item: Item,
    pub rect: Rect,
    /// Left to right: the text field, then the buttons; or the whole row.
    pub targets: Vec<Target>,
    /// Room for the name and the hint.
    pub text_w: f32,
}

impl Placed {
    /// The row itself has focus, not something in it.
    fn whole(&self) -> bool {
        self.targets.len() == 1 && self.targets[0].id == self.item.row.key
    }

    /// Where focus lands when it comes from a whole row: the text field, or the main button.
    fn main(&self) -> &Target {
        if self.item.row.kind == "field" { &self.targets[0] } else { &self.targets[self.targets.len() - 1] }
    }
}

/// Rough: the fonts differ per dashboard.
fn button_w(label: &str) -> f32 {
    (label.chars().count() as f32 * 11.5 + 52.0).max(76.0).round()
}

/// The open section's options, in `area`.
#[derive(Default)]
pub struct List {
    pub rows: Vec<Placed>,
    pub back: Option<Target>,
    /// First row in view.
    first: usize,
    window: Option<Window>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Go {
    To(String),
    /// Nothing that way.
    Edge,
}

impl List {
    /// New options in `area`; how far the list is scrolled stays.
    pub fn place(&mut self, items: Vec<Item>, area: Rect) {
        let window = Window { top: area.y + HEADER, bottom: area.y + area.h, gap: GAP };
        let heights: Vec<f32> = items.iter().map(|i| i.h).collect();
        let ys = window.layout(&heights, 0);
        self.rows = items.into_iter().zip(ys).map(|(item, y)| place(item, Rect { x: area.x, y, w: area.w, h: 0.0 })).collect();
        self.back = Some(Target { id: "back".into(), rect: Rect { x: area.x, y: area.y, w: BACK.0, h: BACK.1 } });
        self.window = Some(window);
        self.first = self.first.min(self.last_first());
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Everything that can have focus, where it is on screen now.
    pub fn targets(&self) -> Vec<Target> {
        let scroll = self.scroll();
        let rows = self.rows.iter().flat_map(|r| &r.targets).map(|t| Target {
            rect: Rect { y: t.rect.y - scroll, ..t.rect },
            ..t.clone()
        });
        self.back.iter().cloned().chain(rows).collect()
    }

    /// Focus starts on the first option.
    pub fn start(&self) -> String {
        self.rows.iter().find(|r| !r.targets.is_empty()).map_or("back".into(), |r| r.main().id.clone())
    }

    pub fn scroll(&self) -> f32 {
        match (self.rows.get(self.first), self.window) {
            (Some(r), Some(w)) => r.rect.y - w.top,
            _ => 0.0,
        }
    }

    /// The scroll bar's place and length (0–1); a length of 1: everything shows.
    pub fn bar(&self) -> (f32, f32) {
        let (Some(last), Some(w)) = (self.rows.last(), self.window) else { return (0.0, 1.0) };
        let (all, view) = (last.rect.y + last.rect.h - w.top, w.bottom - w.top);
        if all <= view {
            return (0.0, 1.0);
        }
        let len = view / all;
        ((self.scroll() / all).min(1.0 - len), len)
    }

    fn keep(&self, first: usize, idx: usize) -> usize {
        let Some(w) = self.window else { return 0 };
        let heights: Vec<f32> = self.rows.iter().map(|r| r.rect.h).collect();
        let focusable: Vec<bool> = self.rows.iter().map(|r| !r.targets.is_empty()).collect();
        w.keep_visible(&heights, &focusable, first, idx)
    }

    /// `first` when the list is scrolled to its end.
    fn last_first(&self) -> usize {
        if self.rows.is_empty() { 0 } else { self.keep(0, self.rows.len() - 1) }
    }

    /// Scroll as little as needed to show `id`.
    pub fn show(&mut self, id: &str) {
        match self.line(id) {
            Some(i) => self.first = self.keep(self.first, i),
            None => self.first = 0,
        }
    }

    pub fn wheel(&mut self, up: bool) {
        self.first = if up { self.first.saturating_sub(1) } else { (self.first + 1).min(self.last_first()) };
    }

    fn line(&self, id: &str) -> Option<usize> {
        self.rows.iter().position(|r| r.targets.iter().any(|t| t.id == id))
    }

    /// ◀ ▶ along a row's buttons, ▲ ▼ to the next row that can have focus: never past one, as the
    /// nearest-target search would do between buttons at the right.
    pub fn go(&self, id: &str, dir: Dir) -> Go {
        let to = |t: Option<&Target>| t.map_or(Go::Edge, |t| Go::To(t.id.clone()));
        let below = |from: usize| self.rows[from..].iter().find(|r| !r.targets.is_empty());
        let Some(line) = self.line(id) else {
            return if dir == Dir::Down { to(below(0).map(Placed::main)) } else { Go::Edge };
        };
        let row = &self.rows[line];
        let i = row.targets.iter().position(|t| t.id == id).unwrap_or(0);
        let next = match dir {
            Dir::Left => return to(i.checked_sub(1).and_then(|i| row.targets.get(i))),
            Dir::Right => return to(row.targets.get(i + 1)),
            Dir::Up => self.rows[..line].iter().rev().find(|r| !r.targets.is_empty()),
            Dir::Down => below(line + 1),
        };
        match next {
            Some(n) if row.whole() || n.whole() => to(Some(n.main())),
            // From button to button: the one closest to straight up or down.
            Some(n) => {
                let mid = |t: &Target| t.rect.x + t.rect.w / 2.0;
                let x = mid(&row.targets[i]);
                to(n.targets.iter().min_by(|a, b| (mid(a) - x).abs().total_cmp(&(mid(b) - x).abs())))
            }
            None if dir == Dir::Up => to(self.back.as_ref()),
            None => Go::Edge,
        }
    }
}

fn place(item: Item, at: Rect) -> Placed {
    let rect = Rect { h: item.h, ..at };
    let by = rect.y + (rect.h - BTN_H) / 2.0;
    let mut x = rect.x + rect.w - PAD;
    let mut targets: Vec<Target> = Vec::new();
    for b in item.buttons.iter().rev() {
        let w = button_w(&b.label);
        x -= w;
        targets.push(Target { id: b.id.clone(), rect: Rect { x, y: by, w, h: BTN_H } });
        x -= GAP;
    }
    targets.reverse();
    let text_w = if item.row.kind == "field" {
        let left = rect.x + FIELD_X;
        targets.insert(0, Target { id: item.row.key.clone(), rect: Rect { x: left, y: by, w: x - left, h: BTN_H } });
        FIELD_X - 2.0 * PAD
    } else if !targets.is_empty() {
        x - rect.x - PAD
    } else {
        if !item.row.key.is_empty() {
            targets.push(Target { id: item.row.key.clone(), rect });
        }
        let value = match item.row.kind {
            "switch" => 110.0,
            "nav" | "info" | "note" if !item.row.value.is_empty() => 380.0,
            _ => 0.0,
        };
        rect.w - 2.0 * PAD - value
    };
    Placed { item, rect, targets, text_w }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Rect = Rect { x: 110.0, y: 110.0, w: 1700.0, h: 720.0 };

    fn whole(id: &str) -> Item {
        Row::nav(id, id, "", "Go").into()
    }

    fn list(items: Vec<Item>) -> List {
        let mut l = List::default();
        l.place(items, AREA);
        l
    }

    fn to(id: &str) -> Go {
        Go::To(id.into())
    }

    #[test]
    fn arrows_visit_every_row_in_order() {
        let sites = |i: usize| {
            Item::from(Row::new("buttons", "", "Site")).button(format!("hide:{i}"), "Hide").button(format!("edit:{i}"), "Edit")
        };
        let l = list(vec![sites(0), Row::head("MORE").into(), whole("a"), sites(1)]);
        assert_eq!(l.start(), "edit:0");
        assert_eq!((l.go("back", Dir::Down), l.go("edit:0", Dir::Left)), (to("edit:0"), to("hide:0")));
        // Not past "a", though the next button is straight below.
        assert_eq!((l.go("edit:0", Dir::Down), l.go("hide:0", Dir::Down)), (to("a"), to("a")));
        assert_eq!((l.go("a", Dir::Down), l.go("hide:1", Dir::Up)), (to("edit:1"), to("a")));
        assert_eq!((l.go("a", Dir::Up), l.go("edit:0", Dir::Up)), (to("edit:0"), to("back")));
        for (id, dir) in [("back", Dir::Up), ("back", Dir::Left), ("edit:1", Dir::Down), ("edit:1", Dir::Right), ("a", Dir::Left)] {
            assert_eq!(l.go(id, dir), Go::Edge, "{id} {dir:?}");
        }
    }

    #[test]
    fn button_to_button_goes_straight_down() {
        let row = |i: usize, n: usize| (0..n).fold(Item::from(Row::new("buttons", "", "x")), |r, b| r.button(format!("{i}:{b}"), "Edit"));
        let l = list(vec![row(0, 2), row(1, 4), row(2, 1)]);
        assert_eq!((l.go("0:0", Dir::Down), l.go("0:1", Dir::Down)), (to("1:2"), to("1:3")));
        assert_eq!(l.go("1:0", Dir::Down), to("2:0"));
    }

    #[test]
    fn a_field_is_entered_before_its_buttons() {
        let field = Row { b1: "Save".into(), b1_id: "s".into(), b2: "Cancel".into(), b2_id: "c".into(), ..Row::new("field", "field", "Plex") };
        let l = list(vec![whole("a"), field.into()]);
        assert_eq!((l.go("a", Dir::Down), l.go("field", Dir::Right), l.go("c", Dir::Right)), (to("field"), to("c"), to("s")));
        let t = &l.rows[1].targets;
        assert!(t[0].rect.w > 600.0 && t[0].rect.x + t[0].rect.w < t[1].rect.x);
    }

    #[test]
    fn the_focused_row_is_always_in_view() {
        let mut l = list((0..30).map(|i| whole(&format!("r{i}"))).collect());
        assert_eq!((l.scroll(), l.bar().0), (0.0, 0.0));
        for i in (0..30).chain((0..30).rev()) {
            let id = format!("r{i}");
            l.show(&id);
            let t = l.targets().into_iter().find(|t| t.id == id).unwrap().rect;
            assert!(t.y >= AREA.y + HEADER - 0.01 && t.y + t.h <= AREA.y + AREA.h + 0.01, "{id}: {t:?}");
        }
        assert_eq!(l.scroll(), 0.0);
        // The wheel stops at both ends, and fewer rows scroll back.
        l.wheel(true);
        assert_eq!(l.scroll(), 0.0);
        for _ in 0..50 {
            l.wheel(false);
        }
        let (pos, len) = l.bar();
        assert!((pos + len - 1.0).abs() < 0.03, "{pos} + {len}");
        l.place(vec![whole("r0")], AREA);
        assert_eq!((l.scroll(), l.bar()), (0.0, (0.0, 1.0)));
    }
}
