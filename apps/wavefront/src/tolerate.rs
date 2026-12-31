//! `wave tolerate sensitivity | yield | compensators | inverse LENS.csv INDEX.csv LIST.csv, ...` (rows 55, 56, 57 and 58): what the tolerances
//! of a lens do to its spot, by tracing the lens with its errors. LIST.csv is what `wave tolerances --to` writes.
//!
//! The figure is the worst rms spot radius over the fields; for the sensitivity it can be the merit function of `wave merit` instead. The image plane is found once, for the lens without errors, and then keeps
//! its distance from the last surface: only a compensator that is typed may move it. An error of tilt or decenter turns or shifts the
//! two surfaces of the element about the vertex of the first one; wedge turns the second surface alone; a thickness moves all that follows.
//!
//! The random numbers are those of `wave sensitivity` (splitmix64). Every error is drawn evenly from -tolerance to +tolerance, and
//! tilt, decenter and wedge in an even random direction. A real shop is often better in the middle; that is not assumed.

use std::f64::consts::PI;
use std::io::Write;

use super::cmd::*;
use super::design::{merit, target, values, Target, What};
use super::rays::*;
use super::sensitivity::Rng;
use super::{fmt, number_and_unit, tab, unit, Dim, Outcome};

pub const HELP: &str = "\
wave tolerate: what the tolerances of a lens do to its spot

usage:
  wave tolerate sensitivity  LENS.csv INDEX.csv LIST.csv, LIGHT [, spot rms <= 40 um]
  wave tolerate sensitivity  LENS.csv INDEX.csv LIST.csv, LIGHT, target focal length 100 mm within 0.5 mm, target spot rms 0 um within 10 um [, merit <= 2]
  wave tolerate yield        LENS.csv INDEX.csv LIST.csv, LIGHT, spot rms <= 40 um, yield >= 90 % [, compensate focus]
  wave tolerate compensators LENS.csv INDEX.csv LIST.csv, LIGHT, try focus, try space 1 0.2 mm, try tilt 1-2 10 arcmin
  wave tolerate inverse      LENS.csv INDEX.csv LIST.csv, LIGHT, spot rms <= 40 um, yield >= 90 % [--to loose.csv]

LENS.csv, INDEX.csv and LIGHT (wavelength, beam, field, focus) are those of wave rays. LIST.csv is the list that wave tolerances writes.
  sensitivity    each tolerance alone at both ends (tilt, decenter and wedge up, down and sideways): which one moves the spot most.
                 With a limit, each one alone is held against it. With the target lines of wave merit it is ranked by the merit function
                 instead: which tolerance moves the merit most, and which target each one moves most
  yield          random lenses with all errors at once: the share inside the limit, judged with its 95 % sampling interval
  compensators   the same random lenses with each adjustment in turn: which one brings the spot down most (9 of 10 lenses are below
                 the number that is shown)
  inverse        the loosest tolerances that still meet the yield. Each one gets the same share of the room between the lens without errors
                 and the limit, then all are scaled together. The answer is tried on new random lenses, and that trial is what is judged
  compensate focus                     also: compensate space 1 0.2 mm (the thickness after surface 1, up to 0.2 mm either way),
  compensate tilt 1-2 10 arcmin        compensate decenter 1-2 0.1 mm (the element between surfaces 1 and 2). Several can be typed
  trials 1000, seed 1                  used when not typed (inverse: trials 400); both are printed
Without a compensator the image plane stays where it is for the lens without errors, counted from the last surface. Errors are drawn
evenly over the whole tolerance. A lens that loses rays never counts as good.

exit codes: 0 held (or no limit), 2 a file or line that cannot be read, 3 a limit failed, 5 not checked
";

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Thickness,
    Radius,
    Index,
    Tilt,
    Decenter,
    Wedge,
}

/// One line of the list: the first surface, the second one of an element, and the size in mm, radian or as a plain number.
#[derive(Clone, Debug)]
struct Tol {
    kind: Kind,
    a: usize,
    b: usize,
    size: f64,
    /// What stands before the tolerance in the file, to write the list again, then its number and unit.
    left: String,
    typed: (f64, String),
}

impl Tol {
    fn name(&self) -> String {
        let c: Vec<&str> = self.left.split(',').collect();
        format!("{} {}", c[0], c[2])
    }
    fn turns(&self) -> bool {
        matches!(self.kind, Kind::Tilt | Kind::Decenter | Kind::Wedge)
    }
}

/// The two surfaces of an element from "1-2".
fn pair(sys: &Sys, name: &str) -> Option<(usize, usize)> {
    (0..sys.surfs.len().saturating_sub(1)).find(|i| format!("{}-{}", sys.surfs[*i].name, sys.surfs[i + 1].name) == name).map(|i| (i, i + 1))
}

