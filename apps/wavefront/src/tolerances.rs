//! `wave tolerances DESIGN.csv, radius 0.2 %, thickness 0.05 mm, tilt 2 arcmin, decenter 30 um, index 0.001, wedge 1 arcmin`
//! (row 54): the tolerance list of a lens, one line for each thing that can be made wrong.
//!
//! Every tolerance is typed. There are no grades and no defaults: a kind that is not wanted is written as `none`. Radius and
//! thickness are per surface; tilt, decenter, index and wedge are per glass element. The list is written only to a new file.

use std::io::Write;

use super::cmd::bad;
use super::reconcile::{read, Lens};
use super::{fmt, number_and_unit, unit, Dim, Outcome};

pub const HELP: &str = "\
wave tolerances: build the tolerance list of a lens from its design

usage:
  wave tolerances DESIGN.csv, radius 0.2 %, thickness 0.05 mm, tilt 2 arcmin, decenter 30 um, index 0.001, wedge 1 arcmin
                  [, surface 2 thickness 0.02 mm] [, element E1 tilt 1 arcmin] [--to list.csv]

DESIGN.csv has the heading surface,radius_mm,thickness_mm,glass (inf or flat for a flat surface, air for an air space), surfaces in
order. All six kinds must be written, each with a value and its unit, or none:
  radius     % of the radius, or a length. A flat surface has no radius line.
  thickness  a length, for each glass and air space; the last surface has no space after it
  tilt       an angle, for each glass element
  decenter   a length, for each glass element
  index      a plain number, for each glass element
  wedge      an angle, for each glass element
\"surface 2 thickness 0.02 mm\" and \"element E1 tilt 1 arcmin\" replace the value for one item. A glass element is a surface
with glass and the surface after it, named E1, E2, ... in order.
--to writes the list to a new file; a file that is there is never written over.

exit codes: 0 the list is made, 2 a file or line that cannot be read, 5 the design file may be cut (no list is made)
";

const KINDS: [&str; 6] = ["radius", "thickness", "tilt", "decenter", "index", "wedge"];

/// A tolerance as typed: its number and unit. None: none wanted.
type Tolerance = Option<(f64, String)>;

fn spelled(k: &str) -> Option<usize> {
    let k = if k == "decentre" { "decenter" } else { k };
    KINDS.iter().position(|n| *n == k)
}

fn tolerance(kind: usize, words: &str, cell: &str) -> Result<Tolerance, String> {
    if words == "none" {
        return Ok(None);
    }
    let shape = ["% or mm, um", "mm, um", "deg, arcmin, arcsec, mrad", "mm, um", "no unit", "deg, arcmin, arcsec, mrad"][kind];
    let (v, u) = number_and_unit(words).ok_or_else(|| format!("\"{cell}\": a number and its unit ({shape}), or none"))?;
    let dim = unit(&u).map(|d| d.0);
    let ok = match kind {
        0 => matches!(dim, Some(Dim::Percent | Dim::Length)) && u != "ratio" && u != "fraction",
        1 | 3 => dim == Some(Dim::Length),
        2 | 5 => dim == Some(Dim::Angle),
        _ => u.is_empty(),
    };
    if !ok {
        return Err(format!("\"{cell}\": {} takes {shape}", KINDS[kind]));
    }
    if !(v > 0.) {
        return Err(format!("\"{cell}\": a tolerance is above 0"));
    }
    Ok(Some((v, u)))
}

/// What the user typed: one tolerance for each kind, and the items that have their own.
struct Typed {
    all: [Option<Tolerance>; 6],
    /// (surface or element name, kind, tolerance, the cell as typed)
    own: Vec<(bool, String, usize, Tolerance, String)>,
}

fn typed(cells: &[String]) -> Result<Typed, String> {
    let mut t = Typed { all: Default::default(), own: vec![] };
    for cell in cells {
        let low = cell.to_lowercase();
        let w: Vec<&str> = low.split_whitespace().collect();
        let one = matches!(w.first(), Some(&"surface" | &"element"));
        let at = if one { 2 } else { 0 };
        let Some(kind) = w.get(at).and_then(|k| spelled(k)) else { return Err(format!("\"{cell}\" is not a tolerance: radius, thickness, tilt, decenter, index or wedge, then the value")) };
        let value = tolerance(kind, &w[at + 1..].join(" "), cell)?;
        if one {
            let element = w[0] == "element";
            if element != (kind >= 2) {
                return Err(format!("\"{cell}\": radius and thickness belong to a surface; tilt, decenter, index and wedge to an element"));
            }
            let name = w[1].to_string();
            if t.own.iter().any(|o| o.0 == element && o.1 == name && o.2 == kind) {
                return Err(format!("\"{cell}\": given twice"));
            }
            t.own.push((element, name, kind, value, cell.clone()));
        } else {
            if t.all[kind].is_some() {
                return Err(format!("{} is given twice", KINDS[kind]));
            }
            t.all[kind] = Some(value);
        }
    }
    let lost: Vec<&str> = KINDS.iter().enumerate().filter(|(i, _)| t.all[*i].is_none()).map(|(_, k)| *k).collect();
    if !lost.is_empty() {
        return Err(format!("write each tolerance, or none: {} not given", lost.join(", ")));
    }
    Ok(t)
}

