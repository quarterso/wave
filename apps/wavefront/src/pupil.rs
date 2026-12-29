//! `wave pupil exit pupil 10 mm, eye pupil 4 mm, decentre 2 mm, eye relief 18 mm, eye relief >= 15 mm` (row 111): does the exit
//! pupil of the display take the eye pupil where it can be, and is the eye relief enough?
//!
//! Both pupils are circles on one plane, at the eye relief. The exit pupil covers the whole eye pupil when
//! exit pupil >= eye pupil + 2 x decentre, decentre being the farthest the eye's middle lies from the display's middle.

use super::cmd::*;
use super::{fmt, number_and_unit, unit, Dim, Outcome};

pub const HELP: &str = "\
wave pupil: exit pupil of the display against the eye pupil, and the eye relief

usage:
  wave pupil exit pupil 10 mm, eye pupil 4 mm, decentre 2 mm, eye relief 18 mm, eye relief >= 15 mm [--json]

decentre     the farthest the eye pupil's middle lies from the middle of the exit pupil (eye movement, fit, spread of
             the eye distance between people); write 0 mm when you mean none
eye relief   yours, and the least you need: eye relief >= 15 mm
";

fn mm(s: &str) -> Option<f64> {
    let (v, u) = number_and_unit(s)?;
    let (d, k) = unit(&u)?;
    (d == Dim::Length && v >= 0.).then_some(v * k)
}

pub fn run(args: &[String]) -> Outcome {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        return Outcome { stdout: HELP.into(), ..Outcome::default() };
    }
    let cli = match parse("pupil", args, 0) {
        Ok(c) => c,
        Err(e) => return bad(&e),
    };
    const NAMES: [&str; 4] = ["exit pupil", "eye pupil", "decentre", "eye relief"];
    let mut given: [Option<f64>; 4] = [None; 4];
    let mut least = None;
    for cell in cli.lines.iter().flat_map(|l| cells(l)) {
        if cell.contains(['<', '>']) {
            let l = match limit(cell) {
                Ok(l) => l,
                Err(e) => return bad(&e),
            };
            let v = unit(&l.unit).and_then(|(d, k)| (d == Dim::Length).then_some(l.value * k));
            match v {
                Some(v) if l.name == "eye relief" && l.op == Op::Ge && v >= 0. && least.is_none() => least = Some(v),
                _ => return bad(&format!("\"{cell}\": the one limit is eye relief >= a length")),
            }
            continue;
        }
        let low = cell.to_lowercase();
        let Some(i) = NAMES.iter().position(|n| low.starts_with(&format!("{n} "))) else {
            return bad(&format!("\"{cell}\" is not read; the inputs are {}", NAMES.join(", ")));
        };
        match mm(&low[NAMES[i].len()..]) {
            Some(v) if given[i].is_none() => given[i] = Some(v),
            _ => return bad(&format!("\"{cell}\": one length with its unit, 0 or more")),
        }
    }
    let [Some(exit), Some(eye), Some(off), Some(relief)] = given else { return bad("pupil needs exit pupil, eye pupil, decentre and eye relief") };
    if exit <= 0. || eye <= 0. {
        return bad("a pupil is wider than 0");
    }
    let need = eye + 2. * off;
    let v = if Op::Ge.holds(exit, need) { V::Pass } else { V::Fail };
    let mut items = vec![Item::new("pupil match", v, format!("exit pupil {} mm, needed {} mm (eye pupil {} mm and {} mm each way), spare {} mm", fmt(exit), fmt(need), fmt(eye), fmt(off), fmt(exit - need)))];
    items.push(match least {
        Some(l) => Item::new("eye relief", if Op::Ge.holds(relief, l) { V::Pass } else { V::Fail }, format!("{} mm against >= {} mm, margin {} mm", fmt(relief), fmt(l), fmt(relief - l))),
        None => Item::nc("eye relief", format!("{} mm, and no least value was given: eye relief >= 15 mm", fmt(relief))),
    });
    finish("Exit pupil against the eye.", &["Circles on one plane at the eye relief. Partial light loss at the edge and the change of the exit pupil over the field are not worked out.".to_string()], &items, cli.json)
}
