//! Float Settings (docs/float-dock/float-dock-build-spec.md §11): a row of icons, one per section,
//! and the focused section's options in two columns below.
//!
//! Targets, in this order: `set:<section>` for the 8 icons, then the options from top to bottom.
//! Rows and actions shared with Googlebook are in `src/settings_rows.rs`.

use std::cell::RefCell;
use std::time::Duration;

use slint::{ComponentHandle, Model, Timer, TimerMode};

use super::nav::{Go, pill_w};
use super::{Target, titles};
use crate::focus::{Dir, Rect};
use crate::settings_rows::{self as shared, Row, plural};
use crate::tv_nav::{self, decode_dir, is_back};
use crate::{
    Accounts, ClockFace, Dash, Display, FirstRun, FloatSetButton, FloatSetRow, FloatState, Intro, LaptopWindow, Server,
    SiteEditor, Theme, TickerSettings, TvUi, UiTheme,
};

/// In the order of the icons in `ui/float/settings.slint`.
const SECTIONS: [&str; 8] = ["display", "accounts", "sites", "sports", "server", "diagnostics", "changelog", "quit"];

const LEFT: f32 = 139.0;
const RIGHT_COL: f32 = 967.0;
const COL_W: f32 = 814.0;
const FULL_W: f32 = 1642.0;
const TOP: f32 = 355.0;
const ROW_H: f32 = 102.0;
const GAP: f32 = 14.0;
/// Four rows.
const VIEW: f32 = 450.0;
const PITCH: f32 = ROW_H + GAP;
const PAD: f32 = 26.0;
const BTN_H: f32 = 54.0;
/// Rest on an icon before its options appear.
const OPEN_AFTER: Duration = Duration::from_millis(200);
/// Release notes: characters per line that always fit, and lines per block (one block fits the view).
const NOTE_CHARS: usize = 150;
const NOTE_LINES: usize = 14;
const NOTE_LINE_H: f32 = 26.0;

#[derive(Debug, Clone, Default, PartialEq)]
struct Button {
    id: String,
    label: String,
    primary: bool,
}

/// An option before it has a place.
#[derive(Debug, Clone, Default, PartialEq)]
struct Item {
    row: Row,
    /// Both columns.
    wide: bool,
    h: f32,
    /// 0–1, 0 hides the bar.
    progress: f32,
    dim: bool,
    buttons: Vec<Button>,
}

impl Item {
    fn half(mut row: Row) -> Self {
        // The shared rows put the main button at the right end.
        let two = [(&mut row.b2_id, &mut row.b2, false), (&mut row.b1_id, &mut row.b1, row.b1_primary)];
        let buttons = two
            .into_iter()
            .filter(|(id, ..)| !id.is_empty())
            .map(|(id, label, primary)| Button { id: std::mem::take(id), label: std::mem::take(label), primary })
            .collect();
        Self { row, h: ROW_H, buttons, ..Default::default() }
    }

    fn wide(row: Row, h: f32) -> Self {
        Self { wide: true, h, ..Self::half(row) }
    }

    fn button(mut self, id: String, label: &str) -> Self {
        self.buttons.push(Button { id, label: label.into(), primary: false });
        self
    }
}

/// An option in its place, before scrolling.
#[derive(Debug, Clone, PartialEq)]
struct Placed {
    item: Item,
    rect: Rect,
    /// Options next to each other share a line.
    line: usize,
    targets: Vec<Target>,
    /// Room for the name and the hint.
    text_w: f32,
}

fn button_w(label: &str) -> f32 {
    pill_w(label, 19.0, 22.0).max(60.0).round()
}

