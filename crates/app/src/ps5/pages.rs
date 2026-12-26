//! What each page has, where it starts and what OK does. Places are on the 1920 × 1080 design and only
//! decide where the arrows go, so what's below a text of unknown height is estimated.

use slint::{ComponentHandle, Model, ModelRc, SharedString};
use tvdash_core::Command;

use super::{Over, View};
use crate::focus::Rect;
use crate::nav::page::PageFocus;
use crate::nav::{FocusSet, Target};
use crate::shell_tv::Tab;
use crate::{
    AppsPage, CollectionPageState, Dash, EpisodeRowData, HomeState, LaptopWindow, Library, LibraryLanding,
    MoviePageState, Scoreboard, SeasonTabData, ShowPageState, Sports, TvUi, Watch, WatchCard, bridge,
};
use crate::words;

/// Home shows this many of the apps, and this many cards below them.
const APPS: usize = 7;
const UP_NEXT: usize = 4;
/// With more seasons than this, the last place opens the list of all of them.
const SEASONS: usize = 6;
const KEYS: &str = "abcdefghijklmnopqrstuvwxyz0123456789";

fn target(id: impl Into<String>, x: f32, y: f32, w: f32, h: f32) -> Target {
    Target { id: id.into(), rect: Rect { x, y, w, h } }
}

/// Buttons or tabs side by side.
fn row(out: &mut Vec<Target>, x: f32, y: f32, w: f32, h: f32, ids: impl IntoIterator<Item = String>) {
    out.extend(ids.into_iter().enumerate().map(|(i, id)| target(id, x + i as f32 * (w + 16.0), y, w, h)));
}

#[derive(Clone, Copy)]
struct Grid {
    x: f32,
    y: f32,
    cols: usize,
    pitch: (f32, f32),
    size: (f32, f32),
}

impl Grid {
    fn at(&self, id: String, i: usize) -> Target {
        let (col, row) = ((i % self.cols) as f32, (i / self.cols) as f32);
        target(id, self.x + col * self.pitch.0, self.y + row * self.pitch.1, self.size.0, self.size.1)
    }

    fn all(&self, out: &mut Vec<Target>, ids: impl IntoIterator<Item = String>) {
        out.extend(ids.into_iter().enumerate().map(|(i, id)| self.at(id, i)));
    }
}

fn ids<T: Clone + 'static>(kind: &str, list: ModelRc<T>, key: impl Fn(T) -> SharedString) -> Vec<String> {
    list.iter().map(|x| format!("{kind}:{}", key(x))).collect()
}

/// The buttons there are, in this order.
fn having<const N: usize>(ids: [(&str, bool); N]) -> impl Iterator<Item = String> {
    ids.into_iter().filter(|(_, on)| *on).map(|(id, _)| id.to_owned())
}

// ---- What's on the pages ----

/// The seasons, without the extras.
fn seasons(laptop: &LaptopWindow) -> Vec<SeasonTabData> {
    laptop.global::<ShowPageState>().get_seasons().iter().filter(|s| s.rating_key != "extras").collect()
}

/// The page is about this Home tile: 0 What's On, then the apps, then All apps.
pub(super) fn slot(laptop: &LaptopWindow, selected: &str) -> usize {
    let apps = laptop.global::<HomeState>().get_apps_bar();
    let n = apps.row_count().min(APPS);
    match selected.strip_prefix("tile:") {
        Some("all") => n + 1,
        Some(id) => apps.iter().take(n).position(|a| a.id == id).map_or(0, |i| i + 1),
        None => 0,
    }
}

/// Where the Library item with this id is, counted over the three shelves, and its key.
pub(super) fn shelf_place(laptop: &LaptopWindow, selected: &str) -> Option<(usize, SharedString)> {
    let ll = laptop.global::<LibraryLanding>();
    let (s1, s2, s3) = (ll.get_shelf1(), ll.get_shelf2(), ll.get_shelf3());
    let (shelf, key) = selected.split_once(':')?;
    let (before, i) = match shelf {
        "s1" => (0, s1.iter().position(|t| t.rating_key == key)?),
        "s2" => (s1.row_count(), s2.iter().position(|t| t.rating_key == key)?),
        "s3" => (s1.row_count() + s2.row_count(), s3.iter().position(|t| t.rating_key == key)?),
        _ => return None,
    };
    Some((before + i, key.into()))
}