fn read_list(path: &str, sys: &Sys) -> Result<Vec<Tol>, Outcome> {
    let t = read_text(path).and_then(|x| tab::read(path, &x)).map_err(|e| bad(&e))?;
    if t.head != ["item", "surfaces", "kind", "nominal", "nominal_unit", "tolerance", "tolerance_unit"] {
        return Err(bad(&format!("{path}: this is not a list that wave tolerances writes (item,surfaces,kind,nominal,nominal_unit,tolerance,tolerance_unit)")));
    }
    if t.dropped {
        return Err(Outcome { stdout: String::new(), stderr: format!("wave: {path}: the last line has no line end, so tolerances may be missing. Nothing was worked out; add a line end if the file is whole\n"), code: 5 });
    }
    let mut out = vec![];
    for (n, r) in &t.rows {
        let wrong = |why: &str| bad(&format!("{path}: line {n}: {why}"));
        let one = sys.surfs.iter().position(|s| s.name == r[1].to_lowercase());
        let two = pair(sys, &r[1].to_lowercase());
        let v = tab::num(path, *n, "tolerance", &r[5]).map_err(|e| bad(&e))?;
        if !(v > 0.) {
            return Err(wrong("a tolerance is above 0"));
        }
        let dim = unit(&r[6]);
        let length = dim.and_then(|(d, k)| (d == Dim::Length).then_some(v * k));
        let angle = dim.and_then(|(d, k)| (d == Dim::Angle).then_some((v * k).to_radians()));
        let nominal = |want: f64| r[3].parse::<f64>().is_ok_and(|x| (x - want).abs() <= 2e-6 * want.abs().max(1.));
        let (kind, a, b, size) = match (r[2].as_str(), one, two) {
            ("radius", Some(i), _) => {
                let c = sys.surfs[i].c;
                if c == 0. || !nominal(1. / c) {
                    return Err(wrong("the nominal radius is not that of the lens, so the list belongs to a different one"));
                }
                let size = if r[6] == "%" { Some(v / 100. / c.abs()) } else { length };
                if size.is_some_and(|s| s >= 0.5 / c.abs()) {
                    return Err(wrong("a tolerance of half the radius or more is no tolerance"));
                }
                (Kind::Radius, i, i, size)
            }
            ("thickness", Some(i), _) => {
                if !nominal(sys.surfs[i].t) {
                    return Err(wrong("the nominal thickness is not that of the lens, so the list belongs to a different one"));
                }
                (Kind::Thickness, i, i, length)
            }
            ("index", _, Some((i, j))) => {
                if r[3].to_uppercase() != sys.surfs[i].glass {
                    return Err(wrong("the glass is not that of the lens, so the list belongs to a different one"));
                }
                (Kind::Index, i, j, r[6].is_empty().then_some(v))
            }
            ("tilt", _, Some((i, j))) => (Kind::Tilt, i, j, angle),
            ("decenter", _, Some((i, j))) => (Kind::Decenter, i, j, length),
            ("wedge", _, Some((i, j))) => (Kind::Wedge, i, j, angle),
            _ => return Err(wrong("the lens has no such surface or element, or the kind is not known")),
        };
        let Some(size) = size else { return Err(wrong("the unit does not fit the kind")) };
        out.push(Tol { kind, a, b, size, left: r[..5].join(","), typed: (v, r[6].clone()) });
    }
    if out.is_empty() {
        return Err(bad(&format!("{path}: no tolerances")));
    }
    Ok(out)
}