fn place(items: Vec<Item>) -> Vec<Placed> {
    let mut out: Vec<Placed> = Vec::with_capacity(items.len());
    let (mut y, mut line) = (TOP, 0);
    // The option in the left column that still has room next to it.
    let mut open: Option<f32> = None;
    for item in items {
        let (x, w) = match open {
            Some(_) if !item.wide => (RIGHT_COL, COL_W),
            _ => {
                if let Some(h) = open.take() {
                    y += h + GAP;
                    line += 1;
                }
                (LEFT, if item.wide { FULL_W } else { COL_W })
            }
        };
        let rect = Rect { x, y, w, h: item.h };
        let mut bx = x + w - PAD;
        let mut targets: Vec<Target> = Vec::new();
        for b in item.buttons.iter().rev() {
            let bw = button_w(&b.label);
            bx -= bw;
            targets.push(Target { id: b.id.clone(), rect: Rect { x: bx, y: y + (item.h - BTN_H) / 2.0, w: bw, h: BTN_H } });
            bx -= 10.0;
        }
        targets.reverse();
        let text_w = if item.row.kind == "field" {
            let x = LEFT + 330.0;
            let r = Rect { x, y: y + (item.h - BTN_H) / 2.0, w: bx - 6.0 - x, h: BTN_H };
            targets.insert(0, Target { id: item.row.key.clone(), rect: r });
            290.0
        } else if !targets.is_empty() {
            bx - 6.0 - x - PAD
        } else {
            if !item.row.key.is_empty() {
                targets.push(Target { id: item.row.key.clone(), rect });
            }
            let value = match item.row.kind {
                "switch" => 90.0,
                "nav" | "info" | "note" if !item.row.value.is_empty() => 300.0,
                _ => 0.0,
            };
            w - 2.0 * PAD - value
        };
        if item.wide || open.is_some() {
            open = None;
            y += item.h + GAP;
        } else {
            open = Some(item.h);
        }
        let next = if open.is_some() { line } else { line + 1 };
        out.push(Placed { item, rect, line, targets, text_w });
        line = next;
    }
    out
}

#[derive(Default)]
struct Sets {
    section: String,
    rows: Vec<Placed>,
    scroll: f32,
    /// The place of the weather is being typed.
    placing: bool,
    /// The stream whose Stop was pressed once.
    stop: String,
    open: Timer,
}

thread_local! {
    static S: RefCell<Sets> = RefCell::new(Sets::default());
}

fn icon_rect(i: usize) -> Rect {
    Rect { x: 210.0 + i as f32 * 214.0 - 62.0, y: 128.0, w: 124.0, h: 124.0 }
}

impl Sets {
    fn icon(&self) -> usize {
        SECTIONS.iter().position(|s| *s == self.section).unwrap_or(0)
    }

    fn targets(&self) -> Vec<Target> {
        let icons = SECTIONS.iter().enumerate().map(|(i, s)| Target { id: format!("set:{s}"), rect: icon_rect(i) });
        icons.chain(self.rows.iter().flat_map(|r| r.targets.iter().cloned())).collect()
    }

    /// Index of each target's option, the icons left out.
    fn owners(&self) -> Vec<usize> {
        self.rows.iter().enumerate().flat_map(|(i, r)| r.targets.iter().map(move |_| i)).collect()
    }

    fn go(&self, i: usize, dir: Dir) -> Go {
        let icons = SECTIONS.len();
        let owners = self.owners();
        if i < icons {
            return match dir {
                Dir::Left if i > 0 => Go::To(i - 1),
                Dir::Right if i + 1 < icons => Go::To(i + 1),
                Dir::Down if owners.is_empty() => Go::Below,
                Dir::Down => Go::To(icons),
                _ => Go::End,
            };
        }
        let targets = self.targets();
        let line = |t: usize| self.rows[owners[t - icons]].line;
        let Some(from) = targets.get(i) else { return Go::End };
        let here = line(i);
        let mid = |r: &Rect| r.x + r.w / 2.0;
        // Up and down: the next line with something to focus, and there what's straight above or below
        // first, then the nearest.
        let enter = |want: Option<usize>| {
            let want = want?;
            (icons..targets.len()).filter(|t| line(*t) == want).min_by(|a, b| {
                let d = |t: usize| {
                    let r = &targets[t].rect;
                    let c = mid(&from.rect);
                    (r.x - c).max(c - r.x - r.w).max(0.0)
                };
                d(*a).total_cmp(&d(*b))
            })
        };
        let last = targets.len();
        match dir {
            Dir::Left if i > icons && line(i - 1) == here => Go::To(i - 1),
            Dir::Right if i + 1 < last && line(i + 1) == here => Go::To(i + 1),
            Dir::Left | Dir::Right => Go::End,
            Dir::Up => enter((icons..i).map(line).filter(|l| *l < here).max()).map_or(Go::To(self.icon()), Go::To),
            Dir::Down => enter((i..last).map(line).filter(|l| *l > here).min()).map_or(Go::Below, Go::To),
        }
    }

    fn last_scroll(&self) -> f32 {
        let end = self.rows.iter().map(|r| r.rect.y + r.rect.h).fold(TOP, f32::max);
        (end - TOP - VIEW).max(0.0)
    }

