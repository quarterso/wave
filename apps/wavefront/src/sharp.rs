//! MTF50, MTF50P, MTF30 and MTF20 of an edge (`wave edge`), and limits on them.
//!
//! MTFnn is the first frequency at which the MTF falls under nn percent of its value at zero, and MTFnnP under nn percent of its peak. The
//! search goes up to 1 cy/px in steps of 0.005 with a straight line between two steps. The doubt of the MTF is turned into one of the
//! frequency by the same search on the curve less its doubt and on the curve plus its doubt.

use super::cmd::*;
use super::edge::Reading;
use super::{fmt, number_and_unit};

/// Steps of the curve from 0 to 1 cy/px.
pub const STEPS: usize = 200;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Level {
    pub name: &'static str,
    share: f64,
    /// Against the peak of the curve, and not against its value at zero.
    peak: bool,
}

const LEVELS: [Level; 6] = [
    Level { name: "MTF50", share: 0.5, peak: false },
    Level { name: "MTF50P", share: 0.5, peak: true },
    Level { name: "MTF30", share: 0.3, peak: false },
    Level { name: "MTF20", share: 0.2, peak: false },
    Level { name: "MTF30P", share: 0.3, peak: true },
    Level { name: "MTF20P", share: 0.2, peak: true },
];

/// The levels that are printed when no limit is given.
pub fn shown() -> Vec<Metric> {
    LEVELS[..4].iter().map(|l| Metric::Level(*l)).collect()
}

#[derive(Clone, PartialEq, Debug)]
pub enum Metric {
    /// The MTF at so many cycles for a pixel, and its name as it was typed: "mtf 72 lp/mm".
    At(f64, String),
    Level(Level),
}

impl Metric {
    pub fn name(&self) -> String {
        match self {
            Metric::At(_, typed) => typed.clone(),
            Metric::Level(l) => l.name.to_string(),
        }
    }
}

/// The pixel pitch in mm and the height of the whole picture in pixels, as they were typed.
#[derive(Clone, Copy, Default, Debug)]
pub struct Scale {
    pub pixel: Option<f64>,
    pub height: Option<f64>,
}

impl Scale {
    /// How much one cycle for a pixel is in this unit, and how the unit is written.
    pub fn unit(&self, u: &str) -> Result<(f64, &'static str), String> {
        let pitch = || self.pixel.ok_or_else(|| format!("{u} needs the pixel pitch: pixel 3.45 um"));
        let height = || self.height.ok_or_else(|| format!("{u} needs the height of the whole picture from the camera: picture height 2592 px"));
        match u.to_lowercase().as_str() {
            "cy/px" | "cycles/pixel" | "c/px" => Ok((1., "cy/px")),
            "lp/mm" => Ok((1. / pitch()?, "lp/mm")),
            "cy/mm" | "cycles/mm" => Ok((1. / pitch()?, "cy/mm")),
            // Two line widths are one pair of lines, which is one cycle.
            "lw/ph" => Ok((2. * height()?, "LW/PH")),
            "lp/ph" => Ok((height()?, "LP/PH")),
            _ => Err(format!("\"{u}\": a frequency is in cy/px, cy/mm, lp/mm, LW/PH or LP/PH")),
        }
    }

    /// The same frequency in the units that the pitch and the height allow: ", 72.46 cy/mm, 1498.2 LW/PH".
    pub fn also(&self, f: f64) -> String {
        let mut o = String::new();
        if let Some(p) = self.pixel {
            o.push_str(&format!(", {}", show(f / p, "cy/mm")));
        }
        if let Some(h) = self.height {
            o.push_str(&format!(", {}", show(2. * h * f, "LW/PH")));
        }
        o
    }
}

/// A number with as many digits as its unit deserves, without the unit.
fn digits(v: f64, unit: &str) -> String {
    match unit {
        "" => d3(v),
        "cy/px" => format!("{v:.4}"),
        "LW/PH" | "LP/PH" => format!("{v:.1}"),
        _ => format!("{v:.2}"),
    }
}

/// The same with its unit.
pub fn show(v: f64, unit: &str) -> String {
    if unit.is_empty() {
        digits(v, unit)
    } else {
        format!("{} {unit}", digits(v, unit))
    }
}

/// What was read, and what it can be at the least and at the most. Frequencies are in cy/px.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Found {
    /// None: the curve does not fall that low up to 1 cy/px, so the value is over 1.
    pub v: Option<f64>,
    pub lo: f64,
    pub hi: f64,
}

