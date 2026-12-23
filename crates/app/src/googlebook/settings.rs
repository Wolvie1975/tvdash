//! Googlebook Settings (spec §6.11, board GbookSet3): eight section cards; OK opens a section
//! full width in the same shell (rows 88 high with switches / `value ›` / buttons); Quit asks
//! first with Cancel focused. The options are the same as the other UIs' Settings (GNOME's
//! `gnome_activate_settings` in `tv_nav.rs` is the reference).

use std::cell::RefCell;

use slint::{ComponentHandle, Model, ModelRc, VecModel};

use super::Target;
use crate::focus::Rect;
use crate::{
    Accounts, ClockFace, Dash, Diagnostics, Display, GbSetCard, GbSetRow, GbSettings, LaptopWindow, Server, SiteEditor,
    SleepState, SportsSettings, TickerSettings, TvUi,
};

/// Section cards in board order: (id, name, shape, icon). The shape colour is the card's index
/// into `GbTheme.shape-colors`; Quit is drawn on `danger-bg`.
const SECTIONS: &[(&str, &str, &str, &str)] = &[
    ("display", "Display", "squircle", "sun"),
    ("accounts", "Accounts", "sunny", "user"),
    ("sites", "Streaming sites", "circle", "grid"),
    ("sports", "Sports & Ticker", "clover", "ball"),
    ("server", "Server", "flower", "server"),
    ("diagnostics", "Diagnostics", "cookie", "chip"),
    ("changelog", "What's new", "squircle", "sparkle"),
    ("quit", "Quit tvdash", "circle", "power"),
];

/// Cards (232, 160), 4 across, 370 × 300 with a 36 px gap (board).
fn card_rect(i: usize) -> Rect {
    Rect { x: 232.0 + (i % 4) as f32 * 407.0, y: 160.0 + (i / 4) as f32 * 336.0, w: 370.0, h: 300.0 }
}

/// Section rows: full width under the section heading, clipped to the list window.
const ROW_X: f32 = 232.0;
const ROW_W: f32 = 1592.0;
const LIST_TOP: f32 = 236.0;
const LIST_BOTTOM: f32 = 1040.0;
const GAP: f32 = 12.0;
/// Row buttons: 200 × 56, right-aligned in the row, 16 apart.
const BTN_W: f32 = 200.0;
const BTN_H: f32 = 56.0;

/// Quit dialog buttons (centred 640 × 300 dialog).
const QUIT_CANCEL: Rect = Rect { x: 680.0, y: 620.0, w: 264.0, h: 64.0 };
const QUIT_OK: Rect = Rect { x: 976.0, y: 620.0, w: 264.0, h: 64.0 };

/// One row of an open section.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Row {
    /// Focus id of the whole row ("" = the row itself isn't focusable).
    key: String,
    /// "nav" (`value ›`) | "switch" | "buttons" | "field" | "info" | "note" | "head" | "ticker"
    kind: &'static str,
    label: String,
    sub: String,
    value: String,
    on: bool,
    /// Status dot: "ok" | "warn" | "off" | "busy" | "".
    tone: String,
    b1: String,
    b1_id: String,
    b1_primary: bool,
    b2: String,
    b2_id: String,
}

impl Row {
    fn new(kind: &'static str, key: impl Into<String>, label: impl Into<String>) -> Self {
        Row { kind, key: key.into(), label: label.into(), ..Default::default() }
    }
    fn nav(key: &str, label: impl Into<String>, sub: impl Into<String>, value: impl Into<String>) -> Self {
        Row { sub: sub.into(), value: value.into(), ..Row::new("nav", key, label) }
    }
    fn head(label: impl Into<String>) -> Self {
        Row::new("head", "", label)
    }
    fn h(&self) -> f32 {
        match self.kind {
            "head" => 48.0,
            "note" => 208.0,
            "ticker" => 620.0,
            _ => 88.0,
        }
    }
    /// The row's focus targets: its buttons, or the row itself.
    fn targets(&self, y: f32) -> Vec<Target> {
        let mut t = Vec::new();
        let by = y + (self.h() - BTN_H) / 2.0;
        let right = ROW_X + ROW_W - 28.0 - BTN_W;
        if !self.b1_id.is_empty() {
            t.push(Target { id: self.b1_id.clone(), rect: Rect { x: right, y: by, w: BTN_W, h: BTN_H } });
        }
        if !self.b2_id.is_empty() {
            let x = if self.b1_id.is_empty() { right } else { right - BTN_W - 16.0 };
            t.push(Target { id: self.b2_id.clone(), rect: Rect { x, y: by, w: BTN_W, h: BTN_H } });
        }
        if t.is_empty() && !self.key.is_empty() {
            t.push(Target { id: self.key.clone(), rect: Rect { x: ROW_X, y, w: ROW_W, h: self.h() } });
        }
        t
    }
}

