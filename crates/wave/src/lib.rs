//! Digital waves. A value change dump (VCD) or a table of a logic analyser becomes tracks: for each signal the moments
//! at which it changes, and what it is from then on. Two bits for each wire, so a long run stays small, and any moment
//! is found by halving.

pub mod decode;

use std::collections::HashMap;
use std::io::{self, BufRead};

/// One wire at one moment.
pub const LOW: u8 = 0;
pub const HIGH: u8 = 1;
/// Not known: never set, or driven two ways.
pub const UNKNOWN: u8 = 2;
/// Nobody drives it.
pub const OPEN: u8 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Radix {
    Hex,
    Binary,
    Decimal,
    Signed,
    Text,
}

/// All changes of one signal.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Track {
    pub wide: u32,
    /// In steps of the file. Each is later than the one before.
    pub times: Vec<u64>,
    bits: Vec<u8>,
    /// Only for signals that are real numbers.
    reals: Vec<f64>,
}

/// What is drawn of a track between two pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Span {
    pub from: f32,
    pub to: f32,
    /// Which change holds here, or none when there are too many to tell apart.
    pub holds: Option<usize>,
}

fn code(b: u8) -> u8 {
    match b {
        // L and H are the weak levels of VHDL (IEEE 1164): a 0 and a 1 to whoever reads the wire.
        b'0' | b'L' => LOW,
        b'1' | b'H' => HIGH,
        b'z' | b'Z' => OPEN,
        _ => UNKNOWN,
    }
}

impl Track {
    pub fn new(wide: u32) -> Track {
        Track { wide: wide.max(1), ..Track::default() }
    }

    fn stride(&self) -> usize {
        (self.wide as usize).div_ceil(4)
    }

    pub fn is_real(&self) -> bool {
        !self.reals.is_empty()
    }

    pub fn len(&self) -> usize {
        self.times.len()
    }

    pub fn is_empty(&self) -> bool {
        self.times.is_empty()
    }

    /// Adds a value, written with the highest bit first. One that is shorter than the signal is filled up at the left,
    /// as the format says: with nothing, or with the x or z that stands there.
    pub fn push(&mut self, t: u64, text: &[u8]) {
        let (n, wide) = (self.stride(), self.wide as usize);
        let at = self.bits.len();
        self.bits.resize(at + n, 0);
        let fill = match text.first().map(|b| code(*b)) {
            Some(c @ (UNKNOWN | OPEN)) => c,
            _ => LOW,
        };
        for b in 0..wide {
            let c = if b < text.len() { code(text[text.len() - 1 - b]) } else { fill };
            self.bits[at + b / 4] |= c << (b % 4 * 2);
        }
        self.settle(t, n);
    }

    /// The same for a whole number.
    pub fn push_number(&mut self, t: u64, v: u64) {
        let n = self.stride();
        for k in 0..n {
            let four = if k < 16 { (v >> (4 * k)) as u8 & 15 } else { 0 };
            let keep = (self.wide as usize - 4 * k).min(4);
            self.bits.push((0..keep).fold(0, |a, b| a | (four >> b & 1) << (2 * b)));
        }
        self.settle(t, n);
    }

    /// The value that was just put at the end belongs to a moment: it takes the place of another of the same moment,
    /// and one that changes nothing is left out.
    fn settle(&mut self, t: u64, n: usize) {
        let mut end = self.bits.len() - n;
        if self.times.last() == Some(&t) {
            self.bits.drain(end - n..end);
            self.times.pop();
            end -= n;
        }
        if !self.times.is_empty() && self.bits[end - n..end] == self.bits[end..end + n] {
            self.bits.truncate(end);
        } else {
            self.times.push(t);
        }
    }

    pub fn push_real(&mut self, t: u64, v: f64) {
        if self.times.last() == Some(&t) {
            self.times.pop();
            self.reals.pop();
        }
        if self.reals.last().is_none_or(|l| l.to_bits() != v.to_bits()) {
            self.times.push(t);
            self.reals.push(v);
        }
    }

    /// Which change holds at a moment. None before the first.
    pub fn at(&self, t: u64) -> Option<usize> {
        self.times.partition_point(|x| *x <= t).checked_sub(1)
    }

