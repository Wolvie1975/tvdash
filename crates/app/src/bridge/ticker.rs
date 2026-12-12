//! Ticker feed → `TickerState` (the bar over Plex video), plus its Central Time clock; and
//! Settings › Ticker (`TickerSettings`): its bubbles, panel, capsules, live preview and SKIP IN
//! picker.

use std::cell::RefCell;
use std::time::Duration;

use chrono::Utc;
use chrono_tz::America::Chicago;
use slint::{ComponentHandle, Image, Model, ModelRc, VecModel, Weak};
use tokio::sync::watch;

use tvdash_core::{Command, config::TickerConfig};

use crate::{
    Accounts, LaptopWindow, TickerHeadUi, TickerItemUi, TickerSettings, TickerSkipUi, TickerSourceUi, TickerState,
    ticker::{self as tk, TickerFeed, TickerItem, TickerKind, TickerPreview},
};

thread_local! {
    /// `[ticker]` as Settings last saved it (UI thread only).
    static CFG: RefCell<TickerConfig> = RefCell::new(TickerConfig::default());
    /// The latest Settings fetch.
    static PREVIEW: RefCell<TickerPreview> = RefCell::new(TickerPreview::default());
    /// The items last given to `TickerState`, to redo them as team logos arrive.
    static ITEMS: RefCell<Vec<TickerItem>> = const { RefCell::new(Vec::new()) };
    /// The loop last given to Settings' live preview (`None`: not given yet).
    static PREVIEW_LOOP: RefCell<Option<Vec<TickerItem>>> = const { RefCell::new(None) };
}

/// Central Time without AM/PM, e.g. "9:14".
fn ct_clock() -> String {
    Utc::now().with_timezone(&Chicago).format("%-I:%M").to_string()
}

/// `logo` gives a team logo already in the sports logo cache.
fn item_ui(item: &TickerItem, logo: &dyn Fn(&str) -> Option<Image>) -> TickerItemUi {
    let side = |i: usize| {
        let t = item.teams.get(i);
        (
            t.map(|t| t.code.as_str()).unwrap_or_default().into(),
            t.and_then(|t| t.score.as_deref()).unwrap_or_default().into(),
            t.and_then(|t| t.logo_url.as_deref()).and_then(logo).unwrap_or_default(),
        )
    };
    let (away_code, away_score, away_logo) = side(0);
    let (home_code, home_score, home_logo) = side(1);
    TickerItemUi {
        chip: item.chip.as_str().into(),
        chip_score: item.is_score(),
        text: item.text.as_str().into(),
        meta: item.meta.as_str().into(),
        meta_live: matches!(item.kind, TickerKind::Score { live: true }),
        meta_warn: item.warn,
        teams: item.teams.len() == 2,
        away_code,
        away_score,
        away_logo,
        home_code,
        home_score,
        home_logo,
    }
}

/// Give `TickerState` these items, with whatever team logos are cached now.
fn set_items(l: &LaptopWindow, s: &super::UiState, items: Vec<TickerItem>) {
    let logo = |url: &str| s.sports_logos.peek(&url.to_string()).cloned();
    let rows: Vec<TickerItemUi> = items.iter().map(|i| item_ui(i, &logo)).collect();
    // A new model each time: the bar keeps the old one until its loop scrolls out.
    l.global::<TickerState>().set_items(ModelRc::new(VecModel::from(rows)));
    ITEMS.with_borrow_mut(|v| *v = items);
}

/// A sports logo arrived (already in `s.sports_logos`): redo the items if one of them uses it. The
/// bar shows it from its next loop.
pub fn logo_arrived(l: &LaptopWindow, s: &super::UiState, url: &str) {
    let uses = |v: &[TickerItem]| v.iter().any(|i| i.teams.iter().any(|t| t.logo_url.as_deref() == Some(url)));
    let items = ITEMS.with_borrow(|v| uses(v).then(|| v.clone()));
    if let Some(items) = items {
        set_items(l, s, items);
    }
    let preview = PREVIEW_LOOP.with_borrow(|v| v.as_deref().is_some_and(uses).then(|| v.clone().unwrap_or_default()));
    if let Some(items) = preview {
        set_preview_items(l, Some(s), &items);
    }
}

