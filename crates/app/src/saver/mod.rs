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
pub mod guess;
pub mod marquee;
pub mod redact;
pub mod stack;
pub mod thread;

use std::{
    cell::RefCell,
    collections::{HashMap, HashSet, VecDeque},
    rc::Rc,
    time::{Duration, Instant},
};

use chrono::{NaiveDate, NaiveDateTime, TimeDelta, Timelike};
use slint::{ComponentHandle, Image, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, Timer, TimerMode, VecModel};
use tokio::sync::mpsc::UnboundedSender;
use tvdash_core::{
    Command,
    config::ClockFormat,
    models::{MediaItem, MediaKind, RgbaImage},
};

use crate::{
    ClockFace, Dash, LaptopWindow, Saver, SaverClockCell, SaverClueCard, SaverEvidence,
    SaverFirstFilm, SaverGuessTile, SaverPosterCase, SaverRedactLine, SaverRedactSpan,
    SaverStackCell, SaverThreadFilm, SleepState,
};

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

fn activate_now_showing(laptop: &LaptopWindow, slides_count: usize) {
    RT.with_borrow_mut(|rt| {
        rt.face = "now-showing".into();
        rt.timers.clear();
        rt.fade_timer = None;
    });
    laptop.global::<Saver>().set_active_face("now-showing".into());
    apply_current_slide(laptop);

    // 600 ms bulb chase timer (dims 1 of 3 groups at a time)
    let bulb_timer = Timer::default();
    let weak = laptop.as_weak();
    bulb_timer.start(TimerMode::Repeated, Duration::from_millis(600), move || {
        let Some(l) = weak.upgrade() else { return };
        let phase = RT.with_borrow_mut(|rt| {
            if !rt.active {
                return None;
            }
            rt.bulb_phase = (rt.bulb_phase + 1) % 3;
            Some(rt.bulb_phase)
        });
        if let Some(p) = phase {
            l.global::<Saver>().set_bulb_phase(p);
        }
    });

    let mut timers = vec![bulb_timer];

    // 1 s rotation timer when there are at least 2 slides
    if slides_count > 1 {
        let rot_timer = Timer::default();
        let weak = laptop.as_weak();
        rot_timer.start(TimerMode::Repeated, Duration::from_secs(1), move || {
            let Some(l) = weak.upgrade() else { return };
            advance_ns_rotation(&l);
        });
        timers.push(rot_timer);
    }

    RT.with_borrow_mut(|rt| rt.timers = timers);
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

fn pick_guess_movie(rt: &SaverRuntime, avoid_id: Option<&str>) -> Option<MediaItem> {
    let playable: Vec<&MediaItem> = rt
        .pool
        .iter()
        .filter(|m| {
            guess::playable(&m.title)
                && m.extra.art.is_some()
                && m.extra.year.is_some()
                && m.duration_ms.unwrap_or(0) > 0
                && !rt.failed_art_ids.contains(&m.id)
                && avoid_id != Some(m.id.as_str())
        })
        .collect();
    if playable.is_empty() {
        return None;
    }
    // Prefer a movie not in the last 200 shown this session; safety net: use pool anyway if all seen.
    playable
        .iter()
        .find(|m| !rt.seen_guess.iter().any(|s| s == &m.id))
        .or_else(|| playable.first())
        .map(|m| (*m).clone())
}

fn reset_guess_ui(laptop: &LaptopWindow) {
    let saver = laptop.global::<Saver>();
    saver.set_guess_has_art(false);
    saver.set_guess_image(Image::default());
    saver.set_guess_revealed(false);
    saver.set_guess_heading("Finding a movie…".into());
    saver.set_guess_countdown("".into());
    RT.with_borrow_mut(|rt| {
        rt.guess_last_heading = "Finding a movie…".into();
        rt.guess_last_countdown.clear();
        rt.guess_tiles.set_vec(Vec::new());
        for (i, card) in default_clue_cards().into_iter().enumerate() {
            rt.guess_clues.set_row_data(i, card);
        }
    });
}

fn tick_guess(laptop: &LaptopWindow) {
    enum Tick {
        None,
        Render,
        Advance,
    }
    let step = RT.with_borrow_mut(|rt| {
        if !rt.active || rt.face != "guess" {
            return Tick::None;
        }
        let has_current = rt.guess_current.as_ref().is_some_and(|s| s.art.is_some());
        if !has_current {
            return Tick::None;
        }
        if rt.guess_secs + 1 < guess::ROUND_SECS {
            rt.guess_secs += 1;
            return Tick::Render;
        }
        // End of reveal: advance if next movie's art is ready, else hold reveal.
        if rt.guess_next.as_ref().is_some_and(|s| s.art.is_some()) {
            Tick::Advance
        } else {
            rt.guess_waiting_next = true;
            Tick::None
        }
    });
    match step {
        Tick::None => {}
        Tick::Render => render_guess_stage(laptop),
        Tick::Advance => advance_guess_round(laptop),
    }
}

fn advance_guess_round(laptop: &LaptopWindow) {
    let ready = RT.with_borrow_mut(|rt| {
        if !rt.active || rt.face != "guess" {
            return false;
        }
        if let Some(new_pool) = rt.pending_pool.take() {
            rt.pool = new_pool;
            rt.failed_art_ids.clear();
        }
        let Some(next) = rt.guess_next.take() else { return false };
        let next_id = next.item.id.clone();
        rt.guess_current = Some(next);
        rt.remember_guess(&next_id);
        rt.guess_secs = 0;
        rt.guess_waiting_next = false;
        rt.guess_last_sharpness = None;

        // Preload the next movie for the upcoming round.
        if let Some(m) = pick_guess_movie(rt, Some(&next_id)) {
            let cmd = Command::LoadSaverArt { generation: rt.generation, item: m.clone() };
            rt.guess_next = Some(GuessSlot { item: m, art: None });
            rt.send(cmd);
        }
        true
    });
    if ready {
        render_guess_stage(laptop);
    }
}

fn render_guess_stage(laptop: &LaptopWindow) {
    let saver = laptop.global::<Saver>();
    RT.with_borrow_mut(|rt| {
        let Some(slot) = &rt.guess_current else { return };
        let Some(art) = &slot.art else { return };

        let st = guess::stage(rt.guess_secs);
        let (heading, countdown) = guess_countdown_text(st);
        if rt.guess_last_heading != heading {
            rt.guess_last_heading = heading.to_string();
            saver.set_guess_heading(heading.into());
        }
        if rt.guess_last_countdown != countdown {
            rt.guess_last_countdown = countdown.clone();
            saver.set_guess_countdown(countdown.into());
        }

        if rt.guess_last_sharpness != Some(st.sharpness) {
            rt.guess_last_sharpness = Some(st.sharpness);
            let img = if st.revealed {
                art.backdrop.clone()
            } else {
                art.mosaics[(st.sharpness as usize).min(3)].clone()
            };
            saver.set_guess_revealed(st.revealed);
            saver.set_guess_image(img);
            saver.set_guess_has_art(true);
        }

        // Letter tiles
        let raw_tiles = guess::tiles(&slot.item.title, st);
        let (tile_w, gap, space_w, font_px) = guess_tile_layout(&raw_tiles);
        saver.set_guess_tile_w(tile_w);
        saver.set_guess_tile_gap(gap);
        saver.set_guess_space_w(space_w);
        saver.set_guess_tile_font(font_px);

        let ui_tiles: Vec<SaverGuessTile> = raw_tiles
            .iter()
            .map(|t| match t {
                None => SaverGuessTile { kind: "space".into(), ch: "".into(), shown: false },
                Some((c, shown)) => {
                    let kind = if c.is_alphanumeric() { "letter" } else { "punct" };
                    SaverGuessTile { kind: kind.into(), ch: c.to_string().into(), shown: *shown }
                }
            })
            .collect();
        if rt.guess_tiles.row_count() == ui_tiles.len() {
            for (i, t) in ui_tiles.into_iter().enumerate() {
                if rt.guess_tiles.row_data(i).as_ref() != Some(&t) {
                    rt.guess_tiles.set_row_data(i, t);
                }
            }
        } else {
            rt.guess_tiles.set_vec(ui_tiles);
        }

        // 5 Clue cards
        let values = [
            slot.item.extra.year.map(|y| y.to_string()).unwrap_or_else(|| "Not listed".into()),
            slot.item.extra.genres.first().cloned().unwrap_or_else(|| "Not listed".into()),
            format_guess_length(slot.item.duration_ms),
            slot.item.extra.content_rating.clone().unwrap_or_else(|| "Not listed".into()),
            slot.item.extra.cast.first().cloned().unwrap_or_else(|| "Not listed".into()),
        ];
        let labels = ["Year", "Genre", "Length", "Rated", "Starring"];
        for i in 0..5 {
            let card = SaverClueCard {
                label: labels[i].into(),
                value: values[i].as_str().into(),
                turned: st.revealed || (i as u32) < st.clues,
            };
            if rt.guess_clues.row_data(i).as_ref() != Some(&card) {
                rt.guess_clues.set_row_data(i, card);
            }
        }
    });
}

fn rgba_to_image(img: &RgbaImage) -> Image {
    Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(&img.pixels, img.width, img.height))
}

