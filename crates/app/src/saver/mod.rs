//! The Plex screensavers: Now showing, Guess the movie, Stack, Bounce, Redacted,
//! Which came first?, and Common thread.
//! See `docs/new-screensaver/screensavers-build-spec.md` and
//! `docs/trivia-screensavers/trivia-screensavers-build-spec.md`.
//!
//! Nothing runs while the screensaver is closed: timers start in [`start`] and
//! are dropped (along with saver images) in [`stop`], which fires from a single
//! `changed` handler on `LaptopWindow` whenever ambient closes.

#[allow(dead_code)] // `bounce::corner` is tested in `bounce.rs`; plain Bounce only reads x/y
pub mod bounce;
pub mod first;
mod first_ui;
pub mod guess;
mod guess_ui;
pub mod marquee;
mod now_showing;
pub mod redact;
mod redact_ui;
pub mod stack;
mod stack_ui;
pub mod thread;
mod thread_ui;
#[cfg(test)]
mod tests;

use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::time::{Duration, Instant};

use chrono::NaiveDate;
use slint::{ComponentHandle, Image, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, Timer, TimerMode, VecModel};
use tokio::sync::mpsc::UnboundedSender;
use tvdash_core::Command;
use tvdash_core::models::{MediaItem, RgbaImage};

use crate::{
    ClockFace, LaptopWindow, Saver, SaverClockCell, SaverClueCard, SaverEvidence, SaverFirstFilm, SaverGuessTile,
    SaverPosterCase, SaverRedactLine, SaverStackCell, SaverThreadFilm,
};

use first_ui::*;
use guess_ui::*;
use now_showing::*;
use redact_ui::*;
use stack_ui::*;
use thread_ui::*;

/// Grace period after opening during which pointer move / click won't close the screensaver.
const WAKE_GRACE: Duration = Duration::from_secs(1);

/// Refresh the random movie pool every 60 minutes (spec §3.1).
const POOL_REFRESH: Duration = Duration::from_secs(60 * 60);

/// Remember the last 200 movies shown in Guess / First / Redacted this session (spec §3.1).
const SEEN_CAP: usize = 200;

/// Pool sizes requested from Plex per face.
const POOL_SIZE_DEFAULT: usize = 40;

const POOL_SIZE_THREAD: usize = 120;

/// Remember the last 30 Common thread values used tonight (spec §6).
const THREAD_SEEN_CAP: usize = 30;

/// Max pool reloads for Common thread before showing the waiting gallery.
const THREAD_MAX_RETRIES: u32 = 3;

/// Bounce logo box (560 × 262) travel range across 1920 × 1080 (spec §6.2).
const BOUNCE_MAX_X: f64 = 1920.0 - 560.0;

const BOUNCE_MAX_Y: f64 = 1080.0 - 262.0;

/// Snapshot of already-loaded data for **A · Now showing**.
#[derive(Default)]
pub struct NowShowingData {
    pub server_name: String,
    pub up_next: Option<MediaItem>,
    pub just_added: Vec<(MediaItem, Option<Image>)>,
    pub start_watching: Vec<(MediaItem, Option<Image>)>,
}

#[derive(Clone)]
struct MarqueeSlide {
    item: MediaItem,
    duration_secs: u32,
}

#[derive(Debug, Clone, PartialEq)]
struct RenderedSlide {
    title: String,
    title_px: f32,
    line2: String,
    line3: String,
    booth_top: String,
    booth_mid: String,
    booth_bot: String,
}

struct GuessArt {
    backdrop: Image,
    mosaics: [Image; 4],
}

struct GuessSlot {
    item: MediaItem,
    art: Option<GuessArt>,
}

struct RedactRound {
    item: MediaItem,
    file: redact::File,
    lines: Vec<Vec<redact::Span>>,
    secs: u32,
}

struct FirstRound {
    left: MediaItem,
    right: MediaItem,
    secs: u32,
}

struct ThreadRound {
    films: [MediaItem; 3],
    hints: [String; 3],
    answer: String,
    secs: u32,
}

struct SaverRuntime {
    cmd_tx: Option<UnboundedSender<Command>>,
    active: bool,
    generation: u64,
    face: String,
    opened_at: Option<Instant>,
    timers: Vec<Timer>,
    fade_timer: Option<Timer>,

