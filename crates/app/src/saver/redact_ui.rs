//! Redacted on screen. The rules are in `redact`.

use std::rc::Rc;
use std::time::Duration;

use slint::{ComponentHandle, Image, ModelRc, Timer, TimerMode, VecModel};
use tvdash_core::Command;
use tvdash_core::models::MediaItem;

use crate::{LaptopWindow, Saver, SaverEvidence, SaverRedactLine, SaverRedactSpan};
use super::{
    format_runtime, redact, remember_cap, RedactRound, SaverRuntime, POOL_REFRESH, POOL_SIZE_DEFAULT, RT, SEEN_CAP,
};

pub(super) fn start_redacted(laptop: &LaptopWindow, generation: u64) {
    let (lines, evidence) = RT.with_borrow(|rt| (rt.redact_lines.clone(), rt.redact_evidence.clone()));
    let s = laptop.global::<Saver>();
    s.set_redacted_lines(ModelRc::from(lines));
    s.set_redacted_evidence(ModelRc::from(evidence));
    s.set_redacted_status("Retrieving files…".into());
    s.set_redacted_revealed(false);
    s.set_redacted_has_poster(false);
    s.set_redacted_poster(Image::default());
    s.set_redacted_title_typed("".into());
    s.set_redacted_footer("".into());
    RT.with_borrow(|rt| rt.send(Command::LoadSaverPool { generation, size: POOL_SIZE_DEFAULT }));

    let tick_timer = Timer::default();
    let weak = laptop.as_weak();
    tick_timer.start(TimerMode::Repeated, Duration::from_secs(1), move || {
        let Some(l) = weak.upgrade() else { return };
        tick_redacted(&l);
    });
    let pool_timer = Timer::default();
    pool_timer.start(TimerMode::Repeated, POOL_REFRESH, move || {
        RT.with_borrow(|rt| {
            if rt.active && rt.generation == generation {
                rt.send(Command::LoadSaverPool { generation, size: POOL_SIZE_DEFAULT });
            }
        });
    });
    RT.with_borrow_mut(|rt| rt.timers = vec![tick_timer, pool_timer]);
}

pub(super) fn advance_redacted(rt: &mut SaverRuntime) -> bool {
    if let Some(p) = rt.pending_pool.take() {
        rt.pool = p;
    }
    let mut picked: Option<(MediaItem, redact::File)> = None;
    for item in &rt.pool {
        if rt.seen_redact.iter().any(|id| id == &item.id) {
            continue;
        }
        let Some(summary) = item.summary.as_deref() else { continue };
        if item.extra.year.is_none() || item.poster.is_none() {
            continue;
        }
        let mut names: Vec<String> = item.extra.characters.clone();
        names.extend(item.extra.cast.iter().take(3).cloned());
        names.extend(item.extra.directors.iter().cloned());
        if let Some(file) = redact::build(summary, &item.title, &names) {
            picked = Some((item.clone(), file));
            break;
        }
    }
    let Some((item, file)) = picked else {
        rt.redact_round = None;
        return false;
    };
    remember_cap(&mut rt.seen_redact, &item.id, SEEN_CAP);
    let lines = redact::wrap(&file, 43);
    rt.trivia_posters.retain(|k, _| k == &item.id);
    rt.redact_round = Some(RedactRound { item, file, lines, secs: 0 });
    true
}

fn tick_redacted(laptop: &LaptopWindow) {
    let changed = RT.with_borrow_mut(|rt| {
        if !rt.active || rt.face != "redacted" {
            return false;
        }
        if let Some(r) = rt.redact_round.as_mut() {
            let total = redact::round_secs(&r.file);
            r.secs += 1;
            if r.secs >= total {
                advance_redacted(rt);
            }
            true
        } else if !rt.pool.is_empty() {
            advance_redacted(rt)
        } else {
            false
        }
    });
    if changed {
        render_redacted(laptop);
    }
}

