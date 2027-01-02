//! UI callbacks → `Command`s (or UI-only navigation). Runs on the UI thread.

mod accounts;
mod library;
mod sleep;
mod watch;
#[cfg(test)]
mod tests;

use slint::ComponentHandle;
use tokio::sync::mpsc::UnboundedSender;
use tracing::{error, warn};
use tvdash_core::Command;
use tvdash_core::models::SourceKind;

use crate::{bridge, dashboards, Dash, Display, LaptopWindow, Library, Scoreboard, Sports, SportsSettings};

use accounts::*;
use library::*;
use sleep::*;
pub use watch::*;

fn parse_source(s: &str) -> Option<SourceKind> {
    match s {
        "plex" => Some(SourceKind::Plex),
        _ => None,
    }
}

/// How long Quit waits for the controller to stop playback and close the browser
/// (Brave gets up to 5 s after SIGTERM) before ending the event loop anyway.
const QUIT_FALLBACK: std::time::Duration = std::time::Duration::from_secs(8);

/// Quit even if the controller never answers [`Command::Quit`] (e.g. it panicked).
pub fn quit_fallback() {
    slint::Timer::single_shot(QUIT_FALLBACK, || {
        tracing::warn!("controller didn't finish quitting in time; exiting anyway");
        let _ = slint::quit_event_loop();
    });
}

/// Window close / Settings › Quit: clean up through the controller, then exit.
pub fn request_quit(cmd_tx: &UnboundedSender<Command>) {
    if cmd_tx.send(Command::Quit).is_err() {
        let _ = slint::quit_event_loop(); // controller already gone
        return;
    }
    quit_fallback();
}

