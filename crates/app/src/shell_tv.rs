//! TV-only shell state: tabs, page stack, Back navigation, and per-page focus memory (§4.2).

use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tab {
    Home = 0,
    Apps = 1,
    Library = 2,
    Collections = 3,
    Sports = 4,
    Settings = 5,
    Information = 7,
}

impl Tab {
    pub fn from_index(idx: usize) -> Option<Self> {
        match idx {
            0 => Some(Self::Home),
            1 => Some(Self::Apps),
            2 => Some(Self::Library),
            3 => Some(Self::Collections),
            4 => Some(Self::Sports),
            5 => Some(Self::Settings),
            7 => Some(Self::Information),
            _ => None,
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Home => Self::Apps,
            Self::Apps => Self::Information,
            Self::Information => Self::Library,
            Self::Library => Self::Collections,
            Self::Collections => Self::Sports,
            Self::Sports => Self::Settings,
            Self::Settings => Self::Settings,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            Self::Home => Self::Home,
            Self::Apps => Self::Home,
            Self::Information => Self::Apps,
            Self::Library => Self::Information,
            Self::Collections => Self::Library,
            Self::Sports => Self::Collections,
            Self::Settings => Self::Sports,
        }
    }

    pub fn page(self) -> Page {
        match self {
            Self::Home => Page::Home,
            Self::Apps => Page::Apps,
            Self::Information => Page::Information,
            Self::Library => Page::Library,
            Self::Collections => Page::Collections,
            Self::Sports => Page::Sports,
            Self::Settings => Page::Settings,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Page {
    Home,
    Apps,
    Information,
    Library,
    Show(String),
    Movie,
    Collection(String),
    Collections,
    Sports,
    Search,
    Settings,
    DashboardPicker,
    QuickSwitchPicker,
    ClockFacePicker,
}

#[derive(Debug, Clone)]
pub struct ShellState {
    pub tab: Tab,
    pub stack: Vec<Page>,
    pub bar_focused: bool,
    pub focused_tile: usize,
    pub last_focus: HashMap<Page, usize>,
    /// Sports tab turned off in Settings: skipped by ‹ › and ignored when clicked.
    pub sports_hidden: bool,
}

impl Default for ShellState {
    fn default() -> Self {
        Self {
            tab: Tab::Home,
            stack: vec![Page::Home],
            bar_focused: false,
            focused_tile: 0, // Hero tile on Home
            last_focus: HashMap::new(),
            sports_hidden: true,
        }
    }
}

impl ShellState {
    pub fn current(&self) -> &Page {
        self.stack.last().unwrap_or(&Page::Home)
    }

    pub fn save_focus(&mut self) {
        let page = self.current().clone();
        self.last_focus.insert(page, self.focused_tile);
    }

    /// Whether `tab` is in the nav bar.
    pub fn tab_shown(&self, tab: Tab) -> bool {
        !(self.sports_hidden && tab == Tab::Sports)
    }

    /// The shown tab right of the current one (stays put at the end).
    pub fn next_tab(&self) -> Tab {
        let next = self.tab.next();
        if self.tab_shown(next) { next } else { next.next() }
    }

    /// The shown tab left of the current one (stays put at the start).
    pub fn prev_tab(&self) -> Tab {
        let prev = self.tab.prev();
        if self.tab_shown(prev) { prev } else { prev.prev() }
    }

    /// Switch top-level tab immediately, restoring the last focused tile on that page.
    pub fn switch_tab(&mut self, tab: Tab) {
        self.save_focus();
        self.tab = tab;
        let page = tab.page();
        self.focused_tile = self.last_focus.get(&page).copied().unwrap_or(0);
        self.stack = vec![page];
    }

    /// Push a detail or Search page onto the stack.
    pub fn push(&mut self, page: Page) {
        self.save_focus();
        self.bar_focused = false;
        self.focused_tile = self.last_focus.get(&page).copied().unwrap_or(0);
        self.stack.push(page);
    }

    /// Back: pop detail page → go to Home tab → (on Home) no-op.
    /// Returns `true` if navigation state changed.
    pub fn back(&mut self) -> bool {
        if self.stack.len() > 1 {
            self.save_focus();
            self.stack.pop();
            self.bar_focused = false;
            self.focused_tile = self.last_focus.get(self.current()).copied().unwrap_or(0);
            return true;
        }
        if self.tab != Tab::Home {
            self.switch_tab(Tab::Home);
            self.bar_focused = false;
            return true;
        }
        if self.bar_focused {
            self.bar_focused = false;
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn push_and_back_restores_focus_and_returns_home() {
        let mut s = ShellState::default();
        s.focused_tile = 2; // Search icon on Home
        s.push(Page::Search);
        assert_eq!(s.current(), &Page::Search);
        assert_eq!(s.focused_tile, 0);

        assert!(s.back());
        assert_eq!(s.current(), &Page::Home);
        assert_eq!(s.focused_tile, 2);

        // Switching to Library then pressing Back goes to Home tab
        s.switch_tab(Tab::Library);
        assert_eq!(s.current(), &Page::Library);
        assert!(s.back());
        assert_eq!(s.current(), &Page::Home);
        assert_eq!(s.tab, Tab::Home);

        // On Home with bar unfocused, Back is a no-op
        assert!(!s.back());
    }

    #[test]
    fn back_from_title_restores_collection_and_focused_item() {
        let mut s = ShellState::default();
        s.switch_tab(Tab::Collections);
        let collection = Page::Collection("favorites".into());
        s.push(collection.clone());
        s.focused_tile = 7;
        for title in [Page::Movie, Page::Show("series".into())] {
            s.push(title);
            assert!(s.back());
            assert_eq!(s.current(), &collection);
            assert_eq!(s.focused_tile, 7);
        }
    }

    #[test]
    fn hidden_sports_tab_is_skipped() {
        let mut s = ShellState::default();
        s.tab = Tab::Collections;
        s.sports_hidden = false;
        assert_eq!(s.next_tab(), Tab::Sports);
        s.sports_hidden = true;
        assert_eq!(s.next_tab(), Tab::Settings);
        s.tab = Tab::Settings;
        assert_eq!(s.prev_tab(), Tab::Collections);
        assert!(!s.tab_shown(Tab::Sports));
        assert!(s.tab_shown(Tab::Settings));
    }

    #[test]
    fn information_tab_index_and_order() {
        assert_eq!(Tab::from_index(7), Some(Tab::Information));
        assert_eq!(Tab::Apps.next(), Tab::Information);
        assert_eq!(Tab::Information.next(), Tab::Library);
        assert_eq!(Tab::Library.prev(), Tab::Information);
        assert_eq!(Tab::Information.prev(), Tab::Apps);
        assert_eq!(Tab::Information.page(), Page::Information);
    }
}