/// Give Settings' live preview this loop, with whatever team logos are cached (none when `s` is
/// busy elsewhere). A new model restarts the preview's crawl.
fn set_preview_items(l: &LaptopWindow, s: Option<&super::UiState>, items: &[TickerItem]) {
    let logo = |url: &str| s.and_then(|s| s.sports_logos.peek(&url.to_string()).cloned());
    let rows: Vec<TickerItemUi> = items.iter().map(|i| item_ui(i, &logo)).collect();
    l.global::<TickerSettings>().set_preview_items(ModelRc::new(VecModel::from(rows)));
}

/// Copy each new feed into `TickerState`, and keep the clock current; render each new Settings
/// fetch. Runs on the tokio runtime.
pub async fn forward(
    mut rx: watch::Receiver<TickerFeed>,
    mut preview_rx: watch::Receiver<TickerPreview>,
    laptop: Weak<LaptopWindow>,
) {
    let mut last_rev = None;
    let mut tick = tokio::time::interval(Duration::from_secs(5));
    let mut preview_open = true;
    let mut preview_new = false;
    loop {
        if std::mem::take(&mut preview_new) {
            let preview = preview_rx.borrow_and_update().clone();
            let weak = laptop.clone();
            let _ = slint::invoke_from_event_loop(move || {
                let Some(l) = weak.upgrade() else { return };
                PREVIEW.with_borrow_mut(|p| *p = preview);
                render_settings(&l);
            });
        }
        let feed = rx.borrow_and_update().clone();
        let items = (last_rev != Some(feed.rev)).then(|| feed.items.clone());
        last_rev = Some(feed.rev);
        let clock = ct_clock();
        let weak = laptop.clone();
        let _ = slint::invoke_from_event_loop(move || {
            let Some(l) = weak.upgrade() else { return };
            let ts = l.global::<TickerState>();
            let over_plex = feed.active && feed.over == "plex";
            ts.set_available(over_plex);
            ts.set_on(over_plex && feed.visible());
            ts.set_hidden(feed.hidden);
            ts.set_strip(feed.strip);
            ts.set_reserve(feed.reserve());
            // The style can change outside Settings (HUD tile, back pill): keep Settings' copy of
            // `[ticker]` in step, so its next save doesn't put the old style back.
            let style = if feed.strip { "strip" } else { "float" };
            let changed = CFG.with_borrow_mut(|c| {
                let old = c.is_strip();
                if old != feed.strip {
                    c.style = style.into();
                }
                old != feed.strip
            });
            if changed {
                render_settings(&l);
            }
            ts.set_speed(feed.speed);
            ts.set_key(feed.key.as_str().into());
            if ts.get_clock().as_str() != clock {
                ts.set_clock(clock.into());
            }
            if let Some(items) = items {
                super::STATE.with_borrow(|s| set_items(&l, s, items));
            }
        });
        tokio::select! {
            changed = rx.changed() => {
                if changed.is_err() {
                    return;
                }
            }
            changed = preview_rx.changed(), if preview_open => {
                // Rendered at the top of the loop.
                match changed {
                    Ok(()) => preview_new = true,
                    Err(_) => preview_open = false,
                }
            }
            _ = tick.tick() => {}
        }
    }
}

/// The bubble's line under its name.
fn source_state(id: &str, on: bool, disabled: bool, pv: &TickerPreview) -> String {
    if disabled {
        return "Set up".into();
    }
    if !on {
        return "Off".into();
    }
    if !pv.loaded || pv.error.is_some() {
        return "On".into();
    }
    match id {
        "scores" if pv.live == 0 => "None right now".into(),
        "scores" => format!("{} live now", pv.live),
        _ => match pv.count(id) {
            0 => "None right now".into(),
            1 => "1 story".into(),
            n => format!("{n} stories"),
        },
    }
}

