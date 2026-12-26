//! Which came first? on screen. The rules are in `first`.

use std::time::Duration;

use slint::{ComponentHandle, Timer, TimerMode};
use tvdash_core::Command;

use crate::{LaptopWindow, Saver, SaverFirstFilm};
use super::{first, remember_cap, FirstRound, SaverRuntime, POOL_REFRESH, POOL_SIZE_DEFAULT, RT, SEEN_CAP};

pub(super) fn start_first(laptop: &LaptopWindow, generation: u64) {
    let s = laptop.global::<Saver>();
    s.set_first_has_pair(false);
    s.set_first_revealed(false);
    s.set_first_heading("Which came out first?".into());
    s.set_first_sub("Finding a pair…".into());
    s.set_first_round("".into());
    s.set_first_gap("".into());
    s.set_first_ring(1.0);
    RT.with_borrow(|rt| rt.send(Command::LoadSaverPool { generation, size: POOL_SIZE_DEFAULT }));

    let tick_timer = Timer::default();
    let weak = laptop.as_weak();
    tick_timer.start(TimerMode::Repeated, Duration::from_secs(1), move || {
        let Some(l) = weak.upgrade() else { return };
        tick_first(&l);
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

pub(super) fn advance_first(rt: &mut SaverRuntime) -> bool {
    if let Some(p) = rt.pending_pool.take() {
        rt.pool = p;
    }
    let films: Vec<first::Film> = rt
        .pool
        .iter()
        .map(|m| first::Film {
            id: m.id.clone(),
            title: m.title.clone(),
            year: m.extra.year.unwrap_or(0),
        })
        .collect();
    let recent: Vec<String> = rt.seen_first.iter().cloned().collect();
    let Some((li, ri)) = first::pick(&films, rt.first_round_num, &recent) else {
        rt.first_round = None;
        return false;
    };
    let left = rt.pool[li].clone();
    let right = rt.pool[ri].clone();
    remember_cap(&mut rt.seen_first, &left.id, SEEN_CAP);
    remember_cap(&mut rt.seen_first, &right.id, SEEN_CAP);
    rt.first_round_num += 1;
    rt.trivia_posters.retain(|k, _| k == &left.id || k == &right.id);
    rt.first_round = Some(FirstRound { left, right, secs: 0 });
    true
}

fn tick_first(laptop: &LaptopWindow) {
    let changed = RT.with_borrow_mut(|rt| {
        if !rt.active || rt.face != "first" {
            return false;
        }
        if let Some(r) = rt.first_round.as_mut() {
            r.secs += 1;
            if r.secs >= first::ROUND_SECS {
                advance_first(rt);
            }
            true
        } else if !rt.pool.is_empty() {
            advance_first(rt)
        } else {
            false
        }
    });
    if changed {
        render_first(laptop);
    }
}

pub(super) fn render_first(laptop: &LaptopWindow) {
    let s = laptop.global::<Saver>();
    RT.with_borrow(|rt| {
        let Some(r) = &rt.first_round else {
            s.set_first_has_pair(false);
            s.set_first_sub(if rt.pool.is_empty() { "Finding a pair…" } else { "" }.into());
            return;
        };
        let st = first::stage(r.secs);
        let lf = first::Film { id: r.left.id.clone(), title: r.left.title.clone(), year: r.left.extra.year.unwrap_or(0) };
        let rf = first::Film { id: r.right.id.clone(), title: r.right.title.clone(), year: r.right.extra.year.unwrap_or(0) };
        let lp = rt.trivia_posters.get(&r.left.id);
        let rp = rt.trivia_posters.get(&r.right.id);
        s.set_first_has_pair(true);
        s.set_first_revealed(st.revealed);
        s.set_first_ring(st.ring);
        s.set_first_round(format!("Round {}", rt.first_round_num).into());
        if st.revealed {
            s.set_first_heading(first::answer_heading(&lf, &rf).into());
            s.set_first_sub(format!("Next pair in {} s", st.next_in).into());
            s.set_first_gap(first::gap_text(&lf, &rf).into());
        } else {
            s.set_first_heading("Which came out first?".into());
            s.set_first_sub(format!("Answer in {} s · both from your library", st.next_in).into());
            s.set_first_gap("".into());
        }
        s.set_first_left(SaverFirstFilm {
            title: r.left.title.as_str().into(),
            year: if st.revealed { lf.year.to_string() } else { "????".into() }.into(),
            has_poster: lp.is_some(),
            poster: lp.cloned().unwrap_or_default(),
            older: lf.year <= rf.year,
        });
        s.set_first_right(SaverFirstFilm {
            title: r.right.title.as_str().into(),
            year: if st.revealed { rf.year.to_string() } else { "????".into() }.into(),
            has_poster: rp.is_some(),
            poster: rp.cloned().unwrap_or_default(),
            older: rf.year < lf.year,
        });
    });
}
