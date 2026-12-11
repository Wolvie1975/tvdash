//! Game controller support for the TV layout (docs/tvdash-gamepad-support.md).
//!
//! A controller makes the same nav keys the remote and keyboard already send, so every
//! UI's focus tables in `tv_nav` work unchanged. This file holds the pure pieces: the
//! button map, the stick deadzone, held-direction repeat and pad identification. They
//! take the time as an argument, so tests need no clock and no controller.
//!
//! [`spawn`] starts the reader thread: it reads every pad with gilrs (evdev, whatever
//! window has focus), skips Steam's virtual pad, and hands buttons and held directions to
//! the Slint event loop, where [`handle`] maps them and calls `tv_nav::key` with the same
//! key text the remote sends. While a streaming app is open only Guide acts (spec §5).

use std::{
    collections::HashSet,
    sync::Arc,
    time::{Duration, Instant},
};

use slint::{ComponentHandle, SharedString, platform::Key};
use tracing::{debug, info, warn};
use tvdash_core::config::InputConfig;

use crate::{Dash, LaptopWindow, TickerState, TvUi};

/// A nav direction.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dir {
    Up,
    Down,
    Left,
    Right,
}

/// Controller buttons, named like gilrs' (`gilrs::Button`) so the reader maps them 1:1.
/// Positional names: South = A / Cross, East = B / Circle, West = X / Square,
/// North = Y / Triangle. LeftTrigger = LB / L1, LeftTrigger2 = LT / L2.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PadButton {
    South,
    East,
    West,
    North,
    LeftTrigger,
    RightTrigger,
    LeftTrigger2,
    RightTrigger2,
    Select,
    Start,
    Mode,
    LeftThumb,
    RightThumb,
    DPadUp,
    DPadDown,
    DPadLeft,
    DPadRight,
    Other,
}

/// The face / menu buttons a controller-first UI (Blueprint) can claim (spec §7a).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Secondary {
    X,
    Y,
    Menu,
}

/// What a button press asks tvdash to do.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PadAction {
    /// An arrow key.
    Key(Dir),
    /// OK (Enter).
    Ok,
    /// Back (Escape).
    Back,
    /// Back to tvdash: the F12 / `tvdash --home` path (stops what's on the TV).
    Home,
    PrevTab,
    NextTab,
    /// Player −10 s (`Dash.transport("back")`, like the HUD's ⏪).
    SeekBack,
    /// Player +30 s (`Dash.transport("forward")`, like the HUD's ⏩).
    SeekFwd,
    /// Toggle the ticker (the `[ticker] key`, default F8).
    Ticker,
    /// Open the player HUD.
    Hud,
    /// Offer X / Y / Start to the page first (`tv_nav::secondary`); if it declines,
    /// use [`secondary_fallback`].
    Secondary(Secondary),
}

/// Map a button press to an action (spec §2). D-pad presses return `None` here: the
/// D-pad is a held direction and goes through [`Repeater`] (see [`dpad_dir`]).
pub fn map_button(button: PadButton, video_playing: bool) -> Option<PadAction> {
    use PadButton as B;
    Some(match button {
        B::South => PadAction::Ok,
        B::East => PadAction::Back,
        B::Mode => PadAction::Home,
        B::LeftTrigger => PadAction::PrevTab,
        B::RightTrigger => PadAction::NextTab,
        B::LeftTrigger2 if video_playing => PadAction::SeekBack,
        B::RightTrigger2 if video_playing => PadAction::SeekFwd,
        B::West => PadAction::Secondary(Secondary::X),
        B::North => PadAction::Secondary(Secondary::Y),
        B::Start => PadAction::Secondary(Secondary::Menu),
        _ => return None,
    })
}

/// What X / Y / Start do when the page has no secondary action of its own.
pub fn secondary_fallback(sec: Secondary, video_playing: bool) -> Option<PadAction> {
    match sec {
        Secondary::Y if video_playing => Some(PadAction::Ticker),
        Secondary::Menu if video_playing => Some(PadAction::Hud),
        _ => None,
    }
}

/// The direction a D-pad button holds, if it is one.
pub fn dpad_dir(button: PadButton) -> Option<Dir> {
    match button {
        PadButton::DPadUp => Some(Dir::Up),
        PadButton::DPadDown => Some(Dir::Down),
        PadButton::DPadLeft => Some(Dir::Left),
        PadButton::DPadRight => Some(Dir::Right),
        _ => None,
    }
}

