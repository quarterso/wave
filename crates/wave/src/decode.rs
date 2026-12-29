//! What was said on a bus, read out of its wires: UART, I2C, SPI and CAN.

use crate::{HIGH, LOW, Track};

/// One piece of what was said.
#[derive(Debug, Clone, PartialEq)]
pub struct Word {
    pub from: u64,
    pub to: u64,
    pub kind: Kind,
    pub value: u32,
    /// What is wrong with it.
    pub wrong: Option<&'static str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Start,
    Stop,
    /// The lowest bit of the value is the direction: 1 reads.
    Address,
    Data,
    /// An answer: 1 is yes.
    Answer,
    Id,
    Check,
}

impl Word {
    fn new(from: u64, to: u64, kind: Kind, value: u32) -> Word {
        Word { from, to, kind, value, wrong: None }
    }

    /// As it stands over the wires.
    pub fn text(&self) -> String {
        match self.kind {
            Kind::Start => "start".into(),
            Kind::Stop => "stop".into(),
            Kind::Address => format!("{} {:02x}", if self.value & 1 == 1 { "read" } else { "write" }, self.value >> 1),
            Kind::Data => format!("{:02x}", self.value),
            Kind::Answer => if self.value == 1 { "ok".into() } else { "no answer".into() },
            Kind::Id => format!("id {:x}", self.value),
            Kind::Check => format!("check {:04x}", self.value),
        }
    }
}

fn level(t: &Track, at: u64) -> Option<bool> {
    match t.bit(t.at(at)?, 0) { LOW => Some(false), HIGH => Some(true), _ => None }
}