/// The episode the title card is about.
fn episode_row(laptop: &LaptopWindow, fresh: bool) -> Option<EpisodeRowData> {
    let sp = laptop.global::<ShowPageState>();
    let find = |key: SharedString| sp.get_episodes().iter().find(|e| e.rating_key == key);
    let current = if fresh { None } else { find(sp.get_focused_episode().rating_key) };
    current.or_else(|| find(sp.get_up_next_key())).or_else(|| sp.get_episodes().row_data(0))
}

/// Keep the title card on an episode of this season. `fresh`: the next one to watch.
pub(super) fn pick_episode(laptop: &LaptopWindow, fresh: bool) {
    let sp = laptop.global::<ShowPageState>();
    let row = episode_row(laptop, fresh).unwrap_or_default();
    if row.rating_key != sp.get_focused_episode().rating_key {
        sp.set_focused_episode(row);
    }
}

pub(super) fn episode(laptop: &LaptopWindow) -> Option<String> {
    episode_row(laptop, false).map(|e| format!("ep:{}", e.rating_key))
}

/// What opened the season that's on screen.
pub(super) fn opened_from(laptop: &LaptopWindow) -> String {
    let key = laptop.global::<ShowPageState>().get_selected_season();
    let list = seasons(laptop);
    let shown = if list.len() > SEASONS { SEASONS - 1 } else { SEASONS };
    match list.iter().position(|s| s.rating_key == key) {
        Some(i) if i < shown => format!("season:{key}"),
        Some(_) => "all-seasons".into(),
        None => "tab:extras".into(),
    }
}

/// Search's groups of results.
fn results(laptop: &LaptopWindow) -> Vec<(&'static str, ModelRc<WatchCard>)> {
    let w = laptop.global::<Watch>();
    let extra = if w.get_only_now() { ModelRc::default() } else { w.get_extra() };
    vec![("lib", w.get_library()), ("inc", w.get_included()), ("extra", extra)]
}

pub(super) fn first_result(f: &FocusSet) -> Option<usize> {
    (0..f.rects().len()).find(|i| f.id_at(*i).is_some_and(is_result))
}

fn is_result(id: &str) -> bool {
    ["lib:", "inc:", "extra:"].iter().any(|k| id.starts_with(k))
}

/// The links of an event, with their labels.
fn links(r: &crate::SportsRowData) -> Vec<(&'static str, &'static str, SharedString)> {
    [
        ("stream", words::STREAM, &r.stream_url),
        ("stats", words::LIVE_STATS, &r.stats_url),
        ("audio", words::AUDIO, &r.audio_url),
        ("details", words::DETAILS, &r.details_url),
    ]
    .into_iter()
    .filter(|(_, _, url)| !url.is_empty())
    .map(|(id, label, url)| (id, label, url.clone()))
    .collect()
}

