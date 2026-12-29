//! Names of quantities in a measured file that no requirement has and that Wave does not know.
//!
//! A person may put any row in the file, so such a name is no error. It is listed as not used. But a name with one or two
//! wrong letters (`luminence`) is most likely a quantity of the spec. Its row would be left out without a word, and the other
//! points would pass without it. So a requirement for which that row could count is Not checked until the name is corrected.

use quarter_report::{Answer, Cell, Part, Report, Table, Verdict};

use super::layout::{calculated_from, concerns, edits, nearest, pairs, QUANTITIES};
use super::{lens, own, Req, Row};

/// Other spellings that `own::canon` and `lateral_alias` read, for a wrong letter in one of them.
const ALSO: &[(&str, &str)] = &[
    ("angular resolution", "pixels per degree"),
    ("lateral chromatic aberration", "lateral color"),
    ("transverse chromatic aberration", "lateral color"),
    ("rms wavefront error", "wavefront error rms"),
    ("peak to valley wavefront error", "wavefront error peak to valley"),
    ("horizontal field of view", "field of view horizontal"),
    ("vertical field of view", "field of view vertical"),
    ("diagonal field of view", "field of view diagonal"),
    ("strehl", "strehl ratio"),
    ("relative illuminance", "relative illumination"),
];

/// Names that some people give to a quantity of Wave, and other people to what is missing from it to 100 %. The name does not
/// say which, so the row is not read as that quantity, and the lines that it could count for are not a PASS without it.
const UNCLEAR: &[(&str, &str)] = &[("corner shading", "relative illumination"), ("lens shading", "relative illumination")];

/// Quantities of their own that are near a name of Wave, so they are no misspelling.
const DIFFERENT: &[&str] = &["attenuation", "back luminance"];

/// The first heading of the table in the report, by which `listed` finds it again.
const HEAD: &str = "Quantity in the file";

/// A name that no requirement has and that Wave does not know, with its rows.
pub(super) struct Stray<'a> {
    name: &'a str,
    rows: Vec<&'a Row>,
    /// The quantities that it may be a misspelling of, or that some people mean by it.
    meant: Vec<String>,
}

fn unclear(name: &str) -> bool {
    UNCLEAR.iter().any(|u| u.0 == name)
}

/// The number of wrong letters in a word, or None when it is a different word. Words of three or four letters are often one
/// letter apart (MTF and CTF, tilt and tile), so there only two swapped letters or a doubled one count. `free`: a word that a
/// person chose, which is held to a stricter rule. A word with a digit or a sign in it is never a misspelled one: S1 and S2.
fn wrong(typed: &str, known: &str, free: bool) -> Option<usize> {
    if typed == known {
        return Some(0);
    }
    // Each of the two is a quantity of its own, also behind a word such as white or image.
    if matches!((typed, known), ("illuminance", "luminance") | ("luminance", "illuminance")) {
        return None;
    }
    let (a, b): (Vec<char>, Vec<char>) = (typed.chars().collect(), known.chars().collect());
    let (short, least) = (a.len().min(b.len()), if free { 4 } else { 3 });
    if short < least || a.iter().chain(&b).any(|c| !c.is_alphabetic()) {
        return None;
    }
    let differ: Vec<usize> = (0..short).filter(|i| a[*i] != b[*i]).collect();
    let swapped = a.len() == b.len() && matches!(differ.as_slice(), [i, j] if *j == *i + 1 && a[*i] == b[*j] && a[*j] == b[*i]);
    let single = |w: &[char]| {
        let mut w = w.to_vec();
        w.dedup();
        w
    };
    let doubled = a.len().abs_diff(b.len()) == 1 && single(&a) == single(&b);
    if swapped || doubled {
        return Some(1);
    }
    let most = match (free, b.len()) {
        (true, 8..) if a[0] == b[0] => 1,
        (false, 8..) => 2,
        (false, 5..) => 1,
        _ => 0,
    };
    Some(edits(typed, known)).filter(|n| *n <= most)
}

/// True for a name that has one or two wrong letters in all, or a space too many or too few. Both are as `norm` writes them.
fn misspelled(typed: &str, known: &str) -> bool {
    let (a, b): (Vec<&str>, Vec<&str>) = (typed.split(' ').collect(), known.split(' ').collect());
    // The word after "tolerance" is one that the person chose.
    let free = known.starts_with("tolerance ");
    if a.len() != b.len() {
        // With a space too many or too few and a wrong letter, the first letter has to be right: "min luminance" is not "illuminance".
        let whole = a.iter().chain(&b).all(|w| w.chars().count() > 2) && typed.chars().next() == known.chars().next();
        return a.concat() == b.concat() || (whole && a.len().abs_diff(b.len()) == 1 && wrong(&a.concat(), &b.concat(), free).is_some());
    }
    let all: Option<Vec<usize>> = a.iter().zip(&b).enumerate().map(|(i, (x, y))| wrong(x, y, free && i > 0)).collect();
    all.is_some_and(|n| (1..=2).contains(&n.iter().sum::<usize>()))
}

