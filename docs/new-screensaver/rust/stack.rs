//! "Stack": a falling-block game that plays itself. Pure logic, no UI.
//! One piece = one movie; one block per half hour of runtime (3 to 5 blocks).

pub const W: i32 = 12;
pub const H: i32 = 19;

/// Blocks for a runtime: one per 30 minutes, rounded, clamped to 3..=5.
pub fn blocks_for(runtime_secs: u32) -> usize {
    ((runtime_secs as f32 / 1800.0).round() as usize).clamp(3, 5)
}

type Cells = Vec<(i32, i32)>;

fn shapes(blocks: usize) -> &'static [&'static [(i32, i32)]] {
    match blocks {
        3 => &[&[(0, 0), (1, 0), (2, 0)], &[(0, 0), (0, 1), (1, 1)]],
        4 => &[
            &[(0, 0), (1, 0), (2, 0), (3, 0)],
            &[(0, 0), (1, 0), (0, 1), (1, 1)],
            &[(0, 0), (0, 1), (1, 1), (2, 1)],
            &[(2, 0), (0, 1), (1, 1), (2, 1)],
            &[(1, 0), (0, 1), (1, 1), (2, 1)],
            &[(1, 0), (2, 0), (0, 1), (1, 1)],
            &[(0, 0), (1, 0), (1, 1), (2, 1)],
        ],
        _ => &[
            &[(0, 0), (1, 0), (0, 1), (1, 1), (0, 2)],
            &[(0, 0), (1, 0), (0, 1), (1, 1), (1, 2)],
            &[(0, 0), (0, 1), (1, 1), (2, 1), (3, 1)],
            &[(3, 0), (0, 1), (1, 1), (2, 1), (3, 1)],
        ],
    }
}

/// One settled or falling block: which movie, and which part of its poster.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Block {
    pub movie: usize,
    /// Position inside the piece's bounding box, and the box size (in blocks).
    pub i: i32,
    pub j: i32,
    pub bw: i32,
    pub bh: i32,
}

#[derive(Debug, Clone)]
pub struct Piece {
    pub movie: usize,
    pub x: i32,
    pub y: i32,
    target_x: i32,
    bw: i32,
    bh: i32,
    cells: Cells,
}

#[derive(Debug, Clone)]
struct Queued {
    movie: usize,
    cells: Cells,
}

pub struct Game {
    grid: Vec<Vec<Option<Block>>>,
    /// Blocks per movie, by pool index.
    sizes: Vec<usize>,
    next: Queued,
    pub piece: Option<Piece>,
    /// Full rows being flashed; removed by the next `step`.
    pub full: Vec<usize>,
    pub rows_cleared: u32,
    rng: u64,
}

impl Game {
    /// `sizes[i]` = `blocks_for(movie i)`. Needs at least one movie.
    pub fn new(sizes: Vec<usize>, seed: u64) -> Option<Self> {
        if sizes.is_empty() {
            return None;
        }
        let mut g = Self {
            grid: empty(),
            sizes,
            next: Queued { movie: 0, cells: vec![] },
            piece: None,
            full: vec![],
            rows_cleared: 0,
            rng: seed % 2_147_483_646 + 1,
        };
        g.next = g.draw(None);
        g.spawn();
        Some(g)
    }

    pub fn next_movie(&self) -> usize {
        self.next.movie
    }

    /// Every visible block, settled and falling, as (x, y, block).
    pub fn blocks(&self) -> Vec<(i32, i32, Block)> {
        let mut out = vec![];
        for (y, row) in self.grid.iter().enumerate() {
            for (x, b) in row.iter().enumerate() {
                if let Some(b) = b {
                    out.push((x as i32, y as i32, *b));
                }
            }
        }
        if let Some(p) = &self.piece {
            for &(i, j) in p.cells.iter().filter(|c| p.y + c.1 >= 0) {
                out.push((p.x + i, p.y + j, Block { movie: p.movie, i, j, bw: p.bw, bh: p.bh }));
            }
        }
        out
    }

