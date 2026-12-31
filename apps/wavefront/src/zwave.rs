//! The wavefront of a lens at its exit pupil, and what follows from it: rms and peak to valley error, Strehl ratio and the
//! diffraction MTF. Used by `wave zmx`.
//!
//! The optical path of each ray is taken to a reference sphere about the point where the chief ray of the first wavelength meets
//! the image plane, through the exit pupil. The pupil is sampled on a square grid of the entrance pupil, taken as the grid of the exit
//! pupil. The MTF is the autocorrelation of exp(2 pi i W) over that grid; its cutoff at each field comes from the direction cosines
//! of the rays at the edge of the pupil. Scalar theory, even light over the pupil.

use std::f64::consts::PI;

use super::rays::*;

/// Grid points across the pupil. A wavefront too steep for it is sampled again on `FINE_GRID`.
pub(super) const GRID: usize = 64;
pub(super) const FINE_GRID: usize = 128;
/// The largest step between neighbours, in waves, that a grid can follow.
pub(super) const STEEPEST: f64 = 0.5;

/// The reference sphere: its centre, its radius, and whether the pupil lies before the centre along the light.
#[derive(Clone, Copy, Debug)]
pub(super) struct Sphere {
    pub centre: V3,
    pub radius: f64,
    pub before: bool,
}

/// One ray: its optical path to the reference sphere in mm, and its direction times the index behind the last surface.
#[allow(clippy::too_many_arguments)]
pub(super) fn path(sys: &Sys, s: &Setup, ns: &[f64], zp: f64, field: f64, px: f64, py: f64, sphere: &Sphere) -> Result<(f64, V3), Lost> {
    let (zs, _) = sys.places();
    let (mut p, mut d) = launch(s, field, zp, px * s.beam / 2., py * s.beam / 2.);
    // Parallel light has one phase on a plane across it, so a ray that starts further along it starts later.
    let mut long = if s.object.is_none() { d[0] * p[0] + d[1] * p[1] + d[2] * p[2] } else { 0. };
    let mut n1 = 1.;
    for (i, surf) in sys.surfs.iter().enumerate() {
        if let Some(turn) = &surf.turn {
            (p, d) = turn.enter(zs[i], p, d);
            continue;
        }
        let (t, h, w) = step(surf, zs[i], p, d, n1, if surf.glass == "MIRROR" { None } else { Some(ns[i]) })?;
        long += n1 * t;
        (p, d, n1) = (h, w, ns[i]);
    }
    let q = [p[0] - sphere.centre[0], p[1] - sphere.centre[1], p[2] - sphere.centre[2]];
    let b = q[0] * d[0] + q[1] * d[1] + q[2] * d[2];
    let c = q[0] * q[0] + q[1] * q[1] + q[2] * q[2] - sphere.radius * sphere.radius;
    let disc = b * b - c;
    if disc < 0. {
        return Err(Lost::Missed);
    }
    let t = if sphere.before { -b - disc.sqrt() } else { -b + disc.sqrt() };
    Ok((long + n1 * t, [n1 * d[0], n1 * d[1], n1 * d[2]]))
}

/// The wavefront over the pupil at one field and wavelength: the error in waves at each grid point that the light passes.
#[derive(Clone, Debug)]
pub(super) struct Front {
    pub w: Vec<Option<f64>>,
    /// The direction cosines (times the index) with which each of those rays comes to the image; empty when not traced.
    pub dir: Vec<Option<(f64, f64)>>,
    /// Half the spread of the direction cosines at the image, across the fields' plane (tangential) and out of it (sagittal).
    pub na_t: f64,
    pub na_s: f64,
    pub lambda_mm: f64,
}

/// The place of grid point i in the pupil, -1 to 1, at the middle of its cell.
fn at(i: usize, n: usize) -> f64 {
    (2 * i + 1) as f64 / n as f64 - 1.
}

impl Front {
    pub fn new(w: Vec<Option<f64>>, na_t: f64, na_s: f64, lambda_mm: f64) -> Front {
        Front { w, dir: vec![], na_t, na_s, lambda_mm }
    }

    /// Grid points across the pupil of this wavefront.
    pub fn side(&self) -> usize {
        self.w.len().isqrt()
    }

