//! The report as one web page. It needs nothing else, opens in any browser and prints as PDF.

use crate::{text, Answer, Brief, DECISIONS, Cell, Curve, Part, Plot, Report, Sign, Table, Worst};

const INKS: [&str; 8] = ["#2b7ff5", "#d0522a", "#0b8a72", "#8a3a8f", "#a67a00", "#c2415c", "#3a7d1f", "#5b6270"];

/// A text as it may stand in a page: no tag, no attribute and no control character comes out of it.
pub fn safe(s: &str) -> String {
    s.chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\t')).collect::<String>().replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// A curve as a drawing. Each of its 700 steps has the least and the most of its points, so no short peak is lost, and a
/// gap in the points is a gap in the line.
fn drawing(c: &Curve, ink: &str) -> String {
    const W: f64 = 700.;
    const H: f64 = 120.;
    let n = c.x.len().min(c.y.len());
    let (Some(a), Some(z)) = (c.x.first(), c.x[..n].last()) else { return String::new() };
    let of = |f: fn(f64, f64) -> f64, from: f64| c.y.iter().chain(&c.lines).copied().filter(|v| v.is_finite()).fold(from, f);
    let (low, high) = (of(f64::min, f64::INFINITY), of(f64::max, f64::NEG_INFINITY));
    // Also no picture for a time that is no number.
    if !(z > a) || !low.is_finite() || !high.is_finite() {
        return String::new();
    }
    let room = if high > low { high - low } else { 1. };
    let py = |v: f64| H - 7. - (v - low) / room * (H - 14.);
    let px = |i: usize| (c.x[i] - a) / (z - a) * W;
    let (mut paths, mut line, mut k) = (String::new(), String::new(), 0);
    let end = |line: &mut String, paths: &mut String| {
        if !line.is_empty() {
            *paths += &format!("<polyline points=\"{}\" fill=\"none\" stroke=\"{ink}\" stroke-width=\"1.4\" stroke-linejoin=\"round\"/>", line.trim_end());
            line.clear();
        }
    };
    while k < n {
        let col = px(k).floor();
        let (mut l, mut h, mut e) = (None::<usize>, None::<usize>, k);
        while e < n && (e == k || px(e).floor() == col) {
            if c.y[e].is_finite() {
                if l.is_none_or(|i| c.y[e] < c.y[i]) { l = Some(e) }
                if h.is_none_or(|i| c.y[e] > c.y[i]) { h = Some(e) }
            }
            e += 1;
        }
        match (l, h) {
            (Some(l), Some(h)) => for i in if l == h { vec![l] } else if l < h { vec![l, h] } else { vec![h, l] } {
                line += &format!("{:.1},{:.1} ", px(i), py(c.y[i]));
            },
            _ => end(&mut line, &mut paths),
        }
        k = e;
    }
    end(&mut line, &mut paths);
    let marks: String = c.lines.iter().filter(|v| v.is_finite()).map(|v| format!("<line x1=\"0\" x2=\"{W}\" y1=\"{0:.1}\" y2=\"{0:.1}\" stroke=\"#cf2e48\" stroke-width=\"1\" stroke-dasharray=\"5 4\"/>", py(*v))).collect();
    format!("<svg viewBox=\"0 0 {W} {H}\" role=\"img\" aria-label=\"{}\">{paths}{marks}</svg>", safe(&c.title))
}


/// Ticks at 1, 2 or 5 times a power of ten, about six of them, inside `lo` and `hi`.
fn ticks(lo: f64, hi: f64) -> (Vec<f64>, f64) {
    let raw = (hi - lo) / 6.;
    let mag = 10f64.powf(raw.log10().floor());
    let step = [1., 2., 5., 10.].iter().map(|m| m * mag).find(|s| *s >= raw * 0.999_999).unwrap_or(10. * mag);
    let first = (lo / step - 1e-9).ceil();
    let all = (0..).map(|i| (first + f64::from(i)) * step).take_while(|v| *v <= hi + 1e-9 * step).collect();
    (all, step)
}

/// The prefix of an axis: units that are made for one get it (ms, mV), and any other stays as it is.
fn axis_unit(top: f64, unit: &str) -> (f64, String) {
    if !["V", "A", "s", "Hz", "Ω", "F", "H", "W"].contains(&unit) || !top.is_finite() || top == 0. {
        return (1., unit.to_string());
    }
    const P: [(&str, i32); 9] = [("G", 9), ("M", 6), ("k", 3), ("", 0), ("m", -3), ("µ", -6), ("n", -9), ("p", -12), ("f", -15)];
    let (p, k) = P.iter().find(|p| top.abs() >= 10f64.powi(p.1) * 0.999_999).unwrap_or(&P[8]);
    (10f64.powi(*k), format!("{p}{unit}"))
}

/// A plot: the curve as dots or a line, curves over it, a frame with ticks and a number at each, the units on both axes, a line
/// at zero when asked, and a key. Its numbers are those of the data, and nothing is drawn for a value that is no number.
fn plot(c: &Curve, p: &Plot, ink: &str) -> String {
    const W: f64 = 700.;
    const H: f64 = 320.;
    let (l, r, t, b) = (66., 14., 26., 48.);
    let n = c.x.len().min(c.y.len());
    let finite = |v: &&f64| v.is_finite();
    let (xs, mut ys): (Vec<f64>, Vec<f64>) = (c.x[..n].iter().filter(finite).copied().collect(), c.y[..n].iter().filter(finite).copied().chain(p.over.iter().flat_map(|o| o.1.iter()).filter(finite).copied()).collect());
    if p.zero {
        ys.push(0.);
    }
    let range = |v: &[f64]| v.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |a, x| (a.0.min(*x), a.1.max(*x)));
    let ((x0, x1), (mut y0, mut y1)) = (range(&xs), range(&ys));
    if !(x1 > x0) || !y0.is_finite() || !y1.is_finite() {
        return String::new();
    }
    if y1 <= y0 {
        (y0, y1) = (y0 - 1., y1 + 1.);
    }
    let pad = (y1 - y0) * 0.05;
    let (y0, y1) = (if p.zero && y0 == 0. { y0 } else { y0 - pad }, if p.zero && y1 == 0. { y1 } else { y1 + pad });
    let (px, py) = (|v: f64| l + (v - x0) / (x1 - x0) * (W - l - r), |v: f64| H - b - (v - y0) / (y1 - y0) * (H - b - t));
    let (xt, xstep) = ticks(x0, x1);
    let (yt, ystep) = ticks(y0, y1);
    let ((xk, xu), (yk, yu)) = (axis_unit(x0.abs().max(x1.abs()), &p.x_unit), axis_unit(y0.abs().max(y1.abs()), &p.y_unit));
    let label = |v: f64, k: f64, step: f64| {
        let places = (-(step / k).log10().floor()).clamp(0., 6.) as usize;
        let v = if (v / step).abs() < 1e-9 { 0. } else { v / k };
        format!("{v:.places$}")
    };
    let mut o = format!("<rect x=\"{l}\" y=\"{t}\" width=\"{}\" height=\"{}\" fill=\"none\" stroke=\"#bdb6a6\"/>", W - l - r, H - b - t);
    for v in &xt {
        o += &format!("<line x1=\"{0:.1}\" x2=\"{0:.1}\" y1=\"{t}\" y2=\"{1}\" stroke=\"#eee9dd\"/><line x1=\"{0:.1}\" x2=\"{0:.1}\" y1=\"{1}\" y2=\"{2}\" stroke=\"#6b6558\"/><text class=\"tick\" x=\"{0:.1}\" y=\"{3}\" text-anchor=\"middle\">{4}</text>", px(*v), H - b, H - b + 5., H - b + 18., label(*v, xk, xstep));
    }
    for v in &yt {
        o += &format!("<line x1=\"{l}\" x2=\"{1}\" y1=\"{0:.1}\" y2=\"{0:.1}\" stroke=\"#eee9dd\"/><line x1=\"{2}\" x2=\"{l}\" y1=\"{0:.1}\" y2=\"{0:.1}\" stroke=\"#6b6558\"/><text class=\"tick\" x=\"{3}\" y=\"{4:.1}\" text-anchor=\"end\">{5}</text>", py(*v), W - r, l - 5., l - 8., py(*v) + 4., label(*v, yk, ystep));
    }
    let title = |name: &str, unit: &str| if unit.is_empty() { safe(name) } else { format!("{} ({})", safe(name), safe(unit)) };
    o += &format!("<text class=\"axis\" x=\"{}\" y=\"{}\" text-anchor=\"middle\">{}</text>", (l + W - r) / 2., H - 8., title(&p.x_label, &xu));
    o += &format!("<text class=\"axis\" transform=\"translate(14 {}) rotate(-90)\" text-anchor=\"middle\">{}</text>", (t + H - b) / 2., title(&p.y_label, &yu));
    if p.zero && (y0..=y1).contains(&0.) {
        let zy = py(0.);
        o += &format!("<line class=\"zero\" x1=\"{l}\" x2=\"{}\" y1=\"{zy:.1}\" y2=\"{zy:.1}\" stroke=\"#1f1d18\" stroke-width=\"1.2\"/>", W - r);
    }
    // About a thousand and a half marks a curve at most. A long one is cut into 750 steps, and each gives its lowest and
    // its highest point, in their order, so that no short peak is lost. The first and the last point are kept.
    let marks = |v: &[f64]| {
        let len = v.len();
        let ok = |i: &usize| v[*i].is_finite() && c.x[*i].is_finite();
        if len < 3000 {
            return (0..len).filter(&ok).collect::<Vec<_>>();
        }
        let step = len.div_ceil(750);
        let mut out: Vec<usize> = (0..len).find(&ok).into_iter().collect();
        for from in (0..len).step_by(step) {
            let part = (from..(from + step).min(len)).filter(&ok);
            let low = part.clone().min_by(|a, b| v[*a].total_cmp(&v[*b]));
            let high = part.max_by(|a, b| v[*a].total_cmp(&v[*b]));
            if let (Some(l), Some(h)) = (low, high) {
                out.extend([l.min(h), l.max(h)]);
            }
        }
        out.extend((0..len).rfind(&ok));
        out.dedup();
        out
    };
    let mut series: Vec<(String, &str, bool, &[f64])> = vec![(p.name.clone(), ink, p.dots, &c.y[..n])];
    // Never the ink of the curve itself, which goes round the same colours from one curve to the next.
    let others: Vec<&str> = ["#d0522a", "#0b8a72", "#8a3a8f", "#2b7ff5"].into_iter().filter(|c| *c != ink).take(3).collect();
    series.extend(p.over.iter().enumerate().map(|(i, (name, v))| (name.clone(), others[i % others.len()], false, &v[..v.len().min(n)])));
    for (_, colour, dots, v) in &series {
        let pts = marks(v).into_iter();
        if *dots {
            o += &pts.map(|i| format!("<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"1.6\" fill=\"{colour}\" fill-opacity=\"0.65\"/>", px(c.x[i]), py(v[i]))).collect::<String>();
        } else {
            o += &format!("<polyline points=\"{}\" fill=\"none\" stroke=\"{colour}\" stroke-width=\"1.8\" stroke-linejoin=\"round\"/>", pts.map(|i| format!("{:.1},{:.1}", px(c.x[i]), py(v[i]))).collect::<Vec<_>>().join(" "));
        }
    }
    // The key, along the top.
    let mut at = l + 6.;
    for (name, colour, dots, _) in series.iter().filter(|s| !s.0.is_empty()) {
        o += &if *dots { format!("<circle cx=\"{:.1}\" cy=\"13\" r=\"3\" fill=\"{colour}\"/>", at + 4.) } else { format!("<line x1=\"{at:.1}\" x2=\"{:.1}\" y1=\"13\" y2=\"13\" stroke=\"{colour}\" stroke-width=\"2.4\"/>", at + 14.) };
        o += &format!("<text x=\"{:.1}\" y=\"17\">{}</text>", at + 20., safe(name));
        at += 30. + name.chars().count() as f64 * 6.5;
    }
    format!("<svg viewBox=\"0 0 {W} {H}\" role=\"img\" aria-label=\"{}\">{o}</svg>", safe(&c.title))
}

