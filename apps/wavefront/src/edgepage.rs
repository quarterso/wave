//! The page of `wave edge --to report.html`: the result of each limit, the picture with its regions marked, the table, the MTF curves, the settings and the
//! files. It is made from the same list of results as the words of the command, so the two cannot differ.

use quarter_report::page::safe;
use quarter_report::{Answer, Cell, Curve, Part, Plot, Report, Sign, Signer, Source, Table, Verdict};

use super::cmd::*;
use super::picture::Picture;
use super::regions::{Field, Region, GROUPS};
use super::sharp::{self, Held, Scale, STEPS};
use super::fmt;

/// The heading that the picture is put under.
const PICTURE: &str = "Picture with the regions";
/// The heading of the two drawings of MTF50 over the field.
const FIELD: &str = "MTF50 over the field";
/// The longer side of the picture in the page, in pixels.
const LONG: usize = 900;
const INKS: [&str; 3] = ["#2b7ff5", "#d0522a", "#0b8a72"];

pub struct Page<'a> {
    /// The names of the pictures. There are several when one unit was taken more than once.
    pub names: &'a [String],
    /// What was read from each, when there are several.
    pub pictures: &'a [(String, Field)],
    /// A name and a sum for each file.
    pub sources: Vec<(String, String)>,
    pub unit: Option<&'a str>,
    /// The first picture.
    pub picture: &'a Picture,
    pub channel: usize,
    /// They came from a file or were found on a chart, so they have groups.
    pub listed: bool,
    /// The ends of the centre and of part way, in percent.
    pub borders: [f64; 2],
    pub regions: &'a [Region],
    pub told: &'a [Item],
    pub held: &'a [Held],
    /// How many limits were typed.
    pub limits: usize,
    pub scale: Scale,
    pub settings: Vec<(String, String)>,
    pub notes: &'a [String],
}

pub fn verdict(h: &Held) -> Verdict {
    let end = |of: fn(&Span) -> f64| h.span.as_ref().map(of).filter(|v| v.is_finite());
    let unit = h.span.as_ref().map_or("", |s| s.unit.as_str());
    Verdict {
        place: vec![h.place.clone()],
        // The report puts a prefix before a unit that it does not know, such as 250 mcy/px. So the unit stands behind the name.
        what: if unit.is_empty() { h.what.clone() } else { format!("{} in {unit}", h.what) },
        value: h.value,
        found: h.found.clone(),
        least: end(|s| s.lo),
        most: end(|s| s.hi),
        unit: String::new(),
        answer: match h.v {
            V::Pass => Answer::Held,
            V::Fail => Answer::Crossed,
            V::NotChecked => Answer::NotChecked(h.why.clone()),
        },
    }
}

/// The table of the regions: one row each.
fn table(p: &Page) -> Table {
    let mut head: Vec<String> = ["Edge", "Group", "From the middle (%)", "Angle (deg)", "Bow (px)"].iter().map(|s| s.to_string()).collect();
    head.extend(sharp::shown().iter().map(|m| format!("{} (cy/px)", m.name())));
    head.push("Doubt of MTF50 (cy/px)".into());
    if p.scale.pixel.is_some() {
        head.push("MTF50 (cy/mm)".into());
    }
    if p.scale.height.is_some() {
        head.push("MTF50 (LW/PH)".into());
    }
    let rows = p.regions.iter().map(|r| {
        let mut row: Vec<Cell> = vec![r.name.clone().into()];
        if p.listed {
            row.extend([GROUPS[r.group].into(), if r.far.is_finite() { Cell::Shown(r.far, format!("{:.1}", r.far)) } else { "not known".into() }]);
        } else {
            row.extend([Cell::Empty, Cell::Empty]);
        }
        let Ok(g) = &r.got else {
            row.push("no MTF".into());
            row.resize(head.len(), Cell::Empty);
            return row;
        };
        row.extend([Cell::Shown(g.angle, d2(g.angle)), Cell::Shown(g.bow(), d2(g.bow()))]);
        let mut half = None;
        for (i, m) in sharp::shown().iter().enumerate() {
            let f = sharp::find(g, m);
            if i == 0 {
                half = Some(f);
            }
            row.push(f.v.map_or("over 1".into(), |v| Cell::Shown(v, format!("{v:.4}"))));
        }
        let half = half.expect("MTF50 stands first");
        row.push(if half.hi.is_finite() { format!("{:.4} to {:.4}", half.lo, half.hi).into() } else { format!("{:.4} or more", half.lo).into() });
        for k in [p.scale.pixel.map(|x| 1. / x), p.scale.height.map(|h| 2. * h)].into_iter().flatten() {
            row.push(half.v.map_or(Cell::Empty, |v| Cell::Shown(v * k, format!("{:.1}", v * k))));
        }
        row
    });
    let rows = rows.collect();
    Table { title: "Edges".into(), head, rows }
}

