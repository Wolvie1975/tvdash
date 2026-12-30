//! Focus on the pages with ids, and scrolling to it.

use slint::ComponentHandle;

use crate::nav::Target;
use crate::{tv_nav, FloatState, LaptopWindow, Library, TvUi};
use super::{
    apps, browse, collection, collections, detail, home, info, library, page_index, sports, titles, RT, WHEEL_STEP,
};

/// The pages rebuilt with ids so far.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum IdPage {
    Home,
    Apps,
    Info,
    Library,
    Browse,
    Movie,
    Show,
    Collections,
    Collection,
    Sports,
}

impl IdPage {
    /// Its place in `Runtime::steps`, when it scrolls as a whole.
    pub(super) fn step(self) -> Option<usize> {
        match self {
            IdPage::Apps => Some(0),
            IdPage::Library => Some(1),
            IdPage::Browse => Some(2),
            IdPage::Home | IdPage::Info => None,
            // They keep their own place.
            IdPage::Movie | IdPage::Show | IdPage::Collections | IdPage::Collection | IdPage::Sports => None,
        }
    }
}

pub(super) fn id_page(laptop: &LaptopWindow) -> Option<IdPage> {
    match laptop.global::<TvUi>().get_screen().as_str() {
        "home" | "" => Some(IdPage::Home),
        "apps" => Some(IdPage::Apps),
        "info" => Some(IdPage::Info),
        "library" if laptop.global::<Library>().get_browse_all() => Some(IdPage::Browse),
        "library" => Some(IdPage::Library),
        "movie" => Some(IdPage::Movie),
        "show" => Some(IdPage::Show),
        "collections" => Some(IdPage::Collections),
        "collection" => Some(IdPage::Collection),
        "sports" => Some(IdPage::Sports),
        _ => None,
    }
}

pub(super) fn targets(laptop: &LaptopWindow, page: IdPage) -> Vec<Target> {
    match page {
        IdPage::Home => home::page_targets(laptop),
        IdPage::Apps => apps::page_targets(laptop),
        IdPage::Info => info::page_targets(laptop),
        IdPage::Library => library::page_targets(laptop),
        IdPage::Browse => browse::page_targets(laptop),
        IdPage::Movie | IdPage::Show => detail::page_targets(page == IdPage::Show),
        IdPage::Collections => collections::page_targets(),
        IdPage::Collection => collection::page_targets(),
        IdPage::Sports => sports::page_targets(),
    }
}

pub(super) fn activate_id(laptop: &LaptopWindow, page: IdPage, id: &str) {
    match page {
        IdPage::Home => home::activate(laptop, id),
        IdPage::Apps => apps::activate(laptop, id),
        IdPage::Info => info::activate(laptop, id),
        IdPage::Library => library::activate(laptop, id),
        IdPage::Browse => browse::activate(laptop, id),
        IdPage::Movie | IdPage::Show => detail::activate(laptop, id),
        IdPage::Collections => collections::activate(laptop, id),
        IdPage::Collection => collection::activate(laptop, id),
        IdPage::Sports => sports::activate(laptop, id),
    }
}

/// A target without anything to do is a mistake, and fails the tests. (A click can also be on
/// something that has just gone.)
pub(super) fn no_action(id: &str) {
    if cfg!(test) {
        panic!("no action for {id}");
    }
    tracing::warn!(%id, "nothing to do for this button");
}

/// OK on everything the page on screen has. Returns how many that was.
#[cfg(test)]
pub(crate) fn press_all(laptop: &LaptopWindow) -> usize {
    let page = id_page(laptop).expect("one of Float's pages");
    let ids: Vec<String> = targets(laptop, page).into_iter().map(|t| t.id).collect();
    for id in &ids {
        // What was pressed before can have changed the page.
        if id_page(laptop) == Some(page) && page_index(laptop, id).is_none() {
            continue;
        }
        activate_id(laptop, page, id);
    }
    ids.len()
}

