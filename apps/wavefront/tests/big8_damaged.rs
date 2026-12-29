//! Damaged files. Each sheet here is made from a formula, so its true answer is known, and it fails its limit clearly. It is then damaged in many small
//! ways: rows cut off at the end or at the start, rows left out, a gap in the middle, values rounded or with noise, one bad cell. No damaged copy may
//! give a PASS: it may fail, be Not checked or be refused. Copies that say the same in another way must give the same answer as the whole file.
//!
//! The sweeps hold back only what has a test of its own below, and say so where they do.

mod common;
use common::Dir;
use std::f64::consts::{LN_2, PI};
use wavefront::Outcome;

fn go(args: &[&str]) -> Outcome {
    let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    wavefront::run(&args)
}

type Rows = Vec<Vec<f64>>;

/// A made-up file and what is asked of it.
struct Sheet {
    cmd: &'static str,
    head: &'static str,
    /// Cells at the end of each row that are always the same.
    tail: &'static str,
    rows: Rows,
    /// The column with the measured values, and the size of the noise that is usual for it.
    col: usize,
    noise: f64,
    /// The line without its limit, a limit that the whole file fails clearly, and one that it holds clearly.
    line: &'static str,
    fails: &'static str,
    holds: &'static str,
}

impl Sheet {
    fn text(&self, rows: &[Vec<f64>]) -> String {
        written(self.head, rows, |r| format!("{}{}", r.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(","), self.tail))
    }

    fn ask(&self, d: &Dir, text: &str, limit: &str) -> Outcome {
        let file = d.file("sheet.csv", text);
        if self.cmd == "sum" {
            return go(&["sum", &format!("m2 {file}, {}, {limit}", self.line)]);
        }
        go(&[self.cmd, &file, &format!("{}, {limit}", self.line)])
    }

    /// The rows with every measured value put through `f`, which also gets the number of the row.
    fn values(&self, f: impl Fn(usize, f64) -> f64) -> Rows {
        let mut rows = self.rows.clone();
        for (i, r) in rows.iter_mut().enumerate() {
            r[self.col] = f(i, r[self.col]);
        }
        rows
    }

    fn last_rows_gone(&self, gone: usize) -> (String, String) {
        let n = self.rows.len();
        (format!("the last {gone} of {n} rows gone"), self.text(&self.rows[..n - gone]))
    }

    fn damaged(&self) -> Vec<(String, String)> {
        let n = self.rows.len();
        let whole = self.text(&self.rows);
        let mut out = vec![];
        for k in 1..=15 {
            let gone = k.max(n * k / 20);
            if gone < n {
                out.push(self.last_rows_gone(gone));
                out.push((format!("the first {gone} of {n} rows gone"), self.text(&self.rows[gone..])));
            }
        }
        // Most of these end inside a row, so the last number may be cut too. Some end at the end of a row.
        for k in 1..8 {
            out.push((format!("cut after {k} of 8 parts of its letters"), whole[..whole.len() * k / 8].to_string()));
        }
        for step in [2, 3, 5, 10] {
            let kept: Rows = self.rows.iter().step_by(step).cloned().collect();
            out.push((format!("one row of {step} kept"), self.text(&kept)));
        }
        let low = self.rows.iter().map(|r| r[self.col]).fold(f64::INFINITY, f64::min);
        let high = self.rows.iter().map(|r| r[self.col]).fold(f64::NEG_INFINITY, f64::max);
        for steps in [256, 64, 16] {
            let q = (high - low) / f64::from(steps);
            out.push((format!("rounded to {steps} steps"), self.text(&self.values(|_, v| low + ((v - low) / q).round() * q))));
        }
        let noise = noise(n);
        out.push((format!("noise of up to {}", self.noise), self.text(&self.values(|i, v| v + self.noise * noise[i]))));
        for at in [n / 4, n / 2, 3 * n / 4] {
            for (name, bad) in [("ten times the largest", 10. * high), ("minus the largest", -high), ("0", 0.), ("a million", 1e6)] {
                out.push((format!("{name} as the value of row {}", at + 1), self.text(&self.values(|i, v| if i == at { bad } else { v }))));
            }
            for (name, cell) in [("an empty cell", ""), ("NaN", "NaN")] {
                let mut lines: Vec<String> = whole.lines().map(str::to_string).collect();
                let mut cells: Vec<&str> = whole.lines().nth(at + 1).unwrap().split(',').collect();
                cells[self.col] = cell;
                lines[at + 1] = cells.join(",");
                out.push((format!("{name} in row {}", at + 1), lines.join("\n") + "\n"));
            }
        }
        for share in [20, 10, 5, 3] {
            let gone = (n / share).max(1);
            let from = (n - gone) / 2;
            out.push((format!("{gone} rows gone after row {from}"), self.text(&[&self.rows[..from], &self.rows[from + gone..]].concat())));
        }
        out.push(("a decimal comma in every number".into(), whole.replace('.', ",")));
        out
    }