fn init_stack_game(rt: &mut SaverRuntime) {
    let sizes: Vec<usize> = rt
        .pool
        .iter()
        .map(|m| stack::blocks_for((m.duration_ms.unwrap_or(0) / 1000) as u32))
        .collect();
    let Some(mut g) = stack::Game::new(sizes, rand::random()) else {
        rt.stack_game = None;
        return;
    };
    // Pre-fill the well by 600 steps without counting those rows (spec §6.1).
    for _ in 0..600 {
        g.step();
    }
    if !g.full.is_empty() {
        g.step();
    }
    g.rows_cleared = 0;
    rt.stack_game = Some(g);
    rt.stack_game_rows_counted = 0;
    rt.stack_clear_hold = 0;
}

fn reset_stack_ui(laptop: &LaptopWindow) {
    let saver = laptop.global::<Saver>();
    saver.set_stack_kicker("".into());
    saver.set_stack_big("".into());
    saver.set_stack_big_long(false);
    saver.set_stack_small("".into());
    saver.set_stack_next_has_poster(false);
    saver.set_stack_next_poster(Image::default());
    saver.set_stack_next_title("".into());
    saver.set_stack_next_len("".into());
    RT.with_borrow_mut(|rt| {
        rt.stack_cells.set_vec(Vec::new());
        rt.stack_clear_rows.set_vec(Vec::new());
    });
}

fn refresh_stack_clock_and_rows(laptop: &LaptopWindow) {
    let now = crate::clock::now_local();
    let (fmt, _) = crate::clock::format();
    let (time, _, _) = format_clock_parts(now, fmt);
    let (cells, cell_px) = clock_bitmap_cells(&time);
    let saver = laptop.global::<Saver>();

    RT.with_borrow_mut(|rt| {
        // Midnight reset for rows cleared today/tonight (spec §6.1).
        if rt.stack_rows_date != Some(now.date()) {
            rt.stack_rows_date = Some(now.date());
            rt.stack_rows_total = 0;
        }
        rt.stack_clock_cells.set_vec(cells);
        saver.set_stack_clock_cell_px(cell_px);
        saver.set_stack_rows_count(rt.stack_rows_total.to_string().into());
        saver.set_stack_rows_label(rows_cleared_label(rt.stack_rows_total, now.hour()).into());
    });
}

fn step_stack(laptop: &LaptopWindow) {
    let now = crate::clock::now_local();
    let should_render = RT.with_borrow_mut(|rt| {
        if !rt.active || rt.face != "stack" {
            return false;
        }
        if rt.stack_game.is_none() {
            return false;
        }
        if rt.stack_clear_hold > 0 {
            rt.stack_clear_hold -= 1;
            return false;
        }
        let Some(g) = rt.stack_game.as_mut() else { return false };
        let was_clearing = !g.full.is_empty();
        g.step();

        if !g.full.is_empty() {
            // Flash cream bars for 1.6 s (4 × 400 ms ticks) before the next step clears them.
            rt.stack_clear_hold = 4;
        } else if g.rows_cleared > rt.stack_game_rows_counted {
            let delta = g.rows_cleared - rt.stack_game_rows_counted;
            rt.stack_game_rows_counted = g.rows_cleared;
            if rt.stack_rows_date != Some(now.date()) {
                rt.stack_rows_date = Some(now.date());
                rt.stack_rows_total = 0;
            }
            rt.stack_rows_total += delta;
        }

        // Swap in a 60-min refreshed pool at a natural break (just cleared or emptied well).
        let well_empty = rt.stack_game.as_ref().is_some_and(|g| g.blocks().len() <= 5);
        if (was_clearing || well_empty) && rt.pending_pool.is_some() {
            if let Some(new_pool) = rt.pending_pool.take() {
                rt.pool = new_pool;
                rt.stack_posters.clear();
                init_stack_game(rt);
            }
        }
        true
    });
    if should_render {
        render_stack(laptop);
    }
}