#[derive(Default)]
struct SetState {
    /// The open section ("" = the cards).
    section: String,
    /// First row in view.
    first: usize,
    /// Row heights and each target's row, from the last build (for scrolling on focus).
    heights: Vec<f32>,
    focusable: Vec<bool>,
    target_rows: Vec<(String, usize)>,
}

thread_local! {
    static ST: RefCell<SetState> = RefCell::new(SetState::default());
}

pub fn section() -> String {
    ST.with_borrow(|s| s.section.clone())
}

fn section_name(id: &str) -> &'static str {
    SECTIONS.iter().find(|s| s.0 == id).map_or("", |s| s.1)
}

/// "googlebook" → "Googlebook" (Settings › Display › Dashboard UI).
pub(crate) fn ui_name(id: &str) -> String {
    match id {
        "ps5" => "PS5".into(),
        "gnome" => "GNOME".into(),
        other => {
            let mut c = other.chars();
            c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
        }
    }
}

fn sleep_label(v: &str) -> &'static str {
    match v {
        "30s" => "30 sec",
        "2m" => "2 min",
        _ => "60 sec",
    }
}

fn next_accent(a: &str) -> &'static str {
    match a {
        "teal" => "coral",
        "coral" => "lavender",
        "lavender" => "sand",
        _ => "teal",
    }
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// Y of every row with `first` at the top of the list; rows above it sit above the window
/// (so ▲ still reaches them and scrolls back).
fn layout(heights: &[f32], first: usize) -> Vec<f32> {
    let mut ys = vec![0.0; heights.len()];
    let mut y = LIST_TOP;
    for i in first..heights.len() {
        ys[i] = y;
        y += heights[i] + GAP;
    }
    let mut y = LIST_TOP;
    for i in (0..first.min(heights.len())).rev() {
        y -= heights[i] + GAP;
        ys[i] = y;
    }
    ys
}

/// The first row in view that keeps row `idx` fully on screen (plus a heading right above it;
/// back to the top when only headings sit above).
fn keep_visible(heights: &[f32], focusable: &[bool], first: usize, idx: usize) -> usize {
    let fits = |f: usize| LIST_TOP + heights[f..=idx].iter().map(|h| h + GAP).sum::<f32>() - GAP <= LIST_BOTTOM;
    let mut f = first.min(idx);
    while f < idx && !fits(f) {
        f += 1;
    }
    if f == idx && idx > 0 && !focusable[idx - 1] && fits(idx - 1) {
        f = idx - 1;
    }
    if focusable[..f].iter().all(|x| !x) && fits(0) {
        f = 0;
    }
    f
}