pub(super) fn render_redacted(laptop: &LaptopWindow) {
    let s = laptop.global::<Saver>();
    RT.with_borrow(|rt| {
        let Some(r) = &rt.redact_round else {
            s.set_redacted_status(if rt.pool.is_empty() { "Retrieving files…" } else { "" }.into());
            s.set_redacted_title_typed("".into());
            s.set_redacted_revealed(false);
            s.set_redacted_has_poster(false);
            return;
        };
        let st = redact::stage(&r.file, r.secs);
        let id_tail: String = r.item.id.chars().rev().take(4).collect::<String>().chars().rev().collect();
        let year = r.item.extra.year.map(|y| y.to_string()).unwrap_or_else(|| "????".into());
        s.set_redacted_status("".into());
        s.set_redacted_case_no(format!("TVDASH · CASE FILE No. {year}-{id_tail}").into());
        s.set_redacted_year(format!("({year})").into());
        s.set_redacted_revealed(st.revealed);

        if st.revealed {
            let upper = r.item.title.to_uppercase();
            let reveal_at = redact::LIFT_SECS * (r.file.groups.min(redact::MAX_LIFTS) as u32 + 1);
            let elapsed = r.secs.saturating_sub(reveal_at);
            let take = ((elapsed + 1) * 30) as usize;
            let typed: String = upper.chars().take(take).collect();
            s.set_redacted_title_typed(typed.into());
            s.set_redacted_footer(format!("Next file in {} s", st.next_in).into());
            if let Some(img) = rt.trivia_posters.get(&r.item.id) {
                s.set_redacted_poster(img.clone());
                s.set_redacted_has_poster(true);
            } else {
                s.set_redacted_has_poster(false);
            }
        } else {
            s.set_redacted_title_typed("".into());
            let total_lifts = r.file.groups.min(redact::MAX_LIFTS);
            s.set_redacted_footer(
                format!("Bar lifts in {} s · {} of {} lifted", st.next_in, st.lifted, total_lifts).into(),
            );
            s.set_redacted_has_poster(false);
        }

        let lines_vec: Vec<SaverRedactLine> = r
            .lines
            .iter()
            .map(|line| {
                let spans: Vec<SaverRedactSpan> = line
                    .iter()
                    .map(|sp| {
                        let (bar, lifted) = match sp.piece {
                            None => (false, false),
                            Some(pi) => {
                                let is_shown = r.file.pieces.get(pi).is_some_and(|p| redact::shown(p, st));
                                (true, is_shown)
                            }
                        };
                        SaverRedactSpan {
                            col: sp.col as i32,
                            text: sp.text.as_str().into(),
                            bar,
                            lifted,
                        }
                    })
                    .collect();
                SaverRedactLine { spans: ModelRc::from(Rc::new(VecModel::from(spans))) }
            })
            .collect();
        rt.redact_lines.set_vec(lines_vec);

        let genres = if r.item.extra.genres.is_empty() {
            "— not listed —".to_owned()
        } else {
            r.item.extra.genres.iter().take(2).cloned().collect::<Vec<_>>().join(" · ")
        };
        let len = format_runtime(r.item.duration_ms);
        let rated = r.item.extra.content_rating.clone().unwrap_or_else(|| "— not listed —".into());
        let ev = vec![
            SaverEvidence { label: "YEAR".into(), value: year.clone().into(), sealed: false },
            SaverEvidence { label: "GENRE".into(), value: genres.clone().into(), sealed: false },
            SaverEvidence {
                label: "LENGTH".into(),
                value: if st.evidence >= 3 { len.clone() } else { "— sealed —".into() }.into(),
                sealed: st.evidence < 3,
            },
            SaverEvidence {
                label: "RATED".into(),
                value: if st.evidence >= 4 { rated.clone() } else { "— sealed —".into() }.into(),
                sealed: st.evidence < 4,
            },
        ];
        rt.redact_evidence.set_vec(ev);
        s.set_redacted_reveal_line1(format!("{year} · {len}").into());
        s.set_redacted_reveal_line2(format!("{genres} · {rated}").into());
        let cast2 = r.item.extra.cast.iter().take(2).cloned().collect::<Vec<_>>().join(", ");
        s.set_redacted_reveal_line3(cast2.into());
    });
}
