//! What each page has, where it starts and what OK does. Places are on the 1920 × 1080 design and only
//! decide where the arrows go, so the ones after a text of unknown width are estimated.

use slint::{ComponentHandle, Model, ModelRc, SharedString};
use tvdash_core::models::{MediaKind, SourceKind};

use super::{View, orbit_ring, wheel};
use crate::bridge::browse::LETTERS;
use crate::bridge::library_rail::SHELF_LIMIT;
use crate::focus::Rect;
use crate::nav::page::PageFocus;
use crate::nav::Target;
use crate::ring_geom::clock_polar;
use crate::shell_tv::Tab;
use crate::{
    AppsPage, Browse, CollectionPageState, Dash, HomeState, InfoState, LaptopWindow, Library, LibraryLanding,
    MoviePageState, OrbitSportsState, Scoreboard, ShowPageState, SleepState, Sports, TvUi, Watch, WatchCard, tv_nav,
};
use crate::words;

/// Home shows this many of what was played, and as many apps.
const RECENT: usize = 4;
const TONIGHT: usize = 3;
const KEYS: &str = "abcdefghijklmnopqrstuvwxyz1234567890";
const ORDERS: [&str; 3] = ["collection", "release", "alpha"];

fn target(id: impl Into<String>, x: f32, y: f32, w: f32, h: f32) -> Target {
    Target { id: id.into(), rect: Rect { x, y, w, h } }
}

/// Buttons or names side by side.
fn row(out: &mut Vec<Target>, x: f32, y: f32, w: f32, h: f32, ids: impl IntoIterator<Item = String>) {
    out.extend(ids.into_iter().enumerate().map(|(i, id)| target(id, x + i as f32 * (w + 14.0), y, w, h)));
}

struct Grid {
    x: f32,
    y: f32,
    cols: usize,
    pitch: (f32, f32),
    size: (f32, f32),
}

impl Grid {
    fn all(&self, out: &mut Vec<Target>, ids: impl IntoIterator<Item = String>) {
        out.extend(ids.into_iter().enumerate().map(|(i, id)| {
            let (col, row) = ((i % self.cols) as f32, (i / self.cols) as f32);
            target(id, self.x + col * self.pitch.0, self.y + row * self.pitch.1, self.size.0, self.size.1)
        }));
    }
}

fn ids<T: Clone + 'static>(kind: &str, list: ModelRc<T>, key: impl Fn(T) -> SharedString) -> Vec<String> {
    list.iter().map(|x| format!("{kind}:{}", key(x))).collect()
}

/// The buttons there are, in this order.
fn having<const N: usize>(ids: [(&str, bool); N]) -> impl Iterator<Item = String> {
    ids.into_iter().filter(|(_, on)| *on).map(|(id, _)| id.to_owned())
}