fn section_rows(laptop: &LaptopWindow, section: &str) -> Vec<Row> {
    let disp = laptop.global::<Display>();
    let mut rows = Vec::new();
    match section {
        "display" => {
            let intro = laptop.global::<crate::Intro>();
            let accent = disp.get_googlebook_accent().to_string();
            rows.push(Row::nav("d:ui", "Dashboard UI", "Opens Choose a dashboard", ui_name(&disp.get_dashboard_ui())));
            rows.push(Row::nav("d:accent", "Accent", "Teal · Coral · Lavender · Sand", ui_name(&accent)));
            rows.push(Row::nav(
                "d:saver",
                "Screensaver",
                "Opens Choose a screensaver",
                laptop.global::<ClockFace>().get_face_label(),
            ));
            rows.push(Row {
                sub: "Shapes bloom to the rail".into(),
                on: intro.get_enabled(),
                ..Row::new("switch", "d:intro", "Startup animation")
            });
            rows.push(Row::nav("d:preview", "Preview startup animation", "Plays it now", "Play"));
            rows.push(Row::nav(
                "d:time",
                "Time format",
                "Clock in the header and the screensaver",
                if disp.get_h12() { "12-hour" } else { "24-hour" },
            ));
            rows.push(Row::nav(
                "d:layout",
                "Display layout",
                "Auto follows the screen tvdash opens on",
                if disp.get_layout_setting() == "tv" { "TV only" } else { "Auto" },
            ));
            rows.push(Row::nav(
                "d:sleep",
                "Sleep warning",
                "Before the sleep timer stops playback",
                sleep_label(&laptop.global::<SleepState>().get_warn_before()),
            ));
            rows.push(Row::nav("d:recent", "Clear recent apps", "Empties Recently used on Home and Apps", "Clear"));
        }
        "accounts" => {
            let acc = laptop.global::<Accounts>();
            let editing = acc.get_editing().to_string();
            rows.push(Row::head("ACCOUNTS"));
            for (i, a) in acc.get_accounts().iter().enumerate() {
                let mut r = Row {
                    sub: if a.detail.is_empty() { a.status.to_string() } else { a.detail.to_string() },
                    tone: a.state.to_string(),
                    ..Row::new("buttons", format!("acc:{i}"), a.name.to_string())
                };
                if !a.primary.is_empty() {
                    r.b1 = a.primary.to_string();
                    r.b1_id = format!("acc:{i}:p");
                    r.b1_primary = a.state != "ok";
                }
                if !a.secondary.is_empty() {
                    r.b2 = a.secondary.to_string();
                    r.b2_id = format!("acc:{i}:s");
                }
                rows.push(r);
                if !editing.is_empty() && a.id == editing {
                    let err = acc.get_edit_error();
                    rows.push(Row {
                        sub: if err.is_empty() { "Enter saves · Esc cancels".into() } else { err.to_string() },
                        tone: if err.is_empty() { String::new() } else { "warn".into() },
                        value: if a.input_hint.is_empty() { "Key, URL or password".into() } else { a.input_hint.to_string() },
                        b1: "Save".into(),
                        b1_id: "acc:save".into(),
                        b1_primary: true,
                        b2: "Cancel".into(),
                        b2_id: "acc:cancel".into(),
                        ..Row::new("field", "", a.name.to_string())
                    });
                }
            }
            rows.push(Row::head("WEATHER"));
            rows.push(Row::nav(
                "wx:units",
                "Units",
                "Header chip, Home and Information",
                if disp.get_celsius() { "Celsius (°C)" } else { "Fahrenheit (°F)" },
            ));
            let loc = disp.get_location_name();
            rows.push(Row {
                sub: if disp.get_place_searching() {
                    "Looking it up…".into()
                } else if !disp.get_place_message().is_empty() {
                    disp.get_place_message().to_string()
                } else {
                    "OK to type · Enter searches".into()
                },
                tone: if disp.get_place_message().is_empty() { String::new() } else { "warn".into() },
                value: if loc.is_empty() { "Type a city or ZIP".into() } else { format!("{loc} · type a city") },
                ..Row::new("field", "wx:loc", "Location")
            });
            for (j, p) in disp.get_places().iter().take(4).enumerate() {
                rows.push(Row::nav(&format!("wx:place:{j}"), p.to_string(), "", "Use"));
            }
        }
        "sites" => {
            let sites = laptop.global::<Accounts>().get_sites();
            rows.push(Row::nav("site:add", "Add a streaming site", "Name, web address and search link", "+ Add"));
            rows.push(Row::head(format!("{} · OK EDITS", plural(sites.row_count(), "SITE", "SITES"))));
            for (i, s) in sites.iter().enumerate() {
                let status = if s.hidden { "Hidden".to_string() } else { s.status.to_string() };
                rows.push(Row::nav(&format!("site:{i}"), s.name.to_string(), s.url.to_string(), status));
            }
        }
        "sports" => {
            let on = laptop.global::<SportsSettings>().get_tab_visible();
            rows.push(Row {
                sub: "Scoreboard and Competitions in the rail".into(),
                on,
                ..Row::new("switch", "sp:tab", "Show Sports")
            });
            rows.push(Row::head("TICKER"));
            rows.push(Row::new("ticker", "", ""));
        }
        "server" => {
            let server = laptop.global::<Server>();
            rows.push(Row::nav(
                "srv:scan",
                "Scan all libraries",
                format!("{} · {}", server.get_name(), server.get_status()),
                "Scan",
            ));
            rows.push(Row::head("LIBRARIES · OK SCANS ONE"));
            for (i, lib) in server.get_libraries().iter().enumerate() {
                let sub = if lib.scanned.is_empty() {
                    plural(lib.count.max(0) as usize, "item", "items")
                } else {
                    format!("{} · scanned {}", plural(lib.count.max(0) as usize, "item", "items"), lib.scanned)
                };
                rows.push(Row::nav(
                    &format!("srv:lib:{i}"),
                    lib.title.to_string(),
                    sub,
                    if lib.loading { "Scanning…" } else { "Scan" },
                ));
            }
        }
        "diagnostics" => {
            let diag = laptop.global::<Diagnostics>();
            rows.push(Row::nav("diag:setup", "Run setup again", "Walks through accounts and sites again", "Start"));
            rows.push(Row::head("SERVICES"));
            for (i, h) in diag.get_rows().iter().enumerate() {
                let sub = match (h.last_ok.is_empty(), h.last_error.is_empty()) {
                    (false, true) => format!("OK {}", h.last_ok),
                    (true, false) => format!("Error {}", h.last_error),
                    (false, false) => format!("OK {} · error {}", h.last_ok, h.last_error),
                    (true, true) => "Not checked yet".into(),
                };
                let value = match h.state.as_str() {
                    "ok" => "Working",
                    "warn" => "Needs a look",
                    _ => "Off",
                };
                rows.push(Row { sub, value: value.into(), tone: h.state.to_string(), ..Row::new("info", format!("diag:{i}"), h.name.to_string()) });
            }
            rows.push(Row::head("FILES"));
            for (i, p) in diag.get_paths().iter().enumerate() {
                let (label, sub) = p.split_once(": ").map_or((p.to_string(), String::new()), |(a, b)| (a.to_string(), b.to_string()));
                rows.push(Row { sub, ..Row::new("info", format!("path:{i}"), label) });
            }
        }
        "changelog" => {
            let dash = laptop.global::<Dash>();
            rows.push(Row::head(format!("RELEASE NOTES · TVDASH V{}", dash.get_version())));
            for (i, e) in dash.get_changelog().iter().enumerate() {
                let v = e.version.trim_start_matches('v');
                rows.push(Row { sub: e.notes.to_string(), value: e.date.to_string(), ..Row::new("note", format!("note:{i}"), format!("v{v}")) });
            }
        }
        _ => {}
    }
    rows
}

