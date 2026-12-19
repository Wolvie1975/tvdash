//! River page builders for Task 5: Home ("Tonight"), Information (3-day temperature curve),
//! Apps (last use), and Sports (schedule + league filters, no followed teams).

use slint::{Color, ComponentHandle, Image, Model, ModelRc, VecModel};

use super::layout::{self, LayoutInput, Side};
use crate::{
    AppsPage, HomeState, InfoState, LaptopWindow, RiverKind, RiverNode, RiverPill, RiverScaleTick, RiverSide,
    RiverState, RiverTheme, Scoreboard, SiteEditor,
};

fn side_to_slint(s: Side) -> RiverSide {
    match s {
        Side::Above => RiverSide::Above,
        Side::Below => RiverSide::Below,
        Side::None => RiverSide::None,
    }
}

fn clear_hero(rs: &RiverState) {
    rs.set_hero_eyebrow("".into());
    rs.set_hero_title("".into());
    rs.set_hero_title_size(84.0);
    rs.set_hero_meta("".into());
    rs.set_hero_sub("".into());
    rs.set_hero_progress(-1.0);
    rs.set_hero_has_art(false);
    rs.set_hero_art(Image::default());
    rs.set_hero_art_wide(true);
    rs.set_hero_art_label("".into());
    rs.set_hero_primary("".into());
    rs.set_hero_secondary("".into());
    rs.set_hero_score_mode(false);
    rs.set_footer_note("".into());
    rs.set_footer_pills(ModelRc::default());
    rs.set_footer_action("".into());
    rs.set_curve_commands("".into());
    rs.set_dotted_from(-1.0);
    rs.set_dotted_to(-1.0);
}

#[derive(Clone)]
struct DraftNode {
    id: String,
    kind: RiverKind,
    x: f32,
    y: f32,
    kicker: String,
    title: String,
    sub: String,
    color: Color,
    poster: Image,
    has_poster: bool,
    dim: bool,
    live: bool,
    lit: bool,
    label: String,
    force_side: Option<Side>,
    scale_label: Option<String>,
}

fn commit_nodes(
    rs: &RiverState,
    drafts: Vec<DraftNode>,
    line_y: f32,
    lit_to: f32,
    now_color: Color,
    focus: usize,
) -> Vec<f32> {
    let inputs: Vec<LayoutInput> = drafts
        .iter()
        .map(|d| LayoutInput {
            x: d.x,
            kicker_len: d.kicker.len(),
            title_len: d.title.len(),
            sub_len: d.sub.len(),
            has_poster: d.has_poster,
            force_side: d.force_side,
        })
        .collect();
    let placed = layout::place_nodes(&inputs);
    let node_xs: Vec<f32> = placed.iter().map(|p| p.x).collect();

    let mut nodes = Vec::with_capacity(drafts.len());
    let mut ticks = Vec::new();
    for (i, (d, p)) in drafts.into_iter().zip(placed.iter()).enumerate() {
        if let Some(sl) = d.scale_label {
            ticks.push(RiverScaleTick { x: p.x, label: sl.into(), active: i == focus, jump_index: i as i32 });
        }
        nodes.push(RiverNode {
            id: d.id.into(),
            kind: d.kind,
            index: i as i32,
            x: p.x,
            y: d.y,
            side: side_to_slint(p.side),
            kicker: d.kicker.into(),
            title: d.title.into(),
            sub: d.sub.into(),
            accent_color: d.color,
            poster: d.poster,
            has_poster: d.has_poster,
            dim: d.dim,
            ring: false,
            live: d.live,
            lit: d.lit,
            label: d.label.into(),
        });
    }

    let focus_clamped = if node_xs.is_empty() { 0 } else { focus.min(node_xs.len() - 1) };
    let offset = node_xs.get(focus_clamped).map(|&x| layout::offset_for_focus(x, layout::NOW_X)).unwrap_or(0.0);

    rs.set_line_y(line_y);
    rs.set_now_color(now_color);
    rs.set_show_now_dot(true);
    rs.set_lit_to(lit_to);
    rs.set_focus(if node_xs.is_empty() { -1 } else { focus_clamped as i32 });
    rs.set_target_offset(offset);
    rs.set_has_left_more(focus_clamped > 0);
    rs.set_has_right_more(focus_clamped + 1 < node_xs.len());
    rs.set_nodes(ModelRc::new(VecModel::from(nodes)));
    rs.set_scale_ticks(ModelRc::new(VecModel::from(ticks)));
    node_xs
}