    /// The area that the pupil covers in direction cosines, seen from the image. With even brightness of the object and no losses,
    /// the light on the image goes with this area.
    pub fn solid(&self) -> f64 {
        let n_side = self.side();
        let mut sum = 0.;
        for i in 0..n_side.saturating_sub(1) {
            for j in 0..n_side - 1 {
                // The two halves of a cell, each from three of its corners, so that the cells at the rim count in part.
                let corner = |a: usize, b: usize| self.dir.get((i + a) * n_side + j + b).copied().flatten();
                for (o, a, b) in [((0, 0), (1, 0), (0, 1)), ((1, 1), (0, 1), (1, 0))] {
                    if let (Some(o), Some(a), Some(b)) = (corner(o.0, o.1), corner(a.0, a.1), corner(b.0, b.1)) {
                        sum += ((a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0)).abs() / 2.;
                    }
                }
            }
        }
        sum
    }

    /// The point spread function on a square of `side` by `side` points `step` mm apart about the chief ray: each point of the pupil
    /// sends a plane wave with its wavefront error (Huygens, far field). 1 is the peak of the same pupil without error.
    pub fn spread(&self, side: usize, step: f64) -> Vec<f64> {
        let rays: Vec<(f64, f64, f64)> = self.w.iter().zip(&self.dir).filter_map(|(w, d)| Some(((*w)?, (*d)?.0, (*d)?.1))).collect();
        let n = rays.len().max(1) as f64;
        let mut out = Vec::with_capacity(side * side);
        let middle = (side as f64 - 1.) / 2.;
        for row in 0..side {
            for col in 0..side {
                let (x, y) = ((col as f64 - middle) * step, (middle - row as f64) * step);
                let (mut re, mut im) = (0_f64, 0_f64);
                for (w, l, m) in &rays {
                    let p = -2. * PI * (w + (l * x + m * y) / self.lambda_mm);
                    re += p.cos() / n;
                    im += p.sin() / n;
                }
                out.push(re * re + im * im);
            }
        }
        out
    }

    /// How far the image is turned against the pupil: the direction across one axis of the image that comes from the other axis of the
    /// pupil, over that from its own. 0 when they stand the same way; tangential and sagittal then mean y and x at both.
    pub fn turned(&self) -> f64 {
        let n_side = self.side();
        let pts: Vec<[f64; 4]> = self.dir.iter().enumerate().filter_map(|(k, d)| d.map(|d| [at(k / n_side, n_side), at(k % n_side, n_side), d.0, d.1])).collect();
        let n = pts.len().max(1) as f64;
        let mean = pts.iter().fold([0_f64; 4], |s, p| std::array::from_fn(|i| s[i] + p[i] / n));
        let both = |i: usize, j: usize| pts.iter().map(|p| (p[i] - mean[i]) * (p[j] - mean[j])).sum::<f64>();
        let (xx, xy, yy) = (both(0, 0), both(0, 1), both(1, 1));
        let slopes = |q: usize| (both(0, q) * yy - both(1, q) * xy, both(1, q) * xx - both(0, q) * xy);
        let ((lx, ly), (mx, my)) = (slopes(2), slopes(3));
        (ly.abs() / lx.abs()).max(mx.abs() / my.abs())
    }

