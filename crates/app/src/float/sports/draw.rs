//! What is drawn of it.

use chrono::DateTime;
use chrono_tz::Tz;
use slint::{Color, ComponentHandle, Image};
use tvdash_core::config::ClockFormat;
use tvdash_core::models::{ScoreboardGame, SportsGame};

use crate::float::titles;
use crate::focus::Rect;
use crate::scoreboard_view::{status_text, StatusTone};
use crate::{
    words, FloatSportBlock, FloatSportHead, FloatSportPill, FloatSportRow, FloatSportTick, FloatState, LaptopWindow,
    Scoreboard, Sports,
};
use super::{
    count, day_name, has_score, is_tbd, is_upcoming, join, matchup, now, ranked, start, start_text, sync, Block,
    Fixture, Kind, State, Tab, CHIP_H, CHIP_Y, S,
};

/// What a block says about its game: "7:00 PM", "Live · 2nd · 8:41", "Final", "Postponed".
pub(super) fn status(g: &ScoreboardGame, now: DateTime<Tz>, clock: ClockFormat) -> (String, StatusTone) {
    if is_upcoming(g) {
        let t = if is_tbd(g) { "TBD".into() } else { start_text(g.starts_at_utc, clock) };
        return (t, StatusTone::Upcoming);
    }
    match status_text(g, now, clock) {
        (t, StatusTone::Live) if t == "LIVE" => ("Live".into(), StatusTone::Live),
        (t, StatusTone::Live) => (format!("Live · {t}"), StatusTone::Live),
        other => other,
    }
}

impl State {
    // ---- What's drawn ----

    fn side(&self, url: &Option<String>) -> (bool, Image) {
        let img = url.as_ref().and_then(|u| self.logos.get(u)).cloned();
        (img.is_some(), img.unwrap_or_default())
    }

    fn game_block(&self, g: &ScoreboardGame, now: DateTime<Tz>) -> FloatSportBlock {
        let (text, tone) = status(g, now, self.clock());
        let score = has_score(g);
        let ((has_away_logo, away_logo), (has_home_logo, home_logo)) = (self.side(&g.away_logo_url), self.side(&g.home_logo_url));
        let fill = match tone {
            StatusTone::Live => 0x5B2B33,
            StatusTone::Upcoming => 0x33425F,
            _ => 0x3E434D,
        };
        FloatSportBlock {
            kind: "teams".into(),
            fill: rgb(fill),
            dim: tone == StatusTone::Muted,
            live: tone == StatusTone::Live,
            has_away_logo,
            away_logo,
            away_initials: g.away_initials.as_str().into(),
            has_home_logo,
            home_logo,
            home_initials: g.home_initials.as_str().into(),
            away_score: if score { g.away_score.as_str() } else { "" }.into(),
            home_score: if score { g.home_score.as_str() } else { "" }.into(),
            away_bold: g.away_winner || g.away_leading,
            home_bold: g.home_winner || g.home_leading,
            mid: if score { "–" } else if g.neutral_site { "vs" } else { "at" }.into(),
            title: format!("{} {} {}", ranked(g.away_rank, &g.away_name), if g.neutral_site { "vs" } else { "at" }, ranked(g.home_rank, &g.home_name)).into(),
            status: text.into(),
            note: g.broadcasts.as_str().into(),
            ..Default::default()
        }
    }

    fn fixture_block(&self, g: &SportsGame) -> FloatSportBlock {
        let ((has_away_logo, away_logo), (has_home_logo, home_logo)) = (self.side(&g.away_logo_url), self.side(&g.home_logo_url));
        FloatSportBlock {
            // In a small block the names only show without both logos.
            kind: if has_away_logo && has_home_logo { "teams" } else { "text" }.into(),
            has_away_logo,
            away_logo,
            away_initials: g.away_initials.as_str().into(),
            has_home_logo,
            home_logo,
            home_initials: g.home_initials.as_str().into(),
            mid: if g.is_neutral { "vs" } else { "at" }.into(),
            title: matchup(g).into(),
            status: self.fixture_time(g).into(),
            note: g.tv.as_str().into(),
            ..Default::default()
        }
    }

    fn fixture_time(&self, g: &SportsGame) -> String {
        if g.is_tbd { g.time_text.replace(words::TIME_TBD, "TBD") } else { start_text(g.starts_at_utc, self.clock()) }
    }

