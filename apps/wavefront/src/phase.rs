//! The other elements of `wave doe` (row 84): a grating, an axicon, a shaper that spreads a Gaussian beam evenly over a disc, and a phase
//! profile from a table. Each is a phase along one line, P(x) in waves, positive where the light is held back least, so a ray leaves with
//! sin(angle) = w0 dP/dx. Taken modulo one wave it is a relief, and its light goes by the same scalar theory as that of the lens.
//!
//! The shaper sends each ring of the beam to the ring of the disc that holds the same share of the light:
//! R(r)^2 = (D / 2)^2 (1 - exp(-2 r^2 / w^2)) / (1 - exp(-2 a^2 / w^2)), a the radius of the element. That is the optics of rays. Diffraction
//! rounds the edge of the disc; it is small when beta = 2 sqrt(2 pi) w (D / 2) / (distance x wavelength) is large (Dickey and Holswade).
//! Under 32 no PASS is given.

use std::f64::consts::PI;

use super::cmd::*;
use super::doe::{index, share};
use super::rays::{degrees, mm};
use super::{fmt, tab, Outcome};

/// Under this beta the disc of a shaper is not even.
const EVEN: f64 = 32.;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Grating,
    Axicon,
    Shaper,
    Table,
}

/// The words of one element that is no lens.
#[derive(Default)]
struct Ask {
    /// In the order of `NAMES`, in mm.
    lengths: [Option<f64>; 7],
    angle: Option<f64>,
    file: Option<String>,
    n0: Option<f64>,
    levels: Option<Option<u32>>,
    order: Option<i32>,
    others: Vec<(f64, f64)>,
    light: Option<Span>,
    step: Option<Span>,
}

const NAMES: [&str; 7] = ["diameter ", "wavelength ", "grating period ", "width ", "beam radius ", "spot diameter ", "distance "];

fn read(all: &[&str]) -> Result<Ask, String> {
    let mut a = Ask::default();
    for cell in all {
        let low = cell.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ");
        let wrong = |why: &str| format!("\"{cell}\": {why}");
        let again = if low.contains(">=") {
            let mut l = span(&low)?;
            match l.name.as_str() {
                "efficiency" if l.unit == "%" && (0. ..=100.).contains(&l.lo) => a.light.replace(l).is_some(),
                "smallest step" => {
                    l.lo = mm(&format!("{} {}", l.lo, l.unit)).ok_or_else(|| wrong("a length with its unit"))? * 1000.;
                    l.unit = "um".into();
                    a.step.replace(l).is_some()
                }
                _ => return Err(wrong("the limits are efficiency >= a percent and smallest step >= a length")),
            }
        } else if let Some(i) = NAMES.iter().position(|n| low.starts_with(n)) {
            let v = mm(&low[NAMES[i].len()..]).filter(|v| *v > 0.).ok_or_else(|| wrong("a length above 0 with its unit"))?;
            a.lengths[i].replace(v).is_some()
        } else if let Some(t) = low.strip_prefix("axicon angle ") {
            let v = degrees(t).filter(|v| *v > 0. && *v < 60.).ok_or_else(|| wrong("the angle by which the light is bent, above 0 and under 60 deg"))?;
            a.angle.replace(v).is_some()
        } else if low.starts_with("phase ") {
            // The name of the file keeps its capitals.
            a.file.replace(cell.trim()["phase ".len()..].trim().to_string()).is_some()
        } else if let Some(t) = low.strip_prefix("index ") {
            a.n0.replace(index(t).ok_or_else(|| wrong("an index above 1 and up to 5"))?).is_some()
        } else if let Some(t) = low.strip_prefix("levels ") {
            let n = if t == "smooth" { None } else { Some(t.parse::<u32>().ok().filter(|n| (2..=256).contains(n)).ok_or_else(|| wrong("levels is 2 to 256, or smooth"))?) };
            a.levels.replace(n).is_some()
        } else if let Some(t) = low.strip_prefix("order ") {
            a.order.replace(t.parse::<i32>().ok().filter(|m| m.abs() <= 20).ok_or_else(|| wrong("the order is a whole number from -20 to 20"))?).is_some()
        } else if let Some((w, n)) = low.strip_prefix("at ").and_then(|t| t.split_once(" index ")) {
            let (Some(w), Some(n)) = (mm(w).filter(|w| *w > 0.), index(n)) else { return Err(wrong("write it as at 450 nm index 1.51")) };
            a.others.push((w, n));
            false
        } else {
            return Err(format!("\"{cell}\" is not read by doe; see: wave doe --help"));
        };
        if again {
            return Err(wrong("given twice"));
        }
    }
    Ok(a)
}

