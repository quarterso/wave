//! `wave sum housing, ...`: a round glass in a metal housing, from the coldest to the warmest day.
//!
//! Each part grows by its own expansion: with the radius a of the glass, the gap g around it at the temperature T0 at which it
//! was put together, and dT = T - T0,
//!   gap(T) = (a + g) (1 + housing dT) - a (1 + glass dT)
//! A bond that fills the gap and pulls at no temperature is as thick as the three expansions balance:
//!   (a + t) housing = a glass + t bond,  so  t = a (housing - glass) / (bond - housing)
//! This is the simple form: a bond that is held at its faces expands more through its thickness, and then a thinner one is right.

use super::fmt;
use super::optics::{Dim, Out};
use super::sums::{Cells, Done};

pub const HELP: &str = "  housing, glass diameter 50 mm, gap 0.05 mm, glass expansion 7.1 ppm/K, housing expansion 23.6 ppm/K,
         assembled 20 C, coldest -40 C, warmest 60 C [, bond expansion 200 ppm/K] [, smallest gap >= 0.01 mm]
      gap at coldest, gap at warmest, smallest gap, largest gap, decentre; with bond expansion: bond thickness
      gap is all around, on the radius. The expansions are those of your glass and your metal, for this range.
      A smallest gap below 0 mm is a glass that is squeezed. How much stress that makes is not worked out.
";

pub(crate) fn housing(cells: &[&str]) -> Result<Done, String> {
    let c = Cells::read("housing", &["glass diameter", "gap", "glass expansion", "housing expansion", "assembled", "coldest", "warmest", "bond expansion"], cells)?;
    let a = c.above("glass diameter", Dim::Length)? / 2.;
    let g = c.from_zero("gap", Dim::Length)?;
    let (kg, kh) = (c.must("glass expansion", Dim::Expansion)?, c.must("housing expansion", Dim::Expansion)?);
    let (t0, cold, warm) = (c.must("assembled", Dim::Celsius)?, c.must("coldest", Dim::Celsius)?, c.must("warmest", Dim::Celsius)?);
    if [t0, cold, warm].iter().any(|t| *t < -273.15) {
        return Err("no temperature is below -273.15 C".into());
    }
    if !(cold <= t0 && t0 <= warm) {
        return Err("coldest, assembled and warmest go upwards: the parts were put together somewhere in between".into());
    }
    // 1000 ppm/K is more than any solid here: a number typed in 1/K as if it was ppm/K is caught.
    for (n, k) in [("glass expansion", kg), ("housing expansion", kh)] {
        if k.abs() > 1e-3 {
            return Err(format!("{n} is above 1000 ppm/K, more than any glass or metal: check its unit"));
        }
    }
    let gap = |t: f64| (a + g) * (1. + kh * (t - t0)) - a * (1. + kg * (t - t0));
    let (at_cold, at_warm) = (gap(cold), gap(warm));
    // A straight line in between, so the ends are the extremes.
    let (small, large) = (at_cold.min(at_warm), at_cold.max(at_warm));
    let mut outs = vec![
        Out::ok("gap at coldest", at_cold, Dim::Length, "mm"),
        Out::ok("gap at warmest", at_warm, Dim::Length, "mm"),
        Out::ok("smallest gap", small, Dim::Length, "mm"),
        Out::ok("largest gap", large, Dim::Length, "mm"),
        Out::ok("decentre", large.max(0.), Dim::Length, "mm"),
    ];
    let mut notes = vec!["Decentre is how far a loose glass can lie off the middle: the largest gap. The expansions are taken as the same over the whole range, and both parts at one temperature. A housing that warms up first is not covered.".to_string()];
    if small < 0. {
        notes.push(format!("The housing would be {} mm smaller than the glass on the radius: it squeezes the glass there. The stress is not worked out here.", fmt(-small)));
    }
    if c.has("bond expansion") {
        let kb = c.must("bond expansion", Dim::Expansion)?;
        let t = a * (kh - kg) / (kb - kh);
        outs.push(if t.is_finite() && t > 0. {
            Out::ok("bond thickness", t, Dim::Length, "mm")
        } else {
            Out::none("bond thickness", "no thickness balances these three expansions: the bond has to expand more than the housing, and the housing more than the glass", Dim::Length, "mm")
        });
        notes.push("Bond thickness is the simple balance of the three expansions. A bond that is held at both faces expands more through its thickness than its data sheet says, and then a thinner one is right: try it.".into());
    }
    Ok(Done { outs, notes, sources: vec![] })
}
