//! Orbit Show page dual-ring wedge wheel builder and pointer interaction (§4.2–§4.3).

use slint::{ComponentHandle, Model, ModelRc, VecModel};

use crate::focus::{Dir, Rect};
use crate::ring_geom::{clock_arc_path, wedge_hit, wedge_path};
use crate::{LaptopWindow, OrbitWedge, OrbitWheel, ShowPageState, TvUi};

pub const WHEEL_BOX: f32 = 872.0;
pub const WHEEL_CX: f32 = WHEEL_BOX * 0.5; // 436.0
pub const WHEEL_CY: f32 = WHEEL_BOX * 0.5;
pub const SEASON_R1: f32 = 140.0;
pub const SEASON_R2: f32 = 252.0;
pub const EP_R1: f32 = 262.0;
pub const EP_R2: f32 = 412.0;
pub const HUB_R: f32 = 128.0;
pub const PULL_PX: f32 = 16.0;

/// Gap between wedges per §4.2: `min(1.4°, 12% of step)`.
pub fn wedge_gap_deg(count: usize) -> f32 {
    if count <= 1 {
        return 0.0;
    }
    let step = 360.0 / count as f32;
    1.4_f32.min(step * 0.12)
}

/// Season wedge label per §4.2: `S3` up to 12 seasons, `3` above that; Specials = `Sp`.
pub fn season_label(index: i32, total_seasons: usize) -> String {
    if index == 0 {
        "Sp".into()
    } else if index < 0 {
        "Ex".into()
    } else if total_seasons <= 12 {
        format!("S{index}")
    } else {
        index.to_string()
    }
}

/// Show episode label on every wedge up to 40, else every 5th wedge + focused (§4.2).
pub fn should_show_ep_label(i: usize, total: usize, focused: usize) -> bool {
    if total <= 40 || i == focused {
        true
    } else {
        (i + 1) % 5 == 0 || i == 0
    }
}


thread_local! {
    static SEASON_TIMER: slint::Timer = slint::Timer::default();
}

fn bases(l: &LaptopWindow) -> (usize,usize,usize) {
    let sp = l.global::<ShowPageState>();
    let hero = 2 + usize::from(sp.get_has_trailer());
    (hero,hero+sp.get_seasons().row_count(),sp.get_episodes().row_count())
}

pub fn rects(l: &LaptopWindow) -> Vec<Rect> {
    let (hero, base, n) = bases(l);
    let mut rects = vec![Rect{x:110.,y:490.,w:112.,h:112.},Rect{x:242.,y:554.,w:156.,h:46.}];
    if hero == 3 { rects.push(Rect{x:410.,y:554.,w:140.,h:46.}); }
    for (count,r) in [(base-hero,196.),(n,337.)] {
        for i in 0..count {
            let (x,y) = crate::ring_geom::clock_polar(1370.,625.,r,360.*(i as f32+0.5)/count as f32);
            rects.push(Rect{x:x-20.,y:y-20.,w:40.,h:40.});
        }
    }
    rects
}

fn first_episode(l: &LaptopWindow, prefer_next: bool) -> usize {
    let sp = l.global::<ShowPageState>();
    let episodes = sp.get_episodes();
    let next = sp.get_up_next_key();
    let i = episodes.iter().position(|e| prefer_next && e.rating_key == next)
        .or_else(|| episodes.iter().position(|e| !e.watched)).unwrap_or(0);
    bases(l).1 + i
}

fn active(l: &LaptopWindow) -> bool {
    l.global::<crate::Display>().get_dashboard_ui() == "orbit" && l.global::<TvUi>().get_screen() == "show"
}

/// A trailer or Extras tab can arrive after the episode list. Keep the same wedge.
pub fn rebase(l: &LaptopWindow) {
    if !active(l) { return; }
    let wheel = l.global::<OrbitWheel>();
    let (hero, base, n) = bases(l);
    let tv = l.global::<TvUi>();
    if !tv.get_bar_focused() && wheel.get_focus_in_seasons() {
        crate::tv_nav::hover_tile(l, hero + wheel.get_focused_season() as usize);
    } else if n > 0 && !tv.get_bar_focused() && tv.get_focused_tile() >= 2 + wheel.get_season_wedges().row_count() as i32 {
        crate::tv_nav::hover_tile(l, base + wheel.get_focused_ep() as usize);
    } else {
        sync(l);
    }
}

pub fn reset() {
    SEASON_TIMER.with(|t| t.stop());
    ENTER_PENDING.with(|v| v.set(false));
}