/// Everything that can have focus. The first one is where the page starts, unless `start` says
/// otherwise.
pub(super) fn targets(laptop: &LaptopWindow, view: View, open: Option<Over>, selected: Option<&str>) -> Vec<Target> {
    if let Some(open) = open {
        return in_list(laptop, view, open);
    }
    let mut out = Vec::new();
    match view {
        View::Info => {}
        View::Home => {
            let hs = laptop.global::<HomeState>();
            let apps = hs.get_apps_bar();
            let tiles = ["tile:now".to_owned()].into_iter();
            let tiles = tiles.chain(apps.iter().take(APPS).map(|a| format!("tile:{}", a.id)));
            row(&mut out, 96.0, 182.0, 132.0, 132.0, tiles.chain(["tile:all".to_owned()]));
            let now = hs.get_whats_on();
            let restart = slot(laptop, selected.unwrap_or_default()) == 0 && now.has_item && !now.is_app;
            row(&mut out, 120.0, 620.0, 220.0, 72.0, having([("play", true), ("restart", restart)]));
            out.push(target("info", 1364.0, 590.0, 460.0, 136.0));
            let mut x = 96.0;
            for (i, card) in hs.get_up_next().iter().take(UP_NEXT).enumerate() {
                let w = if i == 0 { 420.0 } else { 300.0 };
                out.push(target(format!("up:{}", card.key), x, 790.0, w, 190.0));
                x += w + 16.0;
            }
            if hs.get_just_added().visible {
                out.push(target("added", x, 790.0, 340.0, 190.0));
            }
        }
        View::Apps => {
            let ap = laptop.global::<AppsPage>();
            let last = ap.get_has_last_app();
            let (cols, pitch) = if last { (5, 264.0) } else { (6, 272.0) };
            Grid { x: 96.0, y: 196.0, cols, pitch: (pitch, 214.0), size: (248.0, 186.0) }
                .all(&mut out, ids("app", ap.get_apps(), |a| a.id));
            if last {
                out.push(target("last", 1436.0, 196.0, 388.0, 240.0));
            }
        }
        View::Library => {
            let ll = laptop.global::<LibraryLanding>();
            let has = !ll.get_focus().rating_key.is_empty();
            row(&mut out, 120.0, 420.0, 200.0, 72.0, having([("play", has), ("page", has)]));
            let shelves = [
                (240.0, ids("s1", ll.get_shelf1(), |t| t.rating_key)),
                (340.0, ids("s2", ll.get_shelf2(), |t| t.rating_key)),
                (340.0, ids("s3", ll.get_shelf3(), |t| t.rating_key)),
            ];
            let mut y = 610.0;
            for (pitch, shelf) in shelves.into_iter().filter(|(_, s)| !s.is_empty()) {
                let rows = shelf.len().div_ceil(6) as f32;
                Grid { x: 96.0, y, cols: 6, pitch: (292.0, pitch), size: (268.0, pitch - 24.0) }.all(&mut out, shelf);
                y += rows * pitch + 72.0;
            }
            library_tabs(&mut out);
        }
        View::Browse => {
            let lib = laptop.global::<Library>();
            Grid { x: 96.0, y: 272.0, cols: 6, pitch: (292.0, 340.0), size: (268.0, 316.0) }
                .all(&mut out, (0..lib.get_browse_items().row_count()).map(|i| format!("item:{i}")));
            library_tabs(&mut out);
            out.push(target("kind", 520.0, 124.0, 200.0, 54.0));
            let mut x = 104.0;
            for l in ["".to_owned(), "#".to_owned()].into_iter().chain(('A'..='Z').map(String::from)) {
                let w = if l.is_empty() { 56.0 } else { 40.0 };
                out.push(target(format!("letter:{l}"), x, 202.0, w, 36.0));
                x += w + 6.0;
            }
        }
        View::Movie => {
            let mp = laptop.global::<MoviePageState>();
            let buttons = [("play", true), ("restart", mp.get_show_from_start()), ("trailer", mp.get_has_trailer())];
            row(&mut out, 532.0, 462.0, 214.0, 72.0, having(buttons));
            if mp.get_in_collection() {
                out.push(target("collection", 532.0, 560.0, 540.0, 64.0));
            }
            let extras = mp.get_extras();
            let more = extras.row_count() > 0;
            row(&mut out, 100.0, 774.0, 220.0, 46.0, having([("tab:cast", true), ("tab:extras", more)]));
            if more && mp.get_tab() == "extras" {
                Grid { x: 96.0, y: 846.0, cols: 5, pitch: (350.0, 262.0), size: (328.0, 244.0) }
                    .all(&mut out, ids("extra", extras, |e| e.key));
            } else {
                Grid { x: 96.0, y: 846.0, cols: 8, pitch: (222.0, 300.0), size: (200.0, 274.0) }
                    .all(&mut out, (0..mp.get_cast().row_count()).map(|i| format!("cast:{i}")));
            }
        }
        View::Show => {
            let sp = laptop.global::<ShowPageState>();
            let buttons = [("play", true), ("first", true), ("trailer", sp.get_has_trailer())];
            row(&mut out, 128.0, 444.0, 260.0, 72.0, having(buttons));
            let more = sp.get_extras_count() > 0;
            row(&mut out, 100.0, 592.0, 170.0, 46.0, having([("tab:seasons", true), ("tab:extras", more)]));
            let list = seasons(laptop);
            let tiles = Grid { x: 96.0, y: 676.0, cols: 6, pitch: (292.0, 0.0), size: (268.0, 320.0) };
            let many = list.len() > SEASONS;
            let shown = if many { SEASONS - 1 } else { SEASONS };
            tiles.all(&mut out, list.iter().take(shown).map(|s| format!("season:{}", s.rating_key)));
            if many {
                out.push(tiles.at("all-seasons".into(), shown));
            }
            if !list.is_empty() {
                out.push(target("episodes", 96.0, 1010.0, 260.0, 56.0));
            }
        }
        View::Episodes => {
            let sp = laptop.global::<ShowPageState>();
            if sp.get_episodes().row_count() > 0 {
                row(&mut out, 128.0, 406.0, 200.0, 72.0, having([("play", true), ("restart", true)]));
            }
            let sel = sp.get_selected_season();
            let n = seasons(laptop).len();
            let list = sp.get_seasons();
            let tabs = (list.iter().enumerate())
                .filter(|(i, s)| s.rating_key == "extras" || n <= SEASONS || *i < SEASONS - 1 || s.rating_key == sel)
                .map(|(_, s)| format!("season:{}", s.rating_key));
            let all = (n > SEASONS).then(|| "all-seasons".to_owned());
            row(&mut out, 100.0, 544.0, 130.0, 46.0, tabs.chain(all));
            let mut eps = ids("ep", sp.get_episodes(), |e| e.rating_key);
            if !sp.get_next_season_key().is_empty() && !eps.is_empty() {
                eps.push("next".into());
            }
            Grid { x: 96.0, y: 630.0, cols: 6, pitch: (292.0, 240.0), size: (268.0, 216.0) }.all(&mut out, eps);
        }
        View::Collections => {
            Grid { x: 96.0, y: 196.0, cols: 6, pitch: (292.0, 440.0), size: (248.0, 416.0) }
                .all(&mut out, ids("item", laptop.global::<Library>().get_collections(), |c| c.rating_key));
        }
        View::Collection => {
            let cp = laptop.global::<CollectionPageState>();
            let films = ids("item", cp.get_items(), |m| m.rating_key);
            let buttons = [("play", !cp.get_up_next_key().is_empty()), ("restart", !films.is_empty())];
            row(&mut out, 96.0, 540.0, 260.0, 72.0, having(buttons));
            Grid { x: 900.0, y: 228.0, cols: 4, pitch: (234.0, 380.0), size: (210.0, 360.0) }.all(&mut out, films);
            let orders = ["collection", "release", "alpha"].map(|o| format!("order:{o}"));
            row(&mut out, 904.0, 144.0, 170.0, 46.0, orders);
            out.push(target("hide", 1600.0, 146.0, 224.0, 42.0));
        }
        View::Scoreboard => {
            let sb = laptop.global::<Scoreboard>();
            let mut y = 346.0;
            for group in sb.get_groups().iter() {
                let rows = group.cards.row_count().div_ceil(3) as f32;
                Grid { x: 96.0, y, cols: 3, pitch: (582.0, 224.0), size: (562.0, 204.0) }
                    .all(&mut out, ids("game", group.cards, |c| c.event_id));
                y += rows * 224.0 + 62.0;
            }
            sports_tabs(&mut out);
            out.push(target("day:prev", 104.0, 208.0, 48.0, 56.0));
            out.push(target("day:next", 264.0, 208.0, 48.0, 56.0));
            let buttons = [("today", !sb.get_is_today()), ("filter", true), ("refresh", true)];
            row(&mut out, 334.0, 208.0, 160.0, 56.0, having(buttons));
        }
        View::Events => {
            let sp = laptop.global::<Sports>();
            let mut y = 284.0;
            for (i, r) in sp.get_rows().iter().enumerate() {
                if r.kind == "game" {
                    let links = links(&r);
                    if links.is_empty() {
                        out.push(target(format!("link:{i}:none"), 96.0, y, 1728.0, 92.0));
                    }
                    row(&mut out, 1316.0, y + 26.0, 96.0, 40.0, links.iter().map(|(id, _, _)| format!("link:{i}:{id}")));
                }
                y += 12.0 + if r.kind == "day" { 44.0 } else if r.kind == "league" { 30.0 } else { 92.0 };
            }
            sports_tabs(&mut out);
            out.push(target("filter", 96.0, 208.0, 260.0, 56.0));
            let page = sp.get_page();
            if page > 0 {
                out.push(target("page:prev", 1410.0, 212.0, 130.0, 48.0));
            }
            if page + 1 < sp.get_total_pages() {
                out.push(target("page:next", 1694.0, 212.0, 130.0, 48.0));
            }
        }
        View::Search => {
            Grid { x: 96.0, y: 238.0, cols: 6, pitch: (94.0, 84.0), size: (84.0, 74.0) }
                .all(&mut out, (0..KEYS.len()).map(|i| format!("key:{i}")));
            row(&mut out, 96.0, 756.0, 160.0, 56.0, ["space", "delete", "clear"].map(String::from));
            out.push(target("only-now", 96.0, 838.0, 554.0, 40.0));
            let mut y = 178.0;
            for (kind, list) in results(laptop).into_iter().filter(|(_, l)| l.row_count() > 0) {
                let rows = list.row_count().div_ceil(4) as f32;
                Grid { x: 700.0, y, cols: 4, pitch: (284.0, 214.0), size: (268.0, 198.0) }
                    .all(&mut out, ids(kind, list, |c| c.key));
                y += rows * 214.0 + 60.0;
            }
        }
    }
    out
}