fn card_summary(laptop: &LaptopWindow, id: &str) -> String {
    match id {
        "display" => "Dashboard, accent, screensaver".into(),
        "accounts" => "Plex, weather, Leaf, news".into(),
        "sites" => {
            let n = laptop.global::<Accounts>().get_sites().row_count();
            format!("{} · {}", plural(n, "app", "apps"), laptop.global::<Dash>().get_browser_name())
        }
        "sports" => format!(
            "Sports tab {} · {}",
            if laptop.global::<SportsSettings>().get_tab_visible() { "on" } else { "off" },
            ui_name(&laptop.global::<TickerSettings>().get_style())
        ),
        "server" => format!("Plex · {}", plural(laptop.global::<Server>().get_libraries().row_count(), "library", "libraries")),
        "diagnostics" => "Logs · run setup again".into(),
        "changelog" => {
            let log = laptop.global::<Dash>().get_changelog();
            log.row_data(0).map_or("Release notes".into(), |e| format!("v{} notes", e.version.trim_start_matches('v')))
        }
        _ => "Asks first".into(),
    }
}

/// Publish the cards or the open section and return its targets and start.
pub(crate) fn sync(laptop: &LaptopWindow, focused: &str) -> (Vec<Target>, String) {
    let gs = laptop.global::<GbSettings>();
    let tv = laptop.global::<TvUi>();
    let section = section();
    gs.set_section(section.clone().into());
    gs.set_section_name(section_name(&section).into());
    gs.set_version(laptop.global::<Dash>().get_version());

    if tv.get_confirm_quit() {
        return (
            vec![
                Target { id: "quit:cancel".into(), rect: QUIT_CANCEL },
                Target { id: "quit:ok".into(), rect: QUIT_OK },
            ],
            "quit:cancel".into(),
        );
    }

    if section.is_empty() {
        let cards: Vec<GbSetCard> = SECTIONS
            .iter()
            .enumerate()
            .map(|(i, (id, name, shape, icon))| GbSetCard {
                key: format!("card:{id}").into(),
                name: (*name).into(),
                summary: card_summary(laptop, id).into(),
                shape: (*shape).into(),
                icon: (*icon).into(),
                tint: i as i32,
                danger: *id == "quit",
            })
            .collect();
        gs.set_cards(ModelRc::new(VecModel::from(cards)));
        gs.set_rows(ModelRc::default());
        let targets = SECTIONS.iter().enumerate().map(|(i, s)| Target { id: format!("card:{}", s.0), rect: card_rect(i) }).collect();
        return (targets, "card:display".into());
    }

    let rows = section_rows(laptop, &section);
    let heights: Vec<f32> = rows.iter().map(Row::h).collect();
    let focusable: Vec<bool> = rows.iter().map(|r| !r.targets(0.0).is_empty()).collect();
    // Scroll so the focused row stays in view.
    let mut target_rows = Vec::new();
    for (i, r) in rows.iter().enumerate() {
        for t in r.targets(0.0) {
            target_rows.push((t.id, i));
        }
    }
    let first = ST.with_borrow_mut(|s| {
        let first = s.first.min(rows.len().saturating_sub(1));
        if let Some(&(_, idx)) = target_rows.iter().find(|(id, _)| id == focused) {
            s.first = keep_visible(&heights, &focusable, first, idx);
        } else {
            s.first = first;
        }
        s.heights = heights.clone();
        s.focusable = focusable.clone();
        s.target_rows = target_rows.clone();
        s.first
    });
    let ys = layout(&heights, first);
    // Section headings have no target, and notes are taller than normal rows.
    let above = target_rows.iter().rev().find(|(_, i)| *i < first);
    let below = target_rows.iter().find(|(_, i)| ys[*i] + heights[*i] > LIST_BOTTOM);
    gs.set_scroll_up(above.map_or("", |(id, _)| id.as_str()).into());
    gs.set_scroll_down(below.map_or("", |(id, _)| id.as_str()).into());

    let mut targets = vec![Target { id: "back".into(), rect: Rect { x: 232.0, y: 58.0, w: 200.0, h: 60.0 } }];
    let mut out = Vec::new();
    for (r, &y) in rows.iter().zip(&ys) {
        targets.extend(r.targets(y));
        out.push(GbSetRow {
            key: r.key.clone().into(),
            kind: r.kind.into(),
            label: r.label.clone().into(),
            sub: r.sub.clone().into(),
            value: r.value.clone().into(),
            on: r.on,
            tone: r.tone.clone().into(),
            b1: r.b1.clone().into(),
            b1_id: r.b1_id.clone().into(),
            b1_primary: r.b1_primary,
            b2: r.b2.clone().into(),
            b2_id: r.b2_id.clone().into(),
            y,
            h: r.h(),
        });
    }
    gs.set_rows(ModelRc::new(VecModel::from(out)));
    // Start on the first row (Accounts: the first account with a button).
    let start = targets.get(1).map_or("back".to_string(), |t| t.id.clone());
    (targets, start)
}

