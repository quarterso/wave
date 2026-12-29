//! `wave edge PICTURE.png, regions REGIONS.csv, ...`: many edges in one picture, read once, with the groups centre, part way and corner.
//! With `find 15 squares` instead, `chart.rs` finds the edges.
//!
//! Where a region lies is the distance of its middle from the middle of the picture, as a part of the way from there to a corner. The mean of a
//! group is the plain mean of its regions. The weighted mean is the sum of each group mean times its weight over the sum of the weights, and a
//! group without a region is left out of it. The doubt of a mean is the mean of the doubts, as if all were off the same way, so it is not too small.
//! A region without an MTF never leaves quietly: its group, the weighted mean and the ratio are Not checked. So are they when a square of the chart was not
//! found, because the missing one can be the worst: see `Gap`.
//! With several pictures of one unit each region has the mean MTF of all of them, and the groups are made of these.

use super::cmd::*;
use super::edge::{inside, reading, together, Reading};
use super::picture::Picture;
use super::sharp::{self, Ask, Found, Held, Metric, Scale};
use super::{chart, fmt, norm, tab};

pub const GROUPS: [&str; 3] = ["centre", "part way", "corner"];

/// How far out a region lies, in words.
pub fn out(far: f64) -> String {
    if far.is_finite() { format!("{far:.1} % out") } else { "place in the whole picture not known".into() }
}

/// The words that begin a limit on more than one edge.
pub const WORDS: [&str; 10] = ["each", "region", "centre", "center", "part", "part-way", "corner", "corners", "weighted", "min"];

const MOST: usize = 1000;

/// What the regions are measured with.
pub struct Setup<'a> {
    pub picture: &'a Picture,
    pub channel: usize,
    pub gamma: f64,
    /// The edges are read along a curve and not along a straight line.
    pub bent: bool,
    pub scale: Scale,
    /// The ends of the centre and of the part way group, in percent of the way from the middle to a corner.
    pub borders: [f64; 2],
}

/// What was read from one picture.
pub struct Seen {
    pub regions: Vec<Region>,
    /// What is open about the picture as a whole.
    pub held: Vec<Held>,
    pub notes: Vec<String>,
    /// Why the regions are not known to be all of them.
    pub gap: Option<Gap>,
}

/// Regions that are not known to be all: then no number is made of several of them as if they were.
#[derive(Clone)]
pub struct Gap {
    pub why: String,
    /// Whether regions can only be missing. With more squares than were typed one is too many, and nobody knows which.
    pub more: bool,
    /// Squares have their names from counting those that were found, so with one missing a name can be that of its neighbor. The names in a file are typed.
    pub counted: bool,
}

impl Gap {
    fn found(&self) -> &'static str {
        if self.counted { "squares that were found" } else { "regions that were read" }
    }

    /// What is left of a limit that was held against the regions there are. A limit on each region is about that region and stays. A minimum that is too low stays
    /// a FAIL, because another region can only make it lower, and a ratio too. Nothing else is told.
    fn leaves(&self, of: &Of, a: &Ask, h: Held) -> Held {
        let low = h.v == V::Fail && h.value.is_some_and(|v| v < a.span.lo);
        let stays = match of {
            Of::Each => true,
            Of::One(_) => !self.counted,
            Of::Least(_) | Of::Ratio => self.more && low,
            Of::Mean(_) | Of::Weighted => false,
        };
        if stays {
            return h;
        }
        let given = if h.found.is_empty() { String::new() } else { format!(". The {} give {}", self.found(), h.found) };
        sharp::unheld(&h.place, a, format!("{}{given}", self.why))
    }
}

impl Seen {
    /// Whether a lone pixel in the rise of an edge was left out.
    pub fn left_out(&self) -> bool {
        self.regions.iter().any(|r| r.got.as_ref().is_ok_and(|g| !g.dead.is_empty()))
    }
}

/// What the regions are held against.
pub struct Rule<'a> {
    pub from: &'a Where,
    pub limits: &'a [(Of, Ask)],
    pub scale: Scale,
    pub borders: [f64; 2],
    pub weights: [f64; 3],
}