fn render_stack(laptop: &LaptopWindow) {
    let now = crate::clock::now_local();
    let saver = laptop.global::<Saver>();

    RT.with_borrow_mut(|rt| {
        let Some(g) = &rt.stack_game else { return };

        // Blocks (settled + falling)
        let mut cells = Vec::with_capacity(228);
        for (x, y, b) in g.blocks() {
            let poster = rt.pool.get(b.movie).and_then(|m| rt.stack_posters.get(&m.id));
            let (has_poster, img, cx, cy, cw, ch) = match poster {
                Some((img, pw, ph)) => {
                    let (cx, cy, cw, ch) = stack::poster_clip(b, *pw, *ph);
                    (true, img.clone(), cx, cy, cw, ch)
                }
                None => (false, Image::default(), 0, 0, 0, 0),
            };
            cells.push(SaverStackCell {
                x,
                y,
                has_poster,
                poster: img,
                clip_x: cx,
                clip_y: cy,
                clip_w: cw,
                clip_h: ch,
            });
        }
        rt.stack_cells.set_vec(cells);

        // Full-row flash bars
        let bars: Vec<i32> = g.full.iter().map(|&r| r as i32).collect();
        rt.stack_clear_rows.set_vec(bars);

        // Bottom left: Cleared vs Falling now
        if !g.full.is_empty() {
            let n = g.full.len();
            saver.set_stack_kicker("Cleared".into());
            saver.set_stack_big(format!("{n} {}", if n == 1 { "row" } else { "rows" }).into());
            saver.set_stack_big_long(false);
            saver.set_stack_small(format!("{} hours of movies", n * 6).into());
        } else if let Some(p) = &g.piece
            && let Some(m) = rt.pool.get(p.movie)
        {
            let blocks = stack::blocks_for((m.duration_ms.unwrap_or(0) / 1000) as u32);
            let len = format_guess_length(m.duration_ms);
            let (big, is_long) = truncate_stack_title(&m.title);
            saver.set_stack_kicker("Falling now".into());
            saver.set_stack_big(big.into());
            saver.set_stack_big_long(is_long);
            saver.set_stack_small(format!("{len}, so {blocks} blocks").into());
        }

        // Right column: Next movie
        if let Some(next_m) = rt.pool.get(g.next_movie()) {
            let poster = rt.stack_posters.get(&next_m.id).map(|(img, _, _)| img.clone());
            saver.set_stack_next_has_poster(poster.is_some());
            saver.set_stack_next_poster(poster.unwrap_or_default());
            saver.set_stack_next_title(next_m.title.as_str().into());
            saver.set_stack_next_len(format_guess_length(next_m.duration_ms).into());
        }

        // Right column bottom: rows cleared total
        saver.set_stack_rows_count(rt.stack_rows_total.to_string().into());
        saver.set_stack_rows_label(rows_cleared_label(rt.stack_rows_total, now.hour()).into());
    });
}

/// 3×5 block-font cells for Stack's clock, plus cell size (42 px for 1-digit hour, 33 px for 2-digit).
pub(crate) fn clock_bitmap_cells(time: &str) -> (Vec<SaverClockCell>, i32) {
    fn glyph(ch: char) -> &'static [&'static str] {
        match ch {
            '0' => &["###", "#.#", "#.#", "#.#", "###"],
            '1' => &["..#", "..#", "..#", "..#", "..#"],
            '2' => &["###", "..#", "###", "#..", "###"],
            '3' => &["###", "..#", "###", "..#", "###"],
            '4' => &["#.#", "#.#", "###", "..#", "..#"],
            '5' => &["###", "#..", "###", "..#", "###"],
            '6' => &["###", "#..", "###", "#.#", "###"],
            '7' => &["###", "..#", "..#", "..#", "..#"],
            '8' => &["###", "#.#", "###", "#.#", "###"],
            '9' => &["###", "#.#", "###", "..#", "###"],
            ':' => &[".", "#", ".", "#", "."],
            _ => &[],
        }
    }
    let cell_px = if time.chars().count() >= 5 { 33 } else { 42 };
    let mut cells = Vec::new();
    let mut col_offset = 0i32;
    for (idx, ch) in time.chars().enumerate() {
        let g = glyph(ch);
        if g.is_empty() {
            continue;
        }
        if idx > 0 {
            col_offset += 1;
        }
        let width = g[0].len() as i32;
        for (r, line) in g.iter().enumerate() {
            for (c, b) in line.bytes().enumerate() {
                if b == b'#' {
                    cells.push(SaverClockCell { col: col_offset + c as i32, row: r as i32 });
                }
            }
        }
        col_offset += width;
    }
    (cells, cell_px)
}

/// `"rows cleared today"` before 5 PM, `"rows cleared tonight"` from 5 PM on (spec §6.1).
pub(crate) fn rows_cleared_label(count: u32, hour: u32) -> &'static str {
    match (count == 1, hour < 17) {
        (true, true) => "row cleared today",
        (true, false) => "row cleared tonight",
        (false, true) => "rows cleared today",
        (false, false) => "rows cleared tonight",
    }
}

/// Long titles shrink to 64 px (two lines) and trim with `…` (spec §6.1).
pub(crate) fn truncate_stack_title(title: &str) -> (String, bool) {
    let chars: Vec<char> = title.chars().collect();
    if chars.len() <= 14 {
        (title.to_string(), false)
    } else if chars.len() <= 28 {
        (title.to_string(), true)
    } else {
        let trimmed: String = chars[..27].iter().collect();
        (format!("{}…", trimmed.trim_end()), true)
    }
}