/// Only a text with a word too long for its column breaks inside the word.
fn cell(class: &str, s: &str) -> String {
    let long = s.split([' ', '-']).any(|w| w.chars().count() > 18);
    // The name of a file stays on one line, if that is not the whole page.
    let whole = !s.contains(' ') && s.chars().count() <= 32;
    let class = format!("{class}{}", if whole { " r" } else if long { " w" } else { "" });
    if class.is_empty() { format!("<td>{}</td>", safe(s)) } else { format!("<td class=\"{}\">{}</td>", class.trim(), safe(s)) }
}

fn table(t: &Table) -> String {
    let numbers: Vec<bool> = (0..t.head.len()).map(|i| t.rows.iter().any(|r| matches!(r.get(i), Some(Cell::Value(..) | Cell::Shown(..)))) && !t.rows.iter().any(|r| matches!(r.get(i), Some(Cell::Text(_))))).collect();
    let class = |i: usize| if numbers.get(i) == Some(&true) { "n" } else { "" };
    let head: String = t.head.iter().enumerate().map(|(i, h)| format!("<th class=\"{}\">{}</th>", class(i), safe(h))).collect();
    let rows: String = t.rows.iter().map(|r| format!("<tr>{}</tr>", r.iter().enumerate().map(|(i, c)| match c {
        Cell::Text(s) | Cell::Shown(_, s) => cell(class(i), s),
        Cell::Value(v, u) => cell(class(i), &text(*v, u)),
        Cell::Empty => "<td></td>".into(),
    }).collect::<String>())).collect();
    let title = if t.title.is_empty() { String::new() } else { format!("<h2>{}</h2>", safe(&t.title)) };
    let whole = format!("{title}<table><thead><tr>{head}</tr></thead><tbody>{rows}</tbody></table>");
    // Too many columns for a sheet that stands: it is printed on one that lies.
    if t.head.len() > 8 { format!("<section class=\"wide\">{whole}</section>") } else { whole }
}

