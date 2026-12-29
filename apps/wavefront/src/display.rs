//! Displays: pixels per degree, white point, colour uniformity and colour temperature, against a written limit.
//!
//! The space, the white and the formula are the spec's: none of them is assumed. CIE 1931 xy and CIE 1976 u'v' are two ways of
//! writing one colour and are converted exactly:
//!   u' = 4x / (-2x + 12y + 3)   v' = 9y / (-2x + 12y + 3)   x = 9u' / (6u' - 16v' + 12)   y = 4v' / (6u' - 16v' + 12)
//! (Wikipedia, "CIELUV", opened 2026-12-21). A distance in one is not a distance in the other.

use super::bright::{pick, same_point, Pt, Scope};
use super::own::{at_most, place, req, Got, Own, P};
use super::{fmt, limit, unit, Dim, Req, Row};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Space {
    Xy1931,
    Uv1976,
}

impl Space {
    pub fn name(self) -> &'static str {
        match self { Space::Xy1931 => "1931 xy", Space::Uv1976 => "1976 u'v'" }
    }
    fn read(c: &str) -> Result<Space, String> {
        let t: String = c.to_lowercase().replace(['\u{2019}', '\u{2032}'], "'").split_whitespace().collect();
        match t.trim_start_matches("cie") {
            "1931xy" => Ok(Space::Xy1931),
            "1976u'v'" => Ok(Space::Uv1976),
            _ => Err(format!("\"{c}\" does not name a colour space Wave uses: write 1931 xy or 1976 u'v', with the year and the primes (u and v without primes are the 1960 space, and x10 y10 another observer)")),
        }
    }
    /// The two quantities of this space in a measured file.
    fn rows(self) -> [&'static str; 2] {
        match self { Space::Xy1931 => ["chromaticity x", "chromaticity y"], Space::Uv1976 => ["chromaticity u'", "chromaticity v'"] }
    }
    fn other(self) -> Space {
        match self { Space::Xy1931 => Space::Uv1976, Space::Uv1976 => Space::Xy1931 }
    }
    fn to_xy(self, c: [f64; 2]) -> [f64; 2] {
        if self == Space::Xy1931 { c } else { let d = 6. * c[0] - 16. * c[1] + 12.; [9. * c[0] / d, 4. * c[1] / d] }
    }
    fn of_xy(self, c: [f64; 2]) -> [f64; 2] {
        if self == Space::Xy1931 { c } else { let d = -2. * c[0] + 12. * c[1] + 3.; [4. * c[0] / d, 9. * c[1] / d] }
    }
    /// A colour has x and y above 0 and no more than 1 together.
    fn possible(self, c: [f64; 2]) -> bool {
        let [x, y] = self.to_xy(c);
        x > 0. && y > 0. && x + y <= 1.
    }
}

/// The formulas for the correlated colour temperature.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Formula {
    McCamy,
    HernandezAndres,
}

impl Formula {
    pub fn name(self) -> &'static str {
        match self { Formula::McCamy => "McCamy", Formula::HernandezAndres => "Hernandez-Andres" }
    }
    /// McCamy: 449 n^3 + 3525 n^2 + 6823.3 n + 5520.33 with n = (x - 0.3320) / (0.1858 - y), under 2 K off from 2856 to
    /// 6504 K. Constants, range and error from Wikipedia, "Correlated color temperature", opened 2026-12-21; McCamy's own
    /// paper (1992) was not opened. The page printed the signs of the polynomial for n = (x - xe) / (y - ye), which is how
    /// Hernandez-Andres eq 2 defines n, beside a definition with the other sign: with that one D65 would come out at 4663 K.
    /// The signs here give D65 (0.3127, 0.3290) 6505 K and illuminant A (0.44757, 0.40745) 2857 K.
    ///
    /// Hernandez-Andres, Lee and Romero, Applied Optics 38, 5703 (1999), eq 3 and table 2 (opened 2026-12-21): under 1.74 %
    /// off on their daylight, 3000 to 50000 K.
    fn kelvin(self, [x, y]: [f64; 2]) -> f64 {
        match self {
            Formula::McCamy => {
                let n = (x - 0.3320) / (0.1858 - y);
                ((449. * n + 3525.) * n + 6823.3) * n + 5520.33
            }
            Formula::HernandezAndres => {
                let n = (x - 0.3366) / (y - 0.1735);
                -949.86315 + 6253.80338 * (-n / 0.92159).exp() + 28.70599 * (-n / 0.20039).exp() + 0.00004 * (-n / 0.07125).exp()
            }
        }
    }
    /// The range in kelvin. McCamy's ends lie 2 K outside the stated ones, which is its error: D65 is 6505 K by it. The other
    /// one goes to 50000 K, but the check against the locus stops at 15000 K.
    fn range(self) -> (f64, f64) {
        match self { Formula::McCamy => (2854., 6506.), Formula::HernandezAndres => (3000., 15000.) }
    }
    fn error(self, k: f64) -> f64 {
        match self { Formula::McCamy => 2., Formula::HernandezAndres => 0.0174 * k }
    }
}

