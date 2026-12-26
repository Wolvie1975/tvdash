//! What each page has, where it starts and what OK does. Places are on the 1920 × 1080 design and only
//! decide where the arrows go, so the ones after a text of unknown width are estimated.

use slint::{ComponentHandle, Model, ModelRc, SharedString};

use super::{Runtime, View};
use crate::focus::Rect;
use crate::nav::Target;
use crate::shell_tv::Tab;
use crate::{
    AppsPage, Browse, CollectionPageState, HomeState, InfoState, LaptopWindow, Library, LibraryLanding, MoviePageState,
    Scoreboard, ShowPageState, SleepState, Sports, SportsRowData, SportsSettings, TvUi, Watch, WatchCard, tv_nav,
};
use crate::words;

/// Home shows this many of the cards and apps.
const UP_NEXT: usize = 4;
const APPS: usize = 8;
/// "All", "#" and A to Z.
const LETTERS: usize = 28;
const KEYS: &str = "abcdefghijklmnopqrstuvwxyz1234567890";

fn target(id: impl Into<String>, x: f32, y: f32, w: f32, h: f32) -> Target {
    Target { id: id.into(), rect: Rect { x, y, w, h } }
}

/// Buttons or names side by side.
fn row(out: &mut Vec<Target>, x: f32, y: f32, w: f32, h: f32, ids: impl IntoIterator<Item = String>) {
    out.extend(ids.into_iter().enumerate().map(|(i, id)| target(id, x + i as f32 * (w + 16.0), y, w, h)));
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
    [("lib", w.get_library()), ("inc", w.get_included()), ("extra", w.get_extra()), ("check", w.get_checking()), ("none", w.get_none())]
}