fn curves(p: &Page) -> Vec<Part> {
    let mut out = vec![];
    for r in p.regions {
        let Ok(g) = &r.got else { continue };
        let facts = sharp::shown().iter().map(|m| (m.name(), sharp::words(&sharp::find(g, m), 1., "cy/px"))).collect();
        out.push(Part::Curve(Curve {
            title: format!("MTF of {}", r.name),
            aside: if p.listed { GROUPS[r.group].into() } else { String::new() },
            x: (0..=STEPS).map(|i| i as f64 / STEPS as f64).collect(),
            y: g.curve.iter().map(|c| c.0).collect(),
            facts,
            note: g.told().iter().map(|(_, s)| format!("Note: {s}.")).collect::<Vec<_>>().join(" "),
            plot: Some(Plot {
                x_label: "Frequency".into(),
                x_unit: "cy/px".into(),
                y_label: "MTF".into(),
                name: "MTF".into(),
                over: vec![("least by the doubt".into(), g.curve.iter().map(|c| c.1).collect()), ("most by the doubt".into(), g.curve.iter().map(|c| c.2).collect())],
                zero: true,
                ..Plot::default()
            }),
            ..Curve::default()
        }));
    }
    out
}

/// The picture, made smaller, with a box and a name for each region.
fn drawing(p: &Page) -> Result<String, String> {
    let (w, h) = (p.picture.w, p.picture.h);
    let step = w.max(h).div_ceil(LONG).max(1);
    let (sw, sh, small) = p.picture.small(step, p.channel);
    let grey: Vec<u8> = small.iter().map(|v| (v * 255.).round() as u8).collect();
    let mut file: Vec<u8> = vec![];
    {
        let bad = |e: png::EncodingError| format!("the picture of the page could not be made: {e}");
        let mut e = png::Encoder::new(&mut file, sw as u32, sh as u32);
        e.set_color(png::ColorType::Grayscale);
        e.set_depth(png::BitDepth::Eight);
        let mut to = e.write_header().map_err(bad)?;
        to.write_image_data(&grey).map_err(bad)?;
    }
    // One pixel of the picture is k units of the drawing, whose width is always the same: so the letters are too.
    let k = LONG as f64 / w as f64;
    let mut o = format!(
        "<figure><svg viewBox=\"0 0 {LONG} {0:.1}\" role=\"img\" aria-label=\"{PICTURE}\"><image href=\"data:image/png;base64,{1}\" x=\"0\" y=\"0\" width=\"{LONG}\" height=\"{0:.1}\" preserveAspectRatio=\"none\"/>",
        h as f64 * k,
        super::pack::base64(&file)
    );
    for r in p.regions {
        let [x, y, rw, rh] = r.area.map(|v| v as f64 * k);
        let ink = INKS[r.group % INKS.len()];
        let dash = if r.got.is_ok() { "" } else { " stroke-dasharray=\"6 4\"" };
        o += &format!("<rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"{rw:.1}\" height=\"{rh:.1}\" fill=\"none\" stroke=\"{ink}\" stroke-width=\"2.5\"{dash}/>");
        o += &format!("<text x=\"{:.1}\" y=\"{:.1}\" style=\"font-size:16px;font-weight:600;fill:{ink};stroke:#fff;stroke-width:4px;paint-order:stroke\">{}</text>", x + 6., y + 20., safe(&r.name));
    }
    let key = if p.listed { "Blue: centre. Orange: part way. Green: corner. A broken line: no MTF." } else { "The box is the part that was read. A broken line: no MTF." };
    let first = if p.names.len() > 1 { format!(" This is the first of {} pictures, {}.", p.names.len(), safe(&p.names[0])) } else { String::new() };
    o += &format!("</svg><p class=\"q\">{key}{first}</p></figure>");
    Ok(o)
}