fn library_tabs(out: &mut Vec<Target>) {
    row(out, 100.0, 128.0, 116.0, 46.0, ["movies", "tv", "browse"].map(|t| format!("tab:{t}")));
}

fn sports_tabs(out: &mut Vec<Target>) {
    row(out, 100.0, 134.0, 150.0, 46.0, ["competitions", "scoreboard"].map(|t| format!("tab:{t}")));
}

/// What's in the list that's open over the page.
fn in_list(laptop: &LaptopWindow, view: View, open: Over) -> Vec<Target> {
    let mut out = Vec::new();
    match open {
        Over::Filter => {
            let choices = if view == View::Events {
                ids("choice", laptop.global::<Sports>().get_choices(), |c| c.value)
            } else {
                ids("choice", laptop.global::<Scoreboard>().get_choices(), |c| c.value)
            };
            Grid { x: 340.0, y: 280.0, cols: 1, pitch: (0.0, 46.0), size: (264.0, 44.0) }.all(&mut out, choices);
        }
        Over::Seasons => {
            Grid { x: 136.0, y: 210.0, cols: 6, pitch: (276.0, 410.0), size: (220.0, 386.0) }
                .all(&mut out, seasons(laptop).iter().map(|s| format!("pick:{}", s.rating_key)));
        }
        Over::Detail => {
            let n = laptop.global::<Watch>().get_detail_actions().row_count();
            let actions = (0..n).map(|i| format!("action:{i}")).chain(["close".to_owned()]);
            row(&mut out, 1212.0, 640.0, 120.0, 56.0, actions);
        }
    }
    out
}

