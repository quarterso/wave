//! `wave configs LENS.csv INDEX.csv STATES.txt, ...` (row 41): one lens in several states at once: zoom positions, object distances, temperatures.
//!
//! Each state has its own light, targets, spaces and temperature. What is varied is either the same in every state (a radius) or free in each (the space
//! that a zoom moves), and one search makes the sum of the squared misses of all states small. The rays, targets and search are those of `wave optimize`.
//!
//! Temperature, dT from the reference: a radius, a center thickness and a semi diameter grow by 1 + a dT with the expansion a of their glass; an index
//! by dn/dt dT. Two lenses are held apart by a spacer that touches them at the smaller semi diameter, so it is the gap there that grows by the expansion
//! of the spacer, and the space on the axis follows from it. A cemented surface takes the mean of its two glasses. Gradients inside the glass are not in it.

use std::collections::BTreeMap;

use super::cmd::*;
use super::design::*;
use super::rays::*;
use super::sensitivity::Rng;
use super::{fmt, number_and_unit, Outcome};

pub const HELP: &str = "\
wave configs: one lens in several states: zoom, focus and temperature

usage:
  wave configs LENS.csv INDEX.csv STATES.txt, wavelength 587.6 nm, focus paraxial [, merit <= 1] [, spot rms <= 20 um]
               [, vary radius 1 30 .. 90 mm] [, vary each thickness 2 50 .. 80 mm] [, starts 20] [, seed 1] [--to zoom.csv] [--json]

STATES.txt has a line for each state, its name, a colon and its cells:
  state wide: beam 10 mm, field 0 deg, field 10 deg, target focal length 50 mm within 0.1 mm
  state tele: beam 10 mm, field 0 deg, field 5 deg, target focal length 100 mm within 0.1 mm, set thickness 2 70 mm
  state hot:  beam 10 mm, field 0 deg, temperature 60 C, focus as drawn, target spot rms 0 um within 10 um
Light (wavelength, beam, field, object, focus, stop) and targets are those of wave merit --help. What is typed in the command counts for every state; a
state that has a word of the light itself (such as field) uses its own instead. set thickness N gives a space in that state.
  vary radius 1 30 .. 90 mm            the same in every state; also thickness and conic
  vary each thickness 2 50 .. 80 mm    free in every state: what moves when the lens zooms
  keep edge 1 >= 1 mm                  the limits of wave optimize, held in every state
  merit <= 1, spot rms <= 20 um        held in every state
A temperature needs: reference 20 C, and for each glass expansion N-BK7 7.1 ppm/K and dn/dt N-BK7 3.0 ppm/K (against air), and for each air space
expansion space 2 23.6 ppm/K (the spacer; the last space holds the detector when the focus is as drawn). Mirrors have no temperature here.
--to zoom.csv writes one prescription for each state: zoom-wide.csv, zoom-tele.csv. A lens that breaks a limit is not written.

exit codes: 0 done (and all limits hold), 2 a file or line that cannot be read, 3 a limit failed, 5 not checked
";

struct State {
    name: String,
    setup: Setup,
    targets: Vec<Target>,
    /// Spaces that are given in this state.
    set: Vec<(usize, f64)>,
    /// Degrees above the reference.
    warm: Option<f64>,
}

#[derive(Default)]
struct Heat {
    reference: Option<f64>,
    /// Per kelvin.
    glass: BTreeMap<String, f64>,
    index: BTreeMap<String, f64>,
    space: BTreeMap<usize, f64>,
}

const LIGHT: [&str; 7] = ["wavelength", "beam", "field", "object", "focus", "stop", "vignetting"];

fn first_word(c: &str) -> String {
    c.split_whitespace().next().unwrap_or("").to_lowercase()
}

fn celsius(s: &str) -> Option<f64> {
    number_and_unit(s).filter(|(v, u)| (u == "c" || u == "C") && *v > -273.15).map(|x| x.0)
}

fn ppm(s: &str) -> Option<f64> {
    number_and_unit(s).filter(|(v, u)| u.eq_ignore_ascii_case("ppm/k") && v.abs() < 1000.).map(|x| x.0 * 1e-6)
}

