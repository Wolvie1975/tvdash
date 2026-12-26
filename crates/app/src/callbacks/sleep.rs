//! The sleep timer.

use slint::ComponentHandle;
use tvdash_core::Command;

use crate::{Display, LaptopWindow, SleepState};

pub(super) fn wire_sleep(laptop: &LaptopWindow, send: impl Fn(Command) + Clone + 'static) {
    let sl = laptop.global::<SleepState>();

    let weak = laptop.as_weak();
    sl.on_open_picker(move || {
        let Some(l) = weak.upgrade() else { return };
        let use_24h = !l.global::<Display>().get_h12();
        let now = crate::sleep::now_unix();
        let presets = [15i64, 30, 45, 60, 90, 120];
        let ends: Vec<slint::SharedString> = presets
            .iter()
            .map(|m| format!("Ends {}", crate::sleep::format_ends_at(now + m * 60, use_24h)).into())
            .collect();
        let sl = l.global::<SleepState>();
        sl.set_preset_ends(slint::ModelRc::new(slint::VecModel::from(ends)));
        let start_focus = if sl.get_active() {
            let sel = sl.get_selected_tile();
            if sel >= 0 { sel } else { 3 }
        } else {
            let def = sl.get_default_minutes() as i64;
            presets.iter().position(|&m| m == def).unwrap_or(3) as i32
        };
        sl.set_focused_tile(start_focus);
        sl.set_picker_open(true);
    });

    let weak = laptop.as_weak();
    sl.on_close_picker(move || {
        if let Some(l) = weak.upgrade() {
            l.global::<SleepState>().set_picker_open(false);
        }
    });

    let (weak, s) = (laptop.as_weak(), send.clone());
    sl.on_set_minutes(move |mins| {
        if let Some(l) = weak.upgrade() {
            let sl = l.global::<SleepState>();
            let tile = [15, 30, 45, 60, 90, 120].iter().position(|&m| m == mins).map(|i| i as i32).unwrap_or(-1);
            sl.set_selected_tile(tile);
            sl.set_picker_open(false);
        }
        s(Command::SleepSetMinutes(mins as i64));
    });

    let (weak, s) = (laptop.as_weak(), send.clone());
    sl.on_set_end_of_item(move || {
        if let Some(l) = weak.upgrade() {
            let sl = l.global::<SleepState>();
            if !sl.get_end_of_item_ok() {
                return;
            }
            sl.set_selected_tile(6);
            sl.set_picker_open(false);
        }
        s(Command::SleepSetEndOfItem);
    });

    let (weak, s) = (laptop.as_weak(), send.clone());
    sl.on_off(move || {
        if let Some(l) = weak.upgrade() {
            l.global::<SleepState>().set_selected_tile(7);
        }
        s(Command::SleepOff);
    });

    let s = send.clone();
    sl.on_extend(move || s(Command::SleepExtend));

    let s = send.clone();
    sl.on_sleep_now(move || s(Command::SleepNow));

    let s = send.clone();
    sl.on_play_next(move || s(Command::SleepPlayNext));

    let (weak, s) = (laptop.as_weak(), send);
    sl.on_set_warn_before(move |val| {
        if let Some(l) = weak.upgrade() {
            l.global::<SleepState>().set_warn_before(val.clone());
        }
        s(Command::SetSleepWarnBefore(val.to_string()));
    });
}