/// Where a page or list that was just opened starts, and where focus goes when its target is gone.
/// "": on the first target.
pub(super) fn start(laptop: &LaptopWindow, view: View, open: Option<Over>, rt: &PageFocus<View>, list: &[Target]) -> String {
    match (view, open) {
        (View::Events, Some(_)) => format!("choice:{}", laptop.global::<Sports>().get_schedule()),
        (_, Some(Over::Filter)) => format!("choice:{}", laptop.global::<Scoreboard>().get_show()),
        (_, Some(Over::Seasons)) => format!("pick:{}", laptop.global::<ShowPageState>().get_selected_season()),
        (_, Some(Over::Detail)) => String::new(),
        (View::Episodes, _) => episode(laptop).unwrap_or_default(),
        (View::Collection, _) => rt.from_movie.as_ref().map(|key| format!("item:{key}")).unwrap_or_default(),
        (View::Search, _) if rt.results => {
            list.iter().find(|t| is_result(&t.id)).map(|t| t.id.clone()).unwrap_or_default()
        }
        _ => String::new(),
    }
}

/// Where focus goes when this button is gone.
pub(super) fn instead(id: &str) -> Option<&'static str> {
    Some(match id {
        "today" => "filter",
        "restart" => "play",
        "page:prev" => "page:next",
        "page:next" => "page:prev",
        _ => return None,
    })
}