pub fn wire(laptop: &LaptopWindow, cmd_tx: UnboundedSender<Command>) {
    bridge::weather_alerts::set_cmd_tx(cmd_tx.clone());
    crate::saver::set_cmd_tx(cmd_tx.clone());
    for dashboard in dashboards::ALL {
        dashboard.wire(laptop);
    }
    crate::settings::wire(laptop);
    let send = move |cmd: Command| {
        if cmd_tx.send(cmd).is_err() {
            error!("command handler stopped");
        }
    };
    {
        let s = send.clone();
        laptop.global::<Scoreboard>().on_load_summary(move |day| {
            s(Command::LoadScoreSummary { day: day.into() });
        });
    }
    wire_dash(laptop, send.clone());
    wire_site_editor(laptop, send.clone());
    wire_sleep(laptop, send.clone());
    wire_sports_settings(laptop, send.clone());
    wire_ticker(laptop, send.clone());
    wire_weather_alert(laptop);
    wire_intro(laptop, send.clone());

    let home_state = laptop.global::<crate::HomeState>();
    let s = send.clone();
    home_state.on_launch_app(move |id| {
        if let Some(idx) = bridge::site_index_by_id(&id) {
            s(Command::OpenSite(idx));
        }
    });
    let weak = laptop.as_weak();
    home_state.on_open_apps_page(move || {
        if let Some(l) = weak.upgrade() {
            crate::tv_nav::go_apps(&l);
        }
    });
    let (weak, s) = (laptop.as_weak(), send.clone());
    home_state.on_activate_hero(move || match bridge::hero_action() {
        bridge::HeroAction::FocusPlayer => {
            if let Some(l) = weak.upgrade() {
                let tv = l.global::<crate::TvUi>();
                tv.set_video_full(true);
                tv.set_hud_open(true);
            }
        }
        bridge::HeroAction::OpenSite(idx) => s(Command::OpenSite(idx)),
        bridge::HeroAction::Play(item) => s(Command::Play(item)),
        bridge::HeroAction::OpenSearch => {
            if let Some(l) = weak.upgrade() {
                if dashboards::current(&l).info().search {
                    crate::tv_nav::go_search(&l);
                } else {
                    crate::tv_nav::switch_tab(&l, crate::shell_tv::Tab::Library);
                    l.global::<Library>().invoke_set_browse_all(true);
                }
            }
        }
    });
    let s = send.clone();
    home_state.on_activate_up_next(move |key| {
        if let Some(item) = bridge::up_next_item_by_key(&key) {
            s(Command::Play(item));
        }
    });
    let s = send.clone();
    laptop.global::<crate::FloatState>().on_resume(move |key| {
        if let Some(item) = bridge::continue_item_by_key(&key) {
            s(Command::Play(item));
        }
    });
    let s = send.clone();
    home_state.on_activate_just_added(move || {
        if let Some(item) = bridge::just_added_item() {
            s(Command::Play(item));
        }
    });

    let sports = laptop.global::<Sports>();
    let (weak, s) = (laptop.as_weak(), send.clone());
    sports.on_load(move |schedule, page| {
        if let Some(l) = weak.upgrade() {
            let sp = l.global::<Sports>();
            sp.set_loading(true);
            sp.set_error("".into());
        }
        s(Command::LoadSportsEvents {
            schedule: schedule.to_string(),
            page: page.max(0) as u32,
        });
    });

    let s = send.clone();
    sports.on_open_url(move |label, url| {
        s(Command::OpenUrl { label: label.to_string(), url: url.to_string() });
    });

    let scoreboard = laptop.global::<Scoreboard>();
    let (weak, s) = (laptop.as_weak(), send.clone());
    scoreboard.on_load(move |day, show, final_only| {
        if let Some(l) = weak.upgrade() {
            let sb = l.global::<Scoreboard>();
            sb.set_loading(true);
            sb.set_error("".into());
        }
        s(Command::LoadScoreboard {
            day: day.to_string(),
            show: show.to_string(),
            final_only,
        });
    });

    let weak = laptop.as_weak();
    scoreboard.on_prev_day_clicked(move || {
        if let Some(l) = weak.upgrade() {
            let sb = l.global::<Scoreboard>();
            let prev = sb.get_prev_day();
            if !prev.is_empty() {
                sb.invoke_load(prev, sb.get_show(), false);
            }
        }
    });

    let weak = laptop.as_weak();
    scoreboard.on_next_day_clicked(move || {
        if let Some(l) = weak.upgrade() {
            let sb = l.global::<Scoreboard>();
            let next = sb.get_next_day();
            if !next.is_empty() {
                sb.invoke_load(next, sb.get_show(), false);
            }
        }
    });

    let weak = laptop.as_weak();
    scoreboard.on_today_clicked(move || {
        if let Some(l) = weak.upgrade() {
            let sb = l.global::<Scoreboard>();
            sb.invoke_load("".into(), sb.get_show(), false);
        }
    });

    let weak = laptop.as_weak();
    scoreboard.on_set_filter(move |show| {
        if let Some(l) = weak.upgrade() {
            let sb = l.global::<Scoreboard>();
            sb.invoke_load(sb.get_day(), show, false);
        }
    });

    let weak = laptop.as_weak();
    scoreboard.on_refresh(move || {
        if let Some(l) = weak.upgrade() {
            let sb = l.global::<Scoreboard>();
            sb.invoke_load(sb.get_day(), sb.get_show(), false);
        }
    });

    let s = send.clone();
    scoreboard.on_open_url(move |label, url| {
        s(Command::OpenUrl { label: label.to_string(), url: url.to_string() });
    });
    wire_watch(laptop, send.clone());
    wire_library(laptop, send.clone());
    wire_accounts(laptop, send.clone());
    wire_server(laptop, send.clone());
    wire_artwork(laptop, send.clone());
    wire_setup(laptop, send);
}

