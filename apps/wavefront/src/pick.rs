//! `wave glasses CATALOGUE.csv, nd >= 1.5, vd >= 60, cost <= 3` (row 42) and `wave sensors SENSORS.csv, pixel <= 3.45 um,
//! qe >= 60 %, read noise <= 2 e` (row 98): choose a part from a table that the person brings. No catalogue is built in.
//!
//! A part MEETS only when every limit is held by a number in its row. A part that misses one limit is OUT. A part with a blank cell
//! for a limit, and no limit missed, is Not checked: it is never chosen and never thrown out.

use super::cmd::*;
use super::tab;
use super::{fmt, norm, Outcome};

pub const GLASSES: &str = "\
wave glasses: pick glasses from your own catalogue table by index, dispersion and cost

usage:
  wave glasses CATALOGUE.csv, nd >= 1.5, nd <= 1.6, vd >= 60, cost <= 3 [, sort cost] [--json]

CATALOGUE.csv has the heading glass,nd,vd,cost (cost in your own money or as a factor; it may be blank when unknown).
Other columns are not judged, and the answer names them. The list is in the order of cost, the cheapest first, unless you
write sort nd, sort vd or sort vd down.

exit codes: 0 the choice is whole, 2 a file or line that cannot be read, 3 no glass meets the limits, 5 a glass is not checked
";

pub const SENSORS: &str = "\
wave sensors: pick an image sensor from your own table by pixel size, format, quantum efficiency and noise

usage:
  wave sensors SENSORS.csv, pixel <= 3.45 um, diagonal >= 6 mm, qe >= 60 %, read noise <= 2 e [, sort read noise] [--json]

SENSORS.csv has the heading sensor,pixel_um,diagonal_mm,qe_percent,read_noise_e and may have full_well_e,width_px,height_px
(limits: full well >= 10000 e, width >= 1920 px, height >= 1080 px). Take qe at one wavelength for every row: the table is
compared as it stands. Other columns are not judged, and the answer names them.

exit codes: 0 the choice is whole, 2 a file or line that cannot be read, 3 no sensor meets the limits, 5 a sensor is not checked
";