/// Search's groups of results, as on the page.
fn results(laptop: &LaptopWindow) -> [(&'static str, ModelRc<WatchCard>); 5] {
    let w = laptop.global::<Watch>();
    let costs = |list| if w.get_only_now() { ModelRc::default() } else { list };
    [
        ("lib", w.get_library()),
        ("inc", w.get_included()),
        ("extra", costs(w.get_extra())),
        ("check", w.get_checking()),
        ("none", costs(w.get_none())),
    ]
}

/// Everything that can have focus. The first one is where the page starts, unless `start` says
/// otherwise.
pub(super) fn targets(laptop: &LaptopWindow, view: View) -> Vec<Target> {
    let mut out = Vec::new();
    match view {
        View::Home => {
            let hs = laptop.global::<HomeState>();
            if !hs.get_whats_on().is_app {
                row(&mut out, 110.0, 500.0, 220.0, 64.0, having([("play", true), ("page", !hs.get_hero_page().is_empty())]));
            }
            if matches!(laptop.global::<InfoState>().get_leaf_state().as_str(), "charging" | "done") {
                out.push(target("leaf", 1535.0, 282.0, 310.0, 54.0));
            }
            let recent = ids("recent", hs.get_recently_played(), |c| c.key);
            Grid { x: 110.0, y: 760.0, cols: RECENT, pitch: (194.0, 0.0), size: (160.0, 160.0) }
                .all(&mut out, recent.into_iter().take(RECENT));
            Grid { x: 940.0, y: 750.0, cols: 1, pitch: (0.0, 64.0), size: (415.0, 60.0) }
                .all(&mut out, (0..hs.get_tonight_rows().row_count().min(TONIGHT)).map(|i| format!("tonight:{i}")));
            let apps = ids("app", hs.get_apps_bar(), |a| a.id);
            Grid { x: 1396.0, y: 792.0, cols: RECENT, pitch: (108.0, 0.0), size: (96.0, 96.0) }
                .all(&mut out, apps.into_iter().take(RECENT));
            quick(&mut out, 45.0);
        }
        // Nothing to press here.
        View::Info => {}
        View::Apps => {
            let ap = laptop.global::<AppsPage>();
            let apps = ids("app", ap.get_apps(), |a| a.id);
            let turn = 360.0 / apps.len().max(1) as f32;
            out.extend(apps.into_iter().enumerate().map(|(i, id)| {
                let (x, y) = clock_polar(960.0, 580.0, 380.0, i as f32 * turn);
                target(id, x - 62.0, y - 62.0, 124.0, 124.0)
            }));
            if ap.get_has_last_app() {
                out.push(target("last", 1510.0, 440.0, 300.0, 220.0));
            }
        }
        View::Library => {
            let ll = laptop.global::<LibraryLanding>();
            let items = ids("item", ll.get_grid(), |t| t.rating_key);
            let any = !items.is_empty();
            let places = bubble_rects(items.len());
            out.extend(items.into_iter().zip(places).map(|(id, (x, y, w, h))| target(id, x, y, w, h)));
            row(&mut out, 110.0, 130.0, 130.0, 46.0, ["movies", "tv", "browse"].map(|t| format!("tab:{t}")));
            for (i, _) in ll.get_rail().iter().enumerate().filter(|(_, r)| r.enabled) {
                out.push(target(format!("shelf:{i}"), 110.0 + i as f32 * 270.0, 200.0, 260.0, 44.0));
            }
            let restart = resumes(laptop);
            row(&mut out, 660.0, 640.0, 280.0, 64.0, having([("play", any), ("restart", any && restart), ("page", any)]));
            quick(&mut out, 988.0);
        }
        View::Browse => {
            Grid { x: 290.0, y: 264.0, cols: 6, pitch: (266.0, 274.0), size: (190.0, 254.0) }
                .all(&mut out, ids("item", laptop.global::<Browse>().get_items(), |i| i.key));
            row(&mut out, 110.0, 130.0, 130.0, 46.0, ["library", "tab:movies", "tab:tv", "tab:browse", "sort"].map(String::from));
            Grid { x: 112.0, y: 200.0, cols: 1, pitch: (0.0, 27.0), size: (124.0, 27.0) }
                .all(&mut out, (0..LETTERS.len()).map(|i| format!("letter:{i}")));
            quick(&mut out, 988.0);
        }
        View::Movie => {
            let mp = laptop.global::<MoviePageState>();
            let buttons =
                [("play", true), ("restart", mp.get_show_from_start()), ("trailer", mp.get_has_trailer()), ("watched", true)];
            row(&mut out, 110.0, 530.0, 150.0, 44.0, having(buttons));
            if mp.get_in_collection() {
                out.push(target("collection", 110.0, 638.0, 600.0, 96.0));
            }
            let extras = mp.get_extras().row_count() > 0;
            row(&mut out, 1000.0, 220.0, 200.0, 48.0, having([("tab:cast", true), ("tab:extras", extras)]));
            if movie_tab(laptop) == "extras" {
                Grid { x: 1000.0, y: 320.0, cols: 1, pitch: (0.0, 100.0), size: (810.0, 88.0) }
                    .all(&mut out, ids("extra", mp.get_extras(), |e| e.key));
            } else {
                let crew = mp.get_crew().row_count();
                Grid { x: 1000.0, y: 320.0, cols: crew.max(1), pitch: (274.0, 0.0), size: (258.0, 72.0) }
                    .all(&mut out, (0..crew).map(|i| format!("crew:{i}")));
                Grid { x: 1000.0, y: if crew > 0 { 448.0 } else { 320.0 }, cols: 4, pitch: (207.0, 238.0), size: (187.0, 210.0) }
                    .all(&mut out, (0..mp.get_cast().row_count()).map(|i| format!("cast:{i}")));
            }
            out.push(back());
        }
        View::Show => {
            let sp = laptop.global::<ShowPageState>();
            out.push(target("play", 110.0, 490.0, 112.0, 112.0));
            row(&mut out, 242.0, 554.0, 150.0, 46.0, having([("restart", true), ("trailer", sp.get_has_trailer())]));
            let seasons = wheel::seasons(laptop).into_iter().map(|s| format!("season:{}", s.rating_key)).collect::<Vec<_>>();
            for (list, r) in [(seasons, 196.0), (ids("ep", sp.get_episodes(), |e| e.rating_key), 337.0)] {
                let turn = 360.0 / list.len().max(1) as f32;
                out.extend(list.into_iter().enumerate().map(|(i, id)| {
                    let (x, y) = clock_polar(1370.0, 625.0, r, (i as f32 + 0.5) * turn);
                    target(id, x - 20.0, y - 20.0, 40.0, 40.0)
                }));
            }
            out.push(back());
        }
        View::Collections => Grid { x: 110.0, y: 464.0, cols: 6, pitch: (284.0, 296.0), size: (240.0, 274.0) }
            .all(&mut out, ids("item", laptop.global::<Library>().get_collections(), |c| c.rating_key)),
        View::Collection => {
            Grid { x: 750.0, y: 214.0, cols: 1, pitch: (0.0, 92.0), size: (1060.0, 72.0) }
                .all(&mut out, ids("item", laptop.global::<CollectionPageState>().get_items(), |m| m.rating_key));
            let orders = ORDERS.iter().map(|o| format!("order:{o}")).chain(["hide".to_owned()]);
            row(&mut out, 390.0, 130.0, 170.0, 46.0, orders);
            out.push(back());
        }
        View::Sports => sports(laptop, &mut out),
        View::Search => {
            Grid { x: 110.0, y: 306.0, cols: 6, pitch: (108.0, 106.0), size: (86.0, 86.0) }
                .all(&mut out, KEYS.chars().map(|c| format!("key:{c}")));
            row(&mut out, 110.0, 964.0, 120.0, 54.0, ["space", "delete", "clear"].map(String::from));
            out.push(target("only", 1718.0, 204.0, 92.0, 50.0));
            let mut y = 330.0;
            for (kind, list) in results(laptop).into_iter().filter(|(_, l)| l.row_count() > 0) {
                let rows = list.row_count() as f32;
                Grid { x: 860.0, y, cols: 1, pitch: (0.0, 100.0), size: (950.0, 88.0) }.all(&mut out, ids(kind, list, |c| c.key));
                y += rows * 100.0 + 40.0;
            }
            out.push(back());
        }
        View::Result => {
            let n = laptop.global::<Watch>().get_detail_actions().row_count();
            row(&mut out, 528.0, 640.0, 200.0, 46.0, (0..n).map(|i| format!("action:{i}")).chain(["close".to_owned()]));
        }
    }
    out
}

fn sports(laptop: &LaptopWindow, out: &mut Vec<Target>) {
    let board = laptop.global::<OrbitSportsState>();
    out.push(target("game", 555.0, 345.0, 430.0, 430.0));
    let scores = scoreboard(laptop);
    row(out, 110.0, 130.0, 140.0, 46.0, ["tab:scoreboard", "tab:competitions"].map(String::from));
    if scores {
        row(out, 418.0, 130.0, 140.0, 46.0, ["day:prev", "day:date", "day:next", "day:today", "refresh"].map(String::from));
    }
    let leagues = if scores {
        ids("league", laptop.global::<Scoreboard>().get_choices(), |c| c.value)
    } else {
        ids("league", laptop.global::<Sports>().get_choices(), |c| c.value)
    };
    Grid { x: 110.0, y: 254.0, cols: 1, pitch: (0.0, 124.0), size: (365.0, 90.0) }.all(out, leagues);
    Grid { x: 555.0, y: 818.0, cols: 2, pitch: (170.0, 66.0), size: (160.0, 46.0) }
        .all(out, (0..board.get_actions().row_count()).map(|i| format!("link:{i}")));
    let first = ids("first", board.get_first(), |g| g.key);
    let below = if first.is_empty() { 255.0 } else { 645.0 };
    for (list, y) in [(first, 254.0), (ids("second", board.get_second(), |g| g.key), below)] {
        Grid { x: 1330.0, y, cols: 1, pitch: (0.0, 78.0), size: (480.0, 68.0) }.all(out, list);
    }
    if !scores {
        let sp = laptop.global::<Sports>();
        let pages = [("page:prev", sp.get_page() > 0), ("page:next", sp.get_page() + 1 < sp.get_total_pages())];
        row(out, 1330.0, 976.0, 150.0, 46.0, having(pages));
    }
}

fn back() -> Target {
    target("back", 110.0, 130.0, 110.0, 46.0)
}

/// The round buttons for the screensaver and the sleep timer.
fn quick(out: &mut Vec<Target>, y: f32) {
    row(out, 110.0, y, 58.0, 58.0, ["saver", "sleep"].map(String::from));
}

fn scoreboard(laptop: &LaptopWindow) -> bool {
    laptop.global::<TvUi>().get_sports_tab() == "scoreboard"
}

/// A movie that was partly watched can start over.
fn resumes(laptop: &LaptopWindow) -> bool {
    laptop.global::<Library>().get_media_tab() != "tv" && laptop.global::<LibraryLanding>().get_focus().play_label == words::RESUME
}

fn movie_tab(laptop: &LaptopWindow) -> &'static str {
    let mp = laptop.global::<MoviePageState>();
    if mp.get_tab() == "extras" && mp.get_extras().row_count() > 0 { "extras" } else { "cast" }
}

