//! What each page has, and what OK does with it. Places are on the 1920 × 1080 design and only decide
//! where the arrows go, so the width of a text is estimated.

use std::collections::HashSet;

use slint::{ComponentHandle, Model};
use tvdash_core::models::{MediaItem, MediaKind};

use super::{Cine, Target};
use crate::focus::Rect;
use crate::{
    AppsPage, Browse, CinematicState, CollectionPageState, Dash, HomeState, InfoState, LaptopWindow, Library,
    LibraryLanding, MoviePageState, Scoreboard, ShowPageState, SiteEditor, Sports, TvUi, bridge,
};
use crate::words;

/// The landing shows this many posters.
const SHELF: usize = 10;
/// "Live now" shows this many games.
const LIVE: usize = 6;

fn text_w(s: &str, px: f32) -> f32 {
    s.chars().count() as f32 * px * 0.55
}

/// A row of things with a text, `gap` apart.
struct Row {
    x: f32,
    y: f32,
    h: f32,
    gap: f32,
    px: f32,
    pad: f32,
    out: Vec<Target>,
}

impl Row {
    fn buttons(y: f32) -> Self {
        Self { x: 96.0, y, h: 64.0, gap: 20.0, px: 21.0, pad: 64.0, out: Vec::new() }
    }

    fn texts(y: f32, h: f32, gap: f32, px: f32) -> Self {
        Self { x: 96.0, y, h, gap, px, pad: 0.0, out: Vec::new() }
    }

    fn add(&mut self, id: impl Into<String>, text: &str) {
        let w = text_w(text, self.px) + self.pad;
        self.out.push(target(id, self.x, self.y, w, self.h));
        self.x += w + self.gap;
    }
}

fn target(id: impl Into<String>, x: f32, y: f32, w: f32, h: f32) -> Target {
    Target { id: id.into(), rect: Rect { x, y, w, h } }
}

/// A list's targets. The same thing twice gets two ids.
fn list(keys: impl Iterator<Item = String>, rect: impl Fn(usize) -> Rect) -> Vec<Target> {
    let mut seen = HashSet::new();
    keys.enumerate()
        .map(|(i, key)| {
            let id = if seen.insert(key.clone()) { format!("item:{key}") } else { format!("item:{key}#{i}") };
            Target { id, rect: rect(i) }
        })
        .collect()
}

fn is_tv(laptop: &LaptopWindow) -> bool {
    laptop.global::<Library>().get_media_tab() == "tv"
}

fn browsing(laptop: &LaptopWindow) -> bool {
    laptop.global::<Library>().get_browse_all()
}

fn competitions(laptop: &LaptopWindow) -> bool {
    laptop.global::<TvUi>().get_sports_tab() == "competitions"
}

/// The list is a column on the right that scrolls, with the buttons on the left.
pub(super) fn list_beside(laptop: &LaptopWindow, page: Cine) -> bool {
    match page {
        Cine::Apps | Cine::Sports => true,
        Cine::Library => browsing(laptop),
        _ => false,
    }
}

/// Which list the page shows. Another name: start over from its first item.
pub(super) fn list_name(laptop: &LaptopWindow, page: Cine) -> String {
    match page {
        Cine::Library if browsing(laptop) => {
            format!("browse {} {}", is_tv(laptop), laptop.global::<Browse>().get_letter())
        }
        Cine::Library => format!("landing {}", is_tv(laptop)),
        Cine::Show => laptop.global::<ShowPageState>().get_selected_season().into(),
        Cine::Collection => crate::tv_nav::collection_key(),
        Cine::Sports => filter(laptop) + &tab(laptop, page),
        _ => String::new(),
    }
}

