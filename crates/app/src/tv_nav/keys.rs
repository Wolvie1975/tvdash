//! Keys on the menu and the tiles, and what each does.

use std::time::Instant;

use slint::platform::Key;
use slint::{ComponentHandle, Model, SharedString};

use crate::focus::{self, Dir, Rect};
use crate::shell_tv::Page;
use crate::{dashboards, Artwork, Dash, Display, LaptopWindow, SiteEditor, SleepState, TvUi, Watch};
use super::{
    clock_face_rects, close_clock_face_picker, dashboard_picker_rects, focus_menu, go_back, leave_dock,
    picker_nav_override, sync, STATE,
};

/// Keys while the SKIP IN picker is open: Up/Down move, OK skips or shows, Back closes.
fn ticker_skip_key(laptop: &LaptopWindow, text: &str) {
    let ts = laptop.global::<crate::TickerSettings>();
    let sites = ts.get_skip_sites();
    let n = sites.row_count() as i32;
    if is_back(text) {
        ts.invoke_close_skip();
        return;
    }
    match decode_dir(text) {
        Some(Dir::Up) => ts.set_skip_focus((ts.get_skip_focus() - 1).max(0)),
        Some(Dir::Down) => ts.set_skip_focus((ts.get_skip_focus() + 1).min((n - 1).max(0))),
        _ => {
            if is_ok(text) {
                if let Some(site) = sites.row_data(ts.get_skip_focus().max(0) as usize) {
                    ts.invoke_toggle_skip(site.name);
                }
            }
        }
    }
}

pub(super) fn tile_rects(laptop: &LaptopWindow, page: &Page) -> Vec<Rect> {
    if laptop.global::<crate::WeatherCardState>().get_visible() {
        let bottom = if laptop.global::<TvUi>().get_hud_open() { 250.0 } else { 120.0 };
        let card_x = 1920.0 - 96.0 - 560.0;
        let btn_y = 1080.0 - bottom - 22.0 - 54.0;
        return vec![
            Rect { x: card_x + 24.0, y: btn_y, w: 140.0, h: 54.0 },
            Rect { x: card_x + 176.0, y: btn_y, w: 140.0, h: 54.0 },
        ];
    }
    if matches!(page, Page::QuickSwitchPicker) {
        let n = laptop.global::<crate::QuickSwitch>().get_choices().row_count();
        let mut rects = Vec::with_capacity(1 + n);
        rects.push(Rect { x: 96.0, y: 316.0, w: 1728.0, h: 92.0 });
        for i in 0..n {
            let col = (i % 5) as f32;
            let row = (i / 5) as f32;
            rects.push(Rect {
                x: 96.0 + col * 349.0,
                y: 440.0 + row * 204.0,
                w: 332.0,
                h: 186.0,
            });
        }
        return rects;
    }
    // Its own focus, so no numbers here.
    if dashboards::owns(laptop, page) {
        return Vec::new();
    }
    match page {
        Page::DashboardPicker => dashboard_picker_rects(laptop),
        Page::ClockFacePicker => clock_face_rects(),
        Page::Settings => crate::settings::rects(),
        _ => Vec::new(),
    }
}

pub(crate) fn hover_tile(laptop: &LaptopWindow, idx: usize) {
    STATE.with_borrow_mut(|s| {
        s.shell.bar_focused = false;
        s.shell.focused_tile = idx;
        s.last_key = Instant::now();
    });
    // Update focus ring without jumping panorama scroll out from under the cursor.
    let tv = laptop.global::<TvUi>();
    tv.set_bar_focused(false);
    tv.set_focused_tile(idx as i32);
    dashboards::current(laptop).hovered(laptop);
}

pub(super) fn scroll_panorama(laptop: &LaptopWindow, delta: f32) {
    if dashboards::current(laptop).wheel(laptop, delta) {
        STATE.with_borrow_mut(|s| s.last_key = Instant::now());
    }
}

/// ▼ or OK in the menu.
fn leave_bar_to_page(laptop: &LaptopWindow) {
    let page = STATE.with_borrow(|s| s.shell.current().clone());
    if tile_rects(laptop, &page).is_empty() {
        sync(laptop);
    } else {
        leave_dock(laptop);
    }
}

