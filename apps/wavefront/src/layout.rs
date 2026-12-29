//! `wave check SPEC.csv TABLE.txt --layout LAYOUT.txt`: a table as a bench writes it, with one row for each frequency and one
//! column for each field. A person says once, in a small text file, what each column is.
//!
//! The danger here is a number at the wrong point. So a column is found by the exact text of its heading and never by its
//! place, every column has to be named, no heading is given a meaning by Wave, and the report lists near its top which column
//! became which point. The rows go through `row_of`, as those of a measured file do, and every rule of `check` holds for them.

use std::collections::{BTreeMap, BTreeSet};

use quarter_report::{Answer, Cell, Part, Report, Table, Verdict};

use super::{bright, eye_of, judged_from, lateral_alias, may_be_cut, norm, orient_word, out_of_focus, own, row_of, same, same_spot, unit, Dim, Orient, Req, Row, Val};

/// Cells that say that there is no number. A number of 9.9E37 or more is one too: instruments write it for an overload.
const GAPS: [&str; 8] = ["", "-", "--", "---", "n/a", "na", "nan", "ovld"];
const OVERLOAD: f64 = 9.9e37;

/// What a column may say beside its quantity, field, orientation and unit. These are the extra columns of a measured file.
const EXTRA: [&str; 6] = ["wavelength", "temperature", "radius", "ray", "eye", "defocus"];

/// Every quantity that `check` reads from a row, as `own::canon` spells it. A name that is not here would be a quantity of its
/// own that no requirement asks for, so a layout with it is refused, and `names` looks at it in a measured file. "tolerance NAME"
/// is read too.
pub(super) const QUANTITIES: &[&str] = &[
    "mtf", "distortion", "lateral color", "relative illumination", "luminance", "illuminance", "luminous intensity", "luminous flux",
    "eyebox width", "eyebox height", "eye relief", "field of view horizontal", "field of view vertical", "field of view diagonal",
    "half field of view horizontal", "half field of view vertical", "half field of view diagonal", "pixels per degree",
    "chromaticity x", "chromaticity y", "chromaticity u'", "chromaticity v'", "wavefront error rms", "wavefront error peak to valley", "strehl ratio",
    "f number", "focal length", "total track", "outer diameter", "mass", "shortest wavelength", "longest wavelength",
    "contrast ratio", "white luminance", "black luminance", "ghost level", "ghost luminance", "image luminance", "stray light",
    "lens chief ray angle", "sensor chief ray angle", "pixel crosstalk", "waveguide efficiency", "input flux", "diattenuation", "retardance",
    "seidel spherical", "seidel coma", "seidel astigmatism", "seidel field curvature", "seidel distortion",
    "encircled energy", "field curvature", "focus position", "through focus mtf", "chief ray height",
    "spot x", "spot y", "chief ray x", "chief ray y", "vertical alignment", "rotation alignment",
];

/// A quantity of a spec line that is calculated from rows of different names. A column of its own is never read.
pub(super) fn calculated_from(name: &str) -> Option<&'static str> {
    Some(match name {
        "white point" | "colour uniformity" | "colour temperature" => "chromaticity x and chromaticity y",
        "luminance uniformity" => "the luminance of each point",
        "illuminance uniformity" => "the illuminance of each point",
        "spot rms radius" => "spot x and spot y of each ray",
        "chromatic aberration" => "chief ray height or focus position",
        "astigmatism" => "field curvature, tangential and sagittal",
        "best focus" | "depth of focus" => "through focus mtf",
        "focus shift" => "focus position",
        "binocular alignment" => "vertical alignment or rotation alignment of each eye",
        "chief ray angle mismatch" => "lens chief ray angle and sensor chief ray angle",
        _ => return None,
    })
}

/// The first heading of the table of columns in the report, by which `lines` finds it again.
const HEAD: &str = "Heading in the table";

const NAMES: &str = "separator, decimal, heading starts with, frequency column, column \"HEADING\", part column, not used";

const ZERO: &str = "the table has zero bytes in it, so it is not plain text. A file in UTF-16 is read only with the mark at its start. Export it as UTF-8";

/// One line `column "HEADING" = ...`.
#[derive(Debug)]
struct Column {
    heading: String,
    quantity: String,
    field: String,
    unit: String,
    orientation: String,
    extra: Vec<(String, String)>,
    /// The layout says that the value is written once and that the empty cells of the column are no missing reading.
    once: bool,
}

impl Column {
    /// The column at one row of the table, made from its cells by the same function as a row of a measured file.
    fn row(&self, n: usize, value: &str, frequency: &str, part: Option<&str>) -> Result<Row, String> {
        let mut extra = self.extra.clone();
        extra.extend(part.map(|p| ("part".to_string(), p.to_string())));
        row_of(
            n,
            |k| match k {
                "quantity" => self.quantity.as_str(),
                "value" => value,
                "frequency" => frequency,
                "field" => self.field.as_str(),
                "unit" => self.unit.as_str(),
                "orientation" => self.orientation.as_str(),
                _ => "",
            },
            extra,
        )
    }
}