    /// The whole file fails and holds as it should. The copies that give a PASS at the limit that the whole file fails, each with its answer.
    fn wrong(&self, copies: &[(String, String)]) -> Vec<String> {
        let d = Dir::new(&format!("big8-{}-{}", self.cmd, copies.len()));
        self.answers(&d, "the whole file", &self.text(&self.rows));
        let mut wrong = vec![];
        for (name, text) in copies {
            let r = self.ask(&d, text, self.fails);
            let pass = r.stdout.lines().find(|l| l.starts_with("PASS "));
            if r.code == 0 || pass.is_some() {
                wrong.push(format!("wave {}, {name}, exit code {}: {}", self.cmd, r.code, pass.unwrap_or("no line with PASS")));
            }
        }
        wrong
    }

    fn never_passes(&self, copies: &[(String, String)]) {
        let wrong = self.wrong(copies);
        assert!(wrong.is_empty(), "the whole file fails {}, and {} of {} damaged copies give a PASS:\n{}", self.fails, wrong.len(), copies.len(), wrong.join("\n"));
    }

    fn answers(&self, d: &Dir, name: &str, text: &str) {
        for (limit, code) in [(self.fails, 3), (self.holds, 0)] {
            let r = self.ask(d, text, limit);
            assert_eq!(r.code, code, "wave {}, {name}, {limit}: {}{}", self.cmd, r.stdout, r.stderr);
        }
    }
}

fn written(head: &str, rows: &[Vec<f64>], row: impl Fn(&[f64]) -> String) -> String {
    let mut t = format!("{head}\n");
    for r in rows {
        t.push_str(&row(r));
        t.push('\n');
    }
    t
}

/// Numbers from -1 to 1, the same at every run.
fn noise(n: usize) -> Vec<f64> {
    let mut state = 7_u64;
    let mut out = vec![];
    for _ in 0..n {
        state = (state * 1_103_515_245 + 12_345) % (1 << 31);
        out.push(state as f64 / f64::from(1_u32 << 31) * 2. - 1.);
    }
    out
}

/// The points of a square grid inside a circle of `n` steps, in steps. The first number of each pair changes slowest.
fn disc(n: i32) -> Vec<(f64, f64)> {
    let mut out = vec![];
    for i in -n..=n {
        for j in -n..=n {
            if i * i + j * j <= n * n {
                out.push((f64::from(i), f64::from(j)));
            }
        }
    }
    out
}

// ------- the sheets

fn pupil(w: impl Fn(f64) -> f64) -> Sheet {
    let rows = disc(10).iter().map(|(x, y)| vec![x / 10., y / 10., w(x / 10.)]).collect();
    Sheet { cmd: "zernike", head: "x,y,w_nm", tail: "", rows, col: 2, noise: 2., line: "order 4, noll", fails: "z6 <= 9 nm", holds: "z6 <= 20 nm" }
}

/// 317 points, x slowest. The wavefront is 100 nm where x is over a = 0.65, and 0 elsewhere. Noll z6 is the mean of w root 6 (x^2 - y^2) over the circle:
/// root 6 x 100 x 2 / (3 pi) x a (1 - a^2)^1.5 = 14.8 nm. The grid gives 15.3 with a doubt of 1.7.
fn step_in_the_pupil() -> Sheet {
    pupil(|x| if x > 0.65 { 100. } else { 0. })
}

