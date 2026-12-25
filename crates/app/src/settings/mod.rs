//! Settings, the same page in every dashboard: eight big buttons, and a list of options behind
//! each. See `docs/unified-base/build-spec.md`, step 2.
//!
//! This module has the options, their places, focus and what OK does; `ui/shared/settings.slint`
//! draws them in the colors its dashboard's shell passes. The page keeps its own focus. `tv_nav`
//! only knows whether the page or the dashboard's menu has it, and gets a copy of the index.
//! GNOME and Googlebook still have pages of their own, until they are removed.

mod list;
pub mod rows;
mod sections;

use std::cell::RefCell;

use slint::{ComponentHandle, Model};

use crate::focus::{Dir, Rect};
use crate::model::update;
use crate::nav::{FocusSet, Target};
use crate::tv_nav::{self, decode_dir, is_back, is_ok};
use crate::{
    Accounts, ClockFace, Dash, Display, FloatState, LaptopWindow, Server, SettingsButton, SettingsCard, SettingsRow,
    SettingsState, SiteEditor, TickerSettings, TvUi,
};
use list::{Go, List};
use sections::SECTIONS;

/// Cards: four across, two rows.
const CARD_GAP: f32 = 36.0;
const CARD_H: f32 = 300.0;
/// Wheel distance that scrolls the list by one row.
const WHEEL_STEP: f32 = 40.0;
/// Cancel and Quit, in the dialog in the middle of the screen.
const QUIT_CANCEL: Rect = Rect { x: 680.0, y: 580.0, w: 264.0, h: 64.0 };
const QUIT_OK: Rect = Rect { x: 976.0, y: 580.0, w: 264.0, h: 64.0 };

#[derive(Default)]
struct State {
    /// The open section ("" = the cards).
    section: String,
    /// The weather's place is being typed.
    placing: bool,
    /// The stream whose Stop was pressed once.
    stop: String,
    focus: FocusSet,
    list: List,
    wheel: f32,
}

thread_local! {
    static S: RefCell<State> = RefCell::new(State::default());
}

/// The part of the 1920 × 1080 design the page may use, clear of the dashboard's own menu.
fn area(ui: &str) -> Rect {
    match ui {
        "ps5" => Rect { x: 96.0, y: 150.0, w: 1728.0, h: 860.0 },
        // Below the round clock.
        "orbit" => Rect { x: 110.0, y: 200.0, w: 1700.0, h: 820.0 },
        // Above the dock.
        "float" => Rect { x: 110.0, y: 120.0, w: 1700.0, h: 710.0 },
        "cinematic" => Rect { x: 96.0, y: 180.0, w: 1728.0, h: 810.0 },
        _ => Rect { x: 80.0, y: 224.0, w: 1760.0, h: 800.0 },
    }
}

fn card_rect(area: Rect, i: usize) -> Rect {
    let w = (area.w - 3.0 * CARD_GAP) / 4.0;
    let (col, row) = ((i % 4) as f32, (i / 4) as f32);
    Rect { x: area.x + col * (w + CARD_GAP), y: area.y + row * (CARD_H + CARD_GAP), w, h: CARD_H }
}

fn has_own_page(ui: &str) -> bool {
    matches!(ui, "gnome" | "googlebook")
}

/// The shared page is on screen.
fn showing(laptop: &LaptopWindow) -> bool {
    laptop.global::<TvUi>().get_screen() == "settings" && !has_own_page(&laptop.global::<Display>().get_dashboard_ui())
}

pub fn wire(laptop: &LaptopWindow) {
    let st = laptop.global::<SettingsState>();
    let on = |f: fn(&LaptopWindow, &str)| {
        let weak = laptop.as_weak();
        move |id: slint::SharedString| {
            if let Some(l) = weak.upgrade() {
                f(&l, &id);
            }
        }
    };
    st.on_hover(on(hover));
    st.on_activate(on(|l, id| {
        hover(l, id);
        activate(l, id);
    }));
    let weak = laptop.as_weak();
    st.on_wheel(move |delta| {
        if let Some(l) = weak.upgrade() {
            wheel(&l, delta);
        }
    });
}

