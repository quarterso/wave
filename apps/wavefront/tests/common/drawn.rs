//! Drawn edges whose MTF is known by formula. A step that is blurred by a Gaussian of `s` pixels, seen at points, has the MTF
//! exp(-2 pi^2 s^2 f^2), so MTF50 = 0.18739 / s cycles for a pixel (the root of ln 2 / (2 pi^2) is 0.18739).
#![allow(dead_code)]

/// The normal distribution function, by formula 7.1.26 of Abramowitz and Stegun (wrong by less than 2 in 10 million).
fn normal(x: f64) -> f64 {
    let z = x.abs() / 2_f64.sqrt();
    let t = 1. / (1. + 0.327_591_1 * z);
    let p = t * (0.254_829_592 + t * (-0.284_496_736 + t * (1.421_413_741 + t * (-1.453_152_027 + t * 1.061_405_429))));
    let erf = 1. - p * (-z * z).exp();
    if x < 0. { 0.5 * (1. - erf) } else { 0.5 * (1. + erf) }
}

/// A grey picture, 0 to 1, row by row.
pub struct Drawn {
    pub w: usize,
    pub h: usize,
    pub v: Vec<f64>,
}

impl Drawn {
    pub fn grey(w: usize, h: usize) -> Drawn {
        Drawn { w, h, v: vec![0.5; w * h] }
    }

    /// Fills the tile with an edge from upper left to lower right through its middle, 5 deg from upright, dark (0.2) on the left and
    /// bright (0.8) on the right. `shape` says how the step looks at a distance in pixels. The edge is bent by `bow` pixels.
    pub fn shaped(&mut self, tile: [usize; 4], bow: f64, shape: impl Fn(f64) -> f64) {
        self.leaning(tile, 5., bow, shape);
    }

    /// The same at any angle in degrees.
    pub fn leaning(&mut self, [x0, y0, w, h]: [usize; 4], degrees: f64, bow: f64, shape: impl Fn(f64) -> f64) {
        let (sin, cos) = degrees.to_radians().sin_cos();
        let (mx, my) = ((w as f64 - 1.) / 2. + 0.13, (h as f64 - 1.) / 2.);
        for y in 0..h {
            let from = y as f64 - my;
            let at = mx + from * sin / cos + bow * (1. - (from / (h as f64 / 2.)).powi(2));
            for x in 0..w {
                self.v[(y0 + y) * self.w + x0 + x] = 0.2 + 0.6 * shape((x as f64 - at) * cos);
            }
        }
    }

    /// An edge with this MTF50 in cycles for a pixel.
    pub fn edge(&mut self, tile: [usize; 4], mtf50: f64) {
        self.bent(tile, mtf50, 0.);
    }

    pub fn bent(&mut self, tile: [usize; 4], mtf50: f64, bow: f64) {
        let s = 0.187_39 / mtf50;
        self.shaped(tile, bow, |d| normal(d / s));
    }

    /// An edge with this MTF50 at this angle.
    pub fn at_angle(&mut self, tile: [usize; 4], mtf50: f64, degrees: f64) {
        let s = 0.187_39 / mtf50;
        self.leaning(tile, degrees, 0., |d| normal(d / s));
    }

    /// A dark square (0.2) on a brighter ground (0.8), turned with the clock by `degrees`, all four sides with this MTF50. A blur by a Gaussian is the
    /// product of the blurs along the two directions of the square.
    pub fn square(&mut self, (cx, cy): (f64, f64), size: f64, degrees: f64, mtf50: f64) {
        let (sin, cos) = degrees.to_radians().sin_cos();
        let s = 0.187_39 / mtf50;
        let part = |u: f64| normal((u + size / 2.) / s) - normal((u - size / 2.) / s);
        for y in 0..self.h {
            for x in 0..self.w {
                let (u, v) = (x as f64 - cx, y as f64 - cy);
                if u.abs().max(v.abs()) < size {
                    self.v[y * self.w + x] = 0.8 - 0.6 * part(u * cos + v * sin) * part(v * cos - u * sin);
                }
            }
        }
    }

    /// The light falls off: by `across` of itself from the left side to the right side, and by `down` from top to bottom.
    pub fn shade(&mut self, across: f64, down: f64) {
        for y in 0..self.h {
            for x in 0..self.w {
                let (u, v) = (x as f64 / (self.w - 1) as f64 - 0.5, y as f64 / (self.h - 1) as f64 - 0.5);
                self.v[y * self.w + x] *= (1. - across * u) * (1. - down * v);
            }
        }
    }

    /// An edge that was sharpened: its blur of `s` pixels plus 0.8 times what a blur of `wide` pixels takes away.
    pub fn sharpened(&mut self, tile: [usize; 4], s: f64, wide: f64) {
        self.shaped(tile, 0., |d| 1.8 * normal(d / s) - 0.8 * normal(d / wide));
    }

    /// Noise of this standard deviation, the same at every run.
    pub fn noise(&mut self, sd: f64, seed: u64) {
        let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        for v in &mut self.v {
            // Twelve even numbers from 0 to 1 have the standard deviation 1.
            let mut sum = -6.;
            for _ in 0..12 {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                sum += (state >> 11) as f64 / (1_u64 << 53) as f64;
            }
            *v += sd * sum;
        }
    }

    /// A PNG of 16 bit.
    pub fn save(&self, path: &std::path::Path) -> String {
        let bytes: Vec<u8> = self.v.iter().flat_map(|v| ((v.clamp(0., 1.) * 65535.).round() as u16).to_be_bytes()).collect();
        let mut e = png::Encoder::new(std::fs::File::create(path).unwrap(), self.w as u32, self.h as u32);
        e.set_color(png::ColorType::Grayscale);
        e.set_depth(png::BitDepth::Sixteen);
        let mut w = e.write_header().unwrap();
        w.write_image_data(&bytes).unwrap();
        drop(w);
        path.to_string_lossy().into_owned()
    }
}