/// 1257 points out to 10 mm, y slowest. Flat out to y = 8 mm, then turned up to 100 nm at the top of the rim. What the best plane and bowl take off is small, so
/// the irregularity is near 100 nm.
fn turned_edge() -> Sheet {
    let rows = disc(20).iter().map(|(y, x)| vec![x / 2., y / 2., 100. * ((y / 20. - 0.8).max(0.) / 0.2).powi(2)]).collect();
    Sheet { cmd: "figure", head: "x_mm,y_mm,height_nm", tail: "", rows, col: 2, noise: 1., line: "wavelength 632.8 nm, out to 10 mm", fails: "irregularity <= 20 nm", holds: "irregularity <= 120 nm" }
}

/// 317 points out to 20 mm, y slowest, stress in x alone. 1 MPa in 10 mm of a glass with 2.77 1/TPa is 27.7 nm. `s` gets x and y as shares of the radius.
fn stressed(s: impl Fn(f64, f64) -> f64) -> Sheet {
    let rows = disc(10).iter().map(|(y, x)| vec![x * 2., y * 2., s(x / 10., y / 10.)]).collect();
    let line = "stress optic 2.77 1/TPa, wavelength 632.8 nm, thickness 10 mm, out to 20 mm";
    Sheet { cmd: "stress", head: "x_mm,y_mm,sx_mpa,sy_mpa,txy_mpa", tail: ",0,0", rows, col: 2, noise: 0.02, line, fails: "retardance <= 20 nm", holds: "retardance <= 30 nm" }
}

/// 13 planes of a beam with M squared 1.7 and a waist of 200 um at 100 mm: d^2 = d0^2 + (4 M2 lambda / (pi d0))^2 (z - z0)^2.
fn beam() -> Sheet {
    let spread = 4. * 1.7 * 1.064e-3 / (PI * 0.2);
    let places = [40., 52., 64., 76., 88., 94., 100., 106., 112., 124., 136., 148., 160.];
    let rows = places.iter().map(|z: &f64| vec![*z, 1000. * 0.2_f64.hypot(spread * (z - 100.))]).collect();
    Sheet { cmd: "sum", head: "position (mm), d4sigma diameter (um)", tail: "", rows, col: 1, noise: 2., line: "wavelength 1064 nm", fails: "m2 <= 1.5", holds: "m2 <= 1.9" }
}

/// 450 to 650 nm every 5 nm: 0.2 %, and 1.2 % from 510 to 590 nm, with the middle, 0.7 %, at both ends. The average is 0.2 + 1 x 80 / 200 = 0.6 %.
fn coating() -> Sheet {
    let high = |w: f64| if (w - 550.).abs() < 40. { 1.2 } else if (w - 550.).abs() == 40. { 0.7 } else { 0.2 };
    let rows = (0..=40).map(|i| 450. + 5. * f64::from(i)).map(|w| vec![w, high(w)]).collect();
    let line = "band 450 .. 650 nm, angle 0 deg, pol s";
    Sheet { cmd: "coating", head: "wavelength_nm,reflectance_%,angle_deg,polarisation", tail: ",0,s", rows, col: 1, noise: 0.02, line, fails: "reflectance average <= 0.5 %", holds: "reflectance average <= 0.7 %" }
}

/// A Gaussian line, 1 nm wide at half its height, every 0.05 nm.
fn spectral_line() -> Sheet {
    let rows = (-60..=60).map(|i| 0.05 * f64::from(i)).map(|w| vec![500. + w, 1000. * (-4. * LN_2 * (w - 0.01).powi(2)).exp()]).collect();
    Sheet { cmd: "linewidth", head: "wavelength_nm,intensity", tail: "", rows, col: 1, noise: 2., line: "background none", fails: "fwhm <= 0.7 nm", holds: "fwhm <= 1.2 nm" }
}