/// The page's list, in the order on screen.
pub(super) fn items(laptop: &LaptopWindow, page: Cine) -> Vec<Target> {
    let grid = |y: f32, h: f32, pitch: f32| {
        move |i: usize| Rect { x: 96.0 + (i % 7) as f32 * 251.0, y: y + (i / 7) as f32 * pitch, w: 220.0, h }
    };
    let column = |x: f32, y: f32, w: f32, h: f32, pitch: f32| move |i: usize| Rect { x, y: y + i as f32 * pitch, w, h };
    match page {
        Cine::Apps => list(
            laptop.global::<AppsPage>().get_apps().iter().map(|a| a.id.into()),
            column(1180.0, 244.0, 644.0, 64.0, 64.0),
        ),
        Cine::Library if browsing(laptop) => list(
            laptop.global::<Browse>().get_items().iter().map(|b| b.key.into()),
            column(1140.0, 215.0, 684.0, 40.0, 52.0),
        ),
        Cine::Library => list(
            laptop.global::<LibraryLanding>().get_shelf1().iter().take(SHELF).map(|t| t.rating_key.into()),
            |i| Rect { x: 96.0 + i as f32 * 160.0, y: 659.0, w: 136.0, h: 320.0 },
        ),
        Cine::Show => list(
            laptop.global::<ShowPageState>().get_episodes().iter().map(|e| e.rating_key.into()),
            column(96.0, 622.0, 1728.0, 68.0, 72.0),
        ),
        Cine::Collections => list(
            laptop.global::<Library>().get_collections().iter().map(|c| c.rating_key.into()),
            grid(458.0, 356.0, 380.0),
        ),
        Cine::Collection => list(
            laptop.global::<CollectionPageState>().get_items().iter().map(|m| m.rating_key.into()),
            grid(490.0, 388.0, 412.0),
        ),
        Cine::Sports if competitions(laptop) => list(
            laptop.global::<Sports>().get_games().iter().map(|g| format!("{} {} {}", g.day, g.time, g.matchup)),
            column(1180.0, 280.0, 644.0, 84.0, 84.0),
        ),
        Cine::Sports => {
            let live = laptop.global::<Scoreboard>().get_live_cards();
            // One game is the title card itself.
            let n = if live.row_count() > 1 { LIVE } else { 0 };
            list(live.iter().take(n).map(|g| g.event_id.into()), column(1140.0, 297.0, 684.0, 66.0, 72.0))
        }
        Cine::Home | Cine::Info | Cine::Movie => Vec::new(),
    }
}

/// Where a page that was just opened starts, and where focus goes when its item is gone.
pub(super) fn start(laptop: &LaptopWindow, page: Cine, items: &[Target], from_movie: Option<&str>) -> usize {
    let key = match page {
        Cine::Show => laptop.global::<ShowPageState>().get_up_next_key().to_string(),
        Cine::Collection => from_movie.unwrap_or_default().to_owned(),
        _ => return 0,
    };
    items.iter().position(|t| t.id.strip_prefix("item:") == Some(&key)).unwrap_or(0)
}

/// The tab that's open on a page with tabs.
pub(super) fn tab(laptop: &LaptopWindow, page: Cine) -> String {
    let name = match page {
        Cine::Library if browsing(laptop) => "browse",
        Cine::Library if is_tv(laptop) => "tv",
        Cine::Library => "movies",
        Cine::Sports if competitions(laptop) => "competitions",
        Cine::Sports => "scoreboard",
        _ => return String::new(),
    };
    format!("tab:{name}")
}

/// The league or schedule that's chosen on Sports.
pub(super) fn filter(laptop: &LaptopWindow) -> String {
    let value =
        if competitions(laptop) { laptop.global::<Sports>().get_schedule() } else { laptop.global::<Scoreboard>().get_show() };
    format!("filter:{value}")
}

/// The game on the Scoreboard's title card.
fn hero_game(laptop: &LaptopWindow, sel: usize) -> Option<crate::ScoreCard> {
    let sb = laptop.global::<Scoreboard>();
    sb.get_live_cards().row_data(sel).or_else(|| sb.get_live_cards().row_data(0)).or_else(|| sb.get_upcoming_cards().row_data(0))
}