/// Where a page that was just opened starts. "": on the first target.
pub(super) fn start(laptop: &LaptopWindow, view: View, rt: &PageFocus<View>, list: &[Target]) -> String {
    match view {
        View::Library => item(laptop, view, None).unwrap_or_default(),
        // On the next one to watch, once the episodes are there.
        View::Show => item(laptop, view, None).unwrap_or_default(),
        View::Collection => rt.from_movie.as_ref().map(|key| format!("item:{key}")).unwrap_or_default(),
        View::Search if rt.results => list.iter().find(|t| in_list(view, &t.id)).map(|t| t.id.clone()).unwrap_or_default(),
        _ => String::new(),
    }
}

/// Where focus goes when this button is gone.
pub(super) fn instead(id: &str) -> Option<&'static str> {
    Some(match id {
        "restart" | "trailer" | "page" => "play",
        "leaf" => "play",
        _ if id.starts_with("link:") || id.starts_with("league:") => "game",
        "page:prev" => "page:next",
        "page:next" => "page:prev",
        _ => return None,
    })
}

/// An item of the page's list. One of them stays selected while a button has focus.
pub(super) fn in_list(view: View, id: &str) -> bool {
    let kind = id.split_once(':').map_or("", |(kind, _)| kind);
    match view {
        View::Apps => kind == "app",
        View::Library | View::Browse | View::Collections | View::Collection => kind == "item",
        View::Movie => matches!(kind, "crew" | "cast" | "extra"),
        View::Show => kind == "ep",
        View::Sports => matches!(kind, "first" | "second"),
        View::Search => matches!(kind, "lib" | "inc" | "extra" | "check" | "none"),
        View::Home | View::Info | View::Result => false,
    }
}