/// A brightness that falls by a straight line from 500 to nothing in 8 mm on both sides: 8 mm wide at half its height. Every 0.25 mm.
fn eyebox() -> Sheet {
    let rows = (-28..=28).map(|i| 0.25 * f64::from(i)).map(|x| vec![x, 500. * (1. - (x - 0.1).abs() / 8.)]).collect();
    Sheet { cmd: "eyebox", head: "x_mm,luminance_nit", tail: "", rows, col: 1, noise: 3., line: "reference peak, level 50 %", fails: "width >= 10 mm", holds: "width >= 7 mm" }
}

// ------- wave zernike

#[test]
fn a_damaged_pupil_never_passes_a_term() {
    let s = step_in_the_pupil();
    s.never_passes(&s.damaged());
}

/// The rows at one side of the rim are gone, and with them all that makes the term large. What is left says nothing of that side, so the answer is Not checked.
#[test]
fn a_pupil_without_one_side_of_its_rim_never_passes_a_term() {
    // All 38 points with x over 0.6 are gone, and 0 nm is left.
    let s = step_in_the_pupil();
    s.never_passes(&[s.last_rows_gone(38)]);
    // Flat up to x = 0.6, then rising by the square to 200 nm at x = 1. Summed over the circle in small steps, z6 is 11.2 nm.
    let s = pupil(|x| 200. * ((x - 0.6).max(0.) / 0.4).powi(2));
    // Without the points of x = 0.9 and 1 (10 of 317), without x = 0.8 too, without x = 0.7 too.
    s.never_passes(&[s.last_rows_gone(10), s.last_rows_gone(23), s.last_rows_gone(38)]);
}

// ------- wave figure

#[test]
fn a_damaged_figure_map_never_passes_its_irregularity() {
    let s = turned_edge();
    s.never_passes(&s.damaged());
}

/// Whole rows at the top are gone: y = 10 mm, then 9.5, 9, 8.5 and 8 mm too. The map no longer reaches the rim there, where the edge turns up.
#[test]
fn a_figure_map_that_ends_below_the_top_of_the_rim_never_passes() {
    let s = turned_edge();
    let ends: Vec<(String, String)> = [1, 14, 31, 52, 77].iter().map(|n| s.last_rows_gone(*n)).collect();
    s.never_passes(&ends);
}

/// The same edge as a map of a flat freeform surface. What is over a plane is 99 nm high, and 6 nm without the rows from 9 mm up.
#[test]
fn a_freeform_map_that_ends_below_the_top_of_the_rim_never_passes() {
    let d = Dir::new("big8-freeform");
    let flat = d.file("flat.csv", "term,value\nradius,inf\n");
    let rows = turned_edge().rows;
    let ask = |rows: &[Vec<f64>], limit: &str| {
        let map = d.file("map.csv", &written("x_mm,y_mm,sag_um", rows, |r| format!("{},{},{}", r[0], r[1], r[2] / 1000.)));
        go(&["freeform", &flat, &map, &format!("align piston tilt, out to 10 mm, {limit}")])
    };
    for (limit, code) in [("pv <= 0.02 um", 3), ("pv <= 0.12 um", 0)] {
        let r = ask(&rows, limit);
        assert_eq!(r.code, code, "the whole map, {limit}: {}{}", r.stdout, r.stderr);
    }
    let r = ask(&rows[..rows.len() - 31], "pv <= 0.02 um");
    assert!(r.code == 5 && !r.stdout.contains("PASS") && r.stdout.contains("a part of the rim is not known"), "{}{}", r.stdout, r.stderr);
}

