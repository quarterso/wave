//! Wavefront error (peak to valley, root mean square) and the Strehl ratio, against a written limit.
//!
//! The unit is always said: nm, or waves at a wavelength. A Strehl ratio is taken as it was measured, or worked out from the
//! rms wavefront error by Marechal's formula when the spec names it.

use std::f64::consts::PI;

use super::bright::{pick, row_point, same_point, Pt, Scope};
use super::own::{at_most, cut, place, place_text, req, Got, Own, P};
use super::{fmt, limit, norm, optics, same, Req, Row};

#[derive(Clone, Debug)]
pub(super) struct Wave {
    rms: bool,
    /// None: a value without a point, for a part that is measured as a whole.
    pub scope: Option<Scope>,
    /// The wavelength in nm when the limit is in waves. None: the limit is in nm.
    at: Option<f64>,
}

impl Wave {
    fn quantity(&self) -> &'static str {
        if self.rms { "wavefront error rms" } else { "wavefront error peak to valley" }
    }
    /// The wavelength of a limit in waves, in nm.
    pub fn at(&self) -> Option<f64> {
        self.at
    }
    pub fn unit(&self) -> &'static str {
        if self.at.is_some() { "waves" } else { "nm" }
    }
    pub fn describe(&self) -> String {
        let mut t = if self.rms { "rms".to_string() } else { "peak to valley".to_string() };
        if let Some(s) = &self.scope {
            t += &format!(", {}", place_text(s));
        }
        if let Some(w) = self.at {
            t += &format!(", waves at {} nm", fmt(w));
        }
        t
    }
}

/// A length in nm: "632.8 nm", "0.55 um".
pub(super) fn nm(s: &str) -> Option<f64> {
    let (v, u) = super::number_and_unit(s)?;
    match optics::unit(&u) {
        Some((optics::Dim::Length, k)) if v > 0. && (v * k * 1e6).is_finite() => Some(v * k * 1e6),
        _ => None,
    }
}

/// How many nm the unit is, and the wavelength when it is waves.
fn wave_unit(u: &str) -> Result<(f64, Option<f64>), String> {
    let t = u.trim().to_lowercase();
    if let Some(rest) = ["waves", "wave", "λ"].into_iter().find_map(|w| t.strip_prefix(w)) {
        return rest.trim().strip_prefix("at ").and_then(nm).map(|w| (w, Some(w))).ok_or_else(|| format!("\"{}\" does not say at which wavelength: write waves at 632.8 nm", u.trim()));
    }
    match optics::unit(&t) {
        Some((optics::Dim::Length, k)) => Ok((k * 1e6, None)),
        _ if t.is_empty() => Err("a wavefront error needs its unit: nm, or waves at 632.8 nm".into()),
        _ => Err(format!("the unit \"{}\" is not one for a wavefront error: write nm, or waves at 632.8 nm", u.trim())),
    }
}

pub(super) fn parse_wave(cells: &[&str]) -> Result<Req, String> {
    if !(3..=5).contains(&cells.len()) {
        return Err(format!("{} cells found, 4 expected: wavefront error, rms, field 0, <= 0.07 waves at 550 nm   (peak to valley for rms; without the field for a part measured as a whole)", cells.len()));
    }
    let rms = match norm(cells[1]).as_str() {
        "rms" | "root mean square" => true,
        "peak to valley" | "pv" | "p v" | "ptv" | "p to v" => false,
        _ => return Err(format!("\"{}\" does not say which wavefront error: write rms or peak to valley", cells[1])),
    };
    let (scope, lim) = if cells.len() == 3 { (None, cells[2]) } else { (Some(place(cells[2], cells.get(4))?), cells[3]) };
    let (most, u) = at_most(lim, "a wavefront error")?;
    let (k, at) = wave_unit(&u)?;
    let most = if at.is_some() { most } else { most * k };
    let w = Wave { rms, scope, at };
    Ok(req(w.quantity(), None, Some(most), Own::Wave(w)))
}