/// Rects of everything that can have focus, for `tv_nav::tile_rects`.
pub fn rects() -> Vec<Rect> {
    S.with_borrow(|s| s.focus.rects())
}

/// Rebuild the page (from `tv_nav::sync`). Leaving it closes the section, but not for the pickers
/// that open from it and come back.
pub fn sync(laptop: &LaptopWindow) {
    if !showing(laptop) {
        let screen = laptop.global::<TvUi>().get_screen();
        let picker = matches!(screen.as_str(), "dashboard_picker" | "quick_switch_picker" | "clock_face_picker");
        if !picker && S.with_borrow(|s| !s.focus.screen().is_empty()) {
            S.with_borrow_mut(|s| *s = State::default());
            laptop.global::<Accounts>().set_editing("".into());
            laptop.global::<TvUi>().set_confirm_quit(false);
        }
        return;
    }
    let area = area(&laptop.global::<Display>().get_dashboard_ui());
    let quit = laptop.global::<TvUi>().get_confirm_quit();
    let (section, placing, stop) = S.with_borrow(|s| (s.section.clone(), s.placing, s.stop.clone()));
    if section.is_empty() {
        publish_cards(laptop, area);
    }
    let items = sections::items(laptop, &section, placing, &stop, area.w);
    S.with_borrow_mut(|s| {
        let (page, targets, start) = if quit {
            let t = vec![Target { id: "quit:cancel".into(), rect: QUIT_CANCEL }, Target { id: "quit:ok".into(), rect: QUIT_OK }];
            ("quit", t, "quit:cancel".into())
        } else if section.is_empty() {
            s.list.clear();
            let card = |(i, c): (usize, &(&str, &str, &str))| Target { id: format!("card:{}", c.0), rect: card_rect(area, i) };
            ("cards", SECTIONS.iter().enumerate().map(card).collect(), "card:display".into())
        } else {
            s.list.place(items, area);
            (section.as_str(), s.list.targets(), s.list.start())
        };
        // Something that went away hands focus to what is in its place now.
        let gone = s.focus.focused_on(page).is_some_and(|id| !targets.iter().any(|t| t.id == id));
        let near = targets.get(s.focus.index().min(targets.len().saturating_sub(1))).map(|t| t.id.clone());
        s.focus.rebuild(page, targets, start);
        if gone && let Some(id) = near {
            s.focus.focus_id(&id);
            s.list.show(&id);
        }
    });
    publish(laptop, area);
}

fn publish_cards(laptop: &LaptopWindow, area: Rect) {
    let st = laptop.global::<SettingsState>();
    let cards = SECTIONS.iter().enumerate().map(|(i, (id, name, icon))| {
        let r = card_rect(area, i);
        SettingsCard {
            id: format!("card:{id}").into(),
            name: (*name).into(),
            summary: sections::summary(laptop, id).into(),
            icon: (*icon).into(),
            danger: *id == "quit",
            x: r.x,
            y: r.y,
            w: r.w,
            h: r.h,
        }
    });
    update(st.get_cards(), cards.collect(), |m| st.set_cards(m));
}

fn publish(laptop: &LaptopWindow, area: Rect) {
    let st = laptop.global::<SettingsState>();
    let (rows, buttons, field) = S.with_borrow(|s| {
        let rows: Vec<SettingsRow> = s.list.rows.iter().map(settings_row).collect();
        let mut buttons = Vec::new();
        for p in &s.list.rows {
            for b in &p.item.buttons {
                let Some(t) = p.targets.iter().find(|t| t.id == b.id) else { continue };
                buttons.push(SettingsButton {
                    id: b.id.as_str().into(),
                    label: b.label.as_str().into(),
                    primary: b.primary,
                    x: t.rect.x,
                    y: t.rect.y,
                    w: t.rect.w,
                    h: t.rect.h,
                });
            }
        }
        let field = s.list.rows.iter().find(|p| p.item.row.kind == "field");
        let field = field.map(|p| (p.targets[0].rect, p.item.row.value.clone(), p.targets[p.targets.len() - 1].id.clone()));
        (rows, buttons, field)
    });
    (st.set_x(area.x), st.set_y(area.y), st.set_w(area.w), st.set_h(area.h));
    st.set_list_top(area.y + list::HEADER);
    let section = S.with_borrow(|s| s.section.clone());
    st.set_section_name(sections::name(&section).into());
    st.set_section(section.into());
    if let Some((r, hint, save)) = &field {
        (st.set_field_x(r.x), st.set_field_y(r.y), st.set_field_w(r.w), st.set_field_h(r.h));
        st.set_field_hint(hint.as_str().into());
        st.set_field_save(save.as_str().into());
    }
    st.set_field(field.is_some());
    update(st.get_rows(), rows, |m| st.set_rows(m));
    update(st.get_buttons(), buttons, |m| st.set_buttons(m));
    publish_focus(laptop);
}