/// 6.1 Home — "Tonight". No sports scores on Home (spec §0).
pub fn build_home(laptop: &LaptopWindow, focus: usize) -> Vec<f32> {
    let theme = laptop.global::<RiverTheme>();
    let accent = theme.get_accent();
    let new_col = theme.get_new_color();
    let wx_col = theme.get_weather();
    let leaf_col = theme.get_leaf();
    let adv_col = theme.get_advisory();
    let rs = laptop.global::<RiverState>();
    let home = laptop.global::<HomeState>();
    let info = laptop.global::<InfoState>();

    clear_hero(&rs);

    let up_next = home.get_up_next();
    let mut drafts = Vec::new();
    let mut x = layout::NOW_X;

    // Now: Up next from HomeState (no sports).
    if let Some(first) = up_next.row_data(0) {
        rs.set_hero_eyebrow("NOW · UP NEXT".into());
        rs.set_hero_eyebrow_color(accent);
        rs.set_hero_title(first.title.clone());
        rs.set_hero_title_size(76.0);
        rs.set_hero_meta(first.meta.clone());
        rs.set_hero_progress(first.progress);
        rs.set_hero_has_art(first.has_thumb);
        rs.set_hero_art(first.thumb.clone());
        rs.set_hero_art_wide(true);
        rs.set_hero_primary("Resume".into());

        drafts.push(DraftNode {
            id: first.key.to_string(),
            kind: RiverKind::Dot,
            x,
            y: 0.0,
            kicker: "NOW".into(),
            title: first.title.to_string(),
            sub: first.meta.to_string(),
            color: accent,
            poster: first.thumb,
            has_poster: first.has_thumb,
            dim: false,
            live: false,
            lit: true,
            label: "".into(),
            force_side: Some(Side::Below),
            scale_label: Some("NOW".into()),
        });
    } else {
        rs.set_hero_eyebrow("TONIGHT".into());
        rs.set_hero_eyebrow_color(accent);
        rs.set_hero_title("Nothing queued".into());
        rs.set_hero_meta(info.get_card_line());
        drafts.push(DraftNode {
            id: "home-now".into(),
            kind: RiverKind::Dot,
            x,
            y: 0.0,
            kicker: "NOW".into(),
            title: "Tonight".into(),
            sub: "Nothing in Up next".into(),
            color: accent,
            poster: Image::default(),
            has_poster: false,
            dim: false,
            live: false,
            lit: true,
            label: "".into(),
            force_side: Some(Side::Below),
            scale_label: Some("NOW".into()),
        });
    }
    x += 340.0;

    // Additional Up Next items (new episodes / continuing shows)
    for i in 1..up_next.row_count().min(4) {
        if let Some(item) = up_next.row_data(i) {
            drafts.push(DraftNode {
                id: item.key.to_string(),
                kind: RiverKind::Dot,
                x,
                y: 0.0,
                kicker: "UP NEXT".into(),
                title: item.title.to_string(),
                sub: item.meta.to_string(),
                color: new_col,
                poster: item.thumb,
                has_poster: item.has_thumb,
                dim: false,
                live: false,
                lit: false,
                label: "".into(),
                force_side: None,
                scale_label: None,
            });
            x += 290.0;
        }
    }

    // Weather advisory (if any)
    if info.get_has_alert() {
        drafts.push(DraftNode {
            id: "home-alert".into(),
            kind: RiverKind::Dot,
            x,
            y: 0.0,
            kicker: "ADVISORY".into(),
            title: info.get_alert_event().to_string(),
            sub: info.get_alert_until().to_string(),
            color: adv_col,
            poster: Image::default(),
            has_poster: false,
            dim: false,
            live: false,
            lit: false,
            label: "".into(),
            force_side: Some(Side::Above),
            scale_label: Some("ALERT".into()),
        });
        x += 290.0;
    }

    // Leaf charge milestone
    let leaf_state = info.get_leaf_state().to_string();
    if matches!(leaf_state.as_str(), "charging" | "done") {
        let stop = info.get_leaf_stop_time().to_string();
        drafts.push(DraftNode {
            id: "home-leaf".into(),
            kind: RiverKind::Dot,
            x,
            y: 0.0,
            kicker: if leaf_state == "done" { "LEAF READY" } else { "LEAF FULL BY" }.into(),
            title: if leaf_state == "done" { info.get_leaf_centre().to_string() } else { stop.clone() },
            sub: info.get_leaf_headline().to_string(),
            color: leaf_col,
            poster: Image::default(),
            has_poster: false,
            dim: false,
            live: false,
            lit: false,
            label: "".into(),
            force_side: None,
            scale_label: if !stop.is_empty() { Some(stop) } else { None },
        });
        x += 290.0;
    }

    // Coming days weather (no sports)
    let days = info.get_days();
    for i in 0..days.row_count().min(3) {
        if let Some(d) = days.row_data(i) {
            let lbl = d.label.to_string();
            drafts.push(DraftNode {
                id: format!("home-day-{i}"),
                kind: RiverKind::Dot,
                x,
                y: 0.0,
                kicker: lbl.to_uppercase(),
                title: format!("{} / {}", d.hi, d.lo),
                sub: d.glyph.to_string(),
                color: wx_col,
                poster: Image::default(),
                has_poster: false,
                dim: false,
                live: false,
                lit: false,
                label: "".into(),
                force_side: None,
                scale_label: Some(lbl.to_uppercase()),
            });
            x += 270.0;
        }
    }

    let ja = home.get_just_added();
    if ja.visible && !ja.title.is_empty() {
        rs.set_footer_note(format!("New today drifted in: {}", ja.title).into());
    }

    commit_nodes(&rs, drafts, 640.0, layout::NOW_X, accent, focus)
}