    /// Scroll as far as target `i` needs, with the heading right above it.
    fn show(&mut self, i: usize) {
        let Some(o) = i.checked_sub(SECTIONS.len()).and_then(|t| self.owners().get(t).copied()) else {
            self.scroll = 0.0;
            return;
        };
        let line = self.rows[o].line;
        let mut top = self.rows[o].rect.y;
        let bottom = top + self.rows[o].rect.h;
        if let Some(head) = self.rows.iter().find(|r| r.line + 1 == line && r.item.row.kind == "head")
            && bottom - head.rect.y <= VIEW
        {
            top = head.rect.y;
        }
        let (lo, hi) = (bottom - TOP - VIEW, top - TOP);
        self.scroll = self.scroll.clamp(lo.min(hi), hi).clamp(0.0, self.last_scroll());
    }
}

pub(super) fn page_targets() -> Vec<Target> {
    S.with_borrow(Sets::targets)
}

/// Where focus goes when the page opens: the section's icon.
pub(super) fn start() -> usize {
    S.with_borrow(Sets::icon)
}

/// Where focus goes when its target `idx` is gone, now that there are `len`: next to it.
pub(super) fn gone(idx: usize, len: usize) -> usize {
    if len <= SECTIONS.len() || idx < SECTIONS.len() { start() } else { idx.min(len - 1) }
}

/// The page is on screen again.
pub(super) fn entered(laptop: &LaptopWindow) {
    let tab = laptop.global::<TvUi>().get_settings_tab();
    let tab = match tab.as_str() {
        // Other dashboards have it as a section of its own.
        "ticker" => "sports",
        t => SECTIONS.iter().find(|s| **s == t && **s != "quit").copied().unwrap_or("display"),
    };
    open(laptop, tab);
    let i = tv_nav::focused_tile();
    S.with_borrow_mut(|s| {
        s.rows = place(items(laptop, tab, false, ""));
        s.show(i);
    });
}

/// Show `section`'s options from the top.
fn open(laptop: &LaptopWindow, section: &str) {
    S.with_borrow_mut(|s| {
        s.open.stop();
        s.section = section.into();
        (s.scroll, s.placing) = (0.0, false);
        s.stop.clear();
    });
    laptop.global::<Accounts>().set_editing("".into());
    // Quit has nothing to come back to.
    if section != "quit" {
        laptop.global::<TvUi>().set_settings_tab(section.into());
    }
    match section {
        "server" => laptop.global::<Server>().invoke_open(),
        "sports" => laptop.global::<TickerSettings>().invoke_opened(),
        _ => {}
    }
}

fn accent(mode: UiTheme) -> (&'static str, UiTheme) {
    match mode {
        UiTheme::Dark => ("Galaxy blue", UiTheme::Aubergine),
        UiTheme::Aubergine => ("Aubergine", UiTheme::Ku),
        UiTheme::Ku => ("Coral", UiTheme::Stone),
        UiTheme::Stone => ("Sand", UiTheme::Mist),
        UiTheme::Mist => ("Mist", UiTheme::Dark),
    }
}

fn switch(id: &str, label: &str, sub: impl Into<String>, on: bool) -> Item {
    Item::half(Row { sub: sub.into(), on, ..Row::new("switch", id, label) })
}

/// The text field under an account or the weather, with its hint or error.
fn field(label: String, error: &str, placeholder: String, act: &str) -> Item {
    let hint = if error.is_empty() { "Enter saves · Esc cancels" } else { error };
    let row = Row {
        sub: hint.into(),
        tone: if error.is_empty() { String::new() } else { "warn".into() },
        value: placeholder,
        ..Row::new("field", "field", label)
    };
    let mut item = Item::wide(row, ROW_H);
    let (save, cancel) = if act == "acc" { ("Save", "acc:cancel") } else { ("Search", "wx:cancel") };
    item.buttons = vec![
        Button { id: format!("{act}:save"), label: save.into(), primary: true },
        Button { id: cancel.into(), label: "Cancel".into(), primary: false },
    ];
    item
}

/// After the line that option `i` of two columns is on.
fn after_line(i: usize, len: usize) -> usize {
    ((i / 2 + 1) * 2).min(len)
}

