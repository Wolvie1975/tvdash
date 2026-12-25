//! Focus shared by the dashboards. A page lists what can have focus (an id Slint knows and its
//! place on the 1920 × 1080 design), and this keeps track of it. How a page looks stays with its
//! dashboard. See `docs/unified-base/build-spec.md`.

pub mod decades;
pub mod rows;
pub mod scroll;

use crate::focus::{self, Dir, Rect};

/// Something that can have focus: its id and its place in 1920 × 1080 design px.
#[derive(Debug, Clone, PartialEq)]
pub struct Target {
    pub id: String,
    pub rect: Rect,
}

/// What can have focus on the current page, and which one has it.
#[derive(Default)]
pub struct FocusSet {
    screen: String,
    targets: Vec<Target>,
    focus: usize,
    /// The page's start target at the last rebuild (a loading page may start somewhere else).
    start: String,
}

impl FocusSet {
    /// Replace the targets. Focus stays on the same id, unless the screen changed, the id is gone,
    /// or focus was still on the old start target and the start moved (a page finished loading).
    pub fn rebuild(&mut self, screen: &str, targets: Vec<Target>, start: String) {
        let keep = self
            .focused_on(screen)
            .filter(|id| !(*id == self.start && start != self.start))
            .filter(|id| targets.iter().any(|t| t.id == *id))
            .unwrap_or(&start);
        let focus = targets.iter().position(|t| t.id == keep).unwrap_or(0);
        self.focus = focus;
        self.screen = screen.to_owned();
        self.start = start;
        self.targets = targets;
    }

    /// Replace the targets, with focus on number `idx`. For a page that decides itself where focus goes.
    pub fn place(&mut self, targets: Vec<Target>, idx: usize) {
        (self.targets, self.focus) = (targets, idx);
    }

    /// The same targets, in the same order.
    pub fn same_ids(&self, targets: &[Target]) -> bool {
        self.targets.iter().map(|t| &t.id).eq(targets.iter().map(|t| &t.id))
    }

    /// Where the focused target is in `targets`, or `gone` when it isn't there any more.
    pub fn follow(&self, targets: &[Target], gone: usize) -> usize {
        match self.focused_id() {
            Some(id) => targets.iter().position(|t| t.id == id).unwrap_or(gone),
            None => self.focus.min(targets.len().saturating_sub(1)),
        }
    }

    /// Which of `targets` gets focus on a page that keeps it here, while `tv_nav` has the page stack.
    /// `from` is `tv_nav`'s number: another one than ours means it opened the page (`entered`) or
    /// went Back to it. Otherwise focus stays on the same id, or goes to `gone` without it.
    /// `start` is for a page that was just opened and hasn't been used yet.
    pub fn settle(&self, targets: &[Target], from: usize, entered: bool, start: Option<usize>, gone: usize) -> usize {
        if let Some(start) = start {
            start
        } else if !entered && from == self.focus && !self.same_ids(targets) {
            self.follow(targets, gone)
        } else if from < targets.len() || targets.is_empty() {
            from
        } else {
            0
        }
    }

    pub fn position(&self, id: &str) -> Option<usize> {
        self.targets.iter().position(|t| t.id == id)
    }

    /// The screen of the last rebuild.
    pub fn screen(&self) -> &str {
        &self.screen
    }

    pub fn focused_id(&self) -> Option<&str> {
        self.id_at(self.focus)
    }

    pub fn id_at(&self, idx: usize) -> Option<&str> {
        self.targets.get(idx).map(|t| t.id.as_str())
    }

    /// The focused target's place in the list.
    pub fn index(&self) -> usize {
        self.focus
    }

    /// The focused id, if the last rebuild was for `screen`.
    pub fn focused_on(&self, screen: &str) -> Option<&str> {
        if self.screen == screen { self.focused_id() } else { None }
    }

    /// Focus the target with `id`. `None` = the page has no such target, `Some(true)` = focus moved.
    pub fn focus_id(&mut self, id: &str) -> Option<bool> {
        let idx = self.targets.iter().position(|t| t.id == id)?;
        let moved = idx != self.focus;
        self.focus = idx;
        Some(moved)
    }

    /// The id an arrow key goes to. Doesn't move focus.
    pub fn step(&self, dir: Dir) -> Option<&str> {
        focus::next(&self.rects(), self.focus, dir).map(|i| self.targets[i].id.as_str())
    }

