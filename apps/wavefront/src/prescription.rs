//! `wave prescription LENS.csv, set 2 radius -48 mm --to new.csv` (row 36): enter, check and change the prescription of a lens: radius,
//! thickness, glass and aperture of each surface.
//!
//! The file is the one that `wave rays` reads. Numbers are written with all their digits. The check is geometry only: a surface has to
//! exist out to its semi diameter, two neighbours may not cross inside the smaller of theirs, and a thickness goes the way the light does.

use std::io::Write;

use super::cmd::*;
use super::rays::{mm, sag};
use super::{fmt, reconcile, Outcome};

pub const HELP: &str = "\
wave prescription: enter, check and change a lens: radius, thickness, glass and aperture of each surface

usage:
  wave prescription LENS.csv [, CHANGE, CHANGE ...] [--to new.csv] [--json]
  wave prescription new, add 1 radius 50 mm thickness 4 mm glass N-BK7 semi diameter 6 mm, add 2 ... --to lens.csv

LENS.csv has the heading surface,radius_mm,thickness_mm,glass,semi_diameter_mm and, if wanted, conic. inf or flat is a flat surface, air an
air space, mirror a mirror. The thickness is the way to the next surface; that of the last surface leads to the image.
changes:
  set 2 radius -48 mm                 also thickness, semi diameter (with units), glass and conic; several in one cell
  add 2a after 2 radius inf thickness 1 mm glass air semi diameter 6 mm       without after: at the end. All four are needed
  remove 2a
Checked: each surface exists out to its semi diameter, and neighbours do not cross inside the smaller semi diameter,
and the thickness is negative after a mirror (light runs back) and not before it.
--to writes the lens to a new file; a file that is there is never written over, and a lens that fails is not written.

exit codes: 0 the lens can exist, 2 a file or line that cannot be read, 3 surfaces that cannot be, 5 the file may be cut
";

#[derive(Clone, Debug)]
struct Row {
    name: String,
    /// Infinite for a flat surface.
    r: Option<f64>,
    t: Option<f64>,
    glass: Option<String>,
    semi: Option<f64>,
    k: f64,
}

/// Reads "radius -48 mm glass N-BK7 semi diameter 6 mm" into the row.
fn values(row: &mut Row, words: &[&str], cell: &str) -> Result<(), String> {
    if words.is_empty() {
        return Err(format!("\"{cell}\": nothing to set"));
    }
    let mut i = 0;
    let mut seen: Vec<&str> = vec![];
    while i < words.len() {
        let key = match (words[i].to_lowercase().as_str(), words.get(i + 1).map(|w| w.to_lowercase())) {
            ("semi", Some(d)) if d == "diameter" => {
                i += 1;
                "semi diameter"
            }
            ("radius", _) => "radius",
            ("thickness", _) => "thickness",
            ("glass", _) => "glass",
            ("conic", _) => "conic",
            _ => return Err(format!("\"{cell}\": \"{}\" is not radius, thickness, glass, semi diameter or conic", words[i])),
        };
        if seen.contains(&key) {
            return Err(format!("\"{cell}\": {key} is given twice"));
        }
        seen.push(key);
        i += 1;
        let Some(first) = words.get(i).copied() else { return Err(format!("\"{cell}\": {key} has no value")) };
        i += 1;
        if key == "glass" {
            row.glass = Some(first.to_uppercase());
            continue;
        }
        if key == "conic" {
            row.k = first.parse::<f64>().ok().filter(|v| v.is_finite()).ok_or_else(|| format!("\"{cell}\": the conic is a plain number"))?;
            continue;
        }
        if key == "radius" && super::radius::is_flat(first) {
            row.r = Some(f64::INFINITY);
            // "inf mm"
            i += usize::from(words.get(i).is_some_and(|u| super::radius::is_flat(&format!("{first} {u}"))));
            continue;
        }
        // "50mm" is one word, "50 mm" two.
        let v = match mm(first) {
            Some(v) => v,
            None => {
                let v = words.get(i).and_then(|u| mm(&format!("{first} {u}"))).ok_or_else(|| format!("\"{cell}\": {key} is a length with its unit, such as {key} 5 mm"))?;
                i += 1;
                v
            }
        };
        match key {
            "radius" if v != 0. => row.r = Some(v),
            "radius" => return Err(format!("\"{cell}\": a radius of 0 is no surface; write inf for a flat one")),
            "thickness" => row.t = Some(v),
            _ if v > 0. => row.semi = Some(v),
            _ => return Err(format!("\"{cell}\": a semi diameter is above 0")),
        }
    }
    Ok(())
}

