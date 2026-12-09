//! Ticker feed → `TickerState` (the bar over Plex video), plus its Central Time clock.

use std::time::Duration;

use chrono::Utc;
use chrono_tz::America::Chicago;
use slint::{ComponentHandle, ModelRc, VecModel, Weak};
use tokio::sync::watch;

use crate::{
    LaptopWindow, TickerItemUi, TickerState,
    ticker::{TickerFeed, TickerItem, TickerKind},
};

/// Central Time without AM/PM, e.g. "9:14".
fn ct_clock() -> String {
    Utc::now().with_timezone(&Chicago).format("%-I:%M").to_string()
}

fn item_ui(item: &TickerItem) -> TickerItemUi {
    TickerItemUi {
        chip: item.chip.as_str().into(),
        chip_score: item.is_score(),
        text: item.text.as_str().into(),
        meta: item.meta.as_str().into(),
        meta_live: matches!(item.kind, TickerKind::Score { live: true }),
        meta_warn: item.warn,
    }
}

/// Copy each new feed into `TickerState`, and keep the clock current. Runs on the tokio runtime.
pub async fn forward(mut rx: watch::Receiver<TickerFeed>, laptop: Weak<LaptopWindow>) {
    let mut last_rev = None;
    let mut tick = tokio::time::interval(Duration::from_secs(5));
    loop {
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
            ts.set_speed(feed.speed);
            ts.set_key(feed.key.as_str().into());
            if ts.get_clock().as_str() != clock {
                ts.set_clock(clock.into());
            }
            // A new model each time: the bar keeps the old one until its loop scrolls out.
            if let Some(items) = items {
                let rows: Vec<TickerItemUi> = items.iter().map(item_ui).collect();
                ts.set_items(ModelRc::new(VecModel::from(rows)));
            }
        });
        tokio::select! {
            changed = rx.changed() => {
                if changed.is_err() {
                    return;
                }
            }
            _ = tick.tick() => {}
        }
    }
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
        };
        let ui = item_ui(&live);
        assert!(ui.chip_score && ui.meta_live && !ui.meta_warn);
        let head = TickerItem { kind: TickerKind::Headline, warn: false, ..live };
        let ui = item_ui(&head);
        assert!(!ui.chip_score && !ui.meta_live);
    }

    #[test]
    fn clock_has_no_leading_zero_or_ampm() {
        let c = ct_clock();
        assert!(!c.starts_with('0') && !c.contains('M'), "{c}");
        assert_eq!(c.split(':').nth(1).map(str::len), Some(2));
    }
}