pub struct Region {
    pub name: String,
    pub area: [usize; 4],
    /// Percent of the way from the middle of the picture to a corner. No number when the file is a part of the picture.
    pub far: f64,
    /// Its place in GROUPS.
    pub group: usize,
    /// Or why there is no MTF.
    pub got: Result<Reading, String>,
}

pub struct Answer {
    pub regions: Vec<Region>,
    /// The name of each picture and what was read from it, when there are several.
    pub pictures: Vec<(String, Field)>,
    /// What was read, region by region and group by group. No limit is in it.
    pub told: Vec<Item>,
    pub held: Vec<Held>,
    pub notes: Vec<String>,
    /// Whether the regions are not known to be all of them.
    pub short: bool,
}

/// What a limit is about.
#[derive(Clone, PartialEq, Debug)]
pub enum Of {
    Each,
    One(String),
    Mean(usize),
    Least(usize),
    Weighted,
    Ratio,
}

impl Of {
    fn name(&self) -> String {
        match self {
            Of::Each => "each region".into(),
            Of::One(n) => format!("region {n}"),
            Of::Mean(g) => format!("{} mean", GROUPS[*g]),
            Of::Least(g) => format!("{} minimum", GROUPS[*g]),
            Of::Weighted => "weighted mean".into(),
            Of::Ratio => "min over max".into(),
        }
    }
}

/// "corner mean mtf50 >= 0.2 cy/px": what it is about, and the limit itself.
fn limit_on(cell: &str, scale: &Scale) -> Result<(Of, Ask), String> {
    let hint = || format!("\"{cell}\": write it as mtf50 >= 0.2 cy/px, region C1 mtf50 >= 0.2 cy/px, corner mean mtf50 >= 0.2 cy/px, corner minimum mtf50 >= 0.2 cy/px, weighted mean mtf50 >= 0.2 cy/px or min over max mtf50 >= 0.5");
    let at = cell.rfind("mtf").ok_or_else(hint)?;
    let (who, what) = cell.split_at(at);
    let who = norm(who);
    let group = |g: &str| match g {
        "centre" | "center" => Some(0),
        "part way" => Some(1),
        "corner" | "corners" => Some(2),
        _ => None,
    };
    let of = match who.as_str() {
        "" | "each" | "each region" => Of::Each,
        "weighted mean" => Of::Weighted,
        "min over max" => Of::Ratio,
        w => {
            if let Some(n) = w.strip_prefix("region ") {
                Of::One(n.to_string())
            } else if let Some(g) = w.strip_suffix(" mean").and_then(group) {
                Of::Mean(g)
            } else if let Some(g) = w.strip_suffix(" minimum").or_else(|| w.strip_suffix(" min")).and_then(group) {
                Of::Least(g)
            } else {
                return Err(hint());
            }
        }
    };
    let ask = if of == Of::Ratio { sharp::ratio(what)? } else { sharp::ask(what, scale)? };
    Ok((of, ask))
}

/// Where the regions come from.
pub enum Where {
    File(List),
    /// The dark squares of the picture itself, and how many there are when it was typed.
    Squares(Option<usize>),
}

/// The file of regions, before a picture is there.
pub struct List {
    pub path: String,
    rows: Vec<Spot>,
    /// The last row was left out, because it has no line end.
    dropped: bool,
    /// The SHA-256 of the file.
    pub sum: String,
}

struct Spot {
    /// "regions.csv: line 3".
    at: String,
    name: String,
    area: [usize; 4],
    group: Option<usize>,
}