#[derive(Debug)]
pub(super) struct Layout {
    separator: char,
    /// True for a decimal comma.
    comma: bool,
    starts: String,
    /// The heading of the column with the frequency, and its unit.
    frequency: Option<(String, String)>,
    part: Option<String>,
    columns: Vec<Column>,
    unused: Vec<String>,
}

/// A cell of a used column that has no number. Its row has the point, and the value in it is never read.
#[derive(Debug)]
pub(super) struct Gap {
    pub row: Row,
    heading: String,
    /// Where the column is in the table, counted from 0.
    column: usize,
    said: String,
    /// Its part has no number in any cell, so no row would judge that part.
    lone: bool,
    /// What to do about it in the layout, as a sentence to add. Often empty.
    tip: String,
}

#[derive(Debug)]
pub(super) struct Read {
    pub rows: Vec<Row>,
    pub gaps: Vec<Gap>,
    /// How many rows of the table were read.
    pub lines: usize,
    /// Each column in the order of the table, and what it was read as.
    columns: Vec<(String, String)>,
}

// ---------------------------------------------------------------- the layout file

/// Without the pair of quotes around it, when it has one.
fn unquote(s: &str) -> &str {
    let s = s.trim();
    s.strip_prefix('"').and_then(|r| r.strip_suffix('"')).map_or(s, str::trim)
}

/// Names with commas between. A name that has a comma in it is written in quotes.
fn items(s: &str) -> Vec<String> {
    let (mut out, mut one, mut inside) = (vec![], String::new(), false);
    for c in s.chars() {
        if c == ',' && !inside {
            out.push(unquote(&one).to_string());
            one.clear();
            continue;
        }
        if c == '"' {
            inside = !inside;
        }
        one.push(c);
    }
    out.push(unquote(&one).to_string());
    out
}

/// Puts a value in its place, once.
fn once<T>(place: &mut Option<T>, value: T, n: usize, key: &str) -> Result<(), String> {
    if place.is_some() {
        return Err(format!("line {n}: \"{key}\" is given twice"));
    }
    *place = Some(value);
    Ok(())
}

/// How many letters have to be put in, taken out or changed to make one word of the other.
pub(super) fn edits(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut corner = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let changed = corner + usize::from(x != *y);
            corner = row[j + 1];
            row[j + 1] = changed.min(row[j] + 1).min(corner + 1);
        }
    }
    row[b.len()]
}

/// The names of quantities that come nearest to a word that is none, nearest first. Empty when none is near.
pub(super) fn nearest(name: &str) -> Vec<String> {
    let within = |long: &str, short: &str| format!(" {long} ").contains(&format!(" {short} "));
    let far = (name.chars().count() / 3).max(2);
    let mut near: Vec<(usize, String)> = QUANTITIES
        .iter()
        .map(|q| (if within(q, name) || within(name, q) { 1 } else { edits(name, q) }, q.to_string()))
        .collect();
    let (first, rest) = name.split_once(' ').unwrap_or((name, "NAME"));
    near.push((edits(first, "tolerance"), format!("tolerance {rest}")));
    near.retain(|n| n.0 <= far);
    near.sort_by_key(|n| n.0);
    near.into_iter().take(3).map(|n| n.1).collect()
}

/// Why this is no quantity of a column, when it is none.
fn not_a_quantity(typed: &str, heading: &str) -> Option<String> {
    let name = own::canon(lateral_alias(norm(typed)));
    if name.is_empty() || name.starts_with("tolerance ") || QUANTITIES.contains(&name.as_str()) {
        return None;
    }
    let leave = format!("To leave the column out, write: column \"{heading}\" = not used");
    if let Some(from) = calculated_from(&name) {
        return Some(format!("\"{typed}\" is calculated from {from}, and a column of its own is not read. {leave}"));
    }
    let near = nearest(&name);
    let names = if near.is_empty() {
        format!("The names are: {}, tolerance NAME", QUANTITIES.join(", "))
    } else {
        format!("The nearest names are: {}", near.join(", "))
    };
    Some(format!("the quantity \"{typed}\" of the column \"{heading}\" is not recognized. {names}. {leave}"))
}

/// The cell without the word once, when that word stands behind something else and not behind a comma: `unit % once`. It would be
/// read as a part of the unit.
fn before_once(cell: &str) -> Option<&str> {
    let at = cell.len().checked_sub("once".len())?;
    let (rest, word) = (cell.get(..at)?, cell.get(at..)?);
    let apart = rest.ends_with(|c: char| c.is_whitespace() || c == '%' || c == ';');
    let rest = rest.trim_end_matches(|c: char| c.is_whitespace() || c == ';');
    (word.eq_ignore_ascii_case("once") && apart && !rest.is_empty()).then_some(rest)
}

