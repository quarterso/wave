//! `wave trace SPEC.csv RESULTS.csv, spec lines 12, results 15` (row 143): requirements traceability. Each line of a spec to a result and to the test that made it.
//!
//! SPEC.csv: a heading with `id` (the name of the line, written once) and optionally `requirement` (the words, shown in the answer) and `date` (when the line was
//! last changed, yyyy-mm-dd). RESULTS.csv: `id` (the spec line it answers), `result` (pass, fail, skipped or blocked), `date` (yyyy-mm-dd) and `test` (the test or the
//! run that made it). Dates are real calendar dates (a 30 February is refused). When SPEC.csv has no date column, `spec date 2026-12-01` is typed for the whole spec;
//! with both, or with neither, the file is refused: nothing is assumed. `spec lines N` and `results M` are typed and must be the numbers of rows: a file that lost a row
//! is refused.
//! WHAT IS TOLD, line by line: no result for the line (Not checked); the latest result is a fail (FAIL; two results on the latest day, one fail and one pass, are a
//! fail); the latest result is skipped or blocked (Not checked: it did not run); the latest result is older than the line (dated before it: Not checked, the line
//! changed after it was tested); the latest result names no test (Not checked: it cannot be repeated); and a result for an id that no spec line has. A line passes
//! only when its latest result is a pass, is dated on or after the line, and names a test. A fail stays until the same named test passes on a later day, or the line is revised after it and then passes; an answered one is told, not hidden.

use super::cmd::*;
use super::tab;
use super::{fmt, number_and_unit, Outcome};

pub const HELP: &str = "\
wave trace: which line of the spec has a result, a test, and a result that is not old

usage:
  wave trace SPEC.csv RESULTS.csv, spec lines 12, results 15 [, spec date 2026-12-01] [--json]

SPEC.csv (made-up example):                    RESULTS.csv:
  id,requirement,date                            id,result,date,test
  REQ-1,MTF at 30 lp/mm is 0.35 or more,2026-12-01   REQ-1,pass,2026-12-05,T-17
  REQ-2,Eyebox is 10 mm wide,2026-12-03          REQ-2,fail,2026-12-06,T-18
id is the name of the line (it stands once). requirement is optional text. date is when the line was last changed (yyyy-mm-dd); without a date column, give
spec date 2026-12-01 for the whole spec (both, or neither, is refused). result is pass, fail, skipped or blocked; test names the test or run (a blank is told).
spec lines 12 and results 15 are the numbers of rows and are typed, so that a file that lost a row is refused.
The answer begins with GO or NO GO, so SPEC.csv can be a prototype test plan: GO only when every line has a current pass with a named test, no
result is without a line and neither file may be cut.
What is told, for each line: PASS only when the latest result is a pass, dated on or after the line, with a test named. FAIL when the latest result (or one of two
on the latest day) is a fail. Not checked: no result, a skipped or blocked one, a result dated before the line (old), a result with no test,
a named test that was skipped or blocked since the line was changed and has not passed since. Also told: a result
for an id that has no line in the spec. An earlier fail is shown, not hidden, and stays a FAIL until the same named test passes on a later day, or the line is revised after it and then passes.

exit codes: 0 every line passes, 2 a file or a line that cannot be read, 3 a line fails, 5 something is not traced
";

/// A calendar date as (year, month, day), or None.
fn date(s: &str) -> Option<(i32, u32, u32)> {
    let p: Vec<&str> = s.split('-').collect();
    if p.len() != 3 || p[0].len() != 4 || p[1].len() != 2 || p[2].len() != 2 || !p.iter().all(|x| x.bytes().all(|b| b.is_ascii_digit())) {
        return None;
    }
    let (y, m, d): (i32, u32, u32) = (p[0].parse().ok()?, p[1].parse().ok()?, p[2].parse().ok()?);
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let dm = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if leap {
                29
            } else {
                28
            }
        }
        _ => return None,
    };
    if y < 1900 || d < 1 || d > dm {
        return None;
    }
    Some((y, m, d))
}

struct Line {
    n: usize,
    id: String,
    text: String,
    date: Option<(i32, u32, u32)>,
    date_s: String,
}