/// 6.2 Information — 3-day (72-hour) temperature curve using Catmull-Rom → Bézier.
pub fn build_info(laptop: &LaptopWindow, focus: usize) -> Vec<f32> {
    let theme = laptop.global::<RiverTheme>();
    let wx_col = theme.get_weather();
    let leaf_col = theme.get_leaf();
    let adv_col = theme.get_advisory();
    let rs = laptop.global::<RiverState>();
    let info = laptop.global::<InfoState>();

    clear_hero(&rs);
    rs.set_hero_eyebrow("NOW · WEATHER".into());
    rs.set_hero_eyebrow_color(wx_col);
    rs.set_hero_title(if info.get_has_weather() { info.get_temp() } else { "—".into() });
    rs.set_hero_title_size(132.0);
    rs.set_hero_meta(info.get_condition());
    rs.set_hero_sub(format!("{}  ·  {}  ·  {}", info.get_feels(), info.get_wind(), info.get_humidity()).into());

    let mut drafts = Vec::new();
    let mut curve_pts = Vec::new();

    if let Some(weather) = crate::bridge::river_weather()
        && !weather.hourly.is_empty()
    {
        let pts: Vec<_> = weather.hourly.iter().take(72).collect();
        let min_t = pts.iter().map(|h| h.temp).fold(f64::INFINITY, f64::min);
        let max_t = pts.iter().map(|h| h.temp).fold(f64::NEG_INFINITY, f64::max);
        let step_x = 58.0; // 72 * 58 ≈ 4176 px across 3 days

        for (i, h) in pts.iter().enumerate() {
            let x = layout::NOW_X + i as f32 * step_x;
            let abs_y = layout::temp_curve_y(h.temp, min_t, max_t, 560.0, 740.0);
            curve_pts.push((x, abs_y));

            // Place a labeled node every 6 hours (plus Now) so labels stay crisp and uncrowded.
            if i == 0 || i % 6 == 0 {
                let lbl = if i == 0 {
                    "NOW".to_string()
                } else {
                    h.at.format("%a %-I %p").to_string().to_uppercase()
                };
                drafts.push(DraftNode {
                    id: format!("info-h-{i}"),
                    kind: RiverKind::Dot,
                    x,
                    y: abs_y - 650.0,
                    kicker: lbl.clone(),
                    title: format!("{:.0}°", h.temp),
                    sub: h.precip_pct.map(|p| format!("{p}% precip")).unwrap_or_default(),
                    color: wx_col,
                    poster: Image::default(),
                    has_poster: false,
                    dim: false,
                    live: false,
                    lit: i == 0,
                    label: "".into(),
                    force_side: None,
                    scale_label: Some(if i == 0 { "NOW".into() } else { h.at.format("%a %-I%p").to_string() }),
                });
            }
        }
    } else {
        drafts.push(DraftNode {
            id: "info-empty".into(),
            kind: RiverKind::Dot,
            x: layout::NOW_X,
            y: 0.0,
            kicker: "NOW".into(),
            title: "No weather".into(),
            sub: "Set location in Settings".into(),
            color: wx_col,
            poster: Image::default(),
            has_poster: false,
            dim: false,
            live: false,
            lit: true,
            label: "".into(),
            force_side: Some(Side::Below),
            scale_label: Some("NOW".into()),
        });
    }

    if info.get_has_alert() {
        drafts.push(DraftNode {
            id: "info-alert".into(),
            kind: RiverKind::Dot,
            x: layout::NOW_X + 260.0,
            y: -40.0,
            kicker: "ADVISORY".into(),
            title: info.get_alert_event().to_string(),
            sub: info.get_alert_until().to_string(),
            color: adv_col,
            poster: Image::default(),
            has_poster: false,
            dim: false,
            live: false,
            lit: false,
            label: "".into(),
            force_side: Some(Side::Above),
            scale_label: None,
        });
    }

    let leaf_state = info.get_leaf_state().to_string();
    if matches!(leaf_state.as_str(), "charging" | "done") {
        drafts.push(DraftNode {
            id: "info-leaf".into(),
            kind: RiverKind::Dot,
            x: layout::NOW_X + 520.0,
            y: 0.0,
            kicker: "LEAF".into(),
            title: info.get_leaf_centre().to_string(),
            sub: info.get_leaf_headline().to_string(),
            color: leaf_col,
            poster: Image::default(),
            has_poster: false,
            dim: false,
            live: false,
            lit: false,
            label: "".into(),
            force_side: None,
            scale_label: None,
        });
    }

    if !info.get_today_range().is_empty() {
        let leaf = info.get_card_leaf().to_string();
        let note = if leaf.is_empty() {
            info.get_today_range().to_string()
        } else {
            format!("{}  ·  {leaf}", info.get_today_range())
        };
        rs.set_footer_note(note.into());
    }

    let node_xs = commit_nodes(&rs, drafts, 650.0, layout::NOW_X, wx_col, focus);
    if curve_pts.len() >= 2 {
        rs.set_curve_commands(layout::catmull_rom_svg(&curve_pts).into());
    }
    node_xs
}

