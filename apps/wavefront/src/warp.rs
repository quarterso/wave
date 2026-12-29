//! `wave warp DISTORTION.csv, field is height, field by panel, panel 2064 x 2208 px, full field 1400 px, grid 33 x 35, max error <= 0.5 px`
//! (row 106): the map that takes the distortion of a headset lens out of the picture, and a check of that map. With rows at
//! several wavelengths there is a map for each colour channel (row 107), which takes the colour fringe out as well.
//!
//! For each node of a grid on the panel the map says which point of the picture to show there. A display draws between the
//! nodes by straight lines (bilinear), so the check works out, at points inside every cell, how far the eye then sees the
//! picture from where it belongs. Between two rows of the distortion table the distortion is taken as a straight line: the
//! map is only as good as the table. Nothing is extended beyond the last row.

use std::io::Write;

use super::cmd::*;
use super::{fmt, names, number_and_unit, parse_measured, unit, Dim, Outcome, Row};

pub const HELP: &str = "\
wave warp: the distortion correction map of a display, computed and checked

usage:
  wave warp DISTORTION.csv, field is height, field by panel, panel 2064 x 2208 px, full field 1400 px, grid 33 x 35, max error <= 0.5 px
            [, center 1000 x 1104 px] [, inside field only] [--to map.csv] [--json]

DISTORTION.csv is a measured file: quantity,frequency,field,value,unit with rows of distortion, the field as a plain number
(1.0 is the full field) and the value in % or fraction. At least 3 rows above field 0; at field 0 it is 0.
A row with a defocus that is not 0 is refused: the map is for the picture in focus.
No map is made while a row has distortion with one or two wrong letters as its quantity (distorsion): correct the name.
field is height  the field of the table is a height, in step with a radius. It has to be written: a table against the
                 field angle is refused, because an angle read as a height gives a wrong map. The height is
                 tan(field x half angle) / tan(half angle), the half angle being the one from the lens axis to field 1.0
field by panel   the field is the radius on the panel: a point drawn at radius r is seen at r (1 + distortion)
field by view    the field is the radius that is seen: a point seen at u is drawn at u (1 + distortion)
  Which of the two is not guessed: it depends on the direction in which your lens was traced or measured.
panel            its size in pixels. center is where the lens axis meets it, else the middle.
coordinates      0 is the outer edge of the first pixel, and 2064 the outer edge of the last one of 2064. The middle of pixel number i
                 (from 0) is at i + 0.5. A renderer that puts pixel middles at whole numbers has to take 0.5 off every number of the map
full field       the radius in pixels that is field 1.0
grid             nodes across and down, 2 to 257
max error        the most that the checked points may be off, in pixels
color fringe     with rows at two wavelengths or more (a wavelength column): the most that two colours may stand apart
                 after correction, as color fringe <= 0.3 px. There is a map for each wavelength.
inside field only  accept that nodes beyond the last row of the table are left blank
--to             writes the map to a new file, only when every check passes: x_px,y_px,source_x_px,source_y_px (blank where the table does not reach);
                 with several wavelengths a pair of source columns for each, such as source_x_px_460

exit codes: 0 the map passes, 2 a file or line that cannot be read, 3 the error is over the limit, 5 it cannot be told
";

/// The distortion by field, as a fraction, from field 0 on, with straight lines between the rows.
struct Curve {
    p: Vec<(f64, f64)>,
}

