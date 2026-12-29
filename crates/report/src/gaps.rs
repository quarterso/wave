//! Samples that are missing from a recording.
//!
//! A mean, an energy, a share of the time or "it stayed inside" speaks of every moment from one time to another. Where a
//! recording has no samples for a while, nobody knows what happened there, and a straight line over the hole is a guess. So
//! every check over a time asks here first, and one with a hole in its time never passes.
//!
//! The rule is one for every app: a step that is longer than three usual steps is a hole. The usual step is the middle one
//! of all the steps of the whole recording, and not their mean, which a long hole makes longer. A recorder with two rates has
//! a second usual step where it runs faster, so in a recording of some length a step is also a hole when it is longer than
//! three of the steps on both sides of it.

use chrono::{Datelike, NaiveDate};

/// A step longer than this many usual steps is a hole.
pub const STEPS: f64 = 3.;

/// Fewer points than this can be a profile that a person wrote down: its corners, with straight lines between them.
pub const FEW: usize = 16;

/// How far a step may be from another one and still be the same: a clock jitters, and a file cuts the digits of its times.
const SAME: f64 = 0.1;

/// The steps on each side of one that are looked at, and how close to their middle one three in four of them have to be.
const BESIDE: usize = 5;
const CALM: f64 = 0.25;

/// What the last digit of a written time may take a step over the edge.
const LAST_DIGIT: f64 = 1e-6;

/// A stretch of a recording without a sample.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hole {
    /// The last sample before it.
    pub from: f64,
    /// The first sample after it.
    pub to: f64,
    /// The usual step of the recording.
    pub usual: f64,
}

impl Hole {
    /// "There is no sample from 20.0 ms to 38.0 ms, where one comes every 50.0 us: what happened in between is not known"
    pub fn words(&self, unit: &str) -> String {
        format!("There is no sample from {} to {}, where one comes every {}: what happened in between is not known", crate::exact(self.from, unit), crate::exact(self.to, unit), crate::text(self.usual, unit))
    }
}

/// How a logger writes a date. Two of them can read the same column, and the one that makes it shorter is taken: a recording
/// that passes midnight goes on by a day and not by a month.
const DATES: [&str; 7] = ["%Y-%m-%d", "%Y/%m/%d", "%d.%m.%Y", "%m/%d/%Y", "%d/%m/%Y", "%m-%d-%Y", "%d-%m-%Y"];

/// The times of a recording as its file has them: numbers in any unit, a time of the day, or a date with one. Only how even
/// they run counts here, so times of the day and dates are in seconds and begin where they like. The error is the first
/// cell that is blank, is no time or goes back: a recording with such a cell cannot show its holes.
pub fn times(cells: &[&str]) -> Result<Vec<f64>, usize> {
    let forms = if cells.first().is_some_and(|c| c.trim().parse::<f64>().is_ok()) { &DATES[..1] } else { &DATES[..] };
    let length = |t: &[f64]| t.last().copied().unwrap_or(0.) - t.first().copied().unwrap_or(0.);
    let mut best: Result<Vec<f64>, usize> = Err(0);
    for form in forms {
        let got = in_form(cells, form);
        let better = match (&got, &best) {
            (Ok(a), Ok(b)) => length(a) < length(b),
            (Ok(_), Err(_)) => true,
            (Err(a), Err(b)) => a > b,
            (Err(_), Ok(_)) => false,
        };
        if better {
            best = got;
        }
    }
    if cells.is_empty() { Ok(vec![]) } else { best }
}

fn in_form(cells: &[&str], form: &str) -> Result<Vec<f64>, usize> {
    let mut out: Vec<f64> = vec![];
    let (mut days, mut start): (f64, Option<i32>) = (0., None);
    for (i, cell) in cells.iter().enumerate() {
        let cell = cell.trim();
        let t: f64 = match cell.parse::<f64>() {
            Ok(v) => v,
            Err(_) => {
                let (date, clock) = match cell.split_once([' ', 'T']) {
                    Some((date, clock)) if date.contains(['-', '/', '.']) => (Some(date), clock),
                    _ => (None, cell),
                };
                let of_day = of_day(clock).ok_or(i)?;
                if let Some(date) = date {
                    let day = NaiveDate::parse_from_str(date, form).map_err(|_| i)?.num_days_from_ce();
                    days = 86_400. * f64::from(day - *start.get_or_insert(day));
                } else if out.last().is_some_and(|l| of_day + days < *l) {
                    // A clock that passes midnight goes on.
                    days += 86_400.;
                }
                of_day + days
            }
        };
        if !t.is_finite() || out.last().is_some_and(|l| t < *l) {
            return Err(i);
        }
        out.push(t);
    }
    Ok(out)
}

