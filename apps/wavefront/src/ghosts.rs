//! `wave ghosts LENS.csv INDEX.csv, reflectance 0.5 %, ...` (row 60): the light that is reflected at one surface, again at an earlier one,
//! and then goes on to the image. Every pair of surfaces is traced with the real rays of `wave rays`.
//!
//! The light of a pair is R(first) R(second) times the share of the rays that arrive. What the other surfaces take away is not
//! subtracted, so it is an upper bound. The size is the rms radius of the ghost in the image plane.

use super::cmd::*;
use super::rays::*;
use super::{fmt, number_and_unit, Outcome};

pub const HELP: &str = "\
wave ghosts: ghost images from two reflections, for each pair of surfaces

usage:
  wave ghosts LENS.csv INDEX.csv, reflectance 0.5 %, wavelength 587.6 nm, beam 10 mm, field 0 deg, focus paraxial
              [, surface 2 reflectance 4 %] [, ghost light <= 0.01 %] [, ghost size >= 200 um] [--json]

LENS.csv, INDEX.csv and the cells of the light, the fields and the focus are those of wave rays.
  reflectance 0.5 %           of every surface; reflectance uncoated works out ((n1 - n2) / (n1 + n2))^2 for each surface
  surface 2 reflectance 4 %   one surface that differs
  ghost light <= 0.01 %       limit on each pair: light in the ghost, in percent of the light that enters the lens
  ghost size >= 200 um        limit on each pair: a small ghost is a sharp one. It is the rms radius in the image plane
A surface with the same index on both sides reflects nothing. The light is an upper bound: losses on the way are not taken off. All
of the image plane counts, also outside the sensor. Reflections from the sensor, and more than two reflections, are not traced.

exit codes: 0 all held (or no limits), 2 a file or line that cannot be read, 3 a limit failed, 5 not checked
";

/// One ray by way of the surfaces j and then i (i < j): the point and slopes at the plane z0.
fn bounce(sys: &Sys, ns: &[f64], zs: &[f64], (i, j): (usize, usize), mut p: V3, mut d: V3, z0: f64) -> Option<[f64; 4]> {
    let before = |k: usize| if k == 0 { 1. } else { ns[k - 1] };
    // (surface, does it reflect, does the light run back)
    let mut way: Vec<(usize, bool, bool)> = (0..j).map(|k| (k, false, false)).collect();
    way.push((j, true, false));
    way.extend((i + 1..j).rev().map(|k| (k, false, true)));
    way.push((i, true, true));
    way.extend((i + 1..sys.surfs.len()).map(|k| (k, false, false)));
    for (n, (k, mirror, back)) in way.into_iter().enumerate() {
        let (n1, n2) = if back { (ns[k], before(k)) } else { (before(k), ns[k]) };
        let (t, h, w) = step(&sys.surfs[k], zs[k], p, d, n1, if mirror { None } else { Some(n2) }).ok()?;
        if n > 0 && t < -1e-9 {
            return None;
        }
        (p, d) = (h, w);
    }
    if d[2] < 1e-9 {
        return None;
    }
    let (mx, my) = (d[0] / d[2], d[1] / d[2]);
    Some([p[0] + (z0 - p[2]) * mx, p[1] + (z0 - p[2]) * my, mx, my])
}

/// The rms radius of a ghost, its centroid in y, and the share of the rays that arrive.
fn ghost(sys: &Sys, s: &Setup, pair: (usize, usize), field: f64, z0: f64, across: usize) -> Result<(f64, f64, f64, usize), String> {
    let zp = pupil(sys, s)?;
    let (zs, _) = sys.places();
    let half = (across - 1) as f64 / 2.;
    let mut sent = 0;
    let mut hits = Hits { at: vec![], blocked: 0, lost: None };
    for w in &s.waves {
        let ns = sys.indices(*w)?;
        for a in 0..across {
            for b in 0..across {
                let (px, py) = (a as f64 / half - 1., b as f64 / half - 1.);
                if px * px + py * py > 1. + 1e-12 {
                    continue;
                }
                sent += 1;
                let (p, d) = launch(s, field, zp, px * s.beam / 2., py * s.beam / 2.);
                hits.at.extend(bounce(sys, &ns, &zs, pair, p, d, z0));
            }
        }
    }
    Ok((hits.spot(0.).0, hits.middle(0.).1, hits.at.len() as f64 / sent as f64, hits.at.len()))
}