fn change(rows: &mut Vec<Row>, cell: &str) -> Result<(), String> {
    let w: Vec<&str> = cell.split_whitespace().collect();
    let (Some(verb), Some(name)) = (w.first().map(|v| v.to_lowercase()), w.get(1).map(|n| n.to_lowercase())) else {
        return Err(format!("\"{cell}\": a change is set, add or remove and the name of a surface"));
    };
    let at = rows.iter().position(|r| r.name == name);
    match (verb.as_str(), at) {
        ("set", Some(i)) => values(&mut rows[i], &w[2..], cell),
        ("remove", Some(i)) if w.len() == 2 => {
            rows.remove(i);
            Ok(())
        }
        ("add", None) => {
            let mut row = Row { name, r: None, t: None, glass: None, semi: None, k: 0. };
            let (place, from) = if w.get(2).is_some_and(|a| a.eq_ignore_ascii_case("after")) {
                let after = w.get(3).map(|n| n.to_lowercase()).unwrap_or_default();
                let i = rows.iter().position(|r| r.name == after).ok_or_else(|| format!("\"{cell}\": there is no surface \"{after}\""))?;
                (i + 1, 4)
            } else {
                (rows.len(), 2)
            };
            values(&mut row, &w[from..], cell)?;
            rows.insert(place, row);
            Ok(())
        }
        ("add", Some(_)) => Err(format!("\"{cell}\": the surface {name} is there already")),
        ("set" | "remove", None) => Err(format!("\"{cell}\": there is no surface {name}")),
        _ => Err(format!("\"{cell}\": a change is set, add or remove")),
    }
}

fn show(v: f64) -> String {
    if v.is_infinite() {
        "inf".into()
    } else {
        // All digits, so that a lens is the same after it was written and read.
        format!("{v}")
    }
}

fn curve(r: f64) -> f64 {
    if r.is_infinite() {
        0.
    } else {
        1. / r
    }
}