/// Compute `(tile_w, gap, space_w, font_px)` so all tiles fit within 1760 px (spec §5).
pub(crate) fn guess_tile_layout(tiles: &[Option<(char, bool)>]) -> (f32, f32, f32, f32) {
    const MAX_W: f32 = 1760.0;
    const BASE_TILE: f32 = 124.0;
    const BASE_GAP: f32 = 12.0;
    const BASE_SPACE: f32 = 36.0;
    const BASE_FONT: f32 = 96.0;

    if tiles.is_empty() {
        return (BASE_TILE, BASE_GAP, BASE_SPACE, BASE_FONT);
    }
    let cells_base: f32 = tiles
        .iter()
        .map(|t| match t {
            None => BASE_SPACE,
            Some((c, _)) if c.is_alphanumeric() => BASE_TILE,
            Some(_) => BASE_TILE * 0.55,
        })
        .sum();
    let gaps = tiles.len().saturating_sub(1) as f32;
    let raw = cells_base + BASE_GAP * gaps;
    if raw <= MAX_W {
        return (BASE_TILE, BASE_GAP, BASE_SPACE, BASE_FONT);
    }
    let g = (BASE_GAP * (MAX_W / raw)).clamp(10.0, BASE_GAP);
    let avail = (MAX_W - g * gaps).max(0.0);
    let s = (avail / cells_base).min(1.0);
    let tw = (BASE_TILE * s).clamp(60.0, BASE_TILE);
    let sw = (BASE_SPACE * s).clamp(18.0, BASE_SPACE);
    let font = (BASE_FONT * s).clamp(46.0, BASE_FONT);
    (tw, g, sw, font)
}

/// Heading and top-right countdown text for a Guess stage (spec §5).
pub(crate) fn guess_countdown_text(st: guess::Stage) -> (&'static str, String) {
    if st.revealed {
        ("It was…", format!("Next movie in {} s", st.next_in))
    } else if st.clues >= guess::CLUES {
        ("Guess the movie", format!("Answer in {} s", st.next_in))
    } else {
        ("Guess the movie", format!("Next clue in {} s", st.next_in))
    }
}