/// name,x,y,width,height and, when the place in the picture does not say it, group.
pub fn list(path: &str) -> Result<List, String> {
    let (text, sum) = read_text_and_sum(path)?;
    let t = tab::read(path, &text)?;
    tab::only(path, &t.head, &["name", "x", "y", "width", "height", "group"])?;
    let hint = "name,x,y,width,height in pixels from the upper left corner, and group when you want to say it";
    let col = |c: &str| tab::need(path, &t.head, c, hint);
    let at = [col("x")?, col("y")?, col("width")?, col("height")?];
    let (names, group) = (col("name")?, tab::find(&t.head, "group"));
    if t.rows.is_empty() {
        return Err(format!("{path}: no region is in it"));
    }
    if t.rows.len() > MOST {
        return Err(format!("{path}: {} regions are more than {MOST}", t.rows.len()));
    }
    let mut rows: Vec<Spot> = vec![];
    for (n, r) in &t.rows {
        let mut area = [0_usize; 4];
        for (k, c) in at.iter().enumerate() {
            let v = tab::num(path, *n, &t.head[*c], &r[*c])?;
            if v < 0. || v.fract() != 0. || v > 1e9 {
                return Err(format!("{path}: line {n}: \"{}\" is no whole number of pixels", r[*c]));
            }
            area[k] = v as usize;
        }
        let name = r[names].clone();
        if name.is_empty() || rows.iter().any(|o| norm(&o.name) == norm(&name)) {
            return Err(format!("{path}: line {n}: each region needs a name of its own"));
        }
        let typed = group.map_or("", |g| r[g].as_str());
        let group = match norm(typed).as_str() {
            "" => None,
            "centre" | "center" => Some(0),
            "part way" => Some(1),
            "corner" => Some(2),
            _ => return Err(format!("{path}: line {n}: \"{typed}\" is no group; there are centre, part way and corner")),
        };
        rows.push(Spot { at: format!("{path}: line {n}"), name, area, group });
    }
    Ok(List { path: path.to_string(), rows, dropped: t.dropped, sum })
}

/// How far the middle of an area is out, in percent of the way from the middle of the picture to a corner, and the group that this gives.
fn place(s: &Setup, area: [usize; 4]) -> Result<(f64, usize), String> {
    let p = s.picture;
    let middle = |from: usize, size: usize, whole: usize| (from as f64 + size as f64 / 2.) - whole as f64 / 2.;
    let far = 100. * middle(area[0], area[2], p.w).hypot(middle(area[1], area[3], p.h)) / (p.w as f64 / 2.).hypot(p.h as f64 / 2.);
    let group = if far <= s.borders[0] { 0 } else if far <= s.borders[1] { 1 } else { 2 };
    // The file may be a part of what the camera takes. Then the middle of the picture is not the middle of the lens.
    if s.scale.height.is_some_and(|h| h != p.h as f64 && h != p.w as f64) {
        return Err("the picture height that was typed is not the height or the width of this file, so the file is a part of the picture and the place of a region is not known. Say it in a column group of a file of regions: centre, part way or corner".into());
    }
    Ok((far, group))
}

/// Reads the regions of the file from the picture.
fn read(l: &List, s: &Setup) -> Result<Vec<Region>, String> {
    let one = |r: &Spot| -> Result<Region, String> {
        let bad = |e: String| format!("{}: {e}", r.at);
        inside(s.picture, r.area).map_err(bad)?;
        let (far, group) = match (place(s, r.area), r.group) {
            (Ok((far, _)), Some(g)) => (far, g),
            (Ok(both), None) => both,
            // The group was typed, and how far the region is out of the middle of the lens stays unknown.
            (Err(_), Some(g)) => (f64::NAN, g),
            (Err(e), None) => return Err(bad(e)),
        };
        Ok(Region { name: r.name.clone(), area: r.area, far, group, got: reading(s.picture, r.area, s.channel, s.gamma, s.bent) })
    };
    l.rows.iter().map(one).collect()
}

