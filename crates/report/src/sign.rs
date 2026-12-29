//! The sign-off of a report: who prepared, checked and approved it, with dates, and a statement in their own words. All of it
//! is typed by people in a small text file. Nothing is filled in here, and nothing in it changes a result.

use super::{sha256, Cell, Part, Report, Sign, Signer, Source, Table};

/// The roles of a Statics calculation record, in its order.
const ROLES: [&str; 3] = ["Prepared by", "Checked by", "Approved by"];
const TITLE: &str = "Statement of the people who sign, in their own words";

/// A day that is in the calendar, written 2026-12-17.
fn is_date(s: &str) -> bool {
    let p: Vec<&str> = s.split('-').collect();
    let [y, m, d] = p.as_slice() else { return false };
    if [y.len(), m.len(), d.len()] != [4, 2, 2] || !p.iter().all(|t| t.bytes().all(|b| b.is_ascii_digit())) {
        return false;
    }
    let n = |t: &str| t.parse::<u32>().unwrap_or(0);
    let (y, m, d) = (n(y), n(m), n(d));
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let last = match m { 1 | 3 | 5 | 7 | 8 | 10 | 12 => 31, 4 | 6 | 9 | 11 => 30, 2 if leap => 29, 2 => 28, _ => 0 };
    y >= 1900 && (1..=last).contains(&d)
}

/// `app` is the program that says that it does not know who typed the names.
pub fn put(r: &mut Report, name: &str, text: &str, app: &str) -> Result<(), String> {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name).to_string();
    let mut who: [Option<(String, String)>; 3] = Default::default();
    let mut words: Vec<String> = vec![];
    let whole = text.ends_with('\n');
    let last = text.lines().count();
    for (i, raw) in text.lines().enumerate() {
        let line = raw.trim().trim_start_matches('\u{feff}');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let bad = |m: String| format!("{base}: line {}: {m}", i + 1);
        let shape = || bad(format!("\"{line}\" should read: Checked by: Ben Lee | 2026-12-18 (or Prepared by, Approved by, or Statement: and your words)"));
        let (role, rest) = line.split_once(':').ok_or_else(shape)?;
        let rest = rest.trim();
        let may_be_cut = !whole && i + 1 == last;
        if role.trim().eq_ignore_ascii_case("statement") {
            if may_be_cut {
                return Err(bad("the statement is the last line and has no line end, so it may be cut. Add a line end if it is whole".into()));
            }
            if rest.is_empty() {
                return Err(bad("the statement is empty".into()));
            }
            words.push(rest.to_string());
            continue;
        }
        let k = ROLES.iter().position(|r| r.eq_ignore_ascii_case(role.trim())).ok_or_else(shape)?;
        if who[k].is_some() {
            return Err(bad(format!("{} is given twice", ROLES[k])));
        }
        let (person, date) = rest.split_once('|').map_or((rest, None), |(p, d)| (p.trim(), Some(d.trim())));
        if let Some(d) = date.filter(|d| !is_date(d)) {
            return Err(bad(format!("\"{d}\" is not a date: write it as 2026-12-18, or leave out the | and sign by hand")));
        }
        if !person.is_empty() && !person.chars().any(char::is_alphabetic) {
            return Err(bad(format!("\"{person}\" is not a name")));
        }
        if person.is_empty() && date.is_some() {
            return Err(bad("a date without a name".into()));
        }
        if may_be_cut && !person.is_empty() && date.is_none() {
            return Err(bad("the name is on the last line and has no line end, so it may be cut. Add a line end if it is whole".into()));
        }
        who[k] = Some((person.to_string(), date.unwrap_or("").to_string()));
    }
    if words.is_empty() && who.iter().all(Option::is_none) {
        return Err(format!("{base}: no name and no statement in it. Write lines such as: Checked by: Ben Lee | 2026-12-18"));
    }
    r.sign = Some(Sign { signers: ROLES.iter().zip(who).map(|(role, w)| { let (name, date) = w.unwrap_or_default(); Signer { role: (*role).into(), name, date } }).collect() });
    if !words.is_empty() {
        r.parts.push(Part::Table(Table { title: TITLE.into(), head: vec!["Statement".into()], rows: words.into_iter().map(|w| vec![Cell::Text(w)]).collect() }));
    }
    r.how.push(format!("The names, the dates and the statement are as people typed them in {base}. {app} does not know who typed them, or whether a file was changed after that date. They change no result."));
    r.sources.push(Source { name: base, sha256: sha256(text.as_bytes()) });
    Ok(())
}

/// The statement as lines of text.
pub fn statement(r: &Report) -> Vec<String> {
    r.parts.iter().filter_map(|p| match p { Part::Table(t) if t.title == TITLE => Some(t), _ => None }).flat_map(|t| &t.rows).flatten().filter_map(|c| match c { Cell::Text(w) => Some(format!("Statement, not checked here: {w}")), _ => None }).collect()
}