/// `14:05`, `14:05:30.250`, `2:05:30 PM`, `14:05:30Z` or `14:05:30+02:00` in seconds.
fn of_day(clock: &str) -> Option<f64> {
    let clock = clock.trim().to_lowercase();
    let (clock, noon) = if let Some(c) = clock.strip_suffix("pm") { (c, Some(12.)) } else if let Some(c) = clock.strip_suffix("am") { (c, Some(0.)) } else { (clock.as_str(), None) };
    let clock = clock.trim_end_matches('z').split(['+', '-']).next().unwrap_or("").trim().replace(',', ".");
    let parts: Vec<f64> = clock.split(':').map(|p| p.parse::<f64>().ok().filter(|v| v.is_finite() && *v >= 0.)).collect::<Option<Vec<f64>>>()?;
    let (h, m, s): (f64, f64, f64) = match parts[..] {
        [h, m] => (h, m, 0.),
        [h, m, s] => (h, m, s),
        _ => return None,
    };
    let h: f64 = noon.map_or(h, |n: f64| h % 12. + n);
    (m < 60. && s <= 60.).then_some(h * 3600. + m * 60. + s)
}

/// The middle one of the steps from one sample to the next. A clock that is coarser than the samples writes one time several
/// times, and such a step of nothing is not counted. None for fewer than two samples, or a time that stands still.
pub fn usual_step(time: &[f64]) -> Option<f64> {
    let mut d: Vec<f64> = time.windows(2).map(|w| w[1] - w[0]).filter(|d: &f64| d.is_finite() && *d > 0.).collect();
    if d.is_empty() {
        return None;
    }
    let middle = d.len() / 2;
    let (_, m, _) = d.select_nth_unstable_by(middle, f64::total_cmp);
    Some(*m)
}

/// The longest step that is no hole. Without a usual step nothing is one.
pub fn longest_step(time: &[f64]) -> f64 {
    usual_step(time).map_or(f64::INFINITY, |usual| STEPS * usual * (1. + LAST_DIGIT))
}

fn is_hole(step: f64, usual: f64) -> bool {
    step > STEPS * usual * (1. + LAST_DIGIT)
}

/// How many steps are the usual one, and how many there are.
fn alike(time: &[f64], usual: f64) -> (usize, usize) {
    time.windows(2).map(|w| w[1] - w[0]).filter(|d: &f64| *d > 0.).fold((0, 0), |(same, all), d| (same + usize::from((d / usual - 1.).abs() < SAME), all + 1))
}

/// Whether at least three in four steps are the usual one, to a tenth of it: samples by a clock, and no list of the moments
/// at which something changed.
pub fn even(time: &[f64]) -> bool {
    let Some(usual) = usual_step(time) else { return false };
    let (same, all) = alike(time, usual);
    4 * same >= 3 * all
}

/// Whether these are the corners of a profile that a person wrote down, `0 s, 2 s, 2.5 s, 3 s, 10 s`, and no recording: few
/// points, and fewer than half of the steps are the usual one. A long step in it is meant so. For the checks that take both; a
/// check that only takes recordings does not ask.
pub fn by_hand(time: &[f64]) -> bool {
    let Some(usual) = usual_step(time).filter(|_| time.len() < FEW) else { return false };
    let (same, all) = alike(time, usual);
    2 * same < all
}

