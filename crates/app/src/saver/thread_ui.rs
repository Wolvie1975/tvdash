//! Common thread on screen. The rules are in `thread`.

use std::collections::HashSet;
use std::time::Duration;

use slint::{ComponentHandle, ModelRc, Timer, TimerMode};
use tvdash_core::Command;

use crate::{LaptopWindow, Saver, SaverThreadFilm};
use super::{
    remember_cap, thread, SaverRuntime, ThreadRound, POOL_REFRESH, POOL_SIZE_THREAD, RT, THREAD_MAX_RETRIES,
    THREAD_SEEN_CAP,
};

pub(super) fn start_thread(laptop: &LaptopWindow, generation: u64) {
    let films_model = RT.with_borrow(|rt| rt.thread_films.clone());
    let s = laptop.global::<Saver>();
    s.set_thread_films(ModelRc::from(films_model));
    s.set_thread_has_round(false);
    s.set_thread_revealed(false);
    s.set_thread_hint("".into());
    s.set_thread_answer("".into());
    s.set_thread_sub("Hanging the gallery…".into());
    RT.with_borrow_mut(|rt| rt.thread_retries = 0);
    RT.with_borrow(|rt| rt.send(Command::LoadSaverPool { generation, size: POOL_SIZE_THREAD }));

    let tick_timer = Timer::default();
    let weak = laptop.as_weak();
    tick_timer.start(TimerMode::Repeated, Duration::from_secs(1), move || {
        let Some(l) = weak.upgrade() else { return };
        tick_thread(&l);
    });
    let pool_timer = Timer::default();
    pool_timer.start(TimerMode::Repeated, POOL_REFRESH, move || {
        RT.with_borrow(|rt| {
            if rt.active && rt.generation == generation {
                rt.send(Command::LoadSaverPool { generation, size: POOL_SIZE_THREAD });
            }
        });
    });
    RT.with_borrow_mut(|rt| rt.timers = vec![tick_timer, pool_timer]);
}

pub(super) fn advance_thread(rt: &mut SaverRuntime) -> bool {
    if let Some(p) = rt.pending_pool.take() {
        rt.pool = p;
    }
    let films: Vec<thread::Film> = rt
        .pool
        .iter()
        .map(|m| thread::Film {
            id: m.id.clone(),
            title: m.title.clone(),
            year: m.extra.year,
            cast: m.extra.cast.clone(),
            directors: m.extra.directors.clone(),
            collections: m.extra.collections.clone(),
        })
        .collect();
    let recent: Vec<String> = rt.seen_thread.iter().cloned().collect();
    let Some(t) = thread::find(&films, &recent) else {
        rt.thread_round = None;
        return false;
    };
    remember_cap(&mut rt.seen_thread, &t.value, THREAD_SEEN_CAP);
    let picked = [rt.pool[t.films[0]].clone(), rt.pool[t.films[1]].clone(), rt.pool[t.films[2]].clone()];
    let keep: HashSet<String> = picked.iter().map(|f| f.id.clone()).collect();
    rt.trivia_posters.retain(|k, _| keep.contains(k));
    let hints = thread::hints(&t);
    let answer = thread::answer(&t);
    rt.thread_round = Some(ThreadRound { films: picked, hints, answer, secs: 0 });
    true
}

fn tick_thread(laptop: &LaptopWindow) {
    let changed = RT.with_borrow_mut(|rt| {
        if !rt.active || rt.face != "thread" {
            return false;
        }
        if let Some(r) = rt.thread_round.as_mut() {
            r.secs += 1;
            if r.secs >= thread::ROUND_SECS {
                advance_thread(rt);
            }
            true
        } else {
            false
        }
    });
    if changed {
        render_thread(laptop);
    }
}

pub(super) fn render_thread(laptop: &LaptopWindow) {
    let s = laptop.global::<Saver>();
    RT.with_borrow(|rt| {
        let Some(r) = &rt.thread_round else {
            s.set_thread_has_round(false);
            s.set_thread_sub(
                if rt.thread_retries >= THREAD_MAX_RETRIES {
                    "The gallery is rehanging…"
                } else {
                    "Hanging the gallery…"
                }
                .into(),
            );
            rt.thread_films.set_vec(Vec::new());
            return;
        };
        let st = thread::stage(r.secs);
        s.set_thread_has_round(true);
        s.set_thread_revealed(st.revealed);
        s.set_thread_hint_no(st.hints as i32);
        let hint_idx = (st.hints.saturating_sub(1) as usize).min(2);
        s.set_thread_hint(r.hints[hint_idx].as_str().into());
        s.set_thread_answer(r.answer.as_str().into());
        s.set_thread_sub(
            if st.revealed {
                format!("Next gallery in {} s", st.next_in)
            } else {
                format!("Answer in {} s", st.next_in)
            }
            .into(),
        );
        let rows: Vec<SaverThreadFilm> = r
            .films
            .iter()
            .map(|f| {
                let p = rt.trivia_posters.get(&f.id);
                SaverThreadFilm {
                    title: f.title.as_str().into(),
                    year: f.extra.year.map(|y| y.to_string()).unwrap_or_default().into(),
                    has_poster: p.is_some(),
                    poster: p.cloned().unwrap_or_default(),
                }
            })
            .collect();
        rt.thread_films.set_vec(rows);
    });
}
