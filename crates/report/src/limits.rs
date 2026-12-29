//! Limits, one on each line, as people write them:
//!
//! ```text
//! # Supply, board 3
//! CH1 max <= 3.6 V
//! CH1 mean 3.2..3.4 V
//! start*.csv: CH2 rise time <= 5 us
//! * min >= -0.3 V
//! ```
//!
//! A line that cannot be read refuses all of them, with its number: a limit must never be lost.

/// What is asked for in a limit is one of the names that an app knows, with the unit of its answer, if that is always the
/// same. "rise time" is always in seconds, "max" is in the unit of the channel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Known {
    pub name: &'static str,
    /// Other words for the same, such as "highest" for "max". They are read and never shown.
    pub also: &'static [&'static str],
    pub unit: Option<&'static str>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Limit {
    /// The line as it was written.
    pub text: String,
    /// A file, with `*` for any letters. All files when there is none.
    pub file: Option<String>,
    /// What it is asked of: a channel, a part, a signal. `*` for every one.
    pub of: String,
    /// The name from the list of the app.
    pub what: &'static str,
    pub least: Option<f64>,
    pub most: Option<f64>,
    /// The plain unit of both numbers.
    pub unit: String,
    /// The requirement it checks, written at the end of its line in brackets: "CH1 mean 3.2..3.4 V [PWR-001]".
    pub requirement: Option<String>,
}

/// "CH1 max <= 3.6 V [PWR-001]" is the limit "CH1 max <= 3.6 V" and the requirement "PWR-001". Without brackets at the
/// end there is none. An id has letters, digits, and - _ . / only.
pub fn requirement_of(line: &str) -> Result<(&str, Option<String>), String> {
    let t = line.trim_end();
    let Some(open) = t.strip_suffix(']').and_then(|x| x.rfind('[')) else { return Ok((t, None)) };
    let inside = t[open + 1..t.len() - 1].trim();
    // Several with commas between: [PWR-001, PWR-002]. Sorted, each once, as the result record keeps them.
    let mut ids: Vec<&str> = inside.split(',').map(str::trim).collect();
    if let Some(bad) = ids.iter().find(|id| !crate::record::requirement_ok(id)) {
        return Err(format!("\"{bad}\" in [{inside}] is no requirement id: letters, digits, . _ and - only, starting with a letter or digit, such as [PWR-001]"));
    }
    ids.sort();
    ids.dedup();
    Ok((t[..open].trim_end(), Some(ids.join(","))))
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Limits {
    pub title: String,
    pub all: Vec<Limit>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Answer {
    Held,
    Crossed,
    /// With the reason, as a sentence.
    NotChecked(String),
}

impl Answer {
    pub fn word(&self) -> &'static str {
        match self { Answer::Held => "PASS", Answer::Crossed => "FAIL", Answer::NotChecked(_) => "Not checked" }
    }

    pub fn why(&self) -> &str {
        if let Answer::NotChecked(w) = self { w } else { "" }
    }
}

/// One limit, held against one thing.
#[derive(Debug, Clone, PartialEq)]
pub struct Verdict {
    /// In the order of `Report::places`: the file, the channel.
    pub place: Vec<String>,
    pub what: String,
    pub value: Option<f64>,
    /// How the value is shown: "4.08 V", "under 40.0 ns". What follows a comma and a space stands small under it on the
    /// page: "92.1 ns, slowest of 6".
    pub found: String,
    pub least: Option<f64>,
    pub most: Option<f64>,
    pub unit: String,
    pub answer: Answer,
}

impl Verdict {
    /// How far the value is beyond its limit, as a part of the larger of the two: 0 when it is not, at most 2. A limit of 0 has
    /// no scale, so any amount beyond it counts as one half, and does not stand before 125 m against a limit of 10.
    pub fn beyond(&self) -> f64 {
        let Some(v) = self.value else { return 0. };
        let over = self.most.map(|m| (v - m, m)).into_iter().chain(self.least.map(|l| (l - v, l)));
        over.filter(|o| o.0 > 0.).map(|(d, l)| if l == 0. { 0.5 } else { d / l.abs().max(v.abs()) }).fold(0., f64::max)
    }

    pub fn range(&self) -> String {
        range(self.least, self.most, &self.unit)
    }

    /// How far the value is from its limit, signed: positive when it holds, negative when it is beyond. For a range, the
    /// distance to the nearer end. None when nothing was checked, when there is no value, or when there is no limit.
    pub fn margin(&self) -> Option<Margin> {
        if matches!(self.answer, Answer::NotChecked(_)) {
            return None;
        }
        let v = self.value.filter(|v| v.is_finite())?;
        let ends = self.most.map(|m| (m - v, m)).into_iter().chain(self.least.map(|l| (v - l, l)));
        let (amount, limit) = ends.min_by(|a, b| a.0.total_cmp(&b.0))?;
        // A limit of 0 has no scale to take a percent of.
        Some(Margin { amount, percent: (limit != 0.).then(|| amount / limit.abs() * 100.) })
    }

    /// "+450 mV (+12.5 %)", "-300 mV (-8.3 %)". Empty when there is no margin.
    pub fn margin_text(&self) -> String {
        self.margin().map_or_else(String::new, |m| m.text(&self.unit))
    }
}

/// The distance of a value to its nearer limit: in the unit of the limit, and as a part of that limit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Margin {
    pub amount: f64,
    pub percent: Option<f64>,
}

