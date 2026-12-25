//! What the Library pages say about a title, its poster, its buttons and the backdrop behind it.

use std::cell::RefCell;
use std::time::Duration;

use chrono::{NaiveDateTime, TimeDelta};
use slint::{ComponentHandle, Model, ModelRc, Timer, TimerMode, VecModel};
use tvdash_core::Command;
use tvdash_core::config::ClockFormat;
use tvdash_core::models::{MediaItem, MediaKind, SourceKind};

use super::home::left_note;
use crate::bridge::float_library::{self as data, Title};
use crate::focus::Rect;
use crate::{FloatButtonItem, FloatPosterItem, FloatState, LaptopWindow, Library, format};

/// Rest on a title before its art appears.
const ART_AFTER: Duration = Duration::from_millis(300);

pub(super) fn key(t: &Title) -> &str {
    &t.item.id
}

/// Episodes watched and in all, of a show or of the show an episode belongs to.
fn episodes(t: &Title) -> Option<(u32, u32)> {
    let show = match t.item.kind {
        MediaKind::Series => &t.item,
        _ => t.show.as_ref()?,
    };
    let total = show.extra.leaf_count.filter(|n| *n > 0)?;
    Some((show.extra.viewed_leaf_count.unwrap_or(0).min(total), total))
}

pub(super) fn started(i: &MediaItem) -> bool {
    i.resume_ms.unwrap_or(0) > 0
}

/// The bar on a poster: time for movies, episodes for shows. 0 hides it.
pub(super) fn bar(t: &Title) -> f32 {
    if t.item.kind == MediaKind::Movie {
        return if started(&t.item) { t.item.progress().unwrap_or(0.0) } else { 0.0 };
    }
    episodes(t).filter(|(seen, total)| seen < total).map_or(0.0, |(seen, total)| seen as f32 / total as f32)
}

pub(super) fn watched(t: &Title) -> bool {
    if t.item.kind == MediaKind::Movie {
        return !started(&t.item) && t.item.extra.view_count.unwrap_or(0) > 0;
    }
    episodes(t).is_some_and(|(seen, total)| seen == total)
}

/// An episode's own year says little about its show.
fn about(t: &Title) -> &MediaItem {
    t.show.as_ref().unwrap_or(&t.item)
}

pub(super) fn year(t: &Title) -> Option<String> {
    about(t).extra.year.map(|y| y.to_string())
}

/// "2019 · Mystery · June Okafor, Theo Lind", "2022 · Drama · 13 of 19 episodes watched".
/// Strips have no room for the cast and say how much is left.
pub(super) fn line(t: &Title, strip: bool) -> String {
    let i = about(t);
    let last = if t.item.kind != MediaKind::Movie {
        episodes(t).map(|(seen, total)| match seen {
            0 => format!("{total} {}", if total == 1 { "episode" } else { "episodes" }),
            _ => format!("{seen} of {total} episodes watched"),
        })
    } else if strip {
        let dur = t.item.duration_ms.filter(|d| *d > 0);
        dur.map(|d| match t.item.resume_ms.filter(|p| *p > 0) {
            Some(pos) => format!("{} left", format::length(d.saturating_sub(pos))),
            None => format::length(d),
        })
    } else {
        let cast = i.extra.cast.iter().take(2).cloned().collect::<Vec<_>>().join(", ");
        Some(cast).filter(|c| !c.is_empty())
    };
    [year(t), i.extra.genres.first().cloned(), last].into_iter().flatten().collect::<Vec<_>>().join(" · ")
}

/// "1 h 15 min left · ends 5:41 PM"; the whole length when it isn't started.
pub(super) fn note(i: &MediaItem, now: NaiveDateTime, clock: ClockFormat) -> String {
    let Some(dur) = i.duration_ms.filter(|d| *d > 0) else { return String::new() };
    if let Some(pos) = i.resume_ms.filter(|p| *p > 0) {
        return left_note(pos, dur, now, clock);
    }
    let ends = now + TimeDelta::milliseconds(dur.min(i64::MAX as u64) as i64);
    format!("{} · ends {}", format::length(dur), format::hm(ends, clock))
}