    pub(super) fn block(&self, b: &Block, now: DateTime<Tz>) -> FloatSportBlock {
        let r = self.block_rect(b);
        let text = |title: String, status: String| FloatSportBlock {
            kind: "text".into(),
            title: title.into(),
            status: status.into(),
            fill: rgb(0x3E434D),
            ..Default::default()
        };
        let mut out = match &b.kind {
            Kind::Game(i) => self.game_block(&self.games[*i], now),
            Kind::Earlier(of) => text(format!("{} earlier", of.len()), String::new()),
            Kind::Rest(n, _) => text(format!("+{n} more"), "OK shows all".into()),
            Kind::Fixture(i) => self.fixture_block(&self.fixtures[*i].game),
            Kind::Day(of) if of.len() == 1 => self.fixture_block(&self.fixtures[of[0]].game),
            Kind::Day(of) => {
                // To be decided goes last, so the first has the earliest time.
                let first = &self.fixtures[of[0]].game;
                let from = if first.is_tbd { "TBD".into() } else { format!("from {}", self.fixture_time(first)) };
                text(count(of.len()), from)
            }
        };
        if self.list {
            out.kind = "line".into();
            out.fill = rgb(if out.live { 0x5B2B33 } else { 0x363B45 });
        } else if self.tab == Tab::Comps {
            out.fill = rgb(b.color);
        }
        FloatSportBlock { id: b.id.as_str().into(), x: r.x, y: r.y, w: r.w, h: r.h, ..out }
    }

    /// The selected game, large above the guide.
    pub(super) fn head(&self, now: DateTime<Tz>) -> FloatSportHead {
        let Some(b) = self.sel_block().map(|i| &self.blocks[i]) else { return Default::default() };
        let game = |i: usize| {
            let g = &self.games[i];
            let s = self.game_block(g, now);
            FloatSportHead {
                kind: "game".into(),
                away_name: ranked(g.away_rank, &g.away_name).into(),
                home_name: ranked(g.home_rank, &g.home_name).into(),
                has_away_logo: s.has_away_logo,
                away_logo: s.away_logo,
                away_initials: s.away_initials,
                has_home_logo: s.has_home_logo,
                home_logo: s.home_logo,
                home_initials: s.home_initials,
                away_score: s.away_score,
                home_score: s.home_score,
                away_bold: s.away_bold,
                home_bold: s.home_bold,
                live: s.live,
                title: if is_upcoming(g) && is_tbd(g) { words::TIME_TBD.into() } else { s.status },
                line: join(&[&g.league_label, &g.broadcasts]).into(),
                ..Default::default()
            }
        };
        let event = |tag: &str, title: String, line: String| FloatSportHead {
            kind: "event".into(),
            tag: tag.into(),
            tag_color: rgb(if b.color == 0 { 0x474D59 } else { b.color }),
            title: title.into(),
            line: line.into(),
            ..Default::default()
        };
        let fixture = |f: &Fixture| {
            let mut h = event(
                &f.league,
                matchup(&f.game),
                join(&[&day_name(f.date), &self.fixture_time(&f.game), &f.game.venue, &f.game.city]),
            );
            h.channel = f.game.tv.as_str().into();
            h
        };
        match &b.kind {
            Kind::Game(i) => game(*i),
            Kind::Earlier(of) => game(of[self.early % of.len()]),
            Kind::Rest(n, _) => {
                let league = self.rows.iter().find(|r| (r.first..r.first + r.lanes).contains(&b.lane));
                let league = league.map(|r| r.label.clone()).unwrap_or_default();
                event(&league, format!("{} more", count(*n)), "OK shows the whole league".into())
            }
            Kind::Fixture(i) => fixture(&self.fixtures[*i]),
            Kind::Day(of) if of.len() == 1 => fixture(&self.fixtures[of[0]]),
            Kind::Day(of) => {
                let f = &self.fixtures[of[0]];
                let from = if f.game.is_tbd { String::new() } else { format!("from {}", self.fixture_time(&f.game)) };
                event(&f.league, count(of.len()), join(&[&day_name(f.date), &from, "OK shows them all"]))
            }
        }
    }
}

fn rgb(c: u32) -> Color {
    Color::from_argb_encoded(0xFF00_0000 | c)
}