fn facts(v: &[(String, String)]) -> String {
    if v.is_empty() { String::new() } else { format!("<dl>{}</dl>", v.iter().map(|(n, x)| format!("<div><dt>{}</dt><dd>{}</dd></div>", safe(n), safe(x))).collect::<String>()) }
}

fn list(v: &[String]) -> String {
    if v.is_empty() { String::new() } else { format!("<ul>{}</ul>", v.iter().map(|s| format!("<li>{}</li>", safe(s))).collect::<String>()) }
}

fn class(a: &Answer) -> &'static str {
    match a { Answer::Held => "good", Answer::Crossed => "bad", Answer::NotChecked(_) => "open" }
}

fn parts(all: &[Part]) -> String {
    let mut o = String::new();
    let mut ink = 0;
    for p in all {
        match p {
            Part::Table(t) => o += &table(t),
            Part::Sheet(_) => {}
            Part::Head(h) => o += &format!("<h2>{}</h2>", safe(h)),
            Part::Item { title, about, notes } => {
                ink = 0;
                o += &format!("<h3>{}</h3><p class=\"q\">{}</p>{}", safe(title), safe(about), notes.iter().map(|n| format!("<p class=\"note\">{}</p>", safe(n))).collect::<String>());
            }
            Part::Curve(c) => {
                let aside = if c.aside.is_empty() { String::new() } else { format!(" <span>{}</span>", safe(&c.aside)) };
                let note = if c.note.is_empty() { String::new() } else { format!("<p class=\"note\">{}</p>", safe(&c.note)) };
                o += &format!("<figure><figcaption>{}{aside}</figcaption>{}{note}{}</figure>", safe(&c.title), c.plot.as_ref().map_or_else(|| drawing(c, INKS[ink % INKS.len()]), |p| plot(c, p, INKS[ink % INKS.len()])), facts(&c.facts));
                ink += 1;
            }
            Part::Facts(f) => o += &facts(f),
            Part::Text(t) => o += &format!("<p>{}</p>", safe(t)),
            Part::List(l) => o += &list(l),
            Part::Code(c) => {
                let lines: String = c.lines.iter().zip(c.first..).map(|(l, n)| {
                    let mark = c.marked == Some(n);
                    // The mark is a letter too: a page may be printed without its colours.
                    format!("<span{}>{}{n:>6}  {}</span>", if mark { " class=\"here\"" } else { "" }, if mark { "&gt;" } else { " " }, safe(&l.replace('\t', "    ")))
                }).collect::<Vec<_>>().join("\n");
                let note = if c.note.is_empty() { String::new() } else { format!("<p class=\"note\">{}</p>", safe(&c.note)) };
                o += &format!("<figure><figcaption>{}</figcaption><pre>{lines}</pre>{note}</figure>", safe(&c.title));
            }
        }
    }
    o
}