/// How fast a line talks, from its shortest pulses, as steps for each bit. The usual rates are taken when one is near.
pub fn bit_length(t: &Track, step: f64) -> Option<f64> {
    let mut gaps: Vec<u64> = t.times.windows(2).map(|w| w[1] - w[0]).filter(|g| *g > 0).collect();
    if gaps.len() < 3 {
        return None;
    }
    gaps.sort_unstable();
    // The shortest can be a glitch: one that comes more than once, or is a fair part of a longer one, is not.
    let short = gaps.iter().copied().find(|g| gaps.iter().filter(|x| u128::from(x.abs_diff(*g)) * 10 <= u128::from(*g)).count() >= 2).unwrap_or(gaps[0]) as f64;
    // Every pulse is a whole number of bits, and the long ones say it more exactly.
    let (mut sum, mut bits) = (0., 0.);
    for g in &gaps {
        let n = (*g as f64 / short).round();
        if n <= 10. && (*g as f64 / short - n).abs() < 0.25 {
            sum += *g as f64;
            bits += n;
        }
    }
    let length = sum / bits;
    let rate = 1. / (length * step);
    let usual = [300., 1200., 2400., 4800., 9600., 14400., 19200., 28800., 31250., 38400., 57600., 74880., 100_000., 115_200., 125_000., 230_400., 250_000., 400_000., 420_000., 460_800., 500_000., 921_600., 1e6, 1.5e6, 2e6, 3e6];
    let near = usual.into_iter().min_by(|a: &f64, b: &f64| (a / rate - 1.).abs().total_cmp(&(b / rate - 1.).abs()))?;
    Some(if (near / rate - 1.).abs() < 0.03 { 1. / (near * step) } else { length })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Parity {
    None,
    Even,
    Odd,
}

/// Bytes on a serial line: a start, the bits with the lowest first, parity if there is one, a stop. `upside_down` for
/// lines that rest low, like those of a radio with SBUS. `end` is the last step of the capture: after it nothing is known.
pub fn uart(t: &Track, bit: f64, bits: u32, parity: Parity, upside_down: bool, end: u64) -> Vec<Word> {
    let mut out = vec![];
    let read = |at: u64| level(t, at).map(|v| v != upside_down);
    let mut i = 0;
    while i < t.len() {
        let from = t.times[i];
        // A start is a fall from rest.
        let rests = i > 0 && read(t.times[i - 1]) == Some(true);
        // Only the way from the start is a fraction: the start itself stays whole, however late it is.
        let at = |n: f64| from.saturating_add((bit * (n + 0.5)) as u64);
        if !rests || read(at(0.)) != Some(false) {
            i += 1;
            continue;
        }
        // The stop bit has to be in the capture: its middle, or its beginning with the line at rest where it ends. A
        // table of changes ends with the rise into the stop bit.
        let stop = f64::from(bits) + if parity == Parity::None { 1. } else { 2. };
        if at(stop) > end && (at(stop - 0.75) > end || read(end) != Some(true)) {
            // Only the bits that were captured are in the value.
            let value = (0..bits).filter(|b| at(f64::from(*b) + 1.) <= end).fold(0, |v, b| v | u32::from(read(at(f64::from(b) + 1.)) == Some(true)) << b);
            out.push(Word { wrong: Some("the capture ends before the byte does"), ..Word::new(from, end.max(from), Kind::Data, value) });
            break;
        }
        let mut value = 0;
        let mut known = true;
        for b in 0..bits {
            match read(at(f64::from(b) + 1.)) { Some(v) => value |= u32::from(v) << b, None => known = false }
        }
        let mut n = f64::from(bits) + 1.;
        let mut w = Word::new(from, 0, Kind::Data, value);
        if parity != Parity::None {
            let odd = value.count_ones() % 2 == 1;
            if read(at(n)) != Some(odd != (parity == Parity::Odd)) {
                w.wrong = Some("the parity is wrong");
            }
            n += 1.;
        }
        if read(at(n)) != Some(true) {
            w.wrong = Some("no stop: is the speed right?");
        }
        if !known {
            w.wrong = Some("the line was not known");
        }
        w.to = at(n).min(end);
        out.push(w);
        let after = out[out.len() - 1].to;
        i = t.times.partition_point(|x| *x <= after).max(i + 1);
    }
    out
}

/// I2C: the data line may only change while the clock is low, so a change while it is high is a start or a stop.
pub fn i2c(scl: &Track, sda: &Track) -> Vec<Word> {
    let mut out: Vec<Word> = vec![];
    let mut all: Vec<(u64, bool)> = scl.times.iter().map(|t| (*t, true)).chain(sda.times.iter().map(|t| (*t, false))).collect();
    all.sort_unstable_by_key(|x| (x.0, !x.1));
    // (bits, value, when the first came), and whether the next byte is an address.
    let (mut n, mut value, mut from, mut first, mut open) = (0, 0u32, 0, false, false);
    let before = |t: &Track, at: u64| at.checked_sub(1).and_then(|a| level(t, a));
    for (at, clock) in all {
        if clock {
            if level(scl, at) != Some(true) || before(scl, at) != Some(false) || !open {
                continue;
            }
            // What stands right before the clock rises is what is read: some devices change it on the same step.
            let Some(d) = before(sda, at) else { continue };
            if n == 8 {
                out.push(Word::new(from, at, if first { Kind::Address } else { Kind::Data }, value));
                out.push(Word::new(at, scl.edge(at, true, Some(LOW)).unwrap_or(at + 1), Kind::Answer, u32::from(!d)));
                (n, value, first) = (0, 0, false);
                continue;
            }
            if n == 0 {
                from = at;
            }
            value = value << 1 | u32::from(d);
            n += 1;
        } else if level(scl, at) == Some(true) && before(scl, at) == Some(true) {
            match (before(sda, at), level(sda, at)) {
                (Some(true), Some(false)) => {
                    out.push(Word::new(at, at, Kind::Start, 0));
                    (n, value, first, open) = (0, 0, true, true);
                }
                (Some(false), Some(true)) if open => {
                    let mut w = Word::new(at, at, Kind::Stop, 0);
                    // The bit that the stop itself clocks in does not count.
                    if n > 1 {
                        w.wrong = Some("it stopped in the middle of a byte");
                    }
                    out.push(w);
                    (n, value, open) = (0, 0, false);
                }
                _ => {}
            }
        }
    }
    out
}

/// The mode of an SPI line, from the lines themselves. The rest of the clock gives its first part. Data is put on the
/// line at one edge and read at the other, so the edge after which it changes is the one at which it is not read.
/// Modes 0 and 3, the common ones, when too little was said to tell.
pub fn spi_mode(clock: &Track, data: &Track, select: Option<&Track>) -> u8 {
    let chosen = |t: u64| select.is_none_or(|s| level(s, t) == Some(false));
    // While the line rests: before the first edge for which the part was chosen.
    let first = (1..clock.times.len()).find(|i| chosen(clock.times[*i]));
    let rest = first.map_or(clock.bit(0, 0), |i| clock.bit(i - 1, 0)) == HIGH;
    let (mut after_rise, mut after_fall) = (0u32, 0u32);
    for t in data.times.iter().skip(1).filter(|t| chosen(**t)) {
        // The first bit may stand there before any clock: it says nothing.
        let Some(k) = clock.at(*t).filter(|k| first.is_some_and(|f| *k >= f)) else { continue };
        match clock.bit(k, 0) {
            HIGH => after_rise += 1,
            0 => after_fall += 1,
            _ => {}
        }
    }
    match (rest, after_rise.cmp(&after_fall)) {
        (false, std::cmp::Ordering::Greater) => 1,
        (false, _) => 0,
        (true, std::cmp::Ordering::Greater) => 2,
        (true, _) => 3,
    }
}

/// SPI, as pairs of what went out and what came in. The mode is the usual one: clock rest level times two, plus phase.
pub fn spi(clock: &Track, out_line: &Track, in_line: Option<&Track>, select: Option<&Track>, mode: u8, low_first: bool) -> Vec<(Word, u32)> {
    let rise = mode == 0 || mode == 3;
    let mut all = vec![];
    let (mut n, mut a, mut b, mut from) = (0, 0u32, 0u32, 0);
    let mut last_select = None;
    for (i, at) in clock.times.iter().enumerate().skip(1) {
        let now = clock.bit(i, 0);
        if now > 1 || clock.bit(i - 1, 0) > 1 || (now == HIGH) != rise {
            continue;
        }
        if let Some(s) = select {
            let began = s.at(*at).map(|k| s.times[k]);
            if level(s, *at) != Some(false) {
                n = 0;
                continue;
            }
            // A new select begins a new byte, whatever was left of the one before.
            if began != last_select {
                (n, last_select) = (0, began);
            }
        }
        if n == 0 {
            (a, b, from) = (0, 0, *at);
        }
        let read = |t: &Track| at.checked_sub(1).and_then(|x| level(t, x)).map_or(0, u32::from);
        let (x, y) = (read(out_line), in_line.map_or(0, read));
        if low_first { (a, b) = (a | x << n, b | y << n) } else { (a, b) = (a << 1 | x, b << 1 | y) }
        n += 1;
        if n == 8 {
            all.push((Word::new(from, *at, Kind::Data, a), b));
            n = 0;
        }
    }
    all
}

/// The check that ends a CAN frame, over its bits without the stuffed ones.
fn crc15(bits: &[bool]) -> u32 {
    bits.iter().fold(0, |c, b| {
        let turn = *b != (c >> 14 & 1 == 1);
        let c = c << 1 & 0x7fff;
        if turn { c ^ 0x4599 } else { c }
    })
}

/// CAN 2.0 frames, from the line that the controller sees (low is the strong level). DroneCAN and most cars speak it.
pub fn can(t: &Track, bit: f64) -> Vec<Word> {
    let mut out = vec![];
    let mut i = 0;
    'frames: while i < t.len() {
        let start = t.times[i];
        // A frame begins with a fall after the line rested: at least seven bits, or the beginning of the capture.
        let rested = i == 0 || (level(t, t.times[i - 1]) == Some(true) && (start - t.times[i - 1]) as f64 >= bit * 6.5);
        if level(t, start) != Some(false) || !rested {
            i += 1;
            continue;
        }
        let (mut raw, mut clean, mut place) = (vec![], vec![], vec![]);
        // The clock of the reader is set again at each fall, as a controller does.
        let (mut base, mut k) = (start as f64, 0.5);
        let mut next = || {
            let at = base + bit * k;
            if let Some(f) = t.edge((at - bit).max(0.) as u64, true, Some(LOW)).filter(|f| (*f as f64) <= at && *f > base as u64) {
                (base, k) = (f as f64, 0.5);
            }
            let at = base + bit * k;
            k += 1.;
            level(t, at as u64).map(|v| (v, at as u64))
        };
        let mut want = usize::MAX;
        let (mut extended, mut remote, mut length) = (false, false, 0usize);
        let mut wrong = None;
        while clean.len() < want {
            let Some((v, at)) = next() else { break 'frames };
            let same = raw.iter().rev().take_while(|x| **x == clean_last(&raw)).count();
            let stuffed = raw.len() >= 5 && same >= 5;
            if stuffed && clean_last(&raw) == v {
                wrong = Some("six bits alike: an error, or the speed is wrong");
                break;
            }
            raw.push(v);
            if stuffed {
                // It counts as the first of the next five.
                continue;
            }
            clean.push(v);
            place.push(at);
            let bits = |a: usize, n: usize| clean[a..a + n].iter().fold(0u32, |x, b| x << 1 | u32::from(*b));
            match clean.len() {
                14 => {
                    extended = clean[13];
                    remote = clean[12];
                }
                19 if !extended => {
                    length = if remote { 0 } else { bits(15, 4).min(8) as usize };
                    want = 19 + 8 * length + 15;
                }
                39 if extended => {
                    remote = clean[32];
                    length = if remote { 0 } else { bits(35, 4).min(8) as usize };
                    want = 39 + 8 * length + 15;
                }
                _ => {}
            }
        }
        let bits = |a: usize, n: usize| clean[a..a + n].iter().fold(0u32, |x, b| x << 1 | u32::from(*b));
        if wrong.is_some() || clean.len() < want {
            let end = place.last().copied().unwrap_or(start + 1);
            out.push(Word { wrong: wrong.or(Some("it ends too early")), ..Word::new(start, end, Kind::Id, 0) });
            i = t.times.partition_point(|x| *x <= end).max(i + 1);
            continue;
        }
        let head = if extended { 39 } else { 19 };
        let id = if extended { bits(1, 11) << 18 | bits(14, 18) } else { bits(1, 11) };
        out.push(Word::new(start, place[head - 1], Kind::Id, id));
        for b in 0..length {
            out.push(Word::new(place[head + 8 * b], place[head + 8 * b + 7], Kind::Data, bits(head + 8 * b, 8)));
        }
        let sum = bits(want - 15, 15);
        let mut check = Word::new(place[want - 15], place[want - 1], Kind::Check, sum);
        if sum != crc15(&clean[..want - 15]) {
            check.wrong = Some("the check does not fit: a bit was lost");
        }
        out.push(check);
        // A last stuffed bit, then the end of the check, then the answer.
        let same = raw.iter().rev().take_while(|x| **x == clean_last(&raw)).count();
        if same >= 5 {
            let _ = next();
        }
        let _ = next();
        if let Some((v, at)) = next() {
            out.push(Word { wrong: v.then_some("nobody answered"), ..Word::new(at, at + bit as u64, Kind::Answer, u32::from(!v)) });
            i = t.times.partition_point(|x| *x <= at + bit as u64).max(i + 1);
        } else {
            break;
        }
    }
    out
}

fn clean_last(v: &[bool]) -> bool {
    v.last().copied().unwrap_or(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A line that rests high and then holds each level for a time.
    fn line(levels: &[(u64, bool)]) -> Track {
        let mut t = Track::new(1);
        levels.iter().for_each(|(at, v)| t.push_number(*at, u64::from(*v)));
        t
    }

    fn last(t: &Track) -> u64 {
        *t.times.last().unwrap()
    }

    fn serial(bytes: &[u8], bit: f64, parity: Parity) -> Track {
        let mut v = vec![(0, true)];
        let mut at = 5. * bit;
        for b in bytes {
            let mut bits = vec![false];
            bits.extend((0..8).map(|k| b >> k & 1 == 1));
            if parity != Parity::None {
                bits.push((b.count_ones() % 2 == 1) != (parity == Parity::Odd));
            }
            bits.push(true);
            for x in bits {
                v.push((at.round() as u64, x));
                at += bit;
            }
        }
        line(&v)
    }

    #[test]
    fn a_serial_line_is_read_and_its_speed_found() {
        // 115200 in steps of 10 ns.
        let t = serial(b"Hello, Quarter", 868.06, Parity::None);
        let bit = bit_length(&t, 1e-8).unwrap();
        assert!((bit - 868.06).abs() < 0.1, "{bit}");
        let w = uart(&t, bit, 8, Parity::None, false, last(&t));
        assert_eq!(w.iter().map(|w| w.value as u8 as char).collect::<String>(), "Hello, Quarter");
        assert!(w.iter().all(|w| w.wrong.is_none()));
        let t = serial(&[0x55, 0x01, 0xff], 100., Parity::Even);
        assert!(uart(&t, 100., 8, Parity::Even, false, last(&t)).iter().all(|w| w.wrong.is_none()));
        assert_eq!(uart(&t, 100., 8, Parity::Odd, false, last(&t))[0].wrong, Some("the parity is wrong"));
        let short = serial(b"abcdef", 100., Parity::None);
        assert!(uart(&short, 60., 8, Parity::None, false, last(&short)).iter().any(|w| w.wrong.is_some()), "a wrong speed is said");
    }

    #[test]
    fn i2c_is_read() {
        // Write 0x00 to the device 0x68, then read one byte, 0x71, and say no.
        let (mut c, mut d, mut t) = (vec![(0, true)], vec![(0, true)], 100u64);
        let start = |c: &mut Vec<_>, d: &mut Vec<_>, t: &mut u64| {
            d.push((*t, true));
            c.push((*t + 10, true));
            d.push((*t + 20, false));
            c.push((*t + 30, false));
            *t += 40;
        };
        let byte = |c: &mut Vec<_>, d: &mut Vec<_>, t: &mut u64, v: u8, no: bool| {
            for k in 0..9 {
                d.push((*t, if k < 8 { v >> (7 - k) & 1 == 1 } else { no }));
                c.push((*t + 10, true));
                c.push((*t + 20, false));
                *t += 30;
            }
        };
        start(&mut c, &mut d, &mut t);
        byte(&mut c, &mut d, &mut t, 0xd0, false);
        byte(&mut c, &mut d, &mut t, 0x00, false);
        start(&mut c, &mut d, &mut t);
        byte(&mut c, &mut d, &mut t, 0xd1, false);
        byte(&mut c, &mut d, &mut t, 0x71, true);
        d.push((t, false));
        c.push((t + 10, true));
        d.push((t + 20, true));
        let w = i2c(&line(&c), &line(&d));
        assert_eq!(w.iter().map(Word::text).collect::<Vec<_>>(), ["start", "write 68", "ok", "00", "ok", "start", "read 68", "ok", "71", "no answer", "stop"]);
        assert!(w.iter().all(|w| w.wrong.is_none()), "{w:?}");
    }

    #[test]
    fn spi_is_read_in_all_modes() {
        for mode in 0..4u8 {
            let (rest, late) = (mode >= 2, mode % 2 == 1);
            let (mut c, mut o, mut i, mut s, mut t) = (vec![(0, rest)], vec![(0, false)], vec![(0, false)], vec![(0, true)], 100u64);
            for (a, b) in [(0x9fu8, 0x00u8), (0x00, 0xef), (0xa5, 0x40)] {
                if a == 0x9f {
                    s.push((t - 10, false));
                }
                for k in 0..8 {
                    let (x, y) = (a >> (7 - k) & 1 == 1, b >> (7 - k) & 1 == 1);
                    let put = if late { t + 10 } else { t };
                    o.push((put, x));
                    i.push((put, y));
                    c.push((t + 10, !rest));
                    c.push((t + 20, rest));
                    t += 20;
                }
            }
            s.push((t + 10, true));
            assert_eq!(spi_mode(&line(&c), &line(&o), Some(&line(&s))), mode);
            let w = spi(&line(&c), &line(&o), Some(&line(&i)), Some(&line(&s)), mode, false);
            assert_eq!(w.iter().map(|w| (w.0.value, w.1)).collect::<Vec<_>>(), [(0x9f, 0), (0, 0xef), (0xa5, 0x40)], "mode {mode}");
        }
    }

    /// A frame as a controller writes it, with its stuffed bits.
    fn frame(id: u32, extended: bool, data: &[u8], answer: bool, bit: f64, spoil: Option<usize>) -> Track {
        let mut b = vec![false];
        let mut put = |v: u32, n: usize| b.extend((0..n).rev().map(|k| v >> k & 1 == 1));
        if extended {
            put(id >> 18, 11);
            put(0b11, 2);
            put(id & 0x3ffff, 18);
            put(0, 3);
        } else {
            put(id, 11);
            put(0, 3);
        }
        put(data.len() as u32, 4);
        data.iter().for_each(|d| put(u32::from(*d), 8));
        let sum = crc15(&b);
        b.extend((0..15).rev().map(|k| sum >> k & 1 == 1));
        if let Some(k) = spoil {
            b[k] = !b[k];
        }
        let mut raw: Vec<bool> = vec![];
        for v in b {
            raw.push(v);
            if raw.len() >= 5 && raw[raw.len() - 5..].iter().all(|x| *x == v) {
                raw.push(!v);
            }
        }
        raw.extend([true, !answer, true]);
        raw.extend([true; 10]);
        let mut v = vec![(0, true)];
        v.extend(raw.iter().enumerate().map(|(k, x)| (((20 + k) as f64 * bit).round() as u64, *x)));
        line(&v)
    }

    #[test]
    fn can_frames_are_read() {
        let w = can(&frame(0x123, false, &[0xde, 0xad, 0x00, 0x00, 0xff], true, 200., None), 200.);
        assert_eq!(w.iter().map(Word::text).take(6).collect::<Vec<_>>(), ["id 123", "de", "ad", "00", "00", "ff"]);
        assert!(w.iter().all(|w| w.wrong.is_none()), "{w:?}");
        assert_eq!(w.last().unwrap().text(), "ok");
        // Twenty-nine bits of address, as DroneCAN has, and a clock that is 1 % off.
        let w = can(&frame(0x1401_5501, true, &[1, 2, 3, 4, 5, 6, 7, 0xc0], true, 202., None), 200.);
        assert_eq!((w[0].value, w.len()), (0x1401_5501, 11));
        assert!(w.iter().all(|w| w.wrong.is_none()), "{w:?}");
        assert_eq!(can(&frame(0x7ff, false, &[], false, 200., None), 200.).last().unwrap().wrong, Some("nobody answered"));
        let bad = can(&frame(0x123, false, &[0x55, 0x5a], true, 200., Some(25)), 200.);
        assert!(bad.iter().any(|w| w.wrong == Some("the check does not fit: a bit was lost")), "{bad:?}");
        // The check of the specification's own polynomial: nothing gives nothing.
        assert_eq!((crc15(&[false; 20]), crc15(&[true])), (0, 0x4599));
    }
}