fn percent(cell: &str, words: &str) -> Result<f64, String> {
    number_and_unit(words).filter(|(v, u)| u == "%" && (0. ..=100.).contains(v)).map(|(v, _)| v / 100.).ok_or_else(|| format!("\"{cell}\": a reflectance is 0 to 100 %"))
}

/// A share of light in percent. fmt would write 0.0000001 % as 0.
fn share(v: f64) -> String {
    if v == 0. {
        "0 %".into()
    } else {
        format!("{:.3e} %", v * 100.)
    }
}

pub fn run(args: &[String]) -> Outcome {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        return Outcome { stdout: HELP.into(), ..Outcome::default() };
    }
    let (sys, all, json) = match start("ghosts", args) {
        Ok(x) => x,
        Err(o) => return o,
    };
    if sys.surfs.iter().any(|s| s.glass == "MIRROR") {
        return bad("a lens with a mirror is not read by ghosts yet");
    }
    let (s, rest) = match setup(&sys, &all) {
        Ok(x) => x,
        Err(e) => return bad(&e),
    };
    let every_ns: Vec<Vec<f64>> = match s.waves.iter().map(|w| sys.indices(*w)).collect::<Result<Vec<_>, String>>() {
        Ok(n) => n,
        Err(e) => return bad(&e),
    };
    // None: not given; Some(None): uncoated.
    let mut every: Option<Option<f64>> = None;
    let mut own: Vec<Option<f64>> = vec![None; sys.surfs.len()];
    let (mut light, mut size) = (None, None);
    for cell in &rest {
        let low = cell.to_lowercase();
        if let Some(r) = low.strip_prefix("reflectance ") {
            let v = if r.trim() == "uncoated" {
                None
            } else {
                match percent(cell, r) {
                    Ok(v) => Some(v),
                    Err(e) => return bad(&e),
                }
            };
            if every.replace(v).is_some() {
                return bad("reflectance is given twice");
            }
            continue;
        }
        if let Some((name, r)) = low.strip_prefix("surface ").and_then(|t| t.split_once(" reflectance ")) {
            let Some(i) = sys.surfs.iter().position(|x| x.name == name.trim()) else { return bad(&format!("\"{cell}\": the lens has no such surface")) };
            match percent(cell, r) {
                Ok(v) if own[i].is_none() => own[i] = Some(v),
                Ok(_) => return bad(&format!("\"{cell}\": given twice")),
                Err(e) => return bad(&e),
            }
            continue;
        }
        let l = match limit(cell) {
            Ok(l) => l,
            Err(_) => return bad(&format!("\"{cell}\" is not read by ghosts; see: wave ghosts --help")),
        };
        let twice = match (l.name.as_str(), l.op, mm(&format!("{} {}", l.value, l.unit))) {
            ("ghost light", Op::Le, _) if l.unit == "%" && l.value >= 0. => light.replace(l.value / 100.).is_some(),
            ("ghost size", Op::Ge, Some(v)) if v >= 0. => size.replace(v).is_some(),
            _ => return bad(&format!("\"{cell}\": the limits are ghost light <= a percent and ghost size >= a length")),
        };
        if twice {
            return bad(&format!("\"{cell}\": this limit is given twice"));
        }
    }
    let mut r = vec![];
    for (i, o) in own.iter().enumerate() {
        // The most of all wavelengths, because the light of a ghost is given as an upper bound.
        let bare = every_ns.iter().map(|ns| {
            let n1 = if i == 0 { 1. } else { ns[i - 1] };
            ((n1 - ns[i]) / (n1 + ns[i])).powi(2)
        }).fold(0., f64::max);
        let same = bare < 1e-24;
        r.push(match (same, o, every) {
            (_, Some(v), _) => *v,
            (true, None, _) => 0.,
            (_, None, Some(Some(v))) => v,
            (_, None, Some(None)) => bare,
            (_, None, None) => return bad(&format!("the reflectance of surface {} is not given: write reflectance 0.5 %, or reflectance uncoated", sys.surfs[i].name)),
        });
    }
    // The picture itself has to be there, and gives the plane.
    let main = match spots(&sys, &s, FINE) {
        Ok(m) => m,
        Err(e) => return finish("No picture to compare with.", &[], &[Item::nc("ghosts", e)], json),
    };
    let mut items = vec![];
    let mut worst = (0., String::new());
    for j in 1..r.len() {
        for i in 0..j {
            if r[i] * r[j] == 0. {
                continue;
            }
            for f in &s.fields {
                let name = format!("surfaces {} and {} at {}", sys.surfs[j].name, sys.surfs[i].name, field_name(&s, *f));
                let (a, b) = match (ghost(&sys, &s, (i, j), *f, main.z, COARSE), ghost(&sys, &s, (i, j), *f, main.z, FINE)) {
                    (Ok(a), Ok(b)) => (a, b),
                    (Err(e), _) | (_, Err(e)) => return bad(&e),
                };
                let of = |share: f64| r[i] * r[j] * share;
                if of(b.2) > worst.0 {
                    worst = (of(b.2), name.clone());
                }
                if b.3 == 0 {
                    items.push(Item::tagged("Ghost", &name, V::Pass, "no ray arrives at the image plane".into()));
                    continue;
                }
                items.push(Item::tagged("Ghost", &name, V::Pass, format!("rms radius {} um, centroid at y {} mm, light at most {}", um(b.0), d3(b.1), share(of(b.2)))));
                if let Some(lim) = light {
                    let text = format!("{} against <= {}", share(of(b.2)), share(lim));
                    items.push(match (Op::Le.holds(of(a.2), lim), Op::Le.holds(of(b.2), lim)) {
                        (true, true) => Item::new(&format!("ghost light {name}"), V::Pass, text),
                        (false, false) => Item::new(&format!("ghost light {name}"), V::Fail, text),
                        _ => Item::nc(&format!("ghost light {name}"), format!("{text}; too close to call")),
                    });
                }
                if let Some(lim) = size {
                    let what = format!("ghost size {name}");
                    let text = format!("{} um against >= {} um", um(b.0), um(lim));
                    items.push(if a.3 < 10 {
                        Item::nc(&what, format!("{text}; too few rays arrive to give a size"))
                    } else {
                        match (Op::Ge.holds(a.0, lim), Op::Ge.holds(b.0, lim)) {
                            (true, true) => Item::new(&what, V::Pass, text),
                            (false, false) => Item::new(&what, V::Fail, text),
                            _ => Item::nc(&what, format!("{text}; too close to call")),
                        }
                    });
                }
            }
        }
    }
    if items.is_empty() {
        items.push(Item::nc("ghosts", "fewer than two surfaces reflect, so there is no pair".into()));
    }
    let mut notes = vec![format!("The picture has an rms radius of {} um. The light of a ghost is an upper bound: losses on its way are not taken off.", um(main.each.iter().map(|e| e.0).fold(0., f64::max)))];
    if worst.0 > 0. {
        notes.push(format!("Most light: {}, {}.", worst.1, share(worst.0)));
    }
    finish(&format!("Two reflections in a lens of {} surfaces, image plane {} mm from the first.", r.len(), fmt(main.z)), &notes, &items, json)
}
