//! Saved pictures of the sections (docs/windows/windows-build-spec.md §4.4), for their windows in the
//! zoomed-out screen and in the startup. A page has its picture taken a while after it last changed.
//! They're kept as JPEGs in the cache folder, so the next start has them.

use std::cell::RefCell;
use std::hash::{DefaultHasher, Hasher};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use image::codecs::jpeg::JpegEncoder;
use image::{DynamicImage, RgbaImage, imageops};
use slint::{ComponentHandle, Image, Model, Rgba8Pixel, SharedPixelBuffer, Timer, TimerMode, VecModel};
use tracing::{debug, warn};
use tvdash_core::config::DashboardUi;

use super::{INFO, View, current, menu, zoom};
use crate::shell_tv::Tab;
use crate::{
    Artwork, Dash, Display, Intro, IntroStage, LaptopWindow, SettingsState, SiteEditor, SleepState, TickerSettings, TvUi,
    WeatherAlertState, WeatherCardState, WindowsPictureItem, WindowsState, tv_nav,
};

/// The page area on the 1920 × 1080 design, which is also the size of a picture.
const PAGE: [f32; 4] = [120.0, 142.0, 1680.0, 900.0];
/// After the last change. Taking one holds up the screen for a moment, so never right after a key.
const REST: Duration = Duration::from_millis(500);
/// When only the data changed since the last one, this long after that.
const AGAIN: Duration = Duration::from_secs(10);
const QUALITY: u8 = 85;

type Pixels = SharedPixelBuffer<Rgba8Pixel>;

#[derive(Default)]
struct State {
    /// In the order of `INFO.tabs`.
    pictures: [Option<Image>; 7],
    /// What the last one of each was made from, to leave out those that are the same.
    hashes: [u64; 7],
    /// Counts up. A picture that was overtaken by a later one is dropped.
    number: u64,
    newest: [u64; 7],
    /// The files were read, or are being read.
    loaded: bool,
    /// The section and what had focus in it, when the last one was taken.
    last: Option<(Tab, String, Instant)>,
    timer: Timer,
}

thread_local! {
    static S: RefCell<State> = RefCell::default();
}

fn slot(tab: Tab) -> usize {
    INFO.tabs.iter().position(|t| *t == tab).unwrap_or(0)
}

fn file(tab: Tab) -> Option<PathBuf> {
    let dirs = directories::ProjectDirs::from("", "", tvdash_core::APP_NAME)?;
    Some(dirs.cache_dir().join("windows-dashboard").join(format!("{tab:?}.jpg").to_lowercase()))
}

// ---- Showing them ----

fn item(tab: Tab) -> WindowsPictureItem {
    let picture = S.with_borrow(|s| s.pictures[slot(tab)].clone());
    WindowsPictureItem { there: picture.is_some(), picture: picture.unwrap_or_default() }
}

/// Bring the list up to date with the sections. Comparing pictures would take long, so only their
/// number is.
pub(super) fn show(laptop: &LaptopWindow) {
    let (ws, tabs) = (laptop.global::<WindowsState>(), zoom::tabs(laptop));
    if ws.get_pictures().row_count() != tabs.len() {
        let items: Vec<_> = tabs.into_iter().map(item).collect();
        ws.set_pictures(Rc::new(VecModel::from(items)).into());
    }
}

fn put(laptop: &LaptopWindow, tab: Tab, number: u64, hash: u64, pixels: Pixels) {
    let new = S.with_borrow_mut(|s| {
        let i = slot(tab);
        if number < s.newest[i] {
            return false;
        }
        s.newest[i] = number;
        s.hashes[i] = hash;
        s.pictures[i] = Some(Image::from_rgba8(pixels));
        true
    });
    if !new {
        return;
    }
    let pictures = laptop.global::<WindowsState>().get_pictures();
    let tabs = zoom::tabs(laptop);
    if pictures.row_count() != tabs.len() {
        show(laptop);
    } else if let Some(row) = tabs.iter().position(|t| *t == tab) {
        pictures.set_row_data(row, item(tab));
    }
}

// ---- From the last start ----

fn load(laptop: &LaptopWindow) {
    if cfg!(test) || S.with_borrow_mut(|s| std::mem::replace(&mut s.loaded, true)) {
        return;
    }
    let weak = laptop.as_weak();
    std::thread::spawn(move || {
        // Home first: the startup ends on it.
        for &tab in INFO.tabs {
            let Some(picture) = file(tab).and_then(|f| read(&f)) else { continue };
            let pixels = pixels(&picture);
            if weak.upgrade_in_event_loop(move |l| put(&l, tab, 0, 0, pixels)).is_err() {
                return;
            }
            // Each in a frame of its own.
            std::thread::sleep(Duration::from_millis(40));
        }
    });
}