fn wire_dash(laptop: &LaptopWindow, send: impl Fn(Command) + Clone + 'static) {
    let dash = laptop.global::<Dash>();

    let (weak, s) = (laptop.as_weak(), send.clone());
    dash.on_open_site(move |i| {
        if let Some(l) = weak.upgrade() {
            bridge::set_last_played_site(&l, i as usize);
        }
        s(Command::OpenSite(i as usize));
    });

    let s = send.clone();
    dash.on_play_item(move |i| match bridge::row(i as usize) {
        Some(item) => s(Command::Play(item)),
        None => warn!(index = i, "play: no such card"),
    });

    let s = send.clone();
    dash.on_play_item_from_start(move |i| match bridge::row(i as usize) {
        Some(mut item) => {
            item.resume_ms = None;
            s(Command::Play(item));
        }
        None => warn!(index = i, "play from start: no such card"),
    });

    let s = send.clone();
    dash.on_play_up_next(move || {
        if let Some(item) = bridge::up_next() {
            s(Command::Play(item));
        }
    });

    let (weak, s) = (laptop.as_weak(), send.clone());
    dash.on_play_next_ep(move || {
        let mut credits = false;
        if let Some(l) = weak.upgrade() {
            let d = l.global::<Dash>();
            credits = d.get_next_ep_mode() == "credits";
            d.set_next_ep_open(false);
        }
        if credits {
            let _ = bridge::take_next_ep();
            s(Command::PlayNextNow);
        } else if let Some(item) = bridge::take_next_ep() {
            s(Command::Play(item));
        }
    });

    let (weak, s) = (laptop.as_weak(), send.clone());
    dash.on_dismiss_next_ep(move || {
        let mut credits = false;
        if let Some(l) = weak.upgrade() {
            let d = l.global::<Dash>();
            credits = d.get_next_ep_mode() == "credits";
            d.set_next_ep_open(false);
        }
        bridge::clear_next_ep();
        if credits {
            s(Command::WatchCredits);
        }
    });

    let weak = laptop.as_weak();
    dash.on_set_cw_filter(move |filter| {
        if let Some(l) = weak.upgrade() {
            bridge::set_cw_filter(&l, filter.to_string());
        }
    });

    let weak = laptop.as_weak();
    dash.on_open_screensaver(move || {
        if let Some(l) = weak.upgrade() {
            let d = l.global::<Dash>();
            d.set_search_open(false);
            d.set_screensaver_open(true);
            l.global::<crate::TvUi>().set_ambient(true);
            crate::bridge::start_ambient(&l);
        }
    });

    let weak = laptop.as_weak();
    dash.on_close_screensaver(move || {
        if let Some(l) = weak.upgrade() {
            l.global::<Dash>().set_screensaver_open(false);
            l.global::<crate::TvUi>().set_ambient(false);
        }
    });

    let s = send.clone();
    dash.on_prompt_action(move |source, action| match (parse_source(&source), action.as_str()) {
        (Some(kind), "sign-in") => s(Command::SignIn(kind)),
        (Some(_), "retry") => s(Command::Refresh),
        _ => warn!(%source, %action, "unknown prompt action"),
    });

    let s = send.clone();
    dash.on_cancel_sign_in(move |source| {
        if let Some(kind) = parse_source(&source) {
            s(Command::CancelSignIn(kind));
        }
    });

    let s = send.clone();
    laptop.global::<crate::TvUi>().on_overlay(move || s(Command::Overlay));
    let (weak, s) = (laptop.as_weak(), send.clone());
    let ll = laptop.global::<crate::LibraryLanding>();
    ll.on_focus_changed(move |idx| {
        if let Some(l) = weak.upgrade() {
            let s2 = s.clone();
            bridge::on_library_focus_changed(&l, idx, move |item| s2(Command::PrefetchBackdrop(item)));
        }
    });

    let weak = laptop.as_weak();
    ll.on_rail_selected(move |idx| {
        if let Some(l) = weak.upgrade()
            && idx >= 0
        {
            bridge::library::select_rail_shelf(&l, idx as usize);
        }
    });

    let weak = laptop.as_weak();
    ll.on_grid_activated(move |idx| {
        if let Some(l) = weak.upgrade()
            && idx >= 0
        {
            bridge::library::activate_orbit_grid(&l, idx as usize);
        }
    });

    let (weak, s) = (laptop.as_weak(), send.clone());
    ll.on_select_watching_now(move |idx| {
        if let Some(item) = bridge::watching_now_item(idx as usize) {
            if item.kind == tvdash_core::models::MediaKind::Movie {
                if let Some(l) = weak.upgrade() {
                    l.global::<Library>().invoke_open_movie(item.id.into());
                } else {
                    s(Command::Play(item));
                }
            } else if let Some(l) = weak.upgrade() {
                l.global::<Library>().invoke_open_show(item.id.into());
            }
        }
    });

    let s = send.clone();
    laptop.global::<crate::TvUi>().on_clear_recent(move || s(Command::ClearRecentServices));

    let s = send.clone();
    laptop.global::<crate::TvUi>().on_play_last_played(move || match bridge::last_played() {
        Some(bridge::LastPlayed::Media(item)) => s(Command::Play(item)),
        Some(bridge::LastPlayed::Site(idx)) => s(Command::OpenSite(idx)),
        None => {}
    });

    let (weak, s) = (laptop.as_weak(), send.clone());
    dash.on_transport(move |action| {
        let paused = weak.upgrade().is_some_and(|l| l.global::<Dash>().get_tv().paused);
        let cmd = match action.as_str() {
            "back" => Command::Seek(-10),
            "forward" => Command::Seek(30),
            "restart" => Command::SeekTo(0),
            "pause" => Command::Pause,
            "resume" => Command::Resume,
            "play-pause" if paused => Command::Resume,
            "play-pause" => Command::Pause,
            "stop" => Command::Stop,
            "audio" => Command::CycleAudio,
            "sub" => Command::CycleSub,
            "vol-down" => Command::VolumeDelta(-5),
            "vol-up" => Command::VolumeDelta(5),
            "prev-ep" => Command::PreviousEpisode,
            "next-ep" => Command::NextEpisode,
            other => {
                warn!(action = other, "unknown transport action");
                return;
            }
        };
        s(cmd);
    });
    let s = send.clone();
    dash.on_select_audio(move |id| s(Command::SetAudioTrack(id as i64)));
    let s = send.clone();
    dash.on_select_sub(move |id| s(Command::SetSubTrack(id as i64)));
    let s = send.clone();
    dash.on_seek_fraction(move |frac| {
        if let Some(dur) = bridge::player_duration_secs() {
            let secs = (frac.clamp(0.0, 1.0) as f64 * dur as f64).round() as u64;
            s(Command::SeekTo(secs));
        }
    });

    let (weak, s) = (laptop.as_weak(), send.clone());
    laptop.global::<crate::Display>().on_changed(move || {
        let Some(l) = weak.upgrade() else { return };
        let d = l.global::<crate::Display>();
        use tvdash_core::config::{ClockFormat, Units};
        let units = if d.get_celsius() { Units::Celsius } else { Units::Fahrenheit };
        let clock = if d.get_h12() { ClockFormat::H12 } else { ClockFormat::H24 };
        bridge::set_display(&l, units, clock, d.get_seconds());
        s(Command::SetDisplay { units, clock, seconds: d.get_seconds() });
    });

    let (weak, s) = (laptop.as_weak(), send.clone());
    laptop.global::<crate::Display>().on_find_place(move |q| {
        let Some(l) = weak.upgrade() else { return };
        let d = l.global::<crate::Display>();
        if q.trim().is_empty() {
            return;
        }
        d.set_place_query(q.clone());
        d.set_place_searching(true);
        d.set_place_message("".into());
        s(Command::FindPlace(q.trim().to_owned()));
    });

    let weak = laptop.as_weak();
    laptop.global::<crate::Display>().on_set_layout(move |tv| {
        // Two screens is switched off (tvdash_core::layout): only a switch to TV only does anything.
        if tv && let Some(l) = weak.upgrade() {
            crate::displays::switch_layout(&l, tvdash_core::config::Layout::Tv);
        }
    });

    let (weak, s) = (laptop.as_weak(), send.clone());
    laptop.global::<crate::Display>().on_set_layout_setting(move |value| {
        let Some(setting) = tvdash_core::LayoutSetting::parse(&value) else {
            return;
        };
        if let Some(l) = weak.upgrade() {
            l.global::<crate::Display>().set_layout_setting(setting.as_str().into());
            crate::displays::apply_layout_setting(&l, setting);
        }
        s(Command::SetLayoutSetting(setting));
    });

    let s = send.clone();
    laptop.global::<crate::Display>().on_pick_place(move |i| {
        if let Some(place) = bridge::place(i as usize) {
            s(Command::SetLocation(place));
        }
    });

    let (weak, s) = (laptop.as_weak(), send.clone());
    dash.on_set_theme(move |theme| {
        let mode = bridge::theme_mode(theme);
        if let Some(l) = weak.upgrade() {
            bridge::set_theme(&l, mode);
        }
        s(Command::SetTheme(mode));
    });

    let (weak, s) = (laptop.as_weak(), send.clone());
    laptop.global::<crate::Display>().on_set_follow_system(move || {
        let mode = tvdash_core::config::ThemeMode::FollowSystem;
        if let Some(l) = weak.upgrade() {
            bridge::set_theme(&l, mode);
        }
        s(Command::SetTheme(mode));
    });

    let (weak, s) = (laptop.as_weak(), send.clone());
    let set_ui = move |ui: &str, l: &LaptopWindow, s: &dyn Fn(Command)| {
        let mode = tvdash_core::config::DashboardUi::parse(ui);
        if !dashboards::of(mode).info().built_in {
            return;
        }
        let d = l.global::<crate::Display>();
        if d.get_dashboard_ui().as_str() == mode.as_str() {
            crate::tv_nav::pop_picker(l);
            return;
        }
        bridge::display::refresh_dashboard_choices(l, mode);
        crate::tv_nav::set_sports_visible(l, l.global::<crate::SportsSettings>().get_tab_visible());
        s(Command::SetDashboardUi(mode));
        crate::tv_nav::open_settings_display_focused_on_picker(l);
        bridge::toast(l, &format!("Switched to {}", mode.name()));
    };

    let (weak1, s1, set_ui1) = (weak.clone(), s.clone(), set_ui.clone());
    laptop.global::<crate::Display>().on_set_dashboard_ui(move |ui| {
        if let Some(l) = weak1.upgrade() {
            set_ui1(&ui, &l, &s1);
        }
    });

    let weak_open = weak.clone();
    laptop.global::<crate::Display>().on_open_dashboard_picker(move || {
        if let Some(l) = weak_open.upgrade() {
            crate::tv_nav::open_dashboard_picker(&l);
        }
    });

    laptop.global::<crate::Display>().on_choose_dashboard(move |ui| {
        if let Some(l) = weak.upgrade() {
            set_ui(&ui, &l, &s);
        }
    });

    {
        {
        let weak_leaf = laptop.as_weak();
        let s_leaf = send.clone();
        laptop.global::<crate::InfoState>().on_check_leaf(move || {
            let Some(l) = weak_leaf.upgrade() else { return };
            if l.global::<crate::InfoState>().get_leaf_state() == "off" {
                return bridge::toast(&l, "Leaf charging isn't set up");
            }
            bridge::toast(&l, "Checking Leaf…");
            s_leaf(Command::CheckLeaf);
        });
        let weak_weather = laptop.as_weak();
        let s_weather = send.clone();
        laptop.global::<crate::InfoState>().on_check_weather(move || {
            if let Some(l) = weak_weather.upgrade() {
                bridge::toast(&l, "Checking the weather…");
            }
            s_weather(Command::CheckWeather);
        });
    }

    let weak_acc = laptop.as_weak();
        let s_acc = send.clone();
        laptop.global::<crate::Display>().on_set_metro_accent(move |a| {
            let accent = tvdash_core::config::MetroAccent::parse(&a);
            if let Some(l) = weak_acc.upgrade() {
                l.global::<crate::Display>().set_metro_accent(accent.as_str().into());
            }
            s_acc(Command::SetMetroAccent(accent));
        });

        let weak_ca = laptop.as_weak();
        let s_ca = send.clone();
        laptop.global::<crate::Display>().on_set_cinematic_accent(move |a| {
            let accent = tvdash_core::config::CinematicAccent::parse(&a);
            if let Some(l) = weak_ca.upgrade() {
                l.global::<crate::Display>().set_cinematic_accent(accent.as_str().into());
            }
            s_ca(Command::SetCinematicAccent(accent));
        });

        let weak_bm = laptop.as_weak();
        let s_bm = send.clone();
        laptop.global::<crate::Display>().on_set_backdrop_motion(move |m| {
            let motion = tvdash_core::config::BackdropMotion::parse(&m);
            if let Some(l) = weak_bm.upgrade() {
                l.global::<crate::Display>().set_backdrop_motion(motion.as_str().into());
            }
            s_bm(Command::SetBackdropMotion(motion));
        });
    }

    {
        let weak_qs = laptop.as_weak();
        let s_auto = send.clone();
        let s_tog = send.clone();
        let qs = laptop.global::<crate::QuickSwitch>();
        qs.on_open_picker(move || {
            if let Some(l) = weak_qs.upgrade() {
                crate::tv_nav::open_quick_switch_picker(&l);
            }
        });
        qs.on_set_automatic(move |auto| {
            let next = if auto {
                Vec::new()
            } else {
                bridge::display::quick_switch_automatic_set()
            };
            s_auto(Command::SetQuickSwitch(next));
        });
        qs.on_toggle(move |id| {
            let mut cur = bridge::display::quick_switch_custom();
            if let Some(pos) = cur.iter().position(|x| x == id.as_str()) {
                cur.remove(pos);
            } else if cur.len() < crate::apps::QUICK_SWITCH_MAX {
                cur.push(id.to_string());
            }
            s_tog(Command::SetQuickSwitch(cur));
        });
    }

    let s = send.clone();
    dash.on_quit(move || {
        s(Command::Quit);
        quit_fallback();
    });
}