/// Ids and labels. Only Plex titles have a page.
fn buttons(t: &Title) -> Vec<(&'static str, String)> {
    let i = &t.item;
    let verb = if started(i) { "Resume" } else { "Play" };
    let ep = i.episode_label.as_deref().map(|e| e.replace(" · ", " ")).filter(|e| !e.is_empty());
    let mut out = vec![("btn:play", ep.map_or(verb.to_string(), |e| format!("{verb} {e}")))];
    if started(i) {
        out.push(("btn:start", "From start".into()));
    }
    if i.source == SourceKind::Plex {
        out.push(("btn:page", if i.kind == MediaKind::Movie { "Movie page" } else { "Show page" }.into()));
    }
    out
}

/// Widths of the buttons, for `nav::pills`.
pub(super) fn button_widths(buttons: impl Iterator<Item = FloatButtonItem>) -> Vec<(String, f32)> {
    buttons
        .enumerate()
        .map(|(i, b)| {
            let (px, pad) = if i == 0 { (22.0, 47.0) } else { (20.0, 26.0) };
            (b.id.to_string(), super::nav::pill_w(&b.label, px, pad))
        })
        .collect()
}

/// Change only the rows that differ, so nothing is rebuilt under the pointer.
pub(super) fn update<T: Clone + PartialEq + 'static>(old: ModelRc<T>, new: Vec<T>, set: impl FnOnce(ModelRc<T>)) {
    if old.row_count() == new.len() {
        for (i, item) in new.into_iter().enumerate() {
            if old.row_data(i).as_ref() != Some(&item) {
                old.set_row_data(i, item);
            }
        }
    } else {
        set(ModelRc::new(VecModel::from(new)));
    }
}

pub(super) fn show_posters(laptop: &LaptopWindow, titles: &[Title], rect: impl Fn(usize) -> Rect) {
    let fs = laptop.global::<FloatState>();
    let new = titles
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let r = rect(i);
            FloatPosterItem {
                key: key(t).into(),
                title: t.item.title.as_str().into(),
                note: "".into(),
                has_poster: t.poster.is_some(),
                poster: t.poster.clone().unwrap_or_default(),
                progress: bar(t),
                watched: watched(t),
                x: r.x,
                y: r.y,
                h: r.h,
            }
        })
        .collect();
    update(fs.get_lib_posters(), new, |m| fs.set_lib_posters(m));
}

/// The title the page is about.
pub(super) fn show_hero(laptop: &LaptopWindow, t: Option<&Title>, strip: bool) {
    let fs = laptop.global::<FloatState>();
    let (clock, _) = crate::clock::format();
    let buttons = t.map(buttons).unwrap_or_default();
    fs.set_lib_title(t.map(|t| t.item.title.as_str()).unwrap_or_default().into());
    fs.set_lib_line(t.map(|t| line(t, strip)).unwrap_or_default().into());
    // The show's own text: an episode's gives away what happens.
    let summary = t.and_then(|t| about(t).summary.clone().or(t.item.summary.clone()));
    fs.set_lib_summary(summary.unwrap_or_default().trim().into());
    fs.set_lib_progress(t.filter(|t| started(&t.item)).and_then(|t| t.item.progress()).unwrap_or(0.0));
    fs.set_lib_note(t.map(|t| note(&t.item, crate::clock::now_local(), clock)).unwrap_or_default().into());
    let items = buttons.into_iter().map(|(id, label)| FloatButtonItem { id: id.into(), label: label.into() });
    update(fs.get_lib_buttons(), items.collect(), |m| fs.set_lib_buttons(m));
}

