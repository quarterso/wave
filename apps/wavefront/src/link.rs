//! `wave link length 10 km, loss per km 0.25 dB/km, connectors 2, connector loss 0.5 dB, splices 8, splice loss 0.125 dB,
//! transmit power 0 dBm, receiver sensitivity -10.5 dBm [, margin >= 3 dB]` (row 91): a fibre link power budget.
//!
//! total loss = length x loss per km + connectors x connector loss + splices x splice loss (dB, added; any link budget text,
//! for example the Fiber Optic Association's "Link Loss Budget Analysis"; not opened here). The margin is the transmit power
//! minus the receiver sensitivity minus the total loss. Nothing is filled in: a blank is not 0 dB, and a number of connectors or
//! splices that was not typed is not 0. Dispersion, ageing, repair splices and bend loss are not in it.

use super::cmd::*;
use super::{fmt, norm, number_and_unit, Outcome};

pub const HELP: &str = "\
wave link: the power budget of a fibre link

usage:
  wave link length 10 km, loss per km 0.25 dB/km, connectors 2, connector loss 0.5 dB, splices 8, splice loss 0.125 dB,
                 transmit power 0 dBm, receiver sensitivity -10.5 dBm [, wavelength 1550 nm] [, margin >= 3 dB] [--json]
  wave link LINKS.txt                      one such line for each link

Every input is typed: nothing is filled in. A number of connectors or splices that is left out is an error, not 0 (write splices 0);
connector loss is needed when there are connectors, and splice loss when there are splices. Length is in km or m, loss per km in
dB/km, losses in dB, powers in dBm. The wavelength is only written into the report: the loss per km is the figure you typed.
total loss = length x loss per km + connectors x connector loss + splices x splice loss
margin     = transmit power - receiver sensitivity - total loss         (dB)
With no margin limit, the link must close (margin >= 0 dB). Dispersion, ageing, repair splices and bend loss are not in the budget.

exit codes: 0 held, 2 a line that cannot be read, 3 the margin is short, 5 not checked
";

fn split_cell(c: &str) -> Option<(String, f64, String)> {
    let b: Vec<char> = c.chars().collect();
    let at = (0..b.len()).find(|&i| b[i].is_ascii_digit() || (matches!(b[i], '-' | '+' | '.') && b.get(i + 1).is_some_and(|n| n.is_ascii_digit())))?;
    let name = norm(&b[..at].iter().collect::<String>());
    let (v, u) = number_and_unit(&b[at..].iter().collect::<String>())?;
    if name.is_empty() {
        return None;
    }
    Some((name, v, u))
}

const KNOWN: [&str; 9] = ["length", "loss per km", "connectors", "connector loss", "splices", "splice loss", "transmit power", "receiver sensitivity", "wavelength"];