fn source_ui(id: &str, name: &str, icon: &str, cfg: &TickerConfig, pv: &TickerPreview) -> TickerSourceUi {
    let no_profile = cfg.topics_profile.trim().is_empty();
    let disabled = id == "topics" && (no_profile || (pv.loaded && pv.error.is_none() && pv.topics.is_empty()));
    let on = tk::source_on(cfg, id) && !disabled;
    let mut heads: Vec<TickerHeadUi> = Vec::new();
    let blurb = if let Some(e) = &pv.error {
        format!("Couldn't reach the news database: {e}")
    } else if id == "scores" {
        "Live games from the Sports scoreboard, then each final for 30 minutes.".into()
    } else if id == "topics" && no_profile {
        "Set topics_profile under [ticker] in config.toml to a MyNewsFeed profile.".into()
    } else if id == "topics" && pv.loaded && pv.topics.is_empty() {
        format!("The MyNewsFeed profile \"{}\" has no topics yet.", cfg.topics_profile)
    } else if !pv.loaded {
        "Loading…".into()
    } else {
        let newest = pv.sections.iter().find(|(n, ..)| *n == id).map(|(_, _, h)| h.as_slice()).unwrap_or(&[]);
        heads = newest.iter().map(|(t, m)| TickerHeadUi { text: t.as_str().into(), meta: m.as_str().into() }).collect();
        match (id, newest.is_empty()) {
            ("topics", _) => format!("Stories matching {}.", pv.topics.join(" · ")),
            (_, true) => "No stories in this window.".into(),
            _ => "Newest:".into(),
        }
    };
    TickerSourceUi {
        id: id.into(),
        name: name.into(),
        icon: icon.into(),
        on,
        disabled,
        state: source_state(id, on, disabled, pv).into(),
        blurb: blurb.into(),
        heads: ModelRc::new(VecModel::from(heads)),
    }
}

fn skip_sites(laptop: &LaptopWindow, cfg: &TickerConfig) -> Vec<TickerSkipUi> {
    let sites = laptop.global::<Accounts>().get_sites();
    (0..sites.row_count())
        .filter_map(|i| sites.row_data(i))
        .map(|s| TickerSkipUi {
            on: cfg.skip_apps.iter().any(|a| a.eq_ignore_ascii_case(s.name.as_str())),
            name: s.name,
        })
        .collect()
}

/// Draw Settings › Ticker from `CFG` and `PREVIEW`.
fn render_settings(laptop: &LaptopWindow) {
    let ts = laptop.global::<TickerSettings>();
    CFG.with_borrow(|cfg| {
        PREVIEW.with_borrow(|pv| {
            let sources: Vec<TickerSourceUi> =
                tk::SOURCES.iter().map(|(id, name, icon)| source_ui(id, name, icon, cfg, pv)).collect();
            ts.set_sources(ModelRc::new(VecModel::from(sources)));
        });
        ts.set_show_over(tk::show_over_label(cfg).into());
        ts.set_skip(tk::skip_label(cfg).into());
        ts.set_age(format!("Last {} hours", cfg.max_age()).into());
        ts.set_speed(tk::speed_label(cfg).into());
        ts.set_style(if cfg.is_strip() { "Strip" } else { "Float" }.into());
        ts.set_strip(cfg.is_strip());
        ts.set_preview_speed(cfg.speed_px());
        // The preview's loop: only a changed loop restarts its crawl.
        let lp = PREVIEW.with_borrow(|pv| pv.loop_for(cfg));
        let changed = PREVIEW_LOOP.with_borrow_mut(|last| {
            let changed = last.as_ref() != Some(&lp);
            if changed {
                *last = Some(lp.clone());
            }
            changed
        });
        if changed {
            super::STATE.with(|st| match st.try_borrow() {
                Ok(s) => set_preview_items(laptop, Some(&s), &lp),
                Err(_) => set_preview_items(laptop, None, &lp),
            });
        }
        if ts.get_skip_open() {
            ts.set_skip_sites(ModelRc::new(VecModel::from(skip_sites(laptop, cfg))));
        }
    });
}