pub(super) fn play(laptop: &LaptopWindow, t: &Title, resume: bool) {
    if t.item.source == SourceKind::Plex {
        // Asks Plex where it was stopped.
        laptop.global::<Library>().invoke_play_key(t.item.id.as_str().into(), resume);
    } else {
        let mut item = t.item.clone();
        if !resume {
            item.resume_ms = None;
        }
        data::send(Command::Play(item));
    }
}

/// OK on a poster. Titles without a page play.
pub(super) fn open(laptop: &LaptopWindow, t: &Title) {
    let lib = laptop.global::<Library>();
    let id = t.item.id.as_str().into();
    match t.item.kind {
        _ if t.item.source != SourceKind::Plex => play(laptop, t, true),
        MediaKind::Movie => lib.invoke_open_movie(id),
        _ => lib.invoke_open_show(id),
    }
}

/// OK on a button of the title.
pub(super) fn press(laptop: &LaptopWindow, t: &Title, button: &str) {
    match button {
        "btn:play" => play(laptop, t, true),
        "btn:start" => play(laptop, t, false),
        "btn:page" => open(laptop, t),
        _ => {}
    }
}

// ---- Backdrop ----

#[derive(Default)]
struct Art {
    want: Option<MediaItem>,
    near: Vec<MediaItem>,
    /// Focus rested on it: its art shows as soon as it's there.
    settled: bool,
    timer: Timer,
}

