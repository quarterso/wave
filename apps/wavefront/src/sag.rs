//! `wave sag DESIGN.csv MEASURED.csv, remove piston tilt, pv <= 2 um, rms <= 0.5 um` (row 88): a freeform surface as measured
//! against its design sag, both maps in the same frame at the same points.
//!
//! error = measured - design. What is taken out is typed: nothing, piston (the mean) or piston tilt (the least squares plane).
//! Nothing is shifted or turned sideways, and nothing is interpolated: every design point needs a measured one at the same x and y.

use super::cmd::*;
use super::tab;
use super::{fmt, norm, unit, Dim, Outcome};

pub const HELP: &str = "\
wave sag: a measured surface against the design sag

usage:
  wave sag DESIGN.csv MEASURED.csv, remove piston tilt, pv <= 2 um, rms <= 0.5 um [--json]

Both files have the heading x_mm,y_mm,sag_um (or sag_mm), one row a point, at the same points and in the same frame.
remove nothing | piston | piston tilt     must be written. Tilt is the least squares plane.
pv is highest less lowest error; rms is the root of the mean square of the error that is left.
";

/// x and y in mm, sag in um.
fn read(path: &str) -> Result<(Vec<(f64, f64, f64)>, bool), String> {
    let t = read_text(path).and_then(|x| tab::read(path, &x))?;
    let pos = |h: &str| t.head.iter().position(|c| c == h);
    let (sag, k) = match (pos("sag_um"), pos("sag_mm")) {
        (Some(i), None) => (i, 1.),
        (None, Some(i)) => (i, 1000.),
        _ => return Err(format!("{path}: the heading needs one of sag_um and sag_mm")),
    };
    let (Some(x), Some(y)) = (pos("x_mm"), pos("y_mm")) else { return Err(format!("{path}: the heading needs x_mm and y_mm")) };
    if t.head.len() != 3 {
        return Err(format!("{path}: the columns are x_mm, y_mm and the sag, and no other"));
    }
    let mut p: Vec<(f64, f64, f64)> = vec![];
    for (n, row) in &t.rows {
        let q = (tab::num(path, *n, "x", &row[x])?, tab::num(path, *n, "y", &row[y])?, tab::num(path, *n, "sag", &row[sag])? * k);
        if p.iter().any(|r| at(r, &q)) {
            return Err(format!("{path}: line {n}: this point is given twice"));
        }
        p.push(q);
    }
    Ok((p, t.dropped))
}

fn at(a: &(f64, f64, f64), b: &(f64, f64, f64)) -> bool {
    (a.0 - b.0).abs() <= 1e-6 && (a.1 - b.1).abs() <= 1e-6
}