/// The lens at another temperature.
fn warmed(sys: &Sys, h: &Heat, dt: f64) -> Result<Sys, String> {
    let of = |g: &str| h.glass.get(g).copied().ok_or_else(|| format!("a temperature needs the expansion of {g}"));
    let mut out = sys.clone();
    let mut before = "AIR".to_string();
    for (i, s) in sys.surfs.iter().enumerate() {
        if s.glass == "MIRROR" {
            return Err("a lens with a mirror has no temperature here".into());
        }
        // The glass that carries the surface; between two glasses, the mean.
        let own: Vec<f64> = [&before, &s.glass].into_iter().filter(|g| *g != "AIR").map(|g| of(g)).collect::<Result<_, _>>()?;
        let a = own.iter().sum::<f64>() / own.len().max(1) as f64;
        let o = &mut out.surfs[i];
        o.c = s.c / (1. + a * dt);
        o.semi = s.semi * (1. + a * dt);
        if s.glass != "AIR" {
            o.t = s.t * (1. + of(&s.glass)? * dt);
            o.dn = s.dn + h.index.get(&s.glass).copied().ok_or_else(|| format!("a temperature needs dn/dt of {}", s.glass))? * dt;
        }
        before = s.glass.clone();
    }
    for (i, s) in sys.surfs.iter().enumerate().filter(|x| x.1.glass == "AIR") {
        let a = h.space.get(&i).copied().ok_or_else(|| format!("a temperature needs the expansion of space {}", s.name))?;
        let gone = || format!("surface {} ends before the place where the spacer touches", s.name);
        // The spacer touches at r, which moves with the glass by so little that the sag there is taken at the old r.
        let (r, next) = sys.surfs.get(i + 1).map_or((s.semi, None), |n| (s.semi.min(n.semi), Some(i + 1)));
        let depth = |y: &Sys, k: usize| sag(y.surfs[k].c, y.surfs[k].k, r * (1. - 1e-6)).ok_or_else(gone);
        let ends = |y: &Sys| -> Result<f64, String> {
            Ok(match next {
                Some(k) => depth(y, k)? - depth(y, i)?,
                // The detector is flat.
                None => -depth(y, i)?,
            })
        };
        out.surfs[i].t = (s.t + ends(sys)?) * (1. + a * dt) - ends(&out)?;
    }
    Ok(out)
}

pub fn run(args: &[String]) -> Outcome {
    if wants_help(args) {
        return Outcome { stdout: HELP.into(), ..Outcome::default() };
    }
    let (to, words) = match take_to(args, ".csv") {
        Ok(x) => x,
        Err(e) => return bad(&e),
    };
    let cli = match parse("configs", &words, 3) {
        Ok(c) => c,
        Err(e) => return bad(&e),
    };
    let sys = match load(&cli.files[0], &cli.files[1]) {
        Ok(s) => s,
        Err(o) => return o,
    };
    work(&sys, &cli, to).unwrap_or_else(|e| bad(&e))
}