/// The temperature of the nearest point of the Planckian locus and the distance to it, in CIE 1960 uv (u = u', v = 2/3 v').
/// The locus is Krystek's approximation, 1000 to 15000 K, under 0.0001 off (Wikipedia, "Planckian locus", opened 2026-12-21).
/// Searched in reciprocal temperature, in which the locus runs evenly.
fn nearest(xy: [f64; 2]) -> (f64, f64) {
    let [u, v] = Space::Uv1976.of_xy(xy);
    let v = v / 1.5;
    let away = |mired: f64| {
        let t = 1e6 / mired;
        let lu = (0.860117757 + 1.54118254e-4 * t + 1.28641212e-7 * t * t) / (1. + 8.42420235e-4 * t + 7.08145163e-7 * t * t);
        let lv = (0.317398726 + 4.22806245e-5 * t + 4.20481691e-8 * t * t) / (1. - 2.89741816e-5 * t + 1.61456053e-7 * t * t);
        (u - lu).hypot(v - lv)
    };
    let (low, high) = (1e6 / 15000., 1000.);
    let steps = 1000;
    let step = (high - low) / f64::from(steps);
    let best = (0..=steps).map(|i| low + step * f64::from(i)).min_by(|a, b| away(*a).total_cmp(&away(*b))).unwrap_or(low);
    let (mut a, mut b) = ((best - step).max(low), (best + step).min(high));
    for _ in 0..60 {
        let (p, q) = (a + (b - a) / 3., b - (b - a) / 3.);
        if away(p) <= away(q) { b = q } else { a = p }
    }
    let m = (a + b) / 2.;
    (1e6 / m, away(m))
}

// ---------------------------------------------------------------- the spec lines

pub(super) fn parse_ppd(cells: &[&str]) -> Result<Req, String> {
    if !(3..=4).contains(&cells.len()) {
        return Err(format!("{} cells found, 3 expected: pixels per degree, field 0, >= 20 ppd   or   pixels per degree, whole field, >= 15 ppd, 9 points", cells.len()));
    }
    let scope = place(cells[1], cells.get(3))?;
    let (lo, hi, u) = limit(cells[2])?;
    if !matches!(unit(&u), Some((Dim::PixDeg, _))) {
        return Err(format!("the limit of pixels per degree needs its unit, ppd, not \"{u}\""));
    }
    if lo.iter().chain(&hi).any(|v| *v <= 0.) {
        return Err("a limit on pixels per degree lies above 0".into());
    }
    Ok(req("pixels per degree", lo, hi, Own::Ppd(scope)))
}

pub(super) fn parse_white(cells: &[&str]) -> Result<Req, String> {
    if !(5..=6).contains(&cells.len()) {
        return Err(format!("{} cells found, 5 expected: white point, 1931 xy, 0.3127 0.3290, point P5, <= 0.005   (or whole field, <= 0.005, 9 points)", cells.len()));
    }
    let space = Space::read(cells[1])?;
    let n: Vec<f64> = cells[2].split_whitespace().filter_map(|t| t.parse().ok()).collect();
    let white = match n.as_slice() {
        [a, b] if cells[2].split_whitespace().count() == 2 && space.possible([*a, *b]) => [*a, *b],
        _ => return Err(format!("\"{}\" is not a white point: write its two coordinates in {}, such as 0.3127 0.3290 for D65 in 1931 xy. A name alone (D65) is not read", cells[2], space.name())),
    };
    let scope = place(cells[3], cells.get(5))?;
    Ok(req("white point", None, Some(plain(cells[4], "the distance from the white point")?), Own::White(space, white, scope)))
}

fn plain(cell: &str, what: &str) -> Result<f64, String> {
    match at_most(cell, what)? {
        (m, u) if u.is_empty() && m < 1. => Ok(m),
        (_, u) if !u.is_empty() => Err(format!("a limit on {what} is a plain number in the space that is named, without \"{u}\"")),
        _ => Err(format!("a limit on {what} lies below 1")),
    }
}