pub(super) fn parse_strehl(cells: &[&str]) -> Result<Req, String> {
    const SHAPE: &str = "strehl ratio, field 0, >= 0.8   or   strehl ratio, Marechal at 550 nm, field 0, >= 0.8";
    // The second cell is a place or a formula.
    let words = cells.get(1).map(|c| c.to_lowercase().replace('é', "e")).unwrap_or_default();
    let placed = ["field", "point", "whole"].iter().any(|w| words.starts_with(w));
    let rest = &cells[(if placed { 1 } else { 2_usize }).min(cells.len())..];
    if !(2..=3).contains(&rest.len()) {
        return Err(format!("{} cells found; write: {SHAPE}", cells.len()));
    }
    let wl = if placed {
        None
    } else if let Some(r) = words.strip_prefix("marechal") {
        Some(r.trim().strip_prefix("at ").and_then(nm).ok_or_else(|| format!("\"{}\" needs its wavelength: Marechal at 550 nm", cells[1]))?)
    } else {
        return Err(format!("\"{}\" is not a formula Wave uses for the Strehl ratio: it has Marechal at 550 nm, which never reads too high. The exponential one can, so it is not used", cells[1]));
    };
    let scope = place(rest[0], rest.get(2))?;
    let (lo, hi, u) = limit(rest[1])?;
    let (Some(lo), None) = (lo, hi) else { return Err("a limit on a Strehl ratio is a minimum: >= 0.8".into()) };
    let k = match u.as_str() { "" => 1., "%" => 0.01, _ => return Err(format!("a Strehl ratio has no unit, or %, not \"{u}\"")) };
    if !(lo * k > 0. && lo * k <= 1.) {
        return Err("a Strehl ratio lies above 0 and up to 1".into());
    }
    Ok(req("strehl ratio", Some(lo * k), None, match wl { Some(w) => Own::StrehlFromRms(w, scope), None => Own::Strehl(scope) }))
}

/// The rows of a quantity at the place that is asked for; without a place, the one row that has none.
fn at_place<'a>(q: &str, scope: Option<&Scope>, rows: &'a [Row]) -> Result<Vec<(&'a Row, Option<Pt>, String)>, String> {
    if let Some(s) = scope {
        return Ok(pick(q, s, rows)?.into_iter().map(|(r, p, n)| (r, Some(p), n)).collect());
    }
    let mine: Vec<&Row> = rows.iter().filter(|r| r.name == q).collect();
    if let Some(r) = mine.iter().find(|r| r.cut) {
        return Err(cut(r));
    }
    if let Some(r) = mine.iter().find(|r| r.field.is_some() || r.label.is_some()) {
        return Err(format!("the measured {q} rows name points (line {}) and the spec names none; add field 0, point P1 or whole field to the spec line", r.line));
    }
    match mine.as_slice() {
        [] => Err(format!("no \"{q}\" in the measured file")),
        [r] => Ok(vec![(r, None, String::new())]),
        [a, b, ..] => Err(format!("{q} is given twice (line {} and line {}); the file must say which one counts", a.line, b.line)),
    }
}

/// One row in nm, and the wavelength it is written with.
fn in_nm(r: &Row) -> Result<(f64, Option<f64>), String> {
    let (k, at) = wave_unit(&r.unit).map_err(|e| format!("line {}: {e}", r.line))?;
    let x = r.value * k;
    if !(x.is_finite() && x > 0.) {
        return Err(format!("the {} {} (line {}) is not above 0", r.name, fmt(r.value), r.line));
    }
    Ok((x, at))
}

/// The wavelength in nm at which a row was measured, when its wavelength column says so.
fn measured_at(r: &Row) -> Result<Option<f64>, String> {
    let c = r.col("wavelength").trim();
    if c.is_empty() {
        return Ok(None);
    }
    nm(c).map(Some).ok_or_else(|| format!("the wavelength \"{c}\" (line {}) is not a length with its unit, such as 550 nm", r.line))
}

fn same_place(r: &Row, p: Option<&Pt>) -> bool {
    match (p, &r.label, &r.field) {
        (None, None, None) => true,
        (Some(Pt::Label(a)), Some(b), _) => a == b,
        (Some(p), None, Some(f)) => same_point(p, &Pt::Num(f.kind(), f.base())),
        _ => false,
    }
}

