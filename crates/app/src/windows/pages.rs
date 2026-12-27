//! What each page shows, what can have focus and what OK does. Places are on the 1920 × 1080 design
//! and only decide where the arrows go, so the ones after a text of unknown width are estimated.

use chrono::Utc;
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use tvdash_core::events::Command;
use tvdash_core::models::{MediaItem, MediaKind};

use super::{View, collections, information, library, sports, title, zoom};
use crate::bridge::{self, info::rain_note};
use crate::focus::Rect;
use crate::nav::Target;
use crate::{
    AppTile, AppsPage, Dash, HomeState, InfoState, LaptopWindow, Library, SiteEditor, TvUi, WindowsButtonItem, WindowsState, format,
    words,
};

/// Home's panel.
const WATCHING: usize = 5;
const ADDED: usize = 2;
const LAST_USED: usize = 4;
/// Apps in a row.
const COLS: usize = 6;

pub(super) fn target(id: impl Into<String>, x: f32, y: f32, w: f32, h: f32) -> Target {
    Target { id: id.into(), rect: Rect { x, y, w, h } }
}

/// Everything that can have focus.
pub(super) fn targets(laptop: &LaptopWindow, view: View) -> Vec<Target> {
    let ws = laptop.global::<WindowsState>();
    let mut out = Vec::new();
    match view {
        View::Home => {
            let buttons = ws.get_home_buttons();
            out.extend(buttons.iter().enumerate().map(|(i, b)| target(b.id, 144.0 + i as f32 * 190.0, 668.0, 174.0, 68.0)));
            let card = |kind: &str, key: &SharedString, x: f32| target(format!("{kind}:{key}"), x, 843.0, 169.0, 174.0);
            out.extend(ws.get_watching().iter().enumerate().map(|(i, c)| card("item", &c.key, 145.0 + i as f32 * 182.8)));
            out.extend(ws.get_added().iter().enumerate().map(|(i, c)| card("new", &c.key, 1077.0 + i as f32 * 187.0)));
            let apps = laptop.global::<HomeState>().get_apps_bar();
            out.extend(apps.iter().take(LAST_USED).enumerate().map(|(i, a)| {
                let (x, y) = (1469.0 + (i % 2) as f32 * 159.0, 843.0 + (i / 2) as f32 * 93.0);
                target(format!("app:{}", a.id), x, y, 147.0, 81.0)
            }));
        }
        View::Apps => {
            out.extend(ws.get_apps().iter().enumerate().map(|(i, a)| {
                let (x, y) = (145.0 + (i % COLS) as f32 * 274.0, 769.0 + (i / COLS) as f32 * 131.0);
                target(format!("app:{}", a.id), x, y, 260.0, 117.0)
            }));
            out.push(target("add", 1637.0, 717.0, 138.0, 40.0));
        }
        View::Information => out = information::targets(laptop),
        View::Library | View::Letters | View::Letter => out = library::targets(laptop, view),
        View::Movie | View::Show => out = title::targets(view),
        View::Collections | View::Collection => out = collections::targets(view),
        View::Sports | View::Game => out = sports::targets(view),
        View::Overview => out = zoom::targets(laptop),
    }
    out
}

/// An item of the page's list. One of them stays selected while something else has focus.
pub(super) fn in_list(view: View, id: &str) -> bool {
    match view {
        View::Apps => id.starts_with("app:"),
        View::Information => id.starts_with("hour:"),
        _ => false,
    }
}

/// Where a page that was just opened starts. "": on its first target.
pub(super) fn start(laptop: &LaptopWindow, view: View) -> String {
    match view {
        View::Home | View::Apps => String::new(),
        View::Information => information::start(laptop),
        View::Library | View::Letters | View::Letter => library::start(laptop, view),
        View::Movie | View::Show => title::start(),
        View::Collections | View::Collection => collections::start(view),
        View::Sports | View::Game => sports::start(view),
        View::Overview => zoom::start(),
    }
}

/// Where focus goes when this button is gone.
pub(super) fn instead(id: &str) -> Option<&'static str> {
    matches!(id, "page" | "start").then_some("resume")
}