/// `"1 h 52 min"` / `"48 min"` / `"2 h"` for Guess's Length card.
pub(crate) fn format_guess_length(duration_ms: Option<u64>) -> String {
    let mins = (duration_ms.unwrap_or(0) / 1000).div_ceil(60) as u32;
    match (mins / 60, mins % 60) {
        (0, 0) => "Not listed".into(),
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

fn advance_ns_rotation(laptop: &LaptopWindow) {
    let should_swap = RT.with_borrow_mut(|rt| {
        if !rt.active || rt.ns_slides.len() <= 1 {
            return false;
        }
        rt.ns_elapsed_secs += 1;
        let dur = rt.ns_slides[rt.ns_idx].duration_secs;
        if rt.ns_elapsed_secs >= dur {
            rt.ns_elapsed_secs = 0;
            rt.ns_idx = (rt.ns_idx + 1) % rt.ns_slides.len();
            true
        } else {
            false
        }
    });
    if !should_swap {
        return;
    }
    // 250 ms fade out -> swap text -> fade back in.
    laptop.global::<Saver>().set_ns_board_opacity(0.0);
    let weak = laptop.as_weak();
    let fade = Timer::default();
    fade.start(TimerMode::SingleShot, Duration::from_millis(250), move || {
        let Some(l) = weak.upgrade() else { return };
        if !RT.with_borrow(|rt| rt.active) {
            return;
        }
        apply_current_slide(&l);
        l.global::<Saver>().set_ns_board_opacity(1.0);
    });
    RT.with_borrow_mut(|rt| {
        rt.fade_timer = Some(fade);
    });
}

fn refresh_shared(laptop: &LaptopWindow) {
    let now = crate::clock::now_local();
    let (fmt, _) = crate::clock::format();
    let (time, ampm, date) = format_clock_parts(now, fmt);

    let dash = laptop.global::<Dash>();
    let temp = dash.get_weather_temp().to_string();
    let cond = dash.get_weather_condition().to_string();
    let weather_on = dash.get_weather_on();

    let sl = laptop.global::<SleepState>();
    let phase = sl.get_phase();
    let sleep_text = if sl.get_active() && (phase == "counting" || phase == "warn") {
        let lbl = sl.get_label().to_string();
        (!lbl.is_empty()).then(|| format!("Sleep in {lbl}"))
    } else if sl.get_active() && phase == "end_of_item" {
        Some("Sleep at end of episode".to_string())
    } else {
        None
    };

    let weather = format_weather_line(
        if weather_on { &temp } else { "" },
        if weather_on { &cond } else { "" },
        sleep_text.as_deref(),
    );

    let saver = laptop.global::<Saver>();
    RT.with_borrow_mut(|rt| {
        if rt.last_time != time {
            rt.last_time = time.clone();
            saver.set_time(SharedString::from(time));
        }
        if rt.last_ampm != ampm {
            rt.last_ampm = ampm.clone();
            saver.set_ampm(SharedString::from(ampm));
        }
        if rt.last_date != date {
            rt.last_date = date.clone();
            saver.set_date_line(SharedString::from(date));
        }
        if rt.last_weather != weather {
            rt.last_weather = weather.clone();
            saver.set_weather_line(SharedString::from(weather));
        }
    });
}

fn apply_current_slide(laptop: &LaptopWindow) {
    let slide = RT.with_borrow(|rt| rt.ns_slides.get(rt.ns_idx).cloned());
    let saver = laptop.global::<Saver>();
    let Some(slide) = slide else {
        saver.set_ns_title("".into());
        saver.set_ns_title_px(112.0);
        saver.set_ns_line2("".into());
        saver.set_ns_line3("".into());
        saver.set_ns_booth_top("".into());
        saver.set_ns_booth_mid("".into());
        saver.set_ns_booth_bot("".into());
        return;
    };
    let now = crate::clock::now_local();
    let (fmt, _) = crate::clock::format();
    let r = render_slide(&slide.item, now, fmt);
    saver.set_ns_title(r.title.into());
    saver.set_ns_title_px(r.title_px);
    saver.set_ns_line2(r.line2.into());
    saver.set_ns_line3(r.line3.into());
    saver.set_ns_booth_top(r.booth_top.into());
    saver.set_ns_booth_mid(r.booth_mid.into());
    saver.set_ns_booth_bot(r.booth_bot.into());
}

/// Format `(time, ampm, date_line)` for the screensaver header.
pub(crate) fn format_clock_parts(now: NaiveDateTime, fmt: ClockFormat) -> (String, String, String) {
    let (h, m) = (now.hour(), now.minute());
    let time = match fmt {
        ClockFormat::H24 => format!("{h:02}:{m:02}"),
        ClockFormat::H12 => {
            let h12 = match h % 12 {
                0 => 12,
                x => x,
            };
            format!("{h12}:{m:02}")
        }
    };
    let ampm = match fmt {
        ClockFormat::H12 => if h >= 12 { "PM" } else { "AM" }.to_string(),
        ClockFormat::H24 => String::new(),
    };
    let date = now.format("%A, %B %-d").to_string();
    (time, ampm, date)
}

/// Format `now + mins_left` in the active 12/24 h format (`7:37 PM` or `19:37`).
pub(crate) fn format_end_time(now: NaiveDateTime, mins_left: u32, fmt: ClockFormat) -> String {
    let end = now + TimeDelta::minutes(mins_left as i64);
    let (time, ampm, _) = format_clock_parts(end, fmt);
    if ampm.is_empty() { time } else { format!("{time} {ampm}") }
}

/// Format full runtime without "left" (`1 h 52 m`, `45 m`, `2 h`).
pub(crate) fn format_full_length(minutes: u32) -> String {
    match (minutes / 60, minutes % 60) {
        (0, 0) => String::new(),
        (0, m) => format!("{m} m"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} m"),
    }
}

/// `"34° and cloudy"` plus optional `"Sleep in 42 min"`.
pub(crate) fn format_weather_line(temp: &str, cond: &str, sleep: Option<&str>) -> String {
    let temp = temp.trim();
    let cond = cond.trim().to_lowercase();
    let weather = match (temp.is_empty(), cond.is_empty()) {
        (false, false) => format!("{temp} and {cond}"),
        (false, true) => temp.to_string(),
        (true, _) => String::new(),
    };
    let mut parts = Vec::new();
    if !weather.is_empty() {
        parts.push(weather);
    }
    if let Some(s) = sleep.filter(|s| !s.is_empty()) {
        parts.push(s.to_string());
    }
    parts.join("  ·  ")
}

fn render_slide(item: &MediaItem, now: NaiveDateTime, fmt: ClockFormat) -> RenderedSlide {
    let title_upper = item.title.to_uppercase();
    let title_px = marquee::title_px(item.title.chars().count());

    let line2 = match item.kind {
        MediaKind::Episode => {
            let mut parts = Vec::new();
            if let Some(ep) = item.episode_label.as_deref().filter(|s| !s.is_empty()) {
                parts.push(ep.to_string());
            }
            if let Some(sub) = item.subtitle.as_deref().filter(|s| !s.is_empty()) {
                parts.push(sub.to_string());
            }
            parts.join(" · ").to_uppercase()
        }
        _ => item.extra.cast.iter().take(2).cloned().collect::<Vec<_>>().join("  ·  ").to_uppercase(),
    };

    let runtime_secs = (item.duration_ms.unwrap_or(0) / 1000) as u32;
    let resume_secs = (item.resume_ms.unwrap_or(0) / 1000) as u32;
    let mins_left = marquee::minutes_left(runtime_secs, resume_secs);

    let line3 = if runtime_secs > 0 {
        let end = format_end_time(now, mins_left, fmt);
        marquee::out_by(resume_secs, &end).to_uppercase()
    } else {
        String::new()
    };

    let (booth_top, booth_mid) = if resume_secs > 0 {
        let paused_min = (resume_secs / 60).max(1);
        let mid = if runtime_secs > 0 { marquee::left_text(mins_left) } else { String::new() };
        (format!("Paused at {paused_min} min"), mid)
    } else {
        let full_min = runtime_secs.div_ceil(60);
        ("Ready when you are".to_string(), format_full_length(full_min))
    };

    let mut bot_parts = Vec::new();
    if let Some(r) = item.extra.content_rating.as_deref().filter(|s| !s.is_empty()) {
        bot_parts.push(r.to_string());
    }
    if let Some(g) = item.extra.genres.first().filter(|s| !s.is_empty()) {
        bot_parts.push(g.clone());
    }
    if let Some(y) = item.extra.year {
        bot_parts.push(y.to_string());
    }
    let booth_bot = bot_parts.join("  ·  ");

    RenderedSlide { title: title_upper, title_px, line2, line3, booth_top, booth_mid, booth_bot }
}

// ── E · Redacted, F · Which came first?, G · Common thread ─────────────────────────────────────

fn remember_cap(q: &mut VecDeque<String>, id: &str, cap: usize) {
    if q.iter().any(|x| x == id) {
        return;
    }
    q.push_back(id.to_owned());
    while q.len() > cap {
        q.pop_front();
    }
}

fn format_runtime(ms: Option<u64>) -> String {
    let Some(ms) = ms.filter(|&m| m > 0) else { return "— not listed —".into() };
    let mins = ms / 60_000;
    let h = mins / 60;
    let m = mins % 60;
    if h > 0 { format!("{h} h {m} min") } else { format!("{m} min") }
}

fn start_redacted(laptop: &LaptopWindow, generation: u64) {
    let (lines, evidence) = RT.with_borrow(|rt| (rt.redact_lines.clone(), rt.redact_evidence.clone()));
    let s = laptop.global::<Saver>();
    s.set_redacted_lines(ModelRc::from(lines));
    s.set_redacted_evidence(ModelRc::from(evidence));
    s.set_redacted_status("Retrieving files…".into());
    s.set_redacted_revealed(false);
    s.set_redacted_has_poster(false);
    s.set_redacted_poster(Image::default());
    s.set_redacted_title_typed("".into());
    s.set_redacted_footer("".into());
    RT.with_borrow(|rt| rt.send(Command::LoadSaverPool { generation, size: POOL_SIZE_DEFAULT }));

    let tick_timer = Timer::default();
    let weak = laptop.as_weak();
    tick_timer.start(TimerMode::Repeated, Duration::from_secs(1), move || {
        let Some(l) = weak.upgrade() else { return };
        tick_redacted(&l);
    });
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

fn advance_redacted(rt: &mut SaverRuntime) -> bool {
    if let Some(p) = rt.pending_pool.take() {
        rt.pool = p;
    }
    let mut picked: Option<(MediaItem, redact::File)> = None;
    for item in &rt.pool {
        if rt.seen_redact.iter().any(|id| id == &item.id) {
            continue;
        }
        let Some(summary) = item.summary.as_deref() else { continue };
        if item.extra.year.is_none() || item.poster.is_none() {
            continue;
        }
        let mut names: Vec<String> = item.extra.characters.clone();
        names.extend(item.extra.cast.iter().take(3).cloned());
        names.extend(item.extra.directors.iter().cloned());
        if let Some(file) = redact::build(summary, &item.title, &names) {
            picked = Some((item.clone(), file));
            break;
        }
    }
    let Some((item, file)) = picked else {
        rt.redact_round = None;
        return false;
    };
    remember_cap(&mut rt.seen_redact, &item.id, SEEN_CAP);
    let lines = redact::wrap(&file, 43);
    rt.trivia_posters.retain(|k, _| k == &item.id);
    rt.redact_round = Some(RedactRound { item, file, lines, secs: 0 });
    true
}

fn tick_redacted(laptop: &LaptopWindow) {
    let changed = RT.with_borrow_mut(|rt| {
        if !rt.active || rt.face != "redacted" {
            return false;
        }
        if let Some(r) = rt.redact_round.as_mut() {
            let total = redact::round_secs(&r.file);
            r.secs += 1;
            if r.secs >= total {
                advance_redacted(rt);
            }
            true
        } else if !rt.pool.is_empty() {
            advance_redacted(rt)
        } else {
            false
        }
    });
    if changed {
        render_redacted(laptop);
    }
}

fn render_redacted(laptop: &LaptopWindow) {
    let s = laptop.global::<Saver>();
    RT.with_borrow(|rt| {
        let Some(r) = &rt.redact_round else {
            s.set_redacted_status(if rt.pool.is_empty() { "Retrieving files…" } else { "" }.into());
            s.set_redacted_title_typed("".into());
            s.set_redacted_revealed(false);
            s.set_redacted_has_poster(false);
            return;
        };
        let st = redact::stage(&r.file, r.secs);
        let id_tail: String = r.item.id.chars().rev().take(4).collect::<String>().chars().rev().collect();
        let year = r.item.extra.year.map(|y| y.to_string()).unwrap_or_else(|| "????".into());
        s.set_redacted_status("".into());
        s.set_redacted_case_no(format!("TVDASH · CASE FILE No. {year}-{id_tail}").into());
        s.set_redacted_year(format!("({year})").into());
        s.set_redacted_revealed(st.revealed);

        if st.revealed {
            let upper = r.item.title.to_uppercase();
            let reveal_at = redact::LIFT_SECS * (r.file.groups.min(redact::MAX_LIFTS) as u32 + 1);
            let elapsed = r.secs.saturating_sub(reveal_at);
            let take = ((elapsed + 1) * 30) as usize;
            let typed: String = upper.chars().take(take).collect();
            s.set_redacted_title_typed(typed.into());
            s.set_redacted_footer(format!("Next file in {} s", st.next_in).into());
            if let Some(img) = rt.trivia_posters.get(&r.item.id) {
                s.set_redacted_poster(img.clone());
                s.set_redacted_has_poster(true);
            } else {
                s.set_redacted_has_poster(false);
            }
        } else {
            s.set_redacted_title_typed("".into());
            let total_lifts = r.file.groups.min(redact::MAX_LIFTS);
            s.set_redacted_footer(
                format!("Bar lifts in {} s · {} of {} lifted", st.next_in, st.lifted, total_lifts).into(),
            );
            s.set_redacted_has_poster(false);
        }

        let lines_vec: Vec<SaverRedactLine> = r
            .lines
            .iter()
            .map(|line| {
                let spans: Vec<SaverRedactSpan> = line
                    .iter()
                    .map(|sp| {
                        let (bar, lifted) = match sp.piece {
                            None => (false, false),
                            Some(pi) => {
                                let is_shown = r.file.pieces.get(pi).is_some_and(|p| redact::shown(p, st));
                                (true, is_shown)
                            }
                        };
                        SaverRedactSpan {
                            col: sp.col as i32,
                            text: sp.text.as_str().into(),
                            bar,
                            lifted,
                        }
                    })
                    .collect();
                SaverRedactLine { spans: ModelRc::from(Rc::new(VecModel::from(spans))) }
            })
            .collect();
        rt.redact_lines.set_vec(lines_vec);

        let genres = if r.item.extra.genres.is_empty() {
            "— not listed —".to_owned()
        } else {
            r.item.extra.genres.iter().take(2).cloned().collect::<Vec<_>>().join(" · ")
        };
        let len = format_runtime(r.item.duration_ms);
        let rated = r.item.extra.content_rating.clone().unwrap_or_else(|| "— not listed —".into());
        let ev = vec![
            SaverEvidence { label: "YEAR".into(), value: year.clone().into(), sealed: false },
            SaverEvidence { label: "GENRE".into(), value: genres.clone().into(), sealed: false },
            SaverEvidence {
                label: "LENGTH".into(),
                value: if st.evidence >= 3 { len.clone() } else { "— sealed —".into() }.into(),
                sealed: st.evidence < 3,
            },
            SaverEvidence {
                label: "RATED".into(),
                value: if st.evidence >= 4 { rated.clone() } else { "— sealed —".into() }.into(),
                sealed: st.evidence < 4,
            },
        ];
        rt.redact_evidence.set_vec(ev);
        s.set_redacted_reveal_line1(format!("{year} · {len}").into());
        s.set_redacted_reveal_line2(format!("{genres} · {rated}").into());
        let cast2 = r.item.extra.cast.iter().take(2).cloned().collect::<Vec<_>>().join(", ");
        s.set_redacted_reveal_line3(cast2.into());
    });
}

fn start_first(laptop: &LaptopWindow, generation: u64) {
    let s = laptop.global::<Saver>();
    s.set_first_has_pair(false);
    s.set_first_revealed(false);
    s.set_first_heading("Which came out first?".into());
    s.set_first_sub("Finding a pair…".into());
    s.set_first_round("".into());
    s.set_first_gap("".into());
    s.set_first_ring(1.0);
    RT.with_borrow(|rt| rt.send(Command::LoadSaverPool { generation, size: POOL_SIZE_DEFAULT }));

    let tick_timer = Timer::default();
    let weak = laptop.as_weak();
    tick_timer.start(TimerMode::Repeated, Duration::from_secs(1), move || {
        let Some(l) = weak.upgrade() else { return };
        tick_first(&l);
    });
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

fn advance_first(rt: &mut SaverRuntime) -> bool {
    if let Some(p) = rt.pending_pool.take() {
        rt.pool = p;
    }
    let films: Vec<first::Film> = rt
        .pool
        .iter()
        .map(|m| first::Film {
            id: m.id.clone(),
            title: m.title.clone(),
            year: m.extra.year.unwrap_or(0),
        })
        .collect();
    let recent: Vec<String> = rt.seen_first.iter().cloned().collect();
    let Some((li, ri)) = first::pick(&films, rt.first_round_num, &recent) else {
        rt.first_round = None;
        return false;
    };
    let left = rt.pool[li].clone();
    let right = rt.pool[ri].clone();
    remember_cap(&mut rt.seen_first, &left.id, SEEN_CAP);
    remember_cap(&mut rt.seen_first, &right.id, SEEN_CAP);
    rt.first_round_num += 1;
    rt.trivia_posters.retain(|k, _| k == &left.id || k == &right.id);
    rt.first_round = Some(FirstRound { left, right, secs: 0 });
    true
}

fn tick_first(laptop: &LaptopWindow) {
    let changed = RT.with_borrow_mut(|rt| {
        if !rt.active || rt.face != "first" {
            return false;
        }
        if let Some(r) = rt.first_round.as_mut() {
            r.secs += 1;
            if r.secs >= first::ROUND_SECS {
                advance_first(rt);
            }
            true
        } else if !rt.pool.is_empty() {
            advance_first(rt)
        } else {
            false
        }
    });
    if changed {
        render_first(laptop);
    }
}

fn render_first(laptop: &LaptopWindow) {
    let s = laptop.global::<Saver>();
    RT.with_borrow(|rt| {
        let Some(r) = &rt.first_round else {
            s.set_first_has_pair(false);
            s.set_first_sub(if rt.pool.is_empty() { "Finding a pair…" } else { "" }.into());
            return;
        };
        let st = first::stage(r.secs);
        let lf = first::Film { id: r.left.id.clone(), title: r.left.title.clone(), year: r.left.extra.year.unwrap_or(0) };
        let rf = first::Film { id: r.right.id.clone(), title: r.right.title.clone(), year: r.right.extra.year.unwrap_or(0) };
        let lp = rt.trivia_posters.get(&r.left.id);
        let rp = rt.trivia_posters.get(&r.right.id);
        s.set_first_has_pair(true);
        s.set_first_revealed(st.revealed);
        s.set_first_ring(st.ring);
        s.set_first_round(format!("Round {}", rt.first_round_num).into());
        if st.revealed {
            s.set_first_heading(first::answer_heading(&lf, &rf).into());
            s.set_first_sub(format!("Next pair in {} s", st.next_in).into());
            s.set_first_gap(first::gap_text(&lf, &rf).into());
        } else {
            s.set_first_heading("Which came out first?".into());
            s.set_first_sub(format!("Answer in {} s · both from your library", st.next_in).into());
            s.set_first_gap("".into());
        }
        s.set_first_left(SaverFirstFilm {
            title: r.left.title.as_str().into(),
            year: if st.revealed { lf.year.to_string() } else { "????".into() }.into(),
            has_poster: lp.is_some(),
            poster: lp.cloned().unwrap_or_default(),
            older: lf.year <= rf.year,
        });
        s.set_first_right(SaverFirstFilm {
            title: r.right.title.as_str().into(),
            year: if st.revealed { rf.year.to_string() } else { "????".into() }.into(),
            has_poster: rp.is_some(),
            poster: rp.cloned().unwrap_or_default(),
            older: rf.year < lf.year,
        });
    });
}

fn start_thread(laptop: &LaptopWindow, generation: u64) {
    let films_model = RT.with_borrow(|rt| rt.thread_films.clone());
    let s = laptop.global::<Saver>();
    s.set_thread_films(ModelRc::from(films_model));
    s.set_thread_has_round(false);
    s.set_thread_revealed(false);
    s.set_thread_hint("".into());
    s.set_thread_answer("".into());
    s.set_thread_sub("Hanging the gallery…".into());
    RT.with_borrow_mut(|rt| rt.thread_retries = 0);
    RT.with_borrow(|rt| rt.send(Command::LoadSaverPool { generation, size: POOL_SIZE_THREAD }));

    let tick_timer = Timer::default();
    let weak = laptop.as_weak();
    tick_timer.start(TimerMode::Repeated, Duration::from_secs(1), move || {
        let Some(l) = weak.upgrade() else { return };
        tick_thread(&l);
    });
    let pool_timer = Timer::default();
    pool_timer.start(TimerMode::Repeated, POOL_REFRESH, move || {
        RT.with_borrow(|rt| {
            if rt.active && rt.generation == generation {
                rt.send(Command::LoadSaverPool { generation, size: POOL_SIZE_THREAD });
            }
        });
    });
    RT.with_borrow_mut(|rt| rt.timers = vec![tick_timer, pool_timer]);
}

fn advance_thread(rt: &mut SaverRuntime) -> bool {
    if let Some(p) = rt.pending_pool.take() {
        rt.pool = p;
    }
    let films: Vec<thread::Film> = rt
        .pool
        .iter()
        .map(|m| thread::Film {
            id: m.id.clone(),
            title: m.title.clone(),
            year: m.extra.year,
            cast: m.extra.cast.clone(),
            directors: m.extra.directors.clone(),
            collections: m.extra.collections.clone(),
        })
        .collect();
    let recent: Vec<String> = rt.seen_thread.iter().cloned().collect();
    let Some(t) = thread::find(&films, &recent) else {
        rt.thread_round = None;
        return false;
    };
    remember_cap(&mut rt.seen_thread, &t.value, THREAD_SEEN_CAP);
    let picked = [rt.pool[t.films[0]].clone(), rt.pool[t.films[1]].clone(), rt.pool[t.films[2]].clone()];
    let keep: HashSet<String> = picked.iter().map(|f| f.id.clone()).collect();
    rt.trivia_posters.retain(|k, _| keep.contains(k));
    let hints = thread::hints(&t);
    let answer = thread::answer(&t);
    rt.thread_round = Some(ThreadRound { films: picked, hints, answer, secs: 0 });
    true
}

fn tick_thread(laptop: &LaptopWindow) {
    let changed = RT.with_borrow_mut(|rt| {
        if !rt.active || rt.face != "thread" {
            return false;
        }
        if let Some(r) = rt.thread_round.as_mut() {
            r.secs += 1;
            if r.secs >= thread::ROUND_SECS {
                advance_thread(rt);
            }
            true
        } else {
            false
        }
    });
    if changed {
        render_thread(laptop);
    }
}

fn render_thread(laptop: &LaptopWindow) {
    let s = laptop.global::<Saver>();
    RT.with_borrow(|rt| {
        let Some(r) = &rt.thread_round else {
            s.set_thread_has_round(false);
            s.set_thread_sub(
                if rt.thread_retries >= THREAD_MAX_RETRIES {
                    "The gallery is rehanging…"
                } else {
                    "Hanging the gallery…"
                }
                .into(),
            );
            rt.thread_films.set_vec(Vec::new());
            return;
        };
        let st = thread::stage(r.secs);
        s.set_thread_has_round(true);
        s.set_thread_revealed(st.revealed);
        s.set_thread_hint_no(st.hints as i32);
        let hint_idx = (st.hints.saturating_sub(1) as usize).min(2);
        s.set_thread_hint(r.hints[hint_idx].as_str().into());
        s.set_thread_answer(r.answer.as_str().into());
        s.set_thread_sub(
            if st.revealed {
                format!("Next gallery in {} s", st.next_in)
            } else {
                format!("Answer in {} s", st.next_in)
            }
            .into(),
        );
        let rows: Vec<SaverThreadFilm> = r
            .films
            .iter()
            .map(|f| {
                let p = rt.trivia_posters.get(&f.id);
                SaverThreadFilm {
                    title: f.title.as_str().into(),
                    year: f.extra.year.map(|y| y.to_string()).unwrap_or_default().into(),
                    has_poster: p.is_some(),
                    poster: p.cloned().unwrap_or_default(),
                }
            })
            .collect();
        rt.thread_films.set_vec(rows);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;
    use tvdash_core::models::{MediaExtra, SourceKind};

    fn dt(h: u32, m: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 12, 15).unwrap().and_hms_opt(h, m, 0).unwrap()
    }

    #[test]
    fn weather_line_joins_sleep_without_empty_separators() {
        assert_eq!(format_weather_line("34°", "Cloudy", None), "34° and cloudy");
        assert_eq!(
            format_weather_line("34°", "Cloudy", Some("Sleep in 42 min")),
            "34° and cloudy  ·  Sleep in 42 min"
        );
        assert_eq!(format_weather_line("", "", Some("Sleep in 42 min")), "Sleep in 42 min");
        assert_eq!(format_weather_line("", "", None), "");
    }

    #[test]
    fn renders_paused_movie_and_unstarted_episode() {
        let movie = MediaItem {
            source: SourceKind::Plex,
            id: "1".into(),
            kind: MediaKind::Movie,
            title: "The Last Ferry".into(),
            subtitle: None,
            episode_label: None,
            duration_ms: Some(112 * 60 * 1000),
            resume_ms: Some(24 * 60 * 1000),
            poster: None,
            summary: None,
            extra: MediaExtra {
                year: Some(2019),
                genres: vec!["Mystery".into()],
                cast: vec!["June Okafor".into(), "Theo Lind".into(), "Extra".into()],
                content_rating: Some("PG-13".into()),
                ..Default::default()
            },
        };
        let r = render_slide(&movie, dt(18, 9), ClockFormat::H12);
        assert_eq!(r.title, "THE LAST FERRY");
        assert_eq!(r.title_px, 112.0);
        assert_eq!(r.line2, "JUNE OKAFOR  ·  THEO LIND");
        assert_eq!(r.line3, "RESUME NOW, OUT BY 7:37 PM");
        assert_eq!(r.booth_top, "Paused at 24 min");
        assert_eq!(r.booth_mid, "1 h 28 m left");
        assert_eq!(r.booth_bot, "PG-13  ·  Mystery  ·  2019");

        // 24 h format & unstarted episode
        let ep = MediaItem {
            source: SourceKind::Plex,
            id: "2".into(),
            kind: MediaKind::Episode,
            title: "Severance".into(),
            subtitle: Some("Woe's Hollow".into()),
            episode_label: Some("S2 · E4".into()),
            duration_ms: Some(50 * 60 * 1000),
            resume_ms: None,
            poster: None,
            summary: None,
            extra: MediaExtra { year: Some(2025), ..Default::default() },
        };
        let r2 = render_slide(&ep, dt(18, 9), ClockFormat::H24);
        assert_eq!(r2.line2, "S2 · E4 · WOE'S HOLLOW");
        assert_eq!(r2.line3, "START NOW, OUT BY 18:59");
        assert_eq!(r2.booth_top, "Ready when you are");
        assert_eq!(r2.booth_mid, "50 m");
        assert_eq!(r2.booth_bot, "2025");
    }

    #[test]
    fn guess_tiles_shrink_to_fit_24_letters() {
        let short = guess::tiles("The Last Ferry", guess::stage(0));
        assert_eq!(guess_tile_layout(&short), (124.0, 12.0, 36.0, 96.0));

        let long = guess::tiles("ABCDEFGHIJKLMNOPQRSTUVWX", guess::stage(0));
        let (tw, gap, _sw, font) = guess_tile_layout(&long);
        assert!(tw >= 60.0 && gap >= 10.0 && font >= 46.0);
        assert!(24.0 * tw + 23.0 * gap <= 1760.5);
    }

    #[test]
    fn guess_countdown_and_length_formatting() {
        assert_eq!(guess_countdown_text(guess::stage(31)), ("Guess the movie", "Next clue in 14 s".into()));
        assert_eq!(guess_countdown_text(guess::stage(66)), ("Guess the movie", "Answer in 9 s".into()));
        assert_eq!(guess_countdown_text(guess::stage(75)), ("It was…", "Next movie in 20 s".into()));
        assert_eq!(format_guess_length(Some(112 * 60 * 1000)), "1 h 52 min");
        assert_eq!(format_guess_length(Some(48 * 60 * 1000)), "48 min");
        assert_eq!(format_guess_length(None), "Not listed");
    }

    #[test]
    fn stack_clock_bitmap_and_labels() {
        let (c1, px1) = clock_bitmap_cells("6:09");
        assert_eq!(px1, 42);
        assert!(c1.iter().all(|c| (0..13).contains(&c.col) && (0..5).contains(&c.row)));

        let (c2, px2) = clock_bitmap_cells("12:34");
        assert_eq!(px2, 33);
        assert!(c2.iter().all(|c| (0..17).contains(&c.col) && (0..5).contains(&c.row)));

        assert_eq!(rows_cleared_label(14, 14), "rows cleared today");
        assert_eq!(rows_cleared_label(14, 18), "rows cleared tonight");
        assert_eq!(rows_cleared_label(1, 20), "row cleared tonight");

        let (t, long) = truncate_stack_title("A Very Long Movie Title That Needs Two Lines");
        assert!(long && t.ends_with('…'));
    }
}