struct Res {
    n: usize,
    id: String,
    result: String,
    date: (i32, u32, u32),
    date_s: String,
    test: String,
}

fn read_spec(name: &str, text: &str) -> Result<(Vec<Line>, bool, bool), String> {
    let t = tab::read(name, text)?;
    tab::only(name, &t.head, &["id", "requirement", "date"])?;
    let ii = tab::need(name, &t.head, "id", "the name of each line")?;
    let (ri, di) = (tab::find(&t.head, "requirement"), tab::find(&t.head, "date"));
    if t.rows.is_empty() {
        return Err(format!("{name}: no spec lines"));
    }
    let mut out: Vec<Line> = vec![];
    for (n, cs) in &t.rows {
        let id = cs[ii].clone();
        if id.is_empty() {
            return Err(format!("{name}: line {n}: a spec line has no id"));
        }
        if let Some(p) = out.iter().find(|l| l.id == id) {
            return Err(format!("{name}: line {n}: the id {id} stands twice (also on line {})", p.n));
        }
        let (d, ds) = match di {
            Some(i) => (Some(date(&cs[i]).ok_or_else(|| format!("{name}: line {n}: \"{}\" is not a date, written yyyy-mm-dd (a blank date is never filled in)", cs[i]))?), cs[i].clone()),
            None => (None, String::new()),
        };
        out.push(Line { n: *n, id, text: ri.map_or(String::new(), |i| cs[i].clone()), date: d, date_s: ds });
    }
    Ok((out, t.dropped, di.is_some()))
}

fn read_results(name: &str, text: &str) -> Result<(Vec<Res>, bool), String> {
    let t = tab::read(name, text)?;
    tab::only(name, &t.head, &["id", "result", "date", "test"])?;
    let ii = tab::need(name, &t.head, "id", "the spec line that the result answers")?;
    let ri = tab::need(name, &t.head, "result", "pass, fail, skipped or blocked")?;
    let di = tab::need(name, &t.head, "date", "yyyy-mm-dd")?;
    let ti = tab::need(name, &t.head, "test", "the test or run that made the result (a cell may be blank, and is told)")?;
    let mut out = vec![];
    for (n, cs) in &t.rows {
        if cs[ii].is_empty() {
            return Err(format!("{name}: line {n}: a result has no id"));
        }
        let r = cs[ri].to_lowercase();
        if !["pass", "fail", "skipped", "blocked"].contains(&r.as_str()) {
            return Err(format!("{name}: line {n}: the result \"{}\" is pass, fail, skipped or blocked", cs[ri]));
        }
        let d = date(&cs[di]).ok_or_else(|| format!("{name}: line {n}: \"{}\" is not a date, written yyyy-mm-dd", cs[di]))?;
        out.push(Res { n: *n, id: cs[ii].clone(), result: r, date: d, date_s: cs[di].clone(), test: cs[ti].clone() });
    }
    Ok((out, t.dropped))
}

