//! `wave reconcile DRAWING.csv DESIGN.csv` (row 136): the radii, thicknesses and glasses of a drawing against those of the
//! design, surface by surface.
//!
//! Both files are tables with the same columns. A column that is not known is refused, so that nothing is left uncompared. Numbers
//! must be equal unless a tolerance is typed (`radius within 0.01 mm`). The order of the surfaces counts.

use super::cmd::*;
use super::tab;
use super::{fmt, number_and_unit, unit, Dim, Outcome};

pub const HELP: &str = "\
wave reconcile: a drawing against the optical design, radii, thickness and glass

usage:
  wave reconcile DRAWING.csv DESIGN.csv [, radius within 0.01 mm, thickness within 0.05 mm] [--json]

Both files have the heading surface,radius_mm,thickness_mm,glass and may both have semi_diameter_mm and conic. Write inf
or flat for a flat surface and air for an air space. Without a tolerance the numbers must be equal. The sign of a radius counts.
The names of glasses must be the same text (capitals do not count).

exit codes: 0 they agree, 2 a file or line that cannot be read, 3 they differ, 5 a file may be cut
";

const NUMBERS: [(&str, &str); 4] = [("radius", "radius_mm"), ("thickness", "thickness_mm"), ("semi diameter", "semi_diameter_mm"), ("conic", "conic")];

pub(super) struct Surface {
    pub name: String,
    pub glass: String,
    pub values: [Option<f64>; 4],
}

pub(super) struct Lens {
    head: Vec<String>,
    pub surfaces: Vec<Surface>,
    pub dropped: bool,
}

pub(super) fn read(path: &str) -> Result<Lens, String> {
    read_from(path, &read_text(path)?)
}

/// The same from a text; `path` is what a message calls it.
pub(super) fn read_from(path: &str, text: &str) -> Result<Lens, String> {
    let t = tab::read(path, text)?;
    let known = ["surface", "glass", "radius_mm", "thickness_mm", "semi_diameter_mm", "conic"];
    for (k, h) in t.head.iter().enumerate() {
        if !known.contains(&h.as_str()) || t.head[..k].contains(h) {
            return Err(format!("{path}: the column \"{h}\" is not one that reconcile compares, or stands twice"));
        }
    }
    let pos = |h: &str| t.head.iter().position(|c| c == h);
    let (Some(cs), Some(cg), Some(_), Some(_)) = (pos("surface"), pos("glass"), pos("radius_mm"), pos("thickness_mm")) else {
        return Err(format!("{path}: the heading needs surface, radius_mm, thickness_mm and glass"));
    };
    let mut surfaces: Vec<Surface> = vec![];
    for (n, row) in &t.rows {
        let name = row[cs].to_lowercase();
        let glass = row[cg].to_uppercase();
        if name.is_empty() || glass.is_empty() {
            return Err(format!("{path}: line {n}: the surface and the glass are needed (write air for an air space)"));
        }
        if surfaces.iter().any(|s| s.name == name) {
            return Err(format!("{path}: line {n}: the surface {name} is there twice"));
        }
        let mut values = [None; 4];
        for (i, (_, col)) in NUMBERS.iter().enumerate() {
            let Some(c) = pos(col) else { continue };
            // The way to an object far away is infinite too.
            let endless = (i == 0 && super::radius::is_flat(&row[c])) || (i == 1 && ["inf", "infinity"].contains(&row[c].to_lowercase().as_str()));
            let v = if endless { f64::INFINITY } else { tab::num(path, *n, col, &row[c])? };
            if i == 0 && v == 0. {
                return Err(format!("{path}: line {n}: a radius of 0 is no surface; write inf for a flat one"));
            }
            values[i] = Some(v);
        }
        surfaces.push(Surface { name, glass, values });
    }
    if surfaces.is_empty() {
        return Err(format!("{path}: no surfaces"));
    }
    Ok(Lens { head: t.head.clone(), surfaces, dropped: t.dropped })
}

fn show(v: f64) -> String {
    if v.is_infinite() {
        "inf".into()
    } else {
        fmt(v)
    }
}