fn wire_ticker(laptop: &LaptopWindow, send: impl Fn(Command) + Clone + 'static) {
    let ts = laptop.global::<crate::TickerState>();
    let s = send.clone();
    ts.on_toggle(move || s(Command::TickerSetHidden(None)));
    let s = send.clone();
    ts.on_toggle_style(move || s(Command::TickerFlipStyle));
    ts.on_wrapped(move || send(Command::TickerLoopDone));
}

fn wire_sports_settings(laptop: &LaptopWindow, send: impl Fn(Command) + Clone + 'static) {
    let (weak, s) = (laptop.as_weak(), send);
    laptop.global::<SportsSettings>().on_set_tab_visible(move |on| {
        if let Some(l) = weak.upgrade() {
            crate::tv_nav::set_sports_visible(&l, on);
            s(Command::SetSportsTabVisible(on));
        }
    });
}

fn wire_intro(laptop: &LaptopWindow, send: impl Fn(Command) + Clone + 'static) {
    let intro = laptop.global::<crate::Intro>();
    let (weak, s) = (laptop.as_weak(), send.clone());
    intro.on_set_enabled(move |on| {
        if let Some(l) = weak.upgrade() {
            l.global::<crate::Intro>().set_enabled(on);
        }
        s(Command::SetStartupIntro(on));
    });
    let weak = laptop.as_weak();
    intro.on_preview(move || {
        if let Some(l) = weak.upgrade() {
            let skin = crate::intro::Skin::from(
                tvdash_core::config::DashboardUi::parse(&l.global::<Display>().get_dashboard_ui()),
            );
            crate::intro::preview(&l, skin);
        }
    });
    let weak = laptop.as_weak();
    intro.on_skip(move || {
        if let Some(l) = weak.upgrade() {
            crate::intro::skip(&l);
        }
    });

    let cf = laptop.global::<crate::ClockFace>();
    let weak = laptop.as_weak();
    cf.on_open_picker(move || {
        if let Some(l) = weak.upgrade() {
            crate::tv_nav::open_clock_face_picker(&l);
        }
    });
    let weak = laptop.as_weak();
    let s = send.clone();
    cf.on_choose_face(move |face| {
        if let Some(l) = weak.upgrade() {
            let cfg = tvdash_core::config::ScreensaverConfig { clock_face: face.to_string(), ..Default::default() };
            crate::clock_face::apply_face(&l, &cfg);
            crate::bridge::toast(&l, &format!("Screensaver · {}", cfg.face_label()));
            crate::tv_nav::close_clock_face_picker(&l);
        }
        s(Command::SetClockFace(face.to_string()));
    });
    let weak = laptop.as_weak();
    cf.on_preview(move || {
        if let Some(l) = weak.upgrade() {
            l.global::<crate::TvUi>().set_ambient(true);
            crate::bridge::start_ambient(&l);
        }
    });

    let sv = laptop.global::<crate::Saver>();
    let weak = laptop.as_weak();
    sv.on_closed(move || {
        if let Some(l) = weak.upgrade() {
            crate::saver::stop(&l);
        }
    });
    let weak = laptop.as_weak();
    sv.on_wake(move |is_move| {
        if let Some(l) = weak.upgrade() {
            crate::saver::wake(&l, is_move);
        }
    });
}

fn wire_weather_alert(laptop: &LaptopWindow) {
    let wa = laptop.global::<crate::WeatherAlertState>();
    let w1 = laptop.as_weak();
    wa.on_got_it(move || {
        if let Some(l) = w1.upgrade() {
            bridge::weather_alerts::got_it(&l);
        }
    });
    let w2 = laptop.as_weak();
    wa.on_resume(move || {
        if let Some(l) = w2.upgrade() {
            bridge::weather_alerts::resume(&l);
        }
    });

    let wc = laptop.global::<crate::WeatherCardState>();
    let w3 = laptop.as_weak();
    wc.on_dismiss(move || {
        if let Some(l) = w3.upgrade() {
            bridge::weather_alerts::dismiss_card(&l);
        }
    });
    let w4 = laptop.as_weak();
    wc.on_details(move || {
        if let Some(l) = w4.upgrade() {
            bridge::weather_alerts::open_details(&l);
        }
    });
}