fn meant(name: &str, reqs: &[Req]) -> Vec<String> {
    let mut all: Vec<(&str, &str)> = QUANTITIES.iter().map(|q| (*q, *q)).collect();
    all.extend(ALSO.iter().copied());
    all.extend(reqs.iter().filter(|r| r.name.starts_with("tolerance ")).map(|r| (r.name.as_str(), r.name.as_str())));
    let mut out: Vec<String> = UNCLEAR.iter().filter(|u| u.0 == name).map(|u| u.1.to_string()).collect();
    for (spelled, q) in all {
        if !DIFFERENT.contains(&name) && misspelled(name, spelled) && !out.iter().any(|o| o == q) {
            out.push(q.to_string());
        }
    }
    out
}

/// The names of these rows that no requirement has and that Wave does not know, in the order of the file.
pub(super) fn strays<'a>(reqs: &[Req], rows: impl Iterator<Item = &'a Row>) -> Vec<Stray<'a>> {
    let mut out: Vec<Stray<'a>> = vec![];
    for r in rows {
        let name = r.name.as_str();
        if QUANTITIES.contains(&name) || calculated_from(name).is_some() || reqs.iter().any(|q| q.name == name) {
            continue;
        }
        match out.iter().position(|s| s.name == name) {
            Some(i) => out[i].rows.push(r),
            None => out.push(Stray { name, rows: vec![r], meant: meant(name, reqs) }),
        }
    }
    out
}

/// The names in these rows that are most likely misspelled, for a job that has no spec: the name, the quantities that it is
/// close to, and what to do. `file` is the name of the file.
pub(super) fn close(rows: &[Row], file: &str) -> Vec<(String, Vec<String>, String)> {
    strays(&[], rows.iter())
        .into_iter()
        .filter(|s| !s.meant.is_empty() && !unclear(s.name))
        .map(|s| {
            let told = misspelling(s.name, &format!("({} of {file})", lines(&s.rows)), "is not recognized", &s.meant.join("\" or \""), "delete its rows");
            (s.name.to_string(), s.meant, told)
        })
        .collect()
}

/// What to do about a name that is close to the quantity `q`.
fn misspelling(name: &str, place: &str, what: &str, q: &str, leave: &str) -> String {
    format!("the quantity \"{name}\" {place} {what}. It is close to \"{q}\", so it may be a misspelling. Correct the name. If it is a different quantity, change its name or {leave}")
}

/// "line 4", or "lines 4, 7, 9 and 3 more". A line of a table with a layout may be there more than once.
fn lines(rows: &[&Row]) -> String {
    let mut n: Vec<usize> = rows.iter().map(|r| r.line).collect();
    n.sort_unstable();
    n.dedup();
    let first: Vec<String> = n.iter().take(3).map(|l| l.to_string()).collect();
    let more = if n.len() > 3 { format!(" and {} more", n.len() - 3) } else { String::new() };
    format!("line{} {}{more}", if n.len() > 1 { "s" } else { "" }, first.join(", "))
}

/// True when the row would count for this requirement if it had the name `q`.
fn counts(req: &Req, r: &Row, q: &str) -> bool {
    match &req.own {
        Some(own::Own::Lens(j)) => lens::reads(j).contains(&q),
        kind => {
            // A measured Strehl ratio is compared with the one from the rms wavefront error at the same place.
            let q = if matches!(kind, Some(own::Own::StrehlFromRms(..))) && q == "strehl ratio" { "wavefront error rms" } else { q };
            // A row out of focus counts too: with no row in focus at its place, nothing would be judged.
            let extra = r.extra.iter().filter(|e| e.0 != "defocus").cloned().collect();
            concerns(req, &Row { name: q.to_string(), extra, ..r.clone() })
        }
    }
}