    /// A wire of the value of a change.
    pub fn bit(&self, i: usize, b: u32) -> u8 {
        self.bits.get(i * self.stride() + b as usize / 4).map_or(UNKNOWN, |x| x >> (b % 4 * 2) & 3)
    }

    /// The value of a change as a number, when all of its wires are known.
    pub fn number(&self, i: usize) -> Option<f64> {
        if self.is_real() {
            return self.reals.get(i).copied();
        }
        (0..self.wide).rev().try_fold(0f64, |a, b| match self.bit(i, b) {
            c @ (LOW | HIGH) => Some(a * 2. + f64::from(c)),
            _ => None,
        })
    }

    /// The same without loss, up to 128 wires.
    pub fn whole(&self, i: usize) -> Option<u128> {
        if self.is_real() || self.wide > 128 || i >= self.len() {
            return None;
        }
        (0..self.wide).rev().try_fold(0u128, |a, b| match self.bit(i, b) {
            c @ (LOW | HIGH) => Some(a << 1 | u128::from(c)),
            _ => None,
        })
    }

    /// Whether a change gives the same value as the change of that number in another track. No text is made for it: two
    /// long runs are compared value by value.
    fn same(&self, i: usize, o: &Track) -> bool {
        if self.is_real() || o.is_real() {
            return self.reals.get(i).zip(o.reals.get(i)).is_some_and(|(a, b)| a.to_bits() == b.to_bits());
        }
        let n = self.stride();
        self.wide == o.wide && self.bits[i * n..(i + 1) * n] == o.bits[i * n..(i + 1) * n]
    }

    /// Whether a part of the value is not known, or not driven.
    pub fn doubt(&self, i: usize) -> Option<u8> {
        if self.is_real() {
            return None;
        }
        let mut open = None;
        for b in 0..self.wide {
            match self.bit(i, b) {
                UNKNOWN => return Some(UNKNOWN),
                OPEN => open = Some(OPEN),
                _ => {}
            }
        }
        open
    }

    pub fn text(&self, i: usize, how: Radix) -> String {
        if self.is_real() {
            return self.reals.get(i).map_or(String::new(), |v| format!("{v}"));
        }
        let letter = |b: u8| match b { LOW => '0', HIGH => '1', OPEN => 'z', _ => 'x' };
        let binary = || (0..self.wide).rev().map(|b| letter(self.bit(i, b))).collect::<String>();
        let hex = || {
            (0..self.stride() as u32).rev().map(|k| {
                let four: Vec<u8> = (4 * k..(4 * k + 4).min(self.wide)).map(|b| self.bit(i, b)).collect();
                if four.iter().all(|b| *b < 2) {
                    char::from_digit(four.iter().enumerate().map(|(n, b)| u32::from(*b) << n).sum(), 16).unwrap_or('?')
                } else if four.iter().all(|b| *b == OPEN) {
                    'z'
                } else if four.contains(&UNKNOWN) {
                    'x'
                } else {
                    'Z'
                }
            }).collect::<String>()
        };
        if self.wide == 1 {
            return binary();
        }
        match (how, self.whole(i)) {
            (Radix::Binary, _) => binary(),
            (Radix::Decimal, Some(v)) => v.to_string(),
            (Radix::Signed, Some(v)) => if self.wide < 128 && v >> (self.wide - 1) & 1 == 1 { format!("-{}", (1u128 << self.wide) - v) } else { (v as i128).to_string() },
            (Radix::Text, Some(v)) => {
                let s: String = (0..self.wide.div_ceil(8)).rev().map(|k| (v >> (8 * k)) as u8).skip_while(|b| *b == 0).map(|b| if (32..127).contains(&b) { b as char } else { '.' }).collect();
                format!("\"{s}\"")
            }
            _ => hex(),
        }
    }