/// What `column "HEADING" = MEANING` says. The errors name the line.
fn column(n: usize, heading: &str, meaning: &str) -> Result<Column, String> {
    let bad = |m: String| format!("line {n}: {m}");
    if meaning.is_empty() {
        return Err(bad(format!("the column \"{heading}\" has no meaning yet. Write what it is, such as: mtf, field 0.7, tangential. To leave the column out, write: column \"{heading}\" = not used. For the frequency or the part, delete this line and name the column after \"frequency column\" or \"part column\"")));
    }
    let mut cells = meaning.split(',').map(str::trim);
    let quantity = cells.next().unwrap_or_default().to_string();
    if matches!(orient_word(&quantity), Ok(Some(_))) || quantity.strip_prefix("field ").is_some_and(|r| Val::parse(r).is_some()) {
        return Err(bad(format!("the meaning of \"{heading}\" starts with \"{quantity}\". The quantity comes first, such as: mtf, field 0.7, tangential")));
    }
    if norm(&quantity) == "not used" {
        return Err(bad(format!("\"not used\" is written alone: column \"{heading}\" = not used")));
    }
    // The name of a tolerance is free, so it may end in any word.
    let named = usize::from(norm(&quantity).starts_with("tolerance "));
    if let Some((cell, rest)) = meaning.split(',').map(str::trim).skip(named).find_map(|c| before_once(c).map(|r| (c, r))) {
        return Err(bad(format!("\"{cell}\" has no comma before the word once. Write: {rest}, once")));
    }
    if let Some(why) = not_a_quantity(&quantity, heading) {
        return Err(bad(why));
    }
    let mut c = Column { heading: heading.to_string(), quantity, field: String::new(), unit: String::new(), orientation: String::new(), extra: vec![], once: false };
    for cell in cells {
        let (word, rest) = cell.split_once(char::is_whitespace).map_or((cell, ""), |(a, b)| (a, b.trim()));
        let word = word.to_lowercase();
        if matches!(orient_word(cell), Ok(Some(_))) {
            if !c.orientation.is_empty() {
                return Err(bad(format!("the column \"{heading}\" has two orientations")));
            }
            c.orientation = cell.to_string();
        } else if cell.eq_ignore_ascii_case("once") {
            c.once = true;
        } else if rest.is_empty() || !(matches!(word.as_str(), "field" | "point" | "unit") || EXTRA.contains(&word.as_str())) {
            return Err(bad(format!("\"{cell}\" is not recognized. After the quantity write field 0.7 or point P3, tangential or sagittal, the unit, such as unit %, and once for a value that is written once")));
        } else if word == "point" && bright::label(rest).is_none() {
            return Err(bad(format!("\"{cell}\": the name of a point starts with a letter, such as point P3. A number is written field 0.7")));
        } else if EXTRA.contains(&word.as_str()) {
            if c.extra.iter().any(|e| e.0 == word) {
                return Err(bad(format!("the column \"{heading}\" has {word} twice")));
            }
            c.extra.push((word, rest.to_string()));
        } else {
            let place = if word == "unit" { &mut c.unit } else { &mut c.field };
            if !place.is_empty() {
                return Err(bad(format!("the column \"{heading}\" has {word} twice")));
            }
            *place = rest.to_string();
        }
    }
    // The point is read once here, so that a mistake in it is reported with its line in the layout and not with a line of the table.
    let like = c.row(n, "0", "", None)?;
    if c.once && like.name.contains("mtf") {
        return Err(bad(format!("the column \"{heading}\" is an MTF and says once. That word is for a value that does not depend on the frequency, such as a distortion")));
    }
    if let Some(f) = like.field.as_ref().filter(|f| !f.known()) {
        return Err(bad(format!("the unit \"{}\" of the field is not recognized", f.raw)));
    }
    if !like.col("defocus").is_empty() && Val::parse(like.col("defocus")).is_none() {
        return Err(bad(format!("the defocus \"{}\" is not a number with its unit, such as defocus 0.05 mm", like.col("defocus"))));
    }
    if !like.col("eye").is_empty() && eye_of(&like).is_none() {
        return Err(bad(format!("the eye \"{}\" is not recognized. Write eye left or eye right", like.col("eye"))));
    }
    Ok(c)
}

