//! Keeping focus on a dashboard's pages, in Metro, PS5 and Orbit. A dashboard says what a page can
//! focus, where it starts and where the arrows go; this remembers where focus was and puts it back.
//! `tv_nav` has the page stack and the number of the focused target.

use std::collections::HashMap;
use std::hash::Hash;

use super::{FocusSet, Target};
use crate::tv_nav;

/// Focus on the pages of one dashboard. `V` is its list of pages.
pub struct PageFocus<V> {
    /// The `tv_nav` page of the last sync. "" while it's a shared one.
    screen: String,
    pub focus: FocusSet,
    /// The page was just opened: focus belongs on its start, also when that loads later.
    pub fresh: bool,
    /// The list item that last had focus.
    pub selected: HashMap<V, String>,
    /// A collection opened from this movie starts on it.
    pub from_movie: Option<String>,
    /// Search was opened for its results.
    pub results: bool,
}

/// Where focus can go when a page's targets change. Ids that aren't there are passed over.
pub struct Landing<'a> {
    /// `tv_nav`'s number.
    pub from: usize,
    /// What `enter` said.
    pub entered: bool,
    pub start: &'a str,
    /// Before anything else.
    pub want: Option<&'a str>,
    /// Instead of the target that had focus, if that's gone. The start comes after these.
    pub gone: [Option<&'a str>; 2],
}

// Not derived: that would ask the same of `V`.
impl<V> Default for PageFocus<V> {
    fn default() -> Self {
        Self {
            screen: String::new(),
            focus: FocusSet::default(),
            fresh: false,
            selected: HashMap::new(),
            from_movie: None,
            results: false,
        }
    }
}

impl<V: Copy + Eq + Hash> PageFocus<V> {
    pub fn is_on(&self, screen: &str) -> bool {
        self.screen == screen
    }

    /// A shared page is on screen, or this one is about to open again.
    pub fn leave(&mut self) {
        self.screen.clear();
    }

    /// A collection is about to open, maybe from a movie.
    pub fn open_collection(&mut self, movie: Option<String>) {
        self.leave();
        self.from_movie = movie;
    }

    /// Search is about to open on its results.
    pub fn open_results(&mut self) {
        self.leave();
        self.results = true;
    }

    /// The page was used: focus stays where it's put from here on.
    pub fn used(&mut self) {
        (self.fresh, self.from_movie, self.results) = (false, None, false);
    }

    /// `screen` is showing `view`. True: it wasn't before. It's fresh unless Back led to it.
    pub fn enter(&mut self, screen: &str, view: V, from: usize) -> bool {
        if self.is_on(screen) {
            return false;
        }
        self.screen = screen.to_owned();
        self.fresh = from == 0;
        if self.fresh {
            self.selected.remove(&view);
        }
        true
    }

    /// Replace the page's targets, and return the number of the one with focus. An item of its list
    /// is the selected one from then on.
    pub fn land(&mut self, view: V, targets: Vec<Target>, to: Landing, in_list: impl Fn(&str) -> bool) -> usize {
        let place = |id: &str| targets.iter().position(|t| t.id == id);
        let start = place(to.start).unwrap_or(0);
        let gone = to.gone.into_iter().flatten().find_map(place).unwrap_or(start);
        let idx = to
            .want
            .and_then(place)
            .unwrap_or_else(|| self.focus.settle(&targets, to.from, to.entered, self.fresh.then_some(start), gone));
        if let Some(t) = targets.get(idx).filter(|t| in_list(&t.id)) {
            self.selected.insert(view, t.id.clone());
        }
        self.focus.place(targets, idx);
        idx
    }

    /// Where focus goes into the list: on `item`, or on the first one.
    pub fn into_list(&self, item: Option<&str>, in_list: impl Fn(&str) -> bool) -> Option<usize> {
        item.and_then(|id| self.focus.position(id)).or_else(|| self.focus.ids().position(in_list))
    }

    /// The number of `item` in the list, for Slint. 0 when it isn't there.
    pub fn number(&self, item: Option<&str>, in_list: impl Fn(&str) -> bool) -> i32 {
        self.focus.ids().filter(|id| in_list(id)).position(|id| Some(id) == item).unwrap_or(0) as i32
    }

    /// The pointer is on `id`: its number, if focus isn't there yet.
    pub fn pointed(&self, id: &str) -> Option<usize> {
        self.focus.position(id).filter(|i| tv_nav::dock_focused() || tv_nav::focused_tile() != *i)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::focus::Rect;

    fn list(ids: &[&str]) -> Vec<Target> {
        ids.iter().map(|id| Target { id: id.to_string(), rect: Rect { x: 0.0, y: 0.0, w: 1.0, h: 1.0 } }).collect()
    }

    const NOWHERE: Landing = Landing { from: 0, entered: false, start: "", want: None, gone: [None, None] };

    fn item(id: &str) -> bool {
        id.starts_with("item:")
    }

    #[test]
    fn a_page_starts_over_unless_back_led_to_it() {
        let mut p = PageFocus::<u8>::default();
        assert!(p.enter("home", 1, 0) && p.fresh && !p.enter("home", 1, 0));
        p.selected.insert(1, "item:a".into());
        assert!(p.enter("movie", 2, 0));
        // Back: `tv_nav` still knows where focus was, and so does the list.
        assert!(p.enter("home", 1, 3) && !p.fresh);
        assert_eq!(p.selected[&1], "item:a");
        // Opened again from the menu.
        p.leave();
        assert!(p.enter("home", 1, 0) && p.fresh && p.selected.is_empty());
    }

    #[test]
    fn a_fresh_page_follows_its_start_until_it_is_used() {
        let mut p = PageFocus::<u8>::default();
        let entered = p.enter("home", 1, 0);
        assert_eq!(p.land(1, list(&["tab"]), Landing { entered, start: "item:b", ..NOWHERE }, item), 0);
        let loaded = ["tab", "item:a", "item:b"];
        assert_eq!(p.land(1, list(&loaded), Landing { start: "item:b", ..NOWHERE }, item), 2);
        assert_eq!(p.selected[&1], "item:b");
        p.used();
        assert_eq!(p.land(1, list(&loaded), Landing { from: 2, start: "item:a", ..NOWHERE }, item), 2);
    }

    #[test]
    fn a_target_that_is_gone_has_others_to_go_to() {
        let on = |gone, want| {
            let mut p = PageFocus::<u8>::default();
            p.focus.place(list(&["tab", "restart"]), 1);
            p.land(1, list(&["tab", "play", "item:a"]), Landing { from: 1, start: "tab", want, gone, ..NOWHERE }, item)
        };
        assert_eq!(on([Some("play"), Some("item:a")], None), 1);
        assert_eq!(on([Some("trailer"), Some("item:a")], None), 2);
        assert_eq!(on([None, None], None), 0);
        assert_eq!(on([Some("play"), None], Some("item:a")), 2);
        // What it wants isn't there yet.
        assert_eq!(on([Some("play"), None], Some("item:z")), 1);
    }

    #[test]
    fn the_list_is_counted_without_the_buttons() {
        let mut p = PageFocus::<u8>::default();
        p.focus.place(list(&["tab", "item:a", "play", "item:b"]), 0);
        assert_eq!((p.into_list(Some("item:b"), item), p.into_list(Some("item:z"), item), p.into_list(None, item)), (Some(3), Some(1), Some(1)));
        assert_eq!((p.number(Some("item:b"), item), p.number(Some("play"), item), p.number(None, item)), (1, 0, 0));
    }
}