/// Stick position → held direction. The larger axis wins (diagonals pick one direction)
/// and must be past `deadzone`. gilrs' Y axis is +up.
pub fn stick_dir(x: f32, y: f32, deadzone: f32) -> Option<Dir> {
    if !x.is_finite() || !y.is_finite() {
        return None;
    }
    if x.abs() >= y.abs() {
        if x.abs() < deadzone {
            None
        } else if x > 0.0 {
            Some(Dir::Right)
        } else {
            Some(Dir::Left)
        }
    } else if y.abs() < deadzone {
        None
    } else if y > 0.0 {
        Some(Dir::Up)
    } else {
        Some(Dir::Down)
    }
}

/// The direction to act on: the D-pad wins over the stick when both are held.
pub fn held_dir(dpad: Option<Dir>, stick: Option<Dir>) -> Option<Dir> {
    dpad.or(stick)
}

/// Turns "which direction is held right now" into key presses with repeat, like a held
/// key: a new direction fires at once, again after `first`, then every `rate`.
#[derive(Debug)]
pub struct Repeater {
    held: Option<Dir>,
    next_at: Option<Instant>,
    first: Duration,
    rate: Duration,
}

impl Repeater {
    pub fn new(first: Duration, rate: Duration) -> Self {
        Self { held: None, next_at: None, first, rate }
    }

    /// Call on every input change and on every tick. Returns a direction to send, if one
    /// is due. `None` (nothing held) clears it.
    pub fn update(&mut self, held: Option<Dir>, now: Instant) -> Option<Dir> {
        let Some(dir) = held else {
            self.held = None;
            self.next_at = None;
            return None;
        };
        if self.held != Some(dir) {
            self.held = Some(dir);
            self.next_at = Some(now + self.first);
            return Some(dir);
        }
        match self.next_at {
            Some(at) if now >= at => {
                // Step from the due time, not `now`, so a late tick doesn't slow the rate;
                // but never queue up a burst after a long stall.
                let mut next = at + self.rate;
                if next <= now {
                    next = now + self.rate;
                }
                self.next_at = Some(next);
                Some(dir)
            }
            _ => None,
        }
    }
}

/// USB vendor ids.
const VENDOR_SONY: u16 = 0x054c;
const VENDOR_VALVE: u16 = 0x28de;

/// Pads to ignore entirely: Steam Input's virtual pad (and the Steam Controller), which
/// would repeat every press of the real pad while Steam runs.
pub fn is_ignored_pad(vendor: Option<u16>) -> bool {
    vendor == Some(VENDOR_VALVE)
}

/// Button-prompt style for `TvUi.pad-kind`: "ps" for Sony pads, otherwise "xbox".
pub fn pad_kind(vendor: Option<u16>) -> &'static str {
    if vendor == Some(VENDOR_SONY) { "ps" } else { "xbox" }
}

impl From<gilrs::Button> for PadButton {
    fn from(b: gilrs::Button) -> Self {
        use gilrs::Button as G;
        match b {
            G::South => Self::South,
            G::East => Self::East,
            G::West => Self::West,
            G::North => Self::North,
            G::LeftTrigger => Self::LeftTrigger,
            G::RightTrigger => Self::RightTrigger,
            G::LeftTrigger2 => Self::LeftTrigger2,
            G::RightTrigger2 => Self::RightTrigger2,
            G::Select => Self::Select,
            G::Start => Self::Start,
            G::Mode => Self::Mode,
            G::LeftThumb => Self::LeftThumb,
            G::RightThumb => Self::RightThumb,
            G::DPadUp => Self::DPadUp,
            G::DPadDown => Self::DPadDown,
            G::DPadLeft => Self::DPadLeft,
            G::DPadRight => Self::DPadRight,
            _ => Self::Other,
        }
    }
}

