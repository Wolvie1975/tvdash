//! Times the two things the Windows dashboard's zoom depends on: taking a picture of a page, and
//! growing that picture between 0.25 and 1 (docs/windows/windows-build-spec.md §4.4, §4.5 and W0).
//!
//!   zoom-test         full screen, at the TV's own resolution
//!   zoom-test --4k    a 3840 × 2160 window, on any screen (it may hang over the edges)
//!
//! It zooms by itself, prints the times and adds them to target/zoom-test/report.txt. Esc stops it.

use std::cell::RefCell;
use std::io::Write;
use std::path::Path;
use std::rc::Rc;
use std::sync::Mutex;
use std::task::{Poll, Waker};
use std::time::{Duration, Instant};

use image::{RgbaImage, codecs::jpeg::JpegEncoder, imageops};
use slint::{
    ComponentHandle, Image, ModelRc, PhysicalSize, RenderingState, Rgba8Pixel, SharedPixelBuffer, Timer, TimerMode,
    VecModel,
};

slint::slint! {
    component Page inherits Rectangle {
        in property <length> u;
        in property <[image]> posters;
        Text { x: 24 * u; y: 60 * u; text: "Up next · Season 2, Episode 5"; color: #D3D9E4; font-size: 24 * u; font-weight: 600; }
        Text { x: 24 * u; y: 100 * u; text: "Severance"; color: #F1F3F7; font-size: 128 * u; font-weight: 700; letter-spacing: -2.5 * u; }
        Text { x: 24 * u; y: 260 * u; text: "“Trojan's Horse” · 48 min left"; color: #D3D9E4; font-size: 26 * u; }
        for label[i] in ["Resume", "Episodes", "From start"]: Rectangle {
            x: (24 + i * 210) * u;
            y: 340 * u;
            width: 190 * u;
            height: 68 * u;
            border-radius: 12 * u;
            background: i == 0 ? #F1F3F7 : #FFFFFF2E;
            Text { text: label; color: i == 0 ? #11151F : #F1F3F7; font-size: 24 * u; font-weight: 600; }
        }
        Rectangle {
            x: 0;
            y: 460 * u;
            width: 1680 * u;
            height: 440 * u;
            border-radius: 18 * u;
            border-width: 1px;
            border-color: #FFFFFF24;
            background: #0F1420E0;
            Text { x: 24 * u; y: 18 * u; text: "Continue watching"; color: #F1F3F7; font-size: 24 * u; font-weight: 600; }
            for poster[i] in root.posters: Rectangle {
                x: (24 + i * 204) * u;
                y: 64 * u;
                width: 190 * u;
                height: 285 * u;
                border-radius: 12 * u;
                clip: true;
                Image { width: 100%; height: 100%; source: poster; image-fit: cover; }
                Rectangle { y: parent.height * 0.6; height: parent.height * 0.4; background: @linear-gradient(180deg, #00000000 0%, #000000C0 100%); }
                Text { x: 12 * u; y: 236 * u; text: "Title " + (i + 1); color: #F1F3F7; font-size: 20 * u; font-weight: 600; }
                Rectangle { x: 12 * u; y: 270 * u; width: 120 * u; height: 5 * u; background: #F1F3F7; }
            }
            for poster[i] in root.posters: Text {
                x: (24 + i * 204) * u;
                y: 366 * u;
                text: "1 h 12 m left";
                color: #A0A6B5;
                font-size: 18 * u;
            }
        }
    }

    export component Zoom inherits Window {
        in property <image> backdrop;
        in property <[image]> posters;
        in property <image> open-picture;
        in property <[image]> others;
        in property <string> note;
        // The pictures are on screen.
        in property <bool> pictures;
        // The live page is on screen.
        in property <bool> live: true;
        // Zoomed out, or on the way there.
        in property <bool> zoomed-out;
        // The open picture is fading out over the live page.
        in property <bool> faded;

        property <length> u: self.width / 1920;
        property <float> t: root.zoomed-out ? 1 : 0;
        animate t { duration: 600ms; easing: cubic-bezier(0.3, 0.7, 0.2, 1); }
        property <float> open-opacity: root.faded ? 0 : 1;
        animate open-opacity { duration: 150ms; }

        pure function slot-x(i: int) -> length { (i < 4 ? 60 + 460 * i : 290 + 460 * (i - 4)) * u }
        pure function slot-y(i: int) -> length { (i < 4 ? 290 : 615) * u }

        title: "tvdash zoom test";
        background: #0B1020;

        Image { width: 100%; height: 100%; source: root.backdrop; image-fit: cover; }
        // Always drawn, so `t` and the fade have a value to start from.
        Rectangle { background: #0B1020; opacity: 0.35 + 0.25 * root.t; }
        Rectangle { width: 1px; height: 1px; opacity: root.open-opacity; }

        if root.live: Page {
            x: 120 * u;
            y: 142 * u;
            width: 1680 * u;
            height: 900 * u;
            u: root.u;
            posters: root.posters;
        }

        if root.pictures: Rectangle {
            width: 100%;
            height: 100%;
            for picture[i] in root.others: Image {
                x: root.slot-x(i + 1);
                y: root.slot-y(i + 1);
                width: 420 * u;
                height: 225 * u;
                source: picture;
                image-fit: fill;
                opacity: root.t;
            }
        }
        if root.pictures: Image {
            x: 120 * u + (root.slot-x(0) - 120 * u) * root.t;
            y: 142 * u + (root.slot-y(0) - 142 * u) * root.t;
            width: (1680 - 1260 * root.t) * u;
            height: (900 - 675 * root.t) * u;
            source: root.open-picture;
            image-fit: fill;
            opacity: root.open-opacity;
        }

        Rectangle {
            x: 0;
            y: 0;
            height: 104 * u;
            background: #0F1420F0;
            Text { text: root.note; color: #F1F3F7; font-size: 24 * u; }
        }

        forward-focus: keys;
        keys := FocusScope {
            width: 0;
            height: 0;
            key-pressed(event) => {
                if (event.text == Key.Escape) {
                    root.stop();
                    return accept;
                }
                reject
            }
        }
        callback stop();
    }
}

/// Everything printed, for the report file.
static REPORT: Mutex<String> = Mutex::new(String::new());

macro_rules! say {
    ($($text:tt)*) => {{
        let line = format!($($text)*);
        println!("{line}");
        let mut report = REPORT.lock().unwrap();
        report.push_str(&line);
        report.push('\n');
    }};
}

fn save_report() -> std::io::Result<()> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/zoom-test");
    std::fs::create_dir_all(&dir)?;
    let mut file = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("report.txt"))?;
    writeln!(file, "{}\n----------------------------------------\n", REPORT.lock().unwrap())
}

/// The other six sections, from the design.
const OTHERS: [&str; 6] = ["Apps", "Information", "Library", "Collections", "Scoreboard", "Settings"];
/// The page area in the 1920 × 1080 design.
const PAGE: [f32; 4] = [120.0, 142.0, 1680.0, 900.0];

/// When each frame was started and finished.
#[derive(Default)]
struct Frames {
    on: bool,
    began: Option<Instant>,
    done: Vec<(Instant, Instant)>,
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

async fn sleep(millis: u64) {
    let state: Rc<RefCell<(bool, Option<Waker>)>> = Rc::default();
    let timer = Timer::default();
    let fired = state.clone();
    timer.start(TimerMode::SingleShot, Duration::from_millis(millis), move || {
        let waker = {
            let mut s = fired.borrow_mut();
            s.0 = true;
            s.1.take()
        };
        if let Some(w) = waker {
            w.wake();
        }
    });
    std::future::poll_fn(|cx| {
        let mut s = state.borrow_mut();
        if s.0 {
            Poll::Ready(())
        } else {
            s.1 = Some(cx.waker().clone());
            Poll::Pending
        }
    })
    .await;
}

fn to_slint(img: &RgbaImage) -> Image {
    Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(img.as_raw(), img.width(), img.height()))
}

fn page_area(img: &RgbaImage) -> RgbaImage {
    let s = img.width() as f32 / 1920.0;
    let [x, y, w, h] = PAGE.map(|v| (v * s).round() as u32);
    imageops::crop_imm(img, x, y, w, h).to_image()
}

/// Something with detail in it to stand in for artwork.
fn artwork(w: u32, h: u32, seed: u32) -> Image {
    to_slint(&RgbaImage::from_fn(w, h, |x, y| {
        let (fx, fy) = (x as f32 / w as f32, y as f32 / h as f32);
        let wave = ((fx * 9.0 + seed as f32).sin() * (fy * 7.0).cos() + 1.0) * 40.0;
        let noise = (x.wrapping_mul(7919) ^ y.wrapping_mul(104_729)) % 14;
        let base = 40.0 + 70.0 * (1.0 - fy) + wave + noise as f32;
        let tone = (seed * 53 % 90) as f32;
        image::Rgba([(base * 0.7 + tone) as u8, base as u8, (base + 60.0 - tone / 2.0) as u8, 255])
    }))
}

/// Start one part of the animation and describe the frames it gave. Returns the late ones.
async fn measure(frames: &Rc<RefCell<Frames>>, what: &str, wait: u64, start: impl FnOnce()) -> usize {
    {
        let mut f = frames.borrow_mut();
        f.done.clear();
        f.began = None;
        f.on = true;
    }
    let t0 = Instant::now();
    start();
    sleep(wait).await;
    let mut f = frames.borrow_mut();
    f.on = false;
    if f.done.len() < 3 {
        say!("    {what:<10} only {} frames were drawn", f.done.len());
        return f.done.len().max(1);
    }
    let first = ms(f.done[0].1 - t0);
    let gaps: Vec<f64> = f.done.windows(2).map(|w| ms(w[1].1 - w[0].1)).collect();
    let mut sorted = gaps.clone();
    sorted.sort_by(f64::total_cmp);
    let draw = f.done.iter().map(|(a, b)| ms(*b - *a)).fold(0.0, f64::max);
    let late = gaps.iter().filter(|g| **g > 25.0).count();
    say!(
        "    {what:<10} {:>3} frames · first after {first:>5.1} ms · usually {:>4.1} ms apart, worst {:>5.1} · slowest to draw {draw:>5.1} · {late} late",
        f.done.len(),
        sorted[sorted.len() / 2],
        sorted[sorted.len() - 1],
    );
    late
}

async fn run(ui: Zoom, four_k: bool, frames: Rc<RefCell<Frames>>, others: Vec<RgbaImage>) -> Result<(), String> {
    sleep(2000).await;
    if !four_k && !ui.window().is_fullscreen() {
        ui.window().set_fullscreen(true);
        sleep(1000).await;
    }
    let size = ui.window().size();
    say!(
        "{}: window {} × {} pixels, scale {}, full screen: {}\n",
        if four_k { "--4k" } else { "Full screen" },
        size.width,
        size.height,
        ui.window().scale_factor(),
        ui.window().is_fullscreen(),
    );

    say!("0. Without pictures: the page as it is, while a dark layer over the backdrop changes");
    ui.set_note("0 of 2 · nothing moves".into());
    sleep(500).await;
    for _ in 0..3 {
        for zoomed_out in [true, false] {
            measure(&frames, "baseline", 750, || ui.set_zoomed_out(zoomed_out)).await;
            sleep(300).await;
        }
    }

    say!("\n1. Taking a picture of the page (the goal is under 50 ms)");
    ui.set_note("1 of 2 · taking pictures".into());
    sleep(300).await;
    let (mut page, mut slowest) = (RgbaImage::new(1, 1), 0.0f64);
    for n in 1..=6 {
        let t = Instant::now();
        let shot = ui.window().take_snapshot().map_err(|e| format!("taking a picture: {e}"))?;
        let took = ms(t.elapsed());
        let t = Instant::now();
        let full = RgbaImage::from_raw(shot.width(), shot.height(), shot.as_bytes().to_vec()).ok_or("pixels")?;
        page = page_area(&full);
        let crop = ms(t.elapsed());
        say!("    {n}: picture {took:>5.1} ms, cropping it {crop:>5.1} ms");
        slowest = slowest.max(took + crop);
        sleep(250).await;
    }

    let mut results = Vec::new();
    say!("\n2. The zoom (at 60 Hz frames are 16.7 ms apart; over 25 ms is late)");
    let sizes = [("as on screen", page.width(), page.height()), ("1680 × 900", 1680, 900), ("1260 × 675", 1260, 675)];
    for (i, (name, w, h)) in sizes.into_iter().enumerate() {
        if i > 0 && w >= page.width() {
            continue;
        }
        let fit = |img: &RgbaImage| {
            if (img.width(), img.height()) == (w, h) {
                img.clone()
            } else {
                imageops::resize(img, w, h, imageops::Triangle)
            }
        };
        let t = Instant::now();
        let open = fit(&page);
        let resize = ms(t.elapsed());
        let t = Instant::now();
        let mut jpeg = Vec::new();
        JpegEncoder::new_with_quality(&mut jpeg, 85)
            .encode_image(&image::DynamicImage::ImageRgba8(open.clone()).to_rgb8())
            .map_err(|e| format!("JPEG: {e}"))?;
        let encode = ms(t.elapsed());
        let memory = w as f64 * h as f64 * 4.0 * 7.0 / 1e6;
        say!("\n  Pictures of {w} × {h} ({name}): {memory:.0} MB for seven");
        say!("    off the UI thread: resize {resize:.0} ms, JPEG {encode:.0} ms and {} kB", jpeg.len() / 1000);
        let rest: Vec<RgbaImage> = others.iter().map(&fit).collect();
        ui.set_note(format!("2 of 2 · watch the zoom · pictures of {w} × {h}").into());

        let mut late = 0;
        for _ in 0..3 {
            // Back to solid while the pictures are hidden, so it doesn't fade in during the zoom.
            ui.set_faded(false);
            // New images each time, so the first frame has to load them, as in the app.
            ui.set_open_picture(to_slint(&open));
            ui.set_others(ModelRc::new(VecModel::from(rest.iter().map(to_slint).collect::<Vec<_>>())));
            sleep(500).await;
            late += measure(&frames, "out", 750, || {
                ui.set_pictures(true);
                ui.set_live(false);
                ui.set_zoomed_out(true);
            })
            .await;
            sleep(700).await;
            late += measure(&frames, "in", 750, || ui.set_zoomed_out(false)).await;
            late += measure(&frames, "page back", 250, || {
                ui.set_live(true);
                ui.set_faded(true);
            })
            .await;
            ui.set_pictures(false);
            sleep(500).await;
        }
        results.push((format!("{w} × {h}"), late));
    }

    say!("\nIn short, at {} × {}:", size.width, size.height);
    say!(
        "    slowest picture, with cropping: {slowest:.0} ms ({})",
        if slowest < 50.0 { "under 50" } else { "TOO SLOW" }
    );
    for (name, late) in results {
        say!("    late frames in 3 zooms out and in, pictures of {name}: {late}");
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let four_k = match std::env::args().nth(1).as_deref() {
        None => false,
        Some("--4k") => true,
        Some(other) => return Err(format!("unknown option {other}; there is only --4k").into()),
    };
    // As in the app (main.rs).
    slint::BackendSelector::new().backend_name("winit".into()).require_opengl().select()?;

    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/windows/concepts");
    let mut others = Vec::new();
    for name in OTHERS {
        let path = dir.join(format!("Windows{name}.png"));
        others.push(page_area(&image::open(&path).map_err(|e| format!("{}: {e}", path.display()))?.to_rgba8()));
    }

    let ui = Zoom::new()?;
    ui.set_backdrop(artwork(1920, 1080, 3));
    ui.set_posters(ModelRc::new(VecModel::from((0..8).map(|i| artwork(300, 450, i)).collect::<Vec<_>>())));
    ui.on_stop(|| {
        let _ = slint::quit_event_loop();
    });

    let frames: Rc<RefCell<Frames>> = Rc::default();
    let seen = frames.clone();
    ui.window()
        .set_rendering_notifier(move |state, _| {
            let mut f = seen.borrow_mut();
            if !f.on {
                return;
            }
            match state {
                RenderingState::BeforeRendering => f.began = Some(Instant::now()),
                RenderingState::AfterRendering => {
                    if let Some(began) = f.began.take() {
                        f.done.push((began, Instant::now()));
                    }
                }
                _ => {}
            }
        })
        .map_err(|e| format!("watching the frames: {e:?}"))?;

    if four_k {
        ui.window().set_size(PhysicalSize::new(3840, 2160));
    } else {
        ui.window().set_fullscreen(true);
    }
    ui.show()?;

    let window = ui.clone_strong();
    slint::spawn_local(async move {
        if let Err(e) = run(window, four_k, frames, others).await {
            say!("{e}");
        }
        let _ = slint::quit_event_loop();
    })?;
    slint::run_event_loop()?;
    save_report()?;
    Ok(())
}
