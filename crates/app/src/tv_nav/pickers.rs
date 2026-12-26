//! The pickers for the dashboard, the quick switch and the clock face.

use slint::{ComponentHandle, Model};

use crate::focus::{Dir, Rect};
use crate::shell_tv::{Page, Tab};
use crate::{dashboards, Display, LaptopWindow};
use super::{sync, STATE};

pub fn open_dashboard_picker(laptop: &LaptopWindow) {
    let cur = tvdash_core::config::DashboardUi::parse(&laptop.global::<Display>().get_dashboard_ui());
    let cur_idx = dashboards::built_in()
        .iter()
        .position(|&u| u == cur)
        .unwrap_or(0);
    STATE.with_borrow_mut(|s| {
        if !matches!(s.shell.current(), Page::DashboardPicker) {
            s.shell.push(Page::DashboardPicker);
        }
        s.shell.focused_tile = cur_idx;
    });
    sync(laptop);
}

pub fn pop_picker(laptop: &LaptopWindow) {
    STATE.with_borrow_mut(|s| {
        if matches!(s.shell.current(), Page::DashboardPicker) {
            s.shell.back();
        }
    });
    sync(laptop);
}

pub fn open_quick_switch_picker(laptop: &LaptopWindow) {
    STATE.with_borrow_mut(|s| {
        if !matches!(s.shell.current(), Page::QuickSwitchPicker) {
            s.shell.push(Page::QuickSwitchPicker);
        }
        s.shell.focused_tile = 0;
    });
    sync(laptop);
}

pub(super) fn clock_face_rects() -> Vec<Rect> {
    let n = tvdash_core::config::ScreensaverConfig::FACES.len();
    let mut r: Vec<Rect> = (0..n)
        .map(|i| {
            let col = (i % 4) as f32;
            let row = (i / 4) as f32;
            Rect { x: 160.0 + col * 410.0, y: 300.0 + row * 330.0, w: 370.0, h: 290.0 }
        })
        .collect();
    // Tile FACES.len() (7): Back button
    r.push(Rect { x: 160.0, y: 960.0, w: 220.0, h: 64.0 });
    r
}

pub fn open_clock_face_picker(laptop: &LaptopWindow) {
    let cur = laptop.global::<crate::ClockFace>().get_face();
    let idx = tvdash_core::config::ScreensaverConfig::FACES
        .iter()
        .position(|(id, _)| *id == cur.as_str())
        .unwrap_or(0);
    STATE.with_borrow_mut(|s| {
        if !matches!(s.shell.current(), Page::ClockFacePicker) {
            s.shell.push(Page::ClockFacePicker);
        }
        s.shell.focused_tile = idx;
    });
    sync(laptop);
    crate::clock_face::refresh(laptop);
}

/// After a face is chosen: back to Settings, which kept its place.
pub fn close_clock_face_picker(laptop: &LaptopWindow) {
    STATE.with_borrow_mut(|s| {
        if matches!(s.shell.current(), Page::ClockFacePicker) {
            s.shell.back();
        }
    });
    sync(laptop);
}

/// A dashboard was chosen: Settings › Display, on its first row.
pub fn open_settings_display_focused_on_picker(laptop: &LaptopWindow) {
    STATE.with_borrow_mut(|s| {
        s.shell.switch_tab(Tab::Settings);
        s.shell.focused_tile = 0;
    });
    sync(laptop);
    crate::settings::open_display(laptop, "d:ui");
}

/// Choose a dashboard (ui/shared/dashboard_picker.slint): tiles `0..n`, then the ‹ Back button at `n`.
/// More than 4 UIs → rows of 4 (410 × 330, gap 22, from y 300); otherwise one row of 420 × 600 at y 330.
pub(super) fn dashboard_picker_rects(laptop: &LaptopWindow) -> Vec<Rect> {
    let n = laptop.global::<Display>().get_dashboard_choices().row_count();
    picker_layout(n)
}

pub(super) fn picker_layout(n: usize) -> Vec<Rect> {
    let mut rects: Vec<Rect> = if n > 4 {
        (0..n)
            .map(|i| Rect {
                x: 96.0 + (i % 4) as f32 * (410.0 + 22.0),
                y: 300.0 + (i / 4) as f32 * (330.0 + 22.0),
                w: 410.0,
                h: 330.0,
            })
            .collect()
    } else {
        let row_w = n as f32 * 420.0 + n.saturating_sub(1) as f32 * 16.0;
        let x0 = if n < 4 { (1920.0 - row_w) / 2.0 } else { 96.0 };
        (0..n)
            .map(|i| Rect { x: x0 + i as f32 * 436.0, y: 330.0, w: 420.0, h: 600.0 })
            .collect()
    };
    rects.push(Rect { x: 96.0, y: 120.0, w: 130.0, h: 52.0 }); // ‹ Back
    rects
}

/// ↓ from the picker's ‹ Back lands on the current UI's tile (§9), not the nearest one.
pub(super) fn picker_nav_override(laptop: &LaptopWindow, from: usize, dir: Dir) -> Option<usize> {
    let choices = laptop.global::<Display>().get_dashboard_choices();
    let n = choices.row_count();
    if from != n || dir != Dir::Down {
        return None;
    }
    Some(choices.iter().position(|c| c.current).unwrap_or(0))
}