pub fn page(r: &Report) -> String {
    let n = r.verdicts.len();
    let colour = match r.worst() { Worst::NoLimits => "", Worst::Word => "word", Worst::Crossed => "bad", Worst::Open => "open", Worst::Held => "good" };
    // One limit for five files is one limit and five checks.
    let verdict = if n > 0 && r.limits > 0 && r.limits != n { format!("{} ({} limit{}, {n} checks)", r.headline(), r.limits, if r.limits == 1 { "" } else { "s" }) } else { r.headline() };
    let verdict = safe(&verdict);
    let (o, more) = match &r.brief { Some(b) => (brief(r, b), BRIEF), None => (full(r), "") };
    let who = if r.company.is_empty() { String::new() } else { format!("<p class=\"who\">{}</p>", safe(&r.company)) };
    let badge = if verdict.is_empty() { String::new() } else { format!("<p class=\"v {colour}\">{verdict}</p>") };
    format!("<!DOCTYPE html>\n<html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width\"><title>{t}</title><style>\n{CSS}{more}\n</style></head><body><header>{who}<h1>{t}</h1><p class=\"q\">{}</p>{badge}<p>{}</p></header>{o}<footer>Generated by {}. {}</footer></body></html>\n", safe(&r.date), safe(&r.summary), safe(&r.made_by), safe(&r.last_word), t = safe(&r.title))
}