// ---- What they show ----

/// Fill the page. Keeps what's there while the app state is busy.
pub(super) fn fill(laptop: &LaptopWindow, view: View) {
    match view {
        View::Home => fill_home(laptop),
        View::Apps => fill_apps(laptop),
        // Filled when the weather or Leaf changes, and every 30 s.
        View::Information => {}
        View::Library | View::Letters | View::Letter => library::fill(laptop, view),
        View::Movie | View::Show => title::fill(laptop, view),
        View::Collections | View::Collection => collections::fill(laptop, view),
        View::Sports | View::Game => sports::fill(laptop, view),
        View::Overview => zoom::fill(laptop),
    }
}

/// The list stays the same one as long as it says the same, so nothing is rebuilt under the pointer.
fn put<T: Clone + PartialEq + 'static>(old: ModelRc<T>, new: Vec<T>, set: impl FnOnce(ModelRc<T>)) {
    if !old.iter().eq(new.iter().cloned()) {
        set(ModelRc::new(VecModel::from(new)));
    }
}

fn fill_home(laptop: &LaptopWindow) {
    let (Some(data), Some([watching, added])) = (bridge::home_data(), bridge::home_panel(WATCHING, ADDED)) else { return };
    let (ws, hs) = (laptop.global::<WindowsState>(), laptop.global::<HomeState>());
    let wo = hs.get_whats_on();

    let started = !wo.is_app && wo.progress > 0.0;
    let left = length(&data, started);
    let item = data.item.as_ref().filter(|_| !wo.is_app);
    let when = if data.in_player || wo.is_app { words::WHATS_ON } else { words::UP_NEXT };
    ws.set_home_kicker(match item {
        Some(it) => kicker(when, it),
        None if wo.has_item => when.to_owned(),
        None => String::new(),
    }.into());
    ws.set_home_title(if wo.has_item { wo.title.clone() } else { words::NOTHING_QUEUED.into() });
    ws.set_home_line(item.map_or(wo.subtitle.to_string(), |it| line(it, left)).into());
    ws.set_home_progress(if started { wo.progress } else { 0.0 });

    let page = hs.get_hero_page();
    let buttons = buttons(wo.has_item, wo.is_app, started, &page).into_iter();
    let buttons = buttons.map(|(id, label)| WindowsButtonItem { id: id.into(), label: label.into() });
    put(ws.get_home_buttons(), buttons.collect(), |m| ws.set_home_buttons(m));
    put(ws.get_watching(), watching, |m| ws.set_watching(m));
    put(ws.get_added(), added, |m| ws.set_added(m));

    let info = laptop.global::<InfoState>();
    let (clock, _) = crate::clock::format();
    let weather = if info.get_has_alert() {
        Some(info.get_alert_event().to_string())
    } else {
        rain_note(&data.hours, crate::clock::now_local(), |h| bridge::info::format_hour(h, clock)).map(|n| capital(&n))
    };
    let leaf = leaf_note(&info.get_leaf_state(), info.get_leaf_target(), &info.get_leaf_stop_time());
    let note: Vec<String> = weather.into_iter().chain(leaf).filter(|s| !s.is_empty()).collect();
    ws.set_home_note(note.join("  •  ").into());
}

/// "48 min left", or how long it is.
fn length(data: &bridge::HomeData, started: bool) -> Option<String> {
    data.duration_ms.filter(|d| *d > 0).map(|dur| match data.position_ms.filter(|_| started) {
        Some(pos) => format!("{} left", format::length(dur.saturating_sub(pos))),
        None => format::length(dur),
    })
}

/// What Home is about, in one line: "Severance, 48 min left"
pub(super) fn home_short(laptop: &LaptopWindow) -> String {
    let wo = laptop.global::<HomeState>().get_whats_on();
    if !wo.has_item {
        return words::NOTHING_QUEUED.to_owned();
    }
    let left = bridge::home_data().filter(|_| !wo.is_app).and_then(|d| length(&d, wo.progress > 0.0));
    std::iter::once(wo.title.to_string()).chain(left).collect::<Vec<_>>().join(", ")
}