pub fn loaded(l: &LaptopWindow) {
    if !active(l) { return; }
    let (hero, base, n) = bases(l);
    let tv = l.global::<TvUi>();
    let tile = tv.get_focused_tile() as usize;
    let pending = n > 0 && ENTER_PENDING.with(|v| v.replace(false));
    if n > 0 && !tv.get_bar_focused() && (pending || !(hero..base).contains(&tile)) {
        crate::tv_nav::hover_tile(l,first_episode(l,!pending));
    } else {sync(l);}
}

fn select(l: &LaptopWindow, i: usize) {
    let sp = l.global::<ShowPageState>();
    if let Some(wedge) = l.global::<OrbitWheel>().get_season_wedges().row_data(i)
        && wedge.rating_key != sp.get_selected_season() {
        sp.invoke_select_season(wedge.rating_key);
        sync(l);
    }
}

fn enter(l: &LaptopWindow, i: usize) -> usize {
    SEASON_TIMER.with(|t| t.stop());
    select(l,i);
    let (hero, base, n) = bases(l);
    if n > 0 { first_episode(l,false) } else {
        // While the asynchronous episode request is pending, remember the entry intent.
        ENTER_PENDING.with(|v| v.set(true));
        (hero+i).min(base.saturating_sub(1))
    }
}
thread_local! { static ENTER_PENDING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }

pub fn nav(l: &LaptopWindow, i: usize, dir: Dir) -> Option<usize> {
    use Dir::*;
    let (hero, base, n) = bases(l);
    reset();
    if i < hero {
        return match dir {
            Up => None,
            Left => Some(i.saturating_sub(1)),
            Right if i+1 < hero => Some(i+1),
            Right if n > 0 => Some(first_episode(l,true)),
            Right if base > hero => Some(hero),
            _ => Some(i),
        };
    }
    if i < base {
        return Some(match dir {
            Left => 0,
            Right => enter(l,i-hero),
            Up | Down => {
                let next = wrap(i-hero,base-hero,dir);
                let w = l.as_weak();
                SEASON_TIMER.with(|t| t.start(slint::TimerMode::SingleShot,std::time::Duration::from_millis(250),move || {
                    if let Some(l) = w.upgrade() && active(&l)
                        && l.global::<TvUi>().get_focused_tile() == (hero+next) as i32 {
                        select(&l,next);
                    }
                }));
                hero+next
            }
        });
    }
    Some(match dir {
        Left if base > hero => {
            let selected = l.global::<ShowPageState>().get_selected_season();
            hero + l.global::<OrbitWheel>().get_season_wedges().iter().position(|s| s.rating_key == selected).unwrap_or(0)
        }
        Left => 0,
        Up | Down if n > 0 => base+wrap(i-base,n,dir),
        _ => i,
    })
}

fn wrap(i:usize,n:usize,dir:Dir)->usize {
    (i + if dir == Dir::Up {n-1} else {1}) % n
}

pub fn activate(l: &LaptopWindow, i: usize) {
    let sp = l.global::<ShowPageState>();
    let (hero,base,_) = bases(l);
    match i {
        0 => sp.invoke_play_episode(sp.get_up_next_key(),sp.get_can_resume()),
        1 => sp.invoke_play_from_start(),
        2 if hero == 3 => sp.invoke_play_trailer(),
        _ if i < base => crate::tv_nav::hover_tile(l,enter(l,i-hero)),
        _ => if let Some(ep) = sp.get_episodes().row_data(i-base) {sp.invoke_play_episode(ep.rating_key,ep.can_resume);}
    }
}

fn hit(l: &LaptopWindow, x:f32,y:f32) -> Option<usize> {
    let (hero, base, n) = bases(l);
    let ow = l.global::<OrbitWheel>();
    // A pulled wedge also owns its protruding outer edge.
    let (start, count, inner, outer, index) = if ow.get_focus_in_seasons() {
        (hero, base-hero, SEASON_R1, SEASON_R2, ow.get_focused_season() as usize)
    } else {
        (base, n, EP_R1, EP_R2, ow.get_focused_ep() as usize)
    };
    if count > 0 && l.global::<TvUi>().get_focused_tile() == (start+index) as i32 {
        let angle = 360.0 * (index as f32 + 0.5) / count as f32;
        let (cx, cy) = crate::ring_geom::clock_polar(WHEEL_CX, WHEEL_CY, PULL_PX, angle);
        if wedge_hit(cx, cy, inner, outer, count, x, y) == Some(index) {
            return Some(start+index);
        }
    }
    wedge_hit(WHEEL_CX,WHEEL_CY,SEASON_R1,SEASON_R2,base-hero,x,y).map(|i|hero+i)
        .or_else(|| wedge_hit(WHEEL_CX,WHEEL_CY,EP_R1,EP_R2,n,x,y).map(|i|base+i))
}