/// Everything under the head of the page.
fn full(r: &Report) -> String {
    let n = r.verdicts.len();
    let mut o = String::new();
    // What was not checked stands first, for every app the same.
    let open = r.not_checked();
    if open.is_empty() {
        o += &format!("<h2>Not checked</h2><p>{}</p>", safe(&r.none_open("Nothing was left unchecked.")));
    } else {
        o += &format!("<h2>Not checked</h2><table><thead><tr><th>What</th><th>Which</th><th>Why</th></tr></thead><tbody>{}</tbody></table>", open.iter().map(|x| format!("<tr><td>{}</td><td>{}</td><td>{}</td></tr>", safe(x.kind), safe(&x.what), safe(&x.why))).collect::<String>());
    }
    // Known of the app, and not of this report: it does not make the page less than green, and it is not hidden.
    if !r.unproven.is_empty() {
        o += &format!("<h2>Readers not proven on real files</h2><table><thead><tr><th>Reader</th><th>What is not known</th></tr></thead><tbody>{}</tbody></table>", r.unproven.iter().map(|(what, why)| format!("<tr><td>{}</td><td>{}</td></tr>", safe(what), safe(why))).collect::<String>());
    }
    if n > 0 {
        let head: String = r.places.iter().map(|p| format!("<th>{}</th>", safe(p))).collect();
        o += &format!("<h2>Limits</h2><table><thead><tr>{head}<th>Measurement</th><th class=\"n\">Value</th><th>Limit</th>{}<th>Result</th></tr></thead><tbody>", if r.margins { "<th class=\"n\">Margin</th>" } else { "" });
        for v in r.sorted() {
            let place: String = (0..r.places.len()).map(|i| cell("", v.place.get(i).map_or("", String::as_str))).collect();
            let why = match v.answer.why() { "" => String::new(), w => format!("<small>{}</small>", safe(w)) };
            // The number, and small under it what stands behind it.
            let found = match v.found.split_once(", ") { Some((n, rest)) => format!("{}<small>{}</small>", safe(n), safe(rest)), None => safe(&v.found) };
            let margin = if r.margins { format!("<td class=\"n\">{}</td>", safe(&v.margin_text())) } else { String::new() };
            o += &format!("<tr>{place}{}<td class=\"n\">{found}</td><td class=\"r\">{}</td>{margin}<td><b class=\"{}\">{}</b>{why}</td></tr>", cell("", &v.what), safe(&v.range()), class(&v.answer), v.answer.word());
        }
        o += "</tbody></table>";
    }
    if !r.by_word.is_empty() {
        o += &format!("<h2>Not checked here: a person's statement</h2>{}", list(&r.by_word));
    }
    if !r.not_read.is_empty() {
        o += &format!("<h2>{}</h2>{}", r.unread(), list(&r.not_read));
    }
    if !r.aside.is_empty() {
        o += &format!("<p class=\"q\">Not used: {}.</p>", safe(&r.aside.join(", ")));
    }
    o += &parts(&r.parts);
    if !r.how.is_empty() {
        o += &format!("<h2>Method</h2>{}", list(&r.how));
    }
    if !r.settings.is_empty() {
        o += &format!("<h2>Settings</h2>{}", facts(&r.settings));
    }
    if !r.sources.is_empty() {
        o += &format!("<h2>Source files (SHA-256)</h2><table class=\"hash\"><tbody>{}</tbody></table>", r.sources.iter().map(|s| format!("<tr><td>{}</td><td>{}</td></tr>", safe(&s.name), safe(&s.sha256))).collect::<String>());
    }
    if let Some(sign) = &r.sign {
        // The page states the result. The decision is a box for a person: the app never ticks it, and a printed page is signed by hand.
        let open = r.not_checked();
        let open_list = if open.is_empty() { format!("<p><b>Not checked:</b> {}</p>", safe(&r.none_open("nothing was left unchecked."))) } else { format!("<p><b>Not checked:</b></p><ul>{}</ul>", open.iter().map(|x| format!("<li>{}</li>", safe(&x.line()))).collect::<String>()) };
        // What was found beside the limits stands right under the result: a person decides on both.
        let also = if r.also.is_empty() { String::new() } else { format!("<p><b>Also found, and not covered by a limit:</b></p>{}", list(&r.also)) };
        o += &format!("<section class=\"sign\"><h2>Go or no-go</h2><p><b>Result of the checks:</b> {}</p>{also}{}{}</section>", safe(&r.result()), open_list, decision(sign));
    }
    o
}

