use std::cell::RefCell;

use slint::{ComponentHandle, Model, ModelRc, VecModel};
use tvdash_core::{Command, models::{MediaItem, MediaKind, SourceKind}};

use crate::{
    HomeState, LaptopWindow, Library, MaterialState, TvUi, UpNextCard, WhatsOn, bridge,
    shell_tv::Tab, tv_nav,
};

#[derive(Default)]
struct Home {
    hero: Option<MediaItem>,
    resting: Option<(SourceKind, String)>,
}

thread_local! {
    static HOME: RefCell<Home> = RefCell::default();
}

fn same_item(a: &MediaItem, b: &MediaItem) -> bool {
    a.source == b.source && a.id == b.id
}

fn alternate<'a>(next: &'a [MediaItem], added: Option<&'a MediaItem>, playing: Option<&MediaItem>) -> Option<&'a MediaItem> {
    next.iter().chain(added).find(|item| playing.is_none_or(|playing| !same_item(item, playing)))
}

fn page(item: &MediaItem) -> &'static str {
    match item.kind {
        MediaKind::Movie => "movie",
        MediaKind::Episode | MediaKind::Series => "show",
        MediaKind::Other => "",
    }
}

pub(super) fn sync(laptop: &LaptopWindow) {
    let tv = laptop.global::<TvUi>();
    if tv.get_screen() != "home" || tv.get_video_full() {
        HOME.with_borrow_mut(|home| home.resting = None);
        return;
    }
    let Some(media) = bridge::home_media() else { return };
    let hs = laptop.global::<HomeState>();
    let state = laptop.global::<MaterialState>();
    let corner = tv.get_corner_active();
    let shared = hs.get_whats_on();
    let selected = if corner {
        alternate(&media.next, media.added.as_ref(), media.playing.as_ref())
    } else {
        media.hero.as_ref().or_else(|| if shared.is_app { None } else { media.added.as_ref() })
    };
    let hue = if let Some(item) = selected {
        let (art, hue, timing) = bridge::home_media_preview(item, true);
        let saved = item.resume_ms.is_some_and(|position| position > 0);
        let showing_player = !corner && media.playing.as_ref().is_some_and(|playing| same_item(playing, item));
        state.set_hero(WhatsOn {
            has_item: true,
            title: item.title.as_str().into(),
            subtitle: crate::format::item_detail(item).into(),
            has_art: art.is_some(),
            art: art.unwrap_or_default(),
            progress: if saved || showing_player { item.progress().unwrap_or(0.0) } else { -1.0 },
            status: if showing_player { shared.status.clone() } else if timing.is_empty() {
                crate::format::item_meta(item).into()
            } else { timing.into() },
            ..Default::default()
        });
        state.set_hero_page(page(item).into());
        state.set_can_restart(saved || showing_player);
        if hue.saturation >= 0.15 { hue.degrees } else { -1.0 }
    } else {
        let hero = if !corner && shared.is_app {
            WhatsOn {
                status: media.opened.as_deref().map_or_else(|| shared.status.clone(), |when| format!("Opened · {when}").into()),
                ..shared
            }
        } else { WhatsOn::default() };
        state.set_hero(hero);
        state.set_hero_page("".into());
        state.set_can_restart(false);
        -1.0
    };
    state.set_hero_hue(hue);
    let rest = HOME.with_borrow_mut(|home| {
        home.hero = selected.cloned();
        let key = selected.filter(|_| corner).map(|item| (item.source, item.id.clone()));
        let changed = home.resting != key;
        home.resting = key;
        changed && home.resting.is_some()
    });
    if rest && let Some(item) = selected {
        bridge::full_art::rest_on(laptop, item);
    }
    let visible = |item: &&MediaItem| {
        selected.is_none_or(|hero| !same_item(item, hero))
            && (!corner || media.playing.as_ref().is_none_or(|playing| !same_item(item, playing)))
    };
    let mut next: Vec<_> = media.next.iter().filter(visible).take(4).collect();
    if corner && next.len() < 4 && let Some(added) = media.added.as_ref().filter(visible)
        && !next.iter().any(|item| same_item(item, added))
    {
        next.push(added);
    }
    let shared_next = hs.get_up_next();
    let cards: Vec<_> = next.into_iter().map(|item| {
        shared_next.iter().find(|card| card.key == item.id.as_str()).unwrap_or_else(|| {
            let (art, _, _) = bridge::home_media_preview(item, false);
            UpNextCard {
                key: item.id.as_str().into(),
                title: item.title.as_str().into(),
                meta: crate::up_next::up_next_meta(item).into(),
                has_thumb: art.is_some(),
                thumb: art.unwrap_or_default(),
                progress: item.progress().unwrap_or_default(),
                up_next: false,
            }
        })
    }).collect();
    if !state.get_next_up().iter().eq(cards.iter().cloned()) {
        state.set_next_up(ModelRc::new(VecModel::from(cards)));
    }
}

fn open_title(laptop: &LaptopWindow, item: &MediaItem) {
    let library = laptop.global::<Library>();
    match page(item) {
        "movie" => library.invoke_open_movie(item.id.as_str().into()),
        "show" => library.invoke_open_show(item.id.as_str().into()),
        _ => tv_nav::switch_tab(laptop, Tab::Library),
    }
}

pub(super) fn activate(laptop: &LaptopWindow, id: &str) {
    let hero = HOME.with_borrow(|home| home.hero.clone());
    let tv = laptop.global::<TvUi>();
    let hs = laptop.global::<HomeState>();
    let (action, key) = id.split_once(':').unwrap_or((id, ""));
    match action {
        "resume" => {
            if let Some(item) = hero {
                if tv.get_corner_active() || bridge::home_data().is_none_or(|data| !data.in_player) {
                    bridge::send_command(Command::Play(item));
                } else {
                    hs.invoke_activate_hero();
                }
            } else if !tv.get_corner_active() && hs.get_whats_on().is_app {
                hs.invoke_activate_hero();
            } else {
                tv_nav::switch_tab(laptop, Tab::Library);
            }
        }
        "page" => {
            if let Some(item) = hero {
                open_title(laptop, &item);
            }
        }
        "start" => {
            if let Some(item) = hero {
                if !tv.get_corner_active() && bridge::home_data().is_some_and(|data| data.in_player) {
                    laptop.global::<crate::Dash>().invoke_transport("restart".into());
                } else {
                    bridge::send_command(Command::Play(MediaItem { resume_ms: None, ..item }));
                }
            }
        }
        "up" => {
            if let Some(item) = bridge::up_next_item_by_key(key).or_else(|| bridge::just_added_item().filter(|it| it.id == key)) {
                open_title(laptop, &item);
            }
        }
        "app" => hs.invoke_launch_app(key.into()),
        "added" => {
            if let Some(item) = bridge::just_added_item() {
                open_title(laptop, &item);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_queue_only_uses_distinct_recent_art_during_playback() {
        let item = |id| crate::bridge::tests::item(SourceKind::Plex, id, "Film");
        let playing = item("playing");
        let added = item("added");
        assert!(alternate(&[], Some(&playing), Some(&playing)).is_none());
        assert_eq!(alternate(&[], Some(&added), Some(&playing)).map(|item| item.id.as_str()), Some("added"));
        assert_eq!(alternate(std::slice::from_ref(&playing), Some(&added), Some(&playing)).map(|item| item.id.as_str()), Some("added"));
    }
}