/// MTF50 in each picture, with the mean and the standard deviation of a sample. A number that one picture does not have has neither.
fn repeats(p: &Page) -> Table {
    let all: Vec<Vec<Option<f64>>> = p
        .pictures
        .iter()
        .map(|(_, f)| {
            let mut row = vec![f.lowest.as_ref().map(|x| x.1)];
            if p.listed {
                row.extend(f.groups);
                row.push(f.weighted);
            }
            row
        })
        .collect();
    let mut head: Vec<String> = vec!["Picture".into()];
    let names: &[&str] = if p.listed { &["Lowest MTF50 (cy/px)", "Centre mean", "Part way mean", "Corner mean", "Weighted mean"] } else { &["MTF50 (cy/px)"] };
    head.extend(names.iter().map(|n| n.to_string()));
    let four = |v: Option<f64>| v.map_or(Cell::Empty, |v| Cell::Shown(v, format!("{v:.4}")));
    let mut rows: Vec<Vec<Cell>> = p.pictures.iter().zip(&all).map(|((name, _), row)| std::iter::once(Cell::from(name.clone())).chain(row.iter().map(|v| four(*v))).collect()).collect();
    let n = all.len() as f64;
    let column = |i: usize| all.iter().map(|row| row[i]).collect::<Option<Vec<f64>>>();
    let mean = |v: &[f64]| v.iter().sum::<f64>() / n;
    let sd = |v: &[f64]| (v.iter().map(|x| (x - mean(v)).powi(2)).sum::<f64>() / (n - 1.)).sqrt();
    let last = |name: &str, of: &dyn Fn(&[f64]) -> f64| -> Vec<Cell> { std::iter::once(Cell::from(name)).chain((0..names.len()).map(|i| four(column(i).map(|v| of(&v))))).collect() };
    rows.push(last("Mean", &mean));
    rows.push(last("Standard deviation", &sd));
    Table { title: "Pictures".into(), head, rows }
}

fn letters(x: f64, y: f64, anchor: &str, size: f64, ink: &str, text: &str) -> String {
    format!("<text x=\"{x:.1}\" y=\"{y:.1}\" text-anchor=\"{anchor}\" style=\"font-size:{size}px;fill:{ink};stroke:#fff;stroke-width:3px;paint-order:stroke\">{}</text>", safe(text))
}

/// MTF50 of each region with its doubt.
fn halves<'a>(p: &'a Page) -> Vec<(&'a Region, sharp::Found, bool)> {
    let m = sharp::shown().remove(0);
    p.regions.iter().filter_map(|r| r.got.as_ref().ok().map(|g| (r, sharp::find(g, &m), g.level))).collect()
}

