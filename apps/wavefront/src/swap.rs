//! `wave glass-swap LENS.csv INDEX.csv, replace N-BK7 with N-K5, ...` (row 43): another glass in the same shapes, and what that does to
//! the focal length, the back focus and the spot. Both lenses are traced as `wave rays` does it; nothing is designed again.

use super::cmd::*;
use super::rays::*;
use super::{fmt, Outcome};

pub const HELP: &str = "\
wave glass-swap: put a different glass into a lens and see the change

usage:
  wave glass-swap LENS.csv INDEX.csv, replace N-BK7 with N-K5, wavelength 587.6 nm, beam 10 mm, field 0 deg, focus best
                  [, spot rms <= 30 um] [, focal length change <= 1 %] [--json]

LENS.csv, INDEX.csv and the cells of the light, the fields and the focus are those of wave rays. The index table needs both glasses.
  replace A with B              every surface with glass A gets B; replace A with B at surface 3 changes one
  spot rms <= 30 um             limit on the lens with the new glass, at each field
  focal length change <= 1 %    size of the change, in percent of the old focal length
Radii and thicknesses stay. With focus as drawn the image plane stays too; with paraxial or best each lens has its own.

exit codes: 0 all held (or no limits), 2 a file or line that cannot be read, 3 a limit failed, 5 not checked
";

pub fn run(args: &[String]) -> Outcome {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        return Outcome { stdout: HELP.into(), ..Outcome::default() };
    }
    let (old, all, json) = match start("glass-swap", args) {
        Ok(x) => x,
        Err(o) => return o,
    };
    let mut new = old.clone();
    let mut rest = vec![];
    let mut swaps = vec![];
    for cell in all {
        let w: Vec<String> = cell.split_whitespace().map(str::to_uppercase).collect();
        if w.first().map(String::as_str) != Some("REPLACE") {
            rest.push(cell);
            continue;
        }
        let at = match w.len() {
            4 if w[2] == "WITH" => None,
            7 if w[2] == "WITH" && w[4] == "AT" && w[5] == "SURFACE" => Some(w[6].to_lowercase()),
            _ => return bad(&format!("\"{cell}\": write it as replace N-BK7 with N-K5, or replace N-BK7 with N-K5 at surface 3")),
        };
        if [&w[1], &w[3]].iter().any(|g| ["AIR", "MIRROR"].contains(&g.as_str())) {
            return bad(&format!("\"{cell}\": air and mirror are no glasses"));
        }
        if w[1] == w[3] {
            return bad(&format!("\"{cell}\": both names are one glass, so nothing would change"));
        }
        let mut hit = 0;
        for (o, s) in old.surfs.iter().zip(new.surfs.iter_mut()) {
            if o.glass == w[1] && at.as_ref().is_none_or(|a| *a == o.name) {
                s.glass = w[3].clone();
                hit += 1;
            }
        }
        if hit == 0 {
            return bad(&format!("\"{cell}\": there is no {} there", w[1]));
        }
        swaps.push(format!("{} to {} ({hit} surface{})", w[1], w[3], if hit == 1 { "" } else { "s" }));
    }
    if swaps.is_empty() {
        return bad("nothing is swapped: write replace N-BK7 with N-K5");
    }
    let (s, rest) = match setup(&old, &rest) {
        Ok(x) => x,
        Err(e) => return bad(&e),
    };
    let (mut spot, mut focal) = (None, None);
    for cell in &rest {
        let l = match limit(cell) {
            Ok(l) => l,
            Err(e) => return bad(&e),
        };
        let twice = if l.name == "focal length change" && l.unit == "%" && l.op == Op::Le && l.value >= 0. {
            focal.replace(l.value).is_some()
        } else {
            match spot_limit(cell, &["spot rms"]) {
                Ok((_, v)) => spot.replace(v).is_some(),
                Err(_) => return bad(&format!("\"{cell}\" is not read here; limits are spot rms <= 30 um and focal length change <= 1 %")),
            }
        };
        if twice {
            return bad(&format!("\"{cell}\": this limit is given twice"));
        }
    }
    let first = |x: &Sys| x.indices(s.waves[0]).map(|n| (x.focal(&n), x.back(&n, s.object)));
    let ((f0, b0), (f1, b1)) = match (first(&old), first(&new)) {
        (Ok(a), Ok(b)) => (a, b),
        (Err(e), _) | (_, Err(e)) => return bad(&e),
    };
    // The other wavelengths need the new glass too.
    if let Some(e) = s.waves.iter().find_map(|w| new.indices(*w).err()) {
        return bad(&e);
    }
    let mut items = vec![];
    let show = |v: Option<f64>| v.map_or("none".to_string(), |v| format!("{} mm", d3(v)));
    items.push(Item::tagged("Change", "focal length", V::Pass, format!("{} to {}", show(f0), show(f1))));
    items.push(Item::tagged("Change", "back focus", V::Pass, format!("{} to {}", show(b0), show(b1))));
    if let Some(lim) = focal {
        items.push(match (f0, f1) {
            (Some(a), Some(b)) => {
                let c = 100. * (b - a) / a;
                Item::new("focal length change", if Op::Le.holds(c.abs(), lim) { V::Pass } else { V::Fail }, format!("{} % against <= {} %", d3(c), fmt(lim)))
            }
            _ => Item::nc("focal length change", "a lens without power has no focal length".into()),
        });
    }
    match (spots(&old, &s, FINE), spots(&new, &s, FINE), spots(&new, &s, COARSE)) {
        (Ok(a), Ok(b), Ok(c)) => {
            for (i, f) in s.fields.iter().enumerate() {
                let name = field_name(&s, *f);
                items.push(Item::tagged("Change", &format!("spot rms {name}"), V::Pass, format!("{} um to {} um", um(a.each[i].0), um(b.each[i].0))));
                if let Some(lim) = spot {
                    items.push(judged(&format!("spot rms {name}"), c.each[i].0, b.each[i].0, lim));
                }
            }
        }
        (Err(e), ..) => items.push(Item::nc("spot", format!("the old lens: {e}"))),
        (_, Err(e), _) | (_, _, Err(e)) => items.push(Item::nc("spot", format!("the new lens: {e}"))),
    }
    let notes = vec!["The shapes were not changed for the new glass. No price and no stock is known here.".to_string()];
    finish(&format!("Swapped: {}.", swaps.join(", ")), &notes, &items, json)
}