    // Shared pool (kept separate from Library posters/backdrops)
    pool: Vec<MediaItem>,
    pending_pool: Option<Vec<MediaItem>>,
    failed_art_ids: HashSet<String>,

    // A · Now showing
    bulb_phase: i32,
    ns_slides: Vec<MarqueeSlide>,
    ns_idx: usize,
    ns_elapsed_secs: u32,
    ns_cases: Rc<VecModel<SaverPosterCase>>,

    // B · Guess the movie
    seen_guess: VecDeque<String>,
    guess_current: Option<GuessSlot>,
    guess_next: Option<GuessSlot>,
    guess_secs: u32,
    guess_waiting_next: bool,
    guess_tiles: Rc<VecModel<SaverGuessTile>>,
    guess_clues: Rc<VecModel<SaverClueCard>>,
    guess_last_sharpness: Option<u32>,
    guess_last_heading: String,
    guess_last_countdown: String,

    // C · Stack
    stack_posters: HashMap<String, (Image, u32, u32)>,
    stack_game: Option<stack::Game>,
    stack_clear_hold: u8,
    stack_game_rows_counted: u32,
    stack_rows_total: u32,
    stack_rows_date: Option<NaiveDate>,
    stack_clock_cells: Rc<VecModel<SaverClockCell>>,
    stack_cells: Rc<VecModel<SaverStackCell>>,
    stack_clear_rows: Rc<VecModel<i32>>,

    // D · Bounce
    bounce_origin: Option<Instant>,
    bounce_t0: f64,

    // Shared small poster cache for trivia faces (evicted to current round only).
    trivia_posters: HashMap<String, Image>,

    // E · Redacted
    seen_redact: VecDeque<String>,
    redact_round: Option<RedactRound>,
    redact_lines: Rc<VecModel<SaverRedactLine>>,
    redact_evidence: Rc<VecModel<SaverEvidence>>,

    // F · Which came first?
    seen_first: VecDeque<String>,
    first_round: Option<FirstRound>,
    first_round_num: usize,

    // G · Common thread
    seen_thread: VecDeque<String>,
    thread_round: Option<ThreadRound>,
    thread_films: Rc<VecModel<SaverThreadFilm>>,
    thread_retries: u32,

    // Last-written shared strings so we only update Slint when text changes (spec §9).
    last_time: String,
    last_ampm: String,
    last_date: String,
    last_weather: String,
    last_server: String,
}

impl SaverRuntime {
    fn new() -> Self {
        let empty_cases = (0..4)
            .map(|i| SaverPosterCase {
                label: if i < 2 { "Just added" } else { "Start watching" }.into(),
                has_poster: false,
                poster: Image::default(),
            })
            .collect::<Vec<_>>();
        let empty_clues = default_clue_cards();
        Self {
            cmd_tx: None,
            active: false,
            generation: 0,
            face: String::new(),
            opened_at: None,
            timers: Vec::new(),
            fade_timer: None,
            pool: Vec::new(),
            pending_pool: None,
            failed_art_ids: HashSet::new(),
            bulb_phase: 0,
            ns_slides: Vec::new(),
            ns_idx: 0,
            ns_elapsed_secs: 0,
            ns_cases: Rc::new(VecModel::from(empty_cases)),
            seen_guess: VecDeque::new(),
            guess_current: None,
            guess_next: None,
            guess_secs: 0,
            guess_waiting_next: false,
            guess_tiles: Rc::new(VecModel::default()),
            guess_clues: Rc::new(VecModel::from(empty_clues)),
            guess_last_sharpness: None,
            guess_last_heading: String::new(),
            guess_last_countdown: String::new(),
            stack_posters: HashMap::new(),
            stack_game: None,
            stack_clear_hold: 0,
            stack_game_rows_counted: 0,
            stack_rows_total: 0,
            stack_rows_date: None,
            stack_clock_cells: Rc::new(VecModel::default()),
            stack_cells: Rc::new(VecModel::default()),
            stack_clear_rows: Rc::new(VecModel::default()),
            bounce_origin: None,
            bounce_t0: 0.0,
            trivia_posters: HashMap::new(),
            seen_redact: VecDeque::new(),
            redact_round: None,
            redact_lines: Rc::new(VecModel::default()),
            redact_evidence: Rc::new(VecModel::default()),
            seen_first: VecDeque::new(),
            first_round: None,
            first_round_num: 0,
            seen_thread: VecDeque::new(),
            thread_round: None,
            thread_films: Rc::new(VecModel::default()),
            thread_retries: 0,
            last_time: String::new(),
            last_ampm: String::new(),
            last_date: String::new(),
            last_weather: String::new(),
            last_server: String::new(),
        }
    }