/// The wavelength in nm of a row, from its unit or its column. None when it says none, one that cannot be read, or two that differ.
fn wavelength_of(r: &Row) -> Option<f64> {
    let unit = wave_unit(&r.unit).ok().and_then(|u| u.1);
    match (unit, measured_at(r).ok()?) {
        (Some(a), Some(b)) => same(a, b).then_some(a),
        (a, b) => a.or(b),
    }
}

/// True when both are known and are not one.
fn other_wavelength(a: Option<f64>, b: Option<f64>) -> bool {
    matches!((a, b), (Some(a), Some(b)) if !same(a, b))
}

/// The rows without those of `q` at another wavelength than `at`, where the file has one at `at` for the same place. A row that
/// stands alone at its place stays, so that the answer names its wavelength, and so does a row that may be cut.
fn at_wavelength(q: &str, at: Option<f64>, rows: &[Row]) -> Vec<Row> {
    let wanted: Vec<&Row> = rows.iter().filter(|r| r.name == q && at.is_some_and(|a| wavelength_of(r).is_some_and(|w| same(w, a)))).collect();
    let beside = |r: &Row| !r.cut && other_wavelength(at, wavelength_of(r)) && wanted.iter().any(|w| same_place(w, row_point(r).map(|p| p.0).as_ref()));
    rows.iter().filter(|r| r.name != q || !beside(r)).cloned().collect()
}

/// The readings in nm. `at`: the wavelength that the spec names. Waves at another one are not taken, and neither is a row that
/// was measured at another one, whatever its unit.
/// With a row at the wavelength of the spec at the same place, the rows at the others are left out.
fn readings(q: &str, scope: Option<&Scope>, at: Option<f64>, rows: &[Row]) -> Result<Vec<(Option<Pt>, String, f64, String)>, String> {
    let mut out = vec![];
    let judged = at_wavelength(q, at, rows);
    for (r, p, name) in at_place(q, scope, &judged)? {
        let (x, own) = in_nm(r)?;
        if let (Some(a), Some(b)) = (at, own) {
            if !same(a, b) {
                return Err(format!("line {} is in waves at {} nm and the spec is for {} nm; a lens has another wavefront error at each wavelength, so nothing is converted", r.line, fmt(b), fmt(a)));
            }
        }
        let column = measured_at(r)?;
        if let (Some(a), Some(c)) = (at, column) {
            if !same(a, c) {
                return Err(format!("line {} was measured at {} nm and the spec is for {} nm; a lens has another wavefront error at each wavelength, so nothing is converted", r.line, fmt(c), fmt(a)));
            }
        }
        if let (Some(b), Some(c)) = (own, column) {
            if !same(b, c) {
                return Err(format!("line {} is in waves at {} nm and its wavelength column says {} nm; the file must say which one counts", r.line, fmt(b), fmt(c)));
            }
        }
        // The rms of anything is at most half of its peak to valley. 2 % is left for rounding.
        let rms = q.ends_with("rms");
        let other = if rms { "wavefront error peak to valley" } else { "wavefront error rms" };
        // Two measurements at two wavelengths say nothing of each other.
        for o in rows.iter().filter(|o| o.name == other && same_place(o, p.as_ref()) && !other_wavelength(wavelength_of(r), wavelength_of(o))) {
            if let Ok((y, _)) = in_nm(o) {
                let (s, pv) = if rms { (x, y) } else { (y, x) };
                if s > pv / 2. * 1.02 {
                    return Err(format!("the rms of {} nm and the peak to valley of {} nm (line {} and line {}) cannot both be right: an rms is at most half of the peak to valley", fmt(s), fmt(pv), r.line, o.line));
                }
            }
        }
        let say = match (at, own) {
            (Some(_), None) if column.is_none() => format!("{} nm in the file, which does not name the wavelength of the measurement", fmt(x)),
            (None, None) if column.is_some() => format!("measured at {} nm, and the spec names no wavelength", fmt(column.unwrap_or(f64::NAN))),
            (None, Some(w)) => format!("{} waves at {} nm in the file", fmt(r.value), fmt(w)),
            _ => String::new(),
        };
        out.push((p, name, x, say));
    }
    Ok(out)
}

