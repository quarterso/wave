//! `wave pack PLAN.txt --to report.html` (rows 142, 144 and 146): the design report, the design review pack and the handover to production, each one page
//! made from the answers of Wave's own commands: requirements with their results and margins, lens data, spot, MTF, tolerances, stray light, drawings,
//! tests, figures, and everything that is still open.
//!
//! The plan names sections and the command of each one. The commands are run again every time, so a number on the page is never older than its files,
//! and the SHA-256 of every file that was read stands at the end. What a kind of pack needs and the plan does not have is an open item. The
//! sections that work on the lens have to work on the same lens.

use std::collections::BTreeMap;
use std::path::Path;

use super::cmd::*;
use super::Outcome;

pub const HELP: &str = "\
wave pack: a design report, a design review pack or a handover to production, on one page

usage:
  wave pack PLAN.txt [--to report.html] [--json]

PLAN.txt, one thing on each line (# starts a comment), files beside it:
  kind design report                         or: design review, production handover
  title Relay lens, revision C
  text Purpose: one paragraph in your words
  section Requirements: check spec.csv measured.csv
  section Lens data: prescription lens.csv
  section Spot: rays lens.csv index.csv, wavelength 587.6 nm, beam 10 mm, field 0 deg, focus best, spot rms <= 20 um
  figure Layout of the lens: layout.png      a PNG or JPEG, put into the page
  open Coating supplier: not chosen yet      an open item of your own
A section is any command of Wave that only reads. Names of files have no spaces. What each kind needs:
  design report         requirements against results (check), lens data (prescription)
  design review         lens data (prescription), spot (rays), MTF (check with an mtf line, edge, nyquist, or merit with geometric mtf), tolerances (tolerate),
                        stray light (ghosts, glare or exclusion)
  production handover   lens data (prescription), drawing (iso), drawing against design (reconcile), tolerance list (tolerances), test (check)
The page has the requirements with results and margins first, then each section with its whole answer, the figures, the open items and the files with their
SHA-256. Open items are what failed, what was not checked, what a kind needs and does not have, sections about another lens, and your own.

exit codes: 0 everything holds and nothing is open, 2 a plan that cannot be read, 3 something failed, 5 something is open
";

/// What a kind needs: the name for a reader, and the commands that give it.
type Need = (&'static str, &'static [&'static str]);

const REPORT: &[Need] = &[("requirements against results", &["check"]), ("lens data", &["prescription"])];
const REVIEW: &[Need] = &[("lens data", &["prescription"]), ("spot", &["rays"]), ("MTF", &["edge", "nyquist", "check", "merit"]), ("tolerances", &["tolerate"]), ("stray light", &["ghosts", "glare", "exclusion"])];
const HANDOVER: &[Need] = &[("lens data", &["prescription"]), ("drawing", &["iso"]), ("drawing against design", &["reconcile"]), ("tolerance list", &["tolerances"]), ("test", &["check"])];

/// Commands that write, search or call others have no place in a report.
const NOT_HERE: [&str; 6] = ["pack", "history", "optimize", "start", "calc", "multilayer"];

/// Commands on a prescription, and the place of its file among their words.
const ON_LENS: [(&str, usize); 10] = [("configs", 1), ("prescription", 1), ("rays", 1), ("merit", 1), ("ghosts", 1), ("glass-swap", 1), ("tolerances", 1), ("quote", 1), ("tolerate", 2), ("reconcile", 2)];

struct Section {
    name: String,
    command: String,
    verb: String,
    answer: Outcome,
    /// Result word, and what stands after it.
    rows: Vec<(V, String)>,
}

struct Figure {
    caption: String,
    data: String,
}

fn safe(s: &str) -> String {
    s.chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\t')).collect::<String>().replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

pub fn base64(b: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(b.len() / 3 * 4 + 4);
    for c in b.chunks(3) {
        let n = u32::from(c[0]) << 16 | u32::from(*c.get(1).unwrap_or(&0)) << 8 | u32::from(*c.get(2).unwrap_or(&0));
        for i in 0..4 {
            out.push(if i <= c.len() { A[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    out
}

/// The result lines of an answer.
fn rows(out: &str) -> Vec<(V, String)> {
    let mut all = vec![];
    for l in out.lines() {
        for v in [V::Pass, V::Fail, V::NotChecked] {
            if let Some(rest) = l.strip_prefix(v.word()).filter(|r| r.starts_with(' ')) {
                all.push((v, rest.trim().to_string()));
            }
        }
    }
    all
}

pub fn run(args: &[String]) -> Outcome {
    answered(HELP, args, work)
}

fn work(args: &[String]) -> Result<Outcome, String> {
    let (to, words) = take_to(args, ".html")?;
    let cli = parse("pack", &words, 1)?;
    if let Some(l) = cli.lines.first() {
        return Err(format!("\"{l}\" is not read by pack; everything stands in the plan"));
    }
    let path = &cli.files[0];
    let plan = read_text(path)?;
    let folder = Path::new(path).parent().unwrap_or(Path::new(""));
    let (mut kind, mut title): (Option<(&str, &[Need])>, Option<String>) = (None, None);
    let (mut texts, mut own): (Vec<(String, String)>, Vec<(String, String)>) = (vec![], vec![]);
    let mut sections: Vec<Section> = vec![];
    let mut figures: Vec<Figure> = vec![];
    // Every file that was read, and its sum.
    let mut files: BTreeMap<String, String> = BTreeMap::new();
    let mut lenses: Vec<(String, String)> = vec![];
    let sum = |file: &Path| {
        super::opened::note(file);
        quarter_report::sha256_file(file).map_err(|e| format!("{}: {e}", file.display()))
    };
    for (i, line) in plan.trim_start_matches('\u{feff}').lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || super::is_comment(line) {
            continue;
        }
        let wrong = |why: &str| format!("{path}: line {}: {why}", i + 1);
        let (word, rest) = line.split_once(' ').ok_or_else(|| wrong("a line is kind, title, text, section, figure or open, and what belongs to it"))?;
        let rest = rest.trim();
        match word.to_lowercase().as_str() {
            "kind" => {
                let k: (&str, &[Need]) = match rest.to_lowercase().as_str() {
                    "design report" => ("Design report", REPORT),
                    "design review" => ("Design review", REVIEW),
                    "production handover" => ("Handover to production", HANDOVER),
                    _ => return Err(wrong("the kind is design report, design review or production handover")),
                };
                if kind.replace(k).is_some() {
                    return Err(wrong("the kind is given twice"));
                }
                continue;
            }
            "title" => {
                if title.replace(rest.to_string()).is_some() {
                    return Err(wrong("the title is given twice"));
                }
                continue;
            }
            _ => {}
        }
        let (name, tail) = rest.split_once(':').map(|(a, b)| (a.trim(), b.trim())).filter(|(a, b)| !a.is_empty() && !b.is_empty()).ok_or_else(|| wrong("a name, a colon and what belongs to it are needed"))?;
        match word.to_lowercase().as_str() {
            "text" => texts.push((name.to_string(), tail.to_string())),
            "open" => own.push((name.to_string(), tail.to_string())),
            "figure" => {
                let file = quarter_engine::reach::beside(folder, tail);
                super::opened::note(&file);
                let b = quarter_report::read_file(&file, 20 << 20).map_err(|e| wrong(&format!("{tail}: {e}")))?;
                let what = if b.starts_with(b"\x89PNG\r\n\x1a\n") {
                    "image/png"
                } else if b.starts_with(b"\xff\xd8\xff") {
                    "image/jpeg"
                } else {
                    return Err(wrong(&format!("{tail} is no PNG and no JPEG")));
                };
                files.insert(tail.to_string(), sum(&file)?);
                figures.push(Figure { caption: name.to_string(), data: format!("data:{what};base64,{}", base64(&b)) });
            }
            "section" => {
                let mut call: Vec<String> = vec![];
                for w in tail.split_whitespace() {
                    let bare = w.trim_end_matches(',');
                    let file = quarter_engine::reach::beside(folder, bare);
                    // An edge can name a folder with one picture of each unit. It lies beside the plan like every file, and is looked for nowhere
                    // else: a folder of the same name where the program was started has other pictures.
                    let edge = call.len() == 1 && call[0].trim_end_matches(',').eq_ignore_ascii_case("edge");
                    if edge && file.is_dir() {
                        let bad = |e: std::io::Error| format!("{}: {e}", file.display());
                        for e in std::fs::read_dir(&file).map_err(bad)? {
                            let e = e.map_err(bad)?;
                            let name = e.file_name().to_string_lossy().into_owned();
                            if !name.starts_with('.') && super::picture::named(&name) && e.path().is_file() {
                                files.insert(format!("{bare}/{name}"), sum(&e.path())?);
                            }
                        }
                        call.push(format!("{}{}", file.to_string_lossy(), &w[bare.len()..]));
                    } else if bare.contains('.') && file.is_file() {
                        files.insert(bare.to_string(), sum(&file)?);
                        call.push(format!("{}{}", file.to_string_lossy(), &w[bare.len()..]));
                    } else if edge {
                        call.push(format!("{}{}", file.to_string_lossy(), &w[bare.len()..]));
                    } else {
                        call.push(w.to_string());
                    }
                }
                let verb = call[0].trim_end_matches(',').to_lowercase();
                if NOT_HERE.contains(&verb.as_str()) || call.iter().any(|w| w.starts_with("--")) {
                    return Err(wrong("a section is a command that only reads: no options, and not pack, history, optimize, start, calc or multilayer"));
                }
                call[0] = verb.clone();
                if let Some(w) = ON_LENS.iter().find(|x| x.0 == verb).and_then(|x| call.get(x.1)) {
                    let file = Path::new(w.trim_end_matches(','));
                    if file.is_file() {
                        lenses.push((name.to_string(), sum(file)?));
                    }
                }
                let answer = super::run(&call);
                let rows = rows(&answer.stdout);
                sections.push(Section { name: name.to_string(), command: tail.to_string(), verb, answer, rows });
            }
            _ => return Err(wrong("a line is kind, title, text, section, figure or open")),
        }
    }
    let (Some((kind, needs)), Some(title)) = (kind, title) else { return Err(format!("{path}: the plan needs a kind and a title")) };
    if sections.is_empty() {
        return Err(format!("{path}: the plan has no section"));
    }
    // What is open: the name, and why. A FAIL is told apart.
    let mut items: Vec<Item> = vec![];
    for s in &sections {
        let count = |v: V| s.rows.iter().filter(|r| r.0 == v).count();
        let (p, f, n) = (count(V::Pass), count(V::Fail), count(V::NotChecked));
        items.push(match s.answer.code {
            // An answer that ends well can still hold a line that does not: the line counts.
            0 if f > 0 => Item::new(&s.name, V::Fail, format!("{f} fail, {n} not checked, {p} hold")),
            0 if n > 0 => Item::nc(&s.name, format!("{n} not checked, {p} hold")),
            0 if p == 0 => Item::tagged("Shown", &s.name, V::Pass, "worked out; the section holds nothing against a limit".into()),
            0 => Item::new(&s.name, V::Pass, format!("{p} hold")),
            3 => Item::new(&s.name, V::Fail, format!("{f} fail, {n} not checked, {p} hold")),
            5 => Item::nc(&s.name, if n == 0 { s.answer.stderr.trim().to_string() } else { format!("{n} not checked, {p} hold") }),
            _ => Item::nc(&s.name, format!("the command did not run: {}", s.answer.stderr.trim())),
        });
    }
    for (what, verbs) in needs {
        let there = sections.iter().any(|s| {
            // For the MTF a check or a merit counts only when it speaks of it.
            verbs.contains(&s.verb.as_str()) && s.answer.code != 2 && (*what != "MTF" || !["check", "merit"].contains(&s.verb.as_str()) || s.answer.stdout.to_lowercase().contains("mtf"))
        });
        if !there {
            items.push(Item::nc(what, format!("a {} needs it, and no section gives it ({})", kind.to_lowercase(), verbs.join(", "))));
        }
    }
    if let Some(other) = lenses.iter().find(|l| l.1 != lenses[0].1) {
        items.push(Item::nc("one lens", format!("the sections {} and {} work on different lens files", lenses[0].0, other.0)));
    }
    for (name, why) in &own {
        items.push(Item::nc(name, why.clone()));
    }
    if !plan.ends_with('\n') {
        items.push(lost("sections"));
    }
    let mut notes = vec![format!("{} files were read, {} figures.", files.len(), figures.len())];
    if let Some(p) = to {
        write_new(&p, &page(kind, &title, &texts, &sections, &figures, &files, &items))?;
        notes.push(format!("Written to {p}."));
    }
    Ok(finish(&format!("{kind}: {title}."), &notes, &items, cli.json))
}

fn page(kind: &str, title: &str, texts: &[(String, String)], sections: &[Section], figures: &[Figure], files: &BTreeMap<String, String>, items: &[Item]) -> String {
    let class = |v: V| match v {
        V::Pass => "p",
        V::Fail => "f",
        V::NotChecked => "n",
    };
    let mut o = format!(
        "<!doctype html>\n<html lang=\"en\"><head><meta charset=\"utf-8\"><title>{0}</title><style>\nbody{{font:14px/1.5 system-ui,sans-serif;color:#1c2430;max-width:960px;margin:32px auto;padding:0 16px}}\nh1{{font-size:26px;margin:0}}h2{{font-size:18px;margin:32px 0 8px}}\ntable{{border-collapse:collapse;width:100%}}td,th{{text-align:left;vertical-align:top;padding:4px 8px;border-bottom:1px solid #dde3ea}}\npre{{background:#f5f7fa;padding:12px;white-space:pre-wrap;overflow-wrap:anywhere}}img{{max-width:100%}}code{{overflow-wrap:anywhere}}\n.p{{color:#0b7a4b}}.f{{color:#c22a3d;font-weight:600}}.n{{color:#8a6100;font-weight:600}}\n</style></head><body>\n<h1>{0}</h1>\n<p>{1}, {2}</p>\n",
        safe(title),
        safe(kind),
        quarter_report::today()
    );
    for (name, words) in texts {
        o.push_str(&format!("<h2>{}</h2>\n<p>{}</p>\n", safe(name), safe(words)));
    }
    o.push_str("<h2>Requirements, results and margins</h2>\n<table><tr><th>Section</th><th>Result</th><th>Requirement, what was found, and the limit or margin</th></tr>\n");
    for s in sections {
        for (v, text) in &s.rows {
            o.push_str(&format!("<tr><td>{}</td><td class=\"{}\">{}</td><td>{}</td></tr>\n", safe(&s.name), class(*v), v.word(), safe(text)));
        }
    }
    o.push_str("</table>\n<h2>Open items</h2>\n");
    let mut open: Vec<(V, String, String)> = vec![];
    for s in sections {
        open.extend(s.rows.iter().filter(|r| r.0 != V::Pass).map(|r| (r.0, s.name.clone(), r.1.clone())));
    }
    // The line of a section only repeats its rows, unless it has none.
    let told = |i: &Item| sections.iter().any(|s| s.name == i.what && s.rows.iter().any(|r| r.0 != V::Pass));
    open.extend(items.iter().filter(|i| i.v != V::Pass && !told(i)).map(|i| (i.v, i.what.clone(), i.text.clone())));
    if open.is_empty() {
        o.push_str("<p>Nothing is open.</p>\n");
    } else {
        o.push_str("<table><tr><th>Where</th><th>Result</th><th>What</th></tr>\n");
        for (v, name, text) in &open {
            o.push_str(&format!("<tr><td>{}</td><td class=\"{}\">{}</td><td>{}</td></tr>\n", safe(name), class(*v), v.word(), safe(text)));
        }
        o.push_str("</table>\n");
    }
    for s in sections {
        o.push_str(&format!("<h2>{}</h2>\n<p><code>wave {}</code></p>\n<pre>{}{}</pre>\n", safe(&s.name), safe(&s.command), safe(&s.answer.stdout), safe(&s.answer.stderr)));
    }
    if !figures.is_empty() {
        o.push_str("<h2>Figures</h2>\n<ol>\n");
        for (i, f) in figures.iter().enumerate() {
            o.push_str(&format!("<li><a href=\"#figure-{}\">{}</a></li>\n", i + 1, safe(&f.caption)));
        }
        o.push_str("</ol>\n");
        for (i, f) in figures.iter().enumerate() {
            o.push_str(&format!("<figure id=\"figure-{0}\"><img src=\"{1}\" alt=\"{2}\"><figcaption>Figure {0}. {2}</figcaption></figure>\n", i + 1, f.data, safe(&f.caption)));
        }
    }
    o.push_str("<h2>Files</h2>\n<table><tr><th>File</th><th>SHA-256</th></tr>\n");
    for (name, sum) in files {
        o.push_str(&format!("<tr><td>{}</td><td><code>{sum}</code></td></tr>\n", safe(name)));
    }
    o.push_str(&format!("</table>\n<p>Made by Wave {}. The numbers are only as good as the files.</p>\n</body></html>\n", env!("CARGO_PKG_VERSION")));
    o
}