/// What was not checked for one reason: which limit, or what kind of thing, and where.
struct Group {
    what: String,
    noun: String,
    places: Vec<String>,
    why: String,
}

/// Everything in [`Report::not_checked`], with the same limit and the same reason in one row. No place is left out of a row.
fn groups(r: &Report) -> Vec<Group> {
    let mut all: Vec<Group> = vec![];
    let mut put = |what: String, noun: &str, place: String, why: String| match all.iter_mut().find(|g| g.what == what && g.why == why) {
        Some(g) if g.places.contains(&place) => {}
        Some(g) => g.places.push(place),
        None => all.push(Group { what, noun: noun.into(), places: vec![place], why }),
    };
    let noun = r.places.first().map_or("place".to_string(), |p| p.to_lowercase());
    for v in &r.verdicts {
        let Answer::NotChecked(why) = &v.answer else { continue };
        let of = v.place.iter().skip(1).map(String::as_str).chain([v.what.as_str()]).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
        let limit = v.range();
        put(if limit.is_empty() { of } else { format!("{of}, limit {limit}") }, &noun, v.place.first().cloned().unwrap_or_default(), why.clone());
    }
    for x in r.not_checked().into_iter().filter(|x| x.kind != "Limit") {
        let place = if x.what.is_empty() { "The whole report".into() } else { x.what };
        put(x.kind.into(), if x.kind == crate::UNREAD { "file" } else { "point" }, place, x.why);
    }
    all
}