/// The list's selected item. `last` is the one that last had focus.
pub(super) fn item(laptop: &LaptopWindow, view: View, last: Option<&String>) -> Option<String> {
    match view {
        // What the big circle is about.
        View::Library => {
            let key = laptop.global::<LibraryLanding>().get_focus().rating_key;
            (!key.is_empty()).then(|| format!("item:{key}"))
        }
        // One of this season, else the next one to watch.
        View::Show => {
            let sp = laptop.global::<ShowPageState>();
            let has = |id: &str| sp.get_episodes().iter().any(|e| id.strip_prefix("ep:") == Some(e.rating_key.as_str()));
            let next = format!("ep:{}", sp.get_up_next_key());
            last.filter(|id| has(id)).cloned().or_else(|| has(&next).then_some(next)).or_else(|| first_unwatched(laptop))
        }
        _ => last.cloned(),
    }
}

/// Where a season starts. `None`: its episodes aren't there yet.
pub(super) fn first_unwatched(laptop: &LaptopWindow) -> Option<String> {
    let episodes = laptop.global::<ShowPageState>().get_episodes();
    let ep = episodes.iter().find(|e| !e.watched).or_else(|| episodes.row_data(0))?;
    Some(format!("ep:{}", ep.rating_key))
}

/// The Library's big circle follows the shelf's focused item.
pub(super) fn show_item(laptop: &LaptopWindow, id: &str) {
    let key = id.split_once(':').map_or("", |(_, key)| key);
    let ll = laptop.global::<LibraryLanding>();
    if ll.get_focus().rating_key != key
        && let Some(i) = ll.get_grid().iter().position(|t| t.rating_key == key)
    {
        ll.invoke_focus_changed(i as i32 + 4);
    }
}