/// A requirement that a row with a misspelled quantity could count for is never a PASS. A FAIL stays: a value that was measured
/// misses its limit. A tolerance that was not found names the tolerances that no requirement has. `table`: the names are from
/// a layout.
pub(super) fn with_strays(req: &Req, mut v: Verdict, strays: &[Stray], table: bool) -> Verdict {
    if v.answer == Answer::Crossed {
        return v;
    }
    let near = strays.iter().find_map(|s| {
        s.meant.iter().find_map(|q| {
            let mine: Vec<&Row> = s.rows.iter().copied().filter(|r| counts(req, r, q)).collect();
            (!mine.is_empty()).then_some((s, q, mine))
        })
    });
    if let Some((s, q, mine)) = near {
        let place = if table { "in the layout".to_string() } else { format!("({} of the measured file)", lines(&mine)) };
        let what = if s.name.starts_with("tolerance ") { "is not in the spec" } else { "is not recognized" };
        let leave = if table { "write not used for its column" } else { "delete its rows" };
        let told = if unclear(s.name) {
            format!("the quantity \"{}\" {place} may be the {q}, or what is missing from it to 100 %. Write it as {q}, or {leave}", s.name)
        } else {
            misspelling(s.name, &place, what, q, leave)
        };
        v.answer = Answer::NotChecked(match &v.answer {
            Answer::NotChecked(why) if !why.is_empty() => format!("{told}; {why}"),
            Answer::Held => format!("{told}. The rows with the right name pass"),
            _ => told,
        });
        v.value = None;
        return v;
    }
    let mut free: Vec<&Stray> = strays.iter().filter(|s| s.name.starts_with("tolerance ")).collect();
    free.sort_by_key(|s| edits(s.name, &req.name));
    let more = match &v.answer {
        Answer::NotChecked(why) if !free.is_empty() && req.name.starts_with("tolerance ") && why.contains(&format!("no \"{}\"", req.name)) => {
            let names: Vec<String> = free.iter().take(3).map(|s| if table { format!("\"{}\"", s.name) } else { format!("\"{}\" ({})", s.name, lines(&s.rows)) }).collect();
            Some(format!("{why}. These tolerances are in the {} and not in the spec: {}. Correct the name if it is one of them", if table { "layout" } else { "measured file" }, names.join(", ")))
        }
        _ => None,
    };
    if let Some(why) = more {
        v.answer = Answer::NotChecked(why);
    }
    v
}

/// Puts the names that were not used on the report, each with its reason.
pub(super) fn on_report(r: &mut Report, strays: &[Stray], file: &str) {
    if strays.is_empty() {
        return;
    }
    let reason = |s: &Stray| {
        let quoted: Vec<String> = s.meant.iter().map(|q| format!("\"{q}\"")).collect();
        let what = if s.name.starts_with("tolerance ") { "no requirement has this name" } else { "not recognized" };
        let near = nearest(s.name);
        let more = if unclear(s.name) {
            format!(". It may be {}, or what is missing from it to 100 %", quoted.join(" or "))
        } else if !quoted.is_empty() {
            format!(". It is close to {}, so it may be a misspelling", quoted.join(" and "))
        } else if s.name.starts_with("tolerance ") || near.is_empty() {
            String::new()
        } else {
            format!(". The nearest names are: {}", near.join(", "))
        };
        format!("{}, {what}{more}", lines(&s.rows))
    };
    let rows = strays.iter().map(|s| vec![Cell::Text(s.name.to_string()), Cell::Text(reason(s))]).collect();
    r.parts.insert(0, Part::Table(Table { title: format!("Quantities in {file} that are not used"), head: vec![HEAD.into(), "Reason".into()], rows }));
}

/// The names that were not used, when the report has any: the title, and each name with its reason.
pub(super) fn listed(r: &Report) -> Option<(&str, Vec<(&str, &str)>)> {
    pairs(r, HEAD)
}

#[cfg(test)]
mod tests {
    use super::misspelled;

    #[test]
    fn a_name_with_one_or_two_wrong_letters_is_close_and_a_different_quantity_is_not() {
        for (typed, known) in [
            ("luminence", "luminance"),
            ("lumniance", "luminance"),
            ("iluminance", "illuminance"),
            ("mft", "mtf"),
            ("mttf", "mtf"),
            ("distorsion", "distortion"),
            ("laterl colour", "lateral color"),
            ("eye box width", "eyebox width"),
            ("eye box widht", "eyebox width"),
            ("straylight", "stray light"),
            ("relative ilumination", "relative illumination"),
            ("relative iluminance", "relative illuminance"),
            ("tolerence tilt", "tolerance tilt"),
            ("tolerance tlit", "tolerance tilt"),
            ("tolerance decentre", "tolerance decenter"),
            ("tolerance element2 decenter", "tolerance element 2 decenter"),
        ] {
            assert!(misspelled(typed, known), "{typed} for {known}");
        }
        for (typed, known) in [
            ("ctf", "mtf"),
            ("ptf", "mtf"),
            ("mtf50", "mtf"),
            ("mtf t", "mtf"),
            ("mask", "mass"),
            ("luminance p1", "luminance"),
            ("peak luminance", "luminance"),
            ("tv distortion", "distortion"),
            ("chromaticity z", "chromaticity x"),
            ("chromaticity u", "chromaticity u'"),
            ("spot z", "spot x"),
            ("focal position", "focus position"),
            ("inner diameter", "outer diameter"),
            ("lens mass", "mass"),
            ("tolerance tip", "tolerance tilt"),
            ("tolerance tilt y", "tolerance tilt x"),
            ("tolerance lens 2 tilt", "tolerance lens 1 tilt"),
            ("tolerance edge", "tolerance wedge"),
            ("tolerance plate", "tolerance plane"),
            ("min luminance", "illuminance"),
            ("white illuminance", "white luminance"),
            ("image illuminance", "image luminance"),
            ("relative luminance", "relative illuminance"),
        ] {
            assert!(!misspelled(typed, known), "{typed} for {known}");
        }
    }
}
