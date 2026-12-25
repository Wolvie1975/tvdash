//! The sections, their options, and what each dashboard adds to them.

use slint::{ComponentHandle, Model};

use super::list::{Item, ROW_H};
use super::rows::{self, Row, plural, ui_name};
use crate::{
    Accounts, ClockFace, Dash, Display, FirstRun, Intro, LaptopWindow, Server, SportsSettings, Theme, TickerSettings, UiTheme,
};

/// (id, name, icon), in order.
pub const SECTIONS: [(&str, &str, &str); 8] = [
    ("display", "Display", "tv"),
    ("accounts", "Accounts", "user"),
    ("sites", "Streaming sites", "globe"),
    ("sports", "Sports & Ticker", "trophy"),
    ("server", "Server", "server"),
    ("diagnostics", "Diagnostics", "pulse"),
    ("changelog", "What's new", "sparkle"),
    ("quit", "Quit tvdash", "power"),
];

const NOTE_LINES: usize = 14;
const NOTE_LINE_H: f32 = 24.0;

pub fn name(id: &str) -> &'static str {
    SECTIONS.iter().find(|s| s.0 == id).map_or("", |s| s.1)
}

/// The line under a card's name.
pub fn summary(laptop: &LaptopWindow, id: &str) -> String {
    match id {
        "display" => "Dashboard, accent, screensaver".into(),
        "accounts" => "Plex, weather, Leaf, news".into(),
        "sites" => {
            let n = laptop.global::<Accounts>().get_sites().row_count();
            format!("{} · {}", plural(n, "app", "apps"), laptop.global::<Dash>().get_browser_name())
        }
        "sports" => {
            let on = laptop.global::<SportsSettings>().get_tab_visible();
            format!("Sports {} · ticker: {}", if on { "on" } else { "off" }, laptop.global::<TickerSettings>().get_show_over())
        }
        "server" => format!("Plex · {}", plural(laptop.global::<Server>().get_libraries().row_count(), "library", "libraries")),
        "diagnostics" => "Service health and log files".into(),
        "changelog" => {
            let log = laptop.global::<Dash>().get_changelog();
            log.row_data(0).map_or("Release notes".into(), |e| format!("v{} notes", e.version.trim_start_matches('v')))
        }
        _ => "Asks first".into(),
    }
}

/// `placing`: the weather's place is being typed. `stop`: the stream whose Stop was pressed once.
pub fn items(laptop: &LaptopWindow, section: &str, placing: bool, stop: &str, w: f32) -> Vec<Item> {
    match section {
        "display" => display(laptop),
        "accounts" => accounts(laptop, placing),
        "sites" => sites(laptop),
        "sports" => sports(laptop),
        "server" => server(laptop, stop),
        "diagnostics" => diagnostics(laptop),
        "changelog" => notes(laptop, w),
        _ => Vec::new(),
    }
}

fn head(label: &str) -> Item {
    Row::head(label).into()
}

fn switch(id: &str, label: &str, sub: impl Into<String>, on: bool) -> Item {
    Row { sub: sub.into(), on, ..Row::new("switch", id, label) }.into()
}

/// A text field with its hint or error.
fn field(label: String, error: &str, placeholder: String, act: &str) -> Item {
    let hint = if error.is_empty() { "Enter saves · Esc cancels" } else { error };
    let (save, cancel) = if act == "acc" { ("Save", "acc:cancel") } else { ("Search", "wx:cancel") };
    Row {
        sub: hint.into(),
        tone: if error.is_empty() { String::new() } else { "warn".into() },
        value: placeholder,
        b1: save.into(),
        b1_id: format!("{act}:save"),
        b1_primary: true,
        b2: "Cancel".into(),
        b2_id: cancel.into(),
        ..Row::new("field", "field", label)
    }
    .into()
}

// ---- What each dashboard adds ----

/// Names of the app theme, which is an accent in the dashboards that use it.
fn theme_name(ui: &str, mode: UiTheme) -> &'static str {
    match (ui, mode) {
        ("float", UiTheme::Dark) => "Galaxy blue",
        ("float", UiTheme::Ku) => "Coral",
        ("float", UiTheme::Stone) => "Sand",
        ("orbit", UiTheme::Dark) => "Espresso",
        ("orbit", UiTheme::Ku) => "Kansas Dark",
        (_, UiTheme::Dark) => "Kansas Dark",
        (_, UiTheme::Aubergine) => "Aubergine",
        (_, UiTheme::Ku) => "KU Crimson",
        (_, UiTheme::Stone) => "Stone",
        (_, UiTheme::Mist) => "Mist",
    }
}