pub fn run(args: &[String]) -> Outcome {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        return Outcome { stdout: HELP.into(), ..Outcome::default() };
    }
    let (mut to, mut words) = (None, vec![]);
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--to" {
            i += 1;
            match args.get(i) {
                Some(p) if to.is_none() && p.to_lowercase().ends_with(".csv") => to = Some(p.clone()),
                _ => return bad("--to takes one new file name ending in .csv"),
            }
        } else {
            words.push(args[i].clone());
        }
        i += 1;
    }
    let cli = match parse("prescription", &words, 1) {
        Ok(c) => c,
        Err(e) => return bad(&e),
    };
    let mut rows: Vec<Row> = vec![];
    let mut cut = false;
    if !cli.files[0].eq_ignore_ascii_case("new") {
        let l = match reconcile::read(&cli.files[0]) {
            Ok(l) => l,
            Err(e) => return bad(&e),
        };
        cut = l.dropped;
        rows = l.surfaces.iter().map(|s| Row { name: s.name.clone(), r: s.values[0], t: s.values[1], glass: Some(s.glass.clone()), semi: s.values[2], k: s.values[3].unwrap_or(0.) }).collect();
    }
    for cell in cli.lines.iter().flat_map(|l| cells(l)) {
        if let Err(e) = change(&mut rows, cell) {
            return bad(&e);
        }
    }
    if rows.is_empty() {
        return bad("the lens has no surface");
    }
    // (radius, thickness, glass, semi diameter) of each surface, now that all of them must be there.
    let mut full: Vec<(f64, f64, String, f64)> = vec![];
    for r in &rows {
        let (Some(rad), Some(t), Some(g), Some(semi)) = (r.r, r.t, r.glass.clone(), r.semi) else {
            return bad(&format!("surface {}: radius, thickness, glass and semi diameter are all needed", r.name));
        };
        if !t.is_finite() || !(semi > 0.) {
            return bad(&format!("surface {}: a thickness is a length and a semi diameter is above 0", r.name));
        }
        full.push((rad, t, g, semi));
    }
    let mut items = vec![];
    for (i, (r, t, g, semi)) in full.iter().enumerate() {
        let what = format!("surface {}", rows[i].name);
        let line = format!("radius {} mm, thickness {} mm, {g}, semi diameter {} mm{}", show(*r), show(*t), show(*semi), if rows[i].k == 0. { String::new() } else { format!(", conic {}", show(rows[i].k)) });
        if sag(curve(*r), rows[i].k, *semi).is_none() {
            items.push(Item::new(&what, V::Fail, format!("{line}. The surface ends before its semi diameter")));
            continue;
        }
        let Some(next) = full.get(i + 1) else {
            items.push(Item::new(&what, V::Pass, line));
            continue;
        };
        let edge = semi.min(next.3);
        let (Some(a), Some(b)) = (sag(curve(*r), rows[i].k, edge), sag(curve(next.0), rows[i + 1].k, edge)) else {
            items.push(Item::nc(&what, format!("{line}. The next surface ends before its semi diameter")));
            continue;
        };
        // After a mirror light runs back and the thickness is negative.
        let way: f64 = if full[..=i].iter().filter(|f| f.2 == "MIRROR").count() % 2 == 1 { -1. } else { 1. };
        if t * way < 0. {
            items.push(Item::new(&what, V::Fail, format!("{line}. The thickness runs against the light: it is negative after a mirror and positive without one")));
            continue;
        }
        let gap = (t + b - a) * way;
        // Two surfaces that are apart at the edge can still cross further in.
        let inside = (0..64).filter_map(|n| {
            let r = edge * f64::from(n) / 64.;
            Some(((t + sag(curve(next.0), rows[i + 1].k, r)? - sag(curve(full[i].0), rows[i].k, r)?) * way, r))
        });
        let (low, at) = inside.fold((gap, edge), |m, x| if x.0 < m.0 { x } else { m });
        if gap >= -1e-9 && low < -1e-9 {
            items.push(Item::new(&what, V::Fail, format!("{line}. It crosses the next surface, gap {} mm at {} mm from the axis", d3(low), fmt(at))));
            continue;
        }
        let ok = gap >= -1e-9;
        items.push(Item::new(&what, if ok { V::Pass } else { V::Fail }, format!("{line}. {} {} mm at {} mm from the axis", if ok { "Gap to the next surface" } else { "It crosses the next surface, gap" }, d3(gap), fmt(edge))));
    }
    if cut {
        items.push(lost("surfaces"));
    }
    let bad_lens = items.iter().any(|i| i.v != V::Pass);
    let mut notes = vec![];
    if let Some(p) = to {
        if bad_lens {
            notes.push(format!("{p} was not written, because the lens does not hold."));
        } else {
            let mut text = String::from("surface,radius_mm,thickness_mm,glass,semi_diameter_mm,conic\n");
            for (i, (r, t, g, semi)) in full.iter().enumerate() {
                text.push_str(&format!("{},{},{},{g},{},{}\n", rows[i].name, show(*r), show(*t), show(*semi), show(rows[i].k)));
            }
            // create_new: a file that is there is never written over.
            let wrote = std::fs::OpenOptions::new().write(true).create_new(true).open(&p).and_then(|mut f| f.write_all(text.as_bytes()));
            match wrote {
                Ok(()) => notes.push(format!("Written to {p}.")),
                Err(e) => return bad(&format!("{p} could not be written: {e}")),
            }
        }
    }
    finish(&format!("{} surfaces.", full.len()), &notes, &items, cli.json)
}