/// What the reader thread hands to the UI thread.
enum PadInput {
    Button(PadButton),
    Dir(Dir),
    /// A pad connected (`toast` false for pads already there at start-up).
    Connected { name: String, toast: bool, kind: &'static str, first_name: String },
    /// A pad went away; `kind` / `first_name` describe the pads left ("none" if none).
    Disconnected { kind: &'static str, first_name: String },
}

/// Start reading controllers (TV layout, `[input] gamepad = true`). `on_home` is the
/// F12 / `tvdash --home` path; Guide calls it from this thread.
pub fn spawn(laptop: slint::Weak<LaptopWindow>, cfg: &InputConfig, on_home: impl Fn() + Send + 'static) {
    let deadzone = cfg.deadzone();
    let (first, rate) = (cfg.repeat_delay(), cfg.repeat_rate());
    let spawned = std::thread::Builder::new().name("gamepad".into()).spawn(move || {
        let mut gilrs = match gilrs::Gilrs::new() {
            Ok(g) => g,
            Err(e) => {
                warn!(error = %e, "gamepad: gilrs init failed; controller support off");
                return;
            }
        };
        let send = |input: PadInput| {
            let weak = laptop.clone();
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(l) = weak.upgrade() {
                    handle(&l, input);
                }
            });
        };

        // Pads already plugged in: no toast, but the UI learns what's connected.
        let mut at_start: HashSet<gilrs::GamepadId> = HashSet::new();
        for (id, pad) in gilrs.gamepads() {
            if !is_ignored_pad(pad.vendor_id()) {
                info!(name = pad.name(), "gamepad: connected at start-up");
                at_start.insert(id);
            }
        }
        if let Some((kind, name)) = first_pad(&gilrs) {
            send(PadInput::Connected { name: name.clone(), toast: false, kind, first_name: name });
        }

        let mut rep = Repeater::new(first, rate);
        loop {
            // Wake at least every 30 ms so held directions can repeat.
            // (Events from ignored pads fall through, so the repeat check below still runs.)
            if let Some(ev) = gilrs.next_event_blocking(Some(Duration::from_millis(30)))
                && !is_ignored_pad(gilrs.gamepad(ev.id).vendor_id())
            {
                let pad = gilrs.gamepad(ev.id);
                match ev.event {
                    gilrs::EventType::ButtonPressed(raw, code) => {
                        let b = PadButton::from(raw);
                        debug!(?raw, ?code, mapped = ?b, "gamepad: button");
                        if b == PadButton::Mode {
                            on_home();
                        } else if dpad_dir(b).is_none() {
                            send(PadInput::Button(b));
                        }
                    }
                    gilrs::EventType::Connected => {
                        let name = pad.name().to_owned();
                        let toast = !at_start.remove(&ev.id);
                        info!(name = %name, "gamepad: connected");
                        let (kind, first_name) = first_pad(&gilrs).unwrap_or(("none", String::new()));
                        send(PadInput::Connected { name, toast, kind, first_name });
                    }
                    gilrs::EventType::Disconnected => {
                        info!(name = pad.name(), "gamepad: disconnected");
                        at_start.remove(&ev.id);
                        let (kind, first_name) = first_pad(&gilrs).unwrap_or(("none", String::new()));
                        send(PadInput::Disconnected { kind, first_name });
                    }
                    _ => {}
                }
            }

            // Held direction across all pads: D-pad first, then the left stick.
            let mut dpad = None;
            let mut stick = None;
            for (_, pad) in gilrs.gamepads() {
                if is_ignored_pad(pad.vendor_id()) {
                    continue;
                }
                dpad = dpad.or_else(|| {
                    [gilrs::Button::DPadUp, gilrs::Button::DPadDown, gilrs::Button::DPadLeft, gilrs::Button::DPadRight]
                        .into_iter()
                        .find(|&b| pad.is_pressed(b))
                        .and_then(|b| dpad_dir(b.into()))
                });
                stick = stick.or_else(|| {
                    stick_dir(pad.value(gilrs::Axis::LeftStickX), pad.value(gilrs::Axis::LeftStickY), deadzone)
                });
            }
            if let Some(d) = rep.update(held_dir(dpad, stick), Instant::now()) {
                debug!(?d, from_dpad = dpad.is_some(), "gamepad: direction");
                send(PadInput::Dir(d));
            }
        }
    });
    if let Err(e) = spawned {
        warn!(error = %e, "gamepad: couldn't start the reader thread");
    }
}

/// Kind and name of the first connected pad we listen to.
fn first_pad(gilrs: &gilrs::Gilrs) -> Option<(&'static str, String)> {
    gilrs
        .gamepads()
        .find(|(_, p)| !is_ignored_pad(p.vendor_id()))
        .map(|(_, p)| (pad_kind(p.vendor_id()), p.name().to_owned()))
}