/// MTF50 against the distance from the middle of the picture, with the doubt of each, the borders of the groups and the limits on MTF50.
fn against_distance(p: &Page) -> String {
    let all: Vec<_> = halves(p).into_iter().filter(|(r, f, _)| r.far.is_finite() && f.v.is_some()).collect();
    if all.is_empty() {
        return String::new();
    }
    // The limits that hold for a part of the way from the middle to a corner: where they begin and end, and how high they lie.
    let [a, b] = p.borders;
    let ends = [(0., a), (a, b), (b, 100.)];
    let mut limits: Vec<(f64, f64, f64)> = vec![];
    for h in p.held.iter().filter(|h| h.what == "MTF50") {
        let group = GROUPS.iter().position(|g| h.place == format!("{g} mean") || h.place == format!("{g} minimum"));
        let span = if h.place.starts_with("region ") { Some((0., 100.)) } else { group.map(|g| ends[g]) };
        if let (Some((from, to)), Some(s)) = (span, &h.span) {
            for v in [s.lo, s.hi].into_iter().filter(|v| v.is_finite()) {
                if !limits.contains(&(from, to, v / h.k)) {
                    limits.push((from, to, v / h.k));
                }
            }
        }
    }
    let high = |f: &sharp::Found| f.v.unwrap_or(0.).max(if f.hi.is_finite() { f.hi } else { 0. });
    let most = all.iter().map(|(_, f, _)| high(f)).chain(limits.iter().map(|l| l.2)).fold(0.1, f64::max);
    // A round step between the lines: five to ten of them.
    let step = [0.02, 0.05, 0.1].into_iter().find(|s| most / s <= 9.).unwrap_or(0.2);
    let top = ((most / step).floor() + 1.) * step;
    let (left, right, up, down) = (60., 880., 14., 300.);
    let (x, y) = (|v: f64| left + (right - left) * v / 100., |v: f64| down - (down - up) * v / top);
    let mut o = format!("<figure><svg viewBox=\"0 0 {LONG} 350\" role=\"img\" aria-label=\"MTF50 against the distance from the middle\">");
    let mut v = 0.;
    while v <= top + step / 2. {
        o += &format!("<line x1=\"{left}\" x2=\"{right}\" y1=\"{0:.1}\" y2=\"{0:.1}\" stroke=\"#dfe3e8\" stroke-width=\"1\"/>", y(v));
        o += &letters(left - 8., y(v) + 4., "end", 13., "#555", &format!("{v:.2}"));
        v += step;
    }
    for far in [0., 25., 50., 75., 100.] {
        o += &letters(x(far), down + 20., "middle", 13., "#555", &fmt(far));
    }
    for far in p.borders {
        o += &format!("<line x1=\"{0:.1}\" x2=\"{0:.1}\" y1=\"{up}\" y2=\"{down}\" stroke=\"#9aa3ad\" stroke-width=\"1\"/>", x(far));
    }
    for (from, to, v) in &limits {
        o += &format!("<line class=\"limit\" x1=\"{:.1}\" x2=\"{:.1}\" y1=\"{2:.1}\" y2=\"{2:.1}\" stroke=\"#b3261e\" stroke-width=\"1.5\" stroke-dasharray=\"7 5\"/>", x(*from), x(*to), y(*v));
    }
    for (r, f, level) in &all {
        let (at, v) = (x(r.far), f.v.unwrap_or(0.));
        let ink = INKS[r.group % INKS.len()];
        o += &format!("<line x1=\"{at:.1}\" x2=\"{at:.1}\" y1=\"{:.1}\" y2=\"{:.1}\" stroke=\"{ink}\" stroke-width=\"1.2\"/>", y(f.lo.max(0.)), y(high(f)));
        let title = format!("<title>{}: {}</title>", safe(&r.name), sharp::words(f, 1., "cy/px"));
        o += &if *level {
            format!("<rect class=\"dot\" x=\"{:.1}\" y=\"{:.1}\" width=\"8\" height=\"8\" fill=\"{ink}\">{title}</rect>", at - 4., y(v) - 4.)
        } else {
            format!("<circle class=\"dot\" cx=\"{at:.1}\" cy=\"{:.1}\" r=\"4.5\" fill=\"{ink}\">{title}</circle>", y(v))
        };
    }
    o += &letters((left + right) / 2., down + 42., "middle", 14., "#333", "Distance from the middle of the picture, in % of the way to a corner");
    o += "</svg><p class=\"q\">MTF50 in cy/px against the distance from the middle, with its doubt. Round: an edge that stands upright. Square: an edge that lies level. Blue: centre. Orange: part way. Green: corner. A broken red line: a limit on each region, or on the mean or the minimum of a group.</p></figure>";
    o
}

