//! Googlebook Movie page (spec §6.6, board GbookMovie1): backdrop, eyebrow, title, meta with
//! the director, summary, Resume · From start · Trailer, then tabs (Cast & crew · Trailer &
//! extras · Collection) over a row of people, extras or the collection card.
//! Data is `MoviePageState` (shared with the other UIs).
//!
//! Targets: `back` (shell), `mv:play`, `mv:start`, `mv:trailer`, `tab:cast`, `tab:extras`,
//! `tab:collection`, `person:<i>`, `extra:<i>`, `mv:collection`.

use slint::{ComponentHandle, Model, ModelRc, VecModel};

use super::Target;
use super::shapes::ShapeKind;
use crate::focus::Rect;
use crate::{GbMovie, GbPerson, LaptopWindow, MoviePageState, PersonData};

const BUTTON_Y: f32 = 445.0;
const BUTTON_H: f32 = 80.0;
const TAB_Y: f32 = 680.0;
const TAB_H: f32 = 60.0;
/// Tabs: (id, label, x, width) as on the board.
const TABS: [(&str, &str, f32, f32); 3] =
    [("cast", "Cast & crew", 232.0, 188.0), ("extras", "Trailer & extras", 420.0, 230.0), ("collection", "Collection", 650.0, 164.0)];
pub const PEOPLE: usize = 7;
const PERSON_X0: f32 = 327.0; // centre of the first person
const PERSON_DX: f32 = 233.7;
const PERSON_Y: f32 = 780.0;
const AVATAR: f32 = 120.0;
const EXTRA_W: f32 = 296.0;
const EXTRA_H: f32 = 166.0;
const EXTRA_DX: f32 = 320.0;
pub const EXTRAS: usize = 5;
const COLLECTION: Rect = Rect { x: 232.0, y: 780.0, w: 640.0, h: 200.0 };

/// The eyebrow over the title: `CONTINUE WATCHING · 1H 12M LEFT`, `WATCHED`, `MOVIE`.
pub fn eyebrow(left: &str, watched: bool) -> String {
    if !left.is_empty() {
        format!("CONTINUE WATCHING · {}", left.to_uppercase())
    } else if watched {
        "WATCHED".into()
    } else {
        "MOVIE".into()
    }
}

/// Meta with the director: `2024 · 2h 46m · PG-13 · Sci-fi · Directed by Denis Villeneuve`.
pub fn meta_with_director(meta: &str, directors: &[String]) -> String {
    let by = match directors {
        [] => String::new(),
        [one] => format!("Directed by {one}"),
        [a, b, ..] => format!("Directed by {a} and {b}"),
    };
    match (meta.is_empty(), by.is_empty()) {
        (_, true) => meta.to_string(),
        (true, false) => by,
        (false, false) => format!("{meta} · {by}"),
    }
}

/// Up to seven people: the cast first, then the director (board: six actors and the director).
pub fn pick_people(cast: &[PersonData], crew: &[PersonData]) -> Vec<PersonData> {
    let directors: Vec<&PersonData> = crew.iter().filter(|p| p.role.as_str() == "Director").take(1).collect();
    let room = PEOPLE - directors.len();
    let mut out: Vec<PersonData> = cast.iter().take(room).cloned().collect();
    if out.len() < room {
        // Few actors: the rest of the crew fills in before the director.
        out.extend(crew.iter().filter(|p| p.role.as_str() != "Director").take(room - out.len()).cloned());
    }
    out.extend(directors.into_iter().cloned());
    out
}

fn button_w(label: &str, primary: bool) -> f32 {
    label.chars().count() as f32 * 13.0 + if primary { 88.0 } else { 80.0 }
}

pub fn person_rect(i: usize) -> Rect {
    Rect { x: PERSON_X0 + i as f32 * PERSON_DX - AVATAR / 2.0, y: PERSON_Y, w: AVATAR, h: AVATAR }
}

fn extra_rect(i: usize) -> Rect {
    Rect { x: 232.0 + i as f32 * EXTRA_DX, y: PERSON_Y, w: EXTRA_W, h: EXTRA_H }
}

fn model_vec<T: Clone + 'static>(m: &ModelRc<T>) -> Vec<T> {
    (0..m.row_count()).filter_map(|i| m.row_data(i)).collect()
}