/// The links of an event, with their labels.
fn links(r: &SportsRowData) -> Vec<(&'static str, &'static str, SharedString)> {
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
pub(super) fn targets(laptop: &LaptopWindow, view: View) -> Vec<Target> {
    let mut out = Vec::new();
    match view {
        View::Home => {
            let hs = laptop.global::<HomeState>();
            out.push(target("now", 80.0, 228.0, 820.0, 548.0));
            out.push(target("info", 80.0, 788.0, 404.0, 230.0));
            if hs.get_just_added().visible {
                out.push(target("added", 496.0, 788.0, 404.0, 230.0));
            }
            let cards = ids("up", hs.get_up_next(), |c| c.key);
            Grid { x: 956.0, y: 290.0, cols: 1, pitch: (0.0, 134.0), size: (500.0, 112.0) }
                .all(&mut out, cards.into_iter().take(UP_NEXT));
            let apps = ids("app", hs.get_apps_bar(), |a| a.id);
            Grid { x: 1512.0, y: 286.0, cols: 3, pitch: (112.0, 112.0), size: (104.0, 104.0) }
                .all(&mut out, apps.into_iter().take(APPS));
            out.push(target("all", 1736.0, 510.0, 104.0, 104.0));
            let live = laptop.global::<SportsSettings>().get_tab_visible()
                && laptop.global::<Scoreboard>().get_live_lines().row_count() > 0;
            if live {
                out.push(target("sports", 1512.0, 634.0, 328.0, 150.0));
            }
            let y = if live { 802.0 } else { 634.0 };
            Grid { x: 1512.0, y, cols: 1, pitch: (0.0, 52.0), size: (328.0, 48.0) }
                .all(&mut out, ["search", "saver", "sleep"].map(String::from));
        }
        View::Info => out.push(target("check", 1400.0, 656.0, 220.0, 64.0)),
        View::Apps => {
            let ap = laptop.global::<AppsPage>();
            let apps = ids("app", ap.get_apps(), |a| a.id);
            // Down the first column, then the second.
            let rows = apps.len().div_ceil(2).max(1);
            out.extend(apps.into_iter().enumerate().map(|(i, id)| {
                target(id, 80.0 + (i / rows) as f32 * 590.0, 290.0 + (i % rows) as f32 * 114.0, 530.0, 96.0)
            }));
            if ap.get_has_last_app() {
                out.push(target("last", 1280.0, 290.0, 560.0, 300.0));
            }
        }
        View::Library => {
            let ll = laptop.global::<LibraryLanding>();
            let items = ids("item", ll.get_grid(), |t| t.rating_key);
            let any = !items.is_empty();
            if laptop.global::<Library>().get_media_tab() == "tv" && ll.get_rail_idx() == 1 {
                // Start watching shows six wide ones.
                Grid { x: 80.0, y: 300.0, cols: 3, pitch: (396.0, 310.0), size: (378.0, 286.0) }
                    .all(&mut out, items.into_iter().take(6));
            } else {
                Grid { x: 80.0, y: 300.0, cols: 6, pitch: (199.0, 344.0), size: (183.0, 317.0) }.all(&mut out, items);
            }
            library_tabs(&mut out);
            for (i, _) in ll.get_rail().iter().enumerate().filter(|(_, r)| r.enabled) {
                out.push(target(format!("shelf:{i}"), 1000.0 + i as f32 * 280.0, 222.0, 240.0, 42.0));
            }
            let restart = ll.get_focus().play_label == words::RESUME;
            row(&mut out, 1320.0, 954.0, 160.0, 64.0, having([("play", any), ("restart", any && restart), ("page", any)]));
        }
        View::Browse => {
            let br = laptop.global::<Browse>();
            Grid { x: 400.0, y: 354.0, cols: 2, pitch: (736.0, 86.0), size: (700.0, 74.0) }
                .all(&mut out, ids("item", br.get_items(), |i| i.key));
            library_tabs(&mut out);
            row(&mut out, 1280.0, 212.0, 110.0, 64.0, ["kind:movies", "kind:tv"].map(String::from));
            out.push(target("library", 1600.0, 212.0, 240.0, 64.0));
            // A letter without titles can't be chosen.
            let counts = br.get_letter_counts();
            let mut letters = Vec::new();
            Grid { x: 80.0, y: 310.0, cols: 4, pitch: (70.0, 70.0), size: (64.0, 64.0) }
                .all(&mut letters, (0..LETTERS).map(|i| format!("letter:{i}")));
            let has = |i: usize| i == 0 || counts.row_data(i).unwrap_or(0) > 0;
            out.extend(letters.into_iter().enumerate().filter(|(i, _)| has(*i)).map(|(_, t)| t));
        }
        View::Movie => {
            let mp = laptop.global::<MoviePageState>();
            match movie_tab(laptop) {
                "cast" => Grid { x: 80.0, y: 226.0, cols: 2, pitch: (890.0, 88.0), size: (850.0, 72.0) }
                    .all(&mut out, (0..mp.get_cast().row_count()).map(|i| format!("cast:{i}"))),
                "extras" => Grid { x: 80.0, y: 226.0, cols: 1, pitch: (0.0, 104.0), size: (1100.0, 88.0) }
                    .all(&mut out, ids("extra", mp.get_extras(), |e| e.key)),
                _ => {
                    let buttons =
                        [("play", true), ("restart", mp.get_show_from_start()), ("trailer", mp.get_has_trailer()), ("watched", true)];
                    row(&mut out, 80.0, 928.0, 200.0, 64.0, having(buttons));
                    if mp.get_in_collection() {
                        out.push(target("collection", 1070.0, 912.0, 770.0, 92.0));
                    }
                }
            }
            let extras = mp.get_extras().row_count() > 0;
            row(&mut out, 80.0, 94.0, 240.0, 76.0, having([("tab:overview", true), ("tab:cast", true), ("tab:extras", extras)]));
            out.push(back());
        }
        View::Show => {
            let sp = laptop.global::<ShowPageState>();
            row(&mut out, 80.0, 928.0, 200.0, 64.0, ["play", "restart"].map(String::from));
            Grid { x: 800.0, y: 220.0, cols: 1, pitch: (0.0, 64.0), size: (1040.0, 58.0) }
                .all(&mut out, ids("ep", sp.get_episodes(), |e| e.rating_key));
            row(&mut out, 80.0, 94.0, 200.0, 76.0, ids("season", sp.get_seasons(), |s| s.rating_key));
            out.push(back());
        }
        View::Collections => {
            Grid { x: 80.0, y: 280.0, cols: 8, pitch: (222.0, 329.0), size: (206.0, 309.0) }
                .all(&mut out, ids("item", laptop.global::<Library>().get_collections(), |c| c.rating_key));
            out.push(target("sort", 1700.0, 218.0, 140.0, 34.0));
        }
        View::Collection => {
            let cp = laptop.global::<CollectionPageState>();
            if !cp.get_up_next_key().is_empty() {
                out.push(target("play", 80.0, 600.0, 240.0, 64.0));
            }
            row(&mut out, 80.0, 680.0, 240.0, 64.0, ["order", "hide"].map(String::from));
            Grid { x: 720.0, y: 210.0, cols: 2, pitch: (575.0, 106.0), size: (545.0, 92.0) }
                .all(&mut out, ids("item", cp.get_items(), |m| m.rating_key));
            out.push(back());
        }
        View::Scoreboard => {
            let sb = laptop.global::<Scoreboard>();
            let groups = sb.get_groups();
            let w = if groups.row_count() > 3 { 410.0 } else { 560.0 };
            for (i, group) in groups.iter().enumerate() {
                Grid { x: 80.0 + i as f32 * (w + 40.0), y: 426.0, cols: 1, pitch: (0.0, 122.0), size: (w, 110.0) }
                    .all(&mut out, ids("game", group.cards, |c| c.event_id));
            }
            sports_tabs(&mut out);
            out.push(target("day:prev", 1420.0, 226.0, 30.0, 44.0));
            out.push(target("day:next", 1660.0, 226.0, 30.0, 44.0));
            out.push(target("refresh", 1740.0, 226.0, 100.0, 44.0));
            row(&mut out, 80.0, 300.0, 90.0, 40.0, ids("league", sb.get_choices(), |c| c.value));
        }
        View::Events => {
            let mut y = 306.0;
            for (i, r) in laptop.global::<Sports>().get_rows().iter().enumerate() {
                if r.kind == "game" {
                    let links = links(&r);
                    if links.is_empty() {
                        out.push(target(format!("link:{i}:none"), 80.0, y, 1760.0, 64.0));
                    }
                    row(&mut out, 1520.0, y + 15.0, 64.0, 34.0, links.iter().map(|(id, _, _)| format!("link:{i}:{id}")));
                    y += 74.0;
                } else {
                    y += 54.0;
                }
            }
            sports_tabs(&mut out);
        }
        View::Search => {
            Grid { x: 80.0, y: 320.0, cols: 6, pitch: (76.0, 76.0), size: (64.0, 64.0) }
                .all(&mut out, KEYS.chars().map(|c| format!("key:{c}")));
            row(&mut out, 80.0, 784.0, 140.0, 64.0, ["space", "delete", "clear"].map(String::from));
            let mut y = 290.0;
            for (kind, list) in results(laptop).into_iter().filter(|(_, l)| l.row_count() > 0) {
                let rows = list.row_count() as f32;
                Grid { x: 720.0, y, cols: 1, pitch: (0.0, 92.0), size: (1100.0, 80.0) }.all(&mut out, ids(kind, list, |c| c.key));
                y += rows * 92.0 + 66.0;
            }
            out.push(back());
        }
        View::Result => {
            let n = laptop.global::<Watch>().get_detail_actions().row_count();
            Grid { x: 720.0, y: 700.0, cols: 1, pitch: (0.0, 50.0), size: (500.0, 48.0) }
                .all(&mut out, (0..n).map(|i| format!("action:{i}")).chain(["close".to_owned()]));
            out.push(back());
        }
    }
    out
}

fn back() -> Target {
    target("back", 72.0, 44.0, 500.0, 36.0)
}

fn library_tabs(out: &mut Vec<Target>) {
    row(out, 80.0, 212.0, 210.0, 76.0, ["movies", "tv", "browse"].map(|t| format!("tab:{t}")));
}

fn sports_tabs(out: &mut Vec<Target>) {
    row(out, 80.0, 212.0, 340.0, 76.0, ["scoreboard", "competitions"].map(|t| format!("tab:{t}")));
}

fn movie_tab(laptop: &LaptopWindow) -> &'static str {
    let mp = laptop.global::<MoviePageState>();
    match mp.get_tab().as_str() {
        "cast" => "cast",
        "extras" if mp.get_extras().row_count() > 0 => "extras",
        _ => "overview",
    }
}

