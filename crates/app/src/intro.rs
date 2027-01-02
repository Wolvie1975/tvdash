//! Startup intro stage machine (`idle -> logo -> (hold) -> reveal -> done`).

use std::{
    cell::RefCell,
    rc::Rc,
    time::{Duration, Instant},
};

use slint::{ComponentHandle, Model, Timer, TimerMode, VecModel};
use tvdash_core::config::{DashboardUi, StartupConfig};

use crate::beam::intro_frame as beam_frame;
use crate::float::intro_frame as float_frame;
use crate::orbit::intro_frame::{self, Frame, SLOTS};
use crate::ps5::intro_frame as ps5_frame;
use crate::windows::intro_frame as windows_frame;
use crate::{
    BeamIntro, FloatIntro, FloatIntroIcon, Intro, IntroStage, LaptopWindow, OrbitIntro, OrbitRingState, Ps5Intro,
    Ps5TileIntro, SportsSettings, TvUi, WindowsIntro, WindowsIntroTile,
};

const ORBIT_BADGE: (f32, f32, f32) = (1690.0, 150.0, 196.0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Skin {
    Metro,
    Ps5,
    Orbit,
    Float,
    Cinematic,
    Windows,
    Beam,
    Material,
}

impl Skin {
    pub fn plays_after_setup(self) -> bool {
        !matches!(self, Self::Beam | Self::Material)
    }
}

impl From<DashboardUi> for Skin {
    fn from(ui: DashboardUi) -> Self {
        match ui {
            DashboardUi::Metro => Self::Metro,
            DashboardUi::Ps5 => Self::Ps5,
            DashboardUi::Orbit => Self::Orbit,
            DashboardUi::Float => Self::Float,
            DashboardUi::Cinematic => Self::Cinematic,
            DashboardUi::Windows => Self::Windows,
            DashboardUi::Beam => Self::Beam,
            DashboardUi::Material => Self::Material,
        }
    }
}

pub struct IntroGate {
    pub logo_done: bool,
    pub data_ready: bool,
    pub revealed: bool,
    pub skin: Skin,
    pub generation: u64,
    pub preview_return_focus: Option<i32>,
    pub logo_started: Option<Instant>,
    pub ready_at: Option<Instant>,
    /// Float, Windows and Beam: a key was pressed, so go straight to Home once its data is there.
    pub skipped: bool,
    pub reveal_started: Option<Instant>,
    pub frame_timer: Option<Timer>,
}

impl IntroGate {
    pub fn new(skin: Skin) -> Self {
        Self {
            logo_done: false,
            data_ready: false,
            revealed: false,
            skin,
            generation: 0,
            preview_return_focus: None,
            logo_started: None,
            ready_at: None,
            skipped: false,
            reveal_started: None,
            frame_timer: None,
        }
    }

    pub fn logo_len(&self) -> Duration {
        match self.skin {
            Skin::Metro => Duration::from_millis(1300),
            Skin::Ps5 => Duration::from_millis(2000),
            Skin::Orbit => Duration::from_millis(1800),
            Skin::Float => Duration::from_millis(float_frame::LOGO),
            // Sunrise: horizon fade (0.5 s) + sun rises from below line (0.2 -> 1.2 s) to hold (1.5 s).
            // Leader countdown + flash + title card hold point (§9).
            Skin::Cinematic => Duration::from_millis(2750),
            Skin::Windows => Duration::from_millis(windows_frame::LOGO),
            Skin::Beam => Duration::from_millis(beam_frame::LOGO),
            Skin::Material => Duration::ZERO,
            // Ring draws around "tvdash" before growing into the edge dial (§8).
        }
    }

    pub fn reveal_len(&self) -> Duration {
        match self.skin {
            Skin::Metro => Duration::from_millis(1000),
            Skin::Ps5 => Duration::from_millis(2150),
            Skin::Orbit => Duration::from_millis(1900),
            Skin::Float => Duration::from_millis(float_frame::REVEAL),
            // Sunrise: light spreads, sun shrinks into Now dot, labels fade up (1.5 -> 2.9 s).
            // Bars open + title fade + Home settle (§9).
            Skin::Cinematic => Duration::from_millis(1150),
            Skin::Windows => Duration::from_millis(windows_frame::REVEAL),
            Skin::Beam => Duration::from_millis(beam_frame::REVEAL),
            Skin::Material => Duration::ZERO,
            // Ring grows into edge dial, labels slide in, clock/Home rise (§8).
        }
    }

    /// A key leads straight to Home: the startup is long, and Home isn't on screen before its end.
    fn can_skip(&self) -> bool {
        matches!(self.skin, Skin::Float | Skin::Windows | Skin::Beam)
    }

    fn set_ready(&mut self) {
        self.data_ready = true;
        self.ready_at.get_or_insert_with(Instant::now);
    }

    /// When Home's data arrived, in ms since the logo began.
    fn ready_ms(&self) -> Option<f32> {
        let start = self.logo_started?;
        self.ready_at.map(|r| r.saturating_duration_since(start).as_secs_f32() * 1000.0)
    }

    /// Remaining time to fill Float’s bar or settle Beam’s tray.
    fn settle_left(&self, now: Instant) -> Option<Duration> {
        if self.revealed || !self.logo_done || !self.data_ready {
            return None;
        }
        let full = match self.skin {
            Skin::Float => float_frame::bar_full(self.ready_ms()?),
            Skin::Beam => {
                let ready = self.ready_ms()?;
                if ready <= beam_frame::LOGO as f32 { return None; }
                beam_frame::settle_end(ready)
            }
            _ => return None,
        };
        let t = now.saturating_duration_since(self.logo_started?).as_secs_f32() * 1000.0;
        (t < full).then(|| Duration::from_millis((full - t).ceil() as u64))
    }

    /// Pure stage transition on `logo_done`, `data_ready`, or `skip`.
    /// Returns the new stage if a transition occurred.
    pub fn next_stage(&mut self) -> Option<IntroStage> {
        if self.revealed || !self.logo_done {
            return None;
        }
        if !self.data_ready {
            return Some(IntroStage::Hold);
        }
        self.revealed = true;
        Some(IntroStage::Reveal)
    }
}

pub type SharedGate = Rc<RefCell<IntroGate>>;

thread_local! {
    static GATE: RefCell<Option<SharedGate>> = const { RefCell::new(None) };
}

pub fn with_gate<R>(f: impl FnOnce(&SharedGate) -> R) -> Option<R> {
    GATE.with_borrow(|g| g.as_ref().map(f))
}

/// Call before `laptop.show()`.
pub fn start(laptop: &LaptopWindow, skin: Skin, cfg: &StartupConfig) -> SharedGate {
    let intro = laptop.global::<Intro>();
    intro.set_enabled(cfg.intro_on());
    let gate = Rc::new(RefCell::new(IntroGate::new(skin)));
    GATE.with_borrow_mut(|slot| *slot = Some(gate.clone()));

    if !cfg.intro_on() || skin == Skin::Material {
        intro.set_instant(true);
        intro.set_stage(IntroStage::Done);
        gate.borrow_mut().revealed = true;
        return gate;
    }

    begin_run(laptop, &gate, cfg.max_hold_secs, false);
    gate
}

/// Preview the current skin's intro from Settings › Display, then return focus.
pub fn preview(laptop: &LaptopWindow, skin: Skin) {
    let Some(gate) = GATE.with_borrow(|g| g.clone()) else {
        return;
    };
    {
        let mut g = gate.borrow_mut();
        g.skin = skin;
        g.logo_done = false;
        g.data_ready = true;
        g.ready_at = Some(Instant::now());
        g.revealed = false;
        g.preview_return_focus = Some(laptop.global::<TvUi>().get_focused_tile());
    }
    begin_run(laptop, &gate, 6, true);
}

fn push_orbit_frame(
    orbit: &OrbitIntro<'_>,
    rings: &VecModel<OrbitRingState>,
    f: &Frame,
) {
    for (i, r) in f.rings.iter().enumerate() {
        rings.set_row_data(
            i,
            OrbitRingState {
                d: r.d,
                opacity: r.opacity,
            },
        );
    }
    orbit.set_word_opacity(f.word_opacity);
    orbit.set_word_scale(f.word_scale);
    orbit.set_bg_opacity(f.bg_opacity);
    orbit.set_trav_x(f.trav_x);
    orbit.set_trav_y(f.trav_y);
    orbit.set_trav_d(f.trav_d);
    orbit.set_trav_opacity(f.trav_opacity);
    orbit.set_land(f.land);
    orbit.set_echo_d(f.echo_d);
    orbit.set_echo_opacity(f.echo_opacity);
}

fn push_ps5_frame(
    ps5: &Ps5Intro<'_>,
    tiles: &VecModel<Ps5TileIntro>,
    f: &ps5_frame::Frame,
) {
    for i in 0..ps5_frame::TILES {
        tiles.set_row_data(
            i,
            Ps5TileIntro {
                dx: f.tile_dx[i],
                opacity: f.tile_opacity[i],
            },
        );
    }
    ps5.set_line_x(f.line_x);
    ps5.set_line_y(f.line_y);
    ps5.set_line_w(f.line_w);
    ps5.set_line_h(f.line_h);
    ps5.set_line_r(f.line_r);
    ps5.set_line_opacity(f.line_opacity);
    ps5.set_center_weight(f.center_weight);
    ps5.set_art(f.art);
    ps5.set_glow(f.glow);
    ps5.set_word_opacity(f.word_opacity);
    ps5.set_word_dy(f.word_dy);
    ps5.set_backdrop(f.backdrop);
    ps5.set_tile0(f.tile0);
    ps5.set_header(f.header);
    ps5.set_hero(f.hero);
    ps5.set_hero_dy(f.hero_dy);
    ps5.set_cards(f.cards);
    ps5.set_cards_dy(f.cards_dy);
    ps5.set_focus(f.focus);
}

fn push_float_frame(app: &LaptopWindow, f: &float_frame::Frame) {
    let fi = app.global::<FloatIntro>();
    fi.set_panel(f.panel);
    fi.set_fold(f.fold);
    fi.set_word_opacity(f.word_opacity);
    fi.set_word_dy(f.word_dy);
    fi.set_word_scale(f.word_scale);
    fi.set_bar(f.bar);
    fi.set_bar_opacity(f.bar_opacity);
    let r = &f.rest;
    fi.set_art_grow(r.art_grow);
    fi.set_dock_hide(r.dock_hide);
    fi.set_dock_soft(r.dock_soft);
    fi.set_hero_hide(r.hero_hide);
    fi.set_hero_dy(r.hero_dy);
    fi.set_next_hide(r.next_hide);
    fi.set_next_dy(r.next_dy);
    fi.set_card_hide(r.card_hide);
    fi.set_card_dx(r.card_dx);
    let icons = r.icons.iter().map(|i| FloatIntroIcon { dy: i.dy, grow: i.grow, tint: i.tint, hide: i.hide });
    let old = fi.get_icons();
    if old.row_count() == float_frame::ICONS {
        for (n, icon) in icons.enumerate() {
            old.set_row_data(n, icon);
        }
    } else {
        fi.set_icons(Rc::new(VecModel::from(icons.collect::<Vec<_>>())).into());
    }
}

pub(crate) fn push_windows_frame(app: &LaptopWindow, f: &windows_frame::Frame) {
    let wi = app.global::<WindowsIntro>();
    wi.set_on(f.on);
    wi.set_dark(f.dark);
    wi.set_name(f.name);
    wi.set_ring_x(f.ring_x);
    wi.set_ring_y(f.ring_y);
    wi.set_ring_d(f.ring_d);
    wi.set_ring_opacity(f.ring_opacity);
    wi.set_fill(f.fill);
    wi.set_spin(f.spin);
    wi.set_turn(f.turn);
    wi.set_flight(f.flight);
    wi.set_page(f.page);
    wi.set_nav_y(f.nav_y);
    wi.set_nav_text(f.nav_text);
    let windows = f.windows.iter().map(|w| WindowsIntroTile { x: w.x, y: w.y, w: w.w, h: w.h, opacity: w.opacity });
    crate::model::update(wi.get_windows(), windows.collect(), |m| wi.set_windows(m));
}

/// The dashboard as it stays: nothing hidden or moved.
fn finish(laptop: &LaptopWindow, gate: &SharedGate) {
    let focus = {
        let mut g = gate.borrow_mut();
        // Timers of this run have nothing left to do.
        g.generation = g.generation.wrapping_add(1);
        g.revealed = true;
        g.frame_timer = None;
        g.preview_return_focus.take()
    };
    let beam = laptop.global::<BeamIntro>();
    beam.set_running(false);
    beam.set_frame(Default::default());
    push_float_frame(laptop, &float_frame::Frame::default());
    push_windows_frame(laptop, &windows_frame::Frame::default());
    laptop.global::<Intro>().set_stage(IntroStage::Done);
    if let Some(focus) = focus {
        laptop.global::<TvUi>().set_focused_tile(focus);
    }
}

fn begin_run(laptop: &LaptopWindow, gate: &SharedGate, max_hold_secs: u64, is_preview: bool) {
    let (run_id, skin) = {
        let mut g = gate.borrow_mut();
        g.generation = g.generation.wrapping_add(1);
        g.reveal_started = None;
        g.logo_started = None;
        g.skipped = false;
        g.frame_timer = None;
        (g.generation, g.skin)
    };

    if skin == Skin::Orbit {
        let rings = Rc::new(VecModel::from(vec![OrbitRingState::default(); SLOTS]));
        let orbit = laptop.global::<OrbitIntro>();
        orbit.set_rings(rings.clone().into());
        push_orbit_frame(&orbit, &rings, &intro_frame::frame_to(0.0, None, ORBIT_BADGE));
    } else if skin == Skin::Ps5 {
        let tiles = Rc::new(VecModel::from(vec![Ps5TileIntro::default(); ps5_frame::TILES]));
        let ps5 = laptop.global::<Ps5Intro>();
        ps5.set_tiles(tiles.clone().into());
        push_ps5_frame(&ps5, &tiles, &ps5_frame::frame(0.0, None, &ps5_frame::ROW));
    }

    let beam = laptop.global::<BeamIntro>();
    beam.set_running(skin == Skin::Beam);
    if skin == Skin::Beam { beam.set_frame(beam_frame::frame(0., None, None)); }

    // Another dashboard's startup leaves Float and Windows at rest.
    let first = if skin == Skin::Float { float_frame::frame(0.0, None, None) } else { Default::default() };
    push_float_frame(laptop, &first);
    let sports = laptop.global::<SportsSettings>().get_tab_visible();
    let first = if skin == Skin::Windows { windows_frame::frame(0.0, None, sports) } else { Default::default() };
    push_windows_frame(laptop, &first);

    let intro = laptop.global::<Intro>();
    intro.set_instant(true);
    intro.set_stage(IntroStage::Idle);
    intro.set_instant(false);

    // Give the window a brief moment to map its first frame before starting the logo.
    let weak = laptop.as_weak();
    let g = gate.clone();
    Timer::single_shot(Duration::from_millis(150), move || {
        let Some(app) = weak.upgrade() else { return };
        if g.borrow().generation != run_id {
            return;
        }
        app.global::<Intro>().set_stage(IntroStage::Logo);

        if skin == Skin::Orbit {
            let started = Instant::now();
            let weak_t = app.as_weak();
            let g_t = g.clone();
            let rings = Rc::new(VecModel::from(vec![OrbitRingState::default(); SLOTS]));
            app.global::<OrbitIntro>().set_rings(rings.clone().into());
            let timer = Timer::default();
            timer.start(TimerMode::Repeated, Duration::from_millis(16), move || {
                let Some(app) = weak_t.upgrade() else { return };
                if g_t.borrow().generation != run_id {
                    return;
                }
                let t = started.elapsed().as_secs_f32();
                let reveal_at = g_t
                    .borrow()
                    .reveal_started
                    .map(|i| i.saturating_duration_since(started).as_secs_f32());
                let f = intro_frame::frame_to(t, reveal_at, ORBIT_BADGE);
                push_orbit_frame(&app.global::<OrbitIntro>(), &rings, &f);
            });
            g.borrow_mut().frame_timer = Some(timer);
        } else if skin == Skin::Ps5 {
            let started = Instant::now();
            let weak_t = app.as_weak();
            let g_t = g.clone();
            let tiles = Rc::new(VecModel::from(vec![Ps5TileIntro::default(); ps5_frame::TILES]));
            app.global::<Ps5Intro>().set_tiles(tiles.clone().into());
            let timer = Timer::default();
            timer.start(TimerMode::Repeated, Duration::from_millis(16), move || {
                let Some(app) = weak_t.upgrade() else { return };
                if g_t.borrow().generation != run_id {
                    return;
                }
                let t = started.elapsed().as_secs_f32();
                let reveal_at = g_t
                    .borrow()
                    .reveal_started
                    .map(|i| i.saturating_duration_since(started).as_secs_f32());
                let f = ps5_frame::frame(t, reveal_at, &ps5_frame::ROW);
                push_ps5_frame(&app.global::<Ps5Intro>(), &tiles, &f);
            });
            g.borrow_mut().frame_timer = Some(timer);
        } else if matches!(skin, Skin::Float | Skin::Beam) {
            let started = Instant::now();
            g.borrow_mut().logo_started = Some(started);
            let (weak_t, g_t) = (app.as_weak(), g.clone());
            let timer = Timer::default();
            timer.start(TimerMode::Repeated, Duration::from_millis(16), move || {
                let Some(app) = weak_t.upgrade() else { return };
                let (ready, reveal) = {
                    let g = g_t.borrow();
                    if g.generation != run_id {
                        return;
                    }
                    (g.ready_ms(), g.reveal_started.map(|r| r.elapsed().as_secs_f32() * 1000.0))
                };
                let t = started.elapsed().as_secs_f32() * 1000.0;
                if skin == Skin::Beam {
                    app.global::<BeamIntro>().set_frame(beam_frame::frame(t, ready, reveal));
                } else {
                    push_float_frame(&app, &float_frame::frame(t, ready, reveal));
                }
            });
            g.borrow_mut().frame_timer = Some(timer);
        } else if skin == Skin::Windows {
            let started = Instant::now();
            let (weak_t, g_t) = (app.as_weak(), g.clone());
            let timer = Timer::default();
            timer.start(TimerMode::Repeated, Duration::from_millis(16), move || {
                let Some(app) = weak_t.upgrade() else { return };
                let reveal = {
                    let g = g_t.borrow();
                    if g.generation != run_id {
                        return;
                    }
                    g.reveal_started.map(|r| r.saturating_duration_since(started).as_secs_f32())
                };
                let sports = app.global::<SportsSettings>().get_tab_visible();
                push_windows_frame(&app, &windows_frame::frame(started.elapsed().as_secs_f32(), reveal, sports));
            });
            g.borrow_mut().frame_timer = Some(timer);
        }

        let len = g.borrow().logo_len();
        let (w2, g2) = (app.as_weak(), g.clone());
        Timer::single_shot(len, move || {
            if g2.borrow().generation != run_id {
                return;
            }
            g2.borrow_mut().logo_done = true;
            if let Some(app) = w2.upgrade() {
                try_reveal(&app, &g2);
            }
        });
    });

    if !is_preview {
        // Hold cap: reveal no matter what.
        let (weak, g) = (laptop.as_weak(), gate.clone());
        Timer::single_shot(Duration::from_secs(max_hold_secs.max(1)), move || {
            if g.borrow().generation != run_id {
                return;
            }
            g.borrow_mut().set_ready();
            if let Some(app) = weak.upgrade() {
                try_reveal(&app, &g);
            }
        });
    }
}

/// Call once the first Home data has arrived (or failed).
pub fn mark_data_ready(laptop: &LaptopWindow) {
    with_gate(|gate| {
        gate.borrow_mut().set_ready();
        try_reveal(laptop, gate);
    });
}

/// Any key or click during `logo` / `hold`; in Float, Windows and Beam also during `reveal`.
pub fn skip(laptop: &LaptopWindow) {
    with_gate(|gate| {
        if laptop.global::<Intro>().get_stage() == IntroStage::Done {
            return;
        }
        let home = {
            let mut g = gate.borrow_mut();
            g.logo_done = true;
            g.skipped = true;
            g.skin == Skin::Beam || (g.can_skip() && g.data_ready)
        };
        if home {
            return finish(laptop, gate);
        }
        try_reveal(laptop, gate);
    });
}

pub fn is_blocking_input(laptop: &LaptopWindow) -> bool {
    match laptop.global::<Intro>().get_stage() {
        IntroStage::Idle | IntroStage::Logo | IntroStage::Hold => true,
        IntroStage::Reveal => with_gate(|g| g.borrow().can_skip()).unwrap_or(false),
        IntroStage::Done => false,
    }
}

fn try_reveal(laptop: &LaptopWindow, gate: &SharedGate) {
    let (home, wait, run_id) = {
        let g = gate.borrow();
        let home = g.can_skip() && g.skipped && g.data_ready && !g.revealed;
        (home, g.settle_left(Instant::now()), g.generation)
    };
    if home {
        return finish(laptop, gate);
    }
    if let Some(wait) = wait {
        let (weak, g) = (laptop.as_weak(), gate.clone());
        Timer::single_shot(wait, move || {
            if let Some(app) = weak.upgrade()
                && g.borrow().generation == run_id
            {
                try_reveal(&app, &g);
            }
        });
        return;
    }
    let (next, reveal_len, run_id) = {
        let mut g = gate.borrow_mut();
        (g.next_stage(), g.reveal_len(), g.generation)
    };
    let Some(stage) = next else { return };
    laptop.global::<Intro>().set_stage(stage);
    if stage == IntroStage::Reveal {
        gate.borrow_mut().reveal_started = Some(Instant::now());
        let weak = laptop.as_weak();
        let g = gate.clone();
        Timer::single_shot(reveal_len, move || {
            if g.borrow().generation != run_id {
                return;
            }
            if let Some(app) = weak.upgrade() {
                finish(&app, &g);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reveal_waits_for_both_logo_and_data() {
        let mut g = IntroGate::new(Skin::Metro);
        assert_eq!(g.next_stage(), None);

        g.data_ready = true;
        assert_eq!(g.next_stage(), None, "must not reveal before logo_done");

        g.logo_done = true;
        assert_eq!(g.next_stage(), Some(IntroStage::Reveal));
        assert!(g.revealed);
        assert_eq!(g.next_stage(), None, "already revealed");
    }

    #[test]
    fn logo_done_before_data_enters_hold_then_reveals_on_data_or_cap() {
        let mut g = IntroGate::new(Skin::Metro);
        g.logo_done = true;
        assert_eq!(g.next_stage(), Some(IntroStage::Hold));
        assert!(!g.revealed);

        g.data_ready = true;
        assert_eq!(g.next_stage(), Some(IntroStage::Reveal));
        assert!(g.revealed);
    }

    #[test]
    fn skip_before_data_goes_to_hold() {
        let mut g = IntroGate::new(Skin::Metro);
        // Simulate skip: logo_done = true while data_ready = false
        g.logo_done = true;
        assert_eq!(g.next_stage(), Some(IntroStage::Hold));
    }

    #[test]
    fn lengths_match_spec() {
        let metro = IntroGate::new(Skin::Metro);
        assert_eq!(metro.logo_len(), Duration::from_millis(1300));
        assert_eq!(metro.reveal_len(), Duration::from_millis(1000));

        let float = IntroGate::new(Skin::Float);
        assert_eq!(float.logo_len(), Duration::from_millis(2000));
        assert_eq!(float.reveal_len(), Duration::from_millis(3700));

        let windows = IntroGate::new(Skin::Windows);
        assert_eq!(windows.logo_len(), Duration::from_millis(1300));
        assert_eq!(windows.reveal_len(), Duration::from_millis(2100));
    }

    #[test]
    fn float_folds_only_when_the_bar_is_full() {
        let start = Instant::now();
        let ms = |n| start + Duration::from_millis(n);
        let mut g = IntroGate::new(Skin::Float);
        g.logo_started = Some(start);
        g.logo_done = true;
        assert_eq!(g.settle_left(ms(5000)), None, "still holding");
        // Data after the bar stopped to wait: 200 ms more.
        g.data_ready = true;
        g.ready_at = Some(ms(5000));
        assert!(g.settle_left(ms(5000)).is_some_and(|d| (199..=201).contains(&d.as_millis())));
        assert_eq!(g.settle_left(ms(5210)), None);
        // Data early: the bar was full before the logo ended.
        g.ready_at = Some(ms(300));
        assert_eq!(g.settle_left(ms(2000)), None);
        // Other dashboards reveal at once.
        g.ready_at = Some(ms(5000));
        g.skin = Skin::Metro;
        assert_eq!(g.settle_left(ms(5000)), None);
    }
}