/// The usual step on both sides of step `i`, when that step is a hole against it: the longer one of the two sides, so that the
/// place where a recorder changes its rate is none. None where the steps beside it are uneven themselves.
fn beside(x: &[f64], i: usize) -> Option<f64> {
    let n = x.len() - 1;
    let step = |k: usize| x[k + 1] - x[k];
    let long: f64 = step(i);
    // Nearly every step ends here.
    if !(i.saturating_sub(2)..(i + 3).min(n)).any(|k| 2. * step(k) < long) {
        return None;
    }
    let mut most: Option<f64> = None;
    for side in [i.saturating_sub(BESIDE)..i, i + 1..(i + 1 + BESIDE).min(n)] {
        let mut d: Vec<f64> = side.map(step).collect();
        // The recording begins or ends here: the other side says it alone.
        if d.len() < 3 {
            continue;
        }
        d.sort_by(f64::total_cmp);
        let m: f64 = d[d.len() / 2];
        let calm = d.iter().filter(|s| (**s / m - 1.).abs() < CALM).count();
        if m <= 0. || 4 * calm < 3 * d.len() {
            return None;
        }
        most = Some(most.map_or(m, |x| x.max(m)));
    }
    most.filter(|m| is_hole(long, *m))
}

/// The step `i` of a recording as a hole, if it is one.
fn at(time: &[f64], i: usize, usual: f64) -> Option<Hole> {
    let usual = if is_hole(time[i + 1] - time[i], usual) {
        usual
    } else if time.len() >= FEW {
        beside(time, i)?
    } else {
        return None;
    };
    Some(Hole { from: time[i], to: time[i + 1], usual })
}

/// Every hole of a recording, in the order of time.
pub fn holes(time: &[f64]) -> Vec<Hole> {
    let Some(usual) = usual_step(time) else { return vec![] };
    (0..time.len() - 1).filter_map(|i| at(time, i, usual)).collect()
}

/// The first hole of a recording.
pub fn first(time: &[f64]) -> Option<Hole> {
    let usual = usual_step(time)?;
    (0..time.len() - 1).find_map(|i| at(time, i, usual))
}

/// The first hole that takes something away from the time `from` to `to`. Give the time of the whole recording: a hole may
/// begin before the span or end after it, and the samples inside alone would not show it. A span that only meets the edge of
/// a hole, to a thousandth of a step, loses nothing.
pub fn in_span(time: &[f64], from: f64, to: f64) -> Option<Hole> {
    let usual = usual_step(time)?;
    (0..time.len() - 1).filter_map(|i| at(time, i, usual)).find(|h| h.from + 1e-3 * h.usual < to && h.to - 1e-3 * h.usual > from)
}

/// The first hole of a sweep over something else than time (a wavelength, an angle, a place) that lies between `from` and
/// `to`, in whatever order the points stand. Such tables are uneven by nature: a person measures finer where it matters, and an
/// instrument sweeps in parts, each with its own step. So a long step is no hole where it belongs to a part of its own, three
/// steps or more of one length in a row. Where most of the sweep is even a hole is a step longer than three usual ones, and
/// in any sweep of some length one longer than three of the steps on both sides of it.
pub fn in_sweep(x: &[f64], from: f64, to: f64) -> Option<Hole> {
    let x = rising(x);
    sweep(&x, from, to).map(|(i, usual)| Hole { from: x[i], to: x[i + 1], usual })
}

/// The same for a sweep over a frequency, which goes in even steps or in even parts of a decade.
pub fn in_frequency(f: &[f64], from: f64, to: f64) -> Option<Hole> {
    let f = rising(f);
    let plain = sweep(&f, from, to).map(|(i, usual)| Hole { from: f[i], to: f[i + 1], usual });
    if plain.is_some() || f.first().is_none_or(|x| *x <= 0.) {
        return plain;
    }
    let logs: Vec<f64> = f.iter().map(|x| x.ln()).collect();
    let edge = |x: f64| if x > 0. { x.ln() } else { f64::NEG_INFINITY };
    // A step of `usual` in the logarithm is this much from the point before the hole.
    sweep(&logs, edge(from), edge(to)).map(|(i, usual)| Hole { from: f[i], to: f[i + 1], usual: f[i] * usual.exp_m1() })
}

/// The points in rising order, each once.
fn rising(x: &[f64]) -> Vec<f64> {
    let mut x: Vec<f64> = x.iter().copied().filter(|v| v.is_finite()).collect();
    x.sort_by(f64::total_cmp);
    x.dedup();
    x
}