/// Where a page that was just opened starts. "": on the first target.
pub(super) fn start(laptop: &LaptopWindow, view: View, rt: &Runtime, list: &[Target]) -> String {
    match view {
        View::Library => item(laptop, view, None).unwrap_or_default(),
        View::Collection => rt.from_movie.as_ref().map(|key| format!("item:{key}")).unwrap_or_default(),
        View::Search if rt.results => list.iter().find(|t| in_list(view, &t.id)).map(|t| t.id.clone()).unwrap_or_default(),
        _ => String::new(),
    }
}

/// Where focus goes when this button is gone.
pub(super) fn instead(id: &str) -> Option<&'static str> {
    Some(match id {
        "restart" => "play",
        "sports" => "search",
        _ => return None,
    })
}

/// An item of the page's list. One of them stays selected while a button has focus.
pub(super) fn in_list(view: View, id: &str) -> bool {
    let kind = id.split_once(':').map_or("", |(kind, _)| kind);
    match view {
        View::Apps => kind == "app",
        View::Library | View::Browse | View::Collections | View::Collection => kind == "item",
        View::Movie => matches!(kind, "cast" | "extra"),
        View::Show => kind == "ep",
        View::Scoreboard => kind == "game",
        View::Events => kind == "link",
        View::Search => matches!(kind, "lib" | "inc" | "extra" | "check" | "none"),
        View::Home | View::Info | View::Result => false,
    }
}