/// A focus move inside an open section: `true` when the list has to scroll.
pub(crate) fn on_focus(id: &str) -> bool {
    ST.with_borrow(|s| {
        if s.section.is_empty() {
            return false;
        }
        let Some(&(_, idx)) = s.target_rows.iter().find(|(t, _)| t == id) else { return false };
        keep_visible(&s.heights, &s.focusable, s.first, idx) != s.first
    })
}

fn open(laptop: &LaptopWindow, section: &str) {
    ST.with_borrow_mut(|s| {
        s.section = section.into();
        s.first = 0;
    });
    laptop.global::<Accounts>().set_editing("".into());
    laptop.global::<GbSettings>().set_edit_text("".into());
    if section == "server" {
        laptop.global::<Server>().invoke_open();
    }
}

/// Leaving the Settings page: back to the cards next time.
pub(crate) fn reset(laptop: &LaptopWindow) {
    if ST.with_borrow(|s| !s.section.is_empty()) {
        ST.with_borrow_mut(|s| *s = SetState::default());
        laptop.global::<Accounts>().set_editing("".into());
    }
}

/// Back inside Settings: the Quit dialog cancels, a section closes. Returns where focus goes,
/// `None` = not handled here.
pub(crate) fn back(laptop: &LaptopWindow) -> Option<String> {
    let tv = laptop.global::<TvUi>();
    if tv.get_confirm_quit() {
        tv.set_confirm_quit(false);
        return Some("card:quit".into());
    }
    let section = section();
    if section.is_empty() {
        return None;
    }
    open(laptop, "");
    Some(format!("card:{section}"))
}