/// The step of a sweep that is a hole between `from` and `to`, and the usual step there.
fn sweep(x: &[f64], from: f64, to: f64) -> Option<(usize, f64)> {
    let usual = usual_step(x)?;
    let even = even(x);
    let steps: Vec<f64> = x.windows(2).map(|w| w[1] - w[0]).collect();
    let part = |i: usize| {
        let same = |s: &&f64| (**s / steps[i] - 1.).abs() < SAME;
        steps[i..].iter().take_while(same).count() + steps[..i].iter().rev().take_while(same).count() >= 3
    };
    (0..steps.len()).find_map(|i| {
        let usual = if even && is_hole(steps[i], usual) {
            usual
        } else if x.len() >= FEW {
            beside(x, i)?
        } else {
            return None;
        };
        (!part(i) && x[i] + 1e-3 * usual < to && x[i + 1] - 1e-3 * usual > from).then_some((i, usual))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sweep_in_parts_has_no_hole_and_one_that_lost_points_has() {
        // 1 to 50 in steps of 1, then 50 to 80 in steps of 5: two parts.
        let parts: Vec<f64> = (1..=50).map(f64::from).chain((11..=16).map(|i| f64::from(i) * 5.)).collect();
        assert_eq!(in_sweep(&parts, 0., 100.), None);
        // The same first part without 21 to 29.
        let lost: Vec<f64> = (1..=50).filter(|i| !(21..30).contains(i)).map(f64::from).collect();
        assert_eq!(in_sweep(&lost, 0., 100.).map(|h| (h.from, h.to)), Some((20., 30.)));
        // One point alone in the middle of a hole does not fill it.
        let alone: Vec<f64> = (1..=50).filter(|i| !(21..30).contains(i) || *i == 25).map(f64::from).collect();
        assert_eq!(in_sweep(&alone, 0., 100.).map(|h| (h.from, h.to)), Some((20., 25.)));
        // The hole is outside of what is asked for.
        assert_eq!(in_sweep(&lost, 30., 50.), None);
        // Points as a person chose them.
        assert_eq!(in_sweep(&[1., 2., 5., 10., 20., 50.], 0., 100.), None);
        assert_eq!(in_sweep(&[], 0., 1.), None);
    }

    #[test]
    fn a_sweep_that_is_not_even_shows_the_points_it_lost() {
        // A grating: the step falls from 0.5 to 0.3 over the sweep, so no step is the usual one.
        let grating: Vec<f64> = (0..200).map(|i| f64::from(i) * 0.5 - f64::from(i * i) * 0.0005).collect();
        assert_eq!(in_sweep(&grating, 0., 100.), None);
        let lost: Vec<f64> = grating.iter().enumerate().filter(|(i, _)| !(100..110).contains(i)).map(|(_, x)| *x).collect();
        assert_eq!(in_sweep(&lost, 0., 100.).map(|h| (h.from, h.to)), Some((grating[99], grating[110])));
        // In falling order it is the same sweep.
        let back: Vec<f64> = lost.iter().rev().copied().collect();
        assert_eq!(in_sweep(&back, 0., 100.), in_sweep(&lost, 0., 100.));
        // Most of the sweep is coarse, and points are lost in the fine part.
        let fine: Vec<f64> = (0..60).map(f64::from).chain((0..40).filter(|i| !(20..27).contains(i)).map(|i| 60. + f64::from(i) / 10.)).collect();
        assert_eq!(in_sweep(&fine, 0., 100.).map(|h| (h.from, h.to)), Some((60. + 1.9, 60. + 2.7)));
        // 1, 2, 5, 10 and so on over six decades has none.
        let hand: Vec<f64> = (0..6).flat_map(|d| [1., 2., 5.].map(|k: f64| k * 10_f64.powi(d))).collect();
        assert_eq!((in_sweep(&hand, 0., 1e9), in_frequency(&hand, 0., 1e9)), (None, None));
    }

    #[test]
    fn a_sweep_in_parts_of_a_decade_shows_the_points_it_lost() {
        let all = |lost: bool| -> Vec<f64> { (0..=80).filter(|i| !lost || !(40..46).contains(i)).map(|i| 10_f64.powf(2. + f64::from(i) / 20.)).collect() };
        assert_eq!(in_frequency(&all(false), 0., f64::INFINITY), None);
        let h = in_frequency(&all(true), 0., f64::INFINITY).expect("a hole");
        assert!(h.from < 1e4 && h.to > 1.9e4, "{h:?}");
        // The band ends before it.
        assert_eq!(in_frequency(&all(true), 100., 5e3), None);
        // Even steps from the first one on are no hole in the logarithm.
        let even: Vec<f64> = (1..=1000).map(f64::from).collect();
        assert_eq!(in_frequency(&even, 0., 1e9), None);
        assert_eq!(in_frequency(&[], 0., 1.), None);
    }

    #[test]
    fn a_coarse_clock_and_a_clock_that_jitters_show_their_holes() {
        // Three samples in each second of the clock, and nothing from 20 to 60 s.
        let coarse: Vec<f64> = (0..300).map(|i| f64::from(i / 3)).filter(|t| *t <= 20. || *t >= 60.).collect();
        assert_eq!(first(&coarse).map(|h| (h.from, h.to)), Some((20., 60.)));
        // Ten in each: the steps beside one are all nothing, and a step of a second is no hole.
        let ten: Vec<f64> = (0..300).map(|i| f64::from(i / 10)).collect();
        assert!(holes(&ten).is_empty(), "{:?}", holes(&ten));
        // 24 MHz in whole nanoseconds: steps of 41 and 42.
        let cut: Vec<f64> = (0..400).filter(|i| !(100..120).contains(i)).map(|i| (f64::from(i) * 1e3 / 24.).floor()).collect();
        assert!(even(&cut) && holes(&cut).len() == 1);
        // Twelve samples by hand and clock, each a little off, with two holes.
        assert!(!by_hand(&[0., 1.02, 1.99, 3.01, 4., 5.03, 20., 21.01, 22., 40., 41.02, 42.]));
    }

    #[test]
    fn times_are_read_as_loggers_write_them() {
        assert_eq!(times(&["0", "0.5", "0.5", "1e3"]), Ok(vec![0., 0.5, 0.5, 1000.]));
        assert_eq!(times(&["23:59:59.5", "00:00:00", "0:01"]), Ok(vec![86_399.5, 86_400., 86_460.]));
        assert_eq!(times(&["11:59:59 AM", "12:00:00 PM", "1:00:00 pm"]), Ok(vec![43_199., 43_200., 46_800.]));
        // The day counts, and 11/12 to 12/12 is one day and not a month.
        assert_eq!(times(&["2026-12-24 12:00:00", "2026-12-26T12:00:01-05:00"]), Ok(vec![43_200., 216_001.]));
        assert_eq!(times(&["11/12/2026 23:59", "12/12/2026 0:00"]), Ok(vec![86_340., 86_400.]));
        assert_eq!(times(&["24.12.2026 23:59", "25.12.2026 0:00"]), Ok(vec![86_340., 86_400.]));
        // The first cell that is none.
        for bad in ["", "-", "nan", "0.5", "12:61", "later"] {
            assert_eq!(times(&["0", "1", bad, "3"]), Err(2), "{bad}");
        }
        assert_eq!(times(&["2026-12-24 12:00:00", "2026-12-23 12:00:00"]), Err(1));
        assert_eq!(times(&[]), Ok(vec![]));
    }

    #[test]
    fn a_hole_in_the_fast_part_of_a_recorder_with_two_rates_is_seen() {
        // 100 samples a second apart, then 60 every 10 ms without those from 100.20 to 100.40.
        let two = |lost: bool| -> Vec<f64> { (0..100).map(f64::from).chain((0..60).filter(|i| !lost || !(21..40).contains(i)).map(|i| 100. + f64::from(i) / 100.)).collect() };
        assert!(holes(&two(false)).is_empty(), "{:?}", holes(&two(false)));
        let h = first(&two(true)).expect("a hole");
        assert!((h.from - 100.2).abs() < 1e-9 && (h.to - 100.4).abs() < 1e-9 && (h.usual - 0.01).abs() < 1e-9, "{h:?}");
        assert!(in_span(&two(true), 0., 100.1).is_none() && in_span(&two(true), 100.3, 100.5).is_some());
    }

    /// One sample every millisecond from 0 to 100 ms, without those between 20 and 38 ms.
    fn holed() -> Vec<f64> {
        (0..=100).filter(|i| !(21..38).contains(i)).map(|i| f64::from(i) * 1e-3).collect()
    }

    #[test]
    fn a_step_longer_than_three_usual_steps_is_a_hole() {
        let all = holes(&holed());
        assert_eq!(all.len(), 1, "{all:?}");
        let h = all[0];
        assert!((h.from - 0.02).abs() < 1e-12 && (h.to - 0.038).abs() < 1e-12 && (h.usual - 1e-3).abs() < 1e-9, "{h:?}");
        assert_eq!(first(&holed()), Some(h));
        // Two samples lost make a step of three: still a step.
        let two: Vec<f64> = (0..50).filter(|i| *i != 20 && *i != 21).map(f64::from).collect();
        assert!(holes(&two).is_empty() && first(&two).is_none());
        // Three lost make a hole.
        let three: Vec<f64> = (0..50).filter(|i| !(20..=22).contains(i)).map(f64::from).collect();
        assert_eq!(holes(&three).len(), 1);
    }

    #[test]
    fn the_last_digit_of_a_written_time_makes_no_hole() {
        // Steps of 0.1 as a file writes them, with one of 0.3 that is a hair longer in binary.
        let t: Vec<f64> = (0..200).filter(|i| *i != 70 && *i != 71).map(|i| f64::from(i) / 10.).collect();
        assert!(holes(&t).is_empty(), "{:?}", holes(&t));
    }

    #[test]
    fn a_long_hole_does_not_hide_itself_in_the_usual_step() {
        // The mean step would be a hundred times the usual one.
        let t: Vec<f64> = (0..50).map(f64::from).chain((0..50).map(|i| 10_000. + f64::from(i))).collect();
        assert_eq!(usual_step(&t), Some(1.));
        assert_eq!(holes(&t).len(), 1);
    }

    #[test]
    fn a_span_has_the_holes_that_begin_before_it_or_end_behind_it() {
        let t = holed();
        assert!(in_span(&t, 0., 0.02).is_none(), "it ends where the hole begins");
        assert!(in_span(&t, 0.038, 0.1).is_none(), "it begins where the hole ends");
        assert!(in_span(&t, 0.01, 0.05).is_some());
        assert!(in_span(&t, 0.03, 0.05).is_some(), "it begins in the hole");
        assert!(in_span(&t, 0.01, 0.03).is_some(), "it ends in the hole");
        assert!(in_span(&t, 0.025, 0.03).is_some(), "it lies in the hole");
        assert!(in_span(&t, 0.05, 0.1).is_none());
    }

    #[test]
    fn a_profile_of_a_few_corners_is_no_recording() {
        assert!(by_hand(&[0., 2., 2.5, 3., 10.]));
        // Even steps with one hole are a recording, however short.
        assert!(!by_hand(&[0., 1., 2., 3., 4., 20., 21.]));
        assert!(!by_hand(&holed()));
        // Many points are a recording, however uneven.
        let uneven: Vec<f64> = (0..40).map(|i| f64::from(i * i)).collect();
        assert!(!by_hand(&uneven));
        assert!(!by_hand(&[]) && !by_hand(&[1.]));
    }

    #[test]
    fn nothing_is_said_of_fewer_than_two_samples() {
        assert!(usual_step(&[]).is_none() && usual_step(&[1.]).is_none() && usual_step(&[1., 1.]).is_none());
        assert!(holes(&[]).is_empty() && first(&[1.]).is_none() && in_span(&[1., 2.], 0., 5.).is_none());
    }

    #[test]
    fn the_words_name_both_ends_and_the_usual_step() {
        assert_eq!(first(&holed()).unwrap().words("s"), "There is no sample from 20.0 ms to 38.0 ms, where one comes every 1.00 ms: what happened in between is not known");
    }
}