    fn send(&self, cmd: Command) {
        if let Some(tx) = &self.cmd_tx {
            let _ = tx.send(cmd);
        }
    }

    fn remember_guess(&mut self, id: &str) {
        if self.seen_guess.iter().any(|x| x == id) {
            return;
        }
        if self.seen_guess.len() >= SEEN_CAP {
            self.seen_guess.pop_front();
        }
        self.seen_guess.push_back(id.to_string());
    }
}

fn default_clue_cards() -> Vec<SaverClueCard> {
    ["Year", "Genre", "Length", "Rated", "Starring"]
        .into_iter()
        .map(|label| SaverClueCard { label: label.into(), value: "?".into(), turned: false })
        .collect()
}

thread_local! {
    static RT: RefCell<SaverRuntime> = RefCell::new(SaverRuntime::new());
}

/// Provide the controller command channel (called once in `callbacks::wire`).
pub fn set_cmd_tx(tx: UnboundedSender<Command>) {
    RT.with_borrow_mut(|rt| rt.cmd_tx = Some(tx));
}

/// Start the active screensaver. Called from `bridge::start_ambient`.
pub fn start(laptop: &LaptopWindow, ns: NowShowingData) {
    stop(laptop);

    let face = laptop.global::<ClockFace>().get_face().to_string();
    let saver = laptop.global::<Saver>();

    let (
        generation,
        slides_count,
        cases_model,
        tiles_model,
        clues_model,
        stack_clock_model,
        stack_cells_model,
        stack_clear_model,
    ) = RT.with_borrow_mut(|rt| {
        rt.active = true;
        rt.generation = rt.generation.wrapping_add(1);
        rt.face = face.clone();
        rt.opened_at = Some(Instant::now());
        rt.bulb_phase = 0;
        rt.ns_idx = 0;
        rt.ns_elapsed_secs = 0;

        // Shared server name
        if rt.last_server != ns.server_name {
            rt.last_server = ns.server_name.clone();
            saver.set_server_name(ns.server_name.as_str().into());
        }

        // Poster cases (2 Just added + 2 Start watching)
        for slot in 0..4 {
            let (label, entry) = if slot < 2 {
                ("Just added", ns.just_added.get(slot))
            } else {
                ("Start watching", ns.start_watching.get(slot - 2))
            };
            let poster = entry.and_then(|(_, img)| img.clone());
            rt.ns_cases.set_row_data(
                slot,
                SaverPosterCase {
                    label: label.into(),
                    has_poster: poster.is_some(),
                    poster: poster.unwrap_or_default(),
                },
            );
        }

        // Marquee rotation: Up Next (60 s), then each of the two Just added movies (30 s).
        rt.ns_slides.clear();
        if let Some(up) = ns.up_next {
            rt.ns_slides.push(MarqueeSlide { item: up, duration_secs: 60 });
        }
        for (movie, _) in ns.just_added.into_iter().take(2) {
            rt.ns_slides.push(MarqueeSlide { item: movie, duration_secs: 30 });
        }

        (
            rt.generation,
            rt.ns_slides.len(),
            rt.ns_cases.clone(),
            rt.guess_tiles.clone(),
            rt.guess_clues.clone(),
            rt.stack_clock_cells.clone(),
            rt.stack_cells.clone(),
            rt.stack_clear_rows.clone(),
        )
    });

    saver.set_active_face(face.as_str().into());
    saver.set_ns_cases(ModelRc::from(cases_model));
    saver.set_bulb_phase(0);
    saver.set_ns_board_opacity(1.0);
    saver.set_guess_tiles(ModelRc::from(tiles_model));
    saver.set_guess_clues(ModelRc::from(clues_model));
    saver.set_stack_clock_cells(ModelRc::from(stack_clock_model));
    saver.set_stack_cells(ModelRc::from(stack_cells_model));
    saver.set_stack_clear_rows(ModelRc::from(stack_clear_model));

    refresh_shared(laptop);

    match face.as_str() {
        "now-showing" => {
            if slides_count == 0 {
                // Plex offline / no Up Next or Just added: fall back to Bounce (§3.2).
                activate_bounce(laptop);
            } else {
                activate_now_showing(laptop, slides_count);
            }
        }
        "guess" => {
            reset_guess_ui(laptop);
            RT.with_borrow(|rt| rt.send(Command::LoadSaverPool { generation, size: POOL_SIZE_DEFAULT }));

            // 1 s Guess round timer
            let tick_timer = Timer::default();
            let weak = laptop.as_weak();
            tick_timer.start(TimerMode::Repeated, Duration::from_secs(1), move || {
                let Some(l) = weak.upgrade() else { return };
                tick_guess(&l);
            });

            // 60 min pool refresh timer
            let pool_timer = Timer::default();
            pool_timer.start(TimerMode::Repeated, POOL_REFRESH, move || {
                RT.with_borrow(|rt| {
                    if rt.active && rt.generation == generation {
                        rt.send(Command::LoadSaverPool { generation, size: POOL_SIZE_DEFAULT });
                    }
                });
            });

            RT.with_borrow_mut(|rt| rt.timers = vec![tick_timer, pool_timer]);
        }
        "stack" => {
            reset_stack_ui(laptop);
            refresh_stack_clock_and_rows(laptop);
            RT.with_borrow(|rt| rt.send(Command::LoadSaverPool { generation, size: POOL_SIZE_DEFAULT }));

            // 400 ms step timer (no animation between steps, spec §6.1)
            let step_timer = Timer::default();
            let weak = laptop.as_weak();
            step_timer.start(TimerMode::Repeated, Duration::from_millis(400), move || {
                let Some(l) = weak.upgrade() else { return };
                step_stack(&l);
            });

            // 60 min pool refresh timer
            let pool_timer = Timer::default();
            pool_timer.start(TimerMode::Repeated, POOL_REFRESH, move || {
                RT.with_borrow(|rt| {
                    if rt.active && rt.generation == generation {
                        rt.send(Command::LoadSaverPool { generation, size: POOL_SIZE_DEFAULT });
                    }
                });
            });

            RT.with_borrow_mut(|rt| rt.timers = vec![step_timer, pool_timer]);
        }
        "bounce" => {
            activate_bounce(laptop);
        }
        "redacted" => {
            start_redacted(laptop, generation);
        }
        "first" => {
            start_first(laptop, generation);
        }
        "thread" => {
            start_thread(laptop, generation);
        }
        _ => {}
    }
}