/// OK on a Settings target. Returns the id to focus after the rebuild, if it moves.
pub(crate) fn activate(laptop: &LaptopWindow, id: &str) -> Option<String> {
    let tv = laptop.global::<TvUi>();
    let disp = laptop.global::<Display>();
    let acc = laptop.global::<Accounts>();
    match id {
        "back" => return back(laptop),
        "quit:cancel" => return back(laptop),
        "quit:ok" => laptop.global::<Dash>().invoke_quit(),
        "card:quit" => {
            tv.set_confirm_quit(true);
            return Some("quit:cancel".into());
        }
        _ if id.starts_with("card:") => {
            open(laptop, &id["card:".len()..]); // focus lands on the section's start
        }
        // Display
        "d:ui" => disp.invoke_open_dashboard_picker(),
        "d:accent" => disp.invoke_set_googlebook_accent(next_accent(&disp.get_googlebook_accent()).into()),
        "d:saver" => laptop.global::<ClockFace>().invoke_open_picker(),
        "d:intro" => {
            let intro = laptop.global::<crate::Intro>();
            intro.invoke_set_enabled(!intro.get_enabled());
        }
        "d:preview" => laptop.global::<crate::Intro>().invoke_preview(),
        "d:time" => {
            disp.set_h12(!disp.get_h12());
            disp.invoke_changed();
        }
        "d:layout" => {
            let next = if disp.get_layout_setting() == "auto" { "tv" } else { "auto" };
            disp.set_layout_setting(next.into());
            disp.invoke_set_layout_setting(next.into());
        }
        "d:sleep" => {
            let sl = laptop.global::<SleepState>();
            let next = match sl.get_warn_before().as_str() {
                "30s" => "60s",
                "60s" => "2m",
                _ => "30s",
            };
            sl.invoke_set_warn_before(next.into());
        }
        "d:recent" => tv.invoke_clear_recent(),
        // Accounts
        "acc:save" => {
            acc.invoke_submit(acc.get_editing(), laptop.global::<GbSettings>().get_edit_text());
            tv.set_focus_ticket(tv.get_focus_ticket() + 1);
        }
        "acc:cancel" => {
            let row = acc.get_accounts().iter().position(|a| a.id == acc.get_editing());
            acc.set_editing("".into());
            tv.set_focus_ticket(tv.get_focus_ticket() + 1);
            return row.map(|i| format!("acc:{i}:p"));
        }
        "wx:units" => {
            disp.set_celsius(!disp.get_celsius());
            disp.invoke_changed();
        }
        "wx:loc" => tv.set_text_focus_request(tv.get_text_focus_request() + 1),
        _ if id.starts_with("wx:place:") => {
            if let Ok(j) = id["wx:place:".len()..].parse::<i32>() {
                disp.invoke_pick_place(j);
            }
        }
        _ if id.starts_with("acc:") => {
            let mut parts = id["acc:".len()..].split(':');
            let i: usize = parts.next()?.parse().ok()?;
            let which = parts.next()?;
            let a = acc.get_accounts().row_data(i)?;
            let action = if which == "p" { a.primary_id } else { a.secondary_id };
            if action == "edit" {
                acc.set_edit_error("".into());
                laptop.global::<GbSettings>().set_edit_text("".into());
                acc.set_editing(a.id);
                return Some("acc:save".into());
            } else if !action.is_empty() {
                acc.invoke_action(a.id, action);
            }
        }
        // Streaming sites
        "site:add" => laptop.global::<SiteEditor>().invoke_add(),
        _ if id.starts_with("site:") => {
            let i: usize = id["site:".len()..].parse().ok()?;
            if let Some(site) = acc.get_sites().row_data(i) {
                laptop.global::<SiteEditor>().invoke_edit(site.index);
            }
        }
        // Sports & Ticker
        "sp:tab" => {
            let sp = laptop.global::<SportsSettings>();
            sp.invoke_set_tab_visible(!sp.get_tab_visible());
        }
        // Server
        "srv:scan" => laptop.global::<Server>().invoke_scan_all(),
        _ if id.starts_with("srv:lib:") => {
            let i: i32 = id["srv:lib:".len()..].parse().ok()?;
            laptop.global::<Server>().invoke_scan_section(i);
        }
        // Diagnostics
        "diag:setup" => acc.invoke_run_setup(),
        _ => {}
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cards_four_across() {
        assert_eq!(card_rect(0), Rect { x: 232.0, y: 160.0, w: 370.0, h: 300.0 });
        assert_eq!(card_rect(3).x, 232.0 + 3.0 * 407.0);
        assert_eq!(card_rect(7).x + card_rect(7).w, 1823.0);
        assert_eq!(card_rect(4).y, 496.0);
    }

    #[test]
    fn names_and_cycles() {
        assert_eq!(ui_name("googlebook"), "Googlebook");
        assert_eq!(ui_name("ps5"), "PS5");
        assert_eq!(ui_name("gnome"), "GNOME");
        assert_eq!(next_accent("teal"), "coral");
        assert_eq!(next_accent("sand"), "teal");
        assert_eq!(sleep_label("2m"), "2 min");
    }

    #[test]
    fn rows_scroll_to_keep_focus_in_view() {
        // A heading then 20 rows of 88.
        let mut h = vec![48.0];
        h.extend(vec![88.0; 20]);
        let mut f = vec![false];
        f.extend(vec![true; 20]);
        // Row 1 (under the heading) keeps the heading in view.
        assert_eq!(keep_visible(&h, &f, 0, 1), 0);
        // Row 8 fits from the top (236 + 48 + 8·100 − 12 = 1072 > 1040 → scroll by one).
        assert_eq!(keep_visible(&h, &f, 0, 7), 0);
        let first = keep_visible(&h, &f, 0, 8);
        assert!(first >= 1);
        let ys = layout(&h, first);
        assert!(ys[8] + 88.0 <= LIST_BOTTOM);
        assert!(ys[first] == LIST_TOP);
        // Back up to row 1: the heading comes back too.
        assert_eq!(keep_visible(&h, &f, first, 1), 0);
        // Rows above the window sit above it.
        assert!(layout(&h, 3)[2] < LIST_TOP);
    }

    #[test]
    fn button_rows_target_their_buttons() {
        let r = Row { b1: "Sign in".into(), b1_id: "acc:0:p".into(), b2: "Edit".into(), b2_id: "acc:0:s".into(), ..Row::new("buttons", "acc:0", "Plex") };
        let t = r.targets(300.0);
        assert_eq!(t.len(), 2);
        assert_eq!(t[0].id, "acc:0:p");
        assert!(t[1].rect.x < t[0].rect.x);
        assert_eq!(t[0].rect.x + t[0].rect.w, ROW_X + ROW_W - 28.0);
        // No buttons: the row itself.
        let bare = Row::new("buttons", "acc:1", "Leaf");
        assert_eq!(bare.targets(0.0)[0].id, "acc:1");
        assert!(Row::head("X").targets(0.0).is_empty());
    }
}
