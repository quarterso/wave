//! `wave vergence content 0.5 m .. inf, focal plane 2 m, conflict <= 0.5 D` (row 112): the vergence accommodation conflict of a
//! headset with one focal plane, and where to put that plane.
//!
//! In diopters (1 / metres) the conflict of a point is |1 / its distance - 1 / the focal plane|. The plane with the smallest worst
//! conflict lies at the middle, in diopters, of the nearest and the farthest content. No limit is built in: comfort limits differ, so
//! the person types theirs.

use super::cmd::*;
use super::{fmt, number_and_unit, unit, Dim, Outcome};

pub const HELP: &str = "\
wave vergence: vergence accommodation conflict and the place of the focal plane

usage:
  wave vergence content 0.5 m .. inf [, focal plane 2 m] [, conflict <= 0.5 D] [--json]

content      the distances at which things are shown, nearest .. farthest (one distance is allowed)
focal plane  where the display is focused; without it, the best plane is judged
conflict     your own limit in diopters; none is built in
";

/// A distance in diopters.
fn diopters(s: &str) -> Result<f64, String> {
    let s = s.trim();
    if s == "inf" || s == "infinity" {
        return Ok(0.);
    }
    match number_and_unit(s).and_then(|(v, u)| unit(&u).and_then(|(d, k)| (d == Dim::Length).then_some(v * k / 1000.))) {
        Some(m) if m > 0. => Ok(1. / m),
        _ => Err(format!("\"{s}\" is not a distance: a number above 0 with m, cm or mm, or inf")),
    }
}

fn metres(d: f64) -> String {
    if d <= 0. {
        "infinity".into()
    } else {
        format!("{} m", fmt(1. / d))
    }
}

pub fn run(args: &[String]) -> Outcome {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        return Outcome { stdout: HELP.into(), ..Outcome::default() };
    }
    let cli = match parse("vergence", args, 0) {
        Ok(c) => c,
        Err(e) => return bad(&e),
    };
    let (mut content, mut plane, mut most) = (None, None, None);
    for cell in cli.lines.iter().flat_map(|l| cells(l)) {
        let low = cell.to_lowercase();
        if let Some(r) = low.strip_prefix("content ") {
            let mut ends = r.split("..");
            let (a, b) = (ends.next().unwrap_or(""), ends.next());
            if ends.next().is_some() || content.is_some() {
                return bad(&format!("\"{cell}\": one content, nearest .. farthest"));
            }
            let near = match diopters(a) {
                Ok(v) => v,
                Err(e) => return bad(&e),
            };
            let far = match b.map(diopters) {
                None => near,
                Some(Ok(v)) => v,
                Some(Err(e)) => return bad(&e),
            };
            if near < far {
                return bad(&format!("\"{cell}\": write the nearest distance first"));
            }
            content = Some((near, far));
        } else if let Some(r) = low.strip_prefix("focal plane ") {
            match diopters(r) {
                Ok(v) if plane.is_none() => plane = Some(v),
                Ok(_) => return bad("focal plane is given twice"),
                Err(e) => return bad(&e),
            }
        } else {
            let l = match limit(cell) {
                Ok(l) => l,
                Err(e) => return bad(&e),
            };
            let u = l.unit.to_lowercase();
            if l.name != "conflict" || l.op != Op::Le || !["d", "dpt", "diopter", "diopters"].contains(&u.as_str()) || l.value < 0. || most.is_some() {
                return bad(&format!("\"{cell}\": the one limit is conflict <= a number of D"));
            }
            most = Some(l.value);
        }
    }
    let Some((near, far)) = content else { return bad("vergence needs: content 0.5 m .. 4 m") };
    let best = (near + far) / 2.;
    let worst_at = |p: f64| (near - p).abs().max((far - p).abs());
    let mut items = vec![Item::tagged("RESULT", "best focal plane", V::Pass, format!("{} ({} D), where the worst conflict is {} D", metres(best), fmt(best), fmt(worst_at(best))))];
    let judged = plane.unwrap_or(best);
    let worst = worst_at(judged);
    let text = format!("worst {} D with the focal plane at {} ({} D)", fmt(worst), metres(judged), fmt(judged));
    match most {
        Some(m) => {
            let v = if Op::Le.holds(worst, m) { V::Pass } else { V::Fail };
            items.push(Item::new("conflict", v, format!("{text}, limit <= {} D", fmt(m))));
            // The planes that keep every distance within the limit, in diopters.
            let (lo, hi) = ((near - m).max(0.), far + m);
            items.push(Item::tagged("RESULT", "planes within the limit", V::Pass, if lo <= hi + 1e-12 { format!("from {} to {}", metres(hi), metres(lo)) } else { format!("none: the content spans {} D, more than twice the limit", fmt(near - far)) }));
        }
        None => items.push(Item::tagged("RESULT", "conflict", V::Pass, format!("{text}; no limit was given"))),
    }
    finish("Vergence accommodation conflict, one focal plane.", &["Conflict is |1 / content distance - 1 / focal plane distance| in diopters. No comfort limit is built in.".to_string()], &items, cli.json)
}