thread_local! {
    static ART: RefCell<Art> = RefCell::new(Art::default());
    /// Posters last asked for.
    static ASKED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// The backdrop follows title `i` once focus rests on it.
pub(super) fn follow_art(laptop: &LaptopWindow, titles: &[Title], i: usize) {
    let Some(t) = titles.get(i) else {
        ART.with_borrow_mut(|a| {
            a.want = None;
            a.timer.stop();
        });
        laptop.global::<FloatState>().set_lib_has_art(false);
        return;
    };
    let same = ART.with_borrow(|a| a.want.as_ref().is_some_and(|w| (w.source, &w.id) == (t.item.source, &t.item.id)));
    if same {
        if ART.with_borrow(|a| a.settled) {
            show_art(laptop, false);
        }
        return;
    }
    let first = ART.with_borrow_mut(|a| {
        let first = a.want.is_none();
        a.want = Some(t.item.clone());
        a.near = [i.checked_sub(1), Some(i + 1)].into_iter().flatten().filter_map(|n| titles.get(n)).map(|t| t.item.clone()).collect();
        a.settled = false;
        first
    });
    if first {
        show_art(laptop, true);
        return;
    }
    let weak = laptop.as_weak();
    ART.with_borrow(|a| {
        a.timer.start(TimerMode::SingleShot, ART_AFTER, move || {
            if let Some(l) = weak.upgrade() {
                show_art(&l, true);
            }
        });
    });
}

/// Another page with a backdrop: not the last page's art while its own settles.
pub(super) fn drop_art(laptop: &LaptopWindow) {
    follow_art(laptop, &[], 0);
}

fn show_art(laptop: &LaptopWindow, ask: bool) {
    let Some((want, near)) = ART.with_borrow_mut(|a| {
        a.settled = true;
        a.want.clone().map(|w| (w, a.near.clone()))
    }) else {
        return;
    };
    let fs = laptop.global::<FloatState>();
    let Some(img) = data::art(&want, &near, ask) else { return };
    fs.set_lib_has_art(img.is_some());
    if let Some(img) = img {
        fs.set_lib_art(img);
    }
}

/// Ask for the posters in `titles` that aren't there. Only what's on screen: a letter can hold more
/// titles than the cache does.
pub(super) fn ask_posters(titles: &[Title]) {
    let missing: Vec<&Title> = titles.iter().filter(|t| t.poster.is_none()).collect();
    let ids: Vec<String> = missing.iter().map(|t| key(t).to_string()).collect();
    if ids.is_empty() || ASKED.with_borrow(|a| *a == ids) {
        return;
    }
    ASKED.set(ids);
    data::send(Command::FetchPosters(missing.into_iter().map(|t| t.item.clone()).collect()));
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use tvdash_core::models::MediaExtra;

    pub fn movie(id: &str, resume_min: u64, views: u32) -> Title {
        Title {
            item: MediaItem {
                source: SourceKind::Plex,
                id: id.into(),
                kind: MediaKind::Movie,
                title: format!("Film {id}"),
                subtitle: None,
                episode_label: None,
                duration_ms: Some(120 * 60_000),
                resume_ms: (resume_min > 0).then_some(resume_min * 60_000),
                poster: Some("p".into()),
                summary: None,
                extra: MediaExtra {
                    year: Some(2019),
                    genres: vec!["Mystery".into(), "Drama".into()],
                    cast: vec!["June Okafor".into(), "Theo Lind".into(), "Third".into()],
                    view_count: Some(views),
                    ..Default::default()
                },
            },
            show: None,
            poster: None,
        }
    }

    fn series(seen: u32, total: u32) -> MediaItem {
        let mut s = movie("show", 0, 0).item;
        s.kind = MediaKind::Series;
        s.duration_ms = None;
        s.extra.year = Some(2015);
        (s.extra.leaf_count, s.extra.viewed_leaf_count) = (Some(total), Some(seen));
        s
    }

    fn episode(show: Option<MediaItem>, resume_min: u64) -> Title {
        let mut t = movie("ep", resume_min, 0);
        t.item.kind = MediaKind::Episode;
        t.item.episode_label = Some("S2 · E5".into());
        t.show = show;
        t
    }

    #[test]
    fn movies_say_who_is_in_them_and_how_long_is_left() {
        let at = chrono::NaiveDate::from_ymd_opt(2026, 12, 24).unwrap().and_hms_opt(16, 26, 0).unwrap();
        let t = movie("1", 45, 0);
        assert_eq!(line(&t, false), "2019 · Mystery · June Okafor, Theo Lind");
        assert_eq!(line(&t, true), "2019 · Mystery · 1 h 15 min left");
        assert_eq!(note(&t.item, at, ClockFormat::H12), "1 h 15 min left · ends 5:41 PM");
        let labels = |t: &Title| buttons(t).into_iter().map(|(_, l)| l).collect::<Vec<_>>();
        assert_eq!(labels(&t), ["Resume", "From start", "Movie page"]);
        assert!((bar(&t) - 0.375).abs() < 0.001 && !watched(&t));

        let new = movie("2", 0, 0);
        assert_eq!(note(&new.item, at, ClockFormat::H12), "2 h · ends 6:26 PM");
        assert_eq!(labels(&new), ["Play", "Movie page"]);
        assert_eq!((bar(&new), watched(&new)), (0.0, false));
        // Watched, and watched again halfway.
        assert!(watched(&movie("3", 0, 2)) && !watched(&movie("4", 30, 2)));
    }

    #[test]
    fn shows_count_episodes() {
        let t = episode(Some(series(13, 19)), 20);
        assert_eq!(line(&t, false), "2015 · Mystery · 13 of 19 episodes watched");
        assert_eq!(buttons(&t)[0].1, "Resume S2 E5");
        assert_eq!(buttons(&t)[2].1, "Show page");
        assert!((bar(&t) - 13.0 / 19.0).abs() < 0.001);
        // The counts aren't in yet: no bar rather than the episode's time.
        assert_eq!(bar(&episode(None, 20)), 0.0);
        assert_eq!(buttons(&episode(None, 0))[0].1, "Play S2 E5");

        let of = |seen, total| Title { item: series(seen, total), show: None, poster: None };
        assert_eq!(line(&of(0, 8), false), "2015 · Mystery · 8 episodes");
        assert!(watched(&of(8, 8)) && bar(&of(8, 8)) == 0.0 && !watched(&of(0, 0)));
    }

    #[test]
    fn titles_without_a_page_have_no_page_button() {
        let mut t = movie("1", 10, 0);
        t.item.source = SourceKind::Jellyfin;
        assert_eq!(buttons(&t).len(), 2);
    }
}