    /// Takes the best plane (piston and tilt) out of the wavefront.
    pub fn level(&mut self) {
        let n_side = self.side();
        let (mut m, mut r) = ([[0_f64; 3]; 3], [0_f64; 3]);
        for i in 0..n_side {
            for j in 0..n_side {
                if let Some(w) = self.w[i * n_side + j] {
                    let v = [1., at(i, n_side), at(j, n_side)];
                    for a in 0..3 {
                        r[a] += v[a] * w;
                        for b in 0..3 {
                            m[a][b] += v[a] * v[b];
                        }
                    }
                }
            }
        }
        let det = |m: &[[f64; 3]; 3]| m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0]) + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);
        let all = det(&m);
        if all.abs() < 1e-12 {
            return;
        }
        let mut k = [0_f64; 3];
        for (c, slot) in k.iter_mut().enumerate() {
            let mut x = m;
            for a in 0..3 {
                x[a][c] = r[a];
            }
            *slot = det(&x) / all;
        }
        for i in 0..n_side {
            for j in 0..n_side {
                if let Some(w) = self.w[i * n_side + j].as_mut() {
                    *w -= k[0] + k[1] * at(i, n_side) + k[2] * at(j, n_side);
                }
            }
        }
    }

    /// Rms and peak to valley in waves, and the Strehl ratio, of the wavefront as it is.
    pub fn quality(&self) -> (f64, f64, f64) {
        let all: Vec<f64> = self.w.iter().flatten().copied().collect();
        let n = all.len().max(1) as f64;
        let mean = all.iter().sum::<f64>() / n;
        let rms = (all.iter().map(|w| (w - mean).powi(2)).sum::<f64>() / n).sqrt();
        let pv = all.iter().copied().fold(f64::MIN, f64::max) - all.iter().copied().fold(f64::MAX, f64::min);
        let (re, im) = all.iter().fold((0_f64, 0_f64), |a, w| (a.0 + (2. * PI * w).cos() / n, a.1 + (2. * PI * w).sin() / n));
        (rms, pv.max(0.), re * re + im * im)
    }

    /// The largest step of the wavefront between neighbours, in waves. Above a half, the grid cannot follow it.
    pub fn steepest(&self) -> f64 {
        let n_side = self.side();
        let mut most = 0_f64;
        for i in 0..n_side {
            for j in 0..n_side {
                let Some(w) = self.w[i * n_side + j] else { continue };
                if i + 1 < n_side {
                    if let Some(v) = self.w[(i + 1) * n_side + j] {
                        most = most.max((v - w).abs());
                    }
                }
                if j + 1 < n_side {
                    if let Some(v) = self.w[i * n_side + j + 1] {
                        most = most.max((v - w).abs());
                    }
                }
            }
        }
        most
    }

    /// The transfer function at a shift of `k` grid points, along y (tangential) or x.
    fn shifted(&self, k: usize, tangential: bool) -> (f64, f64) {
        let n_side = self.side();
        let (mut re, mut im) = (0., 0.);
        let n = self.w.iter().flatten().count().max(1) as f64;
        for i in 0..n_side {
            for j in 0..n_side {
                let (a, b) = if tangential { (i, j + k) } else { (i + k, j) };
                if a >= n_side || b >= n_side {
                    continue;
                }
                if let (Some(v), Some(w)) = (self.w[i * n_side + j], self.w[a * n_side + b]) {
                    let p = 2. * PI * (w - v);
                    re += p.cos() / n;
                    im += p.sin() / n;
                }
            }
        }
        (re, im)
    }

    /// The highest spatial frequency that passes, in lp/mm.
    pub fn cutoff(&self, tangential: bool) -> f64 {
        2. * if tangential { self.na_t } else { self.na_s } / self.lambda_mm
    }

    /// The transfer function at a frequency in lp/mm, between the two nearest shifts.
    pub fn transfer(&self, freq: f64, tangential: bool) -> (f64, f64) {
        let n_side = self.side();
        let shift = freq / self.cutoff(tangential) * n_side as f64;
        if !(shift >= 0. && shift < n_side as f64) {
            return (0., 0.);
        }
        let k = shift.floor() as usize;
        let part = shift - k as f64;
        let (a, b) = (self.shifted(k, tangential), self.shifted(k + 1, tangential));
        (a.0 + part * (b.0 - a.0), a.1 + part * (b.1 - a.1))
    }
}

/// The MTF of several wavelengths together, each with its weight.
pub(super) fn mtf(fronts: &[Front], weights: &[f64], freq: f64, tangential: bool) -> f64 {
    let all: f64 = weights.iter().sum();
    let (re, im) = fronts.iter().zip(weights).fold((0_f64, 0_f64), |a, (f, w)| {
        let t = f.transfer(freq, tangential);
        (a.0 + w * t.0 / all, a.1 + w * t.1 / all)
    });
    f64::hypot(re, im)
}

/// The MTF of a perfect round pupil at `s` = frequency over cutoff.
pub(super) fn perfect(s: f64) -> f64 {
    if s >= 1. {
        0.
    } else {
        2. / PI * (s.acos() - s * (1. - s * s).sqrt())
    }
}

