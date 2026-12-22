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
    rs.set_now_x(layout::NOW_X);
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

    // Now: Up next from HomeState (no sports). Update hero block to follow focused node.
    if let Some(first) = up_next.row_data(0) {
        let hero_item = up_next.row_data(focus).unwrap_or_else(|| first.clone());
        rs.set_hero_eyebrow(if focus == 0 { "NOW · UP NEXT" } else { "UP NEXT" }.into());
        rs.set_hero_eyebrow_color(accent);
        rs.set_hero_title(hero_item.title.clone());
        rs.set_hero_title_size(76.0);
        rs.set_hero_meta(hero_item.meta.clone());
        rs.set_hero_progress(hero_item.progress);
        rs.set_hero_has_art(hero_item.has_thumb);
        rs.set_hero_art(hero_item.thumb.clone());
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
        let lg = g.filter_league.to_string();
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
        .filter(|(_, g)| league_filter.is_empty() || g.filter_league.eq_ignore_ascii_case(league_filter))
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

/// 6.5 Library landings (Movies / TV Series) & 6.6 Browse all (lazy A–Z).
pub fn build_library(laptop: &LaptopWindow, focus: usize) -> Vec<f32> {
    let theme = laptop.global::<RiverTheme>();
    let accent = theme.get_accent();
    let new_col = theme.get_new_color();
    let wx_col = theme.get_weather();
    let muted = theme.get_muted();
    let rs = laptop.global::<RiverState>();
    let lib = laptop.global::<crate::Library>();
    let browse = laptop.global::<crate::Browse>();

    clear_hero(&rs);

    let is_browse = lib.get_browse_all();
    let media_tab = lib.get_media_tab().to_string();

    if is_browse {
        // 6.6 Browse all: lazy A–Z line with letter gate and bottom A–Z strip.
        let letters = ["#", "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R", "S", "T", "U", "V", "W", "X", "Y", "Z"];
        let cur_letter = browse.get_letter().clamp(0, 26) as usize;
        let pills: Vec<RiverPill> = letters
            .iter()
            .enumerate()
            .map(|(i, l)| RiverPill { id: format!("az:{i}").into(), label: (*l).into(), active: i == cur_letter })
            .collect();
        rs.set_footer_pills(ModelRc::new(VecModel::from(pills)));

        let items_model = browse.get_items();
        let n = items_model.row_count();
        let mut drafts = Vec::with_capacity(n + 1);
        let mut x = layout::NOW_X;

        // Letter gate at the start of the active letter.
        drafts.push(DraftNode {
            id: format!("gate-{}", letters[cur_letter]),
            kind: RiverKind::Gate,
            x,
            y: 0.0,
            kicker: "".into(),
            title: "".into(),
            sub: "".into(),
            color: accent,
            poster: Image::default(),
            has_poster: false,
            dim: false,
            live: false,
            lit: true,
            label: letters[cur_letter].into(),
            force_side: Some(Side::None),
            scale_label: Some(letters[cur_letter].into()),
        });
        x += 180.0;

        for i in 0..n {
            if let Some(it) = items_model.row_data(i) {
                drafts.push(DraftNode {
                    id: it.key.to_string(),
                    kind: RiverKind::Dot,
                    x,
                    y: 0.0,
                    kicker: if it.watched { "WATCHED".into() } else { "".into() },
                    title: it.title.to_string(),
                    sub: it.meta.to_string(),
                    color: if it.watched { accent } else { muted },
                    poster: it.poster,
                    has_poster: it.has_poster,
                    dim: it.watched,
                    live: false,
                    lit: it.watched,
                    label: "".into(),
                    force_side: None,
                    scale_label: None,
                });
                x += 280.0;
            }
        }

        let item_idx = focus.saturating_sub(1).min(n.saturating_sub(1));
        if let Some(sel) = items_model.row_data(item_idx) {
            rs.set_hero_eyebrow(format!("{} · {} OF {} {}", letters[cur_letter], item_idx + 1, n, if media_tab == "tv" { "SHOWS" } else { "MOVIES" }).into());
            rs.set_hero_eyebrow_color(accent);
            rs.set_hero_title(sel.title.clone());
            rs.set_hero_title_size(68.0);
            rs.set_hero_meta(sel.meta.clone());
            rs.set_hero_has_art(sel.has_poster);
            rs.set_hero_art(sel.poster.clone());
            rs.set_hero_art_wide(false);
            rs.set_hero_primary(if media_tab == "tv" { "Episodes" } else { "Play" }.into());
            rs.set_hero_secondary("Back to library".into());
        } else {
            rs.set_hero_eyebrow(format!("BROWSE · {}", letters[cur_letter]).into());
            rs.set_hero_title("No titles".into());
            rs.set_hero_secondary("Back to library".into());
        }

        return commit_nodes(&rs, drafts, 700.0, layout::NOW_X, accent, focus);
    }

    // 6.5 Library landings (Movies / TV Series)
    let pills = vec![
        RiverPill { id: "lib:movies".into(), label: "Movies".into(), active: media_tab != "tv" },
        RiverPill { id: "lib:tv".into(), label: "TV Series".into(), active: media_tab == "tv" },
        RiverPill { id: "lib:browse".into(), label: "Browse all".into(), active: false },
    ];
    rs.set_footer_pills(ModelRc::new(VecModel::from(pills)));

    let mut cards: Vec<(String, crate::PosterCardData, Color)> = Vec::new();
    let cw = lib.get_continue_watching();
    for i in 0..cw.row_count().min(6) {
        if let Some(c) = cw.row_data(i) {
            cards.push(("CONTINUE".into(), c, accent));
        }
    }
    let aw = lib.get_added_week();
    for i in 0..aw.row_count().min(6) {
        if let Some(c) = aw.row_data(i) {
            cards.push(("ADDED".into(), c, new_col));
        }
    }
    let wa = lib.get_watch_again();
    for i in 0..wa.row_count().min(4) {
        if let Some(c) = wa.row_data(i) {
            cards.push(("WATCH AGAIN".into(), c, wx_col));
        }
    }

    let mut x = layout::NOW_X;
    let drafts: Vec<DraftNode> = cards
        .iter()
        .enumerate()
        .map(|(i, (k, c, col))| {
            let nx = x;
            x += 290.0;
            DraftNode {
                id: format!("lib-{i}"),
                kind: RiverKind::Dot,
                x: nx,
                y: 0.0,
                kicker: k.clone(),
                title: c.title.to_string(),
                sub: c.subtitle.to_string(),
                color: *col,
                poster: c.poster.clone(),
                has_poster: c.has_poster,
                dim: false,
                live: false,
                lit: k == "CONTINUE",
                label: "".into(),
                force_side: None,
                scale_label: if i == 0 {
                    Some("NOW".into())
                } else if k == "ADDED" && cards.get(i.saturating_sub(1)).is_some_and(|p| p.0 != "ADDED") {
                    Some("THIS WEEK".into())
                } else {
                    None
                },
            }
        })
        .collect();

    if let Some((k, sel, _)) = cards.get(focus.min(cards.len().saturating_sub(1))) {
        rs.set_hero_eyebrow(k.clone().into());
        rs.set_hero_eyebrow_color(accent);
        rs.set_hero_title(sel.title.clone());
        rs.set_hero_title_size(68.0);
        rs.set_hero_meta(sel.subtitle.clone());
        rs.set_hero_progress(if sel.progress > 0.0 { sel.progress } else { -1.0 });
        rs.set_hero_has_art(sel.has_poster);
        rs.set_hero_art(sel.poster.clone());
        rs.set_hero_art_wide(false);
        rs.set_hero_primary(if sel.progress > 0.0 { "Resume" } else { "Play" }.into());
        rs.set_hero_secondary(if media_tab == "tv" { "Episodes" } else { "Details" }.into());
    } else {
        rs.set_hero_eyebrow(if media_tab == "tv" { "TV SERIES" } else { "MOVIES" }.into());
        rs.set_hero_title("Library is empty".into());
    }

    commit_nodes(&rs, drafts, 700.0, layout::NOW_X, accent, focus)
}

/// 6.7 Movie page — runtime line from x 96 to x 1300 with 10-min ticks, END diamond,
/// and a dotted line into collection / more like this.
pub fn build_movie(laptop: &LaptopWindow, focus: usize) -> Vec<f32> {
    let theme = laptop.global::<RiverTheme>();
    let accent = theme.get_accent();
    let new_col = theme.get_new_color();
    let rs = laptop.global::<RiverState>();
    let mv = laptop.global::<crate::MoviePageState>();

    clear_hero(&rs);
    rs.set_hero_eyebrow(mv.get_kicker());
    rs.set_hero_eyebrow_color(accent);
    rs.set_hero_title(mv.get_title());
    rs.set_hero_title_size(76.0);
    rs.set_hero_meta(mv.get_short_meta());
    rs.set_hero_sub(mv.get_summary());
    rs.set_hero_has_art(mv.get_has_poster());
    rs.set_hero_art(mv.get_poster());
    rs.set_hero_art_wide(false);
    rs.set_hero_primary(mv.get_play_label());
    if mv.get_show_from_start() {
        rs.set_hero_secondary("From start".into());
    }

    let start_x = 96.0;
    let end_x = 1300.0;
    let prog = mv.get_progress().clamp(0.0, 1.0);
    let lit_to = start_x + (end_x - start_x) * prog;

    // 10-minute tick marks (fallback when Plex chapters aren't fetched yet, spec §6.7).
    let tick_count = 10usize;
    let mut drafts = Vec::with_capacity(tick_count + 2);
    for i in 0..tick_count {
        let tx = start_x + (end_x - start_x) * (i as f32 / tick_count as f32);
        let lit = tx <= lit_to;
        let mins = i * 10;
        drafts.push(DraftNode {
            id: format!("mv-tick-{i}"),
            kind: RiverKind::Tick,
            x: tx,
            y: 0.0,
            kicker: if i == 0 { "START".into() } else { "".into() },
            title: if i == 0 { "0:00".into() } else { format!("{}:{:02}", mins / 60, mins % 60) },
            sub: "".into(),
            color: if lit { accent } else { theme.get_muted() },
            poster: Image::default(),
            has_poster: false,
            dim: false,
            live: false,
            lit,
            label: "".into(),
            force_side: Some(Side::Below),
            scale_label: None,
        });
    }

    // END diamond
    drafts.push(DraftNode {
        id: "mv-end".into(),
        kind: RiverKind::End,
        x: end_x,
        y: 0.0,
        kicker: "END".into(),
        title: "".into(),
        sub: "".into(),
        color: new_col,
        poster: Image::default(),
        has_poster: false,
        dim: false,
        live: false,
        lit: prog >= 0.99,
        label: "".into(),
        force_side: Some(Side::Below),
        scale_label: Some("END".into()),
    });

    if mv.get_in_collection() {
        drafts.push(DraftNode {
            id: "mv-col".into(),
            kind: RiverKind::Dot,
            x: end_x + 260.0,
            y: 0.0,
            kicker: "COLLECTION".into(),
            title: mv.get_collection_title().to_string(),
            sub: mv.get_collection_position().to_string(),
            color: new_col,
            poster: mv.get_collection_poster(),
            has_poster: true,
            dim: false,
            live: false,
            lit: false,
            label: "".into(),
            force_side: Some(Side::Above),
            scale_label: None,
        });
    }

    let node_xs = commit_nodes(&rs, drafts, 780.0, lit_to, accent, focus);
    rs.set_now_x(lit_to);
    rs.set_dotted_from(end_x);
    rs.set_dotted_to(end_x + 320.0);
    node_xs
}

/// 6.8 Show page — season pills (finished seasons folded into ticks) and current season episodes.
pub fn build_show(laptop: &LaptopWindow, focus: usize) -> Vec<f32> {
    let theme = laptop.global::<RiverTheme>();
    let accent = theme.get_accent();
    let new_col = theme.get_new_color();
    let muted = theme.get_muted();
    let rs = laptop.global::<RiverState>();
    let sh = laptop.global::<crate::ShowPageState>();

    clear_hero(&rs);
    rs.set_hero_eyebrow(if sh.get_up_next_label().is_empty() {
        "SERIES".into()
    } else {
        format!("UP NEXT · {}", sh.get_up_next_label()).into()
    });
    rs.set_hero_eyebrow_color(accent);
    rs.set_hero_title(sh.get_title());
    rs.set_hero_title_size(76.0);
    rs.set_hero_meta(sh.get_meta());
    rs.set_hero_sub(sh.get_up_next_left());
    rs.set_hero_progress(if sh.get_up_next_progress() > 0.0 { sh.get_up_next_progress() } else { -1.0 });
    rs.set_hero_primary(if sh.get_can_resume() {
        format!("Resume {}", sh.get_up_next_label()).into()
    } else {
        "Play".into()
    });
    rs.set_hero_secondary("From S1 · E1".into());

    let seasons = sh.get_seasons();
    let selected = sh.get_selected_season().to_string();
    let eps = sh.get_episodes();

    let mut drafts = Vec::new();
    let mut x = 140.0;
    let mut lit_to = x;

    for i in 0..seasons.row_count() {
        if let Some(s) = seasons.row_data(i) {
            let is_cur = s.rating_key.as_str() == selected;
            drafts.push(DraftNode {
                id: s.rating_key.to_string(),
                kind: if s.watched && !is_cur { RiverKind::Tick } else { RiverKind::Gate },
                x,
                y: 0.0,
                kicker: if is_cur { s.progress.to_string() } else { "".into() },
                title: if is_cur { s.title.to_string() } else { "".into() },
                sub: if s.watched && !is_cur { "watched".into() } else { s.caption.to_string() },
                color: if s.watched { accent } else { new_col },
                poster: Image::default(),
                has_poster: false,
                dim: s.watched && !is_cur,
                live: false,
                lit: s.watched || is_cur,
                label: format!("S{}", s.index),
                force_side: if is_cur { Some(Side::Above) } else { Some(Side::Below) },
                scale_label: None,
            });
            if s.watched {
                lit_to = x;
            }
            x += if s.watched && !is_cur { 96.0 } else { 140.0 };

            if is_cur {
                for j in 0..eps.row_count().min(20) {
                    if let Some(ep) = eps.row_data(j) {
                        let is_up_next = ep.rating_key == sh.get_up_next_key();
                        if ep.watched || is_up_next {
                            lit_to = x;
                        }
                        drafts.push(DraftNode {
                            id: ep.rating_key.to_string(),
                            kind: RiverKind::Dot,
                            x,
                            y: 0.0,
                            kicker: ep.num.to_string(),
                            title: ep.title.to_string(),
                            sub: ep.left.to_string(),
                            color: if ep.watched || is_up_next { accent } else { muted },
                            poster: Image::default(),
                            has_poster: false,
                            dim: false,
                            live: false,
                            lit: ep.watched || is_up_next,
                            label: "".into(),
                            force_side: None,
                            scale_label: None,
                        });
                        x += 170.0;
                    }
                }
            }
        }
    }

    let node_xs = commit_nodes(&rs, drafts, 780.0, lit_to, accent, focus);
    rs.set_now_x(lit_to);
    node_xs
}

/// 6.9 Collections — default A–Z with letter gates and Plex collection covers.
/// No "Last opened" sort (removed per Jason's decision).
pub fn build_collections(laptop: &LaptopWindow, focus: usize, sort_mode: &str) -> Vec<f32> {
    let theme = laptop.global::<RiverTheme>();
    let accent = theme.get_accent();
    let muted = theme.get_muted();
    let rs = laptop.global::<RiverState>();
    let lib = laptop.global::<crate::Library>();

    clear_hero(&rs);

    let pills = vec![
        RiverPill { id: "csort:az".into(), label: "A–Z".into(), active: sort_mode == "az" || sort_mode.is_empty() },
        RiverPill { id: "csort:updated".into(), label: "Recently updated".into(), active: sort_mode == "updated" },
        RiverPill { id: "csort:unwatched".into(), label: "Unwatched".into(), active: sort_mode == "unwatched" },
    ];
    rs.set_footer_pills(ModelRc::new(VecModel::from(pills)));

    let cols_model = lib.get_collections();
    let mut cols: Vec<crate::CollectionCardData> = (0..cols_model.row_count()).filter_map(|i| cols_model.row_data(i)).collect();
    match sort_mode {
        "unwatched" => cols.retain(|c| c.progress < 0.99),
        "updated" => {}
        _ => cols.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase())),
    }

    let mut drafts = Vec::new();
    let mut x = layout::NOW_X;
    let mut last_letter = String::new();
    let use_gates = sort_mode == "az" || sort_mode.is_empty();

    for (i, c) in cols.iter().enumerate() {
        let first = c.title.chars().next().map(|ch| if ch.is_ascii_alphabetic() { ch.to_ascii_uppercase().to_string() } else { "#".into() }).unwrap_or_else(|| "#".into());
        if use_gates && first != last_letter {
            last_letter = first.clone();
            drafts.push(DraftNode {
                id: format!("cgate-{first}"),
                kind: RiverKind::Gate,
                x,
                y: 0.0,
                kicker: "".into(),
                title: "".into(),
                sub: "".into(),
                color: accent,
                poster: Image::default(),
                has_poster: false,
                dim: false,
                live: false,
                lit: i == 0,
                label: first.clone(),
                force_side: Some(Side::None),
                scale_label: Some(first),
            });
            x += 160.0;
        }
        let done = c.progress >= 0.99;
        drafts.push(DraftNode {
            id: c.rating_key.to_string(),
            kind: RiverKind::Dot,
            x,
            y: 0.0,
            kicker: if done { "✓ FINISHED".into() } else { c.detail.to_string() },
            title: c.title.to_string(),
            sub: format!("{} items", c.child_count),
            color: if done { accent } else { muted },
            poster: c.poster.clone(),
            has_poster: c.has_poster,
            dim: done,
            live: false,
            lit: done,
            label: "".into(),
            force_side: None,
            scale_label: None,
        });
        x += 300.0;
    }

    if let Some(sel) = cols.get(focus.min(cols.len().saturating_sub(1))) {
        rs.set_hero_eyebrow(format!("{} OF {} COLLECTIONS", focus.min(cols.len().saturating_sub(1)) + 1, cols.len()).into());
        rs.set_hero_eyebrow_color(accent);
        rs.set_hero_title(sel.title.clone());
        rs.set_hero_title_size(68.0);
        rs.set_hero_meta(sel.detail.clone());
        rs.set_hero_progress(if sel.progress > 0.0 { sel.progress } else { -1.0 });
        rs.set_hero_has_art(sel.has_poster);
        rs.set_hero_art(sel.poster.clone());
        rs.set_hero_art_wide(false);
        rs.set_hero_primary("Open collection".into());
    } else {
        rs.set_hero_eyebrow("COLLECTIONS".into());
        rs.set_hero_title("No collections".into());
    }

    commit_nodes(&rs, drafts, 700.0, layout::NOW_X, accent, focus)
}