fn activate_bounce(laptop: &LaptopWindow) {
    let t0 = rand::random::<f64>() * bounce::CORNER_EVERY;
    let origin = Instant::now();
    let spot = bounce::at(t0);
    let saver = laptop.global::<Saver>();
    saver.set_active_face("bounce".into());
    saver.set_bounce_x((spot.x * BOUNCE_MAX_X) as f32);
    saver.set_bounce_y((spot.y * BOUNCE_MAX_Y) as f32);

    // 16 ms motion timer using std::time::Instant as f64 (spec §6.2)
    let timer = Timer::default();
    let weak = laptop.as_weak();
    timer.start(TimerMode::Repeated, Duration::from_millis(16), move || {
        let Some(l) = weak.upgrade() else { return };
        let pos = RT.with_borrow(|rt| {
            if !rt.active || rt.face != "bounce" {
                return None;
            }
            let origin = rt.bounce_origin?;
            let t = rt.bounce_t0 + origin.elapsed().as_secs_f64();
            let s = bounce::at(t);
            Some(((s.x * BOUNCE_MAX_X) as f32, (s.y * BOUNCE_MAX_Y) as f32))
        });
        if let Some((x, y)) = pos {
            let sv = l.global::<Saver>();
            sv.set_bounce_x(x);
            sv.set_bounce_y(y);
        }
    });

    RT.with_borrow_mut(|rt| {
        rt.face = "bounce".into();
        rt.bounce_origin = Some(origin);
        rt.bounce_t0 = t0;
        rt.timers = vec![timer];
        rt.fade_timer = None;
    });
}