fn display(laptop: &LaptopWindow, placing: bool) -> Vec<Item> {
    let disp = laptop.global::<Display>();
    let intro = laptop.global::<Intro>();
    let place = disp.get_location_name();
    let mut weather = Item::half(Row {
        sub: if place.is_empty() { "Place not set".into() } else { place.to_string() },
        ..Row::new("buttons", "", "Weather")
    });
    weather = weather
        .button("wx:edit".into(), "Change place")
        .button("wx:units".into(), if disp.get_celsius() { "°C" } else { "°F" });
    let mut v = vec![
        Item::half(Row::nav("d:ui", "Dashboard UI", "Opens the shared picker", disp.get_dashboard_ui_label())),
        Item::half(Row::nav(
            "f:accent",
            "Accent",
            "Buttons, progress and focus",
            accent(laptop.global::<Theme>().get_mode()).0,
        )),
        Item::half(shared::time_format(laptop, "The clock on every page")),
        weather,
        Item::half(Row::nav(
            "d:saver",
            "Screensaver",
            "Starts when tvdash is idle",
            laptop.global::<ClockFace>().get_face_label(),
        )),
        Item::half(Row::nav("f:saver-now", "Preview screensaver", "Any key ends it", "Play")),
        switch("d:intro", "Startup animation", "Plays when tvdash opens", intro.get_enabled()),
        Item::half(Row::nav("d:preview", "Preview startup animation", "Plays it now", "Play")),
        Item::half(shared::layout_setting(laptop)),
        Item::half(shared::sleep_warning(laptop)),
        Item::half(Row::nav("d:recent", "Clear recent apps", "Resets Last used on Apps", "Clear")),
    ];
    if placing {
        let busy = disp.get_place_searching();
        let mut add = vec![field("Place".into(), &disp.get_place_message(), "Type a city or ZIP".into(), "wx")];
        if busy {
            add[0].row.sub = "Looking it up…".into();
            add[0].row.tone.clear();
        }
        let places = disp.get_places();
        add.extend(places.iter().take(4).enumerate().map(|(j, p)| {
            Item::wide(Row::nav(&format!("wx:place:{j}"), p.to_string(), "", "Use"), 72.0)
        }));
        let at = after_line(3, v.len());
        v.splice(at..at, add);
    }
    v
}

fn accounts(laptop: &LaptopWindow) -> Vec<Item> {
    let acc = laptop.global::<Accounts>();
    let list: Vec<_> = acc.get_accounts().iter().collect();
    let mut v: Vec<Item> = list
        .iter()
        .enumerate()
        .map(|(i, a)| {
            let parts = [a.status.as_str(), a.detail.as_str()];
            let sub = parts.into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
            Item::half(Row { sub, ..shared::account(i, a) })
        })
        .collect();
    let editing = acc.get_editing();
    if !editing.is_empty()
        && let Some(i) = list.iter().position(|a| a.id == editing)
    {
        let a = &list[i];
        let hint = if a.input_hint.is_empty() { "Key, URL or password".into() } else { a.input_hint.to_string() };
        v.insert(after_line(i, v.len()), field(a.name.to_string(), &acc.get_edit_error(), hint, "acc"));
    }
    v
}

fn sites(laptop: &LaptopWindow) -> Vec<Item> {
    let list = laptop.global::<Accounts>().get_sites();
    let n = list.row_count();
    let add = Row::nav("site:add", "Add a streaming site", "Name, web address and search link", "Add");
    let mut v = vec![Item::wide(add, 72.0)];
    v.extend(list.iter().map(|s| {
        let i = s.index;
        let row = Row { sub: s.url.to_string(), ..Row::new("buttons", "", s.name.to_string()) };
        let mut item = Item { dim: s.hidden, ..Item::half(row) };
        if i > 0 {
            item = item.button(format!("site-up:{i}"), "↑");
        }
        if (i as usize) + 1 < n {
            item = item.button(format!("site-down:{i}"), "↓");
        }
        item.button(format!("site-hide:{i}"), if s.hidden { "Show" } else { "Hide" })
            .button(format!("site-edit:{i}"), "Edit")
    }));
    v
}