/// The list's selected item. `last` is the one that last had focus.
pub(super) fn item(laptop: &LaptopWindow, view: View, last: Option<&String>) -> Option<String> {
    match view {
        // What the panel beside the list is about.
        View::Library => {
            let key = laptop.global::<LibraryLanding>().get_focus().rating_key;
            (!key.is_empty()).then(|| format!("item:{key}"))
        }
        // One of this season, else the next one to watch.
        View::Show => {
            let sp = laptop.global::<ShowPageState>();
            let has = |id: &str| sp.get_episodes().iter().any(|e| id.strip_prefix("ep:") == Some(e.rating_key.as_str()));
            let next = format!("ep:{}", sp.get_up_next_key());
            last.filter(|id| has(id)).cloned().or_else(|| has(&next).then_some(next))
        }
        _ => last.cloned(),
    }
}

/// The page's text and picture follow the list's focused item.
pub(super) fn show_item(laptop: &LaptopWindow, view: View, id: &str) {
    let key = id.split_once(':').map_or("", |(_, key)| key);
    match view {
        View::Library => {
            let ll = laptop.global::<LibraryLanding>();
            if ll.get_focus().rating_key != key
                && let Some(i) = ll.get_grid().iter().position(|t| t.rating_key == key)
            {
                ll.invoke_focus_changed(i as i32 + 4);
            }
        }
        View::Show => {
            let sp = laptop.global::<ShowPageState>();
            if let Some(ep) = sp.get_episodes().iter().find(|e| e.rating_key == key) {
                sp.set_focused_episode(ep);
            }
        }
        _ => {}
    }
}