/// 6.10 Collection page — release years line lit to the first unwatched movie.
pub fn build_collection(laptop: &LaptopWindow, focus: usize) -> Vec<f32> {
    let theme = laptop.global::<RiverTheme>();
    let accent = theme.get_accent();
    let muted = theme.get_muted();
    let rs = laptop.global::<RiverState>();
    let cp = laptop.global::<crate::CollectionPageState>();

    clear_hero(&rs);
    rs.set_hero_eyebrow(if cp.get_years().is_empty() { "COLLECTION".into() } else { cp.get_years() });
    rs.set_hero_eyebrow_color(accent);
    rs.set_hero_title(cp.get_title());
    rs.set_hero_title_size(68.0);
    rs.set_hero_meta(cp.get_meta());
    rs.set_hero_sub(cp.get_progress_text());
    rs.set_hero_has_art(cp.get_has_poster());
    rs.set_hero_art(cp.get_poster());
    rs.set_hero_art_wide(false);
    if !cp.get_next_title().is_empty() {
        rs.set_hero_primary(format!("Play {}", cp.get_next_title()).into());
    }

    let items = cp.get_items();
    let mut drafts = Vec::new();
    let mut x = 140.0;
    let mut lit_to = x;
    let mut seen_unwatched = false;

    for i in 0..items.row_count() {
        if let Some(it) = items.row_data(i) {
            if !seen_unwatched {
                lit_to = x;
                if !it.watched {
                    seen_unwatched = true;
                }
            }
            drafts.push(DraftNode {
                id: it.rating_key.to_string(),
                kind: RiverKind::Dot,
                x,
                y: 0.0,
                kicker: if it.watched { format!("{} ✓", it.year) } else { it.year.to_string() },
                title: it.title.to_string(),
                sub: it.status.to_string(),
                color: if it.watched { accent } else { muted },
                poster: it.poster,
                has_poster: it.has_poster,
                dim: false,
                live: false,
                lit: it.watched,
                label: "".into(),
                force_side: None,
                scale_label: Some(it.year.to_string()),
            });
            x += 170.0;
        }
    }

    let node_xs = commit_nodes(&rs, drafts, 780.0, lit_to, accent, focus);
    rs.set_now_x(lit_to);
    node_xs
}