/// "All leagues", at the top of the filter.
pub(super) fn first_league(laptop: &LaptopWindow) -> Option<String> {
    let value = if scoreboard(laptop) {
        laptop.global::<Scoreboard>().get_choices().row_data(0)?.value
    } else {
        laptop.global::<Sports>().get_choices().row_data(0)?.value
    };
    Some(format!("league:{value}"))
}

/// The chosen one in a row of choices.
pub(super) fn chosen(laptop: &LaptopWindow, view: View, row: &str) -> Option<String> {
    Some(match (view, row) {
        (View::Library, "tab") => format!("tab:{}", if laptop.global::<Library>().get_media_tab() == "tv" { "tv" } else { "movies" }),
        (View::Library, "shelf") => format!("shelf:{}", laptop.global::<LibraryLanding>().get_rail_idx()),
        (View::Browse, "letter") => format!("letter:{}", laptop.global::<Browse>().get_letter()),
        (View::Movie, "tab") => format!("tab:{}", movie_tab(laptop)),
        (View::Show, "season") => format!("season:{}", laptop.global::<ShowPageState>().get_selected_season()),
        (View::Collection, "order") => format!("order:{}", laptop.global::<CollectionPageState>().get_order()),
        (View::Sports, "tab") => format!("tab:{}", if scoreboard(laptop) { "scoreboard" } else { "competitions" }),
        (View::Sports, "league") if scoreboard(laptop) => format!("league:{}", laptop.global::<Scoreboard>().get_show()),
        (View::Sports, "league") => format!("league:{}", laptop.global::<Sports>().get_schedule()),
        _ => return None,
    })
}

// ---- OK ----

