//! Bridge helpers for Control Deck (`DeckUi`, `DeckNowPlaying`).

use slint::ComponentHandle;
use tokio::sync::mpsc::UnboundedSender;
use tvdash_core::{Command, models::PlayState};

use super::UiState;
use crate::{DeckNowPlaying, DeckUi, LaptopWindow};

/// Sync `DeckNowPlaying` from the active player or browser session.
pub fn refresh_now_playing(s: &UiState, laptop: &LaptopWindow) {
    let np = laptop.global::<DeckNowPlaying>();
    if let Some(st) = &s.player {
        np.set_active(true);
        np.set_source("plex".into());
        np.set_title(st.item.title.as_str().into());
        np.set_subtitle(crate::format::item_detail(&st.item).into());
        np.set_position_s((st.position_ms / 1000) as i32);
        np.set_duration_s((st.duration_ms.unwrap_or(0) / 1000) as i32);
        np.set_paused(st.state == PlayState::Paused);
        np.set_intro_marker(false);
        return;
    }
    if let Some(site) = &s.browser {
        np.set_active(true);
        np.set_source(site.as_str().into());
        np.set_title(site.as_str().into());
        np.set_subtitle("Streaming on the monitor".into());
        np.set_position_s(0);
        np.set_duration_s(0);
        np.set_paused(false);
        np.set_intro_marker(false);
        return;
    }
    np.set_active(false);
    np.set_source("".into());
    np.set_title("".into());
    np.set_subtitle("".into());
    np.set_position_s(0);
    np.set_duration_s(0);
    np.set_paused(false);
    np.set_intro_marker(false);
}

/// Wire `DeckUi` and `DeckNowPlaying` callbacks.
pub fn wire(laptop: &LaptopWindow, cmd_tx: UnboundedSender<Command>) {
    let weak = laptop.as_weak();
    laptop.global::<DeckUi>().on_nav(move |page| {
        let Some(l) = weak.upgrade() else { return };
        crate::deck_nav::navigate(&l, page.as_str());
    });

    let np = laptop.global::<DeckNowPlaying>();
    let (weak_p, tx_p) = (laptop.as_weak(), cmd_tx.clone());
    np.on_play_pause(move || {
        let paused = weak_p
            .upgrade()
            .is_some_and(|l| l.global::<DeckNowPlaying>().get_paused());
        let _ = tx_p.send(if paused { Command::Resume } else { Command::Pause });
    });

    let tx_s = cmd_tx.clone();
    np.on_seek(move |secs| {
        let _ = tx_s.send(Command::Seek(secs as i64));
    });

    let tx_i = cmd_tx.clone();
    np.on_skip_intro(move || {
        let _ = tx_i.send(Command::Seek(85));
    });

    let tx_st = cmd_tx;
    np.on_stop(move || {
        let _ = tx_st.send(Command::Stop);
    });
}