/// The name in a limit, the column, the unit that the limit must carry, and the lowest and highest a cell can be.
type Col = (&'static str, &'static str, &'static str, f64, f64);

const GLASS_COLS: &[Col] = &[("nd", "nd", "", 1.0, 5.0), ("vd", "vd", "", 1.0, 200.0), ("cost", "cost", "", 0.0, 1e12)];
const SENSOR_COLS: &[Col] = &[
    ("pixel", "pixel_um", "um", 0.05, 1000.0),
    ("diagonal", "diagonal_mm", "mm", 0.1, 1000.0),
    ("qe", "qe_percent", "%", 0.0, 100.0),
    ("read noise", "read_noise_e", "e", 0.0, 1e6),
    ("full well", "full_well_e", "e", 1.0, 1e9),
    ("width", "width_px", "px", 1.0, 1e6),
    ("height", "height_px", "px", 1.0, 1e6),
];

pub fn glasses(args: &[String]) -> Outcome {
    pick("glasses", GLASSES, "glass", GLASS_COLS, &["nd", "vd", "cost"], Some("cost"), args)
}

pub fn sensors(args: &[String]) -> Outcome {
    pick("sensors", SENSORS, "sensor", SENSOR_COLS, &["pixel_um", "diagonal_mm", "qe_percent", "read_noise_e"], None, args)
}

struct Part {
    name: String,
    values: Vec<Option<f64>>,
}

fn pick(verb: &str, help: &str, name_col: &str, cols: &[Col], needed: &[&str], default_sort: Option<&str>, args: &[String]) -> Outcome {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        return Outcome { stdout: help.into(), ..Outcome::default() };
    }
    let cli = match parse(verb, args, 1) {
        Ok(c) => c,
        Err(e) => return bad(&e),
    };
    // The limits, and the order.
    let mut limits: Vec<(usize, Op, f64)> = vec![];
    let mut sort: Option<(usize, bool)> = default_sort.and_then(|d| cols.iter().position(|c| c.1 == d)).map(|i| (i, false));
    for line in &cli.lines {
        for cell in cells(line) {
            let n = norm(cell);
            if let Some(rest) = n.strip_prefix("sort ") {
                let (what, down) = match rest.strip_suffix(" down") {
                    Some(w) => (w, true),
                    None => (rest, false),
                };
                match cols.iter().position(|c| c.0 == what) {
                    Some(i) => sort = Some((i, down)),
                    None => return bad(&format!("\"{cell}\": there is no column \"{what}\" to sort by")),
                }
                continue;
            }
            let l = match limit(cell) {
                Ok(l) => l,
                Err(e) => return bad(&e),
            };
            let Some(i) = cols.iter().position(|c| c.0 == l.name) else {
                return bad(&format!("\"{}\" is not a quantity of {verb}: {}", l.name, cols.iter().map(|c| c.0).collect::<Vec<_>>().join(", ")));
            };
            if l.unit.to_lowercase() != cols[i].2 {
                let want = if cols[i].2.is_empty() { "no unit".to_string() } else { format!("the unit {}", cols[i].2) };
                return bad(&format!("\"{cell}\": {} takes {want}", cols[i].0));
            }
            if limits.iter().any(|o| o.0 == i && o.1 == l.op) {
                return bad(&format!("\"{cell}\": this limit is given twice"));
            }
            limits.push((i, l.op, l.value));
        }
    }
    if limits.is_empty() {
        return bad(&format!("{verb} needs at least one limit; see: wave {verb} --help"));
    }
    let path = &cli.files[0];
    let table = match read_text(path).and_then(|t| tab::read(path, &t)) {
        Ok(t) => t,
        Err(e) => return bad(&e),
    };
    for (k, h) in table.head.iter().enumerate() {
        if !h.is_empty() && table.head[..k].contains(h) {
            return bad(&format!("{path}: the column \"{h}\" stands twice"));
        }
    }
    let pos = |h: &str| table.head.iter().position(|c| c == h);
    let Some(at_name) = pos(name_col) else { return bad(&format!("{path}: the heading has no {name_col} column")) };
    for n in needed {
        if pos(n).is_none() {
            return bad(&format!("{path}: the heading has no {n} column"));
        }
    }
    for l in &limits {
        if pos(cols[l.0].1).is_none() {
            return bad(&format!("{path}: a limit on {} needs the column {}", cols[l.0].0, cols[l.0].1));
        }
    }
    let other: Vec<&str> = table.head.iter().map(String::as_str).filter(|h| *h != name_col && !cols.iter().any(|c| c.1 == *h)).map(|h| if h.is_empty() { "one with no name" } else { h }).collect();
    let mut parts: Vec<Part> = vec![];
    for (n, row) in &table.rows {
        let name = row[at_name].clone();
        if name.is_empty() {
            return bad(&format!("{path}: line {n}: the {name_col} has no name"));
        }
        if parts.iter().any(|p| p.name.eq_ignore_ascii_case(&name)) {
            return bad(&format!("{path}: line {n}: \"{name}\" is in the table twice"));
        }
        let mut values = vec![];
        for c in cols {
            let v = match pos(c.1) {
                Some(i) if !row[i].is_empty() => match tab::num(path, *n, c.1, &row[i]) {
                    Ok(v) if v >= c.3 && v <= c.4 => Some(v),
                    Ok(v) => return bad(&format!("{path}: line {n}: {} of {} is outside {} .. {}", c.1, fmt(v), fmt(c.3), fmt(c.4))),
                    Err(e) => return bad(&e),
                },
                _ => None,
            };
            values.push(v);
        }
        parts.push(Part { name, values });
    }
    if parts.is_empty() {
        return bad(&format!("{path}: no parts in the table"));
    }
    if let Some((i, down)) = sort {
        // A part without the number comes last, whichever way the order goes.
        parts.sort_by(|a, b| match (a.values[i], b.values[i]) {
            (Some(x), Some(y)) => {
                if down {
                    y.total_cmp(&x)
                } else {
                    x.total_cmp(&y)
                }
            }
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => std::cmp::Ordering::Equal,
        });
    }
    let mut items = vec![];
    let (mut meet, mut open, mut first) = (0, 0, None);
    for p in &parts {
        let (mut missed, mut blank) = (vec![], vec![]);
        for &(i, op, lim) in &limits {
            match p.values[i] {
                None => blank.push(cols[i].0.to_string()),
                Some(v) if !op.holds(v, lim) => missed.push(format!("{} {} is not {} {}", cols[i].0, fmt(v), op.sign(), fmt(lim))),
                Some(_) => {}
            }
        }
        let shown: Vec<String> = cols.iter().zip(&p.values).filter_map(|(c, v)| v.map(|v| format!("{} {} {}", c.0, fmt(v), c.2).trim_end().to_string())).collect();
        if !missed.is_empty() {
            items.push(Item::tagged("OUT", &p.name, V::Pass, missed.join("; ")));
        } else if !blank.is_empty() {
            open += 1;
            items.push(Item::nc(&p.name, format!("the table has no {} for it", blank.join(", "))));
        } else {
            meet += 1;
            if first.is_none() {
                first = Some(p.name.clone());
            }
            items.push(Item::tagged("MEETS", &p.name, V::Pass, shown.join(", ")));
        }
    }
    // A row that was cut off may be the one that meets: then nothing is said about the whole table.
    if meet == 0 && open == 0 && !table.dropped {
        items.push(Item::new("choice", V::Fail, "no part in the table meets every limit".into()));
    }
    if table.dropped {
        items.push(lost("parts"));
    }
    let mut notes = vec![];
    if let Some(f) = first {
        notes.push(format!("First in the order that meets every limit: {f}."));
    }
    if !other.is_empty() {
        notes.push(format!("Columns that were not judged: {}.", other.join(", ")));
    }
    finish(&format!("{meet} of {} meet every limit, {open} not checked. The numbers are those of your table.", parts.len()), &notes, &items, cli.json)
}