pub(super) fn parse(text: &str) -> Result<Layout, String> {
    let (mut separator, mut comma, mut starts, mut frequency, mut part) = (None::<char>, None::<bool>, None::<String>, None::<(String, String)>, None::<String>);
    let (mut columns, mut unused) = (Vec::<(usize, Column)>::new(), Vec::<String>::new());
    // Every heading that a line names. Each belongs to one line.
    let mut named: Vec<String> = vec![];
    let mut name_once = |h: &str, n: usize| -> Result<(), String> {
        if named.iter().any(|x| x == h) {
            return Err(format!("line {n}: the heading \"{h}\" is named twice in the layout"));
        }
        named.push(h.to_string());
        Ok(())
    };
    for (i, raw) in text.lines().enumerate() {
        let n = i + 1;
        let line = raw.trim().trim_start_matches('\u{feff}').trim_start();
        if line.is_empty() || super::is_comment(line) {
            continue;
        }
        let bad = |m: String| format!("line {n}: {m}");
        let quoted = line.get(..6).filter(|w| w.eq_ignore_ascii_case("column")).map(|_| line[6..].trim_start()).filter(|r| r.starts_with('"'));
        if let Some(rest) = quoted {
            // From the first quote to the last one: a heading may have a quote or a = of its own.
            let end = rest.rfind('"').filter(|e| *e > 0);
            let read = end.and_then(|e| Some((rest[1..e].trim(), rest[e + 1..].trim_start().strip_prefix('=')?.trim())));
            let Some((heading, meaning)) = read.filter(|r| !r.0.is_empty()) else {
                return Err(bad(format!("\"{line}\" should read: column \"T 0.7\" = mtf, field 0.7, tangential")));
            };
            name_once(heading, n)?;
            if norm(meaning) == "not used" {
                unused.push(heading.to_string());
                continue;
            }
            columns.push((n, column(n, heading, meaning)?));
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            return Err(bad(format!("\"{line}\" has no =. Write NAME = VALUE, with one of these names: {NAMES}")));
        };
        let (key, value) = (norm(key), value.trim());
        let blank = |what: &str| if value.is_empty() { Err(bad(format!("\"{key}\" is blank. {what}"))) } else { Ok(()) };
        match key.as_str() {
            "separator" => {
                blank("Write tab, semicolon or comma")?;
                let c = match value.to_lowercase().as_str() {
                    "tab" => '\t',
                    "semicolon" => ';',
                    "comma" => ',',
                    _ => return Err(bad(format!("the separator \"{value}\" is not recognized. Write tab, semicolon or comma"))),
                };
                once(&mut separator, c, n, &key)?;
            }
            "decimal" => {
                blank("Write point or comma")?;
                let c = match value.to_lowercase().as_str() {
                    "point" => false,
                    "comma" => true,
                    _ => return Err(bad(format!("the decimal sign \"{value}\" is not recognized. Write point or comma"))),
                };
                once(&mut comma, c, n, &key)?;
            }
            "heading starts with" => {
                blank("Write the first words of the line with the headings")?;
                once(&mut starts, unquote(value).to_string(), n, &key)?;
            }
            "frequency column" => {
                blank("Write the heading and the unit, such as Frequency, unit lp/mm. Delete the line if the table has no frequency")?;
                let all = items(value);
                let u = match all.as_slice() {
                    [h, u] if !h.is_empty() => u.strip_prefix("unit ").map(str::trim),
                    _ => None,
                };
                let Some(u) = u else {
                    return Err(bad(format!("\"{value}\" should read: Frequency, unit lp/mm. The unit is never assumed. A heading with a comma in it is written in quotes")));
                };
                if !unit(u).is_some_and(|d| matches!(d.0, Dim::FreqMm | Dim::FreqDeg)) {
                    return Err(bad(format!("the unit \"{u}\" is not one of a spatial frequency. Write lp/mm, cycles/mm or cycles/degree")));
                }
                name_once(&all[0], n)?;
                once(&mut frequency, (all[0].clone(), u.to_string()), n, &key)?;
            }
            "part column" => {
                blank("Write the heading of the column with the number of the part, or delete the line")?;
                let all = items(value);
                let [h] = all.as_slice() else {
                    return Err(bad(format!("\"{value}\" is more than one heading. A heading with a comma in it is written in quotes")));
                };
                if h.is_empty() {
                    return Err(bad("the heading of the part column is empty".into()));
                }
                name_once(h, n)?;
                once(&mut part, h.clone(), n, &key)?;
            }
            "not used" => {
                for h in items(value).into_iter().filter(|h| !h.is_empty()) {
                    name_once(&h, n)?;
                    unused.push(h);
                }
            }
            k if k == "column" || k.starts_with("column ") => return Err(bad("the heading of a column is written in quotes: column \"T 0.7\" = mtf, field 0.7, tangential".into())),
            _ => return Err(bad(format!("\"{key}\" is not recognized. The names are: {NAMES}"))),
        }
    }
    let Some(separator) = separator else { return Err("no line gives the separator. Write separator = tab, semicolon or comma".into()) };
    let Some(starts) = starts.filter(|s| !s.is_empty()) else { return Err("no line says where the headings are. Write heading starts with = and the first words of that line".into()) };
    let comma = comma.unwrap_or(false);
    if comma && separator == ',' {
        return Err("decimal = comma and separator = comma cannot both be true: 0,33 would be two cells".into());
    }
    if columns.is_empty() {
        return Err("no column has a meaning. Write a line such as: column \"T 0.7\" = mtf, field 0.7, tangential".into());
    }
    let mut points: Vec<(usize, Row)> = vec![];
    for (n, c) in &columns {
        let row = c.row(*n, "0", "", None)?;
        if row.name == "mtf" && frequency.is_none() {
            return Err(format!("line {n}: the column \"{}\" is an MTF, and the layout names no frequency column", c.heading));
        }
        if let Some((o, _)) = points.iter().find(|p| same_meaning(&p.1, &row)) {
            return Err(format!("line {n}: the column \"{}\" has the same meaning as the one on line {o}. Two columns cannot be one point", c.heading));
        }
        points.push((*n, row));
    }
    if may_be_cut(text) {
        return Err("the last line has no line end, so it may be cut (field 0.7 kept as field 0.). Add a line end if it is whole".into());
    }
    Ok(Layout { separator, comma, starts, frequency, part, columns: columns.into_iter().map(|c| c.1).collect(), unused })
}