pub fn run(args: &[String]) -> Outcome {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        return Outcome { stdout: HELP.into(), ..Outcome::default() };
    }
    let cli = match parse("reconcile", args, 2) {
        Ok(c) => c,
        Err(e) => return bad(&e),
    };
    if let Some(e) = one_file_twice(&cli.files) {
        return bad(&e);
    }
    let mut within = [0.0_f64; 4];
    let mut typed = [false; 4];
    for cell in cli.lines.iter().flat_map(|l| cells(l)) {
        let low = cell.to_lowercase().replace('_', " ");
        let Some((what, amount)) = low.split_once(" within ") else { return bad(&format!("\"{cell}\": write it as radius within 0.01 mm")) };
        let Some(i) = NUMBERS.iter().position(|n| n.0 == what) else { return bad(&format!("\"{what}\" is not compared as a number")) };
        let v = number_and_unit(amount).and_then(|(v, u)| if i == 3 { u.is_empty().then_some(v) } else { unit(&u).and_then(|(d, k)| (d == Dim::Length).then_some(v * k)) });
        if std::mem::replace(&mut typed[i], true) {
            return bad(&format!("\"{cell}\": the tolerance of {what} is given twice"));
        }
        match v {
            Some(v) if v >= 0. => within[i] = v,
            _ => return bad(&format!("\"{cell}\": a tolerance of 0 or more, a length with its unit (the conic has no unit)")),
        }
    }
    let (a, b) = match (read(&cli.files[0]), read(&cli.files[1])) {
        (Ok(a), Ok(b)) => (a, b),
        (Err(e), _) | (_, Err(e)) => return bad(&e),
    };
    for h in a.head.iter().chain(&b.head) {
        if !a.head.contains(h) || !b.head.contains(h) {
            return bad(&format!("the column {h} is in one file only, so it cannot be compared"));
        }
    }
    let mut items = vec![];
    let mut agree = 0;
    for s in &a.surfaces {
        let Some(o) = b.surfaces.iter().find(|o| o.name == s.name) else {
            // A surface that a cut file lost is not known to be missing.
            let v = if b.dropped { V::NotChecked } else { V::Fail };
            items.push(Item::new(&format!("surface {}", s.name), v, "on the drawing and not in the design".into()));
            continue;
        };
        let mut differs = vec![];
        if s.glass != o.glass {
            differs.push(format!("glass {} on the drawing, {} in the design", s.glass, o.glass));
        }
        for (i, (label, _)) in NUMBERS.iter().enumerate() {
            let (Some(x), Some(y)) = (s.values[i], o.values[i]) else { continue };
            let d = if x == y { 0. } else { (x - y).abs() };
            // Rounding of the subtraction is no difference.
            if !(d <= within[i] + 1e-9) {
                differs.push(format!("{label} {} on the drawing, {} in the design", show(x), show(y)));
            }
        }
        if differs.is_empty() {
            agree += 1;
        } else {
            items.push(Item::new(&format!("surface {}", s.name), V::Fail, differs.join("; ")));
        }
    }
    for o in &b.surfaces {
        if !a.surfaces.iter().any(|s| s.name == o.name) {
            let v = if a.dropped { V::NotChecked } else { V::Fail };
            items.push(Item::new(&format!("surface {}", o.name), v, "in the design and not on the drawing".into()));
        }
    }
    let order = |l: &Lens, other: &Lens| l.surfaces.iter().filter(|s| other.surfaces.iter().any(|o| o.name == s.name)).map(|s| s.name.clone()).collect::<Vec<_>>();
    if order(&a, &b) != order(&b, &a) {
        items.push(Item::new("order", V::Fail, "the surfaces stand in another order in the two files".into()));
    }
    if items.is_empty() {
        items.push(Item::new("drawing and design", V::Pass, format!("all {agree} surfaces agree")));
    }
    if a.dropped || b.dropped {
        items.push(lost("surfaces"));
    }
    finish(&format!("{agree} of {} surfaces of the drawing agree with the design.", a.surfaces.len()), &[], &items, cli.json)
}
