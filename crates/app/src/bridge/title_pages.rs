//! What Float's and Windows' Movie and Show pages need from the app state (docs/float-dock §6). The
//! pages are in `src/float/detail.rs` and `src/windows/title.rs`. The readers return `None` while the
//! state is busy.

use slint::{Color, ComponentHandle, Image};
use tvdash_core::events::{CollectionLink, ExtraItem, MovieDetail, Person};
use tvdash_core::models::{EpisodeInfo, SeasonInfo, ShowDetail, SourceKind};

use super::movie::{disc_tint_for, initials_for};
use super::{STATE, UiState};
use crate::{LaptopWindow, ShowPageState};

pub enum Loaded<T> {
    Loading,
    Failed,
    Ready(T),
}

pub struct Face {
    pub name: String,
    pub role: String,
    pub initials: String,
    pub tint: Color,
    pub photo: Option<Image>,
}

pub struct Movie {
    pub detail: MovieDetail,
    pub people: Vec<Face>,
    pub extras: Vec<(ExtraItem, Option<Image>)>,
    /// With the posters of its first movies.
    pub collection: Option<(CollectionLink, Vec<Option<Image>>)>,
}

pub struct Show {
    pub detail: ShowDetail,
    /// Empty until Plex answers, and when it knows nobody.
    pub people: Vec<Face>,
    pub extras: Vec<(ExtraItem, Option<Image>)>,
    /// The season on screen.
    pub season: String,
    pub episodes: Loaded<Vec<(EpisodeInfo, Option<Image>)>>,
}

fn poster(s: &UiState, id: &str) -> Option<Image> {
    s.posters.peek(&(SourceKind::Plex, id.to_string())).cloned()
}

fn face(s: &UiState, p: &Person) -> Face {
    Face {
        name: p.name.clone(),
        role: p.role.clone(),
        initials: initials_for(&p.name),
        tint: disc_tint_for(&p.name),
        photo: p.thumb.as_ref().and_then(|url| poster(s, &format!("person:{url}"))),
    }
}

fn with_thumbs(s: &UiState, extras: &[ExtraItem]) -> Vec<(ExtraItem, Option<Image>)> {
    extras.iter().map(|e| (e.clone(), poster(s, &e.item.id))).collect()
}

pub fn movie() -> Option<Loaded<Movie>> {
    STATE.with(|cell| {
        let s = cell.try_borrow().ok()?;
        let Some(detail) = s.movie.detail.clone() else { return Some(Loaded::Loading) };
        Some(Loaded::Ready(Movie {
            people: detail.crew.iter().chain(&detail.cast).map(|p| face(&s, p)).collect(),
            extras: with_thumbs(&s, &s.movie.extras),
            collection: s
                .movie
                .collection_link
                .clone()
                .map(|l| (l.first.iter().map(|i| poster(&s, &i.id)).collect::<Vec<_>>(), l))
                .map(|(posters, l)| (l, posters)),
            detail,
        }))
    })
}

pub fn show(laptop: &LaptopWindow) -> Option<Loaded<Show>> {
    let sp = laptop.global::<ShowPageState>();
    STATE.with(|cell| {
        let s = cell.try_borrow().ok()?;
        if sp.get_loading() {
            return Some(Loaded::Loading);
        }
        let Some(detail) = s.show_detail.clone().filter(|_| !s.show_failed) else { return Some(Loaded::Failed) };
        let season = sp.get_selected_season().to_string();
        let episodes = match &s.show_episodes {
            Some((key, Some(eps))) if *key == season => {
                Loaded::Ready(eps.iter().map(|e| (e.clone(), poster(&s, &e.rating_key))).collect())
            }
            Some((key, None)) if *key == season => Loaded::Failed,
            _ if season.is_empty() => Loaded::Ready(Vec::new()),
            _ => Loaded::Loading,
        };
        let people = s.show_people.as_ref().filter(|(key, _)| *key == detail.item.id);
        Some(Loaded::Ready(Show {
            people: people.map(|(_, p)| p.iter().map(|p| face(&s, p)).collect()).unwrap_or_default(),
            extras: with_thumbs(&s, &s.show_extras),
            season,
            episodes,
            detail,
        }))
    })
}

/// Specials go last.
pub fn in_order(seasons: &[SeasonInfo]) -> Vec<&SeasonInfo> {
    let (rest, specials): (Vec<_>, Vec<_>) = seasons.iter().partition(|s| s.index > 0);
    rest.into_iter().chain(specials).collect()
}