impl Curve {
    fn last(&self) -> f64 {
        self.p[self.p.len() - 1].0
    }
    fn distortion(&self, f: f64) -> f64 {
        let i = self.p.iter().position(|q| q.0 >= f).unwrap_or(self.p.len() - 1).max(1);
        let (a, b) = (self.p[i - 1], self.p[i]);
        a.1 + (b.1 - a.1) * (f - a.0) / (b.0 - a.0)
    }
    /// r (1 + distortion at r).
    fn out(&self, r: f64) -> f64 {
        r * (1. + self.distortion(r))
    }
    /// True when `out` rises everywhere: else two radii share a place and there is no map.
    fn rises(&self) -> bool {
        self.p.windows(2).all(|w| {
            let slope = (w[1].1 - w[0].1) / (w[1].0 - w[0].0);
            // The rise of r (1 + a + slope (r - r0)) is linear in r, so its two ends decide.
            [w[0], w[1]].iter().all(|q| 1. + q.1 + slope * q.0 > 0.)
        })
    }
    /// The radius r with out(r) = v, for v from 0 to out(last).
    fn back(&self, v: f64) -> f64 {
        let (mut a, mut b) = (0., self.last());
        for _ in 0..60 {
            let m = (a + b) / 2.;
            if self.out(m) < v {
                a = m;
            } else {
                b = m;
            }
        }
        (a + b) / 2.
    }
}

#[derive(Clone, Copy)]
struct Panel {
    w: f64,
    h: f64,
    cx: f64,
    cy: f64,
    full: f64,
    by_view: bool,
}

impl Panel {
    /// The point of the picture that belongs on the panel pixel (x, y), or None when the table does not reach it.
    fn source(&self, c: &Curve, x: f64, y: f64) -> Option<(f64, f64)> {
        let (dx, dy) = (x - self.cx, y - self.cy);
        let r = dx.hypot(dy) / self.full;
        if r == 0. {
            return Some((self.cx, self.cy));
        }
        let most = if self.by_view { c.out(c.last()) } else { c.last() };
        if r > most * (1. + 1e-12) {
            return None;
        }
        let u = if self.by_view { c.back(r) } else { c.out(r) };
        Some((self.cx + dx * u / r, self.cy + dy * u / r))
    }
}

