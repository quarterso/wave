//! `wave start LIBRARY.csv, focal length 50 mm, f number 4, field 0 deg, field 10 deg, wavelength 587.6 nm` (row 35): a starting design from a
//! library of patent and catalogue lenses.
//!
//! Every lens of the library is scaled to the focal length that is asked (all lengths by the same factor, so its shape and its aberrations in
//! angle stay), and rays are traced through it at the aperture and the fields that are asked, not at those it was made for. A lens that stops or
//! loses rays there is no start. The others are put in the order of their worst spot.

use std::path::Path;

use super::cmd::*;
use super::rays::*;
use super::{fmt, tab, Outcome};

pub const HELP: &str = "\
wave start: a starting design from a library of patent and catalogue lenses

usage:
  wave start LIBRARY.csv, focal length 50 mm, f number 4, field 0 deg, field 10 deg, wavelength 587.6 nm [, spot rms <= 50 um]
             [, back focus >= 20 mm] [, total track <= 80 mm] [, vignetting allowed] [--to start.csv] [--json]

LIBRARY.csv is yours; Wave has none. Its heading is name,lens,index,stop,source: a name, the prescription and the index table (files as wave rays reads
them, found beside LIBRARY.csv), the surface that is the stop, and where the lens is from, such as US 2645156 example 1. A lens without a source is
listed and not chosen. Whether a patent is still in force is not judged.
Each lens is scaled to the focal length, for an object at infinity, and traced with the beam that the f number asks. The image is at the best focus of all
fields. The limits choose: a lens that breaks one is out. The rest stand in the order of their worst rms spot, and --to writes the first.
The index table of a lens has to hold every wavelength; the first one sets the focal length.

exit codes: 0 a start was found, 2 a file or line that cannot be read, 3 every lens breaks a limit, 5 not checked
";

struct Found {
    name: String,
    text: String,
    spot: f64,
    lens: Sys,
    /// Best focus behind the last surface.
    end: f64,
}

pub fn run(args: &[String]) -> Outcome {
    answered(HELP, args, work)
}

fn scaled(sys: &Sys, k: f64) -> Sys {
    let mut out = sys.clone();
    for s in &mut out.surfs {
        s.c /= k;
        s.t *= k;
        s.semi *= k;
    }
    out
}