fn same_meaning(a: &Row, b: &Row) -> bool {
    same_spot(a, b) && eye_of(a) == eye_of(b) && Val::parse(a.col("defocus")).map(|d| (d.kind(), d.base())) == Val::parse(b.col("defocus")).map(|d| (d.kind(), d.base()))
}

/// True for a text that has the lines of a layout, also when the layout is not finished: `separator = ...`, and the line of
/// the headings or of a column. A bench may write a separator line of its own above a table.
pub fn is_layout(text: &str) -> bool {
    let names: Vec<String> = text.lines().map(|l| l.trim().trim_start_matches('\u{feff}').trim_start()).filter(|l| !l.starts_with('#')).filter_map(|l| l.split_once('=').map(|(k, _)| norm(k))).collect();
    names.iter().any(|k| k == "separator") && names.iter().any(|k| k == "heading starts with" || k.starts_with("column "))
}

// ---------------------------------------------------------------- the table

/// The cells of a line, without the spaces round them. Nothing else in them is changed.
fn cells(raw: &str, separator: char) -> Vec<&str> {
    raw.split(separator).map(str::trim).collect()
}

fn listed(names: &[&str]) -> String {
    let shown: Vec<String> = names.iter().filter(|h| !h.is_empty()).take(20).map(|h| format!("\"{h}\"")).collect();
    format!("{}{}", shown.join(", "), if names.len() > 20 { ", ..." } else { "" })
}