/// The chosen one in a row of choices.
pub(super) fn chosen(laptop: &LaptopWindow, row: &str) -> Option<String> {
    let tv = laptop.global::<Library>().get_media_tab() == "tv";
    Some(match row {
        "tab" => format!("tab:{}", if tv { "tv" } else { "movies" }),
        "shelf" => format!("shelf:{}", laptop.global::<LibraryLanding>().get_rail_idx()),
        "letter" => format!("letter:{}", laptop.global::<Browse>().get_letter()),
        "movie" => format!("tab:{}", movie_tab(laptop)),
        "season" => format!("season:{}", laptop.global::<ShowPageState>().get_selected_season()),
        "league" => format!("league:{}", laptop.global::<Scoreboard>().get_show()),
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
        View::Home => match what {
            "now" => hs.invoke_activate_hero(),
            "info" => tv_nav::switch_tab(laptop, Tab::Information),
            "added" => hs.invoke_activate_just_added(),
            "up" => hs.invoke_activate_up_next(key.into()),
            "app" => hs.invoke_launch_app(key.into()),
            "all" => hs.invoke_open_apps_page(),
            "sports" => {
                tv.set_sports_tab("scoreboard".into());
                tv_nav::switch_tab(laptop, Tab::Sports);
            }
            "search" => tv_nav::go_search(laptop),
            "saver" => {
                tv.set_ambient(true);
                crate::bridge::start_ambient(laptop);
            }
            "sleep" => laptop.global::<SleepState>().invoke_open_picker(),
            _ => unknown(view, id),
        },
        View::Info => match what {
            "check" => laptop.global::<InfoState>().invoke_check_leaf(),
            _ => unknown(view, id),
        },
        View::Apps => match what {
            "app" => hs.invoke_launch_app(key.into()),
            "last" => hs.invoke_launch_app(laptop.global::<AppsPage>().get_last_app_id()),
            _ => unknown(view, id),
        },

        View::Library | View::Browse => match (what, key) {
            ("tab", "browse") => {
                if !lib.get_browse_all() {
                    lib.invoke_set_browse_all(true);
                }
            }
            ("tab", _) => {
                lib.invoke_set_browse_all(false);
                lib.invoke_set_media_tab(key.into());
            }
            ("library", _) => lib.invoke_set_browse_all(false),
            // It stays on Browse all.
            ("kind", _) => {
                if lib.get_media_tab() != key {
                    lib.invoke_set_media_tab(key.into());
                }
            }
            ("letter", _) => laptop.global::<Browse>().invoke_set_letter(key.parse().unwrap_or(0)),
            ("item", _) if view == View::Browse => laptop.global::<Browse>().invoke_activate(key.into()),
            ("item", _) => {
                let ll = laptop.global::<LibraryLanding>();
                if let Some(i) = ll.get_grid().iter().position(|t| t.rating_key == key) {
                    ll.invoke_grid_activated(i as i32);
                }
            }
            ("shelf", _) => laptop.global::<LibraryLanding>().invoke_rail_selected(key.parse().unwrap_or(0)),
            ("play" | "restart" | "page", _) => {
                let key = laptop.global::<LibraryLanding>().get_focus().rating_key;
                match what {
                    _ if key.is_empty() => {}
                    "page" if lib.get_media_tab() == "tv" => lib.invoke_open_show(key),
                    "page" => lib.invoke_open_movie(key),
                    _ => lib.invoke_play_key(key, what == "play"),
                }
            }
            _ => unknown(view, id),
        },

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
                "cast" => {
                    if let Some(p) = key.parse().ok().and_then(|i| mp.get_cast().row_data(i)) {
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
            "sort" => {
                let next = match lib.get_sort().as_str() {
                    "recent" => "title_asc",
                    "title_asc" => "title_desc",
                    _ => "recent",
                };
                lib.invoke_set_sort(next.into());
            }
            _ => unknown(view, id),
        },
        View::Collection => {
            let cp = laptop.global::<CollectionPageState>();
            match what {
                "play" => cp.invoke_play_item(cp.get_up_next_key(), true),
                "item" => cp.invoke_play_item(key.into(), true),
                "order" => {
                    let next = match cp.get_order().as_str() {
                        "collection" => "release",
                        "release" => "alpha",
                        _ => "collection",
                    };
                    cp.invoke_set_order(next.into());
                }
                "hide" => cp.invoke_set_hide_watched(!cp.get_hide_watched()),
                _ => unknown(view, id),
            }
        }

        View::Scoreboard | View::Events => {
            let (sp, sb) = (laptop.global::<Sports>(), laptop.global::<Scoreboard>());
            match (what, key) {
                ("tab", _) => {
                    tv.set_sports_tab(key.into());
                    // `sync` loads what was never loaded; this tries again after an error.
                    if key == "competitions" && !sp.get_error().is_empty() && !sp.get_loading() {
                        sp.invoke_load(sp.get_schedule(), 0);
                    } else if key == "scoreboard" && !sb.get_error().is_empty() && !sb.get_loading() {
                        sb.invoke_load(sb.get_day(), sb.get_show(), sb.get_final_only());
                    }
                }
                ("day", "prev") => sb.invoke_prev_day_clicked(),
                ("day", "next") => sb.invoke_next_day_clicked(),
                ("refresh", _) => sb.invoke_refresh(),
                ("league", _) => sb.invoke_set_filter(key.into()),
                ("game", _) => {
                    let game = sb.get_groups().iter().find_map(|g| g.cards.iter().find(|c| c.event_id == key));
                    if let Some(c) = game.filter(|c| !c.game_url.is_empty()) {
                        sb.invoke_open_url(slint::format!("{} vs {}", c.away.full, c.home.full), c.game_url);
                    }
                }
                ("link", _) => {
                    let (i, link) = key.split_once(':').unwrap_or_default();
                    let row = i.parse().ok().and_then(|i| sp.get_rows().row_data(i));
                    if let Some((_, label, url)) = row.and_then(|r| links(&r).into_iter().find(|l| l.0 == link)) {
                        sp.invoke_open_url(label.into(), url);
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

fn unknown(view: View, id: &str) {
    if cfg!(test) {
        panic!("no action for {id} on {view:?}");
    }
    tracing::warn!(%id, ?view, "nothing to do for this button");
}