pub(super) fn activate_tile(laptop: &LaptopWindow, idx: usize) {
    let page = STATE.with_borrow_mut(|s| {
        s.shell.bar_focused = false;
        s.shell.focused_tile = idx;
        s.last_key = Instant::now();
        s.shell.current().clone()
    });
    match page {
        Page::DashboardPicker => {
            let disp = laptop.global::<Display>();
            if let Some(ch) = disp.get_dashboard_choices().row_data(idx) {
                disp.invoke_choose_dashboard(ch.id);
            } else if idx == disp.get_dashboard_choices().row_count() {
                // ‹ Back button: same as the Back key.
                go_back(laptop);
            }
        }
        Page::QuickSwitchPicker => {
            let qs = laptop.global::<crate::QuickSwitch>();
            if idx == 0 {
                qs.invoke_set_automatic(!qs.get_automatic());
            } else if !qs.get_automatic() {
                if let Some(ch) = qs.get_choices().row_data(idx - 1) {
                    qs.invoke_toggle(ch.id);
                }
            }
        }
        Page::ClockFacePicker => {
            if idx == tvdash_core::config::ScreensaverConfig::FACES.len() {
                close_clock_face_picker(laptop);
            } else if let Some((id, _)) = tvdash_core::config::ScreensaverConfig::FACES.get(idx) {
                laptop.global::<crate::ClockFace>().invoke_choose_face((*id).into());
            }
        }
        Page::Settings => crate::settings::activate_index(laptop, idx),
        // The dashboard's own.
        _ => {}
    }
}

fn is_key(text: &str, key: Key) -> bool {
    text == SharedString::from(key).as_str()
}

/// Whether `text` is the key named in config, e.g. "F8" (function keys F1–F24).
fn is_named_key(text: &str, name: &str) -> bool {
    const F_KEYS: [Key; 24] = [
        Key::F1, Key::F2, Key::F3, Key::F4, Key::F5, Key::F6, Key::F7, Key::F8, Key::F9, Key::F10, Key::F11, Key::F12,
        Key::F13, Key::F14, Key::F15, Key::F16, Key::F17, Key::F18, Key::F19, Key::F20, Key::F21, Key::F22, Key::F23,
        Key::F24,
    ];
    let name = name.trim();
    match name.strip_prefix(['F', 'f']).and_then(|n| n.parse::<usize>().ok()) {
        Some(n @ 1..=24) => is_key(text, F_KEYS[n - 1]),
        _ => !name.is_empty() && text == name,
    }
}

pub(crate) fn decode_dir(text: &str) -> Option<Dir> {
    if is_key(text, Key::UpArrow) {
        Some(Dir::Up)
    } else if is_key(text, Key::DownArrow) {
        Some(Dir::Down)
    } else if is_key(text, Key::LeftArrow) {
        Some(Dir::Left)
    } else if is_key(text, Key::RightArrow) {
        Some(Dir::Right)
    } else {
        None
    }
}

pub(crate) fn is_ok(text: &str) -> bool {
    text == "\n" || text == "\r" || text == " " || is_key(text, Key::Return)
}

pub(crate) fn is_back(text: &str) -> bool {
    is_key(text, Key::Escape) || is_key(text, Key::Backspace) || is_key(text, Key::Back)
}

fn minimize_to_home(laptop: &LaptopWindow) {
    let tv = laptop.global::<TvUi>();
    let dash = laptop.global::<Dash>();
    tv.set_hud_open(false);
    tv.set_video_full(false);
    if !tv.get_corner_live() && !dash.get_tv().paused {
        let action = if tv.get_corner_supported() { "pause" } else { "play-pause" };
        dash.invoke_transport(action.into());
    }
}

pub(super) fn player_home(laptop: &LaptopWindow) {
    let tv = laptop.global::<TvUi>();
    if tv.get_corner_supported() {
        minimize_to_home(laptop);
        super::go_home(laptop);
    } else {
        tv.set_hud_open(false);
        tv.set_video_full(false);
    }
}