fn work(sys: &Sys, cli: &Cli, to: Option<String>) -> Result<Outcome, String> {
    let (mut light, mut common, mut keeps): (Vec<String>, Vec<Target>, Vec<Keep>) = (vec![], vec![], vec![]);
    let (mut shared, mut each): (Vec<Vary>, Vec<Vary>) = (vec![], vec![]);
    let mut heat = Heat::default();
    let (mut merit_lim, mut spot_lim, mut starts, mut seed) = (None, None, None, None);
    for cell in cli.lines.iter().flat_map(|l| cells(l)) {
        let low = cell.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ");
        let word = first_word(&low);
        let twice = || format!("\"{cell}\": given twice");
        if LIGHT.contains(&word.as_str()) {
            light.push(cell.to_string());
        } else if let Some(t) = low.strip_prefix("target ") {
            common.push(target(cell, t)?);
        } else if let Some(t) = low.strip_prefix("vary each ") {
            each.push(vary(sys, cell, t)?);
        } else if let Some(t) = low.strip_prefix("vary ") {
            shared.push(vary(sys, cell, t)?);
        } else if word == "keep" {
            keeps.push(keep(sys, cell)?);
        } else if let Some(t) = low.strip_prefix("reference ") {
            let v = celsius(t).ok_or_else(|| format!("\"{cell}\": write it as reference 20 C"))?;
            if heat.reference.replace(v).is_some() {
                return Err(twice());
            }
        } else if let Some((name, v)) = low.strip_prefix("expansion space ").and_then(|t| t.split_once(' ')) {
            let i = surface(sys, cell, Some(name))?;
            let v = ppm(v).ok_or_else(|| format!("\"{cell}\": write it as expansion space 2 23.6 ppm/K"))?;
            if sys.surfs[i].glass != "AIR" || heat.space.insert(i, v).is_some() {
                return Err(format!("\"{cell}\": there is glass behind this surface, or it is given twice"));
            }
        } else if let Some((which, (name, v))) = low.split_once(' ').filter(|x| x.0 == "expansion" || x.0 == "dn/dt").and_then(|(w, t)| Some((w, t.split_once(' ')?))) {
            let name = name.to_uppercase();
            let v = ppm(v).ok_or_else(|| format!("\"{cell}\": write it as {which} N-BK7 7.1 ppm/K"))?;
            if !sys.surfs.iter().any(|s| s.glass == name) {
                return Err(format!("\"{cell}\": the lens has no such glass"));
            }
            let list = if which == "expansion" { &mut heat.glass } else { &mut heat.index };
            if list.insert(name, v).is_some() {
                return Err(twice());
            }
        } else if let Some(t) = low.strip_prefix("starts ") {
            let n = t.parse::<usize>().ok().filter(|n| *n <= 1000).ok_or("starts is a whole number up to 1000")?;
            if starts.replace(n).is_some() {
                return Err(twice());
            }
        } else if let Some(t) = low.strip_prefix("seed ") {
            if seed.replace(t.parse::<u64>().map_err(|_| "seed is a whole number")?).is_some() {
                return Err(twice());
            }
        } else if word == "merit" {
            let l = limit(cell)?;
            if l.name != "merit" || l.op != Op::Le || !l.unit.is_empty() || merit_lim.replace(l.value).is_some() {
                return Err(format!("\"{cell}\": write it once, as merit <= 1"));
            }
        } else if word == "spot" {
            if spot_lim.replace(spot_limit(cell, &["spot rms"])?.1).is_some() {
                return Err(twice());
            }
        } else {
            return Err(format!("\"{cell}\" is not read by configs; see: wave configs --help"));
        }
    }
    for (i, v) in shared.iter().chain(&each).enumerate() {
        if shared.iter().chain(&each).skip(i + 1).any(|x| x.knob == v.knob) {
            return Err("the same radius, thickness or conic is varied twice".into());
        }
    }
    let path = &cli.files[2];
    let text = read_text(path)?;
    let mut states: Vec<State> = vec![];
    for (n, line) in text.trim_start_matches('\u{feff}').lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || super::is_comment(line) {
            continue;
        }
        let wrong = |why: String| format!("{path}: line {}: {why}", n + 1);
        let (head, tail) = line.split_once(':').ok_or_else(|| wrong("a state is written state NAME: cells".into()))?;
        let name = match head.split_whitespace().collect::<Vec<_>>().as_slice() {
            [w, name] if w.eq_ignore_ascii_case("state") && name.chars().all(|c| c.is_ascii_alphanumeric()) => name.to_lowercase(),
            _ => return Err(wrong("a state is written state NAME: cells, and its name has letters and digits only".into())),
        };
        if states.iter().any(|s| s.name == name) {
            return Err(wrong(format!("the state {name} is there twice")));
        }
        let (mut own, mut targets, mut set, mut warm): (Vec<String>, Vec<Target>, Vec<(usize, f64)>, Option<f64>) = (vec![], vec![], vec![], None);
        for cell in cells(tail) {
            let low = cell.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ");
            if LIGHT.contains(&first_word(&low).as_str()) {
                own.push(cell.to_string());
            } else if let Some(t) = low.strip_prefix("target ") {
                targets.push(target(cell, t).map_err(wrong)?);
            } else if let Some((s, v)) = low.strip_prefix("set thickness ").and_then(|t| t.split_once(' ')) {
                let i = surface(sys, cell, Some(s)).map_err(wrong)?;
                let v = mm(v).ok_or_else(|| wrong(format!("\"{cell}\": write it as set thickness 2 70 mm")))?;
                if set.iter().any(|x| x.0 == i) || shared.iter().chain(&each).any(|x| x.knob == Knob::Thickness(i)) {
                    return Err(wrong(format!("\"{cell}\": this space is set twice, or it is varied")));
                }
                set.push((i, v));
            } else if let Some(t) = low.strip_prefix("temperature ") {
                let v = celsius(t).ok_or_else(|| wrong(format!("\"{cell}\": write it as temperature 60 C")))?;
                let from = heat.reference.ok_or("a temperature needs the one at which the lens was drawn: reference 20 C")?;
                if warm.replace(v - from).is_some() {
                    return Err(wrong("the temperature is given twice".into()));
                }
            } else {
                return Err(wrong(format!("\"{cell}\" is not read in a state; see: wave configs --help")));
            }
        }
        for c in &light {
            if !own.iter().any(|o| first_word(o) == first_word(c)) {
                own.push(c.clone());
            }
        }
        let (setup, rest) = setup(sys, &own).map_err(wrong)?;
        if let Some(c) = rest.first() {
            return Err(wrong(format!("\"{c}\" is not read as light; see: wave configs --help")));
        }
        targets.extend(common.iter().filter(|c| !targets.iter().any(|t| t.what == c.what)).cloned().collect::<Vec<_>>());
        for (i, t) in targets.iter().enumerate() {
            if targets[..i].iter().any(|x| x.what == t.what) {
                return Err(wrong(format!("the target {} is given twice", t.text)));
            }
        }
        if targets.is_empty() {
            return Err(wrong("the state has no target: target focal length 50 mm within 0.1 mm".into()));
        }
        states.push(State { name, setup, targets, set, warm });
    }
    if states.len() < 2 {
        return Err(format!("{path}: at least two states are needed; for one use wave merit or wave optimize"));
    }
    if !text.ends_with('\n') {
        return Ok(finish("Nothing was worked out.", &[], &[lost("states")], cli.json));
    }
    let free = !shared.is_empty() || !each.is_empty();
    if !free && (starts.is_some() || seed.is_some() || to.is_some()) {
        return Err("starts, seed and --to belong to a search: say what may change with vary".into());
    }
    // The lens of a state from the numbers of the search: first the shared ones, then those of each state.
    let lens = |x: &[f64], n: usize| -> Result<Sys, String> {
        let at = shared.len() + n * each.len();
        let mut y = put(&put(sys, &shared, &x[..shared.len()]), &each, &x[at..at + each.len()]);
        for (i, t) in &states[n].set {
            y.surfs[*i].t = *t;
        }
        match states[n].warm {
            Some(dt) => warmed(&y, &heat, dt),
            None => Ok(y),
        }
    };
    let now = |v: &Vary| {
        let a = match v.knob {
            Knob::Radius(i) => sys.surfs[i].c,
            Knob::Thickness(i) => sys.surfs[i].t,
            Knob::Conic(i) => sys.surfs[i].k,
        };
        ((a - v.lo) / (v.hi - v.lo)).clamp(0., 1.)
    };
    let mut x: Vec<f64> = shared.iter().map(now).collect();
    for _ in &states {
        x.extend(each.iter().map(now));
    }
    // What a temperature lacks is said before any search.
    for n in 0..states.len() {
        lens(&x, n)?;
    }
    let mut notes = vec![];
    if free {
        let obeys = |x: &[f64]| (0..states.len()).all(|n| lens(x, n).is_ok_and(|y| keeps.iter().all(|k| kept(&y, &states[n].setup, k).is_ok_and(|v| k.op.holds(v, k.lim)))));
        let mut rng = Rng(seed.unwrap_or(1));
        let mut from = vec![x.clone()];
        from.extend((0..starts.unwrap_or(0)).map(|_| x.iter().map(|_| rng.uniform()).collect::<Vec<f64>>()));
        let tried = from.len();
        let mut found: Option<(bool, f64, Vec<f64>)> = None;
        for start in from {
            let (mut y, mut push) = (start, 100.);
            let end = loop {
                let f = |x: &[f64]| -> Option<Vec<f64>> {
                    let mut all = vec![];
                    for (n, s) in states.iter().enumerate() {
                        all.extend(residuals(&lens(x, n).ok()?, &s.setup, &s.targets, &keeps, push)?);
                    }
                    Some(all)
                };
                let Some((z, _)) = descend(&f, y) else { break None };
                if push > 1e8 || obeys(&z) {
                    break Some(z);
                }
                y = z;
                push *= 10.;
            };
            let Some(z) = end else { continue };
            let mut sum = 0.;
            let mut whole = true;
            for (n, s) in states.iter().enumerate() {
                match lens(&z, n).and_then(|y| values(&y, &s.setup, &s.targets, COARSE)) {
                    Ok(v) => sum += merit(&s.targets, &v).powi(2),
                    Err(_) => whole = false,
                }
            }
            let ok = obeys(&z);
            if whole && found.as_ref().is_none_or(|b| (ok && !b.0) || (ok == b.0 && sum < b.1)) {
                found = Some((ok, sum, z));
            }
        }
        let Some((_, _, z)) = found else {
            return Ok(finish("No lens was found.", &[], &[Item::nc("merit", "rays are lost, or a state has no image, at every start; type a lens that works first".into())], cli.json));
        };
        x = z;
        notes.push(format!("Searched from {tried} lenses, seed {}. There may be a better lens.", seed.unwrap_or(1)));
    }
    let mut items = vec![];
    let mut lenses = vec![];
    for (n, s) in states.iter().enumerate() {
        let y = lens(&x, n)?;
        let (_, mut own) = match answer(&y, &s.setup, &s.targets, merit_lim) {
            Ok(a) => a,
            Err(e) => {
                items.push(Item::nc(&format!("{} merit", s.name), e));
                continue;
            }
        };
        if let Some(lim) = spot_lim {
            let (a, b) = (spots(&y, &s.setup, COARSE)?, spots(&y, &s.setup, FINE)?);
            for (i, f) in s.setup.fields.iter().enumerate() {
                own.push(judged(&format!("spot rms {}", field_name(&s.setup, *f)), a.each[i].0, b.each[i].0, lim));
            }
        }
        for k in &keeps {
            let u = if k.part == Part::Angle { "deg" } else { "mm" };
            own.push(match kept(&y, &s.setup, k) {
                Ok(v) => Item::new(&k.text, if k.op.holds(v, k.lim) { V::Pass } else { V::Fail }, format!("{} {u} against {} {} {u}", fmt(v), k.op.sign(), fmt(k.lim))),
                Err(e) => Item::nc(&k.text, e),
            });
        }
        let first = shared.len() + n * each.len();
        for (v, x) in each.iter().zip(&x[first..]) {
            own.push(changed(sys, v, *x));
        }
        for i in own {
            items.push(Item::tagged(&i.tag, &format!("{} {}", s.name, i.what), i.v, i.text));
        }
        let last = y.surfs.len() - 1;
        lenses.push((s.name.clone(), spots(&y, &s.setup, FINE)?.z - y.places().0[last], y));
    }
    for (v, x) in shared.iter().zip(&x) {
        items.push(changed(sys, v, *x));
    }
    if let Some(p) = to {
        if items.iter().any(|i| i.v != V::Pass) {
            notes.push(format!("{p} was not written, because a limit does not hold."));
        } else {
            let stem = &p[..p.len() - 4];
            // All the names are looked at first, so that no half set is left behind.
            if let Some(l) = lenses.iter().find(|l| std::path::Path::new(&format!("{stem}-{}.csv", l.0)).exists()) {
                return Err(format!("{stem}-{}.csv is there already", l.0));
            }
            for (name, end, y) in &lenses {
                let mut text = String::from("surface,radius_mm,thickness_mm,glass,semi_diameter_mm,conic\n");
                for (i, s) in y.surfs.iter().enumerate() {
                    let r = if s.c == 0. { "inf".to_string() } else { format!("{}", 1. / s.c) };
                    text.push_str(&format!("{},{r},{},{},{},{}\n", s.name, if i + 1 == y.surfs.len() { *end } else { s.t }, s.glass, s.semi, s.k));
                }
                let file = format!("{stem}-{name}.csv");
                write_new(&file, &text)?;
                notes.push(format!("Written to {file}."));
            }
            if states.iter().any(|s| s.warm.is_some()) {
                notes.push("The files of a state with a temperature hold its warm shape; the change of the index is not in them.".into());
            }
        }
    }
    Ok(finish(&format!("{} states of one lens.", states.len()), &notes, &items, cli.json))
}

fn changed(sys: &Sys, v: &Vary, x: f64) -> Item {
    let is = v.lo + x * (v.hi - v.lo);
    let show = |c: f64| if c == 0. { "inf".to_string() } else { format!("{} mm", fmt(1. / c)) };
    let (what, was, is) = match v.knob {
        Knob::Radius(i) => (format!("radius {}", sys.surfs[i].name), show(sys.surfs[i].c), show(is)),
        Knob::Thickness(i) => (format!("thickness {}", sys.surfs[i].name), format!("{} mm", fmt(sys.surfs[i].t)), format!("{} mm", fmt(is))),
        Knob::Conic(i) => (format!("conic {}", sys.surfs[i].name), fmt(sys.surfs[i].k), fmt(is)),
    };
    let edge = if x <= 1e-6 || x >= 1. - 1e-6 { ", at the end of its range" } else { "" };
    Item::tagged("Changed", &what, V::Pass, format!("{was} to {is}{edge}"))
}