/// Reads the four sides of each dark square, and says what stands against the number that was typed.
fn squares(typed: Option<usize>, limits: bool, s: &Setup) -> Result<Seen, String> {
    let c = chart::find(s.picture, s.channel);
    let (n, places) = (c.squares, c.places());
    let what = "dark squares that lean 2 to 15 deg on a brighter ground, each apart from the others and from the border of the picture";
    let why = match typed {
        _ if n == 0 => Some(format!("no square was found. Wave looks for {what}. Mark the edges in a file of regions instead")),
        Some(t) if n < t => Some(format!("{n} squares were found and {t} were typed: {places}. Wave looks for {what}. Look at the picture on the page, or mark the edges in a file of regions")),
        Some(t) if t != n => Some(format!("{n} squares were found and {t} were typed. Wave looks for {what}. Look at the picture on the page, or mark the edges in a file of regions")),
        None if limits => Some(format!("{n} squares were found. Wave cannot know whether it missed one, so count them in the picture and type find {n} squares when that is right")),
        _ => None,
    };
    let gap = match typed {
        _ if n == 0 => Some("no square was found".to_string()),
        Some(t) if n < t => Some(format!("{n} squares were found and {t} were typed: {places}")),
        Some(t) if n > t => Some(format!("{n} squares were found and {t} were typed")),
        None if limits => Some(format!("{n} squares were found and no number was typed, so one can be missing")),
        _ => None,
    };
    let gap = gap.map(|why| Gap { why, more: typed.is_none_or(|t| n < t), counted: true });
    let held = why.map(|w| open("squares", w)).into_iter().collect();
    let mut notes = vec![format!("{n} dark squares were found. Their sides are named by row, column and side, such as r1c2 left, and {} were read.", c.sides.iter().filter(|x| x.no.is_none()).count())];
    notes.extend(c.notes);
    let one = |x: chart::Side| -> Result<Region, String> {
        let (far, group) = place(s, x.area)?;
        let got = match x.no {
            Some(why) => Err(why),
            None => reading(s.picture, x.area, s.channel, s.gamma, s.bent),
        };
        Ok(Region { name: x.name, area: x.area, far, group, got })
    };
    Ok(Seen { regions: c.sides.into_iter().map(one).collect::<Result<_, _>>()?, held, notes, gap })
}

/// The regions as a file that can be typed after `regions` the next time.
pub fn as_list(regions: &[Region]) -> String {
    let mut o = "name,x,y,width,height\n".to_string();
    for r in regions {
        let [x, y, w, h] = r.area;
        o += &format!("{},{x},{y},{w},{h}\n", r.name);
    }
    o
}

/// One metric of some regions, or the first of them that has none.
fn all<'a>(regions: impl Iterator<Item = &'a Region>, m: &Metric) -> Result<Vec<Found>, String> {
    regions
        .map(|r| match &r.got {
            Ok(g) => Ok(sharp::find(g, m)),
            Err(_) => Err(format!("region {} has no MTF, and a number without it would hide that", r.name)),
        })
        .collect()
}

fn mean(f: &[Found]) -> Found {
    let n = f.len() as f64;
    // None when one of them is over the end of the curve.
    let v = f.iter().map(|x| x.v).sum::<Option<f64>>().map(|v| v / n);
    Found { v, lo: f.iter().map(|x| x.lo).sum::<f64>() / n, hi: f.iter().map(|x| x.hi).sum::<f64>() / n }
}

fn least(f: &[Found]) -> Found {
    let low = |of: fn(&Found) -> f64| f.iter().map(of).fold(f64::INFINITY, f64::min);
    let v = low(|x| x.v.unwrap_or(f64::INFINITY));
    Found { v: v.is_finite().then_some(v), lo: low(|x| x.lo), hi: low(|x| x.hi) }
}

fn group(regions: &[Region], g: usize, m: &Metric) -> Result<Vec<Found>, String> {
    if !regions.iter().any(|r| r.group == g) {
        return Err(format!("no region lies in the group {}", GROUPS[g]));
    }
    all(regions.iter().filter(|r| r.group == g), m)
}

/// The weighted mean, and the groups that it was made without.
fn weighted(regions: &[Region], weights: &[f64; 3], m: &Metric) -> Result<(Found, Vec<&'static str>), String> {
    let (mut v, mut lo, mut hi, mut sum, mut without) = (Some(0_f64), 0_f64, 0_f64, 0_f64, vec![]);
    for (g, w) in weights.iter().enumerate() {
        if !regions.iter().any(|r| r.group == g) {
            without.push(GROUPS[g]);
            continue;
        }
        // Also with a weight of 0: a region without an MTF is told.
        let f = mean(&group(regions, g, m)?);
        if *w > 0. {
            v = v.zip(f.v).map(|(a, b)| a + w * b);
            lo += w * f.lo;
            hi += w * f.hi;
            sum += w;
        }
    }
    if regions.is_empty() {
        return Err("there is no region".into());
    }
    if sum <= 0. {
        return Err("every group with a region has the weight 0".into());
    }
    Ok((Found { v: v.map(|v| v / sum), lo: lo / sum, hi: hi / sum }, without))
}