enum Num {
    /// The number, with a point.
    Is(String),
    Gap,
    /// Why it is not read, to follow the cell.
    Not(&'static str),
}

fn number(cell: &str, comma: bool) -> Num {
    if GAPS.contains(&cell.to_lowercase().as_str()) {
        return Num::Gap;
    }
    if comma && cell.contains('.') {
        return Num::Not("has a point, and the layout says decimal = comma. 1.234 could be a thousand, so it is not read");
    }
    if !comma && cell.contains(',') {
        return Num::Not("has a comma. If it is a decimal comma, write decimal = comma in the layout");
    }
    let plain = cell.replace(',', ".");
    match plain.parse::<f64>() {
        Ok(v) if v.is_finite() && v.abs() < OVERLOAD => Num::Is(plain),
        Ok(_) => Num::Gap,
        Err(_) => Num::Not("is not a number"),
    }
}

/// What a column was read as, in the words of the layout.
fn says(r: &Row) -> String {
    let mut t = r.name.clone();
    if let Some(l) = &r.label {
        t += &format!(", point {l}");
    } else if let Some(f) = &r.field {
        t += &format!(", field {}", f.show());
    }
    if let Some(o) = r.orient {
        t += &format!(", {}", Orient::name(o));
    }
    for (k, v) in &r.extra {
        t += &format!(", {k} {v}");
    }
    if !r.unit.is_empty() {
        t += &format!(", unit {}", r.unit);
    }
    t
}

pub(super) fn read(l: &Layout, text: &str) -> Result<Read, String> {
    if text.contains('\0') {
        return Err(ZERO.into());
    }
    let text = text.trim_start_matches('\u{feff}');
    let mut lines = text.lines().enumerate().map(|(i, raw)| (i + 1, raw));
    let Some((top, raw)) = lines.by_ref().find(|(_, raw)| raw.trim_start().starts_with(l.starts.as_str())) else {
        return Err(format!("no line starts with \"{}\", so the headings were not found. Correct the line \"heading starts with\" of the layout", l.starts));
    };
    let head = cells(raw, l.separator);
    for (k, h) in head.iter().enumerate() {
        if !h.is_empty() && head[..k].contains(h) {
            return Err(format!("line {top}: the heading \"{h}\" is there twice. Each heading names one column"));
        }
    }
    let named: Vec<&str> = l.frequency.iter().map(|f| f.0.as_str()).chain(l.part.iter().map(String::as_str)).chain(l.columns.iter().map(|c| c.heading.as_str())).chain(l.unused.iter().map(String::as_str)).collect();
    if let Some(h) = named.iter().copied().find(|h| !head.contains(h)) {
        return Err(format!("line {top}: the table has no column \"{h}\", which the layout names. Its headings are: {}", listed(&head)));
    }
    if let Some(h) = head.iter().copied().find(|h| !h.is_empty() && !named.contains(h)) {
        return Err(format!("line {top}: the layout does not name the column \"{h}\". Give it a meaning, or list it after \"not used\""));
    }
    let place = |name: &str| head.iter().position(|h| *h == name);
    let at_frequency = l.frequency.as_ref().and_then(|f| place(&f.0));
    let at_part = l.part.as_ref().and_then(|p| place(p));
    let used: Vec<(usize, &Column)> = l.columns.iter().filter_map(|c| place(&c.heading).map(|i| (i, c))).collect();

    let (mut rows, mut gaps, mut count) = (Vec::<Row>::new(), Vec::<Gap>::new(), 0);
    // For each part its frequencies, and how many numbers each column has.
    let (mut swept, mut filled) = (BTreeMap::<String, Vec<f64>>::new(), BTreeMap::<(String, usize), usize>::new());
    let last = text.lines().count();
    let no_line_end = !text.ends_with(['\n', '\r']);
    for (n, raw) in lines {
        let cs = cells(raw, l.separator);
        if cs.iter().all(|c| c.is_empty()) {
            continue;
        }
        if cs == head || (!head[0].is_empty() && cs[0] == head[0]) {
            return Err(format!("line {n} is a second line of headings. A file with more than one table is not read: save each table in a file of its own"));
        }
        if cs.len() != head.len() {
            return Err(format!("line {n}: {} cells found, the headings on line {top} are {}", cs.len(), head.len()));
        }
        if let Some(i) = (0..head.len()).find(|i| head[*i].is_empty() && !cs[*i].is_empty()) {
            return Err(format!("line {n}: \"{}\" is in column {}, which has no heading", cs[i], i + 1));
        }
        let part = at_part.map(|i| cs[i]);
        let mut frequency = String::new();
        if let (Some(i), Some((_, u))) = (at_frequency, &l.frequency) {
            let why = match number(cs[i], l.comma) {
                Num::Is(t) => {
                    swept.entry(part.unwrap_or_default().to_string()).or_default().push(t.parse().unwrap_or(f64::NAN));
                    frequency = format!("{t} {u}");
                    ""
                }
                Num::Gap => "is not a number",
                Num::Not(why) => why,
            };
            if !why.is_empty() {
                return Err(format!("line {n}: the frequency \"{}\" {why}", cs[i]));
            }
        }
        // The end of a file without a line end is the last cell of its last row. When that cell is the frequency or the part, the
        // whole row depends on it. An empty last cell may have lost its number, so it is never one that was left empty.
        let end = cs.len() - 1;
        let open = no_line_end && n == last;
        let whole_row = at_frequency == Some(end) || at_part == Some(end);
        for (i, c) in &used {
            let said = cs[*i];
            let (value, gap) = match number(said, l.comma) {
                Num::Is(t) => (t, false),
                Num::Gap => ("0".to_string(), true),
                Num::Not(why) => return Err(format!("line {n}: \"{said}\" in the column \"{}\" {why}", c.heading)),
            };
            let mut row = c.row(n, &value, &frequency, part)?;
            row.cut = open && (whole_row || *i == end);
            if gap {
                gaps.push(Gap { row, heading: c.heading.clone(), column: *i, said: said.to_string(), lone: false, tip: String::new() });
            } else {
                *filled.entry((part.unwrap_or_default().to_string(), *i)).or_default() += 1;
                rows.push(row);
            }
        }
        count += 1;
    }

    let columns = head.iter().enumerate().map(|(i, h)| {
        if h.is_empty() {
            return (format!("Column {}", i + 1), "no heading and no cell with text, not used".to_string());
        }
        let what = match (used.iter().find(|u| u.0 == i), &l.frequency) {
            (Some((_, c)), _) => {
                let open = gaps.iter().filter(|g| g.column == i).count();
                // The row was made without an error when the layout was read.
                let meaning = c.row(top, "0", "", None).map(|r| says(&r)).unwrap_or_default();
                format!("{meaning}{}{}", if c.once { ", once" } else { "" }, if open > 0 { format!(" (no number in {open} of {count} rows)") } else { String::new() })
            }
            (None, Some((_, u))) if at_frequency == Some(i) => format!("frequency in {u}"),
            _ if at_part == Some(i) => "part".to_string(),
            _ => "not used".to_string(),
        };
        (format!("\"{h}\""), what)
    });
    let before = match top {
        1 => None,
        2 => Some(("Line 1".to_string(), "before the headings, not read".to_string())),
        _ => Some((format!("Lines 1 to {}", top - 1), format!("before the headings, not read ({} lines)", top - 1))),
    };
    let columns = columns.chain(before).collect();

    // A distortion does not depend on the frequency, so a table often has it in one row and leaves the rest empty. Whether an
    // empty cell is such a one or a reading that failed cannot be seen in the table, so a person says it with the word once.
    // Even then it holds only for one number in the part, and with each frequency there once: a frequency that is there twice
    // may be a second unit, and its cell may be the one that was not measured.
    let sweeps: BTreeSet<String> = swept.into_iter().filter_map(|(part, mut f)| {
        f.sort_by(f64::total_cmp);
        f.windows(2).all(|w| !same(w[0], w[1])).then_some(part)
    }).collect();
    gaps.retain_mut(|g| {
        let part = g.row.col("part").to_string();
        let numbers = filled.get(&(part.clone(), g.column)).copied().unwrap_or(0);
        let once = used.iter().any(|(i, c)| *i == g.column && c.once);
        let each_once = sweeps.contains(&part);
        let empty = g.said.is_empty() && !g.row.cut && !g.row.name.contains("mtf");
        if empty && once && numbers == 1 && each_once {
            return false;
        }
        g.tip = match (empty, once, numbers) {
            (true, false, 1) if each_once => ". If the value of this column does not depend on the frequency and is written only once, add the word once to the column in the layout".into(),
            (true, true, 1) => ". The layout says once for this column, and that holds only for a table that has each frequency once".into(),
            (true, true, 2..) => format!(". The layout says once for this column, and it has {numbers} numbers"),
            _ => String::new(),
        };
        g.lone = !part.is_empty() && !filled.keys().any(|f| f.0 == part);
        true
    });
    Ok(Read { rows, gaps, lines: count, columns })
}

// ---------------------------------------------------------------- the result

/// True when this requirement is judged from the cell that has no number.
pub(super) fn concerns(req: &Req, r: &Row) -> bool {
    // The jobs of a lens read rows of several names. A cell without a number of any of them leaves the job open.
    if matches!(req.own, Some(own::Own::Lens(_))) {
        return !matches!(r.name.as_str(), "mtf" | "distortion" | "lateral color" | "relative illumination" | "luminance" | "illuminance");
    }
    let in_range = match (&req.span, &r.field) {
        (Some((a, b)), Some(f)) if f.kind() == a.kind() => {
            let x = f.base();
            (x >= a.base() || same(x, a.base())) && (x <= b.base() || same(x, b.base()))
        }
        _ => true,
    };
    // A row out of focus is not judged either: it is left out beside one in focus, and without one nothing is judged.
    in_range && judged_from(req, r) && !out_of_focus(r)
}

/// A requirement with a cell that has no number is never a PASS. A FAIL stays: a value that was measured misses its limit.
pub(super) fn with_gaps(req: &Req, mut v: Verdict, gaps: &[Gap]) -> Verdict {
    // The parts of a requirement are taken from the rows with a number. A part without one is judged here or nowhere.
    let mine: Vec<&Gap> = gaps.iter().filter(|g| g.lone || concerns(req, &g.row)).collect();
    let Some(first) = mine.iter().find(|g| g.lone).or(mine.first()) else { return v };
    if v.answer == Answer::Crossed {
        return v;
    }
    let cell = if first.said.is_empty() { "an empty cell".to_string() } else { format!("\"{}\"", first.said) };
    let more = match mine.len() {
        1 => String::new(),
        2 => ", and 1 more cell of this requirement has no number".to_string(),
        n => format!(", and {} more cells of this requirement have no number", n - 1),
    };
    let told = if first.lone {
        format!("part \"{}\" has no number in any cell of the table", first.row.col("part"))
    } else {
        format!("line {} of the table has {cell} and no number in the column \"{}\"{more}{}", first.row.line, first.heading, first.tip)
    };
    v.answer = Answer::NotChecked(match &v.answer {
        Answer::NotChecked(why) if !why.is_empty() => format!("{told}; {why}"),
        Answer::Held => format!("{told}. The cells that have a number pass"),
        _ => told,
    });
    v.value = None;
    v
}

/// Puts on the report which column became which point: in the line under the title, and as a table.
pub(super) fn on_report(r: &mut Report, l: &Layout, read: &Read, table: &str, layout: &str) {
    let all: Vec<String> = read.columns.iter().map(|(h, what)| format!("{h}: {what}")).collect();
    r.summary.push_str(&format!(" Columns, as the layout names them: {}.", all.join("; ")));
    let rows = read.columns.iter().map(|(h, what)| vec![Cell::Text(h.clone()), Cell::Text(what.clone())]).collect();
    r.parts.insert(0, Part::Table(Table { title: format!("Columns of {table}, read with the layout {layout}"), head: vec![HEAD.into(), "Read as".into()], rows }));
    r.how.insert(0, format!("The table was read with the layout {layout}, which a person wrote. A column is found by the exact text of its heading. Its quantity, field, orientation and unit are as typed there, and Wave cannot check them. A field without a unit is a part of the full field, from 0 to 1."));
    r.how.insert(1, "A cell that is empty or has -, n/a, NaN or OVLD in it, and a number of 9.9E37 or more, count as no number, never as 0: a requirement that needs that cell is Not checked. An empty cell is left out only in a column with the word once in the layout, by which a person says that its value is written once: when the column has one number in that part and each frequency is there once.".into());
    r.settings.push(("Separator of the table".into(), match l.separator { '\t' => "tab", ';' => "semicolon", _ => "comma" }.into()));
    r.settings.push(("Decimal sign of the table".into(), if l.comma { "comma" } else { "point" }.into()));
    r.unproven.push(("Tables read with a layout".into(), "not tried on a real export: the tables so far are examples made by us".into()));
}

/// The table of columns in a report, when it has one: its title, and heading and meaning of each column.
pub(super) fn columns(r: &Report) -> Option<(&str, Vec<(&str, &str)>)> {
    pairs(r, HEAD)
}

/// The table of a report whose first heading is `head`: its title, and the two texts of each row.
pub(super) fn pairs<'a>(r: &'a Report, head: &str) -> Option<(&'a str, Vec<(&'a str, &'a str)>)> {
    let t = r.parts.iter().find_map(|p| match p {
        Part::Table(t) if t.head.first().is_some_and(|h| h == head) => Some(t),
        _ => None,
    })?;
    let rows = t.rows.iter().filter_map(|row| match row.as_slice() {
        [Cell::Text(a), Cell::Text(b)] => Some((a.as_str(), b.as_str())),
        _ => None,
    });
    Some((t.title.as_str(), rows.collect()))
}

