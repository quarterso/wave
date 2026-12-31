//! Optimization of an opened lens file, and writing the changed lens back as a .zmx file, for `wave zmx`. The targets, ranges,
//! keep lines and the search are those of `wave optimize`.

use super::cmd::*;
use super::design::{answer, descend, keep, kept, merit, put, residuals, target, values, vary, Keep, Knob, Part, Target, Vary};
use super::rays::*;
use super::fmt;

pub(super) struct Done {
    pub lens: Sys,
    pub items: Vec<Item>,
}

/// Changes what may change until the targets are met as well as the search can. Cells are "vary ...", "target ..." and "keep ...".
pub(super) fn optimize(sys: &Sys, s: &Setup, cells: &[String]) -> Result<Done, String> {
    let (mut targets, mut varies, mut keeps): (Vec<Target>, Vec<Vary>, Vec<Keep>) = (vec![], vec![], vec![]);
    for cell in cells {
        let low = cell.to_lowercase();
        let (word, tail) = low.split_once(' ').unwrap_or((low.as_str(), ""));
        match word {
            "target" => {
                let t = target(cell, tail.trim())?;
                if targets.iter().any(|x| x.what == t.what) {
                    return Err(format!("\"{cell}\": this target is given twice"));
                }
                targets.push(t);
            }
            "vary" => {
                let v = vary(sys, cell, tail)?;
                if varies.iter().any(|x| x.knob == v.knob) {
                    return Err(format!("\"{cell}\": this one is given twice"));
                }
                varies.push(v);
            }
            _ => {
                let k = keep(sys, cell)?;
                if matches!(k.part, Part::Edge(_)) {
                    return Err(format!("\"{cell}\": keep edge needs semi-diameters that stop rays; save the lens table and use wave optimize"));
                }
                keeps.push(k);
            }
        }
    }
    if targets.is_empty() || varies.is_empty() {
        return Err("to change the lens, give what to aim at and what may change: target focal length 50 mm within 0.1 mm, vary radius 1 30 .. 90 mm".into());
    }
    let mut x = vec![];
    for v in &varies {
        let now = match v.knob {
            Knob::Radius(i) => sys.surfs[i].c,
            Knob::Thickness(i) => sys.surfs[i].t,
            Knob::Conic(i) => sys.surfs[i].k,
        };
        x.push(((now - v.lo) / (v.hi - v.lo)).clamp(0., 1.));
    }
    let obeys = |l: &Sys| keeps.iter().all(|k| kept(l, s, k).is_ok_and(|v| k.op.holds(v, k.lim)));
    let mut push = 100.;
    let lens = loop {
        let f = |x: &[f64]| residuals(&put(sys, &varies, x), s, &targets, &keeps, push);
        let Some((y, _)) = descend(&f, x.clone()) else { return Err("rays are lost, or the lens has no image, before anything is changed".into()) };
        let lens = put(sys, &varies, &y);
        if push > 1e8 || obeys(&lens) {
            break lens;
        }
        x = y;
        push *= 10.;
    };
    let old = values(sys, s, &targets, FINE).map_or("no number".to_string(), |v| fmt(merit(&targets, &v)));
    let (new, mut items) = answer(&lens, s, &targets, None)?;
    items.push(Item::tagged("Merit", "optimization", V::Pass, format!("{old} before, {} after. One search from the lens of the file; there may be a better lens", fmt(new))));
    for k in &keeps {
        items.push(match kept(&lens, s, k) {
            Ok(v) => Item::new(&k.text, if k.op.holds(v, k.lim) { V::Pass } else { V::Fail }, format!("{} against {} {}", fmt(v), k.op.sign(), fmt(k.lim))),
            Err(e) => Item::nc(&k.text, e),
        });
    }
    for v in &varies {
        let (what, was, is) = match v.knob {
            Knob::Radius(i) => (format!("radius {}", sys.surfs[i].name), 1. / sys.surfs[i].c, 1. / lens.surfs[i].c),
            Knob::Thickness(i) => (format!("thickness {}", sys.surfs[i].name), sys.surfs[i].t, lens.surfs[i].t),
            Knob::Conic(i) => (format!("conic {}", sys.surfs[i].name), sys.surfs[i].k, lens.surfs[i].k),
        };
        items.push(Item::tagged("Changed", &what, V::Pass, format!("{} to {}", if was.is_finite() { fmt(was) } else { "inf".into() }, fmt(is))));
    }
    Ok(Done { lens, items })
}

/// The text of the lens file with the radii, thicknesses and conics of `after` where they differ from `before`. All other words stay.
pub(super) fn rewrite(text: &str, before: &Sys, after: &Sys, unit: f64) -> String {
    let mut out = String::new();
    let mut at: Option<usize> = None;
    let mut conic_written = true;
    let count = before.surfs.len().min(after.surfs.len());
    for line in text.lines() {
        let mut words = line.split_whitespace();
        let key = words.next().unwrap_or("");
        let inside = line.starts_with([' ', '\t']);
        if !inside {
            // A surface whose conic changed and had no CONI line gets one.
            if let Some(i) = at.filter(|_| !conic_written) {
                out.push_str(&format!("  CONI {}\n", after.surfs[i].k));
            }
            at = None;
            conic_written = true;
            if key == "SURF" {
                at = words.next().and_then(|n| n.parse::<usize>().ok()).filter(|n| *n >= 1 && *n <= count).map(|n| n - 1);
                conic_written = at.is_none_or(|i| before.surfs[i].k == after.surfs[i].k);
            }
        }
        let new = at.filter(|_| inside).and_then(|i| {
            let (a, b) = (&before.surfs[i], &after.surfs[i]);
            match key {
                "CURV" if a.c != b.c => Some(b.c * unit),
                "DISZ" if a.t != b.t => Some(b.t / unit),
                "CONI" if a.k != b.k => Some(b.k),
                _ => None,
            }
        });
        match new {
            Some(v) => {
                if key == "CONI" {
                    conic_written = true;
                }
                let rest: Vec<&str> = words.skip(1).collect();
                out.push_str(&format!("  {key} {v} {}\n", rest.join(" ")));
            }
            None => {
                out.push_str(line);
                out.push('\n');
            }
        }
    }
    out
}
