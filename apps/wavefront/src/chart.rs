//! `wave edge PICTURE, find 15 squares, ...`: finds the dark squares of a chart with slanted edges and marks the middle of their four sides.
//!
//! The picture is made smaller. A pixel is dark when it is more than 8 % under the mean of the light around it, so a corner that is darker than the middle
//! is no hindrance. The light around it is taken over a third, a sixth and a twelfth of the shorter side, for squares of any size. A connected dark part
//! counts as a square when its four corners span the area that it has: a disc or a letter does not. Its corners are where x + y and x - y are least and most.
//!
//! What was found is no proof that nothing was missed. So limits are held only when the number of squares was typed and is the number that was found. When one is
//! missing, the places of the grid of rows and columns that have no square are named: see `Chart::places`.

use super::picture::Picture;

/// The longer side of the smaller picture.
const LONG: usize = 1200;
/// The shortest side of a square, in pixels of the picture.
const SHORT: f64 = 40.;
const SIDES: [&str; 4] = ["top", "right", "bottom", "left"];

pub struct Side {
    /// "r1c2 left": the row, the column and the side.
    pub name: String,
    pub area: [usize; 4],
    /// Why it cannot be read.
    pub no: Option<String>,
}

#[derive(Default)]
pub struct Chart {
    pub squares: usize,
    pub sides: Vec<Side>,
    /// The places of the grid that have no square: the row, the column, and about where that is in the picture.
    empty: Vec<(usize, usize, f64, f64)>,
    pub notes: Vec<String>,
}

/// The most empty places that are named.
const NAMED: usize = 6;

impl Chart {
    /// Where a square may be missing, in words. A chart can leave places out by its design, and one whose rows stand between each other has many of them, so with
    /// more than one empty place for three squares nothing is named.
    pub fn places(&self) -> String {
        if self.empty.is_empty() || 3 * self.empty.len() > self.squares {
            return "Wave cannot tell where one is missing".into();
        }
        let ten = |v: f64| (v / 10.).round() * 10.;
        let mut all: Vec<String> = self.empty.iter().take(NAMED).map(|(row, column, x, y)| format!("row {row}, column {column} (about x {:.0}, y {:.0})", ten(*x), ten(*y))).collect();
        if self.empty.len() > NAMED {
            all.push(format!("{} more places", self.empty.len() - NAMED));
        }
        format!("no square was found at {}", all.join(" and "))
    }
}

struct Square {
    middle: (f64, f64),
    size: f64,
    /// Degrees from upright.
    lean: f64,
    sides: Vec<([usize; 4], bool)>,
}

/// The smaller picture, with what is dark in it.
struct Small {
    w: usize,
    h: usize,
    step: usize,
    dark: Vec<bool>,
}

fn dist(a: (f64, f64), b: (f64, f64)) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

/// What is more than 8 % darker than the mean of the square of `2 half + 1` pixels around it. `sums` holds for each place the sum of all above and left of it.
fn darker(w: usize, h: usize, v: &[f64], sums: &[f64], half: usize) -> Vec<bool> {
    let at = |x: usize, y: usize| sums[y * (w + 1) + x];
    let mut out = Vec::with_capacity(w * h);
    for y in 0..h {
        let (y0, y1) = (y.saturating_sub(half), (y + half + 1).min(h));
        for x in 0..w {
            let (x0, x1) = (x.saturating_sub(half), (x + half + 1).min(w));
            let mean = (at(x1, y1) - at(x1, y0) - at(x0, y1) + at(x0, y0)) / ((x1 - x0) * (y1 - y0)) as f64;
            out.push(v[y * w + x] < 0.92 * mean);
        }
    }
    out
}