fn link(line: &str, tag: &str) -> Result<Vec<Item>, String> {
    let mut vals: Vec<(String, f64, String)> = vec![];
    let mut need = (0.0_f64, true);
    for c in cells(line) {
        if c.contains(">=") || c.contains("<=") {
            let l = limit(c)?;
            if l.name != "margin" || l.op != Op::Ge || l.unit.to_lowercase() != "db" {
                return Err(format!("\"{c}\": the only limit of a link is its margin: margin >= 3 dB"));
            }
            if !(l.value >= 0.) {
                return Err(format!("\"{c}\": a margin limit is 0 dB or more"));
            }
            if !need.1 {
                return Err("margin is given twice".into());
            }
            need = (l.value, false);
            continue;
        }
        let (n, v, u) = split_cell(c).ok_or_else(|| format!("\"{c}\" should read: a name and a number, such as length 10 km"))?;
        if !KNOWN.contains(&n.as_str()) {
            return Err(format!("\"{n}\" is not an input of link; it takes: {}", KNOWN.join(", ")));
        }
        if vals.iter().any(|x| x.0 == n) {
            return Err(format!("{n} is given twice"));
        }
        vals.push((n, v, u));
    }
    let get = |n: &str| vals.iter().find(|x| x.0 == n);
    let must = |n: &str| get(n).ok_or_else(|| format!("link needs {n}: nothing is filled in (a blank is not 0)"));
    let (len_v, len_u) = { let x = must("length")?; (x.1, x.2.to_lowercase()) };
    let len_km = match len_u.as_str() {
        "km" => len_v,
        "m" => len_v / 1000.,
        _ => return Err("length is in km or m: length 10 km".into()),
    };
    if !(len_km > 0.) {
        return Err("length is above 0".into());
    }
    let db = |n: &str, unit: &str| -> Result<f64, String> {
        let x = must(n)?;
        if x.2.to_lowercase() != unit {
            return Err(format!("{n} is in {unit}: {n} {} {unit}", fmt(x.1)));
        }
        if !(x.1 >= 0.) {
            return Err(format!("{n} is 0 or more (a negative loss would be a gain)"));
        }
        Ok(x.1)
    };
    let alpha = db("loss per km", "db/km")?;
    let count = |n: &str| -> Result<f64, String> {
        let x = must(n)?;
        if !x.2.is_empty() || x.1 < 0. || x.1.fract() != 0. {
            return Err(format!("{n} is a whole number of 0 or more, without a unit"));
        }
        Ok(x.1)
    };
    let nc = count("connectors")?;
    let ns = count("splices")?;
    let lc = if nc > 0. { db("connector loss", "db")? } else if get("connector loss").is_some() { db("connector loss", "db")? } else { 0. };
    let ls = if ns > 0. { db("splice loss", "db")? } else if get("splice loss").is_some() { db("splice loss", "db")? } else { 0. };
    let power = |n: &str| -> Result<f64, String> {
        let x = must(n)?;
        if x.2.to_lowercase() != "dbm" {
            return Err(format!("{n} is in dBm (not mW or W): {n} {} dBm", fmt(x.1)));
        }
        Ok(x.1)
    };
    let (pt, rs) = (power("transmit power")?, power("receiver sensitivity")?);
    let fibre = len_km * alpha;
    let conn = nc * lc;
    let spl = ns * ls;
    let total = fibre + conn + spl;
    let budget = pt - rs;
    let margin = budget - total;
    let p = |s: &str| format!("{tag}{s}");
    let mut items = vec![
        Item::tagged("INFO", &p("fibre loss"), V::Pass, format!("{} km x {} dB/km = {} dB", fmt(len_km), fmt(alpha), d2(fibre))),
        Item::tagged("INFO", &p("connector loss"), V::Pass, format!("{} x {} dB = {} dB", fmt(nc), fmt(lc), d2(conn))),
        Item::tagged("INFO", &p("splice loss"), V::Pass, format!("{} x {} dB = {} dB", fmt(ns), fmt(ls), d2(spl))),
        Item::tagged("INFO", &p("total loss"), V::Pass, format!("{} dB", d2(total))),
        Item::tagged("INFO", &p("power budget"), V::Pass, format!("{} dBm - {} dBm = {} dB", fmt(pt), fmt(rs), d2(budget))),
        Item::tagged("INFO", &p("received power"), V::Pass, format!("{} dBm", d2(pt - total))),
    ];
    let what = p(&format!("margin >= {} dB", fmt(need.0)));
    let words = if need.1 { " (no margin was asked for, so the link must close: 0 dB)" } else { "" };
    items.push(Item::new(&what, if Op::Ge.holds(margin, need.0) || (margin - need.0).abs() <= 1e-12 * budget.abs().max(total) { V::Pass } else { V::Fail }, format!("{} dB (margin {} dB){words}", d2(margin), d2(margin - need.0))));
    Ok(items)
}

pub fn run(args: &[String]) -> Outcome {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        return Outcome { stdout: HELP.into(), ..Outcome::default() };
    }
    let cli = match parse("link", args, 0) {
        Ok(c) => c,
        Err(e) => return bad(&e),
    };
    if cli.lines.is_empty() {
        return bad("link needs its inputs; see: wave link --help");
    }
    let mut items = vec![];
    let many = cli.lines.len() > 1;
    for (i, l) in cli.lines.iter().enumerate() {
        match link(l, &if many { format!("link {}: ", i + 1) } else { String::new() }) {
            Ok(mut it) => items.append(&mut it),
            Err(e) => return bad(&if many { format!("link {}: {e}", i + 1) } else { e }),
        }
    }
    let wl = cli.lines.iter().any(|l| cells(l).iter().any(|c| norm(c).starts_with("wavelength")));
    let notes = vec![
        if wl { "the loss per km is the figure that was typed for the wavelength that was typed".to_string() } else { "no wavelength was typed: the loss per km is taken as the figure for the wavelength of the link, which is not checked".to_string() },
        "power only: dispersion, ageing, repair splices and bend loss are not in the budget, nor is the most power that the receiver takes (a short link can overload it)".to_string(),
    ];
    finish("wave link: fibre power budget", &notes, &items, cli.json)
}
