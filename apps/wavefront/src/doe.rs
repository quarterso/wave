//! `wave doe focal length 100 mm, diameter 10 mm, wavelength 550 nm, index 1.5, levels 8, efficiency >= 90 %` (row 84): a diffractive lens:
//! its phase profile, its zones and steps, and the light in an order.
//!
//! The phase that sends a parallel beam to a point at f is phi(r) = -(2 pi / w0) (sqrt(r^2 + f^2) - f). Taken modulo 2 pi it is a relief of the
//! height w0 / (n0 - 1), and zone j ends at r_j = sqrt(2 j w0 f + (j w0)^2). A relief of N equal steps with the depth a = w0 (n - 1) / (w (n0 - 1)) in
//! waves sends into order m the share [sinc(m / N) sin(pi (a - m)) / (N sin(pi (a - m) / N))]^2; a smooth one sinc(a - m)^2.
//! This is the scalar theory of thin gratings. It is only good where a zone is many wavelengths wide: under 10 wavelengths no PASS is given.

use std::f64::consts::PI;

use super::cmd::*;
use super::rays::mm;
use super::{fmt, number_and_unit, Outcome};

pub const HELP: &str = "\
wave doe: a diffractive element: phase profile, zones, steps and efficiency

usage:
  wave doe focal length 100 mm, diameter 10 mm, wavelength 550 nm, index 1.5, levels 8 [, efficiency >= 90 %] [, smallest step >= 2 um]
           [, at 450 nm index 1.51] [, order 1] [--to profile.csv] [--json]
  wave doe grating period 50 um, width 10 mm, wavelength 550 nm, index 1.5, levels 8 [...]          the same limits and options as for the lens
  wave doe axicon angle 1 deg, diameter 10 mm, wavelength 550 nm, index 1.5, levels 8 [...]         bends all light towards the axis by that angle
  wave doe beam radius 2 mm, spot diameter 6 mm, distance 300 mm, diameter 8 mm, wavelength ... [...]   spreads a parallel Gaussian beam (radius
                                                                                                    at 1/e2 of its middle) evenly over a disc
  wave doe phase PROFILE.csv, wavelength 550 nm, index 1.5, levels 8 [...]                          any profile: r_mm,phase_rad or x_mm,phase_rad,
                                                                                                    without jumps of 2 pi; more phase, more relief

  focal length      above 0, for a parallel beam at the design wavelength; index is that of the plate at that wavelength, in air
  levels 8          steps in each zone (2 to 256), or levels smooth
  at 450 nm index 1.51   the efficiency and the focus at another wavelength too, with the index there
  order 1           the order whose light is given (1 when not typed); 0 is the light that goes straight through
  efficiency >= 90 %     the share of the light that comes through the relief, in that order, at every wavelength typed
  smallest step >= 2 um  the narrowest step, at the edge: what the maker has to be able to write
--to writes r_mm (x_mm along a line),phase_rad,height_um in 2001 rows: the phase between 0 and 2 pi, and the height of the relief with its steps.
The efficiency is that of the scalar theory for a perfect relief. Reflection at the surfaces, rounded steps and shadows are not in it. Where the
outer zone is narrower than 10 wavelengths, an efficiency that holds is Not checked.

exit codes: 0 all held (or no limits), 2 a line that cannot be read, 3 a limit failed, 5 not checked
";

fn sinc(x: f64) -> f64 {
    if x.abs() < 1e-12 {
        1.
    } else {
        (PI * x).sin() / (PI * x)
    }
}

/// The share of the light in order m behind a relief that is `a` waves deep.
pub(super) fn share(a: f64, m: f64, levels: Option<u32>) -> f64 {
    let Some(n) = levels.map(f64::from) else { return sinc(a - m).powi(2) };
    let bottom = n * (PI * (a - m) / n).sin();
    // Where the sum of the steps is in phase the ratio is 1 in size.
    let steps = if bottom.abs() < 1e-9 { 1. } else { (PI * (a - m)).sin() / bottom };
    (sinc(m / n) * steps).powi(2)
}

pub fn run(args: &[String]) -> Outcome {
    answered(HELP, args, work)
}

pub(super) fn index(s: &str) -> Option<f64> {
    s.trim().parse::<f64>().ok().filter(|n| *n > 1. && *n <= 5.)
}

