//! `wave compare SPEC.csv OLD.csv NEW.csv` (row 20): two builds, or two design revisions, of the same results, held against
//! the same spec. For each requirement: better, worse (both inside or both outside the limit, by how much margin), crossed its
//! limit, back inside it, missing in one of the two, or the same. Then each measured row on its own: only in one file, or in two
//! units. A requirement that is Not checked in either file is never "same".

use quarter_report::{Answer, Verdict};

use super::cmd::*;
use super::{check, fmt, unit, Outcome};

pub const HELP: &str = "\
wave compare: two builds or two design revisions of the same measured results, against one spec

usage:
  wave compare SPEC.csv OLD.csv NEW.csv [--json]

Both files are checked as wave check does, against the same SPEC.csv, and the answers are put side by side:
  BETTER / WORSE   the margin to the limit grew or shrank (both on the same side of the limit); the amount is given
  CROSSED          inside the limit in OLD, outside it in NEW (a FAIL, exit 3)
  BETTER (back inside)   outside the limit in OLD, inside it in NEW
  MISSING          Not checked in one file and not in the other, or in neither: the reason of each is given. Never \"same\".
                   When NEW is outside its limit and OLD was not checked, it still counts as a failure (exit 3)
  UNIT             the same measured row is in two different units in the two files (the row is named)
  CHANGED          the same margin, but not the same measured result, such as -1.5 % and 1.5 % in a range of -2 .. 2 %
  same             the same answer, margin and measured result
Rows that stand in one file only are named as MISSING. Nothing is compared that is not the same point, with the same columns.

exit codes: 0 nothing crossed and nothing missing, 2 a file that cannot be read, 3 NEW has a requirement outside its limit, 5 something is missing or in another unit
";

fn rows(name: &str, text: &str) -> Result<Vec<(String, String, String)>, String> {
    let phys: Vec<&str> = text.trim_start_matches('\u{feff}').lines().collect();
    let whole = text.ends_with('\n');
    let mut head: Option<(Vec<String>, usize, usize)> = None;
    let mut table: Vec<(usize, Vec<String>)> = vec![];
    for (i, line) in phys.iter().enumerate() {
        let t = line.trim();
        if super::is_comment(t) || super::cleared(text, i + 1, t) {
            continue;
        }
        let mut cs: Vec<String> = t.split(',').map(|c| c.trim().to_string()).collect();
        if head.is_none() {
            let low: Vec<String> = cs.iter().map(|c| c.to_lowercase()).collect();
            let vi = low.iter().position(|c| c == "value").ok_or_else(|| format!("{name}: line {}: the header has no value column", i + 1))?;
            let ui = low.iter().position(|c| c == "unit").ok_or_else(|| format!("{name}: line {}: the header has no unit column", i + 1))?;
            head = Some((low, vi, ui));
            continue;
        }
        let h = &head.as_ref().expect("the header was read").0;
        if i + 1 == phys.len() && !whole {
            // The last line has no line end: it may be cut, so it stands for nothing.
            continue;
        }
        // A row may stop before the columns at the end that have no name.
        if cs.len() < h.len() && h[cs.len()..].iter().all(String::is_empty) {
            cs.resize(h.len(), String::new());
        }
        if cs.len() != h.len() {
            return Err(format!("{name}: line {} has {} cells, the header has {}", i + 1, cs.len(), h.len()));
        }
        table.push((i + 1, cs));
    }
    let Some((h, vi, ui)) = head else { return Ok(vec![]) };
    super::shift::refuse(&h, &table).map_err(|e| format!("{name}: {e}"))?;
    let mut out: Vec<(String, String, String)> = vec![];
    for (n, cs) in &table {
        // An empty cell under no name is padding. One file may have it and the other not, and the points are the same.
        let key: Vec<String> = cs.iter().enumerate().filter(|(k, c)| *k != vi && *k != ui && !(c.is_empty() && h[*k].is_empty())).map(|(_, c)| c.to_lowercase()).collect();
        let key = key.join(" | ");
        if out.iter().any(|o| o.0 == key) {
            return Err(format!("{name}: line {n}: two rows for one point ({key})"));
        }
        out.push((key, cs[vi].clone(), cs[ui].clone()));
    }
    Ok(out)
}

fn label(v: &Verdict) -> String {
    format!("{} {}", v.place.join(" "), v.what).trim().to_string()
}

fn show(v: &Verdict) -> String {
    format!("{} ({})", v.found, v.margin_text())
}