/// 7 Settings & Accounts — categories along the line; active category summary above Now.
pub fn build_settings(laptop: &LaptopWindow, focus: usize) -> Vec<f32> {
    let theme = laptop.global::<RiverTheme>();
    let accent = theme.get_accent();
    let live_col = theme.get_live();
    let ok_col = theme.get_leaf();
    let adv_col = theme.get_advisory();
    let muted = theme.get_muted();
    let rs = laptop.global::<RiverState>();
    let display = laptop.global::<crate::Display>();
    let accounts = laptop.global::<crate::Accounts>();

    clear_hero(&rs);

    let accent_label = match theme.get_accent_name().as_str() {
        "teal" => "Teal",
        "violet" => "Violet",
        "rose" => "Rose",
        _ => "Amber",
    };

    let cats: Vec<(&str, &str, Color)> = vec![
        ("Display", "River · Dashboard UI · Accent", accent),
        ("Screensaver", "Now showing · Guess · Stack · Bounce", accent),
        ("Ticker", "Float / Strip style & sources", muted),
        ("Accounts", "Plex · TMDB · Tautulli · Sports", ok_col),
        ("Streaming sites", "Manage browser sites", muted),
        ("Server", "Libraries & activity", muted),
        ("Sports", "Schedule & tab visibility", muted),
        ("What's new", "Release notes", muted),
        ("Diagnostics", "Service health", adv_col),
        ("Quit tvdash", "Close tvdash", live_col),
    ];

    let idx = focus.min(cats.len().saturating_sub(1));
    let drafts: Vec<DraftNode> = cats
        .iter()
        .enumerate()
        .map(|(i, (name, desc, col))| DraftNode {
            id: format!("set-{i}"),
            kind: RiverKind::Dot,
            x: layout::NOW_X + i as f32 * 260.0,
            y: 0.0,
            kicker: if i == idx { "OPEN".into() } else { "".into() },
            title: (*name).into(),
            sub: (*desc).into(),
            color: *col,
            poster: Image::default(),
            has_poster: false,
            dim: false,
            live: false,
            lit: i == idx,
            label: "".into(),
            force_side: None,
            scale_label: Some((*name).to_uppercase()),
        })
        .collect();

    let (cat_name, cat_desc, cat_col) = cats[idx];
    rs.set_hero_eyebrow(format!("SETTINGS › {}", cat_name.to_uppercase()).into());
    rs.set_hero_eyebrow_color(cat_col);
    rs.set_hero_title(cat_name.into());
    rs.set_hero_title_size(72.0);
    rs.set_hero_meta(cat_desc.into());

    match cat_name {
        "Display" => {
            rs.set_hero_sub(format!("Dashboard: {}  ·  Accent: {accent_label}", display.get_dashboard_ui()).into());
            rs.set_hero_primary("Dashboard UI".into());
            rs.set_hero_secondary(format!("Accent: {accent_label}").into());
        }
        "Screensaver" => {
            rs.set_hero_sub(format!("Current: {}", laptop.global::<crate::ClockFace>().get_face_label()).into());
            rs.set_hero_primary("Choose screensaver".into());
            rs.set_hero_secondary("Preview".into());
        }
        "Accounts" => {
            let rows = accounts.get_accounts();
            let summary: Vec<String> = (0..rows.row_count().min(4))
                .filter_map(|i| rows.row_data(i))
                .map(|r| format!("{} · {}", r.name, r.status))
                .collect();
            rs.set_hero_sub(summary.join("  |  ").into());
        }
        "Quit tvdash" => {
            rs.set_hero_primary("Quit tvdash".into());
        }
        _ => {}
    }

    commit_nodes(&rs, drafts, 700.0, layout::NOW_X, cat_col, idx)
}