pub(super) fn publish(laptop: &LaptopWindow) {
    let fs = laptop.global::<FloatState>();
    let (sb, sp) = (laptop.global::<Scoreboard>(), laptop.global::<Sports>());
    let now = now();
    S.with_borrow(|s| {
        let pill = |id: &str, label: &str, r: Rect| FloatSportPill {
            id: id.into(),
            label: label.into(),
            x: r.x,
            y: r.y,
            w: r.w,
            h: r.h,
            ..Default::default()
        };
        let header = s.header.iter().map(|p| FloatSportPill {
            selected: p.selected,
            dim: p.dim,
            ..pill(&p.id, &p.label, Rect { x: p.x, y: CHIP_Y, w: p.w, h: CHIP_H })
        });
        titles::update(fs.get_sp_pills(), header.collect(), |m| fs.set_sp_pills(m));
        let links = s.link_pills();
        let links = links.iter().zip(&s.links).map(|(t, (l, _))| pill(&t.id, l, t.rect));
        titles::update(fs.get_sp_links(), links.collect(), |m| fs.set_sp_links(m));
        let menu = s.hidden.iter().enumerate().map(|(i, (v, l))| pill(&format!("menu:{v}"), l, State::menu_rect(i)));
        titles::update(fs.get_sp_menu(), menu.collect(), |m| fs.set_sp_menu(m));
        fs.set_sp_menu_open(s.menu);

        let ticks = s.ticks.iter().map(|t| FloatSportTick { label: t.label.as_str().into(), x: t.x, bold: t.bold });
        titles::update(fs.get_sp_ticks(), ticks.collect(), |m| fs.set_sp_ticks(m));
        let l = s.lanes();
        let rows = s.rows.iter().map(|r| FloatSportRow {
            label: r.label.as_str().into(),
            y: l.y + r.first as f32 * l.pitch,
            h: (r.lanes - 1) as f32 * l.pitch + l.h,
        });
        titles::update(fs.get_sp_rows(), rows.collect(), |m| fs.set_sp_rows(m));
        let blocks = s.blocks.iter().map(|b| s.block(b, now));
        titles::update(fs.get_sp_blocks(), blocks.collect(), |m| fs.set_sp_blocks(m));
        fs.set_sp_now_x(s.now_x.unwrap_or(-1.0));
        fs.set_sp_list(s.list);
        fs.set_sp_scroll(s.step[s.t()] as f32 * l.pitch);
        fs.set_sp_more(s.step[s.t()] < s.last_step());
        fs.set_sp_head(s.head(now));
        fs.set_sp_empty(s.empty.as_str().into());
        fs.set_sp_empty_button(s.has_empty_button());
        let (note, warn) = match s.tab {
            _ if s.blocks.is_empty() => (Default::default(), false),
            Tab::Board if !sb.get_error().is_empty() => (sb.get_error(), true),
            Tab::Board => (sb.get_fresh(), sb.get_stale()),
            Tab::Comps if !sp.get_error().is_empty() => (sp.get_error(), true),
            Tab::Comps => (Default::default(), false),
        };
        fs.set_sp_note(note);
        fs.set_sp_warn(warn);
    });
}

/// OK on a block.
pub(super) fn block(laptop: &LaptopWindow, id: &str, filter: impl Fn(&str)) {
    let Some(kind) = S.with_borrow(|s| s.blocks.iter().find(|b| b.id == id).map(|b| b.kind.clone())) else {
        return crate::float::no_action(id);
    };
    match kind {
        Kind::Game(i) => {
            let link = S.with_borrow(|s| {
                let g = s.games.get(i)?;
                Some((format!("{} at {}", g.away_name, g.home_name), g.source_url.clone().filter(|u| !u.is_empty())?))
            });
            if let Some((label, url)) = link {
                laptop.global::<Scoreboard>().invoke_open_url(label.into(), url.into());
            }
        }
        Kind::Earlier(_) => {
            S.with_borrow_mut(|s| s.early += 1);
            publish(laptop);
        }
        Kind::Rest(_, value) => filter(&value),
        Kind::Day(of) if of.len() > 1 => {
            S.with_borrow_mut(|s| {
                s.day = s.fixtures.get(of[0]).map(|f| (f.date, f.league.clone()));
                s.step[Tab::Comps as usize] = 0;
                s.sel[Tab::Comps as usize].clear();
            });
            sync(laptop);
            crate::float::focus_index(laptop, start());
        }
        Kind::Day(_) | Kind::Fixture(_) => {
            crate::float::focus_id(laptop, id);
            crate::float::focus_id(laptop, "link:0");
        }
    }
}