fn work(args: &[String]) -> Result<Outcome, String> {
    let (to, words) = take_to(args, ".csv")?;
    let cli = parse("doe", &words, 0)?;
    // Without a focal length it is a different element.
    let all: Vec<&str> = cli.lines.iter().flat_map(|l| cells(l)).collect();
    if !all.is_empty() && !all.iter().any(|c| c.to_lowercase().starts_with("focal length")) {
        return super::phase::work(&all, to, cli.json);
    }
    let mut lengths: [Option<f64>; 3] = [None; 3];
    let names = ["focal length ", "diameter ", "wavelength "];
    let (mut n0, mut order): (Option<f64>, Option<i32>) = (None, None);
    let mut levels: Option<Option<u32>> = None;
    let mut others: Vec<(f64, f64)> = vec![];
    let (mut light, mut step): (Option<Span>, Option<Span>) = (None, None);
    for cell in cli.lines.iter().flat_map(|l| cells(l)) {
        let low = cell.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ");
        let twice = || Err(format!("\"{cell}\": given twice"));
        if low.contains(">=") {
            let mut l = span(&low)?;
            match l.name.as_str() {
                "efficiency" if l.unit == "%" && (0. ..=100.).contains(&l.lo) => {
                    if light.replace(l).is_some() {
                        return twice();
                    }
                }
                "smallest step" => {
                    l.lo = mm(&format!("{} {}", l.lo, l.unit)).ok_or_else(|| format!("\"{cell}\": a length with its unit"))? * 1000.;
                    l.unit = "um".into();
                    if step.replace(l).is_some() {
                        return twice();
                    }
                }
                _ => return Err(format!("\"{cell}\": the limits are efficiency >= a percent and smallest step >= a length")),
            }
        } else if let Some(i) = names.iter().position(|n| low.starts_with(n)) {
            let v = mm(&low[names[i].len()..]).filter(|v| *v > 0.).ok_or_else(|| format!("\"{cell}\": a length above 0 with its unit"))?;
            if lengths[i].replace(v).is_some() {
                return twice();
            }
        } else if let Some(t) = low.strip_prefix("index ") {
            let n = index(t).ok_or_else(|| format!("\"{cell}\": an index above 1 and up to 5"))?;
            if n0.replace(n).is_some() {
                return twice();
            }
        } else if let Some(t) = low.strip_prefix("levels ") {
            let n = if t == "smooth" { None } else { Some(t.parse::<u32>().ok().filter(|n| (2..=256).contains(n)).ok_or_else(|| format!("\"{cell}\": levels is 2 to 256, or smooth"))?) };
            if levels.replace(n).is_some() {
                return twice();
            }
        } else if let Some(t) = low.strip_prefix("order ") {
            let m = t.parse::<i32>().ok().filter(|m| m.abs() <= 20).ok_or_else(|| format!("\"{cell}\": the order is a whole number from -20 to 20"))?;
            if order.replace(m).is_some() {
                return twice();
            }
        } else if let Some((w, n)) = low.strip_prefix("at ").and_then(|t| t.split_once(" index ")) {
            let (Some(w), Some(n)) = (mm(w).filter(|w| *w > 0.), index(n)) else { return Err(format!("\"{cell}\": write it as at 450 nm index 1.51")) };
            others.push((w, n));
        } else {
            return Err(format!("\"{cell}\" is not read by doe; see: wave doe --help"));
        }
    }
    let ([Some(f), Some(diameter), Some(w0)], Some(n0), Some(levels)) = (lengths, n0, levels) else {
        return Err("focal length, diameter, wavelength, index and levels are all needed; nothing is assumed".into());
    };
    let m = f64::from(order.unwrap_or(1));
    let r = diameter / 2.;
    // The path at the edge, in waves; written so that a long focal length loses no digits.
    let waves = r * r / (r.hypot(f) + f) / w0;
    let last = waves.floor();
    let ring = |j: f64| (2. * j * w0 * f + (j * w0).powi(2)).sqrt();
    let depth = w0 / (n0 - 1.);
    // The local period at the edge is where the phase turns by 2 pi: w0 / sin of the angle.
    let period = w0 * r.hypot(f) / r;
    let mut items = vec![];
    if waves < 1. {
        items.push(Item::nc("zones", "the lens is weaker than one whole zone, so it is not a grating and the orders have no meaning".into()));
    }
    items.push(Item::tagged("Zones", "number", V::Pass, format!("{} whole zones out to {} mm; the first ends at {} mm", last, fmt(r), fmt(ring(1.)))));
    items.push(Item::tagged("Zones", "period at the edge", V::Pass, format!("{} um, {} wavelengths", d3(period * 1000.), d3(period / w0))));
    // Steps are equal parts of the phase, so the outermost part is the narrowest: the period over the number of steps.
    let narrow = levels.map(|n| {
        let n = f64::from(n);
        let whole = (waves * n).floor() / n;
        // The last whole step that lies inside the lens.
        (ring(whole) - ring(whole - 1. / n)) * 1000.
    });
    let top = levels.map_or(depth, |n| depth * f64::from(n - 1) / f64::from(n));
    items.push(Item::tagged("Relief", "height", V::Pass, format!("{} um from the lowest to the highest step ({} um for a whole wave)", d3(top * 1000.), d3(depth * 1000.))));
    match (&step, narrow) {
        (None, None) => {}
        (Some(_), None) => items.push(Item::nc("smallest step", "a smooth relief has no steps; its narrowest zone is given above".into())),
        (_, Some(_)) if waves * f64::from(levels.unwrap_or(1)) < 1. => items.push(Item::nc("smallest step", "the lens has no whole step".into())),
        (None, Some(v)) => items.push(Item::tagged("Relief", "smallest step", V::Pass, format!("{} um", d3(v)))),
        (Some(l), Some(v)) => items.push(Item::new("smallest step", l.verdict(v, v), format!("{} um against {}", d3(v), l.show()))),
    }
    let mut every = vec![(w0, n0)];
    every.extend(others);
    for (w, n) in &every {
        let a = w0 * (n - 1.) / (w * (n0 - 1.));
        let v = 100. * share(a, m, levels);
        let what = format!("efficiency in order {} at {} nm", fmt(m), fmt(w * 1e6));
        // Paraxial: the zones stay, so the power of an order grows with m w.
        let focus = if m == 0. { "it goes straight on".to_string() } else if *w == w0 && m == 1. { format!("focus at {} mm", fmt(f)) } else { format!("focus near {} mm (paraxial)", d3(f * w0 / (m * w))) };
        let Some(l) = &light else {
            items.push(Item::tagged("Light", &what, V::Pass, format!("{} %, {focus}", d3(v))));
            continue;
        };
        let text = format!("{} % against {}; {focus}", d3(v), l.show());
        items.push(match l.verdict(v, v) {
            V::Pass if waves < 1. => Item::nc(&what, format!("{text}; the lens has no whole zone")),
            V::Pass if period < 10. * w => Item::nc(&what, format!("{text}; the outer zones are narrower than 10 wavelengths, where the scalar theory reads too high")),
            v => Item::new(&what, v, text),
        });
    }
    let mut notes = vec!["The efficiency is that of a perfect relief in the scalar theory. Reflection, rounded steps and shadows take more light.".to_string()];
    if let Some(p) = to {
        let mut text = String::from("r_mm,phase_rad,height_um\n");
        for i in 0..=2000 {
            let x = r * f64::from(i) / 2000.;
            let path = x * x / (x.hypot(f) + f) / w0;
            // The phase falls towards the edge; modulo one wave it starts at a full one.
            let part = 1. - (path - path.floor());
            let stair = match levels {
                None => part,
                // 1 is the top of the first step, which is n - 1 steps high.
                Some(n) => ((part * f64::from(n)).ceil() - 1.).max(0.) / f64::from(n),
            };
            text.push_str(&format!("{x},{},{}\n", 2. * PI * part, stair * depth * 1000.));
        }
        write_new(&p, &text)?;
        notes.push(format!("Written to {p}. The narrowest zone is {} um wide and the rows are {} um apart{}.", d3(period * 1000.), d3(r / 2.), if r / 2. > period * 250. { ", too far apart to draw the outer zones" } else { "" }));
    }
    Ok(finish(&format!("Diffractive lens of focal length {} mm and diameter {} mm for {} nm.", fmt(f), fmt(diameter), fmt(w0 * 1e6)), &notes, &items, cli.json))
}