impl Margin {
    pub fn text(&self, unit: &str) -> String {
        let signed = |t: String, v: f64| if v > 0. { format!("+{t}") } else { t };
        let amount = signed(crate::text(self.amount, unit), self.amount);
        match self.percent {
            Some(p) => format!("{amount} ({})", signed(crate::text(p, "%"), p)),
            None => amount,
        }
    }
}

/// "≤ 3.60 V", "0.95 to 1.05 kHz".
pub fn range(least: Option<f64>, most: Option<f64>, unit: &str) -> String {
    let t = |v| crate::exact(v, unit);
    match (least, most) {
        (Some(a), Some(b)) => crate::both(a, b, unit),
        (Some(a), None) => format!("≥ {}", t(a)),
        (None, Some(b)) => format!("≤ {}", t(b)),
        (None, None) => String::new(),
    }
}

/// A unit as it is typed, as a number of its plain unit: "mV" is (0.001, "V"). Each app knows its own.
pub type Unit = fn(&str) -> Option<(f64, &'static str)>;

/// The dust of a sum: 3.3 V + 2 % is 3.3659999999999997 in a computer, and 3.4 V - 3.3 V is 0.10000000000000009. Within this
/// part of the two numbers a value is the limit itself. It is some thousand times the rounding of one sum and far under the
/// last digit of any meter, scope or file, so a real miss is never taken for one.
const DUST: f64 = 1e-12;

/// Holds a value against a limit. On the limit is inside. `doubt` is how far the value may be off: closer to the limit than that, nobody can say.
pub fn hold(value: f64, doubt: f64, least: Option<f64>, most: Option<f64>, why: &str) -> Answer {
    if !value.is_finite() {
        return Answer::NotChecked("The value is not a number.".into());
    }
    let value = least.into_iter().chain(most).find(|l| (value - l).abs() <= DUST * value.abs().max(l.abs())).unwrap_or(value);
    if least.iter().chain(&most).any(|l| (value - l).abs() < doubt) {
        return Answer::NotChecked(format!("Too close to the limit to call. {why}"));
    }
    if least.is_none_or(|l| value >= l) && most.is_none_or(|m| value <= m) { Answer::Held } else { Answer::Crossed }
}

/// `*` stands for any letters. Capitals do not count.
pub fn fits(pattern: &str, name: &str) -> bool {
    let (p, n): (Vec<char>, Vec<char>) = (pattern.to_lowercase().chars().collect(), name.to_lowercase().chars().collect());
    let mut can = vec![false; n.len() + 1];
    can[0] = true;
    for c in p {
        if c == '*' {
            (1..=n.len()).for_each(|i| can[i] |= can[i - 1]);
        } else {
            (1..=n.len()).rev().for_each(|i| can[i] = can[i - 1] && n[i - 1] == c);
            can[0] = false;
        }
    }
    can[n.len()]
}

/// "CH 1", "ch1" and "CH1" are one name. With `*` it is a pattern. A sign at the start or the end belongs to the name:
/// "+12V" is not "-12V", and "D+" is not "D-" (Voltage gate 3: one limit was held against both rails). So does a point, a comma
/// or an underline between two digits: "1.2V" and "1_2V" are one rail, and neither is "12V".
pub fn same_name(a: &str, b: &str) -> bool {
    let bare = |s: &str| {
        let all: Vec<char> = s.chars().collect();
        let digit = |i: usize| all.get(i).is_some_and(char::is_ascii_digit);
        all.iter().enumerate().filter_map(|(i, &c)| match c {
            '.' | ',' | '_' if i > 0 && digit(i - 1) && digit(i + 1) => Some('.'),
            c => (c.is_alphanumeric() || c == '*').then_some(c),
        }).collect::<String>().to_lowercase()
    };
    let sign = |c: Option<char>| c.map(|c| if c == '\u{2212}' { '-' } else { c }).filter(|c| matches!(c, '+' | '-'));
    let ends = |s: &str| (sign(s.trim().chars().next()), sign(s.trim().chars().next_back()));
    let ((a0, a1), (b0, b1)) = (ends(a), ends(b));
    if a.contains('*') {
        // A pattern asks for a sign only where it writes one.
        fits(&bare(a), &bare(b)) && a0.is_none_or(|c| b0 == Some(c)) && a1.is_none_or(|c| b1 == Some(c))
    } else {
        // No sign in front is a plus: "12V" is "+12V", and never "-12V".
        bare(a) == bare(b) && a0.unwrap_or('+') == b0.unwrap_or('+') && a1 == b1
    }
}

/// Where the number ends that a text begins with: 3 in "3.6 V", 5 in "-2e3 V".
fn number_end(s: &str) -> usize {
    let digit = |i: usize, c: char| c.is_ascii_digit() || matches!(c, '.' | '-' | '+') || (matches!(c, 'e' | 'E') && s[i + 1..].starts_with(|n: char| n.is_ascii_digit() || matches!(n, '-' | '+')));
    s.char_indices().find(|(i, c)| !digit(*i, *c)).map_or(s.len(), |(i, _)| i)
}

/// "3.6 V" as 3.6 and V, "5 us" as 5e-6 and s.
fn with_unit(s: &str, unit: Unit) -> Result<(f64, String), String> {
    let s = s.trim();
    let at = number_end(s);
    let v: f64 = s[..at].parse().ok().filter(|v: &f64| v.is_finite()).ok_or_else(|| format!("\"{s}\" must start with a number"))?;
    let u = s[at..].trim();
    if u == "%" {
        return Ok((v, "%".into()));
    }
    if u.starts_with(',') {
        return Err(format!("\"{s}\" has a comma in the number. Use a decimal point"));
    }
    if u.is_empty() {
        return Err(format!("\"{s}\" has no unit"));
    }
    let (k, plain) = unit(u).ok_or_else(|| format!("the unit \"{u}\" is not recognized"))?;
    Ok((v * k, plain.into()))
}

fn limit(written: &str, known: &[Known], unit: Unit) -> Result<Limit, String> {
    let (line, requirement) = requirement_of(written)?;
    let (file, rest) = match line.split_once(':') {
        Some((f, r)) => (Some(f.trim().to_string()), r.trim()),
        None => (None, line.trim()),
    };
    let small = rest.to_lowercase();
    // The measurement that stands last, and of two that end there the longer one: "peak to peak", not "peak".
    let found = known.iter().flat_map(|k| std::iter::once(&k.name).chain(k.also).map(move |n| (n, k))).filter_map(|(n, k)| small.rfind(&format!(" {} ", n.to_lowercase())).map(|i| (i, i + n.len() + 2, *k))).max_by_key(|f| (f.1, f.1 - f.0));
    let Some((from, to, what)) = found.filter(|f| rest.is_char_boundary(f.0) && rest.is_char_boundary(f.1)) else {
        return Err(format!("write a channel, a measurement and a limit, such as CH1 max <= 3.6 V. The measurements are {}", known.iter().map(|k| k.name.to_lowercase()).collect::<Vec<_>>().join(", ")));
    };
    let (of, says) = (rest[..from].trim().to_string(), rest[to..].trim());
    let after = |signs: [&str; 2]| signs.iter().find_map(|s| says.strip_prefix(s));
    let (least, most) = if let Some(b) = after([">=", "≥"]) {
        (Some(with_unit(b, unit)?), None)
    } else if let Some(b) = after(["<=", "≤"]) {
        (None, Some(with_unit(b, unit)?))
    } else if let Some((a, b)) = says.split_once("..") {
        let high = with_unit(b, unit)?;
        // "3.2..3.4 V" names its unit once.
        let tail = &b.trim()[number_end(b.trim())..];
        let low = with_unit(a, unit).or_else(|e| a.trim().parse::<f64>().map_err(|_| e).and_then(|_| with_unit(&format!("{}{tail}", a.trim()), unit)))?;
        if low.1 != high.1 || low.0 > high.0 {
            return Err("the lower limit must come first, and both must have the same unit".into());
        }
        (Some(low), Some(high))
    } else {
        return Err("use >=, <= or a range such as 3.2..3.4 V".into());
    };
    let is = least.as_ref().or(most.as_ref()).map(|v| v.1.clone()).unwrap_or_default();
    if let Some(u) = what.unit.filter(|u| *u != is) {
        return Err(format!("{} is measured in {u}, not {is}", what.name.to_lowercase()));
    }
    Ok(Limit { text: written.trim().into(), file, of, what: what.name, least: least.map(|v| v.0), most: most.map(|v| v.0), unit: is, requirement })
}

impl Limits {
    pub fn read(text: &str, known: &[Known], unit: Unit) -> Result<Limits, String> {
        let (mut l, mut bad) = (Limits::default(), vec![]);
        for (i, line) in text.trim_start_matches('\u{feff}').lines().enumerate() {
            let t = line.trim();
            if let Some(h) = t.strip_prefix('#') {
                if l.title.is_empty() {
                    l.title = h.trim().into();
                }
            } else if !t.is_empty() {
                match limit(t, known, unit) {
                    Ok(x) => l.all.push(x),
                    Err(e) => bad.push(format!("line {}, \"{t}\": {e}", i + 1)),
                }
            }
        }
        if !bad.is_empty() {
            return Err(bad.join("\n"));
        }
        if l.all.is_empty() {
            return Err("no limits found".into());
        }
        Ok(l)
    }

    /// Nothing but a title and empty lines: there is nothing to hold, and that is no mistake.
    pub fn none_in(text: &str) -> bool {
        text.lines().all(|l| l.trim().is_empty() || l.trim().starts_with('#'))
    }
}