/// Hook up Settings › Ticker. `cfg` is `[ticker]` from config.toml.
pub fn init_settings(laptop: &LaptopWindow, cfg: TickerConfig, send: impl Fn(Command) + Clone + 'static) {
    CFG.with_borrow_mut(|c| *c = cfg);
    render_settings(laptop);
    let ts = laptop.global::<TickerSettings>();

    let s = send.clone();
    ts.on_opened(move || s(Command::TickerPreview));

    // Change `[ticker]`, save it, redraw.
    fn edit(
        weak: &Weak<LaptopWindow>,
        send: &(impl Fn(Command) + Clone + 'static),
        f: impl FnOnce(&mut TickerConfig) -> bool,
    ) {
        let Some(l) = weak.upgrade() else { return };
        let Some(cfg) = CFG.with_borrow_mut(|c| f(c).then(|| c.clone())) else { return };
        send(Command::SetTicker(cfg));
        render_settings(&l);
    }

    let (w, s) = (laptop.as_weak(), send.clone());
    ts.on_toggle_source(move |id| {
        let disabled = w.upgrade().is_some_and(|l| {
            let src = l.global::<TickerSettings>().get_sources();
            (0..src.row_count()).filter_map(|i| src.row_data(i)).any(|r| r.id == id && r.disabled)
        });
        edit(&w, &s, |c| {
            if disabled {
                return false;
            }
            tk::toggle_source(c, id.as_str());
            true
        });
    });
    let (w, s) = (laptop.as_weak(), send.clone());
    ts.on_cycle_show_over(move || edit(&w, &s, |c| {
        tk::cycle_show_over(c);
        true
    }));
    let (w, s) = (laptop.as_weak(), send.clone());
    ts.on_cycle_age(move || edit(&w, &s, |c| {
        tk::cycle_age(c);
        true
    }));
    let (w, s) = (laptop.as_weak(), send.clone());
    ts.on_cycle_speed(move || edit(&w, &s, |c| {
        tk::cycle_speed(c);
        true
    }));
    let (w, s) = (laptop.as_weak(), send.clone());
    ts.on_toggle_style(move || edit(&w, &s, |c| {
        c.flip_style();
        true
    }));
    let (w, s) = (laptop.as_weak(), send);
    ts.on_toggle_skip(move |name| edit(&w, &s, |c| {
        tk::toggle_skip(c, name.as_str());
        true
    }));
    let w = laptop.as_weak();
    ts.on_open_skip(move || {
        let Some(l) = w.upgrade() else { return };
        let ts = l.global::<TickerSettings>();
        ts.set_skip_focus(0);
        ts.set_skip_open(true);
        render_settings(&l);
    });
    let w = laptop.as_weak();
    ts.on_close_skip(move || {
        if let Some(l) = w.upgrade() {
            l.global::<TickerSettings>().set_skip_open(false);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn item_flags() {
        let live = TickerItem {
            kind: TickerKind::Score { live: true },
            chip: "NBA".into(),
            text: "A 1  B 2".into(),
            meta: "● 2ND".into(),
            warn: false,
            teams: Vec::new(),
        };
        let none = |_: &str| None;
        let ui = item_ui(&live, &none);
        assert!(ui.chip_score && ui.meta_live && !ui.meta_warn && !ui.teams);
        let head = TickerItem { kind: TickerKind::Headline, warn: false, ..live.clone() };
        let ui = item_ui(&head, &none);
        assert!(!ui.chip_score && !ui.meta_live);

        let game = TickerItem {
            teams: vec![
                tk::TickerTeam { code: "IS".into(), score: Some("61".into()), logo_url: None },
                tk::TickerTeam { code: "KAN".into(), score: Some("68".into()), logo_url: Some("k".into()) },
            ],
            ..live
        };
        let red = Image::from_rgba8(slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(2, 2));
        let ui = item_ui(&game, &|u: &str| (u == "k").then(|| red.clone()));
        assert!(ui.teams);
        assert_eq!((ui.away_code.as_str(), ui.away_score.as_str()), ("IS", "61"));
        assert_eq!((ui.home_code.as_str(), ui.home_score.as_str()), ("KAN", "68"));
        assert_eq!(ui.away_logo.size().width, 0, "no logo URL: the code shows");
        assert_eq!(ui.home_logo.size().width, 2);
    }

    #[test]
    fn bubble_states() {
        let mut pv = TickerPreview::default();
        assert_eq!(source_state("news", true, false, &pv), "On");
        assert_eq!(source_state("news", false, false, &pv), "Off");
        assert_eq!(source_state("topics", false, true, &pv), "Set up");
        pv.loaded = true;
        pv.live = 3;
        pv.sections = vec![("news", 12, vec![]), ("tech", 1, vec![]), ("sports", 0, vec![])];
        assert_eq!(source_state("scores", true, false, &pv), "3 live now");
        assert_eq!(source_state("news", true, false, &pv), "12 stories");
        assert_eq!(source_state("tech", true, false, &pv), "1 story");
        assert_eq!(source_state("sports", true, false, &pv), "None right now");
        pv.error = Some("down".into());
        assert_eq!(source_state("news", true, false, &pv), "On");
    }

    #[test]
    fn clock_has_no_leading_zero_or_ampm() {
        let c = ct_clock();
        assert!(!c.starts_with('0') && !c.contains('M'), "{c}");
        assert_eq!(c.split(':').nth(1).map(str::len), Some(2));
    }
}