/// Fill `GbMovie`; targets and the first one (Resume / Play).
pub fn sync(laptop: &LaptopWindow) -> (Vec<Target>, String) {
    let mp = laptop.global::<MoviePageState>();
    let gm = laptop.global::<GbMovie>();

    let cast = model_vec(&mp.get_cast());
    let crew = model_vec(&mp.get_crew());
    let directors: Vec<String> =
        crew.iter().filter(|p| p.role.as_str() == "Director").map(|p| p.name.to_string()).collect();
    gm.set_eyebrow(eyebrow(&mp.get_left(), mp.get_watched()).into());
    gm.set_meta(meta_with_director(&mp.get_short_meta(), &directors).into());
    let people: Vec<GbPerson> = pick_people(&cast, &crew)
        .into_iter()
        .enumerate()
        .map(|(i, p)| GbPerson {
            name: p.name,
            role: p.role,
            initials: p.initials,
            photo: p.photo,
            has_photo: p.has_photo,
            shape: ShapeKind::for_index(i).as_str().into(),
        })
        .collect();

    let mut t = Vec::new();
    if mp.get_loading() {
        gm.set_people(ModelRc::new(VecModel::from(people)));
        return (t, "back".into());
    }

    // Hero buttons, left to right.
    let play = if mp.get_play_label().is_empty() { "Play".to_string() } else { mp.get_play_label().to_string() };
    let mut x = 232.0;
    let mut buttons = vec![("mv:play", play, true)];
    if mp.get_show_from_start() {
        buttons.push(("mv:start", "From start".into(), false));
    }
    if mp.get_has_trailer() {
        buttons.push(("mv:trailer", "Trailer".into(), false));
    }
    for (id, label, primary) in &buttons {
        let w = button_w(label, *primary);
        t.push(Target { id: (*id).into(), rect: Rect { x, y: BUTTON_Y, w, h: BUTTON_H } });
        x += w + 12.0;
    }

    // Tabs: Collection only when the movie is in one.
    let in_col = mp.get_in_collection();
    let mut tab = mp.get_tab().to_string();
    if tab == "collection" && !in_col {
        tab = "cast".into();
        mp.set_tab(tab.clone().into());
    }
    for (id, _, x, w) in TABS {
        if id != "collection" || in_col {
            t.push(Target { id: format!("tab:{id}"), rect: Rect { x, y: TAB_Y, w, h: TAB_H } });
        }
    }

    match tab.as_str() {
        "extras" => {
            for i in 0..mp.get_extras().row_count().min(EXTRAS) {
                t.push(Target { id: format!("extra:{i}"), rect: extra_rect(i) });
            }
        }
        "collection" => t.push(Target { id: "mv:collection".into(), rect: COLLECTION }),
        _ => {
            for i in 0..people.len() {
                t.push(Target { id: format!("person:{i}"), rect: person_rect(i) });
            }
        }
    }
    gm.set_people(ModelRc::new(VecModel::from(people)));
    (t, "mv:play".into())
}

/// Focusing a tab shows it (selection follows focus). True when the page needs a resync.
pub fn on_focus(laptop: &LaptopWindow, id: &str) -> bool {
    let mp = laptop.global::<MoviePageState>();
    if let Some(tab) = id.strip_prefix("tab:")
        && mp.get_tab() != tab
    {
        mp.set_tab(tab.into());
        return true;
    }
    false
}

/// OK on a Movie target.
pub fn activate(laptop: &LaptopWindow, id: &str) {
    let mp = laptop.global::<MoviePageState>();
    match id {
        "mv:play" => mp.invoke_play(),
        "mv:start" => mp.invoke_play_from_start(),
        "mv:trailer" => mp.invoke_play_trailer(),
        "mv:collection" => mp.invoke_open_collection(),
        _ => {
            if let Some(i) = id.strip_prefix("extra:").and_then(|s| s.parse::<usize>().ok()) {
                if let Some(ex) = mp.get_extras().row_data(i) {
                    mp.invoke_play_extra(ex.key);
                }
            } else if let Some(i) = id.strip_prefix("person:").and_then(|s| s.parse::<usize>().ok()) {
                let cast = model_vec(&mp.get_cast());
                let crew = model_vec(&mp.get_crew());
                if let Some(p) = pick_people(&cast, &crew).get(i) {
                    mp.invoke_search_person(p.name.clone());
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person(name: &str, role: &str) -> PersonData {
        PersonData { name: name.into(), role: role.into(), ..Default::default() }
    }

    #[test]
    fn eyebrow_states() {
        assert_eq!(eyebrow("1h 12m left", false), "CONTINUE WATCHING · 1H 12M LEFT");
        assert_eq!(eyebrow("", true), "WATCHED");
        assert_eq!(eyebrow("", false), "MOVIE");
    }

    #[test]
    fn meta_names_the_director() {
        assert_eq!(
            meta_with_director("2024 · 2h 46m · PG-13 · Sci-fi", &["Denis Villeneuve".into()]),
            "2024 · 2h 46m · PG-13 · Sci-fi · Directed by Denis Villeneuve"
        );
        assert_eq!(meta_with_director("2024", &[]), "2024");
        assert_eq!(meta_with_director("", &["A".into(), "B".into()]), "Directed by A and B");
    }

    #[test]
    fn six_actors_then_the_director() {
        let cast: Vec<PersonData> = (0..9).map(|i| person(&format!("Actor {i}"), "Role")).collect();
        let crew = vec![person("Writer", "Writer"), person("Denis", "Director")];
        let p = pick_people(&cast, &crew);
        assert_eq!(p.len(), 7);
        assert_eq!(p[5].name.as_str(), "Actor 5");
        assert_eq!(p[6].name.as_str(), "Denis");
        // Two actors: the other crew fill in before the director.
        let p = pick_people(&cast[..2], &crew);
        assert_eq!(p.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), ["Actor 0", "Actor 1", "Writer", "Denis"]);
    }

    #[test]
    fn people_row_matches_board() {
        assert_eq!(person_rect(0).x, 267.0);
        assert!((person_rect(6).x + 60.0 - 1729.0).abs() < 1.0);
    }
}