/// Everything but the list, with item `sel` on the title card.
pub(super) fn buttons(laptop: &LaptopWindow, page: Cine, sel: usize) -> Vec<Target> {
    let mut out = Vec::new();
    if super::has_back(page) {
        out.push(target("back", 96.0, 45.0, 150.0, 48.0));
    }
    match page {
        Cine::Home => {
            let mut row = Row::buttons(650.0);
            row.add("play", words::RESUME);
            row.add("page", words::EPISODES);
            out.append(&mut row.out);
            let (dash, info) = (laptop.global::<Dash>(), laptop.global::<InfoState>());
            let mut row = Row::texts(972.0, 44.0, 50.0, 20.0);
            if dash.get_weather_on() {
                row.add("weather", &format!("{} {}", dash.get_weather_temp(), dash.get_weather_condition()));
            }
            if info.get_leaf_state() != "off" && info.get_leaf_centre() != "—" {
                row.add("leaf", &format!("Leaf {} · {}", info.get_leaf_centre(), info.get_leaf_headline()));
            }
            let added = laptop.global::<HomeState>().get_just_added();
            if added.visible {
                row.x += 120.0; // "New tonight:"
                row.add("added", &added.title);
            }
            out.append(&mut row.out);
        }
        Cine::Apps => {
            let mut row = Row::buttons(550.0);
            if laptop.global::<AppsPage>().get_apps().row_count() > 0 {
                row.add("play", words::OPEN);
            }
            row.add("add", "+ Add site");
            out.append(&mut row.out);
        }
        Cine::Info => {
            if !laptop.global::<InfoState>().get_has_weather() {
                out.push(target("retry", 96.0, 510.0, 140.0, 64.0));
            }
        }
        Cine::Library => {
            if browsing(laptop) {
                let br = laptop.global::<Browse>();
                if br.get_items().row_count() > 0 {
                    out.push(target("play", 96.0, 584.0, 160.0, 64.0));
                }
                let counts = br.get_letter_counts();
                let mut x = 96.0;
                for i in 0..crate::bridge::browse::LETTERS.len() {
                    let w = if i == 0 { 44.0 } else { 28.0 };
                    // A letter without titles is grey.
                    if i == 0 || i as i32 == br.get_letter() || counts.row_data(i) != Some(0) {
                        out.push(target(format!("letter:{i}"), x, 204.0, w, 36.0));
                    }
                    x += w + 6.0;
                }
            } else if !landing_key(laptop, sel).is_empty() {
                let mut row = Row::buttons(491.0);
                row.add("play", words::RESUME);
                row.add("page", words::EPISODES);
                out.append(&mut row.out);
            }
            let mut row = Row::texts(160.0, 34.0, 34.0, 18.0);
            for (id, text) in [("tab:movies", words::MOVIES), ("tab:tv", words::TV_SERIES), ("tab:browse", words::BROWSE_ALL)] {
                row.add(id, text);
            }
            out.append(&mut row.out);
        }
        Cine::Movie => {
            let mp = laptop.global::<MoviePageState>();
            let mut row = Row::buttons(599.0);
            row.add("play", &mp.get_play_label());
            if mp.get_show_from_start() {
                row.add("restart", words::FROM_START);
            }
            if mp.get_has_trailer() {
                row.add("trailer", words::TRAILER);
            }
            // Play is where the page starts.
            row.out.append(&mut out);
            out = row.out;
            if mp.get_in_collection() {
                out.push(target("collection", 96.0, 976.0, 500.0, 24.0));
            }
        }
        Cine::Show => {
            let sp = laptop.global::<ShowPageState>();
            let mut row = Row::buttons(453.0);
            row.add("play", &format!("{} {}", words::RESUME, sp.get_up_next_label()));
            if sp.get_has_trailer() {
                row.add("trailer", words::TRAILER);
            }
            row.out.append(&mut out);
            out = row.out;
            let mut row = Row::texts(552.0, 50.0, 42.0, 34.0);
            for s in sp.get_seasons().iter() {
                row.add(format!("season:{}", s.rating_key), &s.title);
            }
            out.append(&mut row.out);
        }
        Cine::Collections => {}
        Cine::Collection => {
            let cp = laptop.global::<CollectionPageState>();
            let mut row = Row::buttons(387.0);
            if !cp.get_up_next_key().is_empty() {
                row.add("play", &cp.get_up_next_label());
            }
            row.add("order", "Release order");
            row.out.append(&mut out);
            out = row.out;
        }
        Cine::Sports => {
            let comp = competitions(laptop);
            let (url, y) = if comp {
                (laptop.global::<Sports>().get_games().row_data(sel).map(|g| g.url), 606.0)
            } else {
                (hero_game(laptop, sel).map(|g| g.game_url), 637.0)
            };
            if url.is_some_and(|u| !u.is_empty()) {
                out.push(target("play", 96.0, y, 220.0, 64.0));
            }
            let mut row = Row::texts(162.0, 36.0, 36.0, 19.0);
            row.add("tab:scoreboard", words::SCOREBOARD);
            row.add("tab:competitions", words::COMPETITIONS);
            out.append(&mut row.out);
            let mut row = Row::texts(970.0, 44.0, 30.0, 18.0);
            if comp {
                for c in laptop.global::<Sports>().get_choices().iter() {
                    row.add(format!("filter:{}", c.value), &c.label);
                }
            } else {
                for c in laptop.global::<Scoreboard>().get_choices().iter() {
                    row.add(format!("filter:{}", c.value), &c.label);
                }
            }
            out.append(&mut row.out);
        }
    }
    out
}

