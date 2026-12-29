//! `wave sum exposure, ...`: how long one pixel may collect light before it is too full, and how long it has to for an SNR.
//!
//! Everything is of one pixel, the brightest one: it is full first. With the rates S (signal), B (background) and D (dark) in
//! electrons a second, the read noise R and a time t:
//!   longest time = share of the full well / (S + B + D)
//!   SNR = S t / sqrt((S + B + D) t + R^2)     (the CCD equation, as in `sensor snr`)
//!   shortest time for an SNR of q: S^2 t^2 = q^2 ((S + B + D) t + R^2), its positive root.

use super::fmt;
use super::optics::{Dim, Out};
use super::sums::{Cells, Done};

pub const HELP: &str = "  exposure, signal 40000 e/s, background 100 e/s, dark 2 e/s, read noise 3 e, full well 10000 e, fill 70 %
         [, target snr 30 dB] [, time 100 ms] [, longest exposure >= 5 ms]
      longest exposure, snr at longest, dynamic range; with target snr: shortest exposure, longest over shortest;
      with time: well used, snr at time
      All of it is for one pixel, the brightest one. fill is how much of the full well you allow yourself.
";

/// The time at which one pixel has the SNR `q` (a ratio). `all` is every rate together, the signal in it.
pub fn time_for(q: f64, signal: f64, all: f64, read: f64) -> f64 {
    let b = q * q * all;
    (b + (b * b + 4. * signal * signal * q * q * read * read).sqrt()) / (2. * signal * signal)
}

pub(crate) fn exposure(cells: &[&str]) -> Result<Done, String> {
    let c = Cells::read("exposure", &["signal", "background", "dark", "read noise", "full well", "fill", "target snr", "time"], cells)?;
    let s = c.above("signal", Dim::ElectronRate)?;
    let b = c.from_zero("background", Dim::ElectronRate)?;
    let d = c.from_zero("dark", Dim::ElectronRate)?;
    let r = c.from_zero("read noise", Dim::Electrons)?;
    let well = c.above("full well", Dim::Electrons)?;
    let fill = c.above("fill", Dim::Percent)?;
    if fill > 100. {
        return Err("fill lies above 0 and up to 100 %: a pixel holds no more than its full well".into());
    }
    let target = if c.has("target snr") { Some(c.above("target snr", Dim::Db)?) } else { None };
    let time = if c.has("time") { Some(c.above("time", Dim::Time)?) } else { None };
    let all = s + b + d;
    let snr = |t: f64| 20. * (s * t / (all * t + r * r).sqrt()).log10();
    let longest = fill / 100. * well / all;
    // The smallest signal with an SNR of 1 in an exposure of this length (EMVA 1288, as in `sensor snr`).
    let range = |t: f64| 20. * (well / ((r * r + d * t + 0.25).sqrt() + 0.5)).log10();
    let mut outs = vec![
        Out::ok("longest exposure", longest, Dim::Time, "ms"),
        Out::ok("snr at longest", snr(longest), Dim::Db, "dB"),
        Out::ok("dynamic range", range(time.unwrap_or(longest)), Dim::Db, "dB"),
    ];
    let mut notes = vec![];
    if let Some(q) = target {
        let shortest = time_for(10_f64.powf(q / 20.), s, all, r);
        outs.push(Out::ok("shortest exposure", shortest, Dim::Time, "ms"));
        outs.push(Out::ok("longest over shortest", longest / shortest, Dim::Plain, ""));
        if shortest > longest {
            notes.push(format!("No single exposure does both: at {} ms the pixel is as full as you allow, and the SNR of {} dB needs {} ms. Add several pictures, or take a pixel with a larger full well.", fmt(longest * 1e3), fmt(q), fmt(shortest * 1e3)));
        }
    }
    if let Some(t) = time {
        let used = all * t / well * 100.;
        outs.push(Out::ok("well used", used, Dim::Percent, "%"));
        outs.push(if used > 100. { Out::none("snr at time", "the pixel is full before this time is over", Dim::Db, "dB") } else { Out::ok("snr at time", snr(t), Dim::Db, "dB") });
    }
    notes.push(format!("Dynamic range is the full well over the smallest signal with an SNR of 1, with the dark electrons of an exposure of {} ms.", fmt(time.unwrap_or(longest) * 1e3)));
    notes.push("Shot, dark and read noise of one pixel only. Pixels that differ in gain, the steps of the converter and a picture that moves during the exposure are left out.".into());
    Ok(Done { outs, notes, sources: vec![] })
}