/// `page` is "movie", "show" or empty.
fn buttons(has_item: bool, is_app: bool, started: bool, page: &str) -> Vec<(&'static str, &'static str)> {
    if !has_item {
        return vec![("resume", words::BROWSE_LIBRARY)];
    }
    if is_app {
        return vec![("resume", words::OPEN)];
    }
    let mut out = vec![("resume", if started { words::RESUME } else { words::PLAY })];
    match page {
        "movie" => out.push(("page", words::MOVIE_PAGE)),
        "show" => out.push(("page", words::EPISODES)),
        _ => {}
    }
    if started {
        out.push(("start", words::FROM_START));
    }
    out
}

/// "Up next · Season 2, Episode 5"
fn kicker(when: &str, item: &MediaItem) -> String {
    let Some(label) = item.episode_label.as_deref() else { return when.to_owned() };
    let number = |part: &str, letter: char| part.trim().strip_prefix(letter).and_then(|n| n.parse::<u32>().ok());
    let both = label.split_once('·').and_then(|(s, e)| Some((number(s, 'S')?, number(e, 'E')?)));
    match both {
        Some((s, e)) => format!("{when} · Season {s}, Episode {e}"),
        None => format!("{when} · {label}"),
    }
}

/// "“Trojan's Horse” · 48 min left", or "2016 · Action, Fantasy · 1 h 43 min"
fn line(item: &MediaItem, left: Option<String>) -> String {
    let mut parts = Vec::new();
    if item.kind == MediaKind::Episode {
        parts.extend(item.subtitle.as_ref().filter(|s| !s.is_empty()).map(|s| format!("“{s}”")));
    } else {
        parts.extend(item.extra.year.map(|y| y.to_string()));
        let genres: Vec<&str> = item.extra.genres.iter().take(2).map(String::as_str).collect();
        parts.extend((!genres.is_empty()).then(|| genres.join(", ")));
    }
    parts.extend(left);
    parts.join(" · ")
}

/// "Leaf full by 6:10 AM"
pub(super) fn leaf_note(state: &str, target: f32, stop: &str) -> Option<String> {
    let pct = (target * 100.0).round();
    match state {
        "charging" if stop.is_empty() => None,
        "charging" if pct >= 100.0 => Some(format!("Leaf full by {stop}")),
        "charging" => Some(format!("Leaf {pct}% by {stop}")),
        "done" => Some("Leaf is done charging".into()),
        _ => None,
    }
}