/// On the UI thread: turn pad input into the remote's keys and actions.
fn handle(l: &LaptopWindow, input: PadInput) {
    let tv = l.global::<TvUi>();
    match input {
        PadInput::Connected { name, toast, kind, first_name } => {
            tv.set_pad_kind(kind.into());
            tv.set_pad_name(first_name.into());
            if toast {
                crate::bridge::toast(l, &format!("Controller connected · {name}"));
            }
        }
        PadInput::Disconnected { kind, first_name } => {
            tv.set_pad_kind(kind.into());
            tv.set_pad_name(first_name.into());
            crate::bridge::toast(l, "Controller disconnected");
        }
        // While a streaming app is open, the site may read the pad itself (spec §5).
        _ if crate::bridge::browser_open() => debug!("gamepad: ignored, a streaming app is open"),
        PadInput::Dir(d) => act(l, PadAction::Key(d)),
        PadInput::Button(b) => {
            let video = tv.get_video_on() && tv.get_video_full();
            if let Some(a) = map_button(b, video) {
                act(l, a);
            }
        }
    }
}

fn act(l: &LaptopWindow, a: PadAction) {
    let tv = l.global::<TvUi>();
    let video = tv.get_video_on() && tv.get_video_full();
    let key = |k: Key| {
        let handled = crate::tv_nav::key(l, SharedString::from(k).as_str());
        debug!(action = ?a, handled, "gamepad: key sent");
    };
    match a {
        PadAction::Key(Dir::Up) => key(Key::UpArrow),
        PadAction::Key(Dir::Down) => key(Key::DownArrow),
        PadAction::Key(Dir::Left) => key(Key::LeftArrow),
        PadAction::Key(Dir::Right) => key(Key::RightArrow),
        PadAction::Ok => key(Key::Return),
        PadAction::Back => key(Key::Escape),
        PadAction::PrevTab => key(Key::PageUp),
        PadAction::NextTab => key(Key::PageDown),
        // Guide is handled on the reader thread (it may need to raise the window).
        PadAction::Home => {}
        PadAction::SeekBack => l.global::<Dash>().invoke_transport("back".into()),
        PadAction::SeekFwd => l.global::<Dash>().invoke_transport("forward".into()),
        PadAction::Ticker => {
            let t = l.global::<TickerState>();
            if t.get_available() {
                t.invoke_toggle();
            }
        }
        // Same as OK with the HUD closed.
        PadAction::Hud => {
            if !tv.get_hud_open() {
                key(Key::Return);
            }
        }
        PadAction::Secondary(s) => {
            if !crate::tv_nav::secondary(l, s)
                && let Some(f) = secondary_fallback(s, video)
            {
                act(l, f);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn button_map() {
        use PadButton as B;
        for playing in [false, true] {
            assert_eq!(map_button(B::South, playing), Some(PadAction::Ok));
            assert_eq!(map_button(B::East, playing), Some(PadAction::Back));
            assert_eq!(map_button(B::Mode, playing), Some(PadAction::Home));
            assert_eq!(map_button(B::LeftTrigger, playing), Some(PadAction::PrevTab));
            assert_eq!(map_button(B::RightTrigger, playing), Some(PadAction::NextTab));
            assert_eq!(map_button(B::West, playing), Some(PadAction::Secondary(Secondary::X)));
            assert_eq!(map_button(B::North, playing), Some(PadAction::Secondary(Secondary::Y)));
            assert_eq!(map_button(B::Start, playing), Some(PadAction::Secondary(Secondary::Menu)));
            assert_eq!(map_button(B::Select, playing), None);
            assert_eq!(map_button(B::DPadUp, playing), None);
        }
        assert_eq!(map_button(B::LeftTrigger2, true), Some(PadAction::SeekBack));
        assert_eq!(map_button(B::RightTrigger2, true), Some(PadAction::SeekFwd));
        assert_eq!(map_button(B::LeftTrigger2, false), None);
        assert_eq!(map_button(B::RightTrigger2, false), None);
    }

    #[test]
    fn secondary_fallbacks() {
        assert_eq!(secondary_fallback(Secondary::Y, true), Some(PadAction::Ticker));
        assert_eq!(secondary_fallback(Secondary::Y, false), None);
        assert_eq!(secondary_fallback(Secondary::Menu, true), Some(PadAction::Hud));
        assert_eq!(secondary_fallback(Secondary::Menu, false), None);
        assert_eq!(secondary_fallback(Secondary::X, true), None);
        assert_eq!(secondary_fallback(Secondary::X, false), None);
    }

    #[test]
    fn dpad_directions() {
        assert_eq!(dpad_dir(PadButton::DPadUp), Some(Dir::Up));
        assert_eq!(dpad_dir(PadButton::DPadDown), Some(Dir::Down));
        assert_eq!(dpad_dir(PadButton::DPadLeft), Some(Dir::Left));
        assert_eq!(dpad_dir(PadButton::DPadRight), Some(Dir::Right));
        assert_eq!(dpad_dir(PadButton::South), None);
        assert_eq!(held_dir(Some(Dir::Up), Some(Dir::Left)), Some(Dir::Up));
        assert_eq!(held_dir(None, Some(Dir::Left)), Some(Dir::Left));
    }

    #[test]
    fn stick_deadzone_and_axes() {
        assert_eq!(stick_dir(0.3, -0.2, 0.5), None);
        assert_eq!(stick_dir(0.9, 0.2, 0.5), Some(Dir::Right));
        assert_eq!(stick_dir(-0.6, 0.1, 0.5), Some(Dir::Left));
        assert_eq!(stick_dir(0.1, -0.8, 0.5), Some(Dir::Down)); // gilrs Y is +up
        assert_eq!(stick_dir(0.1, 0.8, 0.5), Some(Dir::Up));
        assert_eq!(stick_dir(0.7, -0.6, 0.5), Some(Dir::Right)); // diagonal: larger axis
        assert_eq!(stick_dir(-0.55, 0.8, 0.5), Some(Dir::Up));
        assert_eq!(stick_dir(f32::NAN, 0.9, 0.5), None);
    }

    #[test]
    fn repeater_timing() {
        let t0 = Instant::now();
        let ms = |n: u64| t0 + Duration::from_millis(n);
        let mut r = Repeater::new(Duration::from_millis(400), Duration::from_millis(120));

        assert_eq!(r.update(None, t0), None);
        assert_eq!(r.update(Some(Dir::Down), t0), Some(Dir::Down)); // fires at once
        assert_eq!(r.update(Some(Dir::Down), ms(30)), None);
        assert_eq!(r.update(Some(Dir::Down), ms(399)), None);
        assert_eq!(r.update(Some(Dir::Down), ms(400)), Some(Dir::Down));
        assert_eq!(r.update(Some(Dir::Down), ms(519)), None);
        assert_eq!(r.update(Some(Dir::Down), ms(520)), Some(Dir::Down));
        assert_eq!(r.update(Some(Dir::Down), ms(640)), Some(Dir::Down));

        // Changing direction fires at once and restarts the wait.
        assert_eq!(r.update(Some(Dir::Left), ms(650)), Some(Dir::Left));
        assert_eq!(r.update(Some(Dir::Left), ms(1049)), None);
        assert_eq!(r.update(Some(Dir::Left), ms(1050)), Some(Dir::Left));

        // Letting go resets; pressing the same direction again fires at once.
        assert_eq!(r.update(None, ms(1060)), None);
        assert_eq!(r.update(Some(Dir::Left), ms(1070)), Some(Dir::Left));
        assert_eq!(r.update(Some(Dir::Left), ms(1100)), None);
    }

    #[test]
    fn repeater_does_not_burst_after_a_stall() {
        let t0 = Instant::now();
        let ms = |n: u64| t0 + Duration::from_millis(n);
        let mut r = Repeater::new(Duration::from_millis(400), Duration::from_millis(120));
        r.update(Some(Dir::Up), t0);
        assert_eq!(r.update(Some(Dir::Up), ms(2000)), Some(Dir::Up));
        assert_eq!(r.update(Some(Dir::Up), ms(2010)), None);
        assert_eq!(r.update(Some(Dir::Up), ms(2120)), Some(Dir::Up));
    }

    #[test]
    fn pad_identification() {
        assert!(is_ignored_pad(Some(0x28de)));
        assert!(!is_ignored_pad(Some(0x045e))); // Microsoft
        assert!(!is_ignored_pad(Some(0x054c))); // Sony
        assert!(!is_ignored_pad(None));
        assert_eq!(pad_kind(Some(0x054c)), "ps");
        assert_eq!(pad_kind(Some(0x045e)), "xbox");
        assert_eq!(pad_kind(None), "xbox");
    }
}