/// The points of a table: x in mm and the phase in waves. The heading says which.
fn table(path: &str) -> Result<(Vec<(f64, f64)>, bool), String> {
    let t = read_text(path).and_then(|x| tab::read(path, &x))?;
    let radial = match t.head.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["r_mm", "phase_rad"] => true,
        ["x_mm", "phase_rad"] => false,
        _ => return Err(format!("{path}: the heading is r_mm,phase_rad (round) or x_mm,phase_rad (along a line)")),
    };
    if t.dropped {
        return Err(format!("{path}: the last line has no line end, so the profile may be cut. Add a line end if the file is whole"));
    }
    let mut out: Vec<(f64, f64)> = vec![];
    for (n, r) in &t.rows {
        let (x, p) = (tab::num(path, *n, "place", &r[0])?, tab::num(path, *n, "phase", &r[1])? / (2. * PI));
        if radial && x < 0. {
            return Err(format!("{path}: line {n}: a radius is not below 0"));
        }
        if let Some(last) = out.last() {
            if !(x > last.0) {
                return Err(format!("{path}: line {n}: the places have to rise"));
            }
            // More than half a wave from row to row can be a wrap, or a step the other way: nobody can tell.
            if (p - last.1).abs() > 0.5 {
                return Err(format!("{path}: line {n}: the phase changes by more than pi from the row before. Write it without its jumps of 2 pi, with rows close enough"));
            }
        }
        out.push((x, p));
    }
    if out.len() < 3 {
        return Err(format!("{path}: a profile has 3 rows or more"));
    }
    Ok((out, radial))
}

/// The phase at a place, on a straight line between the points.
fn at(line: &[(f64, f64)], x: f64) -> f64 {
    let i = line.partition_point(|p| p.0 < x).clamp(1, line.len() - 1);
    let (a, b) = (line[i - 1], line[i]);
    a.1 + (b.1 - a.1) * ((x - a.0) / (b.0 - a.0)).clamp(0., 1.)
}