    /// Advance one step: fall one row, settle, flash, or clear.
    pub fn step(&mut self) {
        if !self.full.is_empty() {
            let full = std::mem::take(&mut self.full);
            self.rows_cleared += full.len() as u32;
            let mut i = 0;
            self.grid.retain(|_| {
                i += 1;
                !full.contains(&(i - 1))
            });
            while self.grid.len() < H as usize {
                self.grid.insert(0, vec![None; W as usize]);
            }
            self.spawn();
            return;
        }
        let Some(mut p) = self.piece.take() else { return self.spawn() };
        let nx = p.x + (p.target_x - p.x).signum();
        if nx != p.x && !self.hits(&p.cells, nx, p.y) {
            p.x = nx;
        }
        if !self.hits(&p.cells, p.x, p.y + 1) {
            p.y += 1;
            self.piece = Some(p);
            return;
        }
        if p.y < 0 {
            // Reached the top: start a fresh well.
            self.grid = empty();
            return self.spawn();
        }
        for &(i, j) in &p.cells {
            self.grid[(p.y + j) as usize][(p.x + i) as usize] =
                Some(Block { movie: p.movie, i, j, bw: p.bw, bh: p.bh });
        }
        self.full = (0..H as usize).filter(|&y| self.grid[y].iter().all(Option::is_some)).collect();
        if self.full.is_empty() {
            self.spawn();
        }
    }

    fn rand(&mut self, n: usize) -> usize {
        self.rng = self.rng * 48_271 % 2_147_483_647;
        (self.rng as usize) % n
    }

    fn draw(&mut self, not: Option<usize>) -> Queued {
        let n = self.sizes.len();
        let mut movie = self.rand(n);
        if Some(movie) == not {
            movie = (movie + 1) % n;
        }
        let set = shapes(self.sizes[movie]);
        let cells = set[self.rand(set.len())].to_vec();
        Queued { movie, cells }
    }

    fn hits(&self, cells: &[(i32, i32)], x: i32, y: i32) -> bool {
        cells.iter().any(|&(i, j)| {
            let (cx, cy) = (x + i, y + j);
            !(0..W).contains(&cx) || cy >= H || (cy >= 0 && self.grid[cy as usize][cx as usize].is_some())
        })
    }

    /// Pick the best landing spot for the queued piece and drop it in.
    fn spawn(&mut self) {
        let not = Some(self.next.movie);
        let new_next = self.draw(not);
        let q = std::mem::replace(&mut self.next, new_next);
        let mut best: Option<(f32, Cells, i32)> = None;
        for cells in rotations(&q.cells) {
            let bw = cells.iter().map(|c| c.0).max().unwrap_or(0) + 1;
            for x in 0..=(W - bw) {
                let mut y = -4;
                while !self.hits(&cells, x, y + 1) {
                    y += 1;
                }
                let s = self.score(&cells, x, y);
                if best.as_ref().is_none_or(|b| s > b.0) {
                    best = Some((s, cells.clone(), x));
                }
            }
        }
        let Some((_, cells, target_x)) = best else { return };
        let bw = cells.iter().map(|c| c.0).max().unwrap_or(0) + 1;
        let bh = cells.iter().map(|c| c.1).max().unwrap_or(0) + 1;
        self.piece = Some(Piece { movie: q.movie, x: (W - bw) / 2, y: -bh, target_x, bw, bh, cells });
    }

    /// Build tall, then clear: small clears only count once the stack is high,
    /// so the well looks full and rows go two or three at a time.
    fn score(&self, cells: &[(i32, i32)], x: i32, y: i32) -> f32 {
        let mut occ: Vec<Vec<bool>> = self.grid.iter().map(|r| r.iter().map(Option::is_some).collect()).collect();
        for &(i, j) in cells {
            if y + j < 0 {
                return -1e6; // would end above the top
            }
            occ[(y + j) as usize][(x + i) as usize] = true;
        }
        occ.retain(|r| !r.iter().all(|&b| b));
        let lines = H as f32 - occ.len() as f32;
        let (mut holes, mut total, mut bumps, mut prev) = (0, 0, 0, None::<i32>);
        for cx in 0..W as usize {
            let top = occ.iter().position(|r| r[cx]).unwrap_or(occ.len());
            let h = (occ.len() - top) as i32;
            total += h;
            holes += occ[top..].iter().filter(|r| !r[cx]).count();
            if let Some(p) = prev {
                bumps += (p - h).abs();
            }
            prev = Some(h);
        }
        let tall = total as f32 / W as f32 > 8.0;
        let gain = match lines as i32 {
            0 => 0.0,
            _ if tall => lines * 4.0,
            3.. => lines * 3.0,
            _ => -5.0 * lines,
        };
        gain - total as f32 * if tall { 0.5 } else { 0.1 } - holes as f32 * 4.0 - bumps as f32 * 0.35
    }
}