pub fn wire(l: &LaptopWindow) {
    let ow = l.global::<OrbitWheel>();
    let w = l.as_weak();
    ow.on_refresh(move || if let Some(l) = w.upgrade() {sync(&l);});
    let w = l.as_weak();
    ow.on_pointer_move(move |x,y| {
        SEASON_TIMER.with(|t| t.stop());
        if let Some(l) = w.upgrade() && let Some(i) = hit(&l,x,y)
            && (l.global::<TvUi>().get_bar_focused() || l.global::<TvUi>().get_focused_tile() != i as i32) {
            ENTER_PENDING.with(|v| v.set(false));
            crate::tv_nav::hover_tile(&l,i);
        }
    });
    let w = l.as_weak();
    ow.on_pointer_click(move |x,y| {
        let Some(l) = w.upgrade() else {return};
        if let Some(i) = hit(&l,x,y) { activate(&l,i); }
        else if (x-WHEEL_CX).hypot(y-WHEEL_CY) <= HUB_R {
            let ow = l.global::<OrbitWheel>();
            if !ow.get_hub_key().is_empty() {
                l.global::<ShowPageState>().invoke_play_episode(ow.get_hub_key(),ow.get_hub_can_resume());
            }
        }
    });
    let w = l.as_weak();
    ow.on_scroll(move |delta| {
        if let Some(l) = w.upgrade() && let Some(i) = nav(&l,l.global::<TvUi>().get_focused_tile() as usize,
            if delta > 0. {Dir::Down} else {Dir::Up}) {crate::tv_nav::hover_tile(&l,i);}
    });
}