pub(super) fn sync_page(laptop: &LaptopWindow) {
    let page = id_page(laptop);
    // See all is still open when a title's page closes, but not after visiting another section.
    let screen = laptop.global::<TvUi>().get_screen();
    if !matches!(screen.as_str(), "library" | "movie" | "show" | "collection") {
        library::reset();
    }
    if RT.with_borrow(|rt| rt.page != page)
        && matches!(page, Some(IdPage::Library | IdPage::Browse | IdPage::Collections | IdPage::Collection))
    {
        titles::drop_art(laptop);
        match page {
            Some(IdPage::Collections) => collections::entered(),
            Some(IdPage::Collection) => collection::entered(laptop),
            _ => {}
        }
    }
    if page == Some(IdPage::Sports) && RT.with_borrow(|rt| rt.page != page) {
        sports::entered(laptop);
    }
    if page == Some(IdPage::Home) && RT.with_borrow(|rt| rt.page != page) {
        home::entered(laptop);
    }
    match page {
        Some(IdPage::Home) => home::sync(laptop),
        Some(IdPage::Apps) => apps::sync(laptop),
        Some(IdPage::Library) => library::sync(laptop),
        Some(IdPage::Browse) => browse::sync(laptop),
        Some(p @ (IdPage::Movie | IdPage::Show)) => detail::sync(laptop, p == IdPage::Show),
        Some(IdPage::Collections) => collections::sync(laptop),
        Some(IdPage::Collection) => collection::sync(laptop),
        Some(IdPage::Sports) => sports::sync(laptop),
        // `bridge::info` fills Information.
        Some(IdPage::Info) | None => {}
    }
    if let Some(page) = page {
        // A target came or went: keep focus on the same thing, not on the same number.
        let targets = targets(laptop, page);
        let first = match page {
            IdPage::Collection => collection::start(),
            IdPage::Sports => sports::start(),
            _ => 0,
        };
        // Another number than Float's own: `tv_nav` opened the page, or went Back to it.
        let from = tv_nav::focused_tile();
        let idx = if from < targets.len() || targets.is_empty() { from } else { 0 };
        let moved = RT.with_borrow_mut(|rt| {
            let entered = rt.page != Some(page);
            if entered {
                rt.fresh = idx == 0;
            }
            let start = rt.fresh && !matches!(page, IdPage::Home | IdPage::Apps | IdPage::Info);
            let gone = if page == IdPage::Sports {
                first
            } else if page == IdPage::Home && rt.focus.focused_id() == Some("sports") {
                targets.iter().position(|t| t.id == "card").unwrap_or(0)
            } else {
                0
            };
            let to = rt.focus.settle(&targets, from, entered, start.then_some(first), gone);
            if entered {
                rt.shown.clear();
                if page == IdPage::Apps {
                    rt.steps[0] = 0;
                }
            }
            rt.focus.place(targets, to);
            (to != from).then_some(to)
        });
        if let Some(to) = moved {
            tv_nav::set_focused_tile(laptop, to);
        }
    }
    RT.with_borrow_mut(|rt| rt.page = page);
    if let Some(page) = page
        && page.step().is_some()
    {
        // Scroll when the remote moved focus, not when the wheel or the pointer did.
        let to = RT.with_borrow(|rt| {
            let changed = rt.focus.focused_id().is_some_and(|id| id != rt.shown);
            changed.then_some(rt.focus.index())
        });
        scroll(laptop, page, None, to);
    }
    publish_page_focus(laptop);
}

/// Scroll to `step` (`None`: from where the page is), then as far as target `to` needs.
pub(super) fn scroll(laptop: &LaptopWindow, page: IdPage, step: Option<usize>, to: Option<usize>) {
    let Some(slot) = page.step() else { return };
    let step = step.unwrap_or_else(|| RT.with_borrow(|rt| rt.steps[slot]));
    let step = match page {
        IdPage::Apps => apps::sync_scroll(laptop, step, to),
        IdPage::Library => library::sync_scroll(laptop, step, to),
        IdPage::Browse => browse::sync_scroll(laptop, step, to),
        _ => return,
    };
    RT.with_borrow_mut(|rt| rt.steps[slot] = step);
}