/// A flat map, whole, along even diameters with a reading every third of a mm. With 10 diameters the rim halfway between two lines is 1.57 mm from the nearest
/// reading and not known, and the help says so. With 12 it is 1.22 mm. A square map out to 8.5 mm on each side leaves four strips of the rim, all alike, so what
/// is even on the rim is not let through for that.
#[test]
fn a_map_along_few_diameters_or_short_on_four_sides_does_not_know_its_rim() {
    let d = Dir::new("big8-diameters");
    let flat = d.file("flat.csv", "term,value\nradius,inf\n");
    let ask = |points: &[(f64, f64)]| {
        let rows: Rows = points.iter().map(|p| vec![p.0, p.1, 0.]).collect();
        let map = d.file("map.csv", &written("x_mm,y_mm,sag_um", &rows, |r| format!("{},{},{}", r[0], r[1], r[2])));
        go(&["freeform", &flat, &map, "align piston tilt, out to 10 mm, pv <= 0.02 um"])
    };
    let lines = |diameters: i32| {
        let mut points: Vec<(f64, f64)> = vec![(0., 0.)];
        for arm in 0..2 * diameters {
            let a = PI * f64::from(arm) / f64::from(diameters);
            points.extend((1..=30).map(|k| (f64::from(k) / 3. * a.cos(), f64::from(k) / 3. * a.sin())));
        }
        points
    };
    let whole = ask(&lines(12));
    assert_eq!(whole.code, 0, "{}{}", whole.stdout, whole.stderr);
    let square: Vec<(f64, f64)> = disc(20).iter().filter(|p| p.0.abs() <= 17. && p.1.abs() <= 17.).map(|p| (p.0 / 2., p.1 / 2.)).collect();
    for points in [lines(10), square] {
        let r = ask(&points);
        assert!(r.code == 5 && r.stdout.contains("a part of the rim is not known"), "{} points: {}{}", points.len(), r.stdout, r.stderr);
    }
    for cmd in ["freeform", "figure"] {
        assert!(go(&[cmd, "--help"]).stdout.contains("along even diameters can be Not checked"), "{cmd}");
    }
}

// ------- wave stress

/// The stress is largest in the middle and falls to 1/e in half the radius.
#[test]
fn a_damaged_stress_map_never_passes_its_retardance() {
    let s = stressed(|x, y| (-(x * x + y * y) / 0.25).exp());
    s.never_passes(&s.damaged());
}

/// The stress rises from 0 at 0.6 of the radius to 1 MPa at the top of the rim, as under a mount. The rows from 18, 16 and 14 mm up are gone, out to 20 mm is asked,
/// and the help says that the map has to cover the circle.
#[test]
fn a_stress_map_that_ends_below_the_top_of_the_rim_never_passes() {
    let s = stressed(|_, y| ((y - 0.6) / 0.4).max(0.));
    s.never_passes(&[s.last_rows_gone(10), s.last_rows_gone(23), s.last_rows_gone(38)]);
}

// ------- wave sum m2

#[test]
fn damaged_beam_widths_never_pass_m_squared() {
    let s = beam();
    s.never_passes(&s.damaged());
    // One width near the waist at 0.6 or 0.5 of what it should be gives an M squared of 1.1 to 1.3, and the planes lie 13 to 19 % off the curve.
    let d = Dir::new("big8-m2-off");
    for at in [4, 6, 8] {
        for part in [0.6, 0.5] {
            let r = s.ask(&d, &s.text(&s.values(|i, v| if i == at { part * v } else { v })), s.fails);
            assert!(r.code == 5 && !r.stdout.contains("PASS") && r.stdout.contains("more than 10 %"), "{part} of the width at {} mm: {}{}", s.rows[at][0], r.stdout, r.stderr);
        }
    }
}

// ------- wave coating

#[test]
fn a_damaged_reflectance_curve_never_passes_its_average() {
    let s = coating();
    // One row of ten has its own test below. The largest reflectance is not asked: for the samples that are left a PASS of the largest is true.
    let mut copies: Vec<(String, String)> = s.damaged().into_iter().filter(|c| c.0 != "one row of 10 kept").collect();
    // The hump is gone, once with its middle left. Straight lines over the gaps give 0.2 and 0.425 %.
    for (name, middle) in [("the hump gone", false), ("the hump gone but for its middle", true)] {
        let kept: Rows = s.rows.iter().filter(|r| (r[0] - 550.).abs() > 40. || (middle && r[0] == 550.)).cloned().collect();
        copies.push((name.into(), s.text(&kept)));
    }
    s.never_passes(&copies);
}

/// Samples at 450, 500, 550, 600 and 650 nm: 0.2, 0.2, 1.2, 0.2, 0.2 %. Straight lines give 0.45 %. The true average is 0.6 %. A curve that only
/// rises or only falls between two samples can have any average from 0.2 to 0.7 % here, and one that turns between them more or less than that.
#[test]
fn an_average_from_five_samples_that_miss_the_sides_of_a_hump_never_passes() {
    let s = coating();
    let kept: Rows = s.rows.iter().step_by(10).cloned().collect();
    assert_eq!(kept.len(), 5);
    s.never_passes(&[("one row of 10 kept".into(), s.text(&kept))]);
}