pub(super) fn work(all: &[&str], to: Option<String>, json: bool) -> Result<Outcome, String> {
    let a = read(all)?;
    let [diameter, w0, period, width, beam, spot, distance] = a.lengths;
    let shaper = beam.is_some() || spot.is_some() || distance.is_some();
    let kinds: Vec<Kind> = [(Kind::Grating, period.is_some()), (Kind::Axicon, a.angle.is_some()), (Kind::Shaper, shaper), (Kind::Table, a.file.is_some())].into_iter().filter(|k| k.1).map(|k| k.0).collect();
    let [kind] = kinds.as_slice() else { return Err("say which element it is, one of: focal length (a lens), grating period, axicon angle, beam radius with spot diameter and distance (a shaper), or phase FILE.csv".into()) };
    let kind = *kind;
    let (Some(w0), Some(n0), Some(levels)) = (w0, a.n0, a.levels) else { return Err("wavelength, index and levels are all needed; nothing is assumed".into()) };
    // What does not belong to this element is refused, and not left out in silence.
    if width.is_some() != (kind == Kind::Grating) || diameter.is_some() != matches!(kind, Kind::Axicon | Kind::Shaper) {
        return Err("a grating has a width, an axicon and a shaper have a diameter, and a phase table has neither: its rows say how far it goes".into());
    }
    let mut notes = vec!["The efficiency is that of a perfect relief in the scalar theory. Reflection, rounded steps and shadows take more light.".to_string()];
    let mut items = vec![];
    let mut beta = None;
    let mut radial = kind != Kind::Grating;
    let (line, title): (Vec<(f64, f64)>, String) = match (kind, period, width, a.angle, diameter, beam, spot, distance, &a.file) {
        (Kind::Grating, Some(p), Some(w), ..) => {
            if !(p > w0) {
                return Err("the period is not above the wavelength, so order 1 does not leave the grating".into());
            }
            (vec![(0., 0.), (w, w / p)], format!("Grating with a period of {} um over {} mm", d3(p * 1000.), fmt(w)))
        }
        (Kind::Axicon, _, _, Some(angle), Some(d), ..) => (vec![(0., 0.), (d / 2., -d / 2. * angle.to_radians().sin() / w0)], format!("Axicon that bends the light by {} deg, diameter {} mm", fmt(angle), fmt(d))),
        (Kind::Shaper, _, _, _, Some(d), Some(w), Some(s), Some(z), _) => {
            const PARTS: u32 = 4000;
            let edge = d / 2.;
            let part = |r: f64| 1. - (-2. * r * r / (w * w)).exp();
            let slope = |r: f64| {
                let away = s / 2. * (part(r) / part(edge)).sqrt() - r;
                away / away.hypot(z) / w0
            };
            let mut line = vec![(0., 0.)];
            let h = edge / f64::from(PARTS);
            let mut sum = 0.;
            for i in 1..=PARTS {
                let r = f64::from(i) * h;
                sum += (slope(r) + slope(r - h)) / 2. * h;
                line.push((r, sum));
            }
            beta = Some(2. * (2. * PI).sqrt() * w * s / 2. / (z * w0));
            items.push(Item::tagged("Beam", "through the element", V::Pass, format!("{} % of the light of the Gaussian beam falls on the element", d3(100. * part(edge)))));
            (line, format!("Shaper from a Gaussian beam of radius {} mm (1/e2) to an even disc of {} mm at {} mm", fmt(w), fmt(s), fmt(z)))
        }
        (Kind::Table, .., Some(path)) => {
            let (line, round) = table(path)?;
            radial = round;
            (line, format!("Phase profile of {path}"))
        }
        _ => return Err("a shaper needs diameter, beam radius, spot diameter and distance; an axicon its diameter; a grating its width".into()),
    };
    let m = f64::from(a.order.unwrap_or(1));
    let depth = w0 / (n0 - 1.);
    let turns: f64 = line.windows(2).map(|p| (p[1].1 - p[0].1).abs()).sum();
    let narrow = line.windows(2).map(|p| (p[1].0 - p[0].0) / (p[1].1 - p[0].1).abs()).fold(f64::INFINITY, f64::min);
    if turns < 1. {
        items.push(Item::nc("zones", "the phase does not turn by one whole wave, so it is not a grating and the orders have no meaning".into()));
    }
    items.push(Item::tagged("Zones", "number", V::Pass, format!("{} waves of phase from one end to the other", d3(turns))));
    if narrow.is_finite() {
        items.push(Item::tagged("Zones", "narrowest", V::Pass, format!("{} um, {} wavelengths", d3(narrow * 1000.), d3(narrow / w0))));
    }
    let top = levels.map_or(depth, |n| depth * f64::from(n - 1) / f64::from(n));
    items.push(Item::tagged("Relief", "height", V::Pass, format!("{} um from the lowest to the highest step ({} um for a whole wave)", d3(top * 1000.), d3(depth * 1000.))));
    match (&a.step, levels.map(|n| narrow * 1000. / f64::from(n))) {
        (None, None) => {}
        (Some(_), None) => items.push(Item::nc("smallest step", "a smooth relief has no steps; its narrowest zone is given above".into())),
        (_, Some(v)) if !v.is_finite() || turns < 1. => items.push(Item::nc("smallest step", "the element has no whole zone".into())),
        (None, Some(v)) => items.push(Item::tagged("Relief", "smallest step", V::Pass, format!("{} um", d3(v)))),
        (Some(l), Some(v)) => items.push(Item::new("smallest step", l.verdict(v, v), format!("{} um against {}", d3(v), l.show()))),
    }
    if let Some(b) = beta {
        let text = format!("beta is {}", d3(b));
        items.push(if b >= EVEN { Item::tagged("Beam", "even disc", V::Pass, format!("{text}: the rays give a good picture of the disc, with soft edges")) } else { Item::nc("even disc", format!("{text}, under {}: diffraction spoils the disc, and this theory of rays does not show it", fmt(EVEN))) });
    }
    let mut every = vec![(w0, n0)];
    every.extend(a.others.iter().copied());
    for (w, n) in &every {
        let deep = w0 * (n - 1.) / (w * (n0 - 1.));
        let v = 100. * share(deep, m, levels);
        let what = format!("efficiency in order {} at {} nm", fmt(m), fmt(w * 1e6));
        let bent = |per_mm: f64| {
            let s = m * w * per_mm;
            if s.abs() < 1. { Some(s.asin().to_degrees()) } else { None }
        };
        let gone = match kind {
            _ if m == 0. => "it goes straight on".to_string(),
            Kind::Grating | Kind::Axicon => match bent(line[1].1 / line[1].0) {
                Some(d) => format!("bent by {} deg{}", d3(d), if kind == Kind::Axicon && d < 0. { ", towards the axis" } else { "" }),
                None => {
                    items.push(Item::nc(&what, "this order does not leave the element: its angle would be over 90 deg".into()));
                    continue;
                }
            },
            Kind::Shaper if *w == w0 && m == 1. => "it makes the disc".to_string(),
            Kind::Shaper => "it does not make the disc: that needs order 1 at the design wavelength".to_string(),
            Kind::Table => format!("its phase is {} times the profile", fmt(m)),
        };
        let Some(l) = &a.light else {
            items.push(Item::tagged("Light", &what, V::Pass, format!("{} %, {gone}", d3(v))));
            continue;
        };
        let text = format!("{} % against {}; {gone}", d3(v), l.show());
        items.push(match l.verdict(v, v) {
            V::Pass if turns < 1. => Item::nc(&what, format!("{text}; the element has no whole zone")),
            V::Pass if narrow < 10. * w => Item::nc(&what, format!("{text}; the narrowest zones are under 10 wavelengths, where the scalar theory reads too high")),
            v => Item::new(&what, v, text),
        });
    }
    if let Some(p) = to {
        let (from, end) = (line[0].0, line[line.len() - 1].0);
        let mut text = format!("{},phase_rad,height_um\n", if radial { "r_mm" } else { "x_mm" });
        for i in 0..=2000 {
            let x = from + (end - from) * f64::from(i) / 2000.;
            let phase = at(&line, x);
            let part = phase - phase.floor();
            // The lowest of n steps begins at phase 0. The sum of rounding may not lift a place onto the next step or over the top.
            let stair = levels.map_or(part, |n| ((part * f64::from(n) + 1e-9).floor()).min(f64::from(n - 1)) / f64::from(n));
            text.push_str(&format!("{x},{},{}\n", 2. * PI * part, stair * depth * 1000.));
        }
        write_new(&p, &text)?;
        let apart = (end - from) / 2000.;
        notes.push(format!("Written to {p}. The narrowest zone is {} um wide and the rows are {} um apart{}.", d3(narrow * 1000.), d3(apart * 1000.), if apart * 4. > narrow { ", too far apart to draw the narrowest zones" } else { "" }));
    }
    Ok(finish(&format!("{title}, for {} nm.", fmt(w0 * 1e6)), &notes, &items, json))
}