/// The title the landing is about: the selected poster, or its suggestion when nothing is in progress.
fn landing_key(laptop: &LaptopWindow, sel: usize) -> slint::SharedString {
    let ll = laptop.global::<LibraryLanding>();
    ll.get_shelf1().row_data(sel).map_or_else(|| ll.get_focus().rating_key, |t| t.rating_key)
}

/// A movie's or a show's page.
fn open_page(laptop: &LaptopWindow, item: MediaItem) {
    let lib = laptop.global::<Library>();
    if item.kind == MediaKind::Movie { lib.invoke_open_movie(item.id.into()) } else { lib.invoke_open_show(item.id.into()) }
}

/// OK or a click on `id`.
pub(super) fn activate(laptop: &LaptopWindow, page: Cine, id: &str) {
    let sel = laptop.global::<CinematicState>().get_sel().max(0) as usize;
    if id.starts_with("item:") {
        return open_item(laptop, page, super::index_of(id).unwrap_or(sel));
    }
    let (tv, lib) = (laptop.global::<TvUi>(), laptop.global::<Library>());
    match (page, id.split_once(':').unwrap_or((id, ""))) {
        (_, ("back", _)) => tv.invoke_back_clicked(),

        (Cine::Home, ("play", _)) => {
            let hs = laptop.global::<HomeState>();
            let playing = hs.get_whats_on();
            if playing.has_item && !playing.is_app {
                hs.invoke_activate_hero();
            } else if let Some(next) = hs.get_up_next().row_data(0) {
                hs.invoke_activate_up_next(next.key);
            } else if hs.get_just_added().visible {
                hs.invoke_activate_just_added();
            } else {
                hs.invoke_activate_hero();
            }
        }
        (Cine::Home, ("page", _)) => {
            let hs = laptop.global::<HomeState>();
            let playing = hs.get_whats_on();
            let item = if playing.has_item && !playing.is_app {
                bridge::hero_item()
            } else if let Some(next) = hs.get_up_next().row_data(0) {
                bridge::up_next_item_by_key(&next.key)
            } else {
                bridge::just_added_item()
            };
            match item {
                Some(item) => open_page(laptop, item),
                None => tv.invoke_tab_clicked(crate::shell_tv::Tab::Library as i32),
            }
        }
        (Cine::Home, ("weather" | "leaf", _)) => tv.invoke_tab_clicked(crate::shell_tv::Tab::Information as i32),
        (Cine::Home, ("added", _)) => laptop.global::<HomeState>().invoke_activate_just_added(),

        (Cine::Apps, ("play", _)) => open_item(laptop, page, sel),
        (Cine::Apps, ("add", _)) => laptop.global::<SiteEditor>().invoke_add(),

        (Cine::Info, ("retry", _)) => laptop.global::<InfoState>().invoke_check_weather(),

        (Cine::Library, ("tab", "browse")) => {
            if !lib.get_browse_all() {
                lib.invoke_set_browse_all(true);
            }
        }
        (Cine::Library, ("tab", kind @ ("movies" | "tv"))) => {
            lib.invoke_set_browse_all(false);
            lib.invoke_set_media_tab(kind.into());
        }
        (Cine::Library, ("letter", n)) => laptop.global::<Browse>().invoke_set_letter(n.parse().unwrap_or(0)),
        (Cine::Library, ("play" | "page", _)) if browsing(laptop) => open_item(laptop, page, sel),
        (Cine::Library, ("play", _)) => lib.invoke_play_key(landing_key(laptop, sel), true),
        (Cine::Library, ("page", _)) => {
            let key = landing_key(laptop, sel);
            if is_tv(laptop) { lib.invoke_open_show(key) } else { lib.invoke_open_movie(key) }
        }

        (Cine::Movie, ("play", _)) => laptop.global::<MoviePageState>().invoke_play(),
        (Cine::Movie, ("restart", _)) => laptop.global::<MoviePageState>().invoke_play_from_start(),
        (Cine::Movie, ("trailer", _)) => laptop.global::<MoviePageState>().invoke_play_trailer(),
        (Cine::Movie, ("collection", _)) => laptop.global::<MoviePageState>().invoke_open_collection(),

        (Cine::Show, ("play", _)) => {
            let sp = laptop.global::<ShowPageState>();
            match sp.get_up_next_key() {
                key if key.is_empty() => sp.invoke_play_first(),
                // An extra on screen doesn't make the next episode one.
                key => lib.invoke_play_key(key, true),
            }
        }
        (Cine::Show, ("trailer", _)) => laptop.global::<ShowPageState>().invoke_play_trailer(),
        (Cine::Show, ("season", key)) => {
            let sp = laptop.global::<ShowPageState>();
            if sp.get_selected_season() != key {
                sp.invoke_select_season(key.into());
            }
        }

        (Cine::Collection, ("play", _)) => {
            let cp = laptop.global::<CollectionPageState>();
            cp.invoke_play_item(cp.get_up_next_key(), true);
        }
        (Cine::Collection, ("order", _)) => {
            let cp = laptop.global::<CollectionPageState>();
            cp.invoke_set_order(if cp.get_order() == "release" { "alpha" } else { "release" }.into());
        }

        (Cine::Sports, ("play", _)) => open_item(laptop, page, sel),
        (Cine::Sports, ("tab", name)) => {
            tv.set_sports_tab(name.into());
            // `sync` loads what was never loaded; this tries again after an error.
            let (sp, sb) = (laptop.global::<Sports>(), laptop.global::<Scoreboard>());
            if name == "competitions" && !sp.get_error().is_empty() && !sp.get_loading() {
                sp.invoke_load(sp.get_schedule(), 0);
            } else if name == "scoreboard" && !sb.get_error().is_empty() && !sb.get_loading() {
                sb.invoke_load(sb.get_day(), sb.get_show(), sb.get_final_only());
            }
        }
        (Cine::Sports, ("filter", value)) => {
            if competitions(laptop) {
                laptop.global::<Sports>().invoke_load(value.into(), 0);
            } else {
                laptop.global::<Scoreboard>().invoke_set_filter(value.into());
            }
        }

        _ if cfg!(test) => panic!("no action for {id} on {page:?}"),
        _ => tracing::warn!(%id, ?page, "nothing to do for this button"),
    }
}