/// The lowest region over the highest one.
fn ratio(regions: &[Region], m: &Metric) -> Result<Found, String> {
    if regions.len() < 2 {
        return Err("one region has no ratio; two are needed".into());
    }
    let f = all(regions.iter(), m)?;
    let low = least(&f);
    let top = |of: fn(&Found) -> f64| f.iter().map(of).fold(0_f64, f64::max);
    let high = top(|x| x.v.unwrap_or(f64::INFINITY));
    Ok(Found { v: low.v.filter(|_| high.is_finite() && high > 0.).map(|v| v / high), lo: low.lo.max(0.) / top(|x| x.hi), hi: (low.hi / top(|x| x.lo)).min(1.) })
}

/// MTF50 of one picture in a few numbers. None where a region without an MTF would be hidden, or where the curve does not fall that low.
#[derive(Default)]
pub struct Field {
    /// The region with the lowest one.
    pub lowest: Option<(String, f64)>,
    /// The means of centre, part way and corner.
    pub groups: [Option<f64>; 3],
    pub weighted: Option<f64>,
}

/// `short`: whether the regions are not known to be all of them. Then there is no mean, and the lowest is that of the regions there are.
pub fn field(regions: &[Region], weights: &[f64; 3], short: bool) -> Field {
    let m = sharp::shown().remove(0);
    let one = |r: &Region| r.got.as_ref().ok().and_then(|g| sharp::find(g, &m).v).map(|v| (r.name.clone(), v));
    let all: Option<Vec<(String, f64)>> = regions.iter().map(one).collect();
    Field {
        lowest: all.and_then(|a| a.into_iter().min_by(|a, b| a.1.total_cmp(&b.1))),
        groups: std::array::from_fn(|g| if short { None } else { group(regions, g, &m).ok().and_then(|f| mean(&f).v) }),
        weighted: if short { None } else { weighted(regions, weights, &m).ok().and_then(|f| f.0.v) },
    }
}

/// "MTF50 0.2101 cy/px at the lowest, in K1; centre mean 0.3201".
pub fn in_words(f: &Field) -> String {
    let mut all = vec![f.lowest.as_ref().map_or("MTF50 not known in every region".to_string(), |(n, v)| format!("MTF50 {v:.4} cy/px at the lowest, in {n}"))];
    all.extend(f.groups.iter().zip(GROUPS).filter_map(|(v, g)| v.map(|v| format!("{g} mean {v:.4}"))));
    all.extend(f.weighted.map(|v| format!("weighted mean {v:.4}")));
    all.join("; ")
}

/// Something that has no answer and that no single limit asked for.
pub fn open(place: &str, why: String) -> Held {
    Held { place: place.into(), what: String::new(), v: V::NotChecked, value: None, found: String::new(), span: None, k: 1., why }
}

/// What the limits are about, and the limits. They need no picture, so a wrong one is told at once.
pub fn limits(cells: &[String], scale: &Scale, from: &Where) -> Result<Vec<(Of, Ask)>, String> {
    let limits: Vec<(Of, Ask)> = cells.iter().map(|c| limit_on(c, scale)).collect::<Result<_, _>>()?;
    if let Where::File(l) = from {
        for (of, _) in &limits {
            if let Of::One(n) = of {
                if !l.rows.iter().any(|r| norm(&r.name) == *n) {
                    return Err(format!("{} has no region {n}", l.path));
                }
            }
        }
    }
    Ok(limits)
}

/// Reads the regions of one picture. `limits`: whether any was typed.
pub fn see(from: &Where, limits: bool, s: &Setup) -> Result<Seen, String> {
    match from {
        Where::File(l) => {
            let why = "the last row of the file of regions was not used, because it has no line end";
            let gap = l.dropped.then(|| Gap { why: why.into(), more: true, counted: false });
            Ok(Seen { regions: read(l, s)?, held: vec![], notes: vec![], gap })
        }
        Where::Squares(n) => squares(*n, limits, s),
    }
}

/// What each picture says, in one list: once when all of them say it, else with the name of the picture before it.
pub fn said(names: &[String], own: &[Vec<String>]) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for (name, notes) in names.iter().zip(own) {
        for n in notes {
            let text = if own.iter().all(|o| o.contains(n)) { n.clone() } else { format!("{name}: {n}") };
            if !out.contains(&text) {
                out.push(text);
            }
        }
    }
    out
}