    pub fn rects(&self) -> Vec<Rect> {
        self.targets.iter().map(|t| t.rect).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One column, top to bottom.
    fn column(ids: &[&str]) -> Vec<Target> {
        ids.iter()
            .enumerate()
            .map(|(i, id)| Target { id: id.to_string(), rect: Rect { x: 0.0, y: i as f32 * 100.0, w: 200.0, h: 80.0 } })
            .collect()
    }

    fn on(ids: &[&str], start: &str, focused: &str) -> FocusSet {
        let mut f = FocusSet::default();
        f.rebuild("page", column(ids), start.into());
        assert!(f.focus_id(focused).is_some());
        f
    }

    #[test]
    fn focus_keeps_its_id_when_rows_are_added_above() {
        let mut f = on(&["a", "b"], "a", "b");
        f.rebuild("page", column(&["a", "new", "b"]), "a".into());
        assert_eq!(f.focused_id(), Some("b"));
    }

    #[test]
    fn a_missing_id_falls_back_to_the_start() {
        let mut f = on(&["rail", "a", "b"], "a", "b");
        f.rebuild("page", column(&["rail", "a"]), "a".into());
        assert_eq!(f.focused_id(), Some("a"));
        // Without the start either: the first target.
        f.rebuild("page", column(&["rail"]), "gone".into());
        assert_eq!(f.focused_id(), Some("rail"));
    }

    #[test]
    fn a_new_screen_starts_on_its_start() {
        let mut f = on(&["rail", "a", "b"], "a", "rail");
        assert_eq!((f.focused_on("page"), f.focused_on("other")), (Some("rail"), None));
        f.rebuild("other", column(&["rail", "x"]), "x".into());
        assert_eq!((f.screen(), f.focused_id()), ("other", Some("x")));
    }

    #[test]
    fn focus_follows_a_start_that_moves_while_loading() {
        let mut f = on(&["back"], "back", "back");
        f.rebuild("page", column(&["back", "play"]), "play".into());
        assert_eq!(f.focused_id(), Some("play"));
        // Not when focus was somewhere else.
        let mut f = on(&["rail", "back"], "back", "rail");
        f.rebuild("page", column(&["rail", "back", "play"]), "play".into());
        assert_eq!(f.focused_id(), Some("rail"));
    }

    #[test]
    fn arrows_find_the_next_target_or_nothing() {
        let mut f = on(&["a", "b"], "a", "a");
        assert_eq!((f.step(Dir::Down), f.step(Dir::Up), f.step(Dir::Left)), (Some("b"), None, None));
        assert_eq!(f.focused_id(), Some("a"));
        assert_eq!((f.focus_id("b"), f.focus_id("b"), f.focus_id("nope")), (Some(true), Some(false), None));
        assert_eq!(f.focused_id(), Some("b"));
    }

    #[test]
    fn focus_can_be_followed_to_another_list() {
        let playing = ["hero:play", "hero:restart", "card", "up:0"];
        let stopped = ["hero:play", "card", "up:0"];
        let follow = |old: &[&str], new: &[&str], idx| {
            let mut f = FocusSet::default();
            f.place(column(old), idx);
            f.follow(&column(new), 0)
        };
        assert_eq!((follow(&playing, &stopped, 3), follow(&stopped, &playing, 1)), (2, 2));
        // Its button is gone: back to the default.
        assert_eq!(follow(&playing, &stopped, 1), 0);
        // Nothing was there before: the same number, inside the list.
        assert_eq!(follow(&[], &stopped, 9), 2);
        let mut f = FocusSet::default();
        f.place(column(&playing), 0);
        assert!(f.same_ids(&column(&playing)) && !f.same_ids(&column(&stopped)));
    }

    #[test]
    fn focus_settles_on_what_tv_nav_asks_for_or_stays_on_its_target() {
        let mut f = FocusSet::default();
        f.place(column(&["a", "b", "c"]), 2);
        let new = column(&["x", "a", "b", "c"]);
        assert_eq!(f.settle(&new, 2, false, None, 0), 3); // the same target
        assert_eq!(f.settle(&new, 1, false, None, 0), 1); // `tv_nav` moved it
        assert_eq!(f.settle(&new, 2, true, None, 0), 2); // Back to the page
        assert_eq!(f.settle(&new, 9, true, None, 0), 0); // the list got shorter
        assert_eq!(f.settle(&new, 0, true, Some(2), 0), 2); // just opened
        assert_eq!(f.settle(&column(&["x", "a"]), 2, false, None, 1), 1); // it's gone
    }

    #[test]
    fn an_empty_page_has_no_focus() {
        let mut f = FocusSet::default();
        f.rebuild("page", Vec::new(), "a".into());
        assert_eq!((f.focused_id(), f.step(Dir::Down)), (None, None));
    }
}