/// OK or a click on item `i` of the list.
fn open_item(laptop: &LaptopWindow, page: Cine, i: usize) {
    let lib = laptop.global::<Library>();
    match page {
        Cine::Apps => {
            if let Some(app) = laptop.global::<AppsPage>().get_apps().row_data(i) {
                laptop.global::<HomeState>().invoke_launch_app(app.id);
            }
        }
        Cine::Library if browsing(laptop) => {
            let br = laptop.global::<Browse>();
            if let Some(item) = br.get_items().row_data(i) {
                br.invoke_activate(item.key);
            }
        }
        Cine::Library => {
            let key = landing_key(laptop, i);
            if is_tv(laptop) { lib.invoke_open_show(key) } else { lib.invoke_open_movie(key) }
        }
        Cine::Show => {
            let sp = laptop.global::<ShowPageState>();
            if let Some(ep) = sp.get_episodes().row_data(i) {
                sp.invoke_play_episode(ep.rating_key, true);
            }
        }
        Cine::Collections => {
            if let Some(c) = lib.get_collections().row_data(i) {
                lib.invoke_open_collection(c.rating_key);
            }
        }
        Cine::Collection => {
            let cp = laptop.global::<CollectionPageState>();
            if let Some(m) = cp.get_items().row_data(i) {
                cp.invoke_play_item(m.rating_key, true);
            }
        }
        Cine::Sports if competitions(laptop) => {
            let sp = laptop.global::<Sports>();
            if let Some(g) = sp.get_games().row_data(i).filter(|g| !g.url.is_empty()) {
                sp.invoke_open_url(g.matchup, g.url);
            }
        }
        Cine::Sports => {
            if let Some(g) = hero_game(laptop, i).filter(|g| !g.game_url.is_empty()) {
                laptop.global::<Scoreboard>().invoke_open_url(g.league, g.game_url);
            }
        }
        Cine::Home | Cine::Info | Cine::Movie => {}
    }
}