    /// What is to be drawn from `from` to `to` on `px` pixels. It takes as long as there are pixels, however many
    /// changes there are.
    pub fn spans(&self, from: f64, to: f64, px: usize) -> Vec<Span> {
        let mut out: Vec<Span> = vec![];
        if to <= from || px == 0 || self.is_empty() {
            return out;
        }
        let per = (to - from) / px as f64;
        let x = |t: u64| ((t as f64 - from) / per) as f32;
        let mut i = self.times.partition_point(|t| (*t as f64) <= from).saturating_sub(1);
        while i < self.len() {
            let a = x(self.times[i]).max(0.);
            if a >= px as f32 {
                break;
            }
            let b = self.times.get(i + 1).map_or(px as f32, |t| x(*t).min(px as f32));
            if b - a >= 1.5 || i + 1 == self.len() {
                out.push(Span { from: a, to: b.max(a + 0.5), holds: Some(i) });
                i += 1;
                continue;
            }
            // Too close together: one busy piece up to the first change that has room behind it.
            let mut end = b;
            let mut j = i + 1;
            while j < self.len() {
                let here = x(self.times[j]);
                let next = self.times.get(j + 1).map_or(f32::INFINITY, |t| x(*t));
                if next - here >= 1.5 || here >= px as f32 {
                    end = here.min(px as f32);
                    break;
                }
                // On to the last change of this pixel in one step: it may be the one that has room.
                let t = from + (f64::from(here.floor()) + 1.) * per;
                j = self.times.partition_point(|x| (*x as f64) < t).saturating_sub(1).max(j + 1);
                end = here + 1.;
            }
            match out.last_mut().filter(|o| o.holds.is_none() && a - o.to < 1.) {
                Some(o) => o.to = end.max(o.to),
                None => out.push(Span { from: a, to: end.max(a + 1.).min(px as f32), holds: None }),
            }
            i = j;
        }
        out
    }

    /// The next moment at which it changes, after or before one. With `to`, only when it becomes that.
    pub fn edge(&self, t: u64, forward: bool, to: Option<u8>) -> Option<u64> {
        let fits = |i: &usize| to.is_none_or(|v| self.bit(*i, 0) == v);
        if forward {
            (self.times.partition_point(|x| *x <= t)..self.len()).find(fits).map(|i| self.times[i])
        } else {
            (0..self.times.partition_point(|x| *x < t)).rev().find(fits).map(|i| self.times[i])
        }
    }