/// Stop all timers and release screensaver images. Fired when ambient closes.
pub fn stop(laptop: &LaptopWindow) {
    RT.with_borrow_mut(|rt| {
        rt.active = false;
        rt.opened_at = None;
        rt.timers.clear();
        rt.fade_timer = None;
        rt.pool.clear();
        rt.pending_pool = None;
        rt.failed_art_ids.clear();
        rt.ns_slides.clear();
        rt.ns_idx = 0;
        rt.ns_elapsed_secs = 0;
        for slot in 0..rt.ns_cases.row_count() {
            let label = if slot < 2 { "Just added" } else { "Start watching" };
            rt.ns_cases.set_row_data(
                slot,
                SaverPosterCase { label: label.into(), has_poster: false, poster: Image::default() },
            );
        }
        rt.guess_current = None;
        rt.guess_next = None;
        rt.guess_secs = 0;
        rt.guess_waiting_next = false;
        rt.guess_last_sharpness = None;
        rt.guess_last_heading.clear();
        rt.guess_last_countdown.clear();
        rt.guess_tiles.set_vec(Vec::new());
        for (i, card) in default_clue_cards().into_iter().enumerate() {
            rt.guess_clues.set_row_data(i, card);
        }
        rt.stack_posters.clear();
        rt.stack_game = None;
        rt.stack_clear_hold = 0;
        rt.stack_game_rows_counted = 0;
        rt.stack_cells.set_vec(Vec::new());
        rt.stack_clear_rows.set_vec(Vec::new());
        rt.bounce_origin = None;
        rt.trivia_posters.clear();
        rt.redact_round = None;
        rt.redact_lines.set_vec(Vec::new());
        rt.redact_evidence.set_vec(Vec::new());
        rt.first_round = None;
        rt.first_round_num = 0;
        rt.thread_round = None;
        rt.thread_films.set_vec(Vec::new());
        rt.thread_retries = 0;
    });
    let saver = laptop.global::<Saver>();
    saver.set_active_face("".into());
    saver.set_ns_board_opacity(1.0);
    saver.set_guess_has_art(false);
    saver.set_guess_image(Image::default());
    saver.set_guess_revealed(false);
    saver.set_guess_heading("Finding a movie…".into());
    saver.set_guess_countdown("".into());
    saver.set_stack_kicker("".into());
    saver.set_stack_big("".into());
    saver.set_stack_small("".into());
    saver.set_stack_next_has_poster(false);
    saver.set_stack_next_poster(Image::default());
    saver.set_stack_next_title("".into());
    saver.set_stack_next_len("".into());
    saver.set_redacted_revealed(false);
    saver.set_redacted_has_poster(false);
    saver.set_redacted_poster(Image::default());
    saver.set_redacted_title_typed("".into());
    saver.set_redacted_status("Retrieving files…".into());
    saver.set_first_has_pair(false);
    saver.set_first_revealed(false);
    saver.set_first_left(SaverFirstFilm::default());
    saver.set_first_right(SaverFirstFilm::default());
    saver.set_thread_has_round(false);
    saver.set_thread_revealed(false);
    saver.set_thread_answer("".into());
    saver.set_thread_hint("".into());
    saver.set_thread_sub("Hanging the gallery…".into());
}

/// Called from `ClockScreensaver`'s `TouchArea` on click (`is_move = false`) or
/// pointer move (`is_move = true`). Ignores input during the first 1 s after opening.
pub fn wake(laptop: &LaptopWindow, _is_move: bool) {
    let allow = RT.with_borrow(|rt| rt.opened_at.is_none_or(|t| t.elapsed() >= WAKE_GRACE));
    if !allow {
        return;
    }
    laptop.global::<crate::TvUi>().invoke_key("Escape".into());
}

/// Called once a minute from `clock.rs` (when the minute changes).
pub fn on_minute(laptop: &LaptopWindow) {
    let face = RT.with_borrow(|rt| rt.active.then(|| rt.face.clone()));
    let Some(face) = face else { return };
    refresh_shared(laptop);
    if face == "now-showing" {
        apply_current_slide(laptop);
    } else if face == "stack" {
        refresh_stack_clock_and_rows(laptop);
    }
}