pub(super) fn wave(w: &Wave, rows: &[Row]) -> Got {
    let all = readings(w.quantity(), w.scope.as_ref(), w.at, rows)?;
    Ok((all.into_iter().map(|(_, name, x, say)| P::exact(name, x / w.at.unwrap_or(1.), say)).collect(), None))
}

/// A measured Strehl ratio, from 0 to 1.
fn ratio(r: &Row) -> Result<f64, String> {
    let k = match r.unit.trim() { "" => 1., "%" => 0.01, u => return Err(format!("the unit \"{u}\" (line {}) is not one for a Strehl ratio: it has none, or %", r.line)) };
    let x = r.value * k;
    if x > 0. && x <= 1. + 1e-9 { Ok(x) } else { Err(format!("a Strehl ratio of {} {} (line {}) is not possible: it lies above 0 and up to 1; if it is a percent, write % in the unit column", fmt(r.value), r.unit.trim(), r.line)) }
}

pub(super) fn strehl(scope: &Scope, rows: &[Row]) -> Got {
    if !rows.iter().any(|r| r.name == "strehl ratio") && rows.iter().any(|r| r.name == "wavefront error rms") {
        return Err("no \"strehl ratio\" in the measured file. It has an rms wavefront error: to work the ratio out from that, name the formula in the spec, such as strehl ratio, Marechal at 550 nm, field 0, >= 0.8".into());
    }
    let pts: Result<Vec<P>, String> = pick("strehl ratio", scope, rows)?.into_iter().map(|(r, _, name)| Ok(P::exact(name, ratio(r)?, String::new()))).collect();
    Ok((pts?, None))
}

/// Marechal's formula for an rms wavefront error of s waves: S = (1 - (2 pi s)^2 / 2)^2. V. N. Mahajan, "Strehl ratio for
/// primary aberrations: some analytical results", J. Opt. Soc. Am. 72, 1258 (1982), eq 8 (opened 2026-12-21).
///
/// It never reads high for an evenly lit pupil: S >= <cos(phase - mean)>^2 (eq 6 there), and cos a >= 1 - a^2 / 2. It reads
/// low by less than 10 % of S while S is above 0.6 (the abstract, for primary aberrations). So S lies between it and it / 0.9.
/// The upper end is for smooth (primary) aberrations only. A step of one whole wave over 1 % of the pupil has an rms of 0.0995 waves
/// and leaves S at 1, so the answer says what it takes the wavefront for.
fn marechal(s: f64) -> Option<(f64, f64)> {
    let inside = 1. - (2. * PI * s).powi(2) / 2.;
    let low = inside * inside;
    (inside > 0. && low > 0.6).then_some((low, (low / 0.9).min(1.)))
}

pub(super) fn strehl_from_rms(wl: f64, scope: &Scope, rows: &[Row]) -> Got {
    let mut out = vec![];
    for (p, name, x, told) in readings("wavefront error rms", Some(scope), Some(wl), rows)? {
        let s = x / wl;
        let Some((lo, hi)) = marechal(s) else {
            return Err(format!("the rms wavefront error at {name} is {} waves at {} nm; Marechal's formula is used only where it gives more than 0.6, which is up to 0.106 waves", fmt(s), fmt(wl)));
        };
        for r in rows.iter().filter(|r| r.name == "strehl ratio" && same_place(r, p.as_ref()) && !other_wavelength(Some(wl), wavelength_of(r))) {
            let m = ratio(r)?;
            // 2 % is left for rounding.
            if m < lo * 0.98 || m > hi * 1.02 {
                return Err(format!("the file has a measured Strehl ratio of {} at {name} (line {}), and the rms wavefront error gives {} to {}: the two do not agree", fmt(m), r.line, fmt(lo), fmt(hi)));
            }
        }
        let told = if told.is_empty() { told } else { format!("; {told}") };
        out.push(P { name, x: lo, lo, hi, say: format!("from an rms of {} waves at {} nm; the true ratio is this or up to a ninth more for a smooth wavefront (primary aberrations); with steps or narrow defects it can be higher{told}", fmt(s), fmt(wl)) });
    }
    Ok((out, None))
}