fn verdict_item(a: &Verdict, b: &Verdict) -> Item {
    let what = label(a);
    match (&a.answer, &b.answer) {
        (Answer::NotChecked(x), Answer::NotChecked(y)) => Item::tagged("MISSING", &what, V::NotChecked, format!("Not checked in OLD ({x}) and in NEW ({y}); nothing to compare")),
        // A requirement that NEW fails is a failure, whether or not OLD could be checked.
        (Answer::NotChecked(x), Answer::Crossed) => Item::tagged("MISSING", &what, V::Fail, format!("Not checked in OLD ({x}); NEW is outside its limit: FAIL {}", show(b))),
        (Answer::NotChecked(x), _) => Item::tagged("MISSING", &what, V::NotChecked, format!("Not checked in OLD ({x}); NEW says {} {}", b.answer.word(), show(b))),
        (_, Answer::NotChecked(y)) => Item::tagged("MISSING", &what, V::NotChecked, format!("Not checked in NEW ({y}); OLD says {} {}", a.answer.word(), show(a))),
        (Answer::Held, Answer::Crossed) => Item::tagged("CROSSED", &what, V::Fail, format!("inside its limit in OLD {}, outside it in NEW {}", show(a), show(b))),
        (Answer::Crossed, Answer::Held) => Item::tagged("BETTER", &what, V::Pass, format!("back inside its limit: OLD {} was outside, NEW {} is inside", show(a), show(b))),
        _ => {
            let v = if matches!(b.answer, Answer::Crossed) { V::Fail } else { V::Pass };
            let (Some(ma), Some(mb)) = (a.margin(), b.margin()) else {
                return Item::tagged("MISSING", &what, V::NotChecked, format!("no margin to compare: OLD {}, NEW {}", a.found, b.found));
            };
            let d = mb.amount - ma.amount;
            let side = if v == V::Fail { "outside its limit in both; " } else { "" };
            let level = d.abs() <= 1e-9 * ma.amount.abs().max(mb.amount.abs()).max(1e-12);
            // As much room on the other side of a range, or a size with another sign, is another result.
            if level && a.found != b.found {
                Item::tagged("CHANGED", &what, v, format!("{side}the margin is the same and the measured result is not: OLD {}, NEW {}", show(a), show(b)))
            } else if level {
                Item::tagged("same", &what, v, format!("{side}OLD {}, NEW {}", show(a), show(b)))
            } else if d > 0. {
                Item::tagged("BETTER", &what, v, format!("{side}margin {} to {} {}, {} {} more room: OLD {}, NEW {}", fmt(ma.amount), fmt(mb.amount), a.unit, fmt(d), a.unit, show(a), show(b)))
            } else {
                Item::tagged("WORSE", &what, v, format!("{side}margin {} to {} {}, {} {} less room: OLD {}, NEW {}", fmt(ma.amount), fmt(mb.amount), a.unit, fmt(-d), a.unit, show(a), show(b)))
            }
        }
    }
}

pub fn run(args: &[String]) -> Outcome {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        return Outcome { stdout: HELP.into(), ..Outcome::default() };
    }
    let cli = match parse("compare", args, 3) {
        Ok(c) => c,
        Err(e) => return bad(&e),
    };
    if !cli.lines.is_empty() {
        return bad("compare takes SPEC.csv OLD.csv NEW.csv and nothing after them");
    }
    if let Some(e) = one_file_twice(&cli.files[1..]) {
        return bad(&e);
    }
    let mut texts = vec![];
    for f in &cli.files {
        match read_text(f) {
            Ok(t) => texts.push(t),
            Err(e) => return bad(&e),
        }
    }
    let (ra, rb) = match (check(&cli.files[0], &texts[0], &cli.files[1], &texts[1]), check(&cli.files[0], &texts[0], &cli.files[2], &texts[2])) {
        (Ok(a), Ok(b)) => (a, b),
        (Err(e), _) | (_, Err(e)) => return bad(&e),
    };
    if ra.verdicts.len() != rb.verdicts.len() {
        return bad("the two files gave different numbers of requirements");
    }
    let mut items: Vec<Item> = ra.verdicts.iter().zip(rb.verdicts.iter()).map(|(a, b)| verdict_item(a, b)).collect();
    let (xa, xb) = match (rows(&cli.files[1], &texts[1]), rows(&cli.files[2], &texts[2])) {
        (Ok(a), Ok(b)) => (a, b),
        (Err(e), _) | (_, Err(e)) => return bad(&e),
    };
    for (k, va, ua) in &xa {
        match xb.iter().find(|r| &r.0 == k) {
            None => items.push(Item::tagged("MISSING", k, V::NotChecked, "this row is in OLD and not in NEW".into())),
            Some((_, vb, ub)) if ub.trim().to_lowercase() != ua.trim().to_lowercase() => {
                let how = match (unit(ua), unit(ub)) {
                    (Some(x), Some(y)) if x.0 == y.0 => "the same kind of unit, which check converts",
                    _ => "not units that can be compared",
                };
                items.push(Item::tagged("UNIT", k, V::NotChecked, format!("OLD gives {va} {ua}, NEW gives {vb} {ub}: the units differ; {how}")));
            }
            _ => {}
        }
    }
    for (k, _, _) in &xb {
        if !xa.iter().any(|r| &r.0 == k) {
            items.push(Item::tagged("MISSING", k, V::NotChecked, "this row is in NEW and not in OLD".into()));
        }
    }
    let head = format!("wave compare: {} against {} and {} ({} requirements)", base(&cli.files[0]), base(&cli.files[1]), base(&cli.files[2]), ra.verdicts.len());
    finish(&head, &["OLD is the first measured file and NEW the second; a margin is the distance to the nearer limit, so more is better".to_string()], &items, cli.json)
}