/// Puts an error into the lens: `v` in mm, radian or as a number, `to` the direction of a tilt or shift (0 is in the plane of the fields).
fn put(sys: &mut Sys, kind: Kind, a: usize, b: usize, v: f64, to: f64) {
    match kind {
        Kind::Thickness => sys.surfs[a].t += v,
        Kind::Radius => sys.surfs[a].c = 1. / (1. / sys.surfs[a].c + v),
        Kind::Index => sys.surfs[a].dn += v,
        Kind::Tilt => {
            let far = sys.surfs[a].t;
            for (i, pivot) in [(a, 0.), (b, -far)] {
                sys.surfs[i].poses.push(Pose { ax: v * to.cos(), ay: v * to.sin(), pivot, ..Pose::default() });
            }
        }
        Kind::Decenter => {
            for i in [a, b] {
                sys.surfs[i].poses.push(Pose { dx: v * to.sin(), dy: v * to.cos(), ..Pose::default() });
            }
        }
        Kind::Wedge => sys.surfs[b].poses.push(Pose { ax: v * to.cos(), ay: v * to.sin(), ..Pose::default() }),
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Comp {
    Focus,
    /// The kind, its surfaces and how far it may go.
    Move(Kind, usize, usize, f64),
}

fn comp(sys: &Sys, words: &str) -> Option<Comp> {
    if words == "focus" {
        return Some(Comp::Focus);
    }
    let mut w = words.splitn(3, ' ');
    let (what, at, much) = (w.next()?, w.next()?, w.next()?);
    let (v, u) = number_and_unit(much)?;
    let (d, k) = unit(&u)?;
    if !(v > 0.) {
        return None;
    }
    match (what, d) {
        ("space", Dim::Length) => sys.surfs.iter().position(|s| s.name == at).map(|i| Comp::Move(Kind::Thickness, i, i, v * k)),
        ("tilt", Dim::Angle) => pair(sys, at).map(|(a, b)| Comp::Move(Kind::Tilt, a, b, (v * k).to_radians())),
        ("decenter", Dim::Length) => pair(sys, at).map(|(a, b)| Comp::Move(Kind::Decenter, a, b, v * k)),
        _ => None,
    }
}

/// The spot of a lens with errors after its adjustments, found with the coarse grid: (coarse, fine) in mm.
fn settled(sys: &Sys, s: &Setup, comps: &[Comp]) -> Result<(f64, f64), String> {
    let mut s = s.clone();
    if comps.contains(&Comp::Focus) {
        s.focus = Focus::Best;
    }
    // One knob for a space, two (along and across the fields) for a tilt or a shift.
    let mut knobs: Vec<(Kind, usize, usize, f64, f64)> = vec![];
    for c in comps {
        if let Comp::Move(kind, a, b, most) = c {
            knobs.push((*kind, *a, *b, *most, 0.));
            if *kind != Kind::Thickness {
                knobs.push((*kind, *a, *b, *most, PI / 2.));
            }
        }
    }
    let mut at = vec![0.; knobs.len()];
    let with = |at: &[f64]| {
        let mut x = sys.clone();
        for (k, v) in knobs.iter().zip(at) {
            if *v != 0. {
                put(&mut x, k.0, k.1, k.2, *v, k.4);
            }
        }
        x
    };
    let figure = |at: &[f64]| worst(&with(at), &s, COARSE).unwrap_or(f64::INFINITY);
    let rounds = match knobs.len() {
        0 => 0,
        1 => 1,
        _ => 3,
    };
    let mut now = figure(&at);
    for _ in 0..rounds {
        for i in 0..knobs.len() {
            // Golden section over the whole way. What it finds is kept only when it is better than what was there.
            let (mut lo, mut hi) = (-knobs[i].3, knobs[i].3);
            let g = (5_f64.sqrt() - 1.) / 2.;
            let try_at = |v: f64| {
                let mut a = at.clone();
                a[i] = v;
                figure(&a)
            };
            let (mut p, mut q) = (hi - g * (hi - lo), lo + g * (hi - lo));
            let (mut fp, mut fq) = (try_at(p), try_at(q));
            for _ in 0..24 {
                if fp < fq {
                    (hi, q, fq) = (q, p, fp);
                    p = hi - g * (hi - lo);
                    fp = try_at(p);
                } else {
                    (lo, p, fp) = (p, q, fq);
                    q = lo + g * (hi - lo);
                    fq = try_at(q);
                }
            }
            let (v, f) = if fp < fq { (p, fp) } else { (q, fq) };
            if f < now {
                (at[i], now) = (v, f);
            }
        }
    }
    let x = with(&at);
    Ok((worst(&x, &s, COARSE)?, worst(&x, &s, FINE)?))
}

/// The spots (coarse, fine) of random lenses; None for one that loses rays. `scale` multiplies each tolerance.
fn draw(sys: &Sys, s: &Setup, tols: &[Tol], scale: &[f64], comps: &[Comp], trials: usize, seed: u64) -> Vec<Option<(f64, f64)>> {
    let mut rng = Rng(seed);
    // Thickness first: the place about which an element turns depends on it.
    let mut order: Vec<usize> = (0..tols.len()).collect();
    order.sort_by_key(|i| tols[*i].kind != Kind::Thickness);
    (0..trials)
        .map(|_| {
            let mut x = sys.clone();
            for i in &order {
                let t = &tols[*i];
                let v = (2. * rng.uniform() - 1.) * t.size * scale[*i];
                let to = if t.turns() { PI * rng.uniform() } else { 0. };
                put(&mut x, t.kind, t.a, t.b, v, to);
            }
            settled(&x, s, comps).ok()
        })
        .collect()
}

/// Wilson interval of a share at 95 %.
fn wilson(k: usize, n: usize) -> (f64, f64) {
    let (n, z2) = (n as f64, 1.959964_f64.powi(2));
    let p = k as f64 / n;
    let mid = (p + z2 / (2. * n)) / (1. + z2 / n);
    let half = (z2 * (p * (1. - p) / n + z2 / (4. * n * n))).sqrt() / (1. + z2 / n);
    // At 0 and n the interval ends at 0 and 1; rounding must not leave it a hair inside.
    (if k == 0 { 0. } else { mid - half }, if p >= 1. { 1. } else { mid + half })
}

/// How many are surely inside the limit and how many may be: the two grids can disagree about a lens, and a lost one is only maybe.
fn count(all: &[Option<(f64, f64)>], lim: f64) -> (usize, usize) {
    let sure = all.iter().flatten().filter(|v| Op::Le.holds(v.0.max(v.1), lim)).count();
    let maybe = all.iter().filter(|v| v.is_none_or(|v| Op::Le.holds(v.0.min(v.1), lim))).count();
    (sure, maybe)
}

/// The yield against what is asked for.
fn verdict(all: &[Option<(f64, f64)>], lim: f64, want: f64) -> Item {
    let (sure, maybe) = count(all, lim);
    let n = all.len();
    let (lo, hi) = (wilson(sure, n).0, wilson(maybe, n).1);
    let lost = all.iter().filter(|v| v.is_none()).count();
    let mut text = format!("{sure} of {n} lenses have a spot of {} um or less: {} % (between {} and {} % with the sampling error) against >= {} %", um(lim), d2(100. * sure as f64 / n as f64), d2(100. * lo), d2(100. * hi), fmt(100. * want));
    if lost > 0 {
        text.push_str(&format!("; {lost} lose rays and do not count as good"));
    }
    if Op::Ge.holds(lo, want) {
        Item::new("yield", V::Pass, text)
    } else if hi < want {
        Item::new("yield", V::Fail, text)
    } else {
        Item::nc("yield", format!("{text}. Too close to call; more trials narrow it"))
    }
}

/// The value that 9 of 10 lenses stay below; None when more than one in ten is lost.
fn ninth(all: &[Option<(f64, f64)>]) -> Option<f64> {
    let mut v: Vec<f64> = all.iter().map(|x| x.map_or(f64::INFINITY, |x| x.1)).collect();
    v.sort_by(f64::total_cmp);
    let at = (v.len() * 9).div_ceil(10).max(1) - 1;
    Some(v[at]).filter(|x| x.is_finite())
}

/// The change of the spot when one tolerance stands at its ends, at the worst of the directions: (coarse, fine) of the spot itself.
fn alone(sys: &Sys, s: &Setup, t: &Tol, scale: f64) -> Result<(f64, f64), String> {
    ends(sys, t, scale, &|x, across| worst(x, s, across))
}

/// The same for any figure of a lens.
fn ends(sys: &Sys, t: &Tol, scale: f64, figure: &dyn Fn(&Sys, usize) -> Result<f64, String>) -> Result<(f64, f64), String> {
    let mut most = (0_f64, 0_f64);
    for sign in [-1., 1.] {
        for to in if t.turns() { vec![0., PI / 2.] } else { vec![0.] } {
            let mut x = sys.clone();
            put(&mut x, t.kind, t.a, t.b, sign * t.size * scale, to);
            most = (most.0.max(figure(&x, COARSE)?), most.1.max(figure(&x, FINE)?));
        }
    }
    Ok(most)
}

/// Ranks the tolerances by what each alone does to the merit function, and holds each against the limit.
fn by_merit(sys: &Sys, s: &Setup, tols: &[Tol], targets: &[Target], lim: Option<f64>) -> Result<Vec<Item>, String> {
    let of = |x: &Sys, across: usize| -> Result<Vec<(usize, String, f64)>, String> { values(x, s, targets, across) };
    let base = of(sys, FINE)?;
    let (rough, start) = (merit(targets, &of(sys, COARSE)?), merit(targets, &base));
    if !start.is_finite() || !rough.is_finite() {
        return Err("the lens without errors has no merit".into());
    }
    let mut items = vec![];
    let mut all: Vec<(&Tol, (f64, f64), String)> = vec![];
    for t in tols {
        let found = ends(sys, t, 1., &|x, across| {
            let m = merit(targets, &of(x, across)?);
            if m.is_finite() { Ok(m) } else { Err("the lens has no merit".to_string()) }
        });
        let v = match found {
            Ok(v) => v,
            Err(e) => {
                items.push(Item::nc(&t.name(), format!("with this error {e}")));
                continue;
            }
        };
        // The target that it moves farthest, in its own scale.
        let mut far = (0_f64, 0_usize);
        for (k, b) in base.iter().enumerate() {
            let scale = targets[b.0].within;
            let moved = ends(sys, t, 1., &|x, across| Ok(of(x, across)?.get(k).map_or(0., |y| ((y.2 - b.2) / scale).abs())))?.1;
            if moved > far.0 {
                far = (moved, k);
            }
        }
        let most = if far.0 > 0. { format!("; it moves {} most, by {} times its scale", base[far.1].1, d3(far.0)) } else { String::new() };
        all.push((t, v, most));
    }
    // The largest merit that each one can bring about comes first.
    all.sort_by(|a, b| b.1 .1.total_cmp(&a.1 .1));
    for (n, (t, v, most)) in all.iter().enumerate() {
        items.push(Item::tagged(&format!("{}.", n + 1), &t.name(), V::Pass, format!("{} takes the merit from {} to {}{most}", size_words(t, 1.), d3(start), d3(v.1))));
        if let Some(lim) = lim {
            let text = format!("{} against <= {}", d3(v.1), fmt(lim));
            let what = format!("{} alone", t.name());
            items.push(match (Op::Le.holds(v.0, lim), Op::Le.holds(v.1, lim)) {
                (true, true) => Item::new(&what, V::Pass, text),
                (false, false) => Item::new(&what, V::Fail, text),
                _ => Item::nc(&what, format!("{text}; a coarser grid of rays gives {}, so it is too close to call", d3(v.0))),
            });
        }
    }
    Ok(items)
}

fn size_words(t: &Tol, scale: f64) -> String {
    format!("{} {}", fmt(t.typed.0 * scale), t.typed.1).trim_end().to_string()
}

/// One width for each kind of error, on every surface or element that it fits: (the size, whether it is in percent). Lengths in mm,
/// angles in radian.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Widths {
    pub radius: Option<(f64, bool)>,
    pub thickness: Option<f64>,
    pub tilt: Option<f64>,
    pub decenter: Option<f64>,
    pub wedge: Option<f64>,
    pub index: Option<f64>,
}

impl Widths {
    pub fn any(&self) -> bool {
        self.radius.is_some() || [self.thickness, self.tilt, self.decenter, self.wedge, self.index].iter().any(Option::is_some)
    }
}

/// Where an error of the list goes and how large it is, with the number and unit to say it by.
fn entry(kind: Kind, a: usize, b: usize, size: f64, name: String, typed: (f64, &str)) -> Tol {
    Tol { kind, a, b, size, left: name, typed: (typed.0, typed.1.to_string()) }
}

/// The sensitivity, and with a limit and a yield the random lenses, of a lens that is in memory: what `wave tolerate` does,
/// with a list made from one width for each kind.
#[allow(clippy::too_many_arguments)]
pub(super) fn quick(sys: &Sys, s: &Setup, w: &Widths, lim: Option<f64>, want: Option<f64>, focus: bool, trials: usize, seed: u64) -> (Vec<Item>, Vec<String>) {
    let nominal = match spots(sys, s, FINE) {
        Ok(a) => a,
        Err(e) => return (vec![Item::nc("tolerances", format!("the lens without errors has no spot: {e}"))], vec![]),
    };
    // The image plane of the lens without errors stays for all the others.
    let mut sys = sys.clone();
    let last = sys.surfs.len() - 1;
    sys.surfs[last].t = nominal.z - sys.places().0[last];
    let mut s = s.clone();
    s.focus = Focus::Drawn;
    let base = nominal.each.iter().map(|e| e.0).fold(0., f64::max);
    let (mut tols, mut notes) = (vec![], vec![]);
    for (i, surf) in sys.surfs.iter().enumerate() {
        let n = &surf.name;
        if let Some((v, percent)) = w.radius.filter(|_| surf.c != 0.) {
            let size = if percent { v / 100. / surf.c.abs() } else { v };
            if size < 0.5 / surf.c.abs() {
                tols.push(entry(Kind::Radius, i, i, size, format!("S{n},{n},radius"), (v, if percent { "%" } else { "mm" })));
            } else {
                notes.push(format!("Surface {n}: a radius tolerance of half the radius or more is no tolerance, so it is left out."));
            }
        }
        // The thickness of the last surface leads to the image, which does not move.
        if i == last {
            continue;
        }
        if let Some(v) = w.thickness {
            tols.push(entry(Kind::Thickness, i, i, v, format!("S{n},{n},thickness"), (v, "mm")));
        }
        if surf.glass == "AIR" || surf.glass == "MIRROR" {
            continue;
        }
        let name = format!("E{n},{n}-{},", sys.surfs[i + 1].name);
        if let Some(v) = w.index {
            tols.push(entry(Kind::Index, i, i + 1, v, format!("{name}index"), (v, "")));
        }
        if let Some(v) = w.tilt {
            tols.push(entry(Kind::Tilt, i, i + 1, v, format!("{name}tilt"), (v.to_degrees() * 60., "arcmin")));
        }
        if let Some(v) = w.decenter {
            tols.push(entry(Kind::Decenter, i, i + 1, v, format!("{name}decenter"), (v * 1000., "um")));
        }
        if let Some(v) = w.wedge {
            tols.push(entry(Kind::Wedge, i, i + 1, v, format!("{name}wedge"), (v.to_degrees() * 60., "arcmin")));
        }
    }
    let mut items = vec![];
    if tols.is_empty() {
        items.push(Item::nc("tolerances", "this lens has no surface or element that the widths fit".into()));
        return (items, notes);
    }
    let mut all = vec![];
    for t in &tols {
        match alone(&sys, &s, t, 1.) {
            Ok(v) => all.push((t, v)),
            Err(e) => items.push(Item::nc(&t.name(), format!("with this error {e}"))),
        }
    }
    all.sort_by(|a, b| b.1 .1.total_cmp(&a.1 .1));
    for (k, (t, v)) in all.iter().enumerate() {
        items.push(Item::tagged("Tolerance", &format!("{}. {}", k + 1, t.name()), V::Pass, format!("{} takes the worst rms spot from {} to {} um", size_words(t, 1.), um(base), um(v.1))));
    }
    notes.push("Sensitivity: one error at a time at both ends of its tolerance; tilt, decenter and wedge up, down and sideways. The image plane stays. Each glass is moved on its own, also in a cemented group. All wavelengths count the same in the tolerance spot.".to_string());
    if let (Some(lim), Some(want)) = (lim, want) {
        let ones = vec![1.; tols.len()];
        let comps = if focus { vec![Comp::Focus] } else { vec![] };
        let drawn = draw(&sys, &s, &tols, &ones, &comps, trials, seed);
        items.push(verdict(&drawn, lim, want));
        if let Some(v) = ninth(&drawn) {
            notes.push(format!("9 of 10 lenses are at {} um or less.", um(v)));
        }
        notes.push(format!("{trials} random lenses, seed {seed}. Errors are drawn evenly over the whole tolerance.{}", if focus { " The image plane is refocused for each lens." } else { "" }));
    }
    (items, notes)
}

pub fn run(args: &[String]) -> Outcome {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        return Outcome { stdout: HELP.into(), ..Outcome::default() };
    }
    let mode = args[0].to_lowercase();
    if !["sensitivity", "yield", "compensators", "inverse"].contains(&mode.as_str()) {
        return bad(&format!("\"{}\": say what is asked: tolerate sensitivity, yield, compensators or inverse", args[0]));
    }
    let (mut to, mut words) = (None, vec![]);
    let mut i = 1;
    while i < args.len() {
        if args[i] == "--to" {
            i += 1;
            match args.get(i) {
                Some(p) if mode == "inverse" && to.is_none() && p.to_lowercase().ends_with(".csv") => to = Some(p.clone()),
                _ => return bad("--to belongs to tolerate inverse and takes one new file name ending in .csv"),
            }
        } else {
            words.push(args[i].clone());
        }
        i += 1;
    }
    let cli = match parse(&format!("tolerate {mode}"), &words, 3) {
        Ok(c) => c,
        Err(e) => return bad(&e),
    };
    let mut sys = match load(&cli.files[0], &cli.files[1]) {
        Ok(s) => s,
        Err(o) => return o,
    };
    let tols = match read_list(&cli.files[2], &sys) {
        Ok(t) => t,
        Err(o) => return o,
    };
    let typed: Vec<String> = cli.lines.iter().flat_map(|l| cells(l)).map(String::from).collect();
    let (mut s, rest) = match setup(&sys, &typed) {
        Ok(x) => x,
        Err(e) => return bad(&e),
    };
    let (mut lim, mut want, mut trials, mut seed) = (None, None, None, None);
    let (mut comps, mut tries): (Vec<Comp>, Vec<(String, Comp)>) = (vec![], vec![]);
    let (mut targets, mut top): (Vec<Target>, Option<f64>) = (vec![], None);
    for cell in &rest {
        let low = cell.to_lowercase();
        if let Some(t) = low.strip_prefix("target ") {
            if mode != "sensitivity" {
                return bad(&format!("\"{cell}\": targets belong to tolerate sensitivity"));
            }
            match target(cell, t.trim()) {
                Ok(t) if targets.iter().all(|x| x.what != t.what) => targets.push(t),
                Ok(_) => return bad(&format!("\"{cell}\": this target is given twice")),
                Err(e) => return bad(&e),
            }
            continue;
        }
        if low.starts_with("merit") {
            match limit(cell) {
                Ok(l) if mode == "sensitivity" && l.name == "merit" && l.op == Op::Le && l.unit.is_empty() && top.is_none() => top = Some(l.value),
                _ => return bad(&format!("\"{cell}\": write it once, as merit <= 2, with tolerate sensitivity and its targets")),
            }
            continue;
        }
        let (word, tail) = low.split_once(' ').unwrap_or((low.as_str(), ""));
        let whole = tail.trim().parse::<u64>().ok();
        let twice = match word {
            "compensate" | "try" => {
                let Some(c) = comp(&sys, tail.trim()) else { return bad(&format!("\"{cell}\": write it as focus, space 1 0.2 mm, tilt 1-2 10 arcmin or decenter 1-2 0.1 mm, with surfaces of this lens")) };
                if (word == "try") != (mode == "compensators") || mode == "sensitivity" {
                    return bad(&format!("\"{cell}\": try belongs to tolerate compensators; compensate to yield and inverse"));
                }
                if word == "try" {
                    tries.push((tail.trim().to_string(), c));
                    false
                } else {
                    let there = comps.contains(&c);
                    comps.push(c);
                    there
                }
            }
            "trials" => match whole {
                Some(n) if (100..=100_000).contains(&n) => trials.replace(n as usize).is_some(),
                _ => return bad("trials is a whole number from 100 to 100000"),
            },
            "seed" => match whole {
                Some(n) => seed.replace(n).is_some(),
                None => return bad("seed is a whole number"),
            },
            _ => match limit(cell) {
                Ok(l) if l.name == "yield" && l.op == Op::Ge && l.unit == "%" && l.value > 0. && l.value < 100. => want.replace(l.value / 100.).is_some(),
                _ => match spot_limit(cell, &["spot rms"]) {
                    Ok((_, v)) => lim.replace(v).is_some(),
                    Err(_) => return bad(&format!("\"{cell}\" is not read by tolerate {mode}; see: wave tolerate --help")),
                },
            },
        };
        if twice {
            return bad(&format!("\"{cell}\": given twice"));
        }
    }
    if targets.is_empty() && top.is_some() {
        return bad("merit <= needs its targets: target focal length 50 mm within 0.1 mm");
    }
    if !targets.is_empty() && lim.is_some() {
        return bad("the tolerances are ranked by the merit or by the spot: with targets write merit <= 2 in place of spot rms <=");
    }
    let needs = mode == "yield" || mode == "inverse";
    if needs && (lim.is_none() || want.is_none()) {
        return bad(&format!("tolerate {mode} needs spot rms <= a length and yield >= a percent under 100"));
    }
    if !needs && want.is_some() || mode == "compensators" && lim.is_some() {
        return bad(&format!("tolerate {mode} does not take that limit"));
    }
    if mode == "sensitivity" && (trials.is_some() || seed.is_some()) {
        return bad("tolerate sensitivity draws no random lenses, so it takes no trials and no seed");
    }
    if mode == "compensators" && tries.is_empty() {
        return bad("tolerate compensators needs what may be adjusted: try focus, try space 1 0.2 mm");
    }

    // The lens without errors, and the plane that it fixes for all the others.
    let nominal = match (spots(&sys, &s, FINE), worst(&sys, &s, COARSE)) {
        (Ok(a), Ok(_)) => a,
        (Err(e), _) | (_, Err(e)) => return finish("The lens without errors has no spot.", &[], &[Item::nc("spot", e)], cli.json),
    };
    let last = sys.surfs.len() - 1;
    sys.surfs[last].t = nominal.z - sys.places().0[last];
    s.focus = Focus::Drawn;
    let base = nominal.each.iter().map(|e| e.0).fold(0., f64::max);
    let trials = trials.unwrap_or(if mode == "inverse" { 400 } else { 1000 });
    let seed = seed.unwrap_or(1);
    let head = format!("Without errors the worst rms spot radius is {} um, {} mm behind the last surface.", um(base), d3(sys.surfs[last].t));
    let ones = vec![1.; tols.len()];
    let drawn = format!("{trials} random lenses, seed {seed}. Errors are drawn evenly over the whole tolerance.");
    let mut items = vec![];
    let mut notes = vec![];
    match mode.as_str() {
        "sensitivity" if !targets.is_empty() => {
            match by_merit(&sys, &s, &tols, &targets, top) {
                Ok(v) => items.extend(v),
                Err(e) => items.push(Item::nc("merit", e)),
            }
            notes.push("One error at a time, at both ends of its tolerance; tilt, decenter and wedge up, down and sideways. The image plane stays. Merit as in wave merit; 0 meets every target.".to_string());
            if targets.iter().any(|t| matches!(t.what, What::Focal | What::Back)) {
                notes.push("Focal length and back focus are paraxial, so tilt, decenter and wedge do not move them.".to_string());
            }
        }
        "sensitivity" => {
            let mut all = vec![];
            for t in &tols {
                match alone(&sys, &s, t, 1.) {
                    Ok(v) => all.push((t, v)),
                    Err(e) => items.push(Item::nc(&t.name(), format!("with this error {e}"))),
                }
            }
            all.sort_by(|a, b| b.1 .1.total_cmp(&a.1 .1));
            for (n, (t, v)) in all.iter().enumerate() {
                items.push(Item::tagged(&format!("{}.", n + 1), &t.name(), V::Pass, format!("{} takes the spot from {} to {} um", size_words(t, 1.), um(base), um(v.1))));
                if let Some(lim) = lim {
                    items.push(judged(&format!("{} alone", t.name()), v.0, v.1, lim));
                }
            }
            notes.push("One error at a time, at both ends of its tolerance; tilt, decenter and wedge up, down and sideways. The image plane stays.".to_string());
        }
        "yield" => {
            let all = draw(&sys, &s, &tols, &ones, &comps, trials, seed);
            if let (Some(lim), Some(want)) = (lim, want) {
                items.push(verdict(&all, lim, want));
            }
            if let Some(v) = ninth(&all) {
                notes.push(format!("9 of 10 lenses are at {} um or less.", um(v)));
            }
            notes.push(drawn);
        }
        "compensators" => {
            let mut all: Vec<(String, Option<f64>)> = vec![("no adjustment".to_string(), ninth(&draw(&sys, &s, &tols, &ones, &[], trials, seed)))];
            for (name, c) in &tries {
                all.push((name.clone(), ninth(&draw(&sys, &s, &tols, &ones, std::slice::from_ref(c), trials, seed))));
            }
            all.sort_by(|a, b| a.1.unwrap_or(f64::INFINITY).total_cmp(&b.1.unwrap_or(f64::INFINITY)));
            for (n, (name, v)) in all.iter().enumerate() {
                items.push(match v {
                    Some(v) => Item::tagged(&format!("{}.", n + 1), name, V::Pass, format!("9 of 10 lenses at {} um or less", um(*v))),
                    None => Item::nc(name, "more than 1 lens in 10 loses rays".into()),
                });
            }
            notes.push(drawn);
            notes.push("An adjustment is searched along each of its directions in turn, so a better setting may exist; the numbers shown were reached.".into());
        }
        _ => {
            let (Some(lim), Some(want)) = (lim, want) else { return bad("tolerate inverse needs its limits") };
            if base >= lim {
                items.push(Item::new("spot rms", V::Fail, format!("the lens without errors has {} um against <= {} um, so no tolerance helps", um(base), um(lim))));
                return finish(&head, &notes, &items, cli.json);
            }
            // Each tolerance alone may use the same share of what is left, as squares add.
            let share = (base * base + (lim * lim - base * base) / tols.len() as f64).sqrt();
            let mut scale = vec![];
            for t in &tols {
                let over = |k: f64| alone(&sys, &s, t, k).map_or(true, |v| v.0.max(v.1) > share);
                // A radius may not run through 0.
                let cap = if t.kind == Kind::Radius { (0.4 / sys.surfs[t.a].c.abs() / t.size).min(100.) } else { 100. };
                let (mut lo, mut hi) = (0., cap);
                if over(cap) {
                    for _ in 0..30 {
                        let mid = (lo + hi) / 2.;
                        if over(mid) {
                            hi = mid;
                        } else {
                            lo = mid;
                        }
                    }
                } else {
                    lo = cap;
                    notes.push(format!("{} hardly counts: {} is where the search stops, not a limit of the lens.", t.name(), size_words(t, cap)));
                }
                scale.push(lo);
            }
            let times = |k: f64| scale.iter().map(|x| x * k).collect::<Vec<f64>>();
            let good = |k: f64| wilson(count(&draw(&sys, &s, &tols, &times(k), &comps, trials, seed), lim).0, trials).0 >= want;
            // No radius may grow past 0.4 of itself, which is where the search for each one alone stops too.
            let top = tols.iter().zip(&scale).filter(|(t, _)| t.kind == Kind::Radius).map(|(t, k)| 0.4 / sys.surfs[t.a].c.abs() / (t.size * k)).fold(100., f64::min);
            let (mut lo, mut hi) = (0., 2.5_f64.min(top));
            // An adjustment after the build can leave room for much more.
            while hi < top && good(hi) {
                lo = hi;
                hi = (2. * hi).min(top);
            }
            if hi >= top && good(top) {
                lo = top;
                notes.push("The search stopped at its own end, so these are not the loosest tolerances: looser ones may hold too.".into());
            }
            for _ in 0..12 {
                let mid = (lo + hi) / 2.;
                if good(mid) {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            // A little inside what was found, and then tried on lenses that had no part in finding it.
            let found = times(0.97 * lo);
            let check = draw(&sys, &s, &tols, &found, &comps, 4 * trials, seed.wrapping_add(0x5EED));
            let v = verdict(&check, lim, want);
            let holds = v.v == V::Pass;
            items.push(v);
            let mut text = String::from("item,surfaces,kind,nominal,nominal_unit,tolerance,tolerance_unit\n");
            for (t, k) in tols.iter().zip(&found) {
                items.push(Item::tagged("Loosest", &t.name(), V::Pass, format!("{} (typed {})", size_words(t, *k), size_words(t, 1.))));
                text.push_str(&format!("{},{:.6e},{}\n", t.left, t.typed.0 * k, t.typed.1));
            }
            notes.push(format!("Found with {trials} random lenses, seed {seed}, and tried on {} new ones. Errors are drawn evenly over the whole tolerance.", 4 * trials));
            notes.push("Loosest when every tolerance takes the same share. A shop may want one tighter and a different one looser.".into());
            if let Some(p) = to {
                if holds {
                    // create_new: a file that is there is never written over.
                    match std::fs::OpenOptions::new().write(true).create_new(true).open(&p).and_then(|mut f| f.write_all(text.as_bytes())) {
                        Ok(()) => notes.push(format!("Written to {p}.")),
                        Err(e) => return bad(&format!("{p} could not be written: {e}")),
                    }
                } else {
                    notes.push(format!("{p} was not written, because the new lenses did not show the yield."));
                }
            }
        }
    }
    finish(&head, &notes, &items, cli.json)
}