/// The wavefront at one field and wavelength, taken from the chief ray (not yet levelled).
pub(super) fn front(sys: &Sys, s: &Setup, wl: f64, zp: f64, field: f64, sphere: &Sphere, grid: usize) -> Result<Front, String> {
    let ns = sys.indices(wl)?;
    let lambda_mm = wl * 1e-6;
    let lost = |e: Lost| format!("at {} rays {}", field_name(s, field), e.word());
    let chief = path(sys, s, &ns, zp, field, 0., 0., sphere).map_err(lost)?.0;
    let mut w = vec![None; grid * grid];
    let mut dir = vec![None; grid * grid];
    let (mut low, mut high) = ([f64::MAX; 2], [f64::MIN; 2]);
    let mut see = |d: V3| {
        for k in 0..2 {
            low[k] = low[k].min(d[k]);
            high[k] = high[k].max(d[k]);
        }
    };
    for i in 0..grid {
        for j in 0..grid {
            let (px, py) = (at(i, grid), at(j, grid));
            if px * px + py * py > 1. {
                continue;
            }
            match path(sys, s, &ns, zp, field, px, py, sphere) {
                Ok((long, d)) => {
                    w[i * grid + j] = Some((chief - long) / lambda_mm);
                    dir[i * grid + j] = Some((d[0], d[1]));
                    see(d);
                }
                Err(Lost::Blocked) => {}
                Err(e) => return Err(lost(e)),
            }
        }
    }
    for (px, py) in [(1., 0.), (-1., 0.), (0., 1.), (0., -1.)] {
        if let Ok((_, d)) = path(sys, s, &ns, zp, field, px, py, sphere) {
            see(d);
        }
    }
    if w.iter().flatten().count() < 100 {
        return Err(format!("at {} too little of the pupil gets through for a wavefront", field_name(s, field)));
    }
    let (na_s, na_t) = ((high[0] - low[0]) / 2., (high[1] - low[1]) / 2.);
    if !(na_s > 0. && na_t > 0.) {
        return Err(format!("at {} the rays make no cone at the image", field_name(s, field)));
    }
    Ok(Front { dir, ..Front::new(w, na_t, na_s, lambda_mm) })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(f: impl Fn(f64) -> f64) -> Front {
        let mut w = vec![None; GRID * GRID];
        for i in 0..GRID {
            for j in 0..GRID {
                let r2 = at(i, GRID) * at(i, GRID) + at(j, GRID) * at(j, GRID);
                if r2 <= 1. {
                    w[i * GRID + j] = Some(f(r2));
                }
            }
        }
        // A cutoff of 100 lp/mm.
        Front::new(w, 0.025, 0.025, 0.0005)
    }

    #[test]
    fn a_perfect_pupil_has_the_textbook_mtf_and_a_strehl_ratio_of_one() {
        let f = flat(|_| 0.);
        assert!((f.quality().2 - 1.).abs() < 1e-12);
        // At half the cutoff: 2 / pi (acos 0.5 - 0.5 sqrt 0.75) = 0.3910.
        assert!((perfect(0.5) - 0.3910).abs() < 1e-4);
        for freq in [10., 50., 80.] {
            assert!((mtf(std::slice::from_ref(&f), &[1.], freq, true) - perfect(freq / 100.)).abs() < 0.012, "{freq}");
        }
    }

    #[test]
    fn the_spread_of_a_perfect_pupil_peaks_at_one_and_is_dark_at_the_airy_radius() {
        // Direction cosines of a cone of 0.025: the first dark ring lies at 0.61 wavelength / 0.025 = 0.0122 mm.
        let mut f = flat(|_| 0.);
        f.dir = (0..GRID * GRID).map(|k| f.w[k].map(|_| (0.025 * at(k / GRID, GRID), 0.025 * at(k % GRID, GRID)))).collect();
        let p = f.spread(3, 0.0122);
        assert!((p[4] - 1.).abs() < 1e-9 && p[5] < 0.001, "{p:?}");
    }

    #[test]
    fn a_quarter_wave_of_defocus_has_a_strehl_ratio_of_eight_tenths() {
        // (sin(pi / 4) / (pi / 4))^2 = 0.8106, and the rms is a quarter wave over sqrt 12.
        let (rms, _, strehl) = flat(|r2| 0.25 * r2).quality();
        assert!((strehl - 0.8106).abs() < 0.005, "{strehl}");
        assert!((rms - 0.25 / 12_f64.sqrt()).abs() < 0.002, "{rms}");
    }
}
