//! Library, Browse, and the movie, show and collection pages.

use slint::ComponentHandle;
use tvdash_core::Command;

use crate::{
    bridge, dashboards, Browse, CollectionPageState, LaptopWindow, Library, MoviePageState, Nav, ShowPageState, Watch,
};

pub(super) fn wire_library(laptop: &LaptopWindow, send: impl Fn(Command) + Clone + 'static) {
    let lib = laptop.global::<Library>();

    let (weak, s) = (laptop.as_weak(), send.clone());
    lib.on_set_filter(move |f| {
        if let Some(l) = weak.upgrade() {
            bridge::set_filter(&l, &f);
            let missing = bridge::missing_browse_posters();
            if !missing.is_empty() {
                s(Command::FetchPosters(missing));
            }
        }
    });

    let reload_shelves = |l: &LaptopWindow, s: &dyn Fn(Command)| {
        let lib = l.global::<Library>();
        let is_tv = lib.get_media_tab() != "movies";
        let sort = tvdash_core::models::LibrarySort::parse(&lib.get_sort());
        let popular_days = lib.get_popular_days().max(7) as u32;
        let limit = bridge::library::begin_shelf_load(l);
        s(Command::LoadLibraryShelves { is_tv, sort, popular_days, limit });
    };

    let (weak, s) = (laptop.as_weak(), send.clone());
    lib.on_set_media_tab(move |tab| {
        if let Some(l) = weak.upgrade() {
            bridge::clear_browse_visit();
            bridge::set_media_tab(&l, &tab);
            reload_shelves(&l, &s);
            if l.global::<Library>().get_browse_all()
                && let Some(cmd) = bridge::request_browse(&l)
            {
                s(cmd);
            }
            let missing = bridge::missing_browse_posters();
            if !missing.is_empty() {
                s(Command::FetchPosters(missing));
            }
        }
    });

    let (weak, s) = (laptop.as_weak(), send.clone());
    lib.on_set_sort(move |sort| {
        if let Some(l) = weak.upgrade() {
            l.global::<Library>().set_sort(sort);
            reload_shelves(&l, &s);
            if l.global::<Library>().get_browse_all()
                && let Some(cmd) = bridge::request_browse(&l)
            {
                s(cmd);
            }
        }
    });

    let (weak, s) = (laptop.as_weak(), send.clone());
    lib.on_set_popular_days(move |days| {
        if let Some(l) = weak.upgrade() {
            l.global::<Library>().set_popular_days(days);
            reload_shelves(&l, &s);
        }
    });

    let (weak, s) = (laptop.as_weak(), send.clone());
    lib.on_set_browse_all(move |open| {
        if let Some(l) = weak.upgrade() {
            l.global::<Library>().set_browse_all(open);
            if open {
                if let Some(cmd) = bridge::request_browse(&l) {
                    s(cmd);
                }
            } else {
                bridge::clear_browse_visit();
            }
        }
    });

    let (weak, s) = (laptop.as_weak(), send.clone());
    lib.on_set_browse_letter(move |letter| {
        if let Some(l) = weak.upgrade() {
            bridge::set_browse_letter(&l, &letter);
            if let Some(cmd) = bridge::request_browse(&l) {
                s(cmd);
            }
            let missing = bridge::missing_browse_posters();
            if !missing.is_empty() {
                s(Command::FetchPosters(missing));
            }
        }
    });

    let (weak, s) = (laptop.as_weak(), send.clone());
    lib.on_open_show(move |key| {
        if let Some(l) = weak.upgrade() {
            let sp = l.global::<ShowPageState>();
            sp.set_loading(true);
            sp.set_episodes(slint::ModelRc::default());
            sp.set_selected_season("".into());
            crate::tv_nav::push_show(&l);
        }
        s(Command::OpenShow(key.to_string()));
    });

    let (weak, s) = (laptop.as_weak(), send.clone());
    lib.on_open_movie(move |key| {
        if let Some(l) = weak.upgrade() {
            bridge::movie::reset_loading(&l, &key);
            crate::tv_nav::push_movie(&l);
        }
        s(Command::OpenMovie(key.to_string()));
    });

    let (weak, s) = (laptop.as_weak(), send.clone());
    lib.on_open_collection(move |key| {
        bridge::float_collections::asked(&key);
        if let Some(l) = weak.upgrade() {
            l.global::<CollectionPageState>().set_loading(true);
            crate::tv_nav::push_collection(&l);
        }
        s(Command::OpenCollection(key.to_string()));
    });

    // A details panel: load the focused collection without opening its page.
    let (weak, s) = (laptop.as_weak(), send.clone());
    lib.on_preview_collection(move |key| {
        bridge::float_collections::asked(&key);
        if let Some(l) = weak.upgrade() {
            l.global::<CollectionPageState>().set_loading(true);
        }
        s(Command::OpenCollection(key.to_string()));
    });

    let s = send.clone();
    lib.on_play_key(move |key, resume| {
        s(Command::PlayRatingKey { rating_key: key.to_string(), resume });
    });

    // ── Orbit · Library › Browse all ─────────────────────────────────────────
    let br = laptop.global::<Browse>();
    let (weak, s) = (laptop.as_weak(), send.clone());
    br.on_preview(move |idx| {
        if let Some(l) = weak.upgrade()
            && let Some(item) = bridge::browse::preview(&l, idx as usize)
        {
            s(Command::PrefetchBackdrop(item));
        }
    });
    let (weak, s) = (laptop.as_weak(), send.clone());
    br.on_set_library(move |tab| {
        if let Some(l) = weak.upgrade() {
            l.global::<Library>().invoke_set_media_tab(tab);
            let missing = bridge::browse::missing_posters();
            if !missing.is_empty() {
                s(Command::FetchPosters(missing));
            }
        }
    });

    thread_local! {
        static BROWSE_LETTER_TIMER: std::cell::RefCell<Option<slint::Timer>> = const { std::cell::RefCell::new(None) };
    }
    let (weak, s) = (laptop.as_weak(), send.clone());
    br.on_set_letter(move |idx| {
        let Some(l) = weak.upgrade() else { return };
        bridge::browse::set_letter_immediate(&l, idx.max(0) as usize);
        let weak2 = l.as_weak();
        let s2 = s.clone();
        BROWSE_LETTER_TIMER.with_borrow_mut(|slot| {
            let timer = slot.get_or_insert_with(slint::Timer::default);
            timer.start(
                slint::TimerMode::SingleShot,
                std::time::Duration::from_millis(300),
                move || {
                    if let Some(l) = weak2.upgrade() {
                        if let Some(cmd) = bridge::request_browse(&l) {
                            s2(cmd);
                        } else {
                            // A cache hit rebuilt Browse but has no incoming event
                            // to refresh the dashboard.
                            crate::tv_nav::sync(&l);
                        }
                        let missing = bridge::browse::missing_posters();
                        if !missing.is_empty() {
                            s2(Command::FetchPosters(missing));
                        }
                    }
                },
            );
        });
    });

    let (weak, s) = (laptop.as_weak(), send.clone());
    br.on_cycle_sort(move || {
        if let Some(l) = weak.upgrade() {
            let (is_tv, sort) = bridge::browse::cycle_sort(&l);
            s(Command::SetBrowseSort { is_tv, sort });
            if l.global::<Browse>().get_letter() > 0
                && let Some(cmd) = bridge::request_browse(&l)
            {
                s(cmd);
            }
            let missing = bridge::browse::missing_posters();
            if !missing.is_empty() {
                s(Command::FetchPosters(missing));
            }
        }
    });

    let (weak, s) = (laptop.as_weak(), send.clone());
    br.on_pick_genre(move || {
        if let Some(l) = weak.upgrade() {
            bridge::browse::pick_genre(&l);
            if let Some(cmd) = bridge::request_browse(&l) {
                s(cmd);
            }
            let missing = bridge::browse::missing_posters();
            if !missing.is_empty() {
                s(Command::FetchPosters(missing));
            }
        }
    });

    let weak = laptop.as_weak();
    br.on_activate(move |key: slint::SharedString| {
        if let Some(l) = weak.upgrade() {
            let lib = l.global::<Library>();
            if bridge::browse::item_is_movie(&key).unwrap_or(false) {
                lib.invoke_open_movie(key);
            } else {
                lib.invoke_open_show(key);
            }
        }
    });

    let sp = laptop.global::<ShowPageState>();
    let (weak, s) = (laptop.as_weak(), send.clone());
    sp.on_select_season(move |key| {
        if let Some(l) = weak.upgrade() {
            let sp = l.global::<ShowPageState>();
            if sp.get_selected_season() != key {
                sp.set_episodes(slint::ModelRc::default());
            }
            sp.set_selected_season(key.clone());
            crate::bridge::on_season_selected(&l, key.as_str());
        }
        if key != "extras" {
            s(Command::LoadSeasonEpisodes(key.to_string()));
        }
    });
    let (weak, s) = (laptop.as_weak(), send.clone());
    sp.on_play_episode(move |key, resume| {
        let is_extras = weak
            .upgrade()
            .is_some_and(|l| l.global::<ShowPageState>().get_selected_season() == "extras");
        if is_extras {
            s(Command::PlayExtra(key.to_string()));
        } else {
            s(Command::PlayRatingKey { rating_key: key.to_string(), resume });
            if let Some(l) = weak.upgrade() {
                l.global::<ShowPageState>().set_open(false);
                l.global::<Nav>().set_page("home".into());
            }
        }
    });
    let s_tr = send.clone();
    sp.on_play_trailer(move || {
        if let Some(key) = bridge::library::first_trailer_key() {
            s_tr(Command::PlayExtra(key));
        }
    });
    let (weak, s) = (laptop.as_weak(), send.clone());
    sp.on_play_from_start(move || {
        if let Some(l) = weak.upgrade() {
            let key = l.global::<ShowPageState>().get_up_next_key().to_string();
            if !key.is_empty() {
                s(Command::PlayRatingKey { rating_key: key, resume: false });
            }
            l.global::<ShowPageState>().set_open(false);
            l.global::<Nav>().set_page("home".into());
        }
    });
    let (weak, s) = (laptop.as_weak(), send.clone());
    sp.on_play_first(move || {
        if let Some(l) = weak.upgrade() {
            let key = l.global::<ShowPageState>().get_rating_key().to_string();
            if !key.is_empty() {
                s(Command::PlayFirstEpisode(key));
            }
        }
    });
    let weak = laptop.as_weak();
    sp.on_close(move || {
        if let Some(l) = weak.upgrade() {
            let sp = l.global::<ShowPageState>();
            sp.set_open(false);
            sp.set_episodes(slint::ModelRc::default());
        }
    });

    let cp = laptop.global::<CollectionPageState>();
    let weak = laptop.as_weak();
    cp.on_set_order(move |order| {
        if let Some(l) = weak.upgrade() {
            l.global::<CollectionPageState>().set_order(order);
            bridge::reorder_collection(&l);
        }
    });
    let weak = laptop.as_weak();
    cp.on_set_hide_watched(move |hide| {
        if let Some(l) = weak.upgrade() {
            l.global::<CollectionPageState>().set_hide_watched(hide);
            bridge::reorder_collection(&l);
        }
    });
    let (weak, s) = (laptop.as_weak(), send.clone());
    cp.on_play_item(move |key, resume| {
        if let Some(l) = weak.upgrade() {
            if l.global::<crate::TvUi>().get_layout_tv() {
                l.global::<Library>().invoke_open_movie(key);
                return;
            }
            l.global::<CollectionPageState>().set_open(false);
            l.global::<Nav>().set_page("home".into());
        }
        s(Command::PlayRatingKey { rating_key: key.to_string(), resume });
    });
    let weak = laptop.as_weak();
    cp.on_close(move || {
        if let Some(l) = weak.upgrade() {
            l.global::<CollectionPageState>().set_open(false);
        }
    });

    let mp = laptop.global::<MoviePageState>();
    let s = send.clone();
    mp.on_play(move || {
        if let Some(item) = bridge::movie::current_item() {
            s(Command::Play(item));
        }
    });
    let s = send.clone();
    mp.on_play_from_start(move || {
        if let Some(mut item) = bridge::movie::current_item() {
            item.resume_ms = None;
            s(Command::Play(item));
        }
    });
    let s = send.clone();
    mp.on_play_trailer(move || {
        if let Some(key) = bridge::movie::first_trailer_key() {
            s(Command::PlayExtra(key));
        }
    });
    let s = send.clone();
    mp.on_play_extra(move |key| {
        s(Command::PlayExtra(key.to_string()));
    });
    let (weak, s) = (laptop.as_weak(), send.clone());
    mp.on_open_collection(move || {
        if let Some((col_key, movie_key)) = bridge::movie::collection_target() {
            bridge::float_collections::asked(&col_key);
            if let Some(l) = weak.upgrade() {
                l.global::<CollectionPageState>().set_loading(true);
                crate::tv_nav::open_collection_from_movie(&l, movie_key);
            }
            s(Command::OpenCollection(col_key));
        }
    });
    let (weak, s) = (laptop.as_weak(), send.clone());
    mp.on_search_person(move |name| {
        let q = name.trim().to_string();
        if q.is_empty() {
            return;
        }
        if let Some(l) = weak.upgrade() {
            // Nowhere to show the results.
            if !dashboards::current(&l).info().search {
                return;
            }
            let w = l.global::<Watch>();
            w.set_query(q.as_str().into());
            w.invoke_edited(q.as_str().into());
            crate::tv_nav::push_search_results(&l);
        }
        s(Command::WhereToWatch(q));
    });
    let weak = laptop.as_weak();
    mp.on_set_tab(move |tab| {
        if let Some(l) = weak.upgrade() {
            l.global::<MoviePageState>().set_tab(tab);
            crate::tv_nav::sync(&l);
        }
    });
    let s = send.clone();
    mp.on_toggle_watched(move || {
        if let Some((rating_key, watched)) = bridge::movie::toggle_watched_args() {
            s(Command::SetMovieWatched { rating_key, watched });
        }
    });

    let (weak, s) = (laptop.as_weak(), send.clone());
    lib.on_search(move |q| {
        if let Some(l) = weak.upgrade()
            && bridge::start_search(&l, &q)
        {
            s(Command::Search(q.trim().to_owned()));
        }
    });

    let weak = laptop.as_weak();
    lib.on_clear_search(move || {
        if let Some(l) = weak.upgrade() {
            bridge::clear_search(&l);
        }
    });

    let weak = laptop.as_weak();
    lib.on_select(move |section, i| {
        if let Some(l) = weak.upgrade() {
            bridge::select(&l, &section, i as usize);
            let lib = l.global::<Library>();
            let show_key = lib.get_detail().show_key;
            if !show_key.is_empty() {
                lib.invoke_close_detail();
                lib.invoke_open_show(show_key);
            } else if let Some(item) = bridge::selected()
                && item.kind == tvdash_core::models::MediaKind::Movie
                && item.source == tvdash_core::models::SourceKind::Plex
            {
                lib.invoke_close_detail();
                lib.invoke_open_movie(item.id.into());
            }
        }
    });

    let weak = laptop.as_weak();
    lib.on_play_detail(move |from_start| {
        let Some(mut item) = bridge::selected() else { return };
        if from_start {
            item.resume_ms = None;
        }
        send(Command::Play(item));
        // Back to the dashboard, where the transport buttons are.
        if let Some(l) = weak.upgrade() {
            bridge::close_detail(&l);
            l.global::<Nav>().set_page("home".into());
        }
    });

    let weak = laptop.as_weak();
    lib.on_close_detail(move || {
        if let Some(l) = weak.upgrade() {
            bridge::close_detail(&l);
        }
    });
}