/// 6.3 Apps — line ordered by last use, never-opened apps + `+ Add site` along the bottom.
pub fn build_apps(laptop: &LaptopWindow, focus: usize) -> Vec<f32> {
    let theme = laptop.global::<RiverTheme>();
    let accent = theme.get_accent();
    let rs = laptop.global::<RiverState>();
    let apps = laptop.global::<AppsPage>();

    clear_hero(&rs);

    let list = apps.get_apps();
    let last_id = apps.get_last_app_id().to_string();
    let last_ago = apps.get_last_app_ago().to_string();
    let mut apps_vec = Vec::new();
    for i in 0..list.row_count() {
        if let Some(a) = list.row_data(i) {
            apps_vec.push(a);
        }
    }
    // Put the last-opened app at Now, followed by the rest.
    apps_vec.sort_by_key(|a| if !last_id.is_empty() && a.id.as_str() == last_id { 0 } else { 1 });

    let drafts: Vec<DraftNode> = apps_vec
        .iter()
        .enumerate()
        .map(|(i, a)| {
            let is_last = i == 0 && !last_id.is_empty() && a.id.as_str() == last_id;
            DraftNode {
                id: a.id.to_string(),
                kind: RiverKind::Dot,
                x: layout::NOW_X + i as f32 * 300.0,
                y: 0.0,
                kicker: if is_last { "LAST OPENED".into() } else { "APP".into() },
                title: a.name.to_string(),
                sub: if is_last { last_ago.clone() } else { String::new() },
                color: a.color,
                poster: Image::default(),
                has_poster: false,
                dim: false,
                live: false,
                lit: i == 0,
                label: "".into(),
                force_side: None,
                scale_label: Some(match i {
                    0 => "NOW".into(),
                    1 => "TODAY".into(),
                    2 => "YESTERDAY".into(),
                    _ => "EARLIER".into(),
                }),
            }
        })
        .collect();

    if let Some(sel) = apps_vec.get(focus.min(apps_vec.len().saturating_sub(1))) {
        let is_last = !last_id.is_empty() && sel.id.as_str() == last_id;
        rs.set_hero_eyebrow(if is_last && !last_ago.is_empty() {
            format!("LAST OPENED · {}", last_ago.to_uppercase()).into()
        } else {
            "STREAMING APP".into()
        });
        rs.set_hero_eyebrow_color(accent);
        rs.set_hero_title(sel.name.clone());
        rs.set_hero_title_size(78.0);
        rs.set_hero_meta("Opens in browser · Guide brings you back".into());
        rs.set_hero_art_bg(sel.color);
        rs.set_hero_art_wide(true);
        if sel.has_logo {
            rs.set_hero_has_art(true);
            rs.set_hero_art(sel.logo.clone());
        } else {
            rs.set_hero_art_label(sel.name.clone());
        }
        rs.set_hero_primary("Open".into());
    } else {
        rs.set_hero_eyebrow("APPS".into());
        rs.set_hero_title("No apps configured".into());
        rs.set_hero_meta("Add a streaming site below to get started.".into());
    }

    rs.set_footer_action("+ Add site".into());

    commit_nodes(&rs, drafts, 640.0, layout::NOW_X, accent, focus)
}

