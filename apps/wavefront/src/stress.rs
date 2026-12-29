//! `wave stress MAP.csv, stress optic 2.77 1/TPa, wavelength 632.8 nm, thickness 10 mm, out to 20 mm, retardance <= 20 nm` (row 126): the
//! birefringence that a mount presses into a glass, from a stress map.
//!
//! Light runs along z. The two main stresses in the plane across it differ by s = sqrt((sx - sy)^2 + 4 txy^2), and the two polarisations
//! part by K s t: with K in 1/TPa, s in MPa and t in mm that is a number of nm. Stress along z, and shear with z, does not act in first order.
//! Where the stress changes along the light, the glass is a pile of layers, and each is a retarder: a turn of the Poincare sphere by
//! 2 pi K s t / wavelength about the axis (cos 2a, sin 2a, 0), tan 2a = 2 txy / (sx - sy). The turns are multiplied as quaternions. The angle of
//! the whole turn is only known up to half a wave, but it is never more than the sum of the layers.

use std::collections::BTreeMap;
use std::f64::consts::PI;

use super::cmd::*;
use super::rays::mm;
use super::{fmt, number_and_unit, tab, Outcome};

pub const HELP: &str = "\
wave stress: the birefringence of a stressed glass from its stress map

usage:
  wave stress MAP.csv, stress optic 2.77 1/TPa, wavelength 632.8 nm, thickness 10 mm, out to 20 mm, retardance <= 20 nm [, retardance <= 4 nm/cm]

MAP.csv has the heading x_mm,y_mm,sx_mpa,sy_mpa,txy_mpa: the stress across the light (which runs along z) at points of the glass, the same through the
whole thickness. Where it changes along the light, add the column layer_mm, the thickness of the layer: the rows of one x and y are then its
layers in the order in which the light meets them, and thickness has to be their sum.
  stress optic 2.77 1/TPa    of your glass at your wavelength (also 2.77e-6 mm2/N). It is a number of the glass maker and is never assumed
  out to 20 mm               the radius that the light uses; the map has to cover it
  retardance <= 20 nm        also in waves, and <= 4 nm/cm for the retardance over the thickness
A map from finite elements has its own error, which is not judged here, and nothing is known between the points.
Not checked: a map that does not cover the circle (an empty square of a fifth of the radius, or a place on the rim that is over 1.75 mean steps
between the points and over 0.14 of the radius away from the nearest point), or layers that add to more than half a wave and may have come round.

exit codes: 0 all held (or no limits), 2 a file or line that cannot be read, 3 a limit failed, 5 not checked
";

/// The turn of one layer: cosine and sine of half its angle, about an axis in the plane.
type Turn = [f64; 4];

fn turn(half: f64, twice: f64) -> Turn {
    [half.cos(), half.sin() * twice.cos(), half.sin() * twice.sin(), 0.]
}

/// First `a`, then `b`.
fn then(b: Turn, a: Turn) -> Turn {
    [
        b[0] * a[0] - b[1] * a[1] - b[2] * a[2] - b[3] * a[3],
        b[0] * a[1] + b[1] * a[0] + b[2] * a[3] - b[3] * a[2],
        b[0] * a[2] - b[1] * a[3] + b[2] * a[0] + b[3] * a[1],
        b[0] * a[3] + b[1] * a[2] - b[2] * a[1] + b[3] * a[0],
    ]
}

struct Column {
    x: f64,
    y: f64,
    turn: Turn,
    /// Sum of the retardances of the layers in nm, the most that the whole can have.
    sum: f64,
    thick: f64,
    layers: usize,
}

pub fn run(args: &[String]) -> Outcome {
    answered(HELP, args, work)
}