fn empty() -> Vec<Vec<Option<Block>>> {
    vec![vec![None; W as usize]; H as usize]
}

fn rotations(shape: &[(i32, i32)]) -> Vec<Cells> {
    let mut out: Vec<Cells> = vec![];
    let mut c = shape.to_vec();
    for _ in 0..4 {
        let (mx, my) = (c.iter().map(|p| p.0).min().unwrap_or(0), c.iter().map(|p| p.1).min().unwrap_or(0));
        let mut n: Cells = c.iter().map(|p| (p.0 - mx, p.1 - my)).collect();
        n.sort_by_key(|p| (p.1, p.0));
        if !out.contains(&n) {
            out.push(n);
        }
        c = c.iter().map(|p| (-p.1, p.0)).collect();
    }
    out
}

/// Source rectangle (x, y, w, h in poster pixels) for one block, so the piece's
/// bounding box shows the poster like `object-fit: cover`.
pub fn poster_clip(b: Block, poster_w: u32, poster_h: u32) -> (i32, i32, i32, i32) {
    let (pw, ph) = (poster_w as f32, poster_h as f32);
    let side = (pw / b.bw as f32).min(ph / b.bh as f32);
    let ox = (pw - side * b.bw as f32) / 2.0;
    let oy = (ph - side * b.bh as f32) * 0.35; // faces sit above the middle
    ((ox + side * b.i as f32) as i32, (oy + side * b.j as f32) as i32, side as i32, side as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pool() -> Vec<usize> {
        [112, 96, 84, 128, 91, 157, 118, 89, 101, 143, 95, 107].iter().map(|m| blocks_for(m * 60)).collect()
    }

    #[test]
    fn blocks_follow_runtime() {
        assert_eq!(blocks_for(89 * 60), 3);
        assert_eq!(blocks_for(112 * 60), 4);
        assert_eq!(blocks_for(157 * 60), 5);
        assert_eq!(blocks_for(20 * 60), 3); // shorts
        assert_eq!(blocks_for(240 * 60), 5); // epics
    }

    #[test]
    fn shapes_have_the_right_size() {
        for n in 3..=5 {
            assert!(shapes(n).iter().all(|s| s.len() == n));
        }
    }

    #[test]
    fn plays_for_hours_and_keeps_the_well_busy() {
        for seed in [1, 7, 42, 99, 2026] {
            let mut g = Game::new(pool(), seed).unwrap();
            let (mut resets, mut sum, mut multi) = (0, 0usize, 0);
            let steps = 40_000; // about 4.5 h at 400 ms
            for _ in 0..steps {
                let before = g.grid.iter().flatten().flatten().count();
                g.step();
                let after = g.grid.iter().flatten().flatten().count();
                resets += usize::from(before > 60 && after == 0);
                multi += usize::from(g.full.len() >= 2);
                sum += after;
                // Never overlaps or leaves the well.
                assert!(g.blocks().iter().all(|(x, y, _)| (0..W).contains(x) && (0..H).contains(y)));
            }
            let avg = sum / steps;
            println!("seed {seed}: rows {} resets {resets} multi {multi} avg {avg}", g.rows_cleared);
            assert!(g.rows_cleared > 300, "seed {seed}");
            assert!(avg > 50, "well too empty: {avg}");
            assert!(resets <= 12, "tops out too often: {resets}");
        }
    }

    #[test]
    fn one_movie_pool_works() {
        let mut g = Game::new(vec![4], 3).unwrap();
        (0..2000).for_each(|_| g.step());
        assert!(Game::new(vec![], 1).is_none());
    }

    #[test]
    fn clip_stays_inside_the_poster() {
        for (bw, bh) in [(1, 4), (4, 1), (2, 2), (3, 2), (2, 3), (4, 2)] {
            for i in 0..bw {
                for j in 0..bh {
                    let (x, y, w, h) = poster_clip(Block { movie: 0, i, j, bw, bh }, 300, 450);
                    assert!(x >= 0 && y >= 0 && x + w <= 300 && y + h <= 450);
                }
            }
        }
    }
}