/// The page that is handed over: what a person decides on, and no more. See [`crate::Brief`].
fn brief(r: &Report, b: &Brief) -> String {
    let mut o = parts(&r.parts);
    if !r.also.is_empty() {
        o += &format!("<h2>Also found, and not covered by a limit</h2>{}", list(&r.also));
    }
    let open = groups(r);
    if open.is_empty() {
        o += &format!("<h2>Not checked</h2><p>{}</p>", safe(&r.none_open("Nothing was left unchecked.")));
    } else {
        o += &format!("<h2>Not checked</h2><table><thead><tr><th>What</th><th>Where</th><th>Why</th></tr></thead><tbody>{}</tbody></table>", open.iter().map(|g| {
            let place = if g.places.len() > 1 { format!("{} {}s<small>{}</small>", g.places.len(), safe(&g.noun), safe(&g.places.join(", "))) } else if g.places.concat().is_empty() { format!("All {}s", safe(&g.noun)) } else { safe(&g.places.concat()) };
            format!("<tr><td>{}</td><td class=\"w\">{place}</td><td>{}</td></tr>", safe(&g.what), safe(&g.why))
        }).collect::<String>());
    }
    if !r.aside.is_empty() {
        o += &format!("<p class=\"q\">Not used: {}.</p>", safe(&r.aside.join(", ")));
    }
    if !r.unproven.is_empty() {
        o += &format!("<p class=\"q\">Not proven on real files: {}.</p>", safe(&r.unproven.iter().map(|(what, why)| format!("{what} ({why})")).collect::<Vec<_>>().join("; ")));
    }
    let passed = r.count(|a| *a == Answer::Held);
    if passed > 0 {
        o += &format!("<h2>Passed</h2><p>{}</p>", if passed == 1 { "1 check passed. It is in the full report with its value.".to_string() } else { format!("{passed} checks passed. They are in the full report, each with its value.") });
    }
    o += &parts(&b.after);
    // Written on by hand when nobody typed one. The app never says what comes next.
    o += &if b.next.is_empty() { "<h2>Next step</h2><div class=\"line\"></div>".to_string() } else { format!("<h2>Next step</h2><p>{}<small>Typed by a person.</small></p>", safe(&b.next)) };
    if let Some(sign) = &r.sign {
        o += &format!("<section class=\"sign\"><h2>Go or no-go</h2>{}</section>", decision(sign));
    }
    o
}

/// The box for the decision, which a person ticks, and the lines for those who sign.
fn decision(sign: &Sign) -> String {
    let blank = |s: &str| if s.is_empty() { "<td class=\"fill\"></td>".to_string() } else { format!("<td>{}</td>", safe(s)) };
    let boxes: String = DECISIONS.iter().map(|d| format!("<span class=\"tick\"><i></i>{}</span>", safe(d))).collect();
    format!("<div class=\"decide\"><p><b>Decision</b> <small>filled in by a person</small></p><p>{boxes}</p><p>Reason</p><div class=\"line\"></div><div class=\"line\"></div></div><h2>Signatures</h2><table class=\"signers\"><thead><tr><th>Role</th><th>Name</th><th>Signature</th><th>Date</th></tr></thead><tbody>{}</tbody></table>", sign.signers.iter().map(|x| format!("<tr><td>{}</td>{}<td class=\"fill\"></td>{}</tr>", safe(&x.role), blank(&x.name), blank(&x.date))).collect::<String>())
}

/// Beside [`CSS`] on the page that is handed over: closer lines, so that a usual day fits one sheet, and a line of its own for
/// each line in a cell.
const BRIEF: &str = "h2{font-size:15px;margin:22px 0 6px}td{white-space:pre-line}th,td{padding:5px 12px 5px 10px}.line{height:26px}.signers td{height:30px}.decide{padding:2px 14px}.decide p{margin:6px 0}footer{margin:24px 0}@media print{body{font-size:10.5px;line-height:1.4}h1{font-size:20px}h2{font-size:12.5px;margin:12px 0 4px}p,ul{margin:3px 0}small{font-size:9.5px}.v{font-size:12px;margin:8px 0 0;padding:4px 12px}th,td{padding:3px 8px}.line{height:20px}.signers td{height:24px}footer{margin:10px 0 0}}";