/// Handle `AppEvent::SaverPool`.
pub fn on_pool(laptop: &LaptopWindow, generation: u64, items: Vec<MediaItem>) {
    enum PoolAction {
        None,
        FallbackNowShowing(usize),
        FallbackBounce,
        StackReady,
        RenderRedacted,
        RenderFirst,
        RenderThread,
        RetryThreadPool(u64),
    }
    let action = RT.with_borrow_mut(|rt| {
        if !rt.active || rt.generation != generation {
            return PoolAction::None;
        }
        if rt.face == "thread" && items.is_empty() {
            if rt.thread_retries < THREAD_MAX_RETRIES {
                rt.thread_retries += 1;
                return PoolAction::RetryThreadPool(generation);
            }
            return PoolAction::RenderThread;
        }
        if rt.pool.is_empty() || (rt.face == "thread" && rt.thread_round.is_none()) {
            rt.pool = items;
            if rt.face == "guess" && rt.guess_current.is_none() {
                if let Some(movie) = pick_guess_movie(rt, None) {
                    let cmd = Command::LoadSaverArt { generation, item: movie.clone() };
                    rt.guess_current = Some(GuessSlot { item: movie, art: None });
                    rt.send(cmd);
                    return PoolAction::None;
                }
                // Plex offline or no playable movies (§3.2): A if Up Next exists, else D (Bounce).
                return if !rt.ns_slides.is_empty() {
                    PoolAction::FallbackNowShowing(rt.ns_slides.len())
                } else {
                    PoolAction::FallbackBounce
                };
            }
            if rt.face == "stack" && rt.stack_game.is_none() {
                if !rt.pool.is_empty() {
                    init_stack_game(rt);
                    return PoolAction::StackReady;
                }
                return if !rt.ns_slides.is_empty() {
                    PoolAction::FallbackNowShowing(rt.ns_slides.len())
                } else {
                    PoolAction::FallbackBounce
                };
            }
            if rt.face == "redacted" && rt.redact_round.is_none() {
                advance_redacted(rt);
                return PoolAction::RenderRedacted;
            }
            if rt.face == "first" && rt.first_round.is_none() {
                advance_first(rt);
                return PoolAction::RenderFirst;
            }
            if rt.face == "thread" && rt.thread_round.is_none() {
                if advance_thread(rt) {
                    return PoolAction::RenderThread;
                }
                if rt.thread_retries < THREAD_MAX_RETRIES {
                    rt.thread_retries += 1;
                    return PoolAction::RetryThreadPool(generation);
                }
                return PoolAction::RenderThread;
            }
        } else if !items.is_empty() {
            rt.pending_pool = Some(items);
        }
        PoolAction::None
    });

    match action {
        PoolAction::None => {}
        PoolAction::FallbackNowShowing(n) => activate_now_showing(laptop, n),
        PoolAction::FallbackBounce => activate_bounce(laptop),
        PoolAction::StackReady => render_stack(laptop),
        PoolAction::RenderRedacted => render_redacted(laptop),
        PoolAction::RenderFirst => render_first(laptop),
        PoolAction::RenderThread => render_thread(laptop),
        PoolAction::RetryThreadPool(g) => {
            RT.with_borrow(|rt| rt.send(Command::LoadSaverPool { generation: g, size: POOL_SIZE_THREAD }));
        }
    }
}

/// Handle `AppEvent::SaverPoster` (300×450 movie posters for Stack, Redacted, First, Thread).
pub fn on_poster(laptop: &LaptopWindow, generation: u64, item_id: String, image: RgbaImage) {
    let face = RT.with_borrow_mut(|rt| {
        if !rt.active || rt.generation != generation {
            return None;
        }
        match rt.face.as_str() {
            "stack" => {
                let (w, h) = (image.width, image.height);
                rt.stack_posters.insert(item_id, (rgba_to_image(&image), w, h));
                rt.stack_game.is_some().then_some("stack")
            }
            "redacted" => {
                rt.trivia_posters.insert(item_id, rgba_to_image(&image));
                Some("redacted")
            }
            "first" => {
                rt.trivia_posters.insert(item_id, rgba_to_image(&image));
                Some("first")
            }
            "thread" => {
                rt.trivia_posters.insert(item_id, rgba_to_image(&image));
                Some("thread")
            }
            _ => None,
        }
    });
    match face {
        Some("stack") => render_stack(laptop),
        Some("redacted") => render_redacted(laptop),
        Some("first") => render_first(laptop),
        Some("thread") => render_thread(laptop),
        _ => {}
    }
}