/// An item of the page's list: it stays selected when a button gets focus.
pub(super) fn selects(view: View, id: &str) -> bool {
    match view {
        View::Home => id.starts_with("tile:"),
        View::Apps => id.starts_with("app:"),
        View::Library => ["s1:", "s2:", "s3:"].iter().any(|k| id.starts_with(k)),
        View::Browse | View::Collection => id.starts_with("item:"),
        View::Search => is_result(id),
        _ => false,
    }
}

/// The chosen one in a row of choices.
pub(super) fn chosen(laptop: &LaptopWindow, view: View, row: &str) -> Option<String> {
    let lib = laptop.global::<Library>();
    Some(match (view, row) {
        (View::Browse, "tab") => "tab:browse".into(),
        (View::Library, "tab") => format!("tab:{}", if lib.get_media_tab() == "tv" { "tv" } else { "movies" }),
        (View::Browse, "letter") => format!("letter:{}", lib.get_browse_letter()),
        (View::Movie, "tab") => {
            let mp = laptop.global::<MoviePageState>();
            let extras = mp.get_tab() == "extras" && mp.get_extras().row_count() > 0;
            if extras { "tab:extras" } else { "tab:cast" }.into()
        }
        (View::Show, "tab") => "tab:seasons".into(),
        (View::Show | View::Episodes, "season") => {
            format!("season:{}", laptop.global::<ShowPageState>().get_selected_season())
        }
        (View::Collection, "order") => format!("order:{}", laptop.global::<CollectionPageState>().get_order()),
        (View::Scoreboard, "tab") => "tab:scoreboard".into(),
        (View::Events, "tab") => "tab:competitions".into(),
        _ => return None,
    })
}

// ---- OK ----