/// Whether two areas can hold the same edge: their middles are no further apart than the longer side of the first one.
fn near(a: [usize; 4], b: [usize; 4]) -> bool {
    [0, 1].iter().all(|&i| (2 * a[i] + a[i + 2]).abs_diff(2 * b[i] + b[i + 2]) <= 2 * a[2].max(a[3]))
}

/// The regions of all pictures of one unit as one list, by their names. A region that a picture does not have is open.
pub fn join(names: &[String], seen: Vec<Seen>) -> (Vec<Region>, Vec<Held>) {
    let mut sets = seen.into_iter().map(|s| s.regions);
    let first = sets.next().unwrap_or_default();
    let mut others: Vec<Vec<Region>> = sets.collect();
    if others.is_empty() {
        return (first, vec![]);
    }
    let mut regions = vec![];
    for Region { name, area, far, group, got } in first {
        let mut all = vec![got];
        for set in &mut others {
            // Found squares are named by row and column, so after the camera has moved the same name can be a different edge.
            all.push(match set.iter().position(|r| r.name == name).map(|i| set.remove(i)) {
                Some(r) if near(area, r.area) => r.got,
                Some(_) => Err("the region with this name lies somewhere else in the picture, so it is a different edge".into()),
                None => Err("no region with this name was found".into()),
            });
        }
        regions.push(Region { name, area, far, group, got: together(names, all) });
    }
    let more = others.iter().zip(&names[1..]).flat_map(|(set, name)| set.iter().map(move |r| (r, name)));
    let held = more.map(|(r, name)| open(&format!("region {}", r.name), format!("it was found in {name} and not in {}", names[0]))).collect();
    (regions, held)
}

/// Holds each limit against what was read. `gap`: why more regions can be missing.
fn hold(regions: &[Region], limits: &[(Of, Ask)], weights: &[f64; 3], gap: Option<&Gap>) -> Vec<Held> {
    let mut all_held = vec![];
    for (of, a) in limits {
        let mut held = vec![];
        let (place, what) = (of.name(), a.metric.name());
        let one = |f: Result<Found, String>| match f {
            Ok(f) => sharp::judge(&place, &what, a, &f),
            Err(why) => sharp::unheld(&place, a, why),
        };
        match of {
            // In a file of regions this was refused before.
            Of::One(n) if !regions.iter().any(|r| norm(&r.name) == *n) => held.push(sharp::unheld(&place, a, "no region with this name was found".into())),
            Of::Each | Of::One(_) => {
                for r in regions.iter().filter(|r| *of == Of::Each || *of == Of::One(norm(&r.name))) {
                    // One without an MTF has a line of its own below.
                    if let Ok(g) = &r.got {
                        held.push(sharp::judge(&format!("region {}", r.name), &what, a, &sharp::find(g, &a.metric)));
                    }
                }
            }
            Of::Mean(g) => held.push(one(group(regions, *g, &a.metric).map(|f| mean(&f)))),
            Of::Least(g) => held.push(one(group(regions, *g, &a.metric).map(|f| least(&f)))),
            Of::Ratio => held.push(one(ratio(regions, &a.metric))),
            Of::Weighted => match weighted(regions, weights, &a.metric) {
                Ok((f, without)) => {
                    let mut h = sharp::judge(&place, &what, a, &f);
                    if !without.is_empty() {
                        h.found = format!("{} (no region lies in: {})", h.found, without.join(", "));
                    }
                    held.push(h);
                }
                Err(why) => held.push(sharp::unheld(&place, a, why)),
            },
        }
        all_held.extend(held.into_iter().map(|h| match gap {
            Some(g) => g.leaves(of, a, h),
            None => h,
        }));
    }
    all_held
}