pub(super) fn parse_colour(cells: &[&str]) -> Result<Req, String> {
    if cells.len() != 5 {
        return Err(format!("{} cells found, 5 expected: colour uniformity, 1976 u'v', largest pair, <= 0.010, 9 points   (or from point P5 for largest pair)", cells.len()));
    }
    let space = Space::read(cells[1])?;
    let how = cells[2].to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ");
    let from = if how == "largest pair" {
        None
    } else if how.starts_with("from ") {
        // After the first space of any kind: a no-break space from a sheet or a PDF is two bytes long.
        let named = cells[2].trim().split_once(char::is_whitespace).map_or("", |x| x.1).trim();
        match super::bright::scope_of(named)? {
            Scope::Whole(_) => return Err("a colour uniformity is held against one point: from point P5".into()),
            s => Some(s),
        }
    } else {
        return Err(format!("\"{}\" does not say how colour uniformity is counted: write largest pair (the two points that are farthest apart) or from point P5 (the farthest from that point)", cells[2]));
    };
    let most = plain(cells[3], "colour uniformity")?;
    Ok(req("colour uniformity", None, Some(most), Own::Colour(space, from, super::bright::asked_points(cells[4])?)))
}

pub(super) fn parse_temperature(cells: &[&str]) -> Result<Req, String> {
    if !(4..=5).contains(&cells.len()) {
        return Err(format!("{} cells found, 4 expected: colour temperature, McCamy, point P5, 6000 .. 6500 K   (the formula is named: McCamy or Hernandez-Andres)", cells.len()));
    }
    let f = match super::norm(cells[1]).replace('é', "e").replace('á', "a").as_str() {
        "mccamy" => Formula::McCamy,
        "hernandez andres" => Formula::HernandezAndres,
        _ => return Err(format!("\"{}\" is not a colour temperature formula Wave has: name McCamy (2856 to 6504 K) or Hernandez-Andres (3000 to 15000 K here)", cells[1])),
    };
    let scope = place(cells[2], cells.get(4))?;
    let (lo, hi, u) = limit(cells[3])?;
    if u != "K" {
        return Err(format!("the limit of a colour temperature needs its unit, K, not \"{u}\""));
    }
    if lo.iter().chain(&hi).any(|v| *v <= 0.) {
        return Err("a colour temperature lies above 0 K".into());
    }
    Ok(req("colour temperature", lo, hi, Own::Temperature(f, scope)))
}

// ---------------------------------------------------------------- the measurements

pub(super) fn ppd(scope: &Scope, rows: &[Row]) -> Got {
    let mut out = vec![];
    for (r, _, name) in pick("pixels per degree", scope, rows)? {
        match unit(&r.unit) {
            Some((Dim::PixDeg, k)) if r.value > 0. => out.push(P::exact(name, r.value * k, String::new())),
            Some((Dim::PixDeg, _)) => return Err(format!("{} pixels per degree (line {}) is not above 0", fmt(r.value), r.line)),
            _ if r.unit.trim().is_empty() => return Err(format!("the measured value has no unit (line {}); the spec is in ppd", r.line)),
            _ => return Err(format!("the measured unit \"{}\" (line {}) cannot be compared with ppd", r.unit.trim(), r.line)),
        }
    }
    Ok((out, None))
}

type Colours = Vec<(Pt, String, [f64; 2])>;

/// The colours that are written in one space, or None when the file has no row of it.
fn written(rows: &[Row], scope: &Scope, space: Space) -> Option<Result<Colours, String>> {
    let [a, b] = space.rows();
    rows.iter().any(|r| r.name == a || r.name == b).then(|| -> Result<Colours, String> {
        let (first, second) = (pick(a, scope, rows)?, pick(b, scope, rows)?);
        for (l, r, there, not) in [(&first, &second, a, b), (&second, &first, b, a)] {
            if let Some(p) = l.iter().find(|p| !r.iter().any(|q| same_point(&p.1, &q.1))) {
                return Err(format!("{} has a {there} (line {}) and no {not}: a colour is two numbers", p.2, p.0.line));
            }
        }
        let mut out = vec![];
        for (r, p, name) in first {
            let Some((s, _, _)) = second.iter().find(|q| same_point(&p, &q.1)) else { continue };
            if let Some(r) = [r, s].into_iter().find(|r| !r.unit.trim().is_empty()) {
                return Err(format!("the {} in line {} has the unit \"{}\"; a chromaticity is a plain number", r.name, r.line, r.unit.trim()));
            }
            let c = [r.value, s.value];
            if !space.possible(c) {
                return Err(format!("{} {} (line {} and line {}) is not a colour in {}: x and y lie above 0 and are at most 1 together", fmt(c[0]), fmt(c[1]), r.line, s.line, space.name()));
            }
            out.push((p, name, c));
        }
        Ok(out)
    })
}