fn sports(laptop: &LaptopWindow) -> Vec<Item> {
    let ts = laptop.global::<TickerSettings>();
    let on = laptop.global::<crate::SportsSettings>().get_tab_visible();
    let nav = |id: &str, label: &str, sub: &str, v: slint::SharedString| Item::half(Row::nav(id, label, sub, v));
    let off = ts.get_show_over() == "Off";
    let mut v = vec![
        switch("sp:tab", "Show Sports in the dock", "Scoreboard and Competitions", on),
        nav("tk:over", "Ticker", "The crawl along the bottom while you watch", ts.get_show_over()),
        nav("tk:skip", "Skip in", "Sites where the ticker never shows", ts.get_skip()),
        nav("tk:age", "Headlines from", "Older ones are left out", ts.get_age()),
        nav("tk:speed", "Ticker speed", "", ts.get_speed()),
        nav("tk:style", "Ticker style", "Over the picture, or a strip below it", ts.get_style()),
    ];
    v.push(Item::wide(Row::new("ticker", "tk:preview", if off { "The ticker is off" } else { "Preview" }), 160.0));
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
    let mut v = vec![
        Item::half(shared::scan_all(laptop)),
        Item::half(Row { sub: now.join(" · "), ..Row::new("info", "srv:now", "Right now") }),
    ];
    v.extend(shared::libraries(laptop).into_iter().map(Item::half));
    let head = |s: &str| Item::wide(Row::head(s), 34.0);
    let streams = srv.get_streams_detail();
    v.push(head("Streams"));
    if streams.row_count() == 0 {
        v.push(Item::wide(Row::new("info", "srv:none", "Nobody is watching"), 72.0));
    }
    v.extend(streams.iter().enumerate().map(|(i, s)| {
        let sub = [s.device.as_str(), s.detail.as_str()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ");
        let row = Row { sub, ..Row::new("info", format!("srv:stream:{i}"), s.title.to_string()) };
        let item = Item::wide(row, 84.0);
        if s.local || s.session_id.is_empty() {
            return item;
        }
        let label = if s.session_id == stop { "Press again to stop" } else { "Stop" };
        item.button(format!("srv:stop:{}", s.session_id), label)
    }));
    let activity = srv.get_activity();
    if activity.row_count() > 0 {
        v.push(head("Activity"));
    }
    v.extend(activity.iter().map(|a| {
        let row = Row { sub: a.subtitle.to_string(), ..Row::new("info", format!("srv:act:{}", a.uuid), a.title.to_string()) };
        let item = Item { progress: a.progress / 100.0, ..Item::wide(row, 84.0) };
        if a.cancellable { item.button(format!("srv:cancel:{}", a.uuid), "Cancel") } else { item }
    }));
    v
}

fn diagnostics(laptop: &LaptopWindow) -> Vec<Item> {
    let mut v = Vec::new();
    if laptop.global::<FirstRun>().get_enabled() {
        v.push(Item::wide(shared::run_setup(), 84.0));
    }
    let head = |s: &str| Item::wide(Row::head(s), 34.0);
    v.push(head("Services"));
    v.extend(shared::services(laptop).into_iter().map(|r| Item::wide(r, 84.0)));
    v.push(head("Files"));
    v.extend(shared::files(laptop).into_iter().map(|r| Item::wide(r, 84.0)));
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
fn notes(laptop: &LaptopWindow) -> Vec<Item> {
    let mut v = Vec::new();
    for (i, e) in laptop.global::<Dash>().get_changelog().iter().enumerate() {
        let lines = wrap(&e.notes.replace("**", "").replace('`', ""), NOTE_CHARS);
        let blocks = lines.len().div_ceil(NOTE_LINES).max(1);
        for b in 0..blocks {
            let part = &lines[(b * NOTE_LINES).min(lines.len())..((b + 1) * NOTE_LINES).min(lines.len())];
            let label = if b == 0 { e.version.to_string() } else { format!("{} · continued", e.version) };
            let value = if b == 0 { e.date.to_string() } else { String::new() };
            let row = Row { sub: part.join("\n"), value, ..Row::new("note", format!("note:{i}:{b}"), label) };
            v.push(Item::wide(row, 72.0 + part.len() as f32 * NOTE_LINE_H));
        }
    }
    v
}

fn items(laptop: &LaptopWindow, section: &str, placing: bool, stop: &str) -> Vec<Item> {
    match section {
        "display" => display(laptop, placing),
        "accounts" => accounts(laptop),
        "sites" => sites(laptop),
        "sports" => sports(laptop),
        "server" => server(laptop, stop),
        "diagnostics" => diagnostics(laptop),
        "changelog" => notes(laptop),
        _ => Vec::new(),
    }
}

pub(super) fn sync(laptop: &LaptopWindow) {
    let fs = laptop.global::<FloatState>();
    let (section, placing, stop) = S.with_borrow(|s| (s.section.clone(), s.placing, s.stop.clone()));
    let rows = place(items(laptop, &section, placing, &stop));

    let field = rows.iter().find(|r| r.item.row.kind == "field").map(|r| (r.targets[0].rect, r.item.row.value.clone(), r.item.buttons[0].id.clone()));
    if let Some((r, hint, save)) = &field {
        (fs.set_set_field_x(r.x), fs.set_set_field_y(r.y), fs.set_set_field_w(r.w));
        fs.set_set_field_hint(hint.as_str().into());
        fs.set_set_field_save(save.as_str().into());
    }
    fs.set_set_field(field.is_some());

    let out = rows.iter().map(|p| {
        let r = &p.item.row;
        FloatSetRow {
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
    });
    titles::update(fs.get_set_rows(), out.collect(), |m| fs.set_set_rows(m));
    let buttons = rows.iter().flat_map(|p| {
        p.item.buttons.iter().map(|b| {
            let r = p.targets.iter().find(|t| t.id == b.id).map_or(p.rect, |t| t.rect);
            FloatSetButton {
                id: b.id.as_str().into(),
                label: b.label.as_str().into(),
                primary: b.primary,
                x: r.x,
                y: r.y,
                w: r.w,
            }
        })
    });
    titles::update(fs.get_set_buttons(), buttons.collect(), |m| fs.set_set_buttons(m));
    fs.set_set_quit(section == "quit");
    S.with_borrow_mut(|s| s.rows = rows);
    publish_scroll(laptop);
}

fn publish_scroll(laptop: &LaptopWindow) {
    let fs = laptop.global::<FloatState>();
    S.with_borrow_mut(|s| {
        let last = s.last_scroll();
        s.scroll = s.scroll.clamp(0.0, last);
        fs.set_set_scroll(s.scroll);
        fs.set_set_more(s.scroll < last);
    });
}

pub(super) fn wheel(laptop: &LaptopWindow, up: bool) {
    S.with_borrow_mut(|s| s.scroll += if up { -PITCH } else { PITCH });
    publish_scroll(laptop);
}

/// Focus is on `id`: an icon opens its section after a short rest and stays big over its options.
pub(super) fn on_focus(laptop: &LaptopWindow, id: &str) {
    let fs = laptop.global::<FloatState>();
    let Some(section) = id.strip_prefix("set:") else {
        S.with_borrow_mut(|s| {
            s.open.stop();
            fs.set_set_lit(s.icon() as i32);
        });
        // Stop asks again once focus has left it.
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
        return;
    };
    fs.set_set_lit(SECTIONS.iter().position(|s| *s == section).map_or(-1, |i| i as i32));
    let weak = laptop.as_weak();
    let want = section.to_string();
    S.with_borrow_mut(|s| {
        if s.section == section {
            s.open.stop();
            return;
        }
        s.open.start(TimerMode::SingleShot, OPEN_AFTER, move || {
            if let Some(l) = weak.upgrade()
                && l.global::<TvUi>().get_screen() == "settings"
            {
                open(&l, &want);
                super::sync_page(&l);
            }
        });
    });
}

/// Into the options of the icon in focus, also before they have opened by themselves.
fn enter(laptop: &LaptopWindow, section: &str) {
    if S.with_borrow(|s| s.section != section) {
        open(laptop, section);
        super::sync_page(laptop);
    }
    if S.with_borrow(|s| s.owners().is_empty()) {
        return;
    }
    S.with_borrow_mut(|s| s.scroll = 0.0);
    super::focus_index(laptop, SECTIONS.len());
}

/// Remote keys on the page. `None`: not handled here.
pub(super) fn key(laptop: &LaptopWindow, idx: usize, text: &str) -> Option<bool> {
    if is_back(text) {
        // A text field closes first, then the options.
        if laptop.global::<FloatState>().get_set_field() {
            let placing = S.with_borrow(|s| s.placing);
            activate(laptop, if placing { "wx:cancel" } else { "acc:cancel" });
            return Some(true);
        }
        if idx < SECTIONS.len() {
            return None;
        }
        let icon = start();
        S.with_borrow_mut(|s| s.scroll = 0.0);
        super::focus_index(laptop, icon);
        return Some(true);
    }
    let dir = decode_dir(text)?;
    if let Some(section) = SECTIONS.get(idx)
        && dir == Dir::Down
        && *section != "quit"
    {
        enter(laptop, section);
        return Some(true);
    }
    let go = if idx == SECTIONS.len() - 1 && dir == Dir::Down { Go::Below } else { S.with_borrow(|s| s.go(idx, dir)) };
    match go {
        Go::To(i) => {
            S.with_borrow_mut(|s| s.show(i));
            super::focus_index(laptop, i);
        }
        Go::Below => super::to_dock(laptop),
        Go::End => {}
    }
    Some(true)
}

/// OK or a click on a target.
pub(super) fn activate(laptop: &LaptopWindow, id: &str) {
    if let Some(section) = id.strip_prefix("set:") {
        if section == "quit" {
            super::ask_quit(laptop);
        } else {
            enter(laptop, section);
        }
        return;
    }
    let next = act(laptop, id);
    // The picker pages are another screen.
    if laptop.global::<TvUi>().get_screen() != "settings" {
        return;
    }
    super::sync_page(laptop);
    // The first of these that's there: a site at the top has no ↑, an account may have one button.
    for id in next {
        if let Some(i) = page_targets().iter().position(|t| t.id == id) {
            S.with_borrow_mut(|s| s.show(i));
            super::focus_index(laptop, i);
            break;
        }
    }
}

/// Do it. Returns where focus goes, best first; nothing: it stays.
fn act(laptop: &LaptopWindow, id: &str) -> Vec<String> {
    let fs = laptop.global::<FloatState>();
    let tv = laptop.global::<TvUi>();
    let disp = laptop.global::<Display>();
    let ts = laptop.global::<TickerSettings>();
    let ed = laptop.global::<SiteEditor>();
    let keyboard_back = || tv.set_focus_ticket(tv.get_focus_ticket() + 1);
    let (what, arg) = id.split_once(':').unwrap_or((id, ""));
    let site = arg.parse::<i32>().unwrap_or(-1);
    match id {
        // Back to typing.
        "field" => tv.set_text_focus_request(tv.get_text_focus_request() + 1),
        "f:accent" => {
            let next = accent(laptop.global::<Theme>().get_mode()).1;
            laptop.global::<Dash>().invoke_set_theme(next);
        }
        "f:saver-now" => laptop.global::<ClockFace>().invoke_preview(),
        "wx:edit" => {
            laptop.global::<Accounts>().set_editing("".into());
            fs.set_set_field_text("".into());
            disp.set_place_message("".into());
            S.with_borrow_mut(|s| s.placing = true);
            return vec!["field".into()];
        }
        "wx:cancel" => {
            S.with_borrow_mut(|s| s.placing = false);
            keyboard_back();
            return vec!["wx:edit".into()];
        }
        "wx:save" => {
            disp.invoke_find_place(fs.get_set_field_text());
            keyboard_back();
        }
        _ if id.starts_with("wx:place:") => {
            shared::activate(laptop, id, "");
            S.with_borrow_mut(|s| s.placing = false);
            return vec!["wx:edit".into()];
        }
        "tk:over" => ts.invoke_cycle_show_over(),
        "tk:skip" => ts.invoke_open_skip(),
        "tk:age" => ts.invoke_cycle_age(),
        "tk:speed" => ts.invoke_cycle_speed(),
        "tk:style" => ts.invoke_toggle_style(),
        _ if what == "site-edit" => ed.invoke_edit(site),
        _ if what == "site-hide" => {
            let hidden = laptop.global::<Accounts>().get_sites().iter().find(|s| s.index == site).is_some_and(|s| s.hidden);
            ed.invoke_set_hidden(site, !hidden);
        }
        // Focus goes with the site.
        _ if what == "site-up" => {
            ed.invoke_move(site, site - 1);
            return vec![format!("site-up:{}", site - 1), format!("site-down:{}", site - 1)];
        }
        _ if what == "site-down" => {
            ed.invoke_move(site, site + 1);
            return vec![format!("site-down:{}", site + 1), format!("site-up:{}", site + 1)];
        }
        _ => {
            if let Some(src) = id.strip_prefix("tk:src:") {
                ts.invoke_toggle_source(src.into());
            } else if let Some(uuid) = id.strip_prefix("srv:cancel:") {
                laptop.global::<Server>().invoke_cancel_activity(uuid.into());
            } else if let Some(session) = id.strip_prefix("srv:stop:") {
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
            } else {
                let next = shared::activate(laptop, id, &fs.get_set_field_text());
                return match next.as_deref() {
                    // "Edit": a text field opened.
                    Some("acc:save") => {
                        fs.set_set_field_text("".into());
                        S.with_borrow_mut(|s| s.placing = false);
                        vec!["field".into()]
                    }
                    Some(p) => vec![p.to_string(), p.replace(":p", ":s")],
                    None => Vec::new(),
                };
            }
        }
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::super::nav;
    use super::*;

    fn half(id: &str) -> Item {
        Item::half(Row::nav(id, id, "", ""))
    }

    fn sets(items: Vec<Item>) -> Sets {
        Sets { section: "sites".into(), rows: place(items), ..Default::default() }
    }

    /// A site row at the top, in the middle, and at the end of the list.
    fn site(i: usize, n: usize) -> Item {
        let mut item = Item::half(Row::new("buttons", "", "Site"));
        if i > 0 {
            item = item.button(format!("up{i}"), "↑");
        }
        if i + 1 < n {
            item = item.button(format!("down{i}"), "↓");
        }
        item.button(format!("hide{i}"), "Hide").button(format!("edit{i}"), "Edit")
    }

    #[test]
    fn two_columns_and_full_width() {
        let rows = place(vec![half("a"), half("b"), half("c"), Item::wide(Row::head("H"), 34.0), half("d")]);
        let at: Vec<_> = rows.iter().map(|r| (r.rect.x, r.rect.y, r.rect.w, r.line)).collect();
        assert_eq!(
            at,
            [(139.0, 355.0, 814.0, 0), (967.0, 355.0, 814.0, 0), (139.0, 471.0, 814.0, 1), (139.0, 587.0, 1642.0, 2), (139.0, 635.0, 814.0, 3)]
        );
        // A heading can't be focused.
        assert!(rows[3].targets.is_empty());
    }

    #[test]
    fn every_target_can_be_reached_and_none_overlap() {
        let lists: Vec<Vec<Item>> = vec![
            Vec::new(),
            vec![half("a")],
            (0..11).map(|i| half(&format!("o{i}"))).collect(),
            (0..23).map(|i| site(i, 23)).collect(),
            vec![
                half("a"),
                half("b"),
                field("Plex".into(), "", "Key".into(), "acc"),
                half("c"),
                Item::wide(Row::head("H"), 34.0),
                Item::wide(Row::new("info", "i", "I"), 84.0),
                Item::wide(Row::new("note", "n", "N"), 72.0 + NOTE_LINES as f32 * NOTE_LINE_H),
                half("d"),
                half("e"),
            ],
        ];
        for list in lists {
            let s = sets(list.clone());
            let t = s.targets();
            let go = |i: usize, dir| match s.go(i, dir) {
                Go::To(i) => Some(i),
                _ => None,
            };
            let y = |i: usize| {
                let mut s = sets(list.clone());
                s.show(i);
                t[i].rect.y - if i < SECTIONS.len() { 0.0 } else { s.scroll }
            };
            nav::tests::check(&t, go, &[], y);
        }
    }

    #[test]
    fn the_first_option_goes_up_to_the_icon_and_the_last_down_to_the_dock() {
        let s = sets((0..5).map(|i| half(&format!("o{i}"))).collect());
        assert_eq!((s.go(8, Dir::Up), s.go(9, Dir::Up)), (Go::To(2), Go::To(2)));
        assert_eq!((s.go(8, Dir::Down), s.go(11, Dir::Down), s.go(12, Dir::Down)), (Go::To(10), Go::To(12), Go::Below));
        assert_eq!((s.go(8, Dir::Right), s.go(9, Dir::Right), s.go(10, Dir::Left)), (Go::To(9), Go::End, Go::End));
    }

    #[test]
    fn scrolls_one_row_at_a_time_and_keeps_headings() {
        let mut s = sets((0..11).map(|i| half(&format!("o{i}"))).collect());
        s.show(8 + 6);
        assert_eq!(s.scroll, 0.0);
        s.show(8 + 8);
        assert_eq!((s.scroll, s.last_scroll()), (PITCH, 2.0 * PITCH));
        s.show(8 + 2);
        assert_eq!(s.scroll, PITCH);
        let mut list: Vec<Item> = (0..24).map(|i| half(&format!("o{i}"))).collect();
        list.insert(6, Item::wide(Row::head("H"), 34.0));
        let mut s = sets(list);
        s.scroll = s.last_scroll();
        s.show(8 + 6);
        assert_eq!(s.scroll, s.rows[6].rect.y - TOP);
    }

    #[test]
    fn notes_break_between_words() {
        assert_eq!(wrap("• one two three\n\nfour", 9), ["• one two", "three", "four"]);
        // A word longer than a line stays whole.
        assert_eq!(wrap("abcdefgh ij", 4), ["abcdefgh", "ij"]);
        // The longest block fits the view.
        assert!(72.0 + NOTE_LINES as f32 * NOTE_LINE_H <= VIEW);
    }

    #[test]
    fn buttons_leave_room_for_the_name() {
        let rows = place((0..3).map(|i| site(i, 3)).collect());
        for r in &rows {
            assert!(r.text_w >= 380.0, "{}", r.text_w);
            assert_eq!(r.targets.last().unwrap().rect.x + r.targets.last().unwrap().rect.w, r.rect.x + r.rect.w - PAD);
        }
    }

    #[test]
    fn focus_stays_near_a_target_that_went_away() {
        S.set(sets((0..3).map(|i| half(&format!("o{i}"))).collect()));
        assert_eq!((gone(10, 11), gone(12, 11), gone(9, 8)), (10, 10, 2));
        S.take();
    }
}