/// The distortion rows of one file as curves, one for each wavelength it names.
fn curves(path: &str, rows: &[Row]) -> Result<Vec<(String, Curve)>, String> {
    let mine: Vec<&Row> = rows.iter().filter(|r| r.name == "distortion").collect();
    if mine.is_empty() {
        return Err(format!("{path}: no distortion rows"));
    }
    let mut out: Vec<(String, Curve)> = vec![];
    let mut parts: Vec<&str> = mine.iter().map(|r| r.col("part").trim()).collect();
    parts.sort_unstable();
    parts.dedup();
    if parts.len() > 1 {
        return Err(format!("{path}: the rows are of more than one part; a map is for one lens, so keep one part"));
    }
    for k in ["eye", "temperature"] {
        let mut seen: Vec<&str> = mine.iter().map(|r| r.col(k).trim()).collect();
        seen.sort_unstable();
        seen.dedup();
        if seen.len() > 1 {
            return Err(format!("{path}: the rows are of more than one {k} ({}); a map is for one, so keep the rows of one", seen.iter().map(|s| if s.is_empty() { "none given" } else { *s }).collect::<Vec<_>>().join(", ")));
        }
    }
    // Out of focus the lens has another distortion.
    if let Some(r) = mine.iter().find(|r| super::out_of_focus(r)) {
        return Err(format!("{path}: line {}: the distortion was measured at a defocus of {}, and the map is for the picture in focus; keep only the rows in focus (0 mm or an empty cell)", r.line, r.col("defocus").trim()));
    }
    for r in mine {
        let w = r.col("wavelength").trim();
        let wave = if w.is_empty() { String::new() } else { super::waves::nm(w).map(|x| fmt(x)).ok_or_else(|| format!("{path}: line {}: \"{w}\" is not a wavelength with its unit", r.line))? };
        let f = r.field.as_ref().filter(|f| f.raw.is_empty() && f.v >= 0. && r.orient.is_none()).map(|f| f.v).ok_or_else(|| format!("{path}: line {}: the field of a distortion row is a plain number from 0 (1.0 is the full field), with no orientation", r.line))?;
        let d = match unit(r.unit.trim()) {
            Some((Dim::Percent, k)) => r.value * k / 100.,
            _ => return Err(format!("{path}: line {}: distortion needs its unit, % or fraction", r.line)),
        };
        if !(d.abs() < 1.) {
            return Err(format!("{path}: line {}: a distortion of {} % is not possible here", r.line, fmt(d * 100.)));
        }
        if f == 0. && d != 0. {
            return Err(format!("{path}: line {}: at field 0 the distortion is 0", r.line));
        }
        let at = match out.iter().position(|c| c.0 == wave) {
            Some(i) => i,
            None => {
                out.push((wave, Curve { p: vec![(0., 0.)] }));
                out.len() - 1
            }
        };
        if f > 0. {
            if out[at].1.p.iter().any(|q| q.0 == f) {
                return Err(format!("{path}: line {}: field {} is given twice", r.line, fmt(f)));
            }
            out[at].1.p.push((f, d));
        }
    }
    if out.len() > 1 && out.iter().any(|c| c.0.is_empty()) {
        return Err(format!("{path}: some distortion rows name a wavelength and some do not"));
    }
    for (w, c) in &mut out {
        c.p.sort_by(|a, b| a.0.total_cmp(&b.0));
        let name = if w.is_empty() { String::new() } else { format!(" at {w} nm") };
        if c.p.len() < 4 {
            return Err(format!("{path}: the distortion{name} has {} rows above field 0; at least 3 are needed", c.p.len() - 1));
        }
        // Between two rows the curve is a straight line. Over rows that the table lost that is a guess, and the map would be cut from it.
        let fields: Vec<f64> = c.p.iter().map(|q| q.0).collect();
        if let Some(h) = quarter_report::gaps::in_sweep(&fields, 0., c.last()) {
            return Err(format!("{path}: the distortion{name} has no row between field {} and {}, where the table has one every {}; a map across that part would be a guess", fmt(h.from), fmt(h.to), fmt(h.usual)));
        }
        if !c.rises() {
            return Err(format!("{path}: the distortion{name} folds the picture over itself, so there is no map; check the values and their unit"));
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(out)
}

/// "2064 x 2208 px".
fn two(words: &str) -> Option<(f64, f64)> {
    let w: Vec<&str> = words.split_whitespace().collect();
    let (a, b) = match w.as_slice() {
        [a, x, b] if *x == "x" => (a, b),
        [a, x, b, u] if *x == "x" && *u == "px" => (a, b),
        _ => return None,
    };
    Some((a.parse().ok().filter(|v: &f64| v.is_finite())?, b.parse().ok().filter(|v: &f64| v.is_finite())?))
}

/// One number with "px".
fn pixels(words: &str) -> Option<f64> {
    number_and_unit(words).filter(|(v, u)| u == "px" && *v > 0.).map(|x| x.0)
}

struct Plan {
    panel: Panel,
    nx: usize,
    ny: usize,
    limit: f64,
    fringe: Option<f64>,
    inside: bool,
}

fn plan(cells: &[&str]) -> Result<Plan, String> {
    let (mut by, mut size, mut centre, mut full, mut grid, mut lim, mut inside) = (None, None, None, None, None, None, false);
    let (mut fringe, mut height) = (None, false);
    for cell in cells {
        // Not `norm`: a minus sign is kept, so that -5 is refused and not read as 5.
        let low = cell.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ");
        let twice = |was: bool| if was { Err(format!("\"{cell}\": given twice")) } else { Ok(()) };
        if let Some(v) = low.strip_prefix("field is ") {
            twice(height)?;
            match v {
                "height" => height = true,
                "angle" => return Err(format!("\"{cell}\": a table against the field angle is not read. Give the field as a height: tan(field x half angle) / tan(half angle), where the half angle is the one from the lens axis to field 1.0 (30 deg for a full field of view of 60 deg)")),
                _ => return Err(format!("\"{cell}\": write field is height")),
            }
        } else if let Some(v) = low.strip_prefix("field by ") {
            twice(by.is_some())?;
            by = Some(match v {
                "panel" => false,
                "view" => true,
                _ => return Err(format!("\"{cell}\": write field by panel or field by view")),
            });
        } else if let Some(v) = low.strip_prefix("panel ") {
            twice(size.is_some())?;
            size = Some(two(v).filter(|s| (2. ..=16384.).contains(&s.0) && (2. ..=16384.).contains(&s.1)).ok_or_else(|| format!("\"{cell}\": write panel 2064 x 2208 px"))?);
        } else if let Some(v) = low.strip_prefix("centre ").or_else(|| low.strip_prefix("center ")) {
            twice(centre.is_some())?;
            centre = Some(two(v).ok_or_else(|| format!("\"{cell}\": write center 1032 x 1104 px"))?);
        } else if let Some(v) = low.strip_prefix("full field ") {
            twice(full.is_some())?;
            full = Some(pixels(v).ok_or_else(|| format!("\"{cell}\": write full field 1400 px"))?);
        } else if let Some(v) = low.strip_prefix("grid ") {
            twice(grid.is_some())?;
            let whole = |x: f64| (x.fract() == 0. && (2. ..=257.).contains(&x)).then_some(x as usize);
            grid = Some(two(v).and_then(|(a, b)| Some((whole(a)?, whole(b)?))).ok_or_else(|| format!("\"{cell}\": write grid 33 x 35, each from 2 to 257"))?);
        } else if low == "inside field only" {
            inside = true;
        } else {
            let l = super::cmd::limit(cell)?;
            let colour = l.name == "colour fringe" || l.name == "color fringe";
            if !(colour || l.name == "max error") || l.op != Op::Le || l.unit != "px" || !(l.value > 0.) {
                return Err(format!("\"{cell}\" is not an input of warp; see: wave warp --help"));
            }
            let slot = if colour { &mut fringe } else { &mut lim };
            twice(slot.is_some())?;
            *slot = Some(l.value);
        }
    }
    let (Some(by_view), Some((w, h)), Some(full), Some((nx, ny)), Some(limit)) = (by, size, full, grid, lim) else {
        return Err("warp needs field by panel or view, panel, full field, grid and max error <= a number of px".into());
    };
    if !height {
        return Err("say what the field of the table is: field is height (a table against the field angle is not read)".into());
    }
    let (cx, cy) = centre.unwrap_or((w / 2., h / 2.));
    if !((0. ..=w).contains(&cx) && (0. ..=h).contains(&cy)) {
        return Err("the center is outside the panel".into());
    }
    Ok(Plan { panel: Panel { w, h, cx, cy, full, by_view }, nx, ny, limit, fringe, inside })
}

/// The map of one curve: for each node, row by row, the source point.
fn nodes(p: &Plan, c: &Curve) -> Vec<Option<(f64, f64)>> {
    let mut out = vec![];
    for j in 0..p.ny {
        for i in 0..p.nx {
            let (x, y) = (p.panel.w * i as f64 / (p.nx - 1) as f64, p.panel.h * j as f64 / (p.ny - 1) as f64);
            out.push(p.panel.source(c, x, y));
        }
    }
    out
}

/// What the check of the maps found, over points inside every cell.
struct Found {
    /// For each wavelength the largest distance between the straight-line map and the curve.
    worst: Vec<Option<f64>>,
    /// For each wavelength the cells with a blank node, which were not checked.
    blank: Vec<usize>,
    /// The largest distance between two colours without the maps, and with them.
    before: Option<f64>,
    after: Option<f64>,
}

/// The largest distance between any two of the points.
fn apart(p: &[(f64, f64)]) -> f64 {
    let mut most: f64 = 0.;
    for (i, a) in p.iter().enumerate() {
        for b in &p[i + 1..] {
            most = most.max((a.0 - b.0).hypot(a.1 - b.1));
        }
    }
    most
}

fn check_map(p: &Plan, curves: &[(String, Curve)], maps: &[Vec<Option<(f64, f64)>>]) -> Found {
    let n = curves.len();
    let mut found = Found { worst: vec![None; n], blank: vec![0; n], before: None, after: None };
    let larger = |was: Option<f64>, x: f64| Some(was.map_or(x, |w| w.max(x)));
    for j in 0..p.ny - 1 {
        for i in 0..p.nx - 1 {
            let k = j * p.nx + i;
            let cell: Vec<Option<[(f64, f64); 4]>> = maps.iter().map(|m| -> Option<[(f64, f64); 4]> { Some([m[k]?, m[k + 1]?, m[k + p.nx]?, m[k + p.nx + 1]?]) }).collect();
            for (c, q) in cell.iter().enumerate() {
                if q.is_none() {
                    found.blank[c] += 1;
                }
            }
            for sj in 0..=4 {
                for si in 0..=4 {
                    let (s, t) = (f64::from(si) / 4., f64::from(sj) / 4.);
                    let x = p.panel.w * (i as f64 + s) / (p.nx - 1) as f64;
                    let y = p.panel.h * (j as f64 + t) / (p.ny - 1) as f64;
                    // Where the eye sees this pixel in each colour, and how far that is from the picture point drawn there.
                    let (mut seen, mut off) = (vec![], vec![]);
                    for (c, q) in cell.iter().enumerate() {
                        let (Some([a, b, d, e]), Some(want)) = (q, p.panel.source(&curves[c].1, x, y)) else { continue };
                        let mix_x = (a.0 * (1. - s) + b.0 * s) * (1. - t) + (d.0 * (1. - s) + e.0 * s) * t;
                        let mix_y = (a.1 * (1. - s) + b.1 * s) * (1. - t) + (d.1 * (1. - s) + e.1 * s) * t;
                        let miss = (want.0 - mix_x, want.1 - mix_y);
                        found.worst[c] = larger(found.worst[c], miss.0.hypot(miss.1));
                        seen.push(want);
                        off.push(miss);
                    }
                    if n > 1 && seen.len() == n {
                        found.before = larger(found.before, apart(&seen));
                        found.after = larger(found.after, apart(&off));
                    }
                }
            }
        }
    }
    found
}

pub fn run(args: &[String]) -> Outcome {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        return Outcome { stdout: HELP.into(), ..Outcome::default() };
    }
    let (mut to, mut json, mut words) = (None, false, vec![]);
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--json" => json = true,
            "--to" => {
                i += 1;
                match args.get(i) {
                    Some(p) if to.is_none() && p.to_lowercase().ends_with(".csv") => to = Some(p.clone()),
                    _ => return bad("--to takes one new file name ending in .csv"),
                }
            }
            x if x.starts_with("--") => return bad(&format!("unknown option {x}; warp takes --to and --json")),
            x => words.push(x),
        }
        i += 1;
    }
    let Some((path, rest)) = words.split_first() else { return bad("warp needs the distortion file; see: wave warp --help") };
    let path = path.trim_end_matches(',');
    let joined = rest.join(" ");
    let p = match plan(&cells(&joined)) {
        Ok(p) => p,
        Err(e) => return bad(&e),
    };
    let rows = match read_text(path).and_then(|t| parse_measured(&t).map_err(|e| format!("{path}: {e}"))) {
        Ok(r) => r,
        Err(e) => return bad(&e),
    };
    if let Some(r) = rows.iter().find(|r| r.cut) {
        return finish("No map was made.", &[], &[Item::nc("whole file", format!("line {} has no line end, so the file may be cut; add a line end if it is whole", r.line))], json);
    }
    // A row of the table with a misspelled name would be left out of the curve.
    if let Some((_, _, told)) = names::close(&rows, &base(path)).into_iter().find(|n| n.1.iter().any(|q| q == "distortion")) {
        return finish("No map was made.", &[], &[Item::nc("distortion", told)], json);
    }
    let all = match curves(path, &rows) {
        Ok(c) => c,
        Err(e) => return bad(&e),
    };
    if p.fringe.is_some() && all.len() < 2 {
        return bad(&format!("{path}: a color fringe needs distortion rows at two wavelengths or more, in a wavelength column"));
    }
    let maps: Vec<Vec<Option<(f64, f64)>>> = all.iter().map(|c| nodes(&p, &c.1)).collect();
    let found = check_map(&p, &all, &maps);
    let mut items = vec![];
    let judged = |what: &str, value: Option<f64>, limit: f64, blank: usize| match value {
        None => Item::nc(what, "no cell of the grid has all four nodes inside the table, so nothing was checked".into()),
        Some(w) => {
            let text = format!("{} px against <= {} px", fmt(w), fmt(limit));
            if !Op::Le.holds(w, limit) {
                Item::new(what, V::Fail, text)
            } else if blank > 0 && !p.inside {
                Item::nc(what, format!("{text} where it was checked; {blank} cell(s) reach beyond the last row of the table. Give distortion rows out to the corners, or write inside field only"))
            } else {
                Item::new(what, V::Pass, text)
            }
        }
    };
    for (k, (wave, _)) in all.iter().enumerate() {
        let what = if all.len() == 1 { "max error".to_string() } else { format!("max error at {wave} nm") };
        items.push(judged(&what, found.worst[k], p.limit, found.blank[k]));
    }
    if let Some(limit) = p.fringe {
        items.push(judged("color fringe", found.after, limit, found.blank.iter().copied().max().unwrap_or(0)));
    }
    let blank_nodes = (0..p.nx * p.ny).filter(|k| maps.iter().any(|m| m[*k].is_none())).count();
    let mut notes = vec!["Between two rows of the table the distortion is assumed to be a straight line; the check does not see the error of the table itself.".to_string()];
    notes.push("Coordinates count from the outer edge of the first pixel (0): the middle of pixel number i is at i + 0.5. For a renderer that puts pixel middles at whole numbers, take 0.5 off every number.".to_string());
    if let (Some(before), Some(after)) = (found.before, found.after) {
        notes.push(format!("Color fringe without the maps {} px, with them {} px.", fmt(before), fmt(after)));
    }
    if blank_nodes > 0 {
        notes.push(format!("{blank_nodes} node(s) lie beyond the last row of the table and are blank."));
    }
    let passed = items.iter().all(|i| i.v == V::Pass);
    if to.is_some() && !passed {
        notes.push("No map was written: a check did not pass.".to_string());
    }
    if let Some(to) = to.filter(|_| passed) {
        let mut text = String::from("x_px,y_px");
        for (wave, _) in &all {
            let at = if all.len() == 1 { String::new() } else { format!("_{wave}") };
            text.push_str(&format!(",source_x_px{at},source_y_px{at}"));
        }
        text.push('\n');
        for j in 0..p.ny {
            for i in 0..p.nx {
                text.push_str(&format!("{},{}", fmt(p.panel.w * i as f64 / (p.nx - 1) as f64), fmt(p.panel.h * j as f64 / (p.ny - 1) as f64)));
                for m in &maps {
                    match m[j * p.nx + i] {
                        Some((x, y)) => text.push_str(&format!(",{},{}", fmt(x), fmt(y))),
                        None => text.push_str(",,"),
                    }
                }
                text.push('\n');
            }
        }
        // create_new: a file that is there is never written over.
        if let Err(e) = std::fs::OpenOptions::new().write(true).create_new(true).open(&to).and_then(|mut f| f.write_all(text.as_bytes())) {
            return bad(&format!("{to} could not be written: {e}"));
        }
        notes.push(format!("The map is in {to}."));
    }
    finish(&format!("Correction map of {} x {} nodes for a panel of {} x {} px.", p.nx, p.ny, fmt(p.panel.w), fmt(p.panel.h)), &notes, &items, json)
}