/// The connected dark parts that do not touch the border: how many pixels each has, and its corners from the upper left one with the clock.
fn parts(s: &Small) -> Vec<(usize, [(f64, f64); 4])> {
    let (w, h) = (s.w, s.h);
    let mut seen = vec![false; w * h];
    let mut out = vec![];
    for start in 0..w * h {
        if !s.dark[start] || seen[start] {
            continue;
        }
        seen[start] = true;
        let (mut open, mut n, mut border) = (vec![start], 0_usize, false);
        let mut ends = [(f64::INFINITY, (0., 0.)); 4];
        while let Some(i) = open.pop() {
            let (x, y) = (i % w, i / w);
            n += 1;
            border |= x == 0 || y == 0 || x == w - 1 || y == h - 1;
            let (u, v) = (x as f64, y as f64);
            for (end, how_far) in ends.iter_mut().zip([u + v, v - u, -u - v, u - v]) {
                if how_far < end.0 {
                    *end = (how_far, (u + 0.5, v + 0.5));
                }
            }
            let next = [(x > 0).then(|| i - 1), (x + 1 < w).then_some(i + 1), (y > 0).then(|| i - w), (y + 1 < h).then_some(i + w)];
            for j in next.into_iter().flatten() {
                if s.dark[j] && !seen[j] {
                    seen[j] = true;
                    open.push(j);
                }
            }
        }
        if !border && n >= 64 {
            out.push((n, ends.map(|e| e.1)));
        }
    }
    out
}

/// The square that has these corners, in pixels of the whole picture. None when it is none.
fn square(s: &Small, p: &Picture, n: usize, c: [(f64, f64); 4]) -> Option<Square> {
    let long: [f64; 4] = std::array::from_fn(|k| dist(c[k], c[(k + 1) % 4]));
    let (least, most) = (long.iter().copied().fold(f64::INFINITY, f64::min), long.iter().copied().fold(0., f64::max));
    if least < 8. || least * s.step as f64 <= SHORT || most > 4. * least || (0..2).any(|k| !(0.6..1.67).contains(&(long[k] / long[k + 2]))) {
        return None;
    }
    let area = (0..4).map(|k| c[k].0 * c[(k + 1) % 4].1 - c[(k + 1) % 4].0 * c[k].1).sum::<f64>().abs() / 2.;
    // The corners are middles of pixels, so half a pixel is missing on every side.
    let full = area + long.iter().sum::<f64>() / 2. + 1.;
    if !(0.9..1.12).contains(&(n as f64 / full)) {
        return None;
    }
    let step = s.step as f64;
    let c = c.map(|(x, y)| (x * step, y * step));
    let long = long.map(|l| l * step);
    let middle = (c.iter().map(|p| p.0).sum::<f64>() / 4., c.iter().map(|p| p.1).sum::<f64>() / 4.);
    let lean = (0..4)
        .map(|k| {
            let (x, y) = (c[(k + 1) % 4].0 - c[k].0, c[(k + 1) % 4].1 - c[k].1);
            // With the clock: to the right, down, to the left, up.
            [y.atan2(x), (-x).atan2(y), (-y).atan2(-x), x.atan2(-y)][k]
        })
        .sum::<f64>()
        / 4.;
    let sides = (0..4).map(|k| side(s, p, middle, c[k], c[(k + 1) % 4], long[k], long[(k + 1) % 4].min(long[(k + 3) % 4]))).collect();
    Some(Square { middle, size: area.sqrt() * step, lean: lean.to_degrees(), sides })
}

/// The area around the middle of the side from a to b, 0.6 of it long. `deep`: how far the square reaches behind it. It is made narrower until nothing
/// else that is dark lies in it, and false says that it cannot be read.
fn side(s: &Small, p: &Picture, middle: (f64, f64), a: (f64, f64), b: (f64, f64), long: f64, deep: f64) -> ([usize; 4], bool) {
    let (x, y) = ((a.0 + b.0) / 2., (a.1 + b.1) / 2.);
    let upright = (b.1 - a.1).abs() > (b.0 - a.0).abs();
    // Out of the square, one pixel long.
    let (u, v) = ((b.1 - a.1) / long, (a.0 - b.0) / long);
    let out = if (x - middle.0) * u + (y - middle.1) * v < 0. { -1. } else { 1. };
    let step = s.step as f64;
    let along = (0.3 * long).min(150.);
    let mut across = (0.35 * deep).min(120.);
    loop {
        let (hx, hy) = if upright { (across, along) } else { (along, across) };
        let inside = x - hx >= 0. && y - hy >= 0. && x + hx <= p.w as f64 && y + hy <= p.h as f64;
        let to = |v: f64, end: usize| ((v / step) as usize + 1).min(end);
        let free = || {
            (((y - hy) / step) as usize..to(y + hy, s.h)).all(|j| {
                (((x - hx) / step) as usize..to(x + hx, s.w)).all(|i| {
                    let off = out * (((i as f64 + 0.5) * step - x) * u + ((j as f64 + 0.5) * step - y) * v);
                    off <= 3. * step + 3. || !s.dark[j * s.w + i]
                })
            })
        };
        let good = inside && free();
        if good || across < 11.2 {
            let (x0, y0) = ((x - hx).max(0.) as usize, (y - hy).max(0.) as usize);
            return ([x0, y0, ((2. * hx) as usize).min(p.w - x0), ((2. * hy) as usize).min(p.h - y0)], good);
        }
        across *= 0.9;
    }
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.total_cmp(b));
    v[v.len() / 2]
}