// ------- wave linewidth and wave eyebox

#[test]
fn a_damaged_line_or_eyebox_never_passes_its_width() {
    let s = spectral_line();
    s.never_passes(&s.damaged());
    let s = eyebox();
    s.never_passes(&s.damaged());
}

// ------- one odd number among good ones

/// One number that is off by less than a factor of two, as a slip of a key or a hot pixel makes it, turns a clear FAIL into a PASS.
#[test]
fn one_odd_number_never_makes_a_pass() {
    // One width near the waist is 0.7 of what it should be: 140 um for 200. The other twelve still say 1.7.
    let s = beam();
    let widths: Vec<(String, String)> = (4..9).map(|at| (format!("0.7 of the width at {} mm", s.rows[at][0]), s.text(&s.values(|i, v| if i == at { 0.7 * v } else { v })))).collect();
    // One sample of the line is 1.8 of what it should be, and half of the height is then taken from it. Its neighbors are 1 nm wide.
    let l = spectral_line();
    let samples: Vec<(String, String)> = (57..64).map(|at| (format!("1.8 of the sample at {} nm", l.rows[at][0]), l.text(&l.values(|i, v| if i == at { 1.8 * v } else { v })))).collect();
    let mut wrong = s.wrong(&widths);
    wrong.extend(l.wrong(&samples));
    assert!(wrong.is_empty(), "the whole files fail, and these copies with one odd number give a PASS:\n{}", wrong.join("\n"));
}

// ------- copies that say the same

#[test]
fn harmless_copies_give_the_answer_of_the_whole_file() {
    let d = Dir::new("big8-harmless");
    let (pupil, figure, stress, beam, coating, line, eyebox) = (step_in_the_pupil(), turned_edge(), stressed(|x, y| (-(x * x + y * y) / 0.25).exp()), beam(), coating(), spectral_line(), eyebox());
    for s in [&pupil, &figure, &stress, &beam, &coating, &line, &eyebox] {
        let whole = s.text(&s.rows);
        let turned: Rows = s.rows.iter().rev().cloned().collect();
        let copies = [
            ("line ends of Windows", whole.replace('\n', "\r\n")),
            ("a byte order mark", format!("\u{feff}{whole}")),
            ("both", format!("\u{feff}{}", whole.replace('\n', "\r\n"))),
            ("an empty line at the end", format!("{whole}\n")),
            ("the rows from last to first", s.text(&turned)),
        ];
        for (name, text) in &copies {
            s.answers(&d, name, text);
        }
    }
    // Another unit with the numbers changed to match, and the columns in another order where the command reads them by name.
    // Figure and stress take one unit and one order, and zernike and m2 one order.
    pupil.answers(&d, "um", &written("x,y,w_um", &pupil.rows, |r| format!("{},{},{}", r[0], r[1], r[2] / 1000.)));
    beam.answers(&d, "cm and mm", &written("position (cm), d4sigma diameter (mm)", &beam.rows, |r| format!("{},{}", r[0] / 10., r[1] / 1000.)));
    beam.answers(&d, "a radius", &written("position (mm), d4sigma radius (um)", &beam.rows, |r| format!("{},{}", r[0], r[1] / 2.)));
    coating.answers(&d, "um and a fraction, in another order", &written("polarisation,reflectance_fraction,angle_deg,wavelength_um", &coating.rows, |r| format!("s,{},0,{}", r[1] / 100., r[0] / 1000.)));
    line.answers(&d, "pm, in another order", &written("intensity,wavelength_pm", &line.rows, |r| format!("{},{}", r[1], r[0] * 1000.)));
    line.answers(&d, "um", &written("wavelength_um,intensity", &line.rows, |r| format!("{},{}", r[0] / 1000., r[1])));
    eyebox.answers(&d, "another order", &written("luminance_cdm2,x_mm", &eyebox.rows, |r| format!("{},{}", r[1], r[0])));
}