    /// How often it rises in a second, from the middle of its rises. Only for what looks like a clock.
    pub fn beat(&self, step: f64) -> Option<f64> {
        if self.wide != 1 || self.len() < 8 {
            return None;
        }
        let up: Vec<u64> = (0..self.len()).filter(|i| self.bit(*i, 0) == HIGH).map(|i| self.times[i]).collect();
        let mut gaps: Vec<u64> = up.windows(2).map(|w| w[1] - w[0]).collect();
        gaps.sort_unstable();
        let mid = *gaps.get(gaps.len() / 2)?;
        let same = gaps.iter().filter(|g| u128::from(g.abs_diff(mid)) * 20 <= u128::from(mid)).count();
        (mid > 0 && same * 10 >= gaps.len() * 9).then(|| 1. / (mid as f64 * step))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Signal {
    pub name: String,
    /// "[7:0]", as the file writes it.
    pub range: String,
    /// "wire", "reg", "real", "parameter".
    pub kind: String,
    pub scope: usize,
    /// Two signals on the same net share one.
    pub track: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Scope {
    pub name: String,
    pub kind: String,
    pub parent: Option<usize>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Waves {
    /// Seconds in one step.
    pub step: f64,
    pub end: u64,
    pub scopes: Vec<Scope>,
    pub signals: Vec<Signal>,
    pub tracks: Vec<Track>,
    /// The file ended in the middle of something, or a part of it made no sense.
    pub doubt: Option<String>,
}

/// Words of a file, one after the other, without keeping the file.
struct Words<R> {
    from: R,
    word: Vec<u8>,
    /// The file ended right behind the last word, with no space or line end: it may be the first half of a longer one.
    cut: bool,
}

impl<R: BufRead> Words<R> {
    fn next(&mut self) -> io::Result<bool> {
        self.word.clear();
        loop {
            let b = self.from.fill_buf()?;
            if b.is_empty() {
                self.cut = !self.word.is_empty();
                return Ok(self.cut);
            }
            if self.word.is_empty() {
                let skip = b.iter().position(|c| !c.is_ascii_whitespace());
                let n = skip.unwrap_or(b.len());
                if n > 0 {
                    self.from.consume(n);
                    continue;
                }
            }
            match b.iter().position(u8::is_ascii_whitespace) {
                Some(n) => {
                    self.word.extend_from_slice(&b[..n]);
                    self.from.consume(n);
                    return Ok(true);
                }
                None => {
                    let n = b.len();
                    self.word.extend_from_slice(b);
                    self.from.consume(n);
                }
            }
        }
    }

    /// The words up to $end.
    fn rest(&mut self) -> io::Result<Vec<String>> {
        let mut out = vec![];
        while self.next()? && self.word != b"$end" {
            out.push(String::from_utf8_lossy(&self.word).into_owned());
        }
        Ok(out)
    }
}

/// "1ns", "10 ps" in seconds.
fn timescale(s: &str) -> Option<f64> {
    let s: String = s.split_whitespace().collect();
    let at = s.find(|c: char| !c.is_ascii_digit())?;
    let n: f64 = s[..at].parse().ok()?;
    let unit = match &s[at..] { "s" => 1., "ms" => 1e-3, "us" => 1e-6, "ns" => 1e-9, "ps" => 1e-12, "fs" => 1e-15, _ => return None };
    Some(n * unit)
}

/// Seconds in one unit of the time column of a table, from the unit that its heading names in brackets: "Time [ms]",
/// "time (us)". Seconds when it names none. One that is not known is refused, since a guess would move every moment.
fn time_unit(heading: &str) -> Result<f64, String> {
    let Some(at) = heading.find(['[', '(']) else { return Ok(1.) };
    let unit = heading[at + 1..].trim_end().trim_end_matches([']', ')']).trim().to_lowercase();
    Ok(match unit.as_str() {
        "s" | "sec" | "seconds" => 1.,
        "ms" => 1e-3,
        "us" | "µs" | "μs" => 1e-6,
        "ns" => 1e-9,
        "ps" => 1e-12,
        "fs" => 1e-15,
        _ => return Err(format!("the unit of its time is not understood: {unit}")),
    })
}

/// The most bytes that the changes of a dump may take. Each change of a signal keeps its whole width, also when the file
/// wrote one letter: one of a million bits changed 200,000 times was 52 GB, from a file of 1.2 MB (hunt of 23 December).
const MOST_BYTES: usize = 256 << 20;

/// Adds a change to a track and counts the bytes that all tracks take. False, and nothing added, past the limit.
fn keep(t: &mut Track, now: u64, text: &[u8], kept: &mut usize) -> bool {
    if *kept + t.stride() > MOST_BYTES {
        return false;
    }
    let before = t.bits.len();
    t.push(now, text);
    *kept = *kept + t.bits.len() - before;
    true
}

fn too_much(now: u64) -> String {
    format!("after step {now} its changes would take more than {} MB, so the rest was left out", MOST_BYTES >> 20)
}

impl Waves {
    /// Reads a value change dump (IEEE 1364). What was read before a mistake is kept, since a run that was stopped
    /// leaves half a file.
    pub fn vcd(from: impl BufRead) -> Result<Waves, String> {
        let mut w = Words { from, word: vec![], cut: false };
        let mut out = Waves { step: 1e-9, ..Waves::default() };
        let mut by: HashMap<Vec<u8>, usize> = HashMap::new();
        let (mut here, mut head, mut now) = (None, true, 0u64);
        let io = |e: io::Error| e.to_string();
        let mut value: Vec<u8> = vec![];
        // The bytes that all changes of all tracks may take.
        let mut kept = 0usize;
        while w.next().map_err(io)? {
            // Half a word can be a whole other one: "1ab" cut to "1a" is a change of another signal.
            if w.cut && !head {
                out.doubt = Some("it ends in the middle of a word, which was left out".into());
                break;
            }
            match w.word[0] {
                b'$' => match &w.word[1..] {
                    b"timescale" => {
                        let t = w.rest().map_err(io)?.join(" ");
                        out.step = timescale(&t).ok_or_else(|| format!("its time step is not understood: {t}"))?;
                    }
                    b"scope" => {
                        let r = w.rest().map_err(io)?;
                        out.scopes.push(Scope { kind: r.first().cloned().unwrap_or_default(), name: r.get(1).cloned().unwrap_or_default(), parent: here });
                        here = Some(out.scopes.len() - 1);
                    }
                    b"upscope" => {
                        w.rest().map_err(io)?;
                        here = here.and_then(|h: usize| out.scopes[h].parent);
                    }
                    b"var" => {
                        let r = w.rest().map_err(io)?;
                        let [kind, wide, id, name, ..] = r.as_slice() else { return Err("a signal in it has no name".into()) };
                        let wide: u32 = wide.parse().ok().filter(|n| (1..=1 << 20).contains(n)).ok_or_else(|| format!("the width of {name} is not understood: {wide}"))?;
                        let track = *by.entry(id.clone().into_bytes()).or_insert_with(|| {
                            out.tracks.push(Track::new(wide));
                            out.tracks.len() - 1
                        });
                        // Some write "count[7:0]" in one word.
                        let (name, range) = match name.find('[').filter(|i| *i > 0 && !name.starts_with('\\')) { Some(i) => (name[..i].to_string(), name[i..].to_string()), None => (name.clone(), r[4..].join("")) };
                        if out.scopes.is_empty() {
                            out.scopes.push(Scope { name: "top".into(), kind: "module".into(), parent: None });
                        }
                        out.signals.push(Signal { name, range, kind: kind.clone(), scope: here.unwrap_or(0), track });
                    }
                    b"enddefinitions" => {
                        w.rest().map_err(io)?;
                        head = false;
                    }
                    b"dumpvars" | b"dumpall" | b"dumpon" | b"dumpoff" | b"end" => {}
                    _ => _ = w.rest().map_err(io)?,
                },
                b'#' => {
                    let t = std::str::from_utf8(&w.word[1..]).ok().and_then(|s| s.parse::<u64>().ok());
                    match t.filter(|t| *t >= now) {
                        Some(t) => now = t,
                        None => {
                            out.doubt = Some(format!("after step {now} the time makes no sense, so the rest was left out"));
                            break;
                        }
                    }
                    out.end = now;
                }
                _ if head => return Err("it does not begin like a value change dump".into()),
                b'b' | b'B' | b'r' | b'R' => {
                    let real = matches!(w.word[0], b'r' | b'R');
                    value.clear();
                    value.extend_from_slice(&w.word[1..]);
                    if !w.next().map_err(io)? || w.cut {
                        out.doubt = Some("it ends in the middle of a value".into());
                        break;
                    }
                    if let Some(k) = by.get(&w.word) {
                        match std::str::from_utf8(&value).ok().and_then(|s| s.parse().ok()).filter(|_| real) {
                            Some(v) => out.tracks[*k].push_real(now, v),
                            None if !real => {
                                if !keep(&mut out.tracks[*k], now, &value, &mut kept) {
                                    out.doubt = Some(too_much(now));
                                    break;
                                }
                            }
                            None => {}
                        }
                    }
                }
                // U, W, L, H and - come with VHDL. The first letter of such a word is always the value.
                b'0' | b'1' | b'x' | b'X' | b'z' | b'Z' | b'U' | b'W' | b'L' | b'H' | b'-' => {
                    if let Some(k) = by.get(&w.word[1..]) {
                        if !keep(&mut out.tracks[*k], now, &w.word[..1], &mut kept) {
                            out.doubt = Some(too_much(now));
                            break;
                        }
                    }
                }
                _ => out.doubt = Some(format!("at step {now} stands something that is no value")),
            }
        }
        if out.signals.is_empty() {
            return Err("there is no signal in it".into());
        }
        Ok(out)
    }

    /// Reads the table of a logic analyser: a column with the time, in seconds or in the unit its heading names, then
    /// one for each wire with 0 and 1.
    pub fn table(text: &str) -> Result<Waves, String> {
        let mut lines = text.lines().filter(|l| !l.trim().is_empty() && !l.starts_with([';', '#'])).peekable();
        let head: Vec<String> = lines.next().ok_or("it is empty")?.split(',').map(|s| s.trim().trim_matches('"').to_string()).collect();
        if head.len() < 2 {
            return Err("it has no column beside the time".into());
        }
        let unit = time_unit(&head[0])?;
        // A row is kept when its time is a moment and not before the row above it. What is left out is said.
        let mut rows: Vec<(f64, Vec<&str>)> = vec![];
        let mut doubt = None;
        for l in lines {
            let mut c = l.split(',');
            match c.next().and_then(|t| t.trim().parse::<f64>().ok()).filter(|t| t.is_finite()).map(|t| t * unit) {
                Some(t) if rows.last().is_some_and(|r| t < r.0) => {
                    doubt = Some(format!("after row {} the time goes back, so the rest was left out", rows.len()));
                    break;
                }
                Some(t) => rows.push((t, c.map(str::trim).collect())),
                None => doubt = Some("a row in it has no time and was left out".to_string()),
            }
        }
        let (first, last) = (rows.first().ok_or("it has no rows")?.0, rows.last().map_or(0., |r| r.0));
        if rows.iter().any(|r| r.1.iter().any(|c| !matches!(*c, "0" | "1" | "x" | "z" | ""))) {
            return Err("its columns are not only 0 and 1".into());
        }
        // A step so fine that no two rows fall together, and so large that the time still fits.
        let least = rows.windows(2).map(|r| r[1].0 - r[0].0).filter(|d| *d > 0.).fold(f64::INFINITY, f64::min);
        let step = 10f64.powf((if least.is_finite() { least } else { 1e-6 }).log10().floor() - 2.).max((last - first).abs() / 1e15).max(1e-15);
        let mut out = Waves { step, doubt, scopes: vec![Scope { name: "capture".into(), kind: "capture".into(), parent: None }], ..Waves::default() };
        for (i, name) in head[1..].iter().enumerate() {
            let mut t = Track::new(1);
            for (s, c) in &rows {
                if let Some(v) = c.get(i).filter(|v| !v.is_empty()) {
                    t.push(((s - first) / step).round().max(0.) as u64, v.as_bytes());
                }
            }
            out.tracks.push(t);
            out.signals.push(Signal { name: name.clone(), range: String::new(), kind: "wire".into(), scope: 0, track: i });
        }
        out.end = ((last - first) / step).round() as u64;
        Ok(out)
    }

    pub fn track(&self, signal: usize) -> &Track {
        &self.tracks[self.signals[signal].track]
    }

    /// "tb.dut.count".
    pub fn path(&self, signal: usize) -> String {
        let s = &self.signals[signal];
        format!("{}.{}", self.scope_path(s.scope), s.name)
    }

    pub fn scope_path(&self, scope: usize) -> String {
        let (mut parts, mut at) = (vec![], Some(scope));
        while let Some(i) = at {
            parts.push(self.scopes[i].name.as_str());
            at = self.scopes[i].parent;
        }
        parts.reverse();
        parts.join(".")
    }

    /// Where two runs part ways: for each signal that both have, the first moment at which it is not the same. The
    /// earliest first, because what comes later often follows from it.
    pub fn parts_from(&self, other: &Waves) -> Vec<(String, f64)> {
        let theirs: HashMap<String, usize> = (0..other.signals.len()).map(|i| (other.path(i), i)).collect();
        let last = (self.end as f64 * self.step).min(other.end as f64 * other.step);
        let mut out: Vec<(String, f64)> = (0..self.signals.len()).filter_map(|i| {
            let path = self.path(i);
            let (a, b) = (self.track(i), other.track(*theirs.get(&path)?));
            let when = |t: &Track, step: f64, k: usize| t.times.get(k).map(|t| *t as f64 * step);
            let mut k = 0;
            loop {
                let (ta, tb) = (when(a, self.step, k), when(b, other.step, k));
                let t = match (ta, tb) {
                    (None, None) => return None,
                    (Some(x), Some(y)) if (x - y).abs() <= self.step.max(other.step) / 2. => {
                        if a.same(k, b) {
                            k += 1;
                            continue;
                        }
                        x
                    }
                    (x, y) => x.unwrap_or(f64::INFINITY).min(y.unwrap_or(f64::INFINITY)),
                };
                // One that only ran longer did not change its mind.
                return (t <= last).then_some((path, t));
            }
        }).collect();
        out.sort_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
        out
    }
}

/// "12.5 ns", from seconds.
pub fn time(s: f64) -> String {
    let a = s.abs();
    let (k, u) = if a == 0. { return "0 s".into() } else if a < 0.9995e-12 { (1e15, "fs") } else if a < 0.9995e-9 { (1e12, "ps") } else if a < 0.9995e-6 { (1e9, "ns") } else if a < 0.9995e-3 { (1e6, "µs") } else if a < 0.9995 { (1e3, "ms") } else { (1., "s") };
    let t = format!("{:.4}", s * k);
    format!("{} {u}", t.trim_end_matches('0').trim_end_matches('.'))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "$date today $end\n$version Icarus Verilog $end\n$timescale\n\t1ns\n$end\n$scope module tb $end\n$var wire 8 ! count [7:0] $end\n$var reg 1 \" clk $end\n$var real 64 % level $end\n$scope module dut $end\n$var wire 1 \" clk $end\n$var reg 8 # q[7:0] $end\n$upscope $end\n$upscope $end\n$enddefinitions $end\n#0\n$dumpvars\nbx !\n0\"\nbx #\nr0.5 %\n$end\n#5\n1\"\nb1010 !\nb1010 #\n#10\n0\"\nb11111111 !\nr1.25 %\n#10\nb11111110 !\n#15\n1\"\nbz !\n#20\n0\"\n";

    #[test]
    fn a_dump_is_read() {
        let w = Waves::vcd(FILE.as_bytes()).unwrap();
        assert_eq!((w.step, w.end, w.signals.len(), w.tracks.len()), (1e-9, 20, 5, 4));
        assert_eq!((w.path(0), w.path(3), w.path(4)), ("tb.count".into(), "tb.dut.clk".into(), "tb.dut.q".into()));
        assert_eq!((w.signals[0].range.as_str(), w.signals[4].range.as_str()), ("[7:0]", "[7:0]"));
        let t = w.track(0);
        let say = |at: u64, how| t.at(at).map(|i| t.text(i, how));
        assert_eq!((say(0, Radix::Hex).unwrap().as_str(), say(7, Radix::Hex).unwrap().as_str(), say(7, Radix::Decimal).unwrap().as_str()), ("xx", "0a", "10"));
        // The second value of one moment is the one that holds.
        assert_eq!((say(12, Radix::Signed).unwrap().as_str(), say(12, Radix::Binary).unwrap().as_str(), say(19, Radix::Hex).unwrap().as_str()), ("-2", "11111110", "zz"));
        assert_eq!((t.doubt(0), t.doubt(1), t.doubt(3)), (Some(UNKNOWN), None, Some(OPEN)));
        assert_eq!(w.track(2).number(1), Some(1.25));
        assert_eq!(w.track(1).edge(5, true, Some(HIGH)), Some(15));
        assert_eq!(w.track(1).edge(15, false, Some(HIGH)), Some(5));
        assert!(Waves::vcd("hello world".as_bytes()).is_err());
        // Half a file is still worth looking at.
        let half = Waves::vcd(&FILE.as_bytes()[..FILE.len() - 14]).unwrap();
        assert!(half.end >= 15);
    }

    #[test]
    fn a_long_run_is_small_and_drawn_at_once() {
        let mut t = Track::new(1);
        for i in 0..2_000_000u64 {
            t.push_number(i * 5, i & 1);
        }
        assert_eq!((t.len(), t.bits.len()), (2_000_000, 2_000_000));
        let s = t.spans(0., 10_000_000., 1500);
        assert!(s.len() <= 2 && s[0].holds.is_none(), "{s:?}");
        assert!(s[0].to >= 1499., "{s:?}");
        let s = t.spans(1000., 1100., 1000);
        assert_eq!(s.len(), 20);
        assert_eq!((s[0].from, s[0].to, s[1].from), (0., 50., 50.));
        assert_eq!(t.beat(1e-9).map(|b| b.round()), Some(1e8));
        // A quiet piece between two busy ones stays to be seen.
        let mut t = Track::new(8);
        (0..1000u64).for_each(|i| t.push_number(i, i & 255));
        t.push_number(500_000, 7);
        (0..1000u64).for_each(|i| t.push_number(900_000 + i, i & 255));
        let s = t.spans(0., 1e6, 1000);
        assert_eq!(s.iter().map(|s| s.holds.is_some()).collect::<Vec<_>>(), [false, true, true, false, true], "{s:?}");
    }

    #[test]
    fn two_runs_part_where_they_part() {
        let a = Waves::vcd(FILE.as_bytes()).unwrap();
        assert!(a.parts_from(&a).is_empty());
        let b = Waves::vcd(FILE.replace("#5\n1\"\nb1010 !", "#5\n1\"\nb1011 !").as_bytes()).unwrap();
        assert_eq!(a.parts_from(&b), [("tb.count".to_string(), 5e-9)]);
        // Another time step, and a longer run, change nothing.
        let c = Waves::vcd(FILE.replace("1ns", "100ps").replace("#5\n", "#50\n").replace("#10\n", "#100\n").replace("#15\n", "#150\n").replace("#20\n", "#200\n").as_bytes()).unwrap();
        assert!(a.parts_from(&c).is_empty(), "{:?}", a.parts_from(&c));
    }

    #[test]
    fn a_table_of_an_analyser_is_read() {
        let w = Waves::table("Time [s],SCL,SDA\n0.000000000,1,1\n0.000010500,1,0\n0.000013000,0,0\n").unwrap();
        assert_eq!(w.signals.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["SCL", "SDA"]);
        assert!((w.tracks[1].times[1] as f64 * w.step - 10.5e-6).abs() < 1e-9);
        assert!(Waves::table("t,v\n0,1.5\n").is_err());
        assert_eq!((time(12.5e-9), time(0.), time(1e-3), time(-2.5e-12)), ("12.5 ns".into(), "0 s".into(), "1 ms".into(), "-2.5 ps".into()));
    }

    /// Hunt of 23 December: every change of a wide signal keeps its whole width, also when the file wrote one letter.
    /// A small file asked for tens of GB.
    #[test]
    fn a_dump_that_asks_for_too_much_memory_stops_with_a_word() {
        let mut text = String::from("$var wire 1048576 ! a $end $enddefinitions $end\n");
        for t in 1..=1_100u64 {
            text += &format!("#{t} {}!\n", t % 2);
        }
        let w = Waves::vcd(text.as_bytes()).unwrap();
        assert!(w.doubt.as_deref().is_some_and(|d| d.contains("MB")), "{:?}", w.doubt);
        assert!(w.tracks[0].bits.len() <= 256 << 20, "{}", w.tracks[0].bits.len());
        assert!(w.tracks[0].len() < 1_100);
        // The file of the hunt: 200,000 changes, about 1.2 MB. It asked for about 52 GB.
        let mut text = String::from("$var wire 1048576 ! a $end $enddefinitions $end\n");
        for t in 1..=200_000u64 {
            text += &format!("#{t} {}!\n", t % 2);
        }
        let w = Waves::vcd(text.as_bytes()).unwrap();
        assert!(w.doubt.is_some() && w.tracks[0].bits.len() <= 256 << 20);
        // A usual dump is read whole.
        assert_eq!(Waves::vcd(FILE.as_bytes()).unwrap().doubt, None);
    }

    #[test]
    fn wide_values_and_words() {
        let mut t = Track::new(40);
        t.push(0, b"0100100001101001");
        assert_eq!((t.text(0, Radix::Text), t.text(0, Radix::Hex)), ("\"Hi\"".into(), "0000004869".into()));
        let mut t = Track::new(6);
        t.push(0, b"x1");
        assert_eq!((t.text(0, Radix::Binary), t.text(0, Radix::Hex), t.number(0)), ("xxxxx1".into(), "xx".into(), None));
        let mut t = Track::new(5);
        t.push_number(0, 0x1f);
        assert_eq!((t.text(0, Radix::Signed), t.text(0, Radix::Decimal)), ("-1".into(), "31".into()));
    }
}