fn work(args: &[String]) -> Result<Outcome, String> {
    let cli = parse("stress", args, 1)?;
    let mut lengths: [Option<f64>; 3] = [None; 3];
    let names = ["wavelength ", "thickness ", "out to "];
    let mut optic: Option<f64> = None;
    let mut limits: Vec<Span> = vec![];
    for cell in cli.lines.iter().flat_map(|l| cells(l)) {
        let low = cell.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ");
        if let Some(t) = low.strip_prefix("stress optic ") {
            // 1 mm2/N is 1e6 1/TPa. A negative constant only swaps the axes.
            let k = number_and_unit(t).and_then(|(v, u)| match u.as_str() {
                "1/tpa" => Some(v),
                "mm2/n" | "mm^2/n" => Some(v * 1e6),
                _ => None,
            });
            let k = k.filter(|k| *k != 0. && k.abs() < 1000.).ok_or_else(|| format!("\"{cell}\": write it as stress optic 2.77 1/TPa or 2.77e-6 mm2/N"))?;
            if optic.replace(k.abs()).is_some() {
                return Err(format!("\"{cell}\": given twice"));
            }
        } else if let Some(i) = names.iter().position(|n| low.starts_with(n)) {
            let v = mm(&low[names[i].len()..]).filter(|v| *v > 0.).ok_or_else(|| format!("\"{cell}\": a length above 0 with its unit"))?;
            if lengths[i].replace(v).is_some() {
                return Err(format!("\"{cell}\": given twice"));
            }
        } else {
            let l = span(&low)?;
            if l.name != "retardance" || l.lo.is_finite() || l.hi < 0. || !["nm", "waves", "nm/cm"].contains(&l.unit.as_str()) || limits.iter().any(|x| x.unit == l.unit) {
                return Err(format!("\"{cell}\": the limits are retardance <= a number of nm, waves or nm/cm, each once"));
            }
            limits.push(l);
        }
    }
    let ([Some(wave), Some(thick), Some(reach)], Some(optic)) = (lengths, optic) else {
        return Err("stress optic, wavelength, thickness and out to are all needed; nothing is assumed".into());
    };
    let wave = wave * 1e6;
    let path = &cli.files[0];
    let t = read_text(path).and_then(|x| tab::read(path, &x))?;
    let base = ["x_mm", "y_mm", "sx_mpa", "sy_mpa", "txy_mpa"];
    let layered = t.head.len() == 6 && t.head[5] == "layer_mm";
    if t.head.len() < 5 || t.head[..5] != base || (t.head.len() > 5 && !layered) {
        return Err(format!("{path}: the heading is x_mm,y_mm,sx_mpa,sy_mpa,txy_mpa and, if wanted, layer_mm"));
    }
    let mut columns: Vec<Column> = vec![];
    // The place of each x and y in the list, by their bits.
    let mut known: BTreeMap<(u64, u64), usize> = BTreeMap::new();
    for (n, row) in &t.rows {
        let mut v = [0_f64; 6];
        for (k, c) in row.iter().enumerate() {
            v[k] = tab::num(path, *n, &t.head[k], c)?;
        }
        let d = if layered { v[5] } else { thick };
        if !(d > 0.) {
            return Err(format!("{path}: line {n}: a layer is thicker than 0"));
        }
        let (diff, shear) = (v[2] - v[3], 2. * v[4]);
        let nm = optic * diff.hypot(shear) * d;
        let one = turn(PI * nm / wave, shear.atan2(diff));
        // Adding 0 makes -0 and 0 the same place.
        let key = ((v[0] + 0.).to_bits(), (v[1] + 0.).to_bits());
        match known.get(&key) {
            Some(_) if !layered => return Err(format!("{path}: line {n}: this point is there twice; layers need the column layer_mm")),
            Some(i) => {
                let c = &mut columns[*i];
                c.turn = then(one, c.turn);
                c.sum += nm;
                c.thick += d;
                c.layers += 1;
            }
            None => {
                known.insert(key, columns.len());
                columns.push(Column { x: v[0], y: v[1], turn: one, sum: nm, thick: d, layers: 1 });
            }
        }
    }
    let read = columns.len();
    columns.retain(|c| c.x.hypot(c.y) <= reach * (1. + 1e-9));
    if columns.is_empty() {
        return Err(format!("{path}: no point lies inside {} mm", fmt(reach)));
    }
    if let Some(c) = columns.iter().find(|c| (c.thick - thick).abs() > 1e-6 * thick) {
        return Err(format!("{path}: the layers at {} {} mm add to {} mm and not to {} mm", fmt(c.x), fmt(c.y), fmt(c.thick), fmt(thick)));
    }
    let (empty, squares) = holes(&columns.iter().map(|c| (c.x, c.y)).collect::<Vec<_>>(), reach);
    let rim = bare_rim(&columns.iter().map(|c| (c.x, c.y)).collect::<Vec<_>>(), reach);
    // The least and the most that the retardance of each point can be.
    let ends = |c: &Column| {
        if c.layers == 1 {
            return (c.sum, c.sum);
        }
        let seen = c.turn[1].hypot(c.turn[2]).hypot(c.turn[3]).atan2(c.turn[0].abs()) * wave / PI;
        let straight = c.turn[1].hypot(c.turn[2]).hypot(c.turn[3]).atan2(c.turn[0]) * wave / PI;
        // Up to half a wave in all, the turn cannot have come round. Two quarter waves are half a wave, whatever the last digit says.
        if c.sum <= wave / 2. * (1. + 1e-9) { (straight, straight) } else { (seen, c.sum) }
    };
    let (mut low, mut high, mut at) = (0_f64, 0_f64, (0., 0.));
    for c in &columns {
        let (a, b) = ends(c);
        low = low.max(a);
        if b >= high {
            (high, at) = (b, (c.x, c.y));
        }
    }
    let same = high - low <= 1e-9 * high;
    let mut items = vec![];
    let place = format!("at {} {} mm", fmt(at.0), fmt(at.1));
    items.push(Item::tagged("Retardance", "largest", V::Pass, if same { format!("{} nm, {} waves, {place}", d3(high), fmt(high / wave)) } else { format!("from {} to {} nm; the layers add to more than half a wave", d3(low), d3(high)) }));
    for l in &limits {
        let k = match l.unit.as_str() {
            "nm" => 1.,
            "waves" => 1. / wave,
            _ => 10. / thick,
        };
        let what = format!("retardance in {}", l.unit);
        let text = if same { format!("{} {place} against {}", fmt(high * k), l.show()) } else { format!("from {} to {} against {}", fmt(low * k), fmt(high * k), l.show()) };
        items.push(match l.verdict(low * k, high * k) {
            V::Pass if empty > 0 => Item::nc(&what, format!("{text}; {empty} of {squares} squares of {} mm inside the circle hold no point", fmt(reach / 5.))),
            V::Pass if rim.is_some() => Item::nc(&what, format!("{text}; {}", rim.as_deref().unwrap_or_default())),
            V::NotChecked => Item::nc(&what, format!("{text}; the layers may have come round")),
            v => Item::new(&what, v, text),
        });
    }
    if t.dropped {
        items.push(lost("points"));
    }
    let notes = vec!["The error of the stress map and of the stress optic constant is not judged, and nothing is known between the points.".to_string()];
    Ok(finish(&format!("{} of {read} points lie inside {} mm, glass {} mm thick, stress optic constant {} 1/TPa.", columns.len(), fmt(reach), fmt(thick), fmt(optic)), &notes, &items, cli.json))
}
