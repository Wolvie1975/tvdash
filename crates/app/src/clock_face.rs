//! Screensaver face selection and night-mode dimming.

use slint::ComponentHandle;
use tvdash_core::config::{Config, ScreensaverConfig};

use crate::{ClockFace, Dash, LaptopWindow, TvUi};

/// Startup: the saved screensaver face and night-mode dim level.
pub fn init(laptop: &LaptopWindow, config: &Config) {
    apply_face(laptop, &config.screensaver);
    laptop.global::<ClockFace>().set_night_dim(config.screensaver.dim());
}

pub fn apply_face(laptop: &LaptopWindow, cfg: &ScreensaverConfig) {
    let cf = laptop.global::<ClockFace>();
    cf.set_face(cfg.face().into());
    cf.set_face_label(cfg.face_label().into());
}

/// Update night-mode dimming while the screensaver is up.
pub fn refresh(laptop: &LaptopWindow) {
    let tv = laptop.global::<TvUi>();
    let dash = laptop.global::<Dash>();
    if tv.get_ambient() || dash.get_screensaver_open() {
        let cf = laptop.global::<ClockFace>();
        let night = crate::bridge::night_active();
        if cf.get_night() != night {
            cf.set_night(night);
        }
    }
}