pub fn key(laptop: &LaptopWindow, text: &str) -> bool {
    if crate::intro::is_blocking_input(laptop) {
        crate::intro::skip(laptop);
        return true;
    }
    if laptop.global::<SiteEditor>().get_open() || laptop.global::<Artwork>().get_open() {
        return false;
    }
    let tv = laptop.global::<TvUi>();
    STATE.with_borrow_mut(|s| s.last_key = Instant::now());

    if laptop.global::<crate::TickerSettings>().get_skip_open() {
        ticker_skip_key(laptop, text);
        return true;
    }

    let wa = laptop.global::<crate::WeatherAlertState>();
    if wa.get_visible() {
        if is_back(text) {
            wa.invoke_got_it();
            return true;
        }
        match decode_dir(text) {
            Some(Dir::Left) => {
                wa.set_focus(0);
                return true;
            }
            Some(Dir::Right) if wa.get_can_resume() => {
                wa.set_focus(1);
                return true;
            }
            _ => {}
        }
        if is_ok(text) {
            if wa.get_focus() == 1 && wa.get_can_resume() {
                wa.invoke_resume();
            } else {
                wa.invoke_got_it();
            }
            return true;
        }
        return true;
    }
    if crate::setup::is_active(laptop) {
        return crate::setup::key(laptop, text);
    }

    let wc = laptop.global::<crate::WeatherCardState>();
    if wc.get_visible() {
        if is_back(text) {
            wc.invoke_dismiss();
            return true;
        }
        match decode_dir(text) {
            Some(Dir::Left) => {
                wc.set_focus(0);
                return true;
            }
            Some(Dir::Right) => {
                wc.set_focus(1);
                return true;
            }
            _ => {}
        }
        if is_ok(text) {
            if wc.get_focus() == 1 {
                wc.invoke_details();
            } else {
                wc.invoke_dismiss();
            }
            return true;
        }
        return true;
    }

    if tv.get_ambient() {
        tv.set_ambient(false);
        laptop.global::<Dash>().set_screensaver_open(false);
        return true;
    }

    let dash = laptop.global::<Dash>();
    if dash.get_next_ep_open() {
        if is_back(text) {
            dash.invoke_dismiss_next_ep();
            sync(laptop);
            return true;
        }
        match decode_dir(text) {
            Some(Dir::Left) => {
                tv.set_focused_tile(0);
                return true;
            }
            Some(Dir::Right) => {
                tv.set_focused_tile(1);
                return true;
            }
            _ => {}
        }
        if is_ok(text) {
            if tv.get_focused_tile() == 1 {
                dash.invoke_dismiss_next_ep();
            } else {
                dash.invoke_play_next_ep();
            }
            sync(laptop);
            return true;
        }
        return true;
    }

    let sl = laptop.global::<SleepState>();
    if sl.get_picker_open() {
        if is_back(text) {
            sl.invoke_close_picker();
            return true;
        }
        let end_ok = sl.get_end_of_item_ok();
        let cur = sl.get_focused_tile().clamp(0, 8);
        match decode_dir(text) {
            Some(Dir::Left) => {
                let next = match cur {
                    0 | 4 | 8 => cur,
                    7 if !end_ok => 5,
                    _ => cur - 1,
                };
                sl.set_focused_tile(next);
                return true;
            }
            Some(Dir::Right) => {
                let next = match cur {
                    3 | 7 | 8 => cur,
                    5 if !end_ok => 7,
                    _ => cur + 1,
                };
                sl.set_focused_tile(next);
                return true;
            }
            Some(Dir::Up) => {
                let next = match cur {
                    0..=3 => 8,
                    4..=7 => cur - 4,
                    _ => 8,
                };
                sl.set_focused_tile(next);
                return true;
            }
            Some(Dir::Down) => {
                let next = match cur {
                    8 => 3,
                    0..=3 => {
                        let c = cur + 4;
                        if c == 6 && !end_ok { 7 } else { c }
                    }
                    _ => cur,
                };
                sl.set_focused_tile(next);
                return true;
            }
            None => {}
        }
        if is_ok(text) {
            match cur {
                0 => sl.invoke_set_minutes(15),
                1 => sl.invoke_set_minutes(30),
                2 => sl.invoke_set_minutes(45),
                3 => sl.invoke_set_minutes(60),
                4 => sl.invoke_set_minutes(90),
                5 => sl.invoke_set_minutes(120),
                6 => sl.invoke_set_end_of_item(),
                7 => {
                    sl.invoke_off();
                    sl.invoke_close_picker();
                }
                _ => sl.invoke_close_picker(),
            }
        }
        return true;
    }

    if sl.get_phase() == "warn" && !sl.get_held() {
        let ep_fin = sl.get_episode_finished();
        if is_back(text) {
            if ep_fin {
                sl.invoke_play_next();
            } else {
                sl.invoke_extend();
            }
            return true;
        }
        let cur = sl.get_warn_focus().clamp(0, 2);
        match decode_dir(text) {
            Some(Dir::Left) => {
                sl.set_warn_focus((cur - 1).max(0));
                return true;
            }
            Some(Dir::Right) => {
                sl.set_warn_focus((cur + 1).min(2));
                return true;
            }
            _ => {}
        }
        if is_ok(text) {
            match cur {
                0 => {
                    if ep_fin {
                        sl.invoke_play_next();
                    } else {
                        sl.invoke_extend();
                    }
                }
                1 => sl.invoke_sleep_now(),
                2 => sl.invoke_off(),
                _ => {}
            }
        }
        return true;
    }

    if tv.get_video_on() && tv.get_video_full() {
        let ticker = laptop.global::<crate::TickerState>();
        if ticker.get_available() && is_named_key(text, &ticker.get_key()) {
            ticker.invoke_toggle();
            return true;
        }
        if is_back(text) {
            if tv.get_hud_open() {
                tv.set_hud_open(false);
            } else {
                minimize_to_home(laptop);
            }
            return true;
        }
        if tv.get_hud_open() {
            // Tiles 8 (Ticker) and 9 (Style) are there only while the ticker covers this video.
            let last = if ticker.get_available() { 9 } else { 7 };
            let cur = tv.get_focused_tile().clamp(0, last);
            match decode_dir(text) {
                Some(Dir::Left) => {
                    tv.set_focused_tile((cur - 1).max(0));
                    return true;
                }
                Some(Dir::Right) => {
                    tv.set_focused_tile((cur + 1).min(last));
                    return true;
                }
                _ => {}
            }
            if is_ok(text) {
                let dash = laptop.global::<Dash>();
                match cur {
                    0 => dash.invoke_transport("play-pause".into()),
                    1 => {
                        dash.invoke_transport("stop".into());
                        tv.set_hud_open(false);
                        if !tv.get_corner_supported() {
                            tv.set_video_full(false);
                        }
                    }
                    2 if tv.get_corner_supported() => player_home(laptop),
                    2 => minimize_to_home(laptop),
                    3 => dash.invoke_transport("sub".into()),
                    4 => dash.invoke_transport("audio".into()),
                    5 => laptop.global::<SleepState>().invoke_open_picker(),
                    6 => dash.invoke_transport("next-ep".into()),
                    7 => dash.invoke_transport("restart".into()),
                    8 => ticker.invoke_toggle(),
                    9 => ticker.invoke_toggle_style(),
                    _ => {}
                }
                return true;
            }
        } else if let Some(dir @ (Dir::Left | Dir::Right)) = decode_dir(text) {
            // The HUD has no -10s / +30s tiles: with it closed, ← and → jump instead.
            let dash = laptop.global::<Dash>();
            dash.invoke_transport(if dir == Dir::Left { "back" } else { "forward" }.into());
            return true;
        } else if is_ok(text) {
            tv.set_focused_tile(0);
            tv.set_hud_open(true);
            tv.invoke_overlay();
            return true;
        }
        return false;
    }

    if is_ok(text) && dashboards::current(laptop).page_hidden() && !super::dock_focused() {
        return true;
    }
    if let Some(handled) = crate::settings::handle_key(laptop, text) {
        return handled;
    }
    if let Some(handled) = dashboards::current(laptop).key(laptop, text) {
        return handled;
    }
    let tabs = dashboards::current(laptop).info().tabs;
    let bar_focused = STATE.with_borrow(|s| s.shell.bar_focused);
    if is_back(text) {
        return go_back(laptop);
    }

    if bar_focused {
        match decode_dir(text) {
            Some(Dir::Left) => {
                STATE.with_borrow_mut(|s| s.shell.switch_tab(s.shell.prev_tab(tabs)));
                sync(laptop);
                return true;
            }
            Some(Dir::Right) => {
                STATE.with_borrow_mut(|s| s.shell.switch_tab(s.shell.next_tab(tabs)));
                sync(laptop);
                return true;
            }
            Some(Dir::Down) => {
                leave_bar_to_page(laptop);
                return true;
            }
            _ => {}
        }
        if is_ok(text) {
            leave_bar_to_page(laptop);
            return true;
        }
        return false;
    }

    if let Some(dir) = decode_dir(text) {
        let page = STATE.with_borrow(|s| s.shell.current().clone());
        let rects = tile_rects(laptop, &page);
        let from = STATE.with_borrow(|s| s.shell.focused_tile);
        if matches!(page, Page::DashboardPicker)
            && let Some(next_idx) = picker_nav_override(laptop, from, dir)
        {
            STATE.with_borrow_mut(|s| s.shell.focused_tile = next_idx);
            sync(laptop);
            return true;
        }
        if let Some(next_idx) = focus::next(&rects, from, dir) {
            if rects[next_idx].w > 0.0 {
                STATE.with_borrow_mut(|s| s.shell.focused_tile = next_idx);
                sync(laptop);
                return true;
            }
        }
        if dir == (if dashboards::menu_below(laptop) { Dir::Down } else { Dir::Up }) {
            focus_menu(laptop);
            return true;
        }
        return false;
    }

    if is_ok(text) {
        let idx = STATE.with_borrow(|s| s.shell.focused_tile);
        activate_tile(laptop, idx);
        return true;
    }

    // Physical keyboard typing when on Search
    if STATE.with_borrow(|s| s.shell.current() == &Page::Search) {
        let mut chars = text.chars();
        if let (Some(ch), None) = (chars.next(), chars.next()) {
            if ch.is_ascii_alphanumeric() || ch == ' ' {
                let w = laptop.global::<Watch>();
                let mut q = w.get_query().to_string();
                q.push(ch);
                w.set_query(q.clone().into());
                w.invoke_edited(q.into());
                return true;
            }
        }
    }

    false
}