/// OK or a click on `id`.
pub(super) fn activate(laptop: &LaptopWindow, view: View, id: &str) {
    let tv = laptop.global::<TvUi>();
    let (hs, lib) = (laptop.global::<HomeState>(), laptop.global::<Library>());
    let sp = laptop.global::<ShowPageState>();
    match (view, id.split_once(':').unwrap_or((id, ""))) {
        (View::Home, ("tile", _)) => home_play(laptop, slot(laptop, id)),
        (View::Home, ("play", _)) => home_play(laptop, slot(laptop, &super::selected(view))),
        (View::Home, ("restart", _)) => restart(laptop),
        (View::Home, ("info", _)) => tv.invoke_tab_clicked(Tab::Information as i32),
        (View::Home, ("up", key)) => hs.invoke_activate_up_next(key.into()),
        (View::Home, ("added", _)) => hs.invoke_activate_just_added(),

        (View::Apps, ("app", key)) => hs.invoke_launch_app(key.into()),
        (View::Apps, ("last", _)) => hs.invoke_launch_app(laptop.global::<AppsPage>().get_last_app_id()),

        (View::Library | View::Browse, ("tab", "browse")) => {
            if !lib.get_browse_all() {
                lib.invoke_set_browse_all(true);
            }
        }
        (View::Library | View::Browse, ("tab", kind @ ("movies" | "tv"))) => {
            lib.invoke_set_browse_all(false);
            lib.invoke_set_media_tab(kind.into());
        }
        (View::Library, ("play" | "page", _)) => {
            let key = laptop.global::<LibraryLanding>().get_focus().rating_key;
            if id == "page" && lib.get_media_tab() == "tv" {
                lib.invoke_open_show(key);
            } else {
                lib.invoke_play_key(key, id == "play");
            }
        }
        (View::Library, (shelf @ ("s1" | "s2" | "s3"), key)) => {
            let ll = laptop.global::<LibraryLanding>();
            let (name, before) = match shelf {
                "s1" => ("shelf1", 0),
                "s2" => ("shelf2", ll.get_shelf1().row_count()),
                _ => ("shelf3", ll.get_shelf1().row_count() + ll.get_shelf2().row_count()),
            };
            if let Some((i, _)) = shelf_place(laptop, &format!("{shelf}:{key}")) {
                lib.invoke_select(name.into(), (i - before) as i32);
            }
        }
        (View::Browse, ("kind", _)) => {
            lib.invoke_set_media_tab(if lib.get_media_tab() == "tv" { "movies" } else { "tv" }.into());
        }
        (View::Browse, ("letter", letter)) => lib.invoke_set_browse_letter(letter.into()),
        (View::Browse, ("item", i)) => lib.invoke_select("browse".into(), i.parse().unwrap_or(0)),

        (View::Movie, (what, key)) => {
            let mp = laptop.global::<MoviePageState>();
            match what {
                "play" => mp.invoke_play(),
                "restart" => mp.invoke_play_from_start(),
                "trailer" => mp.invoke_play_trailer(),
                "collection" => mp.invoke_open_collection(),
                "tab" => mp.invoke_set_tab(key.into()),
                "extra" => mp.invoke_play_extra(key.into()),
                "cast" => {
                    if let Some(p) = key.parse().ok().and_then(|i| mp.get_cast().row_data(i)) {
                        mp.invoke_search_person(p.name);
                    }
                }
                _ => unknown(view, id),
            }
        }

        (View::Show, ("play", _)) => match sp.get_up_next_key() {
            key if key.is_empty() => sp.invoke_play_first(),
            // An extra on screen doesn't make the next episode one.
            key => lib.invoke_play_key(key, true),
        },
        (View::Show, ("first", _)) => sp.invoke_play_first(),
        (View::Show, ("trailer", _)) => sp.invoke_play_trailer(),
        // It's the one that's open.
        (View::Show, ("tab", "seasons")) => {}
        (View::Show, ("tab", "extras")) => open_season(laptop, "extras"),
        (View::Show, ("season", key)) | (View::Show | View::Episodes, ("pick", key)) => open_season(laptop, key),
        (View::Show, ("episodes", _)) => {
            sp.set_scrolled(true);
            super::start_over();
        }
        (View::Show | View::Episodes, ("all-seasons", _)) => super::open_list(Over::Seasons),
        (View::Episodes, ("play" | "restart", _)) => {
            if let Some(ep) = episode_row(laptop, false) {
                sp.invoke_play_episode(ep.rating_key, id == "play" && ep.can_resume);
            }
        }
        (View::Episodes, ("season", key)) => {
            if sp.get_selected_season() != key {
                sp.invoke_select_season(key.into());
            }
        }
        (View::Episodes, ("ep", key)) => {
            let resume = sp.get_episodes().iter().any(|e| e.rating_key == key && e.can_resume);
            sp.invoke_play_episode(key.into(), resume);
        }
        (View::Episodes, ("next", _)) => {
            sp.invoke_select_season(sp.get_next_season_key());
            super::start_over();
        }

        (View::Collections, ("item", key)) => lib.invoke_open_collection(key.into()),
        (View::Collection, (what, key)) => {
            let cp = laptop.global::<CollectionPageState>();
            match what {
                "play" => cp.invoke_play_item(cp.get_up_next_key(), true),
                "restart" => {
                    if let Some(m) = cp.get_items().row_data(0) {
                        cp.invoke_play_item(m.rating_key, true);
                    }
                }
                "item" => cp.invoke_play_item(key.into(), true),
                "order" => cp.invoke_set_order(key.into()),
                "hide" => cp.invoke_set_hide_watched(!cp.get_hide_watched()),
                _ => unknown(view, id),
            }
        }

        (View::Scoreboard | View::Events, ("tab", name)) => {
            tv.set_sports_tab(name.into());
            // `sync` loads what was never loaded; this tries again after an error.
            let (sp, sb) = (laptop.global::<Sports>(), laptop.global::<Scoreboard>());
            if name == "competitions" && !sp.get_error().is_empty() && !sp.get_loading() {
                sp.invoke_load(sp.get_schedule(), 0);
            } else if name == "scoreboard" && !sb.get_error().is_empty() && !sb.get_loading() {
                sb.invoke_load(sb.get_day(), sb.get_show(), sb.get_final_only());
            }
        }
        (View::Scoreboard | View::Events, ("filter", _)) => super::open_list(Over::Filter),
        (View::Scoreboard, ("choice", value)) => {
            super::close(laptop, Over::Filter);
            laptop.global::<Scoreboard>().invoke_set_filter(value.into());
        }
        (View::Events, ("choice", value)) => {
            super::close(laptop, Over::Filter);
            laptop.global::<Sports>().invoke_load(value.into(), 0);
        }
        (View::Scoreboard, (what, key)) => {
            let sb = laptop.global::<Scoreboard>();
            match (what, key) {
                ("day", "prev") => sb.invoke_prev_day_clicked(),
                ("day", "next") => sb.invoke_next_day_clicked(),
                ("today", _) => sb.invoke_today_clicked(),
                ("refresh", _) => sb.invoke_refresh(),
                ("game", key) => {
                    let game = sb.get_groups().iter().find_map(|g| g.cards.iter().find(|c| c.event_id == key));
                    if let Some(c) = game.filter(|c| !c.game_url.is_empty()) {
                        sb.invoke_open_url(slint::format!("{} vs {}", c.away.full, c.home.full), c.game_url);
                    }
                }
                _ => unknown(view, id),
            }
        }
        (View::Events, (what, key)) => {
            let sp = laptop.global::<Sports>();
            match (what, key.split_once(':')) {
                ("page", _) => sp.invoke_load(sp.get_schedule(), sp.get_page() + if key == "next" { 1 } else { -1 }),
                ("link", Some((i, link))) => {
                    let row = i.parse().ok().and_then(|i| sp.get_rows().row_data(i));
                    if let Some((_, label, url)) = row.and_then(|r| links(&r).into_iter().find(|l| l.0 == link)) {
                        sp.invoke_open_url(label.into(), url);
                    }
                }
                _ => unknown(view, id),
            }
        }

        (View::Search, ("lib" | "inc" | "extra", key)) => laptop.global::<Watch>().invoke_select(key.into()),
        (View::Search, ("close", _)) => super::close(laptop, Over::Detail),
        (View::Search, (what, i)) => {
            let w = laptop.global::<Watch>();
            let i: usize = i.parse().unwrap_or(0);
            let mut q = w.get_query().to_string();
            match what {
                "action" => {
                    if let Some(a) = w.get_detail_actions().row_data(i) {
                        w.invoke_action(a);
                    }
                    return;
                }
                "only-now" => return w.set_only_now(!w.get_only_now()),
                "key" => q.extend(KEYS.chars().nth(i)),
                "space" if q.is_empty() || q.ends_with(' ') => return,
                "space" => q.push(' '),
                "delete" => {
                    q.pop();
                }
                "clear" => q.clear(),
                _ => return unknown(view, id),
            }
            w.set_query(q.as_str().into());
            w.invoke_edited(q.into());
        }

        _ => unknown(view, id),
    }
}

fn unknown(view: View, id: &str) {
    if cfg!(test) {
        panic!("no action for {id} on {view:?}");
    }
    tracing::warn!(%id, ?view, "nothing to do for this button");
}

/// The main button of a Home tile.
fn home_play(laptop: &LaptopWindow, slot: usize) {
    let hs = laptop.global::<HomeState>();
    let apps = hs.get_apps_bar();
    match slot {
        0 => hs.invoke_activate_hero(),
        i => match apps.row_data(i - 1).filter(|_| i <= APPS) {
            Some(app) => hs.invoke_launch_app(app.id),
            None => hs.invoke_open_apps_page(),
        },
    }
}

/// What's On from the start.
fn restart(laptop: &LaptopWindow) {
    match bridge::hero_item() {
        Some(mut item) => {
            item.resume_ms = None;
            bridge::send_command(Command::Play(item));
        }
        // It's playing.
        None => laptop.global::<Dash>().invoke_transport("restart".into()),
    }
}

fn open_season(laptop: &LaptopWindow, key: &str) {
    let sp = laptop.global::<ShowPageState>();
    if sp.get_selected_season() != key {
        sp.invoke_select_season(key.into());
    }
    sp.set_scrolled(true);
    super::start_over();
}