fn work(args: &[String]) -> Result<Outcome, String> {
    let (to, words) = take_to(args, ".csv")?;
    let cli = parse("start", &words, 1)?;
    let (mut focal, mut number): (Option<f64>, Option<f64>) = (None, None);
    // The spot, the back focus and the track.
    let mut limits: Vec<Span> = vec![];
    let mut light: Vec<String> = vec!["focus best".into()];
    for cell in cli.lines.iter().flat_map(|l| cells(l)) {
        let low = cell.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ");
        if low.contains("<=") || low.contains(">=") {
            let mut l = span(&low)?;
            let side = match l.name.as_str() {
                "spot rms" | "total track" => l.hi.is_finite(),
                "back focus" => l.lo.is_finite(),
                _ => false,
            };
            let k = mm(&format!("1 {}", l.unit)).filter(|_| side && !limits.iter().any(|x| x.name == l.name));
            let k = k.ok_or_else(|| format!("\"{cell}\": the limits are spot rms <=, total track <= and back focus >= a length, each once"))?;
            (l.lo, l.hi, l.unit) = (l.lo * k, l.hi * k, "mm".into());
            limits.push(l);
        } else if let Some(t) = low.strip_prefix("focal length ") {
            let f = mm(t).filter(|f| *f > 0.).ok_or_else(|| format!("\"{cell}\": write it as focal length 50 mm"))?;
            if focal.replace(f).is_some() {
                return Err("the focal length is given twice".into());
            }
        } else if let Some(t) = low.strip_prefix("f number ") {
            let n = t.parse::<f64>().ok().filter(|n| *n > 0. && n.is_finite()).ok_or_else(|| format!("\"{cell}\": write it as f number 4"))?;
            if number.replace(n).is_some() {
                return Err("the f number is given twice".into());
            }
        } else if ["field ", "wavelength ", "vignetting "].iter().any(|w| low.starts_with(w)) {
            light.push(cell.to_string());
        } else {
            return Err(format!("\"{cell}\" is not read by start; see: wave start --help"));
        }
    }
    let (Some(focal), Some(number)) = (focal, number) else { return Err("focal length and f number are needed; nothing is assumed".into()) };
    if !["field ", "wavelength "].iter().all(|w| light.iter().any(|c| c.to_lowercase().starts_with(w))) {
        return Err("at least one field and one wavelength are needed; nothing is assumed".into());
    }
    light.push(format!("beam {} mm", focal / number));
    let path = &cli.files[0];
    let t = read_text(path).and_then(|x| tab::read(path, &x))?;
    if t.head != ["name", "lens", "index", "stop", "source"] {
        return Err(format!("{path}: the heading is name,lens,index,stop,source"));
    }
    if t.rows.is_empty() {
        return Err(format!("{path}: no lenses"));
    }
    let folder = Path::new(path).parent().unwrap_or(Path::new(""));
    let mut found: Vec<Found> = vec![];
    let mut items = vec![];
    let (mut out, mut open) = (0, 0);
    for (n, r) in &t.rows {
        let name = r[0].clone();
        if name.is_empty() || t.rows.iter().filter(|x| x.1[0] == name).count() > 1 {
            return Err(format!("{path}: line {n}: every lens needs a name of its own"));
        }
        let file = |s: &str| quarter_engine::reach::beside(folder, s).to_string_lossy().into_owned();
        let sys = match load(&file(&r[1]), &file(&r[2])) {
            Ok(s) => s,
            Err(o) => {
                open += 1;
                items.push(Item::nc(&name, o.stderr.trim().trim_start_matches("wave: ").to_string()));
                continue;
            }
        };
        let mut cells = light.clone();
        cells.push(format!("stop {}", r[3]));
        let (setup, rest) = match setup(&sys, &cells) {
            Ok(x) => x,
            Err(e) => {
                open += 1;
                items.push(Item::nc(&name, e));
                continue;
            }
        };
        if let Some(c) = rest.first() {
            return Err(format!("\"{c}\" is not read by start; see: wave start --help"));
        }
        let ns = sys.indices(setup.waves[0])?;
        let Some(f) = sys.focal(&ns).filter(|f| *f > 0.) else {
            out += 1;
            items.push(Item::tagged("Out", &name, V::Pass, "it does not collect light: its focal length is not above 0".into()));
            continue;
        };
        let lens = scaled(&sys, focal / f);
        let (a, b) = match (spots(&lens, &setup, COARSE), spots(&lens, &setup, FINE)) {
            (Ok(a), Ok(b)) => (a, b),
            (Err(e), _) | (_, Err(e)) => {
                out += 1;
                items.push(Item::tagged("Out", &name, V::Pass, format!("from {} mm to {} mm: {e}", d3(f), fmt(focal))));
                continue;
            }
        };
        let most = |s: &Spots| s.each.iter().map(|e| e.0).fold(0., f64::max);
        let (coarse, spot) = (most(&a), most(&b));
        let last = lens.places().0[lens.surfs.len() - 1];
        let end = b.z - last;
        // After an odd number of mirrors the light runs back, and lengths along it are negative.
        let way = if lens.surfs.iter().filter(|s| s.glass == "MIRROR").count() % 2 == 1 { -1. } else { 1. };
        let blocked: usize = b.blocked.iter().sum();
        let mut text = format!("scaled by {} from {} mm; worst rms spot {} um, back focus {} mm, total track {} mm", d3(focal / f), d3(f), um(spot), d3(end * way), d3(b.z.abs()));
        if blocked > 0 {
            text.push_str(&format!(", {blocked} of {} rays stopped", blocked + b.rays));
        }
        text.push_str(&format!("; {}", if r[4].is_empty() { "no source" } else { &r[4] }));
        let mut verdict = V::Pass;
        for l in &limits {
            let (lo, hi) = match l.name.as_str() {
                "spot rms" => (coarse.min(spot), coarse.max(spot)),
                "back focus" => (end * way, end * way),
                _ => (b.z.abs(), b.z.abs()),
            };
            match l.verdict(lo, hi) {
                V::Pass => {}
                V::Fail => {
                    verdict = V::Fail;
                    text.push_str(&format!("; it breaks {} {}", l.name, l.show()));
                }
                V::NotChecked => {
                    if verdict == V::Pass {
                        verdict = V::NotChecked;
                    }
                    text.push_str(&format!("; {} is too close to call against {}", l.name, l.show()));
                }
            }
        }
        if verdict == V::Fail {
            out += 1;
            items.push(Item::tagged("Out", &name, V::Pass, text));
        } else if verdict == V::NotChecked || r[4].is_empty() {
            open += 1;
            items.push(Item::nc(&name, text));
        } else {
            found.push(Found { name, text, spot, lens, end });
        }
    }
    found.sort_by(|a, b| a.spot.total_cmp(&b.spot));
    let mut first: Vec<Item> = found.iter().enumerate().map(|(i, f)| Item::tagged(&format!("{}.", i + 1), &f.name, V::Pass, f.text.clone())).collect();
    first.append(&mut items);
    let mut notes = vec!["A start is not a design: go on with wave optimize. The spot is without diffraction.".to_string()];
    match found.first() {
        Some(best) => {
            if let Some(p) = to {
                let mut text = String::from("surface,radius_mm,thickness_mm,glass,semi_diameter_mm,conic\n");
                let last = best.lens.surfs.len() - 1;
                for (i, s) in best.lens.surfs.iter().enumerate() {
                    let r = if s.c == 0. { "inf".to_string() } else { format!("{}", 1. / s.c) };
                    text.push_str(&format!("{},{r},{},{},{},{}\n", s.name, if i == last { best.end } else { s.t }, s.glass, s.semi, s.k));
                }
                write_new(&p, &text)?;
                notes.push(format!("{} was written to {p}.", best.name));
            }
        }
        None if open == 0 => first.push(Item::new("start", V::Fail, format!("none of the {out} lenses of the library meets the limits"))),
        None => first.push(Item::nc("start", "no lens of the library is sure to meet the limits".into())),
    }
    if t.dropped {
        first.push(lost("lenses"));
    }
    // A lens that could not be read does not spoil the ones that could.
    if !found.is_empty() {
        for i in first.iter_mut().filter(|i| i.what != "whole file") {
            i.v = V::Pass;
        }
    }
    Ok(finish(&format!("{} of {} lenses can start a design of {} mm at f/{}.", found.len(), t.rows.len(), fmt(focal), fmt(number)), &notes, &first, cli.json))
}