/// The colours of the points in the space that is asked for. A file that gives both spaces has to agree with itself.
fn colours(rows: &[Row], scope: &Scope, space: Space) -> Result<Colours, String> {
    let turn = |v: Colours| -> Colours { v.into_iter().map(|(p, n, c)| (p, n, space.of_xy(space.other().to_xy(c)))).collect() };
    match (written(rows, scope, space), written(rows, scope, space.other())) {
        (Some(a), None) => a,
        (None, Some(b)) => b.map(turn),
        (None, None) => {
            let given = if rows.iter().any(|r| r.name == "colour temperature") { "; a colour temperature in the file is not used, because nothing says by which formula it was worked out" } else { "" };
            Err(format!("no chromaticity in the measured file: it needs two rows for each point, chromaticity x and chromaticity y (1931), or chromaticity u' and chromaticity v' (1976){given}"))
        }
        (Some(a), Some(b)) => {
            let (a, b) = (a?, turn(b?));
            for (l, r) in [(&a, &b), (&b, &a)] {
                for (p, name, c) in l {
                    match r.iter().find(|q| same_point(p, &q.0)) {
                        None => return Err(format!("{name} is given in one colour space and not in the other, and other points in both; give every point the same way")),
                        // 0.002 is a choice of this app: more than rounding to three places can do.
                        Some(q) if (c[0] - q.2[0]).hypot(c[1] - q.2[1]) > 0.002 => return Err(format!("{name} is another colour in 1931 xy than in 1976 u'v'; the file must say which one counts")),
                        _ => {}
                    }
                }
            }
            Ok(a)
        }
    }
}

fn pair(c: [f64; 2]) -> String {
    format!("{:.4} {:.4}", c[0], c[1])
}

pub(super) fn white(space: Space, white: [f64; 2], scope: &Scope, rows: &[Row]) -> Got {
    let pts = colours(rows, scope, space)?.into_iter().map(|(_, name, c)| P::exact(name, (c[0] - white[0]).hypot(c[1] - white[1]), format!("the colour is {}", pair(c)))).collect();
    Ok((pts, None))
}

pub(super) fn uniformity(space: Space, from: Option<&Scope>, asked: usize, rows: &[Row]) -> Got {
    let all = colours(rows, &Scope::Whole(None), space)?;
    if all.len() < 2 {
        return Err(format!("a colour uniformity needs at least 2 distinct points and {} was measured", all.len()));
    }
    let firsts: Vec<&(Pt, String, [f64; 2])> = match from {
        Some(Scope::Point(want, shown)) => vec![all.iter().find(|p| same_point(&p.0, want)).ok_or_else(|| format!("no chromaticity was measured at {shown}, from which the others are counted"))?],
        _ => all.iter().collect(),
    };
    let mut far = (0., firsts[0], &all[0]);
    for a in firsts.iter().copied() {
        for b in &all {
            let d = (a.2[0] - b.2[0]).hypot(a.2[1] - b.2[1]);
            if d > far.0 {
                far = (d, a, b);
            }
        }
    }
    let (d, a, b) = far;
    let say = if d == 0. { format!("all {} points have one colour", all.len()) } else { format!("{} ({}) to {} ({}), of {} points", a.1, pair(a.2), b.1, pair(b.2), all.len()) };
    Ok((vec![P::exact(String::new(), d, say)], Some((all.len(), asked))))
}

pub(super) fn temperature(f: Formula, scope: &Scope, rows: &[Row]) -> Got {
    let mut out = vec![];
    for (_, name, c) in colours(rows, scope, Space::Xy1931)? {
        let (t, off) = nearest(c);
        if off > 0.05 {
            return Err(format!("the colour at {name} ({}) lies {} from the Planckian locus in CIE 1960 uv; more than 0.05 away the CIE uses no colour temperature", pair(c), fmt(off)));
        }
        let k = f.kelvin(c);
        let (low, high) = f.range();
        if !(low..=high).contains(&k) {
            return Err(format!("{} gives {:.0} K at {name}, outside the range in which it is used here ({low:.0} to {high:.0} K)", f.name(), k));
        }
        let doubt = f.error(k).max((k - t).abs());
        out.push(P { name, x: k, lo: k - doubt, hi: k + doubt, say: format!("good to {doubt:.0} K, from x y {}, {off:.4} from the Planckian locus", pair(c)) });
    }
    Ok((out, None))
}