fn read(file: &Path) -> Option<RgbaImage> {
    let picture = image::load_from_memory(&std::fs::read(file).ok()?).ok()?.to_rgba8();
    (picture.dimensions() == (PAGE[2] as u32, PAGE[3] as u32)).then_some(picture)
}

fn write(file: &Path, picture: RgbaImage) -> anyhow::Result<()> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut jpeg = Vec::new();
    JpegEncoder::new_with_quality(&mut jpeg, QUALITY).encode_image(&DynamicImage::ImageRgba8(picture).to_rgb8())?;
    // Never half a picture, also when the TV is switched off.
    let new = file.with_extension("new");
    std::fs::write(&new, jpeg)?;
    std::fs::rename(&new, file)?;
    Ok(())
}

fn pixels(picture: &RgbaImage) -> Pixels {
    Pixels::clone_from_slice(picture.as_raw(), picture.width(), picture.height())
}

// ---- Taking them ----

/// The section on screen, if it's the page its picture is of: not a letter, a game or an open part of
/// Settings, which could show an account.
fn on_screen(laptop: &LaptopWindow) -> Option<Tab> {
    let here = laptop.global::<Display>().get_dashboard_ui() == DashboardUi::Windows.as_str();
    if !here || !zoom::at_rest() || !tv_nav::page_below().is_empty() {
        return None;
    }
    Some(match current(laptop) {
        Some(View::Home) => Tab::Home,
        Some(View::Apps) => Tab::Apps,
        Some(View::Information) => Tab::Information,
        Some(View::Library) => Tab::Library,
        Some(View::Collections) => Tab::Collections,
        Some(View::Sports) => Tab::Sports,
        None if laptop.global::<TvUi>().get_screen() == "settings" && laptop.global::<SettingsState>().get_section().is_empty() => {
            Tab::Settings
        }
        _ => return None,
    })
}

/// Something is over the page.
fn covered(laptop: &LaptopWindow) -> bool {
    let (tv, dash) = (laptop.global::<TvUi>(), laptop.global::<Dash>());
    let (sleep, alert) = (laptop.global::<SleepState>(), laptop.global::<WeatherAlertState>());
    laptop.global::<Intro>().get_stage() != IntroStage::Done
        || menu::preview_open()
        || tv.get_ambient()
        || tv.get_video_on()
        || tv.get_confirm_quit()
        // The bar of what's playing is over it too.
        || matches!(dash.get_tv().mode.as_str(), "playing" | "paused")
        || dash.get_screensaver_open()
        || dash.get_next_ep_open()
        || !dash.get_toast().is_empty()
        || laptop.global::<SiteEditor>().get_open()
        || laptop.global::<Artwork>().get_open()
        || laptop.global::<TickerSettings>().get_skip_open()
        || alert.get_visible()
        || !alert.get_banner().is_empty()
        || laptop.global::<WeatherCardState>().get_visible()
        || sleep.get_picker_open()
        || sleep.get_phase() == "warn"
}

/// The page may have changed: take its picture once that's over.
pub(super) fn touch(laptop: &LaptopWindow, focus: &str) {
    load(laptop);
    show(laptop);
    let Some(tab) = on_screen(laptop) else {
        S.with_borrow(|s| s.timer.stop());
        return;
    };
    let (weak, focus) = (laptop.as_weak(), focus.to_owned());
    S.with_borrow_mut(|s| {
        let same = s.last.as_ref().filter(|(t, f, _)| *t == tab && *f == focus);
        let wait = same.map_or(REST, |(_, _, at)| AGAIN.saturating_sub(at.elapsed()).max(REST));
        s.timer.start(TimerMode::SingleShot, wait, move || {
            if let Some(l) = weak.upgrade() {
                take(&l, tab, focus.clone());
            }
        });
    });
}

fn take(laptop: &LaptopWindow, tab: Tab, focus: String) {
    // Tests keep out of the cache folder.
    if cfg!(test) || on_screen(laptop) != Some(tab) || covered(laptop) {
        return;
    }
    let shot = match laptop.window().take_snapshot() {
        Ok(shot) => shot,
        Err(e) => return debug!(error = %e, "no picture of the page"),
    };
    let (number, old) = S.with_borrow_mut(|s| {
        s.last = Some((tab, focus, Instant::now()));
        s.number += 1;
        (s.number, s.hashes[slot(tab)])
    });
    let scale = laptop.global::<TvUi>().get_u() * laptop.window().scale_factor();
    let weak = laptop.as_weak();
    std::thread::spawn(move || {
        let Some(picture) = page_area(&shot, scale) else { return };
        let hash = hash(&picture);
        if hash == old {
            return;
        }
        let pixels = pixels(&picture);
        // Without the app there's nobody to show it to, but the next start has it.
        let _ = weak.upgrade_in_event_loop(move |l| put(&l, tab, number, hash, pixels));
        if let Some(file) = file(tab)
            && let Err(e) = write(&file, picture)
        {
            warn!(error = %e, file = %file.display(), "couldn't save the picture of a section");
        }
    });
}