fn settings_row(p: &list::Placed) -> SettingsRow {
    let r = &p.item.row;
    SettingsRow {
        // With buttons in it the row itself takes no focus.
        id: if p.item.buttons.is_empty() { r.key.as_str() } else { "" }.into(),
        kind: r.kind.into(),
        label: r.label.as_str().into(),
        sub: r.sub.as_str().into(),
        value: r.value.as_str().into(),
        on: r.on,
        tone: r.tone.as_str().into(),
        progress: p.item.progress,
        dim: p.item.dim,
        text_w: p.text_w,
        x: p.rect.x,
        y: p.rect.y,
        w: p.rect.w,
        h: p.rect.h,
    }
}

/// Focus and how far the list is scrolled.
fn publish_focus(laptop: &LaptopWindow) {
    let st = laptop.global::<SettingsState>();
    let (id, idx, scroll, (pos, len)) = S.with_borrow(|s| {
        (s.focus.focused_id().unwrap_or_default().to_owned(), s.focus.index(), s.list.scroll(), s.list.bar())
    });
    st.set_scroll(scroll);
    (st.set_bar_pos(pos), st.set_bar_len(len));
    st.set_focus_id(if tv_nav::dock_focused() { "".into() } else { id.into() });
    tv_nav::set_focused_tile(laptop, idx);
}

/// Focus `id` and scroll to it. False when the page doesn't have it.
fn focus(laptop: &LaptopWindow, id: &str) -> bool {
    let found = S.with_borrow_mut(|s| {
        let found = s.focus.focus_id(id).is_some();
        if found {
            s.list.show(id);
        }
        found
    });
    if found {
        focused(laptop, id);
        // The targets moved with the list.
        sync(laptop);
    }
    found
}

/// Focus is on `id` now: Stop asks again once it has left the button.
fn focused(laptop: &LaptopWindow, id: &str) {
    let left = S.with_borrow_mut(|s| {
        let left = !s.stop.is_empty() && id.strip_prefix("srv:stop:") != Some(s.stop.as_str());
        if left {
            s.stop.clear();
        }
        left
    });
    if left {
        sync(laptop);
    }
}

/// The pointer is on `id`. Never scrolls: the row would slide away from under it.
fn hover(laptop: &LaptopWindow, id: &str) {
    if !showing(laptop) {
        return;
    }
    let Some(moved) = S.with_borrow_mut(|s| s.focus.focus_id(id)) else { return };
    if moved || tv_nav::dock_focused() {
        tv_nav::hover_tile(laptop, S.with_borrow(|s| s.focus.index()));
        focused(laptop, id);
        publish_focus(laptop);
    }
}

fn wheel(laptop: &LaptopWindow, delta: f32) {
    let scrolled = S.with_borrow_mut(|s| {
        // Touchpads send many small steps.
        if s.wheel * delta < 0.0 {
            s.wheel = 0.0;
        }
        s.wheel += delta;
        if s.section.is_empty() || s.wheel.abs() < WHEEL_STEP {
            return false;
        }
        s.list.wheel(s.wheel > 0.0);
        s.wheel = 0.0;
        true
    });
    if scrolled {
        sync(laptop);
    }
}