/// Rebuild `OrbitWheel` from `ShowPageState`. Safe to call on any thread with the window handle.
pub fn sync(laptop: &LaptopWindow) {
    if !active(laptop) {
        return;
    }
    let sp = laptop.global::<ShowPageState>();
    let ow = laptop.global::<OrbitWheel>();

    let seasons_m = sp.get_seasons();
    let s_count = seasons_m.row_count();
    let selected_key = sp.get_selected_season();

    let eps_m = sp.get_episodes();
    let e_count = eps_m.row_count();

    let tv = laptop.global::<TvUi>();
    let i = tv.get_focused_tile() as usize;
    let (hero,base,_) = bases(laptop);
    let focus_in_seasons = !tv.get_bar_focused() && (hero..base).contains(&i);
    let f_season = i.saturating_sub(hero).min(s_count.saturating_sub(1));
    let ep_focus = !tv.get_bar_focused() && i >= base;
    let f_ep = if ep_focus {i-base} else {ow.get_focused_ep() as usize}.min(e_count.saturating_sub(1));

    // Build season wedges (Specials = index 0 placed last per §4.2)
    let mut s_order: Vec<(usize, crate::SeasonTabData)> = (0..s_count)
        .filter_map(|i| seasons_m.row_data(i).map(|t| (i, t)))
        .collect();
    s_order.sort_by_key(|(_, t)| if t.index == 0 { 1 } else if t.index < 0 { 2 } else { 0 });

    let s_gap = wedge_gap_deg(s_order.len());
    let s_step = if s_order.is_empty() { 360.0 } else { 360.0 / s_order.len() as f32 };
    let mut s_wedges = Vec::with_capacity(s_order.len());
    for (pos, (orig_idx, tab)) in s_order.iter().enumerate() {
        let start = pos as f32 * s_step + s_gap * 0.5;
        let end = (pos + 1) as f32 * s_step - s_gap * 0.5;
        let is_foc = focus_in_seasons && pos == f_season;
        let is_sel = tab.rating_key == selected_key;
        let pull = if is_foc { PULL_PX } else { 0.0 };
        let (path, lx, ly) = wedge_path(WHEEL_CX, WHEEL_CY, SEASON_R1, SEASON_R2, start, end, pull);
        let state = if is_foc {
            "focused"
        } else if is_sel {
            "selected"
        } else if tab.watched || tab.fraction >= 0.99 {
            "watched"
        } else {
            "unwatched"
        };
        s_wedges.push(OrbitWedge {
            path: path.into(),
            arc_path: "".into(),
            lx,
            ly,
            label: season_label(tab.index, s_order.len()).into(),
            state: state.into(),
            show_label: true,
            focused: is_foc,
            has_part: false,
            rating_key: tab.rating_key.clone(),
            index: *orig_idx as i32,
        });
    }

    // Build episode wedges
    let e_gap = wedge_gap_deg(e_count);
    let e_step = if e_count == 0 { 360.0 } else { 360.0 / e_count as f32 };
    let mut e_wedges = Vec::with_capacity(e_count);
    for i in 0..e_count {
        let Some(ep) = eps_m.row_data(i) else { continue };
        let start = i as f32 * e_step + e_gap * 0.5;
        let end = (i + 1) as f32 * e_step - e_gap * 0.5;
        let is_foc = ep_focus && i == f_ep;
        let has_part = !ep.watched && ep.progress > 0.01 && ep.progress < 0.99;
        let pull = if is_foc { PULL_PX } else { 0.0 };
        let (path, lx, ly) = wedge_path(WHEEL_CX, WHEEL_CY, EP_R1, EP_R2, start, end, pull);
        let arc_path = if has_part {
            let sweep = (end - start) * ep.progress.clamp(0.0, 1.0);
            let (cx, cy) = crate::ring_geom::clock_polar(WHEEL_CX, WHEEL_CY, pull, (start + end) / 2.0);
            clock_arc_path(cx, cy, EP_R2 - 4.0, start, start + sweep)
        } else {
            String::new()
        };
        let state = if is_foc {
            "focused"
        } else if ep.watched {
            "watched"
        } else if has_part {
            "part"
        } else {
            "unwatched"
        };
        let lbl = if ep.num.is_empty() { (i + 1).to_string() } else { ep.num.to_string() };
        e_wedges.push(OrbitWedge {
            path: path.into(),
            arc_path: arc_path.into(),
            lx,
            ly,
            label: lbl.into(),
            state: state.into(),
            show_label: should_show_ep_label(i, e_count, f_ep),
            focused: is_foc,
            has_part,
            rating_key: ep.rating_key,
            index: i as i32,
        });
    }

    // Update hub + ShowPageState.focused_episode so the left card follows the focused wedge
    let up_next_key = sp.get_up_next_key();
    if let Some(ep) = eps_m.row_data(f_ep) {
        let is_up_next = !up_next_key.is_empty() && ep.rating_key == up_next_key;
        ow.set_hub_kicker(if is_up_next { "UP NEXT" } else { "SELECTED" }.into());
        let s_prefix = seasons_m.iter()
            .find(|s| s.rating_key == selected_key)
            .map(|t| if t.index == 0 { "Sp".into() } else { format!("S{}", t.index) })
            .unwrap_or_default();
        let title = if s_prefix.is_empty() {
            format!("E{}", ep.num)
        } else {
            format!("{s_prefix} · E{}", ep.num)
        };
        ow.set_hub_title(title.into());
        ow.set_hub_sub(if !ep.left.is_empty() { ep.left.clone() } else { ep.meta.clone() });
        ow.set_hub_key(ep.rating_key.clone());
        ow.set_hub_can_resume(ep.can_resume);
        sp.set_focused_episode(ep);
    } else {
        ow.set_hub_kicker("UP NEXT".into());
        ow.set_hub_title(sp.get_up_next_label());
        ow.set_hub_sub(sp.get_up_next_left());
        ow.set_hub_key(up_next_key);
        ow.set_hub_can_resume(sp.get_can_resume());
    }

    ow.set_season_wedges(ModelRc::new(VecModel::from(s_wedges)));
    ow.set_ep_wedges(ModelRc::new(VecModel::from(e_wedges)));
    ow.set_focus_in_seasons(focus_in_seasons);
    ow.set_focused_ep(f_ep as i32);
    ow.set_focused_season(f_season as i32);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remote_wraps_without_paging() {
        assert_eq!(wrap(0, 57, Dir::Up), 56);
        assert_eq!(wrap(56, 57, Dir::Down), 0);
        assert_eq!(wrap(0, 1, Dir::Up), 0);
    }

    #[test]
    fn season_label_rules() {
        assert_eq!(season_label(0, 6), "Sp");
        assert_eq!(season_label(3, 6), "S3");
        assert_eq!(season_label(3, 12), "S3");
        assert_eq!(season_label(3, 22), "3");
    }

    #[test]
    fn ep_label_density() {
        assert!(should_show_ep_label(2, 24, 0));
        assert!(should_show_ep_label(4, 45, 0));
        assert!(should_show_ep_label(13, 45, 13));
        assert!(!should_show_ep_label(13, 45, 0));
    }

    #[test]
    fn gap_clamps_to_spec() {
        assert!((wedge_gap_deg(6) - 1.4).abs() < 0.001);
        assert!(wedge_gap_deg(50) < 1.4);
    }
}