fn next_of(list: &[&'static str], now: &str) -> &'static str {
    let i = list.iter().position(|x| *x == now).map_or(0, |i| i + 1);
    list[i % list.len()]
}

const METRO_ACCENTS: [&str; 4] = ["blue", "lime", "orange", "pink"];
const CINEMATIC_ACCENTS: [&str; 4] = ["amber", "teal", "red", "violet"];
const MOTIONS: [&str; 3] = ["off", "gentle", "lively"];

fn extras(laptop: &LaptopWindow, ui: &str) -> Vec<Item> {
    let disp = laptop.global::<Display>();
    let theme = |label: &str, sub: &str| Row::nav("x:theme", label, sub, theme_name(ui, laptop.global::<Theme>().get_mode()));
    let rows = match ui {
        "metro" => vec![Row::nav("x:metro", "Accent", "Blue · Lime · Orange · Pink", ui_name(&disp.get_metro_accent()))],
        "cinematic" => vec![
            Row::nav("x:cinematic", "Accent", "Amber · Teal · Red · Violet", ui_name(&disp.get_cinematic_accent())),
            Row::nav("x:motion", "Backdrop motion", "Slow drift behind the title cards", ui_name(&disp.get_backdrop_motion())),
        ],
        "float" => vec![theme("Accent", "Buttons, progress and focus")],
        _ => vec![theme("Theme", "Also the accent in PS5 and Float")],
    };
    rows.into_iter().map(Item::from).collect()
}

/// OK on one of the dashboard's own rows.
pub fn activate_extra(laptop: &LaptopWindow, id: &str) {
    let disp = laptop.global::<Display>();
    match id {
        "x:metro" => disp.invoke_set_metro_accent(next_of(&METRO_ACCENTS, &disp.get_metro_accent()).into()),
        "x:cinematic" => disp.invoke_set_cinematic_accent(next_of(&CINEMATIC_ACCENTS, &disp.get_cinematic_accent()).into()),
        "x:motion" => disp.invoke_set_backdrop_motion(next_of(&MOTIONS, &disp.get_backdrop_motion()).into()),
        "x:theme" => {
            let next = match laptop.global::<Theme>().get_mode() {
                UiTheme::Dark => UiTheme::Aubergine,
                UiTheme::Aubergine => UiTheme::Ku,
                UiTheme::Ku => UiTheme::Stone,
                UiTheme::Stone => UiTheme::Mist,
                UiTheme::Mist => UiTheme::Dark,
            };
            laptop.global::<Dash>().invoke_set_theme(next);
        }
        _ => {}
    }
}

// ---- Sections ----

fn display(laptop: &LaptopWindow) -> Vec<Item> {
    let disp = laptop.global::<Display>();
    let face = laptop.global::<ClockFace>();
    let ui = disp.get_dashboard_ui();
    let mut v: Vec<Item> = vec![Row::nav("d:ui", "Dashboard UI", "Opens Choose a dashboard", disp.get_dashboard_ui_label()).into()];
    v.extend(extras(laptop, &ui));
    let saver = if face.get_night() { "Starts when tvdash is idle · dimmed for the night now" } else { "Starts when tvdash is idle" };
    v.push(Row::nav("d:saver", "Screensaver", saver, face.get_face_label()).into());
    v.push(Row::nav("x:saver-now", "Preview screensaver", "Any key ends it", "Play").into());
    v.push(switch("d:intro", "Startup animation", "Plays when tvdash opens", laptop.global::<Intro>().get_enabled()));
    v.push(Row::nav("d:preview", "Preview startup animation", "Plays it now", "Play").into());
    v.push(rows::time_format(laptop, "Every clock in tvdash").into());
    v.push(rows::layout_setting(laptop).into());
    v.push(rows::sleep_warning(laptop).into());
    v.push(Row::nav("d:recent", "Clear recent apps", "Resets the order of last used apps", "Clear").into());
    v
}

fn accounts(laptop: &LaptopWindow, placing: bool) -> Vec<Item> {
    let acc = laptop.global::<Accounts>();
    let disp = laptop.global::<Display>();
    let editing = acc.get_editing();
    let mut v = Vec::new();
    for (i, a) in acc.get_accounts().iter().enumerate() {
        let sub = [a.status.as_str(), a.detail.as_str()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
        v.push(Row { sub, ..rows::account(i, &a) }.into());
        if !editing.is_empty() && a.id == editing {
            let hint = if a.input_hint.is_empty() { "Key, URL or password".into() } else { a.input_hint.to_string() };
            v.push(field(a.name.to_string(), &acc.get_edit_error(), hint, "acc"));
        }
    }
    v.push(head("WEATHER"));
    let units = if disp.get_celsius() { "Celsius (°C)" } else { "Fahrenheit (°F)" };
    v.push(Row::nav("wx:units", "Units", "Everywhere tvdash shows a temperature", units).into());
    let place = disp.get_location_name();
    let place = if place.is_empty() { "Not set".into() } else { place };
    v.push(Row::nav("wx:edit", "Location", "For the weather and its warnings", place).into());
    if placing {
        let mut f = field("Place".into(), &disp.get_place_message(), "Type a city or ZIP".into(), "wx");
        if disp.get_place_searching() {
            f.row.sub = "Looking it up…".into();
            f.row.tone.clear();
        }
        v.push(f);
        let places = disp.get_places();
        v.extend(places.iter().take(4).enumerate().map(|(j, p)| Row::nav(&format!("wx:place:{j}"), p.to_string(), "", "Use").into()));
    }
    v
}

fn sites(laptop: &LaptopWindow) -> Vec<Item> {
    let list = laptop.global::<Accounts>().get_sites();
    let n = list.row_count();
    let mut v: Vec<Item> = vec![Row::nav("site:add", "Add a streaming site", "Name, web address and search link", "Add").into()];
    v.extend(list.iter().map(|s| {
        let i = s.index;
        let sub = if s.hidden { format!("Hidden · {}", s.url) } else { s.url.to_string() };
        let mut item = Item { dim: s.hidden, ..Row { sub, ..Row::new("buttons", "", s.name.to_string()) }.into() };
        if i > 0 {
            item = item.button(format!("site-up:{i}"), "↑");
        }
        if (i as usize) + 1 < n {
            item = item.button(format!("site-down:{i}"), "↓");
        }
        item.button(format!("site-hide:{i}"), if s.hidden { "Show" } else { "Hide" }).button(format!("site-edit:{i}"), "Edit")
    }));
    v
}

fn sports(laptop: &LaptopWindow) -> Vec<Item> {
    let ts = laptop.global::<TickerSettings>();
    let nav = |id: &str, label: &str, sub: &str, v: slint::SharedString| Item::from(Row::nav(id, label, sub, v));
    let off = ts.get_show_over() == "Off";
    let mut v = vec![
        switch("sp:tab", "Show Sports", "Scoreboard and Competitions", laptop.global::<SportsSettings>().get_tab_visible()),
        head("TICKER"),
        nav("tk:over", "Ticker", "The crawl along the bottom while you watch", ts.get_show_over()),
        nav("tk:skip", "Skip in", "Sites where the ticker never shows", ts.get_skip()),
        nav("tk:age", "Headlines from", "Older ones are left out", ts.get_age()),
        nav("tk:speed", "Ticker speed", "", ts.get_speed()),
        nav("tk:style", "Ticker style", "Over the picture, or a strip below it", ts.get_style()),
        Item { h: 160.0, ..Row::new("ticker", "", if off { "The ticker is off" } else { "Preview" }).into() },
    ];
    v.extend(ts.get_sources().iter().map(|s| {
        let sub = if s.blurb.is_empty() { s.state.to_string() } else { format!("{} · {}", s.state, s.blurb) };
        Item { dim: s.disabled || off, ..switch(&format!("tk:src:{}", s.id), &s.name, sub, s.on) }
    }));
    v
}

fn server(laptop: &LaptopWindow, stop: &str) -> Vec<Item> {
    let srv = laptop.global::<Server>();
    let n = |n: i32, one: &str, many: &str| plural(n.max(0) as usize, one, many);
    let now = [
        n(srv.get_streams(), "stream", "streams"),
        n(srv.get_transcodes(), "transcode", "transcodes"),
        format!("{} Mb/s", srv.get_bandwidth()),
        format!("CPU {} %", srv.get_cpu()),
        format!("RAM {} %", srv.get_ram()),
    ];
    let mut v: Vec<Item> = vec![
        rows::scan_all(laptop).into(),
        Item::from(Row { sub: now.join(" · "), ..Row::new("info", "", "Right now") }).button("srv:refresh".into(), "Refresh"),
        head("LIBRARIES"),
    ];
    v.extend(rows::libraries(laptop).into_iter().map(Item::from));
    let streams = srv.get_streams_detail();
    v.push(head("STREAMS"));
    if streams.row_count() == 0 {
        v.push(Row::new("info", "srv:none", "Nobody is watching").into());
    }
    v.extend(streams.iter().enumerate().map(|(i, s)| {
        let sub = [s.device.as_str(), s.detail.as_str()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ");
        let item = Item::from(Row { sub, ..Row::new("info", format!("srv:stream:{i}"), s.title.to_string()) });
        if s.local || s.session_id.is_empty() {
            return item;
        }
        let label = if s.session_id == stop { "Press again to stop" } else { "Stop" };
        item.button(format!("srv:stop:{}", s.session_id), label)
    }));
    let activity = srv.get_activity();
    if activity.row_count() > 0 {
        v.push(head("ACTIVITY"));
    }
    v.extend(activity.iter().map(|a| {
        let row = Row { sub: a.subtitle.to_string(), ..Row::new("info", format!("srv:act:{}", a.uuid), a.title.to_string()) };
        let item = Item { progress: a.progress / 100.0, ..row.into() };
        if a.cancellable { item.button(format!("srv:cancel:{}", a.uuid), "Cancel") } else { item }
    }));
    v
}

fn diagnostics(laptop: &LaptopWindow) -> Vec<Item> {
    let setup = laptop.global::<FirstRun>();
    let mut v: Vec<Item> = Vec::new();
    if setup.get_enabled() {
        let mut row = rows::run_setup();
        if !setup.get_skipped_summary().is_empty() {
            row.sub = setup.get_skipped_summary().into();
        }
        v.push(row.into());
    }
    v.push(head("SERVICES"));
    v.extend(rows::services(laptop).into_iter().map(Item::from));
    v.push(head("FILES"));
    v.extend(rows::files(laptop).into_iter().map(Item::from));
    v
}

/// `text` in lines of at most `max` characters, broken between words.
fn wrap(text: &str, max: usize) -> Vec<String> {
    let mut out = Vec::new();
    for para in text.lines() {
        let mut line = String::new();
        let mut len = 0;
        for word in para.split_whitespace() {
            let n = word.chars().count();
            if len > 0 && len + 1 + n > max {
                out.push(std::mem::take(&mut line));
                len = 0;
            }
            if len > 0 {
                line.push(' ');
                len += 1;
            }
            line.push_str(word);
            len += n;
        }
        if len > 0 {
            out.push(line);
        }
    }
    out
}

/// One block per version; a long one goes on in the next block.
fn notes(laptop: &LaptopWindow, w: f32) -> Vec<Item> {
    // 17 px text, in the widest of the fonts.
    let chars = ((w - 56.0) / 10.6) as usize;
    let mut v = Vec::new();
    for (i, e) in laptop.global::<Dash>().get_changelog().iter().enumerate() {
        let lines = wrap(&e.notes.replace("**", "").replace('`', ""), chars);
        for b in 0..lines.len().div_ceil(NOTE_LINES).max(1) {
            let part = &lines[(b * NOTE_LINES).min(lines.len())..((b + 1) * NOTE_LINES).min(lines.len())];
            let label = if b == 0 { e.version.to_string() } else { format!("{} · continued", e.version) };
            let value = if b == 0 { e.date.to_string() } else { String::new() };
            let row = Row { sub: part.join("\n"), value, ..Row::new("note", format!("note:{i}:{b}"), label) };
            v.push(Item { h: (72.0 + part.len() as f32 * NOTE_LINE_H).max(ROW_H), ..row.into() });
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices_go_round() {
        for list in [&METRO_ACCENTS[..], &CINEMATIC_ACCENTS, &MOTIONS] {
            let mut now = list[0];
            for want in list.iter().cycle().skip(1).take(list.len()) {
                now = next_of(list, now);
                assert_eq!(now, *want);
            }
            assert_eq!(next_of(list, "unknown"), list[0]);
        }
    }

    #[test]
    fn notes_break_between_words() {
        assert_eq!(wrap("one two three", 7), ["one two", "three"]);
        assert_eq!(wrap("- a\n\n- b", 20), ["- a", "- b"]);
        assert_eq!(wrap("extraordinarily", 5), ["extraordinarily"]);
    }
}