/// Remote keys while the page has focus. `None`: `tv_nav` handles it (Back from the cards).
pub fn handle_key(laptop: &LaptopWindow, text: &str) -> Option<bool> {
    let ui = laptop.global::<Display>().get_dashboard_ui();
    // Float asks about Quit in its own dialog, also from its dock.
    if !showing(laptop) || tv_nav::dock_focused() || (ui == "float" && laptop.global::<FloatState>().get_quit_open()) {
        return None;
    }
    if is_back(text) {
        let next = back(laptop)?;
        sync(laptop);
        focus(laptop, &next);
        return Some(true);
    }
    if let Some(dir) = decode_dir(text) {
        let quit = laptop.global::<TvUi>().get_confirm_quit();
        let next = S.with_borrow(|s| {
            let id = s.focus.focused_id()?;
            if quit || s.section.is_empty() {
                return s.focus.step(dir).map(str::to_owned);
            }
            match s.list.go(id, dir) {
                Go::To(id) => Some(id),
                Go::Edge => None,
            }
        });
        if let Some(id) = next {
            focus(laptop, &id);
        } else if !quit && dir == (if ui == "float" { Dir::Down } else { Dir::Up }) {
            tv_nav::focus_menu(laptop);
        }
        return Some(true);
    }
    if is_ok(text) {
        let id = S.with_borrow(|s| s.focus.focused_id().map(str::to_owned));
        if let Some(id) = id {
            activate(laptop, &id);
        }
        return Some(true);
    }
    Some(false)
}

fn open(laptop: &LaptopWindow, section: &str) {
    S.with_borrow_mut(|s| {
        s.section = section.into();
        s.placing = false;
        s.stop.clear();
        s.list.clear();
    });
    laptop.global::<Accounts>().set_editing("".into());
    match section {
        "server" => laptop.global::<Server>().invoke_open(),
        "sports" => laptop.global::<TickerSettings>().invoke_opened(),
        _ => {}
    }
}

/// Settings › Display with focus on `id` (a dashboard was chosen, or its picker closed).
pub fn open_display(laptop: &LaptopWindow, id: &str) {
    if showing(laptop) {
        open(laptop, "display");
        sync(laptop);
        focus(laptop, id);
    }
}

/// Back inside the page: the dialog, the text field, then the section closes. Returns where focus
/// goes; `None` on the cards.
fn back(laptop: &LaptopWindow) -> Option<String> {
    let tv = laptop.global::<TvUi>();
    if tv.get_confirm_quit() {
        tv.set_confirm_quit(false);
        return Some("card:quit".into());
    }
    if laptop.global::<SettingsState>().get_field() {
        let id = if S.with_borrow(|s| s.placing) { "wx:cancel" } else { "acc:cancel" };
        return Some(act(laptop, id).into_iter().next().unwrap_or_default());
    }
    let section = S.with_borrow(|s| s.section.clone());
    if section.is_empty() {
        return None;
    }
    open(laptop, "");
    Some(format!("card:{section}"))
}

/// OK or a click on `id`.
fn activate(laptop: &LaptopWindow, id: &str) {
    let next = act(laptop, id);
    // The pickers are another screen.
    if !showing(laptop) {
        return;
    }
    sync(laptop);
    // The first of these that's there: a site at the top has no ↑, an account may have one button.
    let _ = next.iter().any(|id| focus(laptop, id));
}

/// OK on the target at `idx`, for `tv_nav::activate_tile`.
pub fn activate_index(laptop: &LaptopWindow, idx: usize) {
    if let Some(id) = S.with_borrow(|s| s.focus.id_at(idx).map(str::to_owned)) {
        activate(laptop, &id);
    }
}

