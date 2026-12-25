//! Rows of Settings and what OK does on them.

use slint::{ComponentHandle, Model};

use crate::{
    AccountRow, Accounts, ClockFace, Diagnostics, Display, LaptopWindow, Server, SiteEditor, SleepState, SportsSettings, Theme, TvUi,
};

/// One row of a section.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    /// Focus id of the whole row ("" = the row itself isn't focusable).
    pub key: String,
    /// "nav" (`value ›`) | "switch" | "buttons" | "field" | "info" | "note" | "head" | "ticker"
    pub kind: &'static str,
    pub label: String,
    pub sub: String,
    pub value: String,
    pub on: bool,
    /// Status dot: "ok" | "warn" | "off" | "busy" | "".
    pub tone: String,
    pub b1: String,
    pub b1_id: String,
    pub b1_primary: bool,
    pub b2: String,
    pub b2_id: String,
}

impl Row {
    pub fn new(kind: &'static str, key: impl Into<String>, label: impl Into<String>) -> Self {
        Row { kind, key: key.into(), label: label.into(), ..Default::default() }
    }
    pub fn nav(key: &str, label: impl Into<String>, sub: impl Into<String>, value: impl Into<String>) -> Self {
        Row { sub: sub.into(), value: value.into(), ..Row::new("nav", key, label) }
    }
    pub fn head(label: impl Into<String>) -> Self {
        Row::new("head", "", label)
    }
    /// The app's theme, by the dashboard's name for it. Settings handles OK.
    pub fn theme(laptop: &LaptopWindow, label: &str, sub: &str) -> Self {
        let mode = laptop.global::<Theme>().get_mode();
        Row::nav("x:theme", label, sub, crate::dashboards::current(laptop).theme_name(mode))
    }
}

/// The one after `now`, round and round.
pub fn next_of(list: &[&'static str], now: &str) -> &'static str {
    let i = list.iter().position(|x| *x == now).map_or(0, |i| i + 1);
    list[i % list.len()]
}

/// A name for an id: "blue" → "Blue".
pub fn title_case(id: &str) -> String {
    let mut c = id.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

pub fn sleep_label(v: &str) -> &'static str {
    match v {
        "30s" => "30 sec",
        "2m" => "2 min",
        _ => "60 sec",
    }
}

pub fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// Settings › Display rows that read the same everywhere.
pub fn time_format(laptop: &LaptopWindow, sub: &str) -> Row {
    let h12 = laptop.global::<Display>().get_h12();
    Row::nav("d:time", "Time format", sub, if h12 { "12-hour" } else { "24-hour" })
}

pub fn layout_setting(laptop: &LaptopWindow) -> Row {
    let tv = laptop.global::<Display>().get_layout_setting() == "tv";
    Row::nav("d:layout", "Display layout", "Auto follows the screen tvdash opens on", if tv { "TV only" } else { "Auto" })
}

pub fn sleep_warning(laptop: &LaptopWindow) -> Row {
    let v = sleep_label(&laptop.global::<SleepState>().get_warn_before());
    Row::nav("d:sleep", "Sleep warning", "Before the sleep timer stops playback", v)
}

/// Account `i` with its buttons.
pub fn account(i: usize, a: &AccountRow) -> Row {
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
    r
}

pub fn scan_all(laptop: &LaptopWindow) -> Row {
    let server = laptop.global::<Server>();
    Row::nav("srv:scan", "Scan all libraries", format!("{} · {}", server.get_name(), server.get_status()), "Scan")
}

/// One row per library; OK scans it.
pub fn libraries(laptop: &LaptopWindow) -> Vec<Row> {
    let libs = laptop.global::<Server>().get_libraries();
    libs.iter()
        .enumerate()
        .map(|(i, lib)| {
            let items = plural(lib.count.max(0) as usize, "item", "items");
            let sub = if lib.scanned.is_empty() { items } else { format!("{items} · scanned {}", lib.scanned) };
            Row::nav(&format!("srv:lib:{i}"), lib.title.to_string(), sub, if lib.loading { "Scanning…" } else { "Scan" })
        })
        .collect()
}

pub fn run_setup() -> Row {
    Row::nav("diag:setup", "Run setup again", "Walks through accounts and sites again", "Start")
}

pub fn services(laptop: &LaptopWindow) -> Vec<Row> {
    let rows = laptop.global::<Diagnostics>().get_rows();
    rows.iter()
        .enumerate()
        .map(|(i, h)| {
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
            Row { sub, value: value.into(), tone: h.state.to_string(), ..Row::new("info", format!("diag:{i}"), h.name.to_string()) }
        })
        .collect()
}

/// "Log file: /home/…" and the other paths.
pub fn files(laptop: &LaptopWindow) -> Vec<Row> {
    let paths = laptop.global::<Diagnostics>().get_paths();
    paths
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let (label, sub) = p.split_once(": ").unwrap_or((p.as_str(), ""));
            Row { sub: sub.into(), ..Row::new("info", format!("path:{i}"), label) }
        })
        .collect()
}

/// OK on a row or button. `edit`: the text typed in the open account field. Returns the id to focus
/// after the rebuild, if it moves; `acc:save` after "Edit" means that a field has opened.
pub fn activate(laptop: &LaptopWindow, id: &str, edit: &str) -> Option<String> {
    let tv = laptop.global::<TvUi>();
    let disp = laptop.global::<Display>();
    let acc = laptop.global::<Accounts>();
    match id {
        // Display
        "d:ui" => disp.invoke_open_dashboard_picker(),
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
            acc.invoke_submit(acc.get_editing(), edit.into());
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