/// OK or a click on `id`.
pub(super) fn activate(laptop: &LaptopWindow, view: View, id: &str) {
    let tv = laptop.global::<TvUi>();
    let (hs, lib) = (laptop.global::<HomeState>(), laptop.global::<Library>());
    let (what, key) = id.split_once(':').unwrap_or((id, ""));
    match view {
        _ if id == "saver" => laptop.global::<Dash>().invoke_open_screensaver(),
        _ if id == "sleep" => laptop.global::<SleepState>().invoke_open_picker(),
        View::Home => match what {
            "play" if hs.get_whats_on().has_item => hs.invoke_activate_hero(),
            "play" => tv_nav::switch_tab(laptop, Tab::Library),
            "page" => open_page(laptop, crate::bridge::hero_item()),
            "recent" => open_page(laptop, crate::bridge::up_next_item_by_key(key)),
            "leaf" => tv_nav::switch_tab(laptop, Tab::Information),
            "tonight" => {
                if let Some(r) = key.parse().ok().and_then(|i| hs.get_tonight_rows().row_data(i)) {
                    match r.kind.as_str() {
                        "weather" => tv_nav::switch_tab(laptop, Tab::Information),
                        "show" => lib.invoke_open_show(r.key),
                        _ => lib.invoke_open_movie(r.key),
                    }
                }
            }
            "app" => hs.invoke_launch_app(key.into()),
            _ => unknown(view, id),
        },
        View::Info => unknown(view, id),
        View::Apps => match what {
            "app" => hs.invoke_launch_app(key.into()),
            "last" => hs.invoke_launch_app(laptop.global::<AppsPage>().get_last_app_id()),
            _ => unknown(view, id),
        },

        View::Library => {
            let ll = laptop.global::<LibraryLanding>();
            match (what, key) {
                ("tab", "browse") => lib.invoke_set_browse_all(true),
                ("tab", _) => {
                    if lib.get_media_tab() != key {
                        lib.invoke_set_media_tab(key.into());
                    }
                }
                ("shelf", _) => ll.invoke_rail_selected(key.parse().unwrap_or(0)),
                ("item", _) => {
                    if let Some(i) = ll.get_grid().iter().position(|t| t.rating_key == key) {
                        ll.invoke_grid_activated(i as i32);
                    }
                }
                ("play" | "restart" | "page", _) => {
                    let key = ll.get_focus().rating_key;
                    match what {
                        _ if key.is_empty() => {}
                        "page" if lib.get_media_tab() == "tv" => lib.invoke_open_show(key),
                        "page" => lib.invoke_open_movie(key),
                        _ => lib.invoke_play_key(key, what == "play"),
                    }
                }
                _ => unknown(view, id),
            }
        }
        View::Browse => {
            let br = laptop.global::<Browse>();
            match (what, key) {
                ("library", _) => lib.invoke_set_browse_all(false),
                // Already here.
                ("tab", "browse") => {}
                // It stays on Browse all.
                ("tab", _) => {
                    if lib.get_media_tab() != key {
                        br.invoke_set_library(key.into());
                    }
                }
                ("sort", _) => br.invoke_cycle_sort(),
                ("letter", _) => br.invoke_set_letter(key.parse().unwrap_or(0)),
                ("item", _) => br.invoke_activate(key.into()),
                _ => unknown(view, id),
            }
        }

        View::Movie => {
            let mp = laptop.global::<MoviePageState>();
            match what {
                "play" => mp.invoke_play(),
                "restart" => mp.invoke_play_from_start(),
                "trailer" => mp.invoke_play_trailer(),
                "watched" => mp.invoke_toggle_watched(),
                "collection" => mp.invoke_open_collection(),
                "tab" => mp.invoke_set_tab(key.into()),
                "extra" => mp.invoke_play_extra(key.into()),
                "crew" | "cast" => {
                    let people = if what == "crew" { mp.get_crew() } else { mp.get_cast() };
                    if let Some(p) = key.parse().ok().and_then(|i| people.row_data(i)) {
                        mp.invoke_search_person(p.name);
                    }
                }
                _ => unknown(view, id),
            }
        }
        View::Show => {
            let sp = laptop.global::<ShowPageState>();
            match what {
                "play" => match sp.get_up_next_key() {
                    key if key.is_empty() => sp.invoke_play_first(),
                    // An extra on screen doesn't make the next episode one.
                    key => lib.invoke_play_key(key, true),
                },
                "restart" => sp.invoke_play_from_start(),
                "trailer" => sp.invoke_play_trailer(),
                "season" => {
                    if sp.get_selected_season() != key {
                        sp.invoke_select_season(key.into());
                    }
                }
                "ep" => sp.invoke_play_episode(key.into(), true),
                _ => unknown(view, id),
            }
        }

        View::Collections => match what {
            "item" => lib.invoke_open_collection(key.into()),
            _ => unknown(view, id),
        },
        View::Collection => {
            let cp = laptop.global::<CollectionPageState>();
            match what {
                "item" => cp.invoke_play_item(key.into(), true),
                "order" => cp.invoke_set_order(key.into()),
                "hide" => cp.invoke_set_hide_watched(!cp.get_hide_watched()),
                _ => unknown(view, id),
            }
        }

        View::Sports => {
            let (sp, sb) = (laptop.global::<Sports>(), laptop.global::<Scoreboard>());
            let board = laptop.global::<OrbitSportsState>();
            match (what, key) {
                ("tab", _) => {
                    tv.set_sports_tab(key.into());
                    // `sync` loads what was never loaded; this tries again after an error.
                    if key == "competitions" && !sp.get_error().is_empty() && !sp.get_loading() {
                        sp.invoke_load(sp.get_schedule(), 0);
                    } else if key == "scoreboard" && !sb.get_loading() {
                        sb.invoke_load(sb.get_day(), sb.get_show(), sb.get_final_only());
                    }
                    orbit_ring::refresh(laptop);
                }
                ("day", "prev") => sb.invoke_prev_day_clicked(),
                ("day", "next") => sb.invoke_next_day_clicked(),
                ("day", _) => sb.invoke_today_clicked(),
                ("refresh", _) => sb.invoke_refresh(),
                ("league", _) if scoreboard(laptop) => sb.invoke_set_filter(key.into()),
                ("league", _) => sp.invoke_load(key.into(), 0),
                ("page", _) => {
                    if !sp.get_loading() {
                        sp.invoke_load(sp.get_schedule(), sp.get_page() + if key == "prev" { -1 } else { 1 });
                    }
                }
                ("game" | "link" | "first" | "second", _) => {
                    let named = |list: ModelRc<crate::OrbitMatch>| list.iter().find(|g| g.key == key);
                    let game = match what {
                        "first" => named(board.get_first()),
                        "second" => named(board.get_second()),
                        _ => orbit_ring::centre(laptop),
                    };
                    let link = if what == "link" { key.parse().unwrap_or(0) } else { 0 };
                    if let Some(g) = game
                        && let Some(link) = g.links.row_data(link)
                    {
                        let title = slint::format!("{} vs {}", g.away, g.home);
                        if scoreboard(laptop) {
                            sb.invoke_open_url(title, link.url);
                        } else {
                            sp.invoke_open_url(title, link.url);
                        }
                    }
                }
                _ => unknown(view, id),
            }
        }

        View::Search | View::Result => {
            let w = laptop.global::<Watch>();
            let mut q = w.get_query().to_string();
            match what {
                _ if in_list(View::Search, id) => return w.invoke_select(key.into()),
                "close" => return w.invoke_close_detail(),
                "action" => {
                    if let Some(a) = key.parse().ok().and_then(|i| w.get_detail_actions().row_data(i)) {
                        w.invoke_action(a);
                    }
                    return;
                }
                "only" => return w.set_only_now(!w.get_only_now()),
                "key" => q.push_str(key),
                "space" if q.is_empty() || q.ends_with(' ') => return,
                "space" => q.push(' '),
                "delete" => _ = q.pop(),
                "clear" => q.clear(),
                _ => return unknown(view, id),
            }
            w.set_query(q.as_str().into());
            w.invoke_edited(q.into());
        }
    }
}