/// The regions where they lie in the picture, with MTF50 in each: the darker, the sharper.
fn over_the_picture(p: &Page) -> String {
    let all = halves(p);
    let known: Vec<f64> = all.iter().filter_map(|(_, f, _)| f.v).collect();
    if known.is_empty() {
        return String::new();
    }
    let (least, most) = (known.iter().copied().fold(f64::INFINITY, f64::min), known.iter().copied().fold(0., f64::max));
    let k = LONG as f64 / p.picture.w as f64;
    let mut o = format!("<figure><svg viewBox=\"0 0 {LONG} {0:.1}\" role=\"img\" aria-label=\"MTF50 over the picture\"><rect x=\"0.5\" y=\"0.5\" width=\"{1}\" height=\"{2:.1}\" fill=\"none\" stroke=\"#9aa3ad\"/>", p.picture.h as f64 * k, LONG - 1, p.picture.h as f64 * k - 1.);
    for (r, f, _) in &all {
        let [x, y, w, h] = r.area.map(|v| v as f64 * k);
        // From a light blue for the lowest to a dark one for the highest.
        let share = f.v.map_or(1., |v| if most > least { (v - least) / (most - least) } else { 0.5 });
        let [red, green, blue] = [(214., 29.), (228., 79.), (250., 175.)].map(|(a, b): (f64, f64)| (a + (b - a) * share).round());
        o += &format!("<rect class=\"spot\" x=\"{x:.1}\" y=\"{y:.1}\" width=\"{w:.1}\" height=\"{h:.1}\" fill=\"rgb({red},{green},{blue})\"/>");
        let text = f.v.map_or("over 1".to_string(), |v| format!("{v:.3}"));
        o += &letters(x + w / 2., y + h / 2. + 4., "middle", 12., "#111", &text);
    }
    let shown = all.len();
    let missing = p.regions.len() - shown;
    o += &format!("</svg><p class=\"q\">MTF50 in cy/px where each region lies. The darker the blue, the sharper: from {least:.3} to {most:.3}.{}</p></figure>", if missing > 0 { format!(" Regions without an MTF: {missing}, and they are not in this drawing.") } else { String::new() });
    o
}

/// All that stands on the page, but for the drawings.
pub fn report(p: &Page) -> Report {
    let mut parts = vec![Part::Head(PICTURE.into()), Part::Table(table(p))];
    if p.listed {
        let rows: Vec<Vec<Cell>> = p.told.iter().filter(|i| !["Region", "Picture"].contains(&i.tag.as_str())).map(|i| vec![format!("{} {}", i.tag, i.what).into(), i.text.clone().into()]).collect();
        parts.push(Part::Table(Table { title: "Groups".into(), head: vec!["What".into(), "Read".into()], rows }));
    }
    if !p.pictures.is_empty() {
        parts.push(Part::Table(repeats(p)));
    }
    if p.listed && p.regions.iter().any(|r| r.got.is_ok()) {
        parts.push(Part::Head(FIELD.into()));
    }
    let drawn = curves(p);
    let file = match p.names {
        [one] => one.clone(),
        all => format!("{} pictures", all.len()),
    };
    if !drawn.is_empty() {
        parts.push(Part::Head("MTF curves".into()));
        parts.extend(drawn);
    }
    Report {
        title: p.unit.map_or_else(|| format!("Sharpness: {file}"), |u| format!("Sharpness of unit {u}: {file}")),
        made_by: format!("Wave {}, MTF from slanted edges", env!("CARGO_PKG_VERSION")),
        date: quarter_report::today(),
        summary: format!(
            "Unit number: {}. {} edge{} read from {}, {} x {} pixels.",
            p.unit.unwrap_or("not typed"),
            p.regions.len(),
            if p.regions.len() == 1 { "" } else { "s" },
            file,
            p.picture.w,
            p.picture.h
        ),
        places: vec!["Edge or group".into()],
        verdicts: p.held.iter().map(verdict).collect(),
        margins: true,
        limits: p.limits,
        parts,
        how: ["Each edge is laid out by its distance from the line of the edge in steps of a quarter of a pixel, and its derivative is transformed into the MTF.".to_string()].into_iter().chain(p.notes.iter().cloned()).collect(),
        settings: p.settings.clone(),
        sources: p.sources.iter().map(|(name, sum)| Source { name: base(name), sha256: sum.clone() }).collect(),
        last_word: format!("This is about the edges in {}. It does not know how the chart was lit, focused or printed.", if p.names.len() > 1 { "these pictures, assumed to be of one unit" } else { "one picture" }),
        sign: Some(Sign { signers: ["Prepared by", "Checked by", "Approved by"].iter().map(|r| Signer { role: r.to_string(), ..Signer::default() }).collect() }),
        ..Report::default()
    }
}

/// The page as text.
pub fn page(p: &Page) -> Result<String, String> {
    // The report has no part for a drawing. Every text of a person is escaped in the page, so each of these headings stands there once.
    let mut text = quarter_report::page::page(&report(p));
    for (name, drawn) in [(PICTURE, drawing(p)?), (FIELD, format!("{}{}", against_distance(p), over_the_picture(p)))] {
        let head = format!("<h2>{name}</h2>");
        text = text.replacen(&head, &format!("{head}{drawn}"), 1);
    }
    Ok(text)
}