/// Cut the page out of a picture of the window. `scale`: pixels for each one of the design.
fn page_area(shot: &Pixels, scale: f32) -> Option<RgbaImage> {
    // The design is in the middle of a window that is wider than that.
    let left = (shot.width() as f32 - 1920.0 * scale) / 2.0;
    let [x, y, w, h] = PAGE.map(|v| v * scale);
    let (x, y, w, h) = ((left + x).round().max(0.0) as u32, y.round() as u32, w.round() as u32, h.round() as u32);
    if w == 0 || h == 0 || x + w > shot.width() || y + h > shot.height() {
        return None;
    }
    let line = shot.width() as usize * 4;
    let (from, to) = (x as usize * 4, (x + w) as usize * 4);
    let page = shot.as_bytes().chunks_exact(line).skip(y as usize).take(h as usize);
    let page = RgbaImage::from_raw(w, h, page.flat_map(|l| &l[from..to]).copied().collect())?;
    let (w, h) = (PAGE[2] as u32, PAGE[3] as u32);
    Some(if page.dimensions() == (w, h) { page } else { imageops::resize(&page, w, h, imageops::Triangle) })
}

fn hash(picture: &RgbaImage) -> u64 {
    let mut h = DefaultHasher::new();
    h.write(picture.as_raw());
    // 0 is "from the last start".
    h.finish().max(1)
}

/// For the snapshots, which have no event loop.
#[cfg(test)]
pub(super) fn take_now(laptop: &LaptopWindow) {
    let tab = on_screen(laptop).expect("a section");
    let shot = laptop.window().take_snapshot().unwrap();
    let picture = page_area(&shot, laptop.global::<TvUi>().get_u() * laptop.window().scale_factor()).unwrap();
    let number = S.with_borrow_mut(|s| {
        s.number += 1;
        s.number
    });
    put(laptop, tab, number, hash(&picture), pixels(&picture));
}

#[cfg(test)]
mod tests {
    use image::Rgba;

    use super::*;

    /// A window with the page area in another color.
    fn window(w: u32, h: u32, scale: f32) -> Pixels {
        let left = (w as f32 - 1920.0 * scale) / 2.0;
        let inside = |x: u32, y: u32| {
            let (x, y) = ((x as f32 + 0.5 - left) / scale, (y as f32 + 0.5) / scale);
            (120.0..1800.0).contains(&x) && (142.0..1042.0).contains(&y)
        };
        let picture = RgbaImage::from_fn(w, h, |x, y| Rgba(if inside(x, y) { [200, 10, 10, 255] } else { [0, 0, 0, 255] }));
        pixels(&picture)
    }

    #[test]
    fn only_the_page_is_on_it() {
        // 1080p, 4K, a laptop's window that is wider, and a small one.
        for (w, h, scale) in [(1920, 1080, 1.0), (3840, 2160, 2.0), (2200, 1080, 1.0), (960, 540, 0.5)] {
            let page = page_area(&window(w, h, scale), scale).unwrap();
            assert_eq!(page.dimensions(), (1680, 900));
            let red = |x, y| page.get_pixel(x, y).0 == [200, 10, 10, 255];
            assert!(red(2, 2) && red(1677, 2) && red(2, 897) && red(1677, 897), "{w} × {h}");
        }
        // Before the window has its size.
        assert!(page_area(&window(400, 300, 0.2), 1.0).is_none());
    }

    #[test]
    fn a_picture_is_the_same_from_its_file() {
        let dir = std::env::temp_dir().join(format!("tvdash-saved-{}", std::process::id()));
        let file = dir.join("sub").join("home.jpg");
        let picture = page_area(&window(1920, 1080, 1.0), 1.0).unwrap();
        write(&file, picture).unwrap();
        let back = read(&file).unwrap();
        let [r, g, b, a] = back.get_pixel(800, 400).0;
        assert!(r.abs_diff(200) < 6 && g.abs_diff(10) < 6 && b.abs_diff(10) < 6 && a == 255);
        // Another size is from another version, and half a file isn't a picture.
        write(&file, RgbaImage::new(10, 10)).unwrap();
        assert!(read(&file).is_none());
        std::fs::write(&file, [0xFF, 0xD8, 0xFF]).unwrap();
        assert!(read(&file).is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