/// 6.4 Sports — schedule line (finals left, live at Now, upcoming right) + league filter pills.
/// No followed teams (removed per Jason's decision).
pub fn build_sports(laptop: &LaptopWindow, focus: usize, league_filter: &str) -> Vec<f32> {
    let theme = laptop.global::<RiverTheme>();
    let accent = theme.get_accent();
    let live_col = theme.get_live();
    let muted = theme.get_muted();
    let rs = laptop.global::<RiverState>();
    let sb = laptop.global::<Scoreboard>();

    clear_hero(&rs);

    let mut games = Vec::new();
    for (kind, model) in [
        ("final", sb.get_final_cards()),
        ("live", sb.get_live_cards()),
        ("upcoming", sb.get_upcoming_cards()),
    ] {
        for i in 0..model.row_count() {
            if let Some(c) = model.row_data(i) {
                games.push((kind, c));
            }
        }
    }

    // Build league filter pills dynamically from loaded games (no "Following" pill).
    let mut leagues: Vec<String> = Vec::new();
    for (_, g) in &games {
        let lg = g.league.to_string();
        if !lg.is_empty() && !leagues.contains(&lg) {
            leagues.push(lg);
        }
    }
    let mut pills = vec![RiverPill {
        id: "".into(),
        label: "All".into(),
        active: league_filter.is_empty(),
    }];
    for lg in leagues {
        pills.push(RiverPill {
            id: lg.clone().into(),
            label: lg.clone().into(),
            active: league_filter.eq_ignore_ascii_case(&lg),
        });
    }
    rs.set_footer_pills(ModelRc::new(VecModel::from(pills)));

    let filtered: Vec<_> = games
        .into_iter()
        .filter(|(_, g)| league_filter.is_empty() || g.league.eq_ignore_ascii_case(league_filter))
        .collect();

    let drafts: Vec<DraftNode> = filtered
        .iter()
        .enumerate()
        .map(|(i, (kind, g))| {
            let is_live = *kind == "live";
            let is_final = *kind == "final";
            DraftNode {
                id: format!("sp-{i}"),
                kind: RiverKind::Dot,
                x: layout::NOW_X + i as f32 * 300.0,
                y: 0.0,
                kicker: format!("{} · {}", g.league, g.status),
                title: format!("{} @ {}", g.away.short, g.home.short),
                sub: format!("{} – {}", g.away.total, g.home.total),
                color: if is_live { live_col } else if is_final { muted } else { accent },
                poster: Image::default(),
                has_poster: false,
                dim: is_final,
                live: is_live,
                lit: is_live,
                label: "".into(),
                force_side: None,
                scale_label: Some(if is_live { "LIVE".into() } else if is_final { "FINAL".into() } else { g.status.to_string() }),
            }
        })
        .collect();

    if let Some((kind, g)) = filtered.get(focus.min(filtered.len().saturating_sub(1))) {
        let is_live = *kind == "live";
        rs.set_hero_score_mode(true);
        let badge = if is_live { "● LIVE".to_string() } else { kind.to_uppercase() };
        rs.set_hero_eyebrow(format!("{badge} · {} · {}", g.league, g.status).into());
        rs.set_hero_eyebrow_color(if is_live { live_col } else { accent });
        rs.set_score_away_name(g.away.full.clone());
        rs.set_score_away_val(g.away.total.clone());
        rs.set_score_home_name(g.home.full.clone());
        rs.set_score_home_val(g.home.total.clone());
        rs.set_hero_meta(g.meta.clone());
        if !g.game_url.is_empty() {
            rs.set_hero_primary("Watch".into());
        }
        rs.set_hero_secondary("Box score".into());
    } else {
        rs.set_hero_eyebrow("SPORTS".into());
        rs.set_hero_title(if sb.get_loading() { "Loading games…" } else { "No games scheduled" }.into());
        rs.set_hero_meta(sb.get_empty_message());
    }

    let now_color = if filtered.get(focus).is_some_and(|(k, _)| *k == "live") { live_col } else { accent };
    commit_nodes(&rs, drafts, 640.0, layout::NOW_X, now_color, focus)
}

/// Handle `+ Add site` footer action on Apps.
pub fn open_add_site(laptop: &LaptopWindow) {
    laptop.global::<SiteEditor>().invoke_add();
}