/// Browse all shows another letter.
pub(super) fn scroll_to_top() {
    RT.with_borrow_mut(|rt| rt.steps[2] = 0);
}

/// Mouse wheel on every page that scrolls: one row per notch. False on every other page and UI.
/// Called before `tv_nav` borrows its state.
pub(super) fn wheel(laptop: &LaptopWindow, delta: f32) -> bool {
    let Some(page) = id_page(laptop) else { return false };
    let slot = page.step();
    if matches!(page, IdPage::Home | IdPage::Info) {
        return false;
    }
    let up = RT.with_borrow_mut(|rt| {
        // Touchpads send many small steps.
        if rt.wheel * delta < 0.0 {
            rt.wheel = 0.0;
        }
        rt.wheel += delta;
        if rt.wheel.abs() < WHEEL_STEP {
            return None;
        }
        let up = rt.wheel > 0.0;
        rt.wheel = 0.0;
        Some(up)
    });
    let Some(up) = up else { return true };
    if let Some(slot) = slot {
        let step = RT.with_borrow(|rt| rt.steps[slot]);
        scroll(laptop, page, Some(if up { step.saturating_sub(1) } else { step + 1 }), None);
        return true;
    }
    match page {
        IdPage::Collections => collections::wheel(laptop, up),
        IdPage::Collection => collection::wheel(laptop, up),
        IdPage::Sports => sports::wheel(laptop, up),
        _ => detail::wheel(laptop, up),
    }
    true
}

pub(super) fn publish_page_focus(laptop: &LaptopWindow) {
    let mut id = String::new();
    if let Some(page) = id_page(laptop) {
        let idx = focused();
        let on = targets(laptop, page).into_iter().nth(idx).map(|t| t.id).unwrap_or_default();
        if page == IdPage::Apps {
            apps::sync_wash(laptop, idx);
        }
        RT.with_borrow_mut(|rt| rt.shown.clone_from(&on));
        match page {
            IdPage::Library => library::on_focus(laptop, &on),
            IdPage::Browse => browse::on_focus(laptop, &on),
            IdPage::Movie | IdPage::Show => detail::on_focus(idx),
            IdPage::Collections => collections::on_focus(laptop, &on),
            IdPage::Collection => collection::on_focus(laptop, &on),
            IdPage::Sports => sports::on_focus(laptop, &on),
            _ => {}
        }
        if !tv_nav::dock_focused() {
            id = on;
        }
    }
    laptop.global::<FloatState>().set_page_focus(id.into());
}

/// The focused target's number on the page.
pub(super) fn focused() -> usize {
    RT.with_borrow(|rt| rt.focus.index())
}

/// Focus target `idx` of the page as it is now.
pub(super) fn focus_index(laptop: &LaptopWindow, idx: usize) {
    let Some(page) = id_page(laptop) else { return };
    let targets = targets(laptop, page);
    RT.with_borrow_mut(|rt| {
        rt.page = Some(page);
        rt.focus.place(targets, idx);
        rt.fresh = false;
    });
    tv_nav::set_focused_tile(laptop, idx);
    sync_page(laptop);
}

/// Focus `id`. False when the page doesn't have it.
pub(super) fn focus_id(laptop: &LaptopWindow, id: &str) -> bool {
    let i = page_index(laptop, id);
    if let Some(i) = i {
        focus_index(laptop, i);
    }
    i.is_some()
}

/// Focus target `idx` without scrolling to it: it's under the pointer, or already on screen.
pub(super) fn point_at(laptop: &LaptopWindow, idx: usize) {
    if let Some(page) = id_page(laptop) {
        let targets = targets(laptop, page);
        RT.with_borrow_mut(|rt| {
            rt.focus.place(targets, idx);
            rt.fresh = false;
        });
    }
    tv_nav::hover_tile(laptop, idx);
}