/// A curve in STEPS steps up to 1 cy/px: the value, and the least and the most that it can be.
fn fall(c: &[(f64, f64, f64)], l: &Level) -> Found {
    let mut from = 0;
    if l.peak {
        for i in 1..=STEPS / 2 {
            if c[i].0 > c[from].0 {
                from = i;
            }
        }
    }
    let (top, low, high) = c[from];
    let cross = |of: fn(&(f64, f64, f64)) -> f64, peak: f64| -> Option<f64> {
        let over = |i: usize| of(&c[i]) - l.share * peak;
        let i = (from + 1..=STEPS).find(|i| over(*i) < 0.)?;
        let (a, b) = (over(i - 1).max(0.), over(i));
        Some((i as f64 - 1. + a / (a - b)) / STEPS as f64)
    };
    // The least that the curve can be falls first, against the highest that the peak can be, and the other way round.
    Found { v: cross(|c| c.0, top), lo: cross(|c| c.1, high).unwrap_or(1.), hi: cross(|c| c.2, low).unwrap_or(f64::INFINITY) }
}

pub fn find(r: &Reading, m: &Metric) -> Found {
    match m {
        Metric::At(f, _) => {
            Found { v: Some(r.mtf(*f)), lo: r.least(*f), hi: r.most(*f) }
        }
        Metric::Level(l) => fall(&r.curve, l),
    }
}

/// A limit: on what, from where to where in the unit that was typed, and how much one cycle for a pixel is in that unit.
pub struct Ask {
    pub metric: Metric,
    pub span: Span,
    pub k: f64,
}

/// "mtf50 >= 0.25 cy/px", "mtf50p >= 1300 LW/PH" or "mtf 72 lp/mm >= 0.3".
pub fn ask(cell: &str, scale: &Scale) -> Result<Ask, String> {
    let mut s = span(cell)?;
    if let Some(typed) = s.name.strip_prefix("mtf ").map(str::trim) {
        let (v, u) = number_and_unit(typed).ok_or_else(|| format!("\"{cell}\": write it as mtf 72 lp/mm >= 0.3 or as mtf50 >= 0.25 cy/px"))?;
        let f = v / scale.unit(&u)?.0;
        if !(f > 0. && f <= 0.5 + 1e-9) {
            return Err(format!("\"{typed}\" is {} cy/px; a limit on the MTF is held above 0 and up to 0.5 cy/px, the Nyquist frequency", fmt(f)));
        }
        if !s.unit.is_empty() || [s.lo, s.hi].iter().any(|l| l.is_finite() && !(0. ..=1.).contains(l)) {
            return Err(format!("\"{cell}\": the MTF is a number from 0 to 1"));
        }
        let metric = Metric::At(f, s.name.clone());
        return Ok(Ask { metric, span: s, k: 1. });
    }
    let level = LEVELS.iter().find(|l| l.name.eq_ignore_ascii_case(&s.name)).ok_or_else(|| format!("\"{}\" is not read; there are mtf50, mtf30 and mtf20, each also against the peak as mtf50p, and mtf at a frequency", s.name))?;
    if s.unit.is_empty() {
        return Err(format!("\"{cell}\": say the unit: cy/px, cy/mm, lp/mm, LW/PH or LP/PH"));
    }
    let (k, unit) = scale.unit(&s.unit)?;
    if [s.lo, s.hi].iter().any(|l| l.is_finite() && !(*l > 0. && l / k <= 1. + 1e-9)) {
        return Err(format!("\"{cell}\": a limit lies above 0 and up to 1 cy/px, which is {} here", show(k, unit)));
    }
    s.unit = unit.to_string();
    Ok(Ask { metric: Metric::Level(*level), span: s, k })
}

/// "mtf50 >= 0.5", for the lowest over the highest, which has no unit.
pub fn ratio(cell: &str) -> Result<Ask, String> {
    let s = span(cell)?;
    let level = LEVELS.iter().find(|l| l.name.eq_ignore_ascii_case(&s.name)).ok_or_else(|| format!("\"{cell}\": the lowest over the highest is held for mtf50, mtf30, mtf20 and the same with p, as in min over max mtf50 >= 0.5"))?;
    if !s.unit.is_empty() || [s.lo, s.hi].iter().any(|l| l.is_finite() && !(0. ..=1.).contains(l)) {
        return Err(format!("\"{cell}\": the lowest over the highest is a number from 0 to 1 without a unit"));
    }
    Ok(Ask { metric: Metric::Level(*level), span: s, k: 1. })
}