pub fn run(args: &[String]) -> Outcome {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        return Outcome { stdout: HELP.into(), ..Outcome::default() };
    }
    let cli = match parse("sag", args, 2) {
        Ok(c) => c,
        Err(e) => return bad(&e),
    };
    if let Some(e) = one_file_twice(&cli.files) {
        return bad(&e);
    }
    let mut remove = None;
    // The name of the figure and its limit in um.
    let mut limits: Vec<(String, f64)> = vec![];
    for cell in cli.lines.iter().flat_map(|l| cells(l)) {
        if let Some(r) = norm(cell).strip_prefix("remove ") {
            if remove.is_some() {
                return bad(&format!("\"{cell}\": what is taken out is given twice"));
            }
            remove = match r {
                "nothing" => Some(0),
                "piston" => Some(1),
                "piston tilt" => Some(3),
                _ => return bad(&format!("\"{cell}\": remove nothing, piston or piston tilt")),
            };
            continue;
        }
        let l = match limit(cell) {
            Ok(l) => l,
            Err(e) => return bad(&e),
        };
        let um = if l.unit == "nm" { Some(l.value * 1e-3) } else { unit(&l.unit).and_then(|(d, k)| (d == Dim::Length).then_some(l.value * k * 1000.)) };
        match um {
            Some(v) if (l.name == "pv" || l.name == "rms") && l.op == Op::Le && v >= 0. && !limits.iter().any(|x| x.0 == l.name) => limits.push((l.name, v)),
            _ => return bad(&format!("\"{cell}\": the limits are pv <= and rms <= a length, each once")),
        }
    }
    let Some(remove) = remove else { return bad("say what is taken out: remove nothing, remove piston or remove piston tilt") };
    if limits.is_empty() {
        return bad("sag needs a limit: pv <= 2 um or rms <= 0.5 um");
    }
    let ((design, dd), (meas, md)) = match (read(&cli.files[0]), read(&cli.files[1])) {
        (Ok(a), Ok(b)) => (a, b),
        (Err(e), _) | (_, Err(e)) => return bad(&e),
    };
    if let Some(m) = meas.iter().find(|m| !design.iter().any(|d| at(d, m))) {
        return bad(&format!("the measured point x {} y {} mm is not a design point; nothing is interpolated", fmt(m.0), fmt(m.1)));
    }
    let mut e: Vec<(f64, f64, f64)> = vec![];
    for d in &design {
        if let Some(m) = meas.iter().find(|m| at(d, m)) {
            e.push((d.0, d.1, m.2 - d.2));
        }
    }
    let missing = design.len() - e.len();
    if e.len() < [2, 2, 0, 4][remove] {
        return bad("too few points for what is taken out (2 for piston, 4 for piston and tilt)");
    }
    if e.is_empty() {
        return bad("no point to compare");
    }
    let n = e.len() as f64;
    let (mx, my, mz) = e.iter().fold((0.0_f64, 0.0_f64, 0.0_f64), |s, p| (s.0 + p.0 / n, s.1 + p.1 / n, s.2 + p.2 / n));
    let mut removed = "Nothing was taken out.".to_string();
    if remove == 1 {
        removed = format!("Piston taken out: {} um.", fmt(mz));
        e.iter_mut().for_each(|p| p.2 -= mz);
    } else if remove == 3 {
        let (mut xx, mut xy, mut yy, mut xz, mut yz) = (0., 0., 0., 0., 0.);
        for p in &e {
            let (x, y, z) = (p.0 - mx, p.1 - my, p.2 - mz);
            xx += x * x;
            xy += x * y;
            yy += y * y;
            xz += x * z;
            yz += y * z;
        }
        let det: f64 = xx * yy - xy * xy;
        if !(det > 1e-9 * xx * yy) {
            return bad("the points lie on one line, so a tilt cannot be found");
        }
        let (bx, by) = ((xz * yy - yz * xy) / det, (yz * xx - xz * xy) / det);
        removed = format!("Taken out: piston {} um at the middle of the points, tilt {} um/mm along x and {} um/mm along y.", fmt(mz), fmt(bx), fmt(by));
        e.iter_mut().for_each(|p| p.2 -= mz + bx * (p.0 - mx) + by * (p.1 - my));
    }
    let high = e.iter().map(|p| p.2).fold(f64::NEG_INFINITY, f64::max);
    let low = e.iter().map(|p| p.2).fold(f64::INFINITY, f64::min);
    let pv = high - low;
    let rms = (e.iter().map(|p| p.2 * p.2).sum::<f64>() / n).sqrt();
    let cut = dd || md;
    let mut items = vec![];
    for (name, lim) in &limits {
        let v = if name == "pv" { pv } else { rms };
        let text = format!("{} um against <= {} um", fmt(v), fmt(*lim));
        items.push(if missing > 0 {
            Item::nc(name, format!("{text}; {missing} design point(s) were not measured"))
        } else {
            Item::new(name, if Op::Le.holds(v, *lim) { V::Pass } else { V::Fail }, text)
        });
    }
    if cut {
        items.push(lost("points"));
    }
    let mut notes = vec![removed];
    if remove == 0 {
        notes.push(format!("Mean error {} um. pv does not show an offset that all points share.", fmt(mz)));
    }
    finish(&format!("{} points compared, pv {} um, rms {} um.", e.len(), fmt(pv), fmt(rms)), &notes, &items, cli.json)
}