/// The list as CSV text and the number of its lines.
fn list(lens: &Lens, t: &Typed) -> Result<(String, usize), String> {
    let last = lens.surfaces.len() - 1;
    if lens.surfaces[last].glass != "AIR" {
        return Err("the design ends inside glass: the last surface must be followed by air".into());
    }
    if let Some(s) = lens.surfaces.iter().find(|s| s.glass == "MIRROR") {
        return Err(format!("surface {} is a mirror, and mirrors are not listed yet", s.name));
    }
    let mut out = String::from("item,surfaces,kind,nominal,nominal_unit,tolerance,tolerance_unit\n");
    let mut lines = 0;
    let mut used = vec![false; t.own.len()];
    let mut put = |element: bool, item: &str, surfaces: &str, kind: usize, nominal: String, unit_of_nominal: &str| {
        let own = t.own.iter().position(|o| o.0 == element && o.1.eq_ignore_ascii_case(item) && o.2 == kind);
        let value = match own {
            Some(i) => {
                used[i] = true;
                &t.own[i].3
            }
            None => match &t.all[kind] {
                Some(v) => v,
                None => return,
            },
        };
        if let Some((v, u)) = value {
            lines += 1;
            out.push_str(&format!("{item},{surfaces},{},{nominal},{unit_of_nominal},{},{u}\n", KINDS[kind], fmt(*v)));
        }
    };
    let mut elements = 0;
    for (i, s) in lens.surfaces.iter().enumerate() {
        if let Some(r) = s.values[0].filter(|r| r.is_finite()) {
            put(false, &s.name, &s.name, 0, fmt(r), "mm");
        }
        if let Some(th) = s.values[1].filter(|th| th.is_finite() && *th > 0. && i < last) {
            put(false, &s.name, &s.name, 1, fmt(th), "mm");
        }
        if s.glass != "AIR" {
            elements += 1;
            let item = format!("E{elements}");
            let pair = format!("{}-{}", s.name, lens.surfaces[i + 1].name);
            put(true, &item, &pair, 2, "0".into(), "arcmin");
            put(true, &item, &pair, 3, "0".into(), "mm");
            put(true, &item, &pair, 4, s.glass.clone(), "");
            put(true, &item, &pair, 5, "0".into(), "arcmin");
        }
    }
    if let Some(i) = used.iter().position(|u| !u) {
        return Err(format!("\"{}\": there is no such line in this lens (a flat surface has no radius, and the last surface no thickness)", t.own[i].4));
    }
    Ok((out, lines))
}

pub fn run(args: &[String]) -> Outcome {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        return Outcome { stdout: HELP.into(), ..Outcome::default() };
    }
    let (mut to, mut words) = (None, vec![]);
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--to" => {
                i += 1;
                match args.get(i) {
                    Some(p) if to.is_none() && p.to_lowercase().ends_with(".csv") => to = Some(p.clone()),
                    _ => return bad("--to takes one new file name ending in .csv"),
                }
            }
            x if x.starts_with("--") => return bad(&format!("unknown option {x}; tolerances takes --to only")),
            x => words.push(x),
        }
        i += 1;
    }
    let Some((design, rest)) = words.split_first() else { return bad("tolerances needs the design file; see: wave tolerances --help") };
    let design = design.trim_end_matches(',');
    let joined = rest.join(" ");
    let cells: Vec<String> = joined.split(',').map(str::trim).filter(|c| !c.is_empty()).map(String::from).collect();
    let t = match typed(&cells) {
        Ok(t) => t,
        Err(e) => return bad(&e),
    };
    let lens = match read(design) {
        Ok(l) => l,
        Err(e) => return bad(&e),
    };
    if lens.dropped {
        return Outcome { stdout: String::new(), stderr: format!("wave: {design}: the last line has no line end, so the file may be cut and surfaces may be missing. No list was made; add a line end if the file is whole\n"), code: 5 };
    }
    let (text, lines) = match list(&lens, &t) {
        Ok(x) => x,
        Err(e) => return bad(&e),
    };
    match to {
        None => Outcome { stdout: text, ..Outcome::default() },
        Some(p) => {
            // create_new: a file that is there is never written over.
            let wrote = std::fs::OpenOptions::new().write(true).create_new(true).open(&p).and_then(|mut f| f.write_all(text.as_bytes()));
            match wrote {
                Ok(()) => Outcome { stdout: format!("{lines} tolerances written to {p}\n"), ..Outcome::default() },
                Err(e) => bad(&format!("{p} could not be written: {e}")),
            }
        }
    }
}