pub fn find(p: &Picture, channel: usize) -> Chart {
    let step = p.w.max(p.h).div_ceil(LONG).max(1);
    let (w, h, v) = p.small(step, channel);
    let mut sums = vec![0_f64; (w + 1) * (h + 1)];
    for y in 0..h {
        let mut row = 0.;
        for x in 0..w {
            row += v[y * w + x];
            sums[(y + 1) * (w + 1) + x + 1] = sums[y * (w + 1) + x + 1] + row;
        }
    }
    let mut got: Vec<Square> = vec![];
    for share in [6, 12, 24] {
        let s = Small { w, h, step, dark: darker(w, h, &v, &sums, (w.min(h) / share).max(4)) };
        for (n, corners) in parts(&s) {
            if let Some(q) = square(&s, p, n, corners) {
                // The same one was found with the wider look already.
                if got.iter().all(|o| dist(o.middle, q.middle) > 0.5 * o.size) {
                    got.push(q);
                }
            }
        }
    }
    let mut c = Chart::default();
    if got.is_empty() {
        return c;
    }
    let all = got.len();
    let size = median(got.iter().map(|q| q.size).collect());
    got.retain(|q| (size / 3. ..size * 3.).contains(&q.size));
    let alike = got.len();
    // Each side is read on its own and says when it leans too little. This leaves out what stands upright, such as a frame around some words.
    got.retain(|q| (1.5..16.).contains(&q.lean.abs()));
    if all > alike {
        c.notes.push(format!("{} dark parts were left out, because they are over three times larger or smaller than the others.", all - alike));
    }
    if alike > got.len() {
        c.notes.push(format!("{} squares were left out, because they do not lean 2 to 15 deg.", alike - got.len()));
    }
    // A new row begins where the next square is lower by half a square.
    got.sort_by(|a, b| a.middle.1.total_cmp(&b.middle.1));
    let mut rows: Vec<Vec<Square>> = vec![];
    let mut last = f64::NEG_INFINITY;
    for q in got {
        let y = q.middle.1;
        if y - last > 0.5 * size {
            rows.push(vec![]);
        }
        last = y;
        if let Some(r) = rows.last_mut() {
            r.push(q);
        }
    }
    // And a new column where the next square is further to the right by half a square.
    let mut across: Vec<f64> = rows.iter().flatten().map(|q| q.middle.0).collect();
    across.sort_by(|a, b| a.total_cmp(b));
    let mut columns: Vec<Vec<f64>> = vec![];
    let mut last = f64::NEG_INFINITY;
    for x in across {
        if x - last > 0.5 * size {
            columns.push(vec![]);
        }
        last = x;
        if let Some(c) = columns.last_mut() {
            c.push(x);
        }
    }
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    for (i, row) in rows.iter().enumerate() {
        let down: Vec<f64> = row.iter().map(|q| q.middle.1).collect();
        for (j, column) in columns.iter().enumerate() {
            if !row.iter().any(|q| column.contains(&q.middle.0)) {
                c.empty.push((i + 1, j + 1, mean(column), mean(&down)));
            }
        }
    }
    for (i, row) in rows.iter_mut().enumerate() {
        row.sort_by(|a, b| a.middle.0.total_cmp(&b.middle.0));
        for (j, q) in row.iter().enumerate() {
            c.squares += 1;
            for (name, (area, good)) in SIDES.iter().zip(&q.sides) {
                let no = (!good).then(|| "something else that is dark, or the end of the picture, is too near to this side".to_string());
                c.sides.push(Side { name: format!("r{}c{} {name}", i + 1, j + 1), area: *area, no });
            }
        }
    }
    c
}