/// One limit, held against one thing.
pub struct Held {
    /// The edge or the group. Empty when there is one edge only.
    pub place: String,
    pub what: String,
    pub v: V,
    /// In the unit of the limit.
    pub value: Option<f64>,
    pub found: String,
    /// The limit; None when nothing could be held against it.
    pub span: Option<Span>,
    /// How much one cycle for a pixel is in the unit of the limit.
    pub k: f64,
    /// Why it was not checked, or what a reader has to know beside the result.
    pub why: String,
}

impl Held {
    /// Whether the value itself, without its doubt, is outside the limit. One without a number is over the end of the curve.
    fn misses(&self) -> bool {
        self.span.as_ref().is_some_and(|s| self.value.map_or(s.hi.is_finite(), |v| v < s.lo || v > s.hi))
    }

    pub fn item(&self) -> Item {
        let what = [self.place.as_str(), self.what.as_str()].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" ");
        let against = self.span.as_ref().map_or(String::new(), |s| format!(", against {}", s.show()));
        let text = match (self.found.is_empty(), self.why.is_empty()) {
            (true, _) => self.why.clone(),
            (false, true) => format!("{}{against}", self.found),
            (false, false) => format!("{}{against}. {}", self.found, self.why),
        };
        Item::new(&what, self.v, text)
    }
}

/// The value with its doubt, in a unit of which one cycle for a pixel has `k`.
pub fn words(f: &Found, k: f64, unit: &str) -> String {
    match f.v {
        None if unit.is_empty() => format!("{} or more", d3(f.lo)),
        None => format!("over {}, where the curve ends", show(k, unit)),
        Some(v) if unit.is_empty() && ((f.hi - v) - (v - f.lo)).abs() < 1e-9 => format!("{} with a doubt of {}", d3(v), d3(v - f.lo)),
        Some(v) if f.hi.is_finite() => format!("{}, {} to {} with its doubt", show(v * k, unit), digits(f.lo * k, unit), show(f.hi * k, unit)),
        Some(v) => format!("{}, {} or more with its doubt", show(v * k, unit), show(f.lo * k, unit)),
    }
}

/// A limit that could not be held against anything, with the reason.
pub fn unheld(place: &str, a: &Ask, why: String) -> Held {
    Held { place: place.into(), what: a.metric.name(), v: V::NotChecked, value: None, found: String::new(), span: Some(copy(&a.span)), k: a.k, why }
}

fn copy(s: &Span) -> Span {
    Span { name: s.name.clone(), lo: s.lo, hi: s.hi, unit: s.unit.clone() }
}

/// A limit that the mean of several pictures passes and that one of them alone fails is no PASS: the next picture can be like that one. `alone` has the same
/// limits held against each picture by itself. `left`: whether a pixel in the rise of an edge was left out in it. Its doubt is wider then, so a FAIL can read as too
/// close to call. That must not make a PASS of the mean, so there it is enough that the value misses the limit.
pub fn temper(held: &mut [Held], names: &[String], alone: &[Vec<Held>], left: &[bool]) {
    fn limit(h: &Held) -> Option<String> {
        h.span.as_ref().map(Span::show)
    }
    for h in held.iter_mut().filter(|h| h.v == V::Pass) {
        let same = |o: &Held| o.place == h.place && o.what == h.what && limit(o) == limit(h);
        let failed = |o: &Held, left: bool| o.v == V::Fail || (left && o.v == V::NotChecked && o.misses());
        let bad: Vec<(&String, &Held)> = names.iter().zip(alone).zip(left).filter_map(|((n, all), left)| all.iter().find(|o| same(o) && failed(o, *left)).map(|o| (n, o))).collect();
        let Some((name, one)) = bad.first() else { continue };
        let more = if bad.len() > 1 { format!(" and {} more", bad.len() - 1) } else { String::new() };
        let why = if one.v == V::Fail {
            format!("The mean passes, but {name}{more} alone fails with {}. Find out why the pictures differ", one.found)
        } else {
            format!("The mean passes, but {name}{more} alone can fail with {}. A pixel was left out in that picture. Mark its areas without the pixel, or take a new picture", one.found)
        };
        h.v = V::NotChecked;
        h.why = why;
    }
}

pub fn judge(place: &str, what: &str, a: &Ask, f: &Found) -> Held {
    let v = a.span.verdict(f.lo * a.k, f.hi * a.k);
    let why = if v == V::NotChecked { "Too close to call".to_string() } else { String::new() };
    Held { place: place.into(), what: what.into(), v, value: f.v.map(|v| v * a.k), found: words(f, a.k, &a.span.unit), span: Some(copy(&a.span)), k: a.k, why }
}