pub fn run(args: &[String]) -> Outcome {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        return Outcome { stdout: HELP.into(), ..Outcome::default() };
    }
    let cli = match parse("trace", args, 2) {
        Ok(c) => c,
        Err(e) => return bad(&e),
    };
    if cli.lines.len() != 1 {
        return bad("trace needs one line after the two files: spec lines 12, results 15; see: wave trace --help");
    }
    let (mut ns, mut nr, mut sdate): (Option<f64>, Option<f64>, Option<((i32, u32, u32), String)>) = (None, None, None);
    for c in cells(&cli.lines[0]) {
        let low = c.to_lowercase();
        let r: Result<(), String> = (|| {
            let count = |w: &str, slot: &mut Option<f64>| -> Result<(), String> {
                let (v, u) = number_and_unit(&c[w.len()..]).ok_or_else(|| format!("\"{c}\": {w} needs a number"))?;
                if !(u.is_empty() && v.fract() == 0. && (0. ..=1_000_000.).contains(&v)) {
                    return Err(format!("\"{c}\": {w} is the whole number of rows of the file"));
                }
                if slot.replace(v).is_some() {
                    return Err(format!("{w} is given twice"));
                }
                Ok(())
            };
            if low.starts_with("spec lines") {
                count("spec lines", &mut ns)
            } else if low.starts_with("results") {
                count("results", &mut nr)
            } else if low.starts_with("spec date") {
                let w = c["spec date".len()..].trim();
                let d = date(w).ok_or_else(|| format!("\"{c}\": the spec date is written yyyy-mm-dd, a real date"))?;
                if sdate.replace((d, w.to_string())).is_some() {
                    return Err("spec date is given twice".into());
                }
                Ok(())
            } else {
                Err(format!("\"{c}\" is not an input of trace: spec lines N, results N, spec date yyyy-mm-dd"))
            }
        })();
        if let Err(e) = r {
            return bad(&e);
        }
    }
    let (Some(ns), Some(nr)) = (ns, nr) else { return bad("trace needs spec lines N and results N, the numbers of rows of the two files, so that a file that lost a row is found") };
    let (sp, rp) = (cli.files[0].clone(), cli.files[1].clone());
    let (st, rt) = match (read_text(&sp), read_text(&rp)) {
        (Ok(a), Ok(b)) => (a, b),
        (Err(e), _) | (_, Err(e)) => return bad(&e),
    };
    let (lines, sdrop, has_date) = match read_spec(&sp, &st) {
        Ok(x) => x,
        Err(e) => return bad(&e),
    };
    let (results, rdrop) = match read_results(&rp, &rt) {
        Ok(x) => x,
        Err(e) => return bad(&e),
    };
    if has_date && sdate.is_some() {
        return bad(&format!("{sp} has a date column and spec date was typed too: use one of them"));
    }
    if !has_date && sdate.is_none() {
        return bad(&format!("{sp} has no date column and no spec date was typed: the age of a result cannot be told, and it is never assumed (spec date 2026-12-01)"));
    }
    if lines.len() as f64 != ns {
        return bad(&format!("{sp}: the file has {} spec lines and spec lines {} was typed: a row is missing or too many (a cut file is never passed)", lines.len(), fmt(ns)));
    }
    if results.len() as f64 != nr {
        return bad(&format!("{rp}: the file has {} results and results {} was typed: a row is missing or too many (a cut file is never passed)", results.len(), fmt(nr)));
    }
    let mut items: Vec<Item> = vec![];
    let (mut ok, mut failed, mut none, mut old, mut notest, mut skipped) = (0, 0, 0, 0, 0, 0);
    for l in &lines {
        let (sd, sds) = match (&l.date, &sdate) {
            (Some(d), _) => (*d, l.date_s.clone()),
            (None, Some((d, s))) => (*d, s.clone()),
            _ => return bad("internal: no date"),
        };
        let words = if l.text.is_empty() { String::new() } else { format!(" ({})", l.text) };
        let mine: Vec<&Res> = results.iter().filter(|r| r.id == l.id).collect();
        let Some(last) = mine.iter().map(|r| r.date).max() else {
            none += 1;
            items.push(Item::nc(&format!("{}{words}", l.id), "no result: nothing says that this line was tested".into()));
            continue;
        };
        let latest: Vec<&&Res> = mine.iter().filter(|r| r.date == last).collect();
        let ds = &latest[0].date_s;
        let earlier_fail = mine.iter().filter(|r| r.date < last && r.result == "fail").count();
        let hist = if earlier_fail > 0 { format!("; {earlier_fail} earlier result(s) failed and a later one followed") } else { String::new() };
        let tests = latest.iter().map(|r| if r.test.is_empty() { "(no test)".to_string() } else { r.test.clone() }).collect::<Vec<_>>().join(", ");
        let what = format!("{}{words}", l.id);
        // A fail is answered by a later named pass: of the same test, or of the line as revised after the fail. Without a
        // revision, a pass of a different test says nothing of it.
        let answered = |f: &Res| mine.iter().any(|p| p.result == "pass" && !p.test.is_empty() && p.date > f.date && (p.test == f.test || (f.date < sd && p.date >= sd)));
        // The same for a test that was skipped or blocked since the line was last changed: only its own pass answers it. One of an earlier day
        // without a name is taken as the test that passed later.
        let unanswered = |s: &Res| ["skipped", "blocked"].contains(&s.result.as_str()) && s.date >= sd && (s.date == last || !s.test.is_empty()) && !mine.iter().any(|p| p.result == "pass" && !p.test.is_empty() && p.date >= s.date && p.test == s.test);
        let open_fail = mine.iter().filter(|f| f.result == "fail" && !answered(f)).max_by_key(|f| f.date);
        if let Some(f) = open_fail.filter(|_| !latest.iter().any(|r| r.result == "fail")) {
            failed += 1;
            let test = if f.test.is_empty() { "(no test)" } else { f.test.as_str() };
            items.push(Item::new(&what, V::Fail, format!("test {test} failed on {} and no later pass of that test follows; a pass of a different test does not answer it", f.date_s)));
        } else if latest.iter().any(|r| r.result == "fail") {
            failed += 1;
            items.push(Item::new(&what, V::Fail, format!("the latest result is a fail, dated {ds}, test {tests}{}{}", if latest.iter().any(|r| r.result == "pass") { " (another result of the same day passed: a fail counts)" } else { "" }, if last < sd { format!("; it is also dated before the line ({sds}), so the line has changed since") } else { String::new() })));
        } else if last < sd {
            old += 1;
            items.push(Item::nc(&what, format!("old: the latest result ({} on {ds}, test {tests}) is dated before the line ({sds}); the line changed after it was tested", latest[0].result)));
        } else if latest.iter().all(|r| r.result != "pass") {
            skipped += 1;
            items.push(Item::nc(&what, format!("the latest result is {} ({ds}, test {tests}): it did not run to an answer", latest[0].result)));
        } else if latest.iter().filter(|r| r.result == "pass").all(|r| r.test.is_empty()) {
            notest += 1;
            items.push(Item::nc(&what, format!("a pass dated {ds} names no test: it cannot be repeated or checked")));
        } else if let Some(o) = mine.iter().find(|r| unanswered(r)) {
            // One test of the line passed and another one never ran to an answer: half of the line is not shown.
            skipped += 1;
            let test = if o.test.is_empty() { "(no test)" } else { o.test.as_str() };
            items.push(Item::nc(&what, format!("test {test} of {} is {}: it did not run to an answer, and the pass of another test does not stand in for it", o.date_s, o.result)));
        } else {
            ok += 1;
            items.push(Item::new(&what, V::Pass, format!("pass on {ds}, test {tests}; the line is dated {sds}{hist}")));
        }
    }
    let mut orphans = 0;
    for r in &results {
        if !lines.iter().any(|l| l.id == r.id) {
            orphans += 1;
            items.push(Item::nc(&format!("result for {}", r.id), format!("line {} of the results: this id has no line in the spec ({} on {}, test {})", r.n, r.result, r.date_s, if r.test.is_empty() { "(no test)" } else { r.test.as_str() })));
        }
    }
    items.insert(
        0,
        Item::tagged("INFO", "coverage", V::Pass, format!("{} spec lines: {ok} traced, {failed} failed, {none} without a result, {old} old, {notest} without a test, {skipped} skipped or blocked; {orphans} result(s) without a line", lines.len())),
    );
    if sdrop {
        items.push(lost("spec lines"));
    }
    if rdrop {
        items.push(lost("results"));
    }
    // One answer for the whole plan. It carries no verdict of its own: the exit code comes from the lines.
    let open = items.iter().filter(|i| i.v != V::Pass).count();
    let (word, why) = if open == 0 {
        ("GO", format!("every one of the {} lines of the plan has a current pass with a named test", lines.len()))
    } else {
        ("NO GO", format!("{open} entries below are a FAIL or Not checked; GO needs a current pass with a named test on every line and no result without a line"))
    };
    items.insert(0, Item::tagged(word, "decision", V::Pass, why));
    let head = format!("wave trace: {} against {} ({} spec lines, {} results)", base(&sp), base(&rp), lines.len(), results.len());
    let notes = vec!["a result is current when it is dated on or after its spec line; the dates are those written in the files (no clock is read)".to_string()];
    finish(&head, &notes, &items, cli.json)
}