/// Do it. Returns where focus goes, best first; nothing: it stays.
fn act(laptop: &LaptopWindow, id: &str) -> Vec<String> {
    let st = laptop.global::<SettingsState>();
    let tv = laptop.global::<TvUi>();
    let disp = laptop.global::<Display>();
    let ts = laptop.global::<TickerSettings>();
    let ed = laptop.global::<SiteEditor>();
    let keyboard_back = || tv.set_focus_ticket(tv.get_focus_ticket() + 1);
    let (what, arg) = id.split_once(':').unwrap_or((id, ""));
    let site = arg.parse::<i32>().unwrap_or(-1);
    match (what, arg) {
        ("back", _) | ("quit", "cancel") => return back(laptop).into_iter().collect(),
        ("quit", _) => laptop.global::<Dash>().invoke_quit(),
        ("card", "quit") if disp.get_dashboard_ui() == "float" => crate::float::ask_quit(laptop),
        ("card", "quit") => tv.set_confirm_quit(true),
        ("card", section) => open(laptop, section),
        // Back to typing.
        ("field", _) => tv.set_text_focus_request(tv.get_text_focus_request() + 1),
        ("x", "saver-now") => laptop.global::<ClockFace>().invoke_preview(),
        ("x", _) => sections::activate_extra(laptop, id),
        ("wx", "edit") => {
            laptop.global::<Accounts>().set_editing("".into());
            st.set_field_text("".into());
            disp.set_place_message("".into());
            S.with_borrow_mut(|s| s.placing = true);
            return vec!["field".into()];
        }
        ("wx", "cancel") => {
            S.with_borrow_mut(|s| s.placing = false);
            keyboard_back();
            return vec!["wx:edit".into()];
        }
        ("wx", "save") => {
            disp.invoke_find_place(st.get_field_text());
            keyboard_back();
        }
        ("wx", place) if place.starts_with("place:") => {
            rows::activate(laptop, id, "");
            S.with_borrow_mut(|s| s.placing = false);
            keyboard_back();
            return vec!["wx:edit".into()];
        }
        ("tk", "over") => ts.invoke_cycle_show_over(),
        ("tk", "skip") => ts.invoke_open_skip(),
        ("tk", "age") => ts.invoke_cycle_age(),
        ("tk", "speed") => ts.invoke_cycle_speed(),
        ("tk", "style") => ts.invoke_toggle_style(),
        ("tk", src) => ts.invoke_toggle_source(src.strip_prefix("src:").unwrap_or(src).into()),
        ("site-edit", _) => ed.invoke_edit(site),
        ("site-hide", _) => {
            let hidden = laptop.global::<Accounts>().get_sites().iter().find(|s| s.index == site).is_some_and(|s| s.hidden);
            ed.invoke_set_hidden(site, !hidden);
        }
        // Focus goes with the site.
        ("site-up", _) => {
            ed.invoke_move(site, site - 1);
            return vec![format!("site-up:{}", site - 1), format!("site-down:{}", site - 1)];
        }
        ("site-down", _) => {
            ed.invoke_move(site, site + 1);
            return vec![format!("site-down:{}", site + 1), format!("site-up:{}", site + 1)];
        }
        ("srv", "refresh") => laptop.global::<Server>().invoke_refresh(),
        ("srv", a) if a.starts_with("cancel:") => laptop.global::<Server>().invoke_cancel_activity(a["cancel:".len()..].into()),
        ("srv", a) if a.starts_with("stop:") => {
            let session = &a["stop:".len()..];
            // Someone else is watching: ask again.
            let sure = S.with_borrow_mut(|s| {
                let sure = s.stop == session;
                s.stop = if sure { String::new() } else { session.into() };
                sure
            });
            if sure {
                let srv = laptop.global::<Server>();
                srv.invoke_terminate(session.into(), srv.get_stop_reason());
            }
        }
        _ => {
            return match rows::activate(laptop, id, &st.get_field_text()).as_deref() {
                // "Edit": a text field opened.
                Some("acc:save") => {
                    st.set_field_text("".into());
                    S.with_borrow_mut(|s| s.placing = false);
                    vec!["field".into()]
                }
                Some(p) => vec![p.to_string(), p.replace(":p", ":s")],
                None => Vec::new(),
            };
        }
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    const UIS: [&str; 5] = ["metro", "ps5", "orbit", "float", "cinematic"];

    #[test]
    fn cards_fit_in_every_dashboard() {
        for ui in UIS {
            let a = area(ui);
            let last = card_rect(a, 7);
            assert_eq!(card_rect(a, 0).x, a.x);
            assert!((last.x + last.w - (a.x + a.w)).abs() < 0.01, "{ui}");
            assert!(last.y + last.h <= a.y + a.h && a.x + a.w <= 1920.0 && a.y + a.h <= 1080.0, "{ui}");
        }
        // Float's dock starts at y 862, its focus ring needs some of the room above it.
        assert!(area("float").y + area("float").h <= 842.0);
    }
}