fn capital(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

fn fill_apps(laptop: &LaptopWindow) {
    let Some(recent) = bridge::try_recent_apps() else { return };
    let ws = laptop.global::<WindowsState>();
    let mut apps: Vec<AppTile> = laptop.global::<AppsPage>().get_apps().iter().collect();
    // The ones never used keep their order, A to Z.
    apps.sort_by_key(|a| recent.iter().position(|(id, _)| a.id == id.as_str()).unwrap_or(usize::MAX));
    put(ws.get_apps(), apps, |m| ws.set_apps(m));
}

/// The large app is the one last focused, else the first.
pub(super) fn show_app(laptop: &LaptopWindow, id: Option<&str>) {
    let ws = laptop.global::<WindowsState>();
    let apps = ws.get_apps();
    let key = id.and_then(|id| id.strip_prefix("app:"));
    let app = apps.iter().find(|a| Some(a.id.as_str()) == key).or_else(|| apps.row_data(0)).unwrap_or_default();
    if let Some(recent) = bridge::try_recent_apps() {
        let at = recent.iter().find(|(id, _)| app.id == id.as_str()).map(|(_, at)| *at);
        let line = at.map(|at| format!("Last opened {}", lower_first(&format::last_used(at, Utc::now().timestamp()))));
        ws.set_app_line(line.unwrap_or_default().into());
    }
    if ws.get_app() != app {
        ws.set_app(app);
    }
}

/// "This morning" inside a sentence. A weekday keeps its capital.
fn lower_first(when: &str) -> String {
    if ["This", "Last", "Yesterday"].iter().any(|w| when.starts_with(w)) { when.to_lowercase() } else { when.to_owned() }
}

// ---- OK ----

/// OK or a click on `id`. Returns what gets focus then, if the page itself can't tell.
pub(super) fn activate(laptop: &LaptopWindow, view: View, id: &str) -> Option<String> {
    if library::has(view) {
        return library::activate(laptop, id);
    }
    if title::has(view) {
        return title::activate(laptop, view, id);
    }
    if collections::has(view) {
        collections::activate(laptop, id);
        return None;
    }
    if sports::has(view) {
        return sports::activate(laptop, id);
    }
    if view == View::Information {
        information::activate(laptop, id);
        return None;
    }
    if view == View::Overview {
        zoom::activate(laptop, id);
        return None;
    }
    let (hs, lib) = (laptop.global::<HomeState>(), laptop.global::<Library>());
    let (what, key) = id.split_once(':').unwrap_or((id, ""));
    match what {
        "resume" => {
            hs.invoke_activate_hero();
            // With nothing to continue it leads to Browse all, which starts over on every visit.
            if laptop.global::<TvUi>().get_screen() == "library" {
                library::browse(laptop);
            }
        }
        "page" => {
            if let Some(item) = bridge::hero_item() {
                if hs.get_hero_page() == "movie" {
                    lib.invoke_open_movie(item.id.into());
                } else {
                    lib.invoke_open_show(item.id.into());
                }
            }
        }
        "start" => {
            let data = bridge::home_data()?;
            if data.in_player {
                laptop.global::<Dash>().invoke_transport("restart".into());
            } else if let Some(item) = data.item {
                bridge::send_command(Command::Play(MediaItem { resume_ms: None, ..item }));
            }
        }
        "item" | "new" => {
            if let Some(item) = bridge::home_panel_item(key) {
                bridge::send_command(Command::Play(item));
            }
        }
        "app" => hs.invoke_launch_app(key.into()),
        "add" => laptop.global::<SiteEditor>().invoke_add(),
        _ => debug_assert!(false, "nothing for {id}"),
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_buttons() {
        let ids = |b: Vec<(&'static str, &'static str)>| b.into_iter().map(|(_, label)| label).collect::<Vec<_>>();
        assert_eq!(ids(buttons(true, false, true, "show")), [words::RESUME, words::EPISODES, words::FROM_START]);
        assert_eq!(ids(buttons(true, false, false, "movie")), [words::PLAY, words::MOVIE_PAGE]);
        assert_eq!(ids(buttons(true, true, false, "")), [words::OPEN]);
        assert_eq!(ids(buttons(false, false, false, "")), [words::BROWSE_LIBRARY]);
    }

    #[test]
    fn home_texts() {
        let mut it = bridge::tests::item(tvdash_core::models::SourceKind::Plex, "1", "Severance");
        assert_eq!(kicker("Next", &it), "Next");
        it.extra.year = Some(2016);
        it.extra.genres = vec!["Action".into(), "Fantasy".into(), "Drama".into()];
        assert_eq!(line(&it, Some("1 h left".into())), "2016 · Action, Fantasy · 1 h left");
        it.kind = MediaKind::Episode;
        it.subtitle = Some("Trojan's Horse".into());
        it.episode_label = Some("S2 · E5".into());
        assert_eq!(kicker("Next", &it), "Next · Season 2, Episode 5");
        assert_eq!(line(&it, None), "“Trojan's Horse”");
        it.episode_label = Some("Special".into());
        assert_eq!(kicker("Next", &it), "Next · Special");

        assert_eq!(leaf_note("charging", 1.0, "6:10 AM").as_deref(), Some("Leaf full by 6:10 AM"));
        assert_eq!(leaf_note("charging", 0.8, "6:10 AM").as_deref(), Some("Leaf 80% by 6:10 AM"));
        assert_eq!((leaf_note("charging", 0.8, ""), leaf_note("offline", 0.8, "6:10 AM")), (None, None));
        assert_eq!((capital("light rain"), capital("")), ("Light rain".into(), String::new()));
        assert_eq!((lower_first("This morning"), lower_first("Friday")), ("this morning".into(), "Friday".into()));
    }
}