/// The look of a saved report: the apps' calm style (crates/kit/tokens.json), no borders: a grey head, faint rows, soft fills.
pub const CSS: &str = ".decide{margin:10px 0 0;padding:6px 16px;background:#f3f3f3;border-radius:12px}.tick{display:inline-block;margin-right:28px}.tick i{display:inline-block;width:14px;height:14px;box-shadow:inset 0 0 0 1.5px #1a1a1a;border-radius:3px;margin-right:8px;vertical-align:-2px;background:#fff}.line,.signers td.fill{background-image:linear-gradient(#1a1a1a,#1a1a1a);background-size:100% 1px;background-position:bottom;background-repeat:no-repeat;-webkit-print-color-adjust:exact;print-color-adjust:exact}.line{height:30px}.signers td{height:38px}body{font:14px/1.55 Geist,system-ui,sans-serif;color:#1a1a1a;background:#fafafa;max-width:880px;margin:48px auto;padding:0 28px}h1{font-size:28px;line-height:1.15;font-weight:600;letter-spacing:-0.02em;margin:0}h2{font-size:18px;font-weight:600;margin:40px 0 12px}h3{font-size:15px;font-weight:600;margin:28px 0 0}.who{font-weight:600;margin:0 0 6px}.q,small,footer,figcaption span{color:#6b6b6b}.q{margin:4px 0 0}.v{display:inline-block;font-weight:600;font-size:15px;margin:18px 0 0;padding:7px 16px;border-radius:999px}b.good,.v.good{color:#0a6e43}b.bad,.v.bad{color:#b01f33}b.open,.v.open{color:#7f4d00}.v.good{background:#e6f3e4}.v.bad{background:#fbe9e5}.v.open{background:#fbf0d3}.v.word{background:#efefef}table{width:100%;border-collapse:separate;border-spacing:0}th{text-align:left;font-weight:500;font-size:12px;color:#5c5c5c;background:#efefef}th:first-child{border-radius:8px 0 0 8px}th:last-child{border-radius:0 8px 8px 0}th,td{padding:8px 14px 8px 12px;vertical-align:top}tbody tr:nth-child(even) td{background:#f3f3f3}tbody tr:nth-child(even) td:first-child{border-radius:8px 0 0 8px}tbody tr:nth-child(even) td:last-child{border-radius:0 8px 8px 0}.w,.hash td{overflow-wrap:anywhere}.r{white-space:nowrap}.n{text-align:right;padding-right:22px;font-variant-numeric:tabular-nums;white-space:nowrap}small{display:block;font-size:12px;white-space:normal}pre{font:12px/1.55 'Geist Mono',ui-monospace,Menlo,Consolas,monospace;white-space:pre-wrap;overflow-wrap:anywhere;margin:10px 0;padding:12px 16px;background:#efefef;border-radius:12px}pre .here{font-weight:700;background:#fbf0d3;-webkit-print-color-adjust:exact;print-color-adjust:exact}figure{margin:16px 0 0}figcaption{font-weight:600}figcaption span{font-weight:400}svg text{font:11px Geist,system-ui,sans-serif;fill:#6b6b6b}svg .axis{font-weight:600;fill:#1a1a1a}svg{box-sizing:border-box;display:block;width:100%;height:auto;background:#fff;border-radius:16px;margin:6px 0 10px;box-shadow:0 4px 16px rgba(0,0,0,0.07)}dl{display:flex;flex-wrap:wrap;gap:8px 24px;margin:0}dt{font-size:12px;color:#6b6b6b}dd{margin:0;font-weight:600;font-variant-numeric:tabular-nums}.note{color:#7f4d00;margin:4px 0}.hash td{font:11px/1.5 'Geist Mono',ui-monospace,monospace}footer{margin:48px 0;padding-top:4px}td b{white-space:nowrap}@page{margin:12mm}@page lying{size:landscape;margin:12mm}@media print{.sign{break-inside:avoid}.wide{page:lying}thead{display:table-header-group}.wide table{font-size:11px}.wide th,.wide td{padding-right:7px}body{margin:0;max-width:none;padding:0;font-size:12px;background:#fff}svg{box-shadow:none}th,td{padding-right:10px}small{font-size:11px}figure,tr{break-inside:avoid}h2,h3,.q{break-after:avoid}}@media (max-width:600px){table{display:block;overflow-x:auto}}";