/// A title's own page. What isn't on Plex has none, so that plays.
fn open_page(laptop: &LaptopWindow, item: Option<tvdash_core::models::MediaItem>) {
    let Some(item) = item else { return };
    let lib = laptop.global::<Library>();
    if item.source != SourceKind::Plex {
        laptop.global::<HomeState>().invoke_activate_up_next(item.id.into());
    } else if item.kind == MediaKind::Movie {
        lib.invoke_open_movie(item.id.into());
    } else {
        lib.invoke_open_show(item.id.into());
    }
}

fn unknown(view: View, id: &str) {
    if cfg!(test) {
        panic!("no action for {id} on {view:?}");
    }
    tracing::warn!(%id, ?view, "nothing to do for this button");
}

/// The titles of the open shelf, along the bottom of the Library.
fn bubble_rects(n: usize) -> Vec<(f32, f32, f32, f32)> {
    if n == 0 {
        return Vec::new();
    }
    let n = n.min(SHELF_LIMIT);
    let total_w = 150.0 * n as f32 + 22.0 * (n - 1) as f32;
    let x0 = (1920.0 - total_w) / 2.0;
    (0..n)
        .map(|i| (x0 + 172.0 * i as f32 + 16.0, 820.0, 118.0, 118.0))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bubble_rects_centering_and_empty() {
        assert!(bubble_rects(0).is_empty());

        let full = bubble_rects(12);
        assert_eq!(full.len(), 10);
        assert_eq!(full[0].0, 127.0);
        assert_eq!(full[9].0, 1675.0);

        let r6 = bubble_rects(6);
        assert_eq!(r6.len(), 6);
        assert_eq!(r6[0], (471.0, 820.0, 118.0, 118.0));
        assert_eq!(r6[5], (1331.0, 820.0, 118.0, 118.0));

        let r1 = bubble_rects(1);
        assert_eq!(r1, vec![(901.0, 820.0, 118.0, 118.0)]);

        let r4 = bubble_rects(4);
        assert_eq!(r4.len(), 4);
        assert_eq!(r4[0], (643.0, 820.0, 118.0, 118.0));
        assert_eq!(r4[3], (1159.0, 820.0, 118.0, 118.0));
    }
}