// ---------------------------------------------------------------- a layout to start from

/// True for a cell that is a number with a point or with a decimal comma.
fn is_number(cell: &str) -> bool {
    [false, true].into_iter().any(|comma| matches!(number(cell, comma), Num::Is(_)))
}

/// How well a separator fits: of the lines with one width, in cells, how many cells are numbers, and that width. The width with the
/// most numbers counts. A table has two lines or more, so the numbers of a single line, such as a date above the table, do not.
fn fit(text: &str, separator: char) -> (usize, usize) {
    let mut widths = BTreeMap::<usize, (usize, usize)>::new();
    for cs in text.lines().map(|l| cells(l, separator)).filter(|cs| cs.len() > 1) {
        let one = widths.entry(cs.len()).or_default();
        one.0 += 1;
        one.1 += cs.iter().filter(|c| is_number(c)).count();
    }
    widths.into_iter().map(|(width, (lines, numbers))| (if lines > 1 { numbers } else { 0 }, width)).max().unwrap_or((0, 0))
}

/// A layout for this table with every heading in it. What a column means, the decimal sign and the frequency are left blank for
/// the person, so it is refused until it is finished.
pub fn start(name: &str, text: &str) -> Result<String, String> {
    if text.contains('\0') {
        return Err(ZERO.into());
    }
    let text = text.trim_start_matches('\u{feff}');
    let count = |s: char| text.lines().filter(|l| l.contains(s)).count();
    // The right separator leaves numbers in the cells: 30;0,5 is two numbers with the semicolon, and one with the comma. The last
    // of equal ones wins. A table without a number goes by the lines that have the separator in them.
    let fits = [',', ';', '\t'].map(|s| (s, fit(text, s)));
    let has_numbers = fits.iter().any(|f| f.1.0 > 0);
    let best = fits.into_iter().max_by_key(|(s, f)| if has_numbers { f.0 } else { count(*s) });
    let Some((separator, (_, width))) = best.filter(|f| f.1.1 > 1) else {
        return Err(format!("{name} has no tab, no semicolon and no comma in it, so it is not a table"));
    };
    // The headings are the first line with as many cells as the rows have.
    let mut lines = text.lines();
    let raw = lines.by_ref().find(|l| cells(l, separator).len() == width).unwrap_or_default();
    let head = cells(raw, separator);
    if let Some(h) = head.iter().enumerate().find(|(k, h)| !h.is_empty() && head[..*k].contains(h)).map(|x| x.1) {
        return Err(format!("the heading \"{h}\" is there twice in {name}. Give one of the two columns a different name in the export"));
    }
    let Some(first) = head.iter().copied().find(|h| !h.is_empty()) else {
        return Err(format!("no line with headings was found in {name}"));
    };
    let starts = raw[..raw.find(first).map_or(raw.len(), |p| p + first.len())].trim_start();
    let starts = if starts.contains('"') { format!("\"{starts}\"") } else { starts.to_string() };
    let word = match separator { '\t' => "tab", ';' => "semicolon", _ => "comma" };
    // For each column how many cells have a number, and whether one has anything else in it.
    let (mut numbers, mut words, mut count) = (vec![0usize; width], vec![false; width], 0usize);
    for cs in lines.map(|l| cells(l, separator)).filter(|cs| cs.len() == width && cs.iter().any(|c| !c.is_empty())) {
        count += 1;
        for (i, c) in cs.iter().enumerate() {
            if is_number(c) {
                numbers[i] += 1;
            } else if !c.is_empty() {
                words[i] = true;
            }
        }
    }
    let mut out = format!(
        "# Layout of {name} for wave check. Fill in what is blank, then save it.\n\
         separator = {word}\n\
         # point or comma\n\
         decimal =\n\
         heading starts with = {starts}\n\
         # The heading of the column with the frequency and its unit, such as: Frequency, unit lp/mm\n\
         # Delete the line if the table has no frequency.\n\
         frequency column =\n\
         # What each column is, such as: mtf, field 0.7, tangential   or: distortion, field 1.0, unit %\n\
         # A column that shall be left out: not used\n\
         # Delete the line of a column that is named above or below.\n"
    );
    for (i, h) in head.iter().enumerate().filter(|(_, h)| !h.is_empty()) {
        if count > 1 && numbers[i] == 1 && !words[i] {
            out.push_str(&format!("# \"{h}\" has one number, and the rest of its cells are empty. If that value does not depend on the frequency and is written\n# only once, end the line with the word once, such as: distortion, field 1.0, unit %, once\n"));
        }
        out.push_str(&format!("column \"{h}\" =\n"));
    }
    out.push_str("# The column with the number of the part, if there is one: part column = Serial\n# The columns that are not used, with commas between: not used = Remark, Operator\n");
    Ok(out)
}