/// Holds the limits against the pictures of one unit, whose names stand in the same order.
pub fn work(rule: &Rule, names: &[String], mut seen: Vec<Seen>) -> Answer {
    let (limits, weights) = (rule.limits, &rule.weights);
    let (mut held, mut pictures, mut alone, mut left, mut more) = (vec![], vec![], vec![], vec![], vec![]);
    let mut gap: Option<Gap> = None;
    for (name, s) in names.iter().zip(&mut seen) {
        if let Some(g) = &s.gap {
            let first = gap.get_or_insert_with(|| if names.len() > 1 && g.counted { Gap { why: format!("in {name} {}", g.why), ..g.clone() } } else { g.clone() });
            first.more &= g.more;
        }
        for mut h in s.held.drain(..) {
            if names.len() > 1 {
                h.why = format!("{name}: {}", h.why);
            }
            held.push(h);
        }
        more.push(std::mem::take(&mut s.notes));
        if names.len() > 1 {
            pictures.push((name.clone(), field(&s.regions, weights, s.gap.is_some())));
            alone.push(hold(&s.regions, limits, weights, s.gap.as_ref()));
            left.push(s.left_out());
        }
    }
    let (regions, odd) = join(names, seen);
    held.extend(odd);
    let mut metrics: Vec<Metric> = vec![];
    for (_, a) in limits {
        if !metrics.contains(&a.metric) {
            metrics.push(a.metric.clone());
        }
    }
    if metrics.is_empty() {
        metrics.push(sharp::shown().remove(0));
    }
    let say = |m: &Metric, f: &Found| match m {
        Metric::At(..) => format!("{} {}", m.name(), sharp::words(f, 1., "")),
        Metric::Level(_) => format!("{} {}{}", m.name(), sharp::words(f, 1., "cy/px"), f.v.map_or(String::new(), |v| rule.scale.also(v))),
    };
    let mut told: Vec<Item> = pictures.iter().map(|(name, f)| Item::tagged("Picture", name, V::Pass, in_words(f))).collect();
    for r in &regions {
        if let Ok(g) = &r.got {
            let numbers: Vec<String> = metrics.iter().map(|m| say(m, &sharp::find(g, m))).collect();
            told.push(Item::tagged("Region", &r.name, V::Pass, format!("{}, {}, {}. {}", GROUPS[r.group], out(r.far), g.lean(), numbers.join("; "))));
        }
    }
    let of = gap.as_ref().map_or(String::new(), |g| format!(" (only of the {})", g.found()));
    for m in &metrics {
        for (g, name) in GROUPS.iter().enumerate() {
            if let Ok(f) = group(&regions, g, m) {
                told.push(Item::tagged("Group", name, V::Pass, format!("{} region{}. Mean {}. Minimum {}{of}", f.len(), if f.len() == 1 { "" } else { "s" }, say(m, &mean(&f)), say(m, &least(&f)))));
            }
        }
        if let Ok((f, _)) = weighted(&regions, weights, m) {
            told.push(Item::tagged("Weighted", "mean", V::Pass, format!("{}{of}", say(m, &f))));
        }
        if let Ok(f) = ratio(&regions, m) {
            told.push(Item::tagged("Minimum", "over maximum", V::Pass, format!("{} {}{of}", m.name(), sharp::words(&f, 1., ""))));
        }
    }
    let mut result = hold(&regions, limits, weights, gap.as_ref());
    sharp::temper(&mut result, names, &alone, &left);
    held.extend(result);
    for r in &regions {
        if let Err(why) = &r.got {
            held.push(open(&format!("region {}", r.name), format!("no MTF, so no limit on it was checked: {why}")));
        }
    }
    if matches!(rule.from, Where::File(l) if l.dropped) {
        let l = lost("regions");
        held.push(open(&l.what, l.text));
    }
    let [a, b] = rule.borders;
    let mut notes = vec![
        format!("A region is in the centre up to {} % of the way from the middle of the picture to a corner, part way up to {} %, and in the corner beyond, unless the file says its group.", fmt(a), fmt(b)),
        format!("The weights are {} for the centre, {} for part way and {} for the corner. The doubt of a mean is the mean of the doubts.", fmt(weights[0]), fmt(weights[1]), fmt(weights[2])),
    ];
    notes.extend(said(names, &more));
    for r in &regions {
        for (warning, say) in r.got.iter().flat_map(Reading::told) {
            notes.push(format!("{} {}: {say}.", if warning { "Warning, region" } else { "Region" }, r.name));
        }
    }
    Answer { regions, pictures, told, held, notes, short: gap.is_some() }
}