/// Handle `AppEvent::SaverArt` (backdrop + 4 mosaics for Guess).
pub fn on_art(
    laptop: &LaptopWindow,
    generation: u64,
    item_id: String,
    backdrop: Option<RgbaImage>,
    mosaics: Vec<RgbaImage>,
    enriched: Option<MediaItem>,
) {
    let valid_art = match (backdrop, mosaics.len() == 4) {
        (Some(bd), true) => {
            let mut it = mosaics.into_iter().map(|m| rgba_to_image(&m));
            Some(GuessArt {
                backdrop: rgba_to_image(&bd),
                mosaics: [it.next().unwrap(), it.next().unwrap(), it.next().unwrap(), it.next().unwrap()],
            })
        }
        _ => None,
    };

    enum Action {
        None,
        RenderCurrent,
        AdvanceToNext,
    }

    let action = RT.with_borrow_mut(|rt| {
        if !rt.active || rt.generation != generation || rt.face != "guess" {
            return Action::None;
        }
        let is_current = rt.guess_current.as_ref().is_some_and(|s| s.item.id == item_id);
        let is_next = rt.guess_next.as_ref().is_some_and(|s| s.item.id == item_id);
        if !is_current && !is_next {
            return Action::None;
        }

        let Some(art) = valid_art else {
            // Backdrop failed: skip this movie and pick another.
            rt.failed_art_ids.insert(item_id);
            if is_current {
                rt.guess_current = None;
                let avoid = rt.guess_next.as_ref().map(|s| s.item.id.as_str());
                if let Some(m) = pick_guess_movie(rt, avoid) {
                    let cmd = Command::LoadSaverArt { generation, item: m.clone() };
                    rt.guess_current = Some(GuessSlot { item: m, art: None });
                    rt.send(cmd);
                }
            } else if is_next {
                rt.guess_next = None;
                let avoid = rt.guess_current.as_ref().map(|s| s.item.id.as_str());
                if let Some(m) = pick_guess_movie(rt, avoid) {
                    let cmd = Command::LoadSaverArt { generation, item: m.clone() };
                    rt.guess_next = Some(GuessSlot { item: m, art: None });
                    rt.send(cmd);
                }
            }
            return Action::None;
        };

        if is_current {
            if let Some(slot) = rt.guess_current.as_mut() {
                if let Some(en) = enriched {
                    merge_enriched(&mut slot.item, en);
                }
                slot.art = Some(art);
            }
            rt.remember_guess(&item_id);
            rt.guess_secs = 0;
            rt.guess_waiting_next = false;
            rt.guess_last_sharpness = None;

            // Preload next movie's art during the current round.
            if rt.guess_next.is_none() {
                if let Some(next_m) = pick_guess_movie(rt, Some(&item_id)) {
                    let cmd = Command::LoadSaverArt { generation, item: next_m.clone() };
                    rt.guess_next = Some(GuessSlot { item: next_m, art: None });
                    rt.send(cmd);
                }
            }
            Action::RenderCurrent
        } else {
            if let Some(slot) = rt.guess_next.as_mut() {
                if let Some(en) = enriched {
                    merge_enriched(&mut slot.item, en);
                }
                slot.art = Some(art);
            }
            if rt.guess_waiting_next { Action::AdvanceToNext } else { Action::None }
        }
    });

    match action {
        Action::None => {}
        Action::RenderCurrent => render_guess_stage(laptop),
        Action::AdvanceToNext => advance_guess_round(laptop),
    }
}

fn merge_enriched(target: &mut MediaItem, en: MediaItem) {
    if target.extra.genres.is_empty() && !en.extra.genres.is_empty() {
        target.extra.genres = en.extra.genres;
    }
    if target.extra.cast.is_empty() && !en.extra.cast.is_empty() {
        target.extra.cast = en.extra.cast;
    }
    if target.extra.content_rating.is_none() {
        target.extra.content_rating = en.extra.content_rating;
    }
}

fn rgba_to_image(img: &RgbaImage) -> Image {
    Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(&img.pixels, img.width, img.height))
}

fn remember_cap(q: &mut VecDeque<String>, id: &str, cap: usize) {
    if q.iter().any(|x| x == id) {
        return;
    }
    q.push_back(id.to_owned());
    while q.len() > cap {
        q.pop_front();
    }
}
