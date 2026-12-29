//! What came with each version, and what stands under the name of the company.

/// What stands under the name of the company.
pub const MOTTO: &str = "The engineering company";

/// What came with each version, the newest first, as the changelog has it.
pub const CHANGELOG: &str = include_str!("../../../CHANGELOG.md");

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// "0.0.2, 2026-12-13"
    pub version: String,
    /// What is said of the whole version, if anything.
    pub about: String,
    /// The app, or "All", and what is new in it.
    pub parts: Vec<(String, Vec<String>)>,
}

/// What names our own files, the computers we tested on, or how we work. It tells the person who reads nothing.
const OURS: [&str; 5] = ["apps/", "crates/", "tools/", "_exit.rs", "planted mistake"];

/// What says that something was not done. It is kept when the sentence around it goes.
const NOT_DONE: [&str; 5] = ["not run", "not used", "not opened", "not seen", "not tested"];

fn names_ours(s: &str) -> bool {
    OURS.iter().any(|w| s.contains(w))
}

/// What a sentence of ours says was not done, each part as a sentence of its own: "Tests on the test computer, the window not
/// used yet." leaves "The window not used yet."
fn not_done(s: &str) -> Vec<String> {
    let parts = s.split([',', ';', ':']).map(|p| p.trim().trim_end_matches('.')).filter(|p| !names_ours(p) && NOT_DONE.iter().any(|w| p.to_lowercase().contains(w)));
    parts
        .map(|p| {
            let mut c = p.chars();
            c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).chain(['.']).collect())
        })
        .collect()
}

/// The line of a change as a person reads it. Our own words go: "", "Second round of the
/// systematic QA:", and whole sentences about our test files and test computers. What they say was not done, such as "Not run yet", stays.
fn told(line: &str) -> String {
    let mut l = line.to_string();
    // A bracket that only points at something of ours goes, and the sentence around it stays.
    let mut at = 0;
    while let Some(a) = l[at..].find(" (").map(|i| at + i) {
        match l[a..].find(')').map(|i| a + i + 1) {
            Some(b) if names_ours(&l[a..b]) => l.replace_range(a..b, ""),
            _ => at = a + 2,
        }
    }
    // A label in front, such as "Statics, row 197: ".
    let ours = |label: &str| label.len() < 100 && ["systematic QA", "Systematic QA", "QA close", "udit faults", ", row "].iter().any(|w| label.contains(w));
    if let Some((_, rest)) = l.split_once(": ").filter(|x| ours(x.0)) {
        let mut c = rest.chars();
        let big = c.next().filter(|_| !rest.starts_with('`')).map(|f| f.to_uppercase().chain(c).collect::<String>());
        l = big.unwrap_or_else(|| rest.to_string());
    }
    // A sentence ends at ". " before a capital, a quoted word or a bracket.
    let mut all = vec![];
    let mut from = 0;
    for (at, _) in l.match_indices(". ") {
        if l[at + 2..].starts_with(|c: char| c.is_uppercase() || c == '`' || c == '(') {
            all.push(&l[from..=at]);
            from = at + 2;
        }
    }
    all.push(&l[from..]);
    let all: Vec<String> = all.into_iter().flat_map(|s| if names_ours(s) { not_done(s) } else { vec![s.to_string()] }).collect();
    all.join(" ").replace('`', "")
}

/// The apps a line of the change list can name in front, "Kernel: " or "Kernel, crash page: ", while no heading stands above it.
const APPS: [&str; 7] = ["Kernel", "Voltage", "Pilot", "Statics", "Entropy", "Control", "Hub"];

/// The app of such a line and its words without the name. Nothing for an app that is not public; what names no app is for all.
fn of(line: &str) -> Option<(&'static str, String)> {
    let end = line.find([':', ',']).unwrap_or(line.len());
    let (name, rest) = (&line[..end], line.get(end + 2..).unwrap_or(""));
    if name == "Wave" {
        return None;
    }
    let app = APPS.into_iter().find(|a| *a == name).or((name == "All apps" || name == "All").then_some("All"));
    let Some(app) = app.filter(|_| !rest.is_empty()) else {
        // It may begin with a command, "`kernel-cli build` says", or with the app itself, "Statics makes": then it stays whole.
        let first = line.trim_start_matches('`').split([' ', '-', '`']).next().unwrap_or("");
        return Some((APPS.into_iter().find(|a| a.eq_ignore_ascii_case(first)).unwrap_or("All"), line.into()));
    };
    let mut c = rest.chars();
    let big = c.next().map(|f| f.to_uppercase().chain(c).collect::<String>());
    Some((app, big.unwrap_or_default()))
}

/// The place of an app in the parts of a version. It gets one when it has none.
fn part(c: &mut Change, app: &str) -> usize {
    c.parts.iter().position(|p| p.0 == app).unwrap_or_else(|| {
        c.parts.push((app.into(), vec![]));
        c.parts.len() - 1
    })
}

/// A part whose heading ends with "not public)" is for us alone: no window shows it.
pub fn changes(text: &str) -> Vec<Change> {
    let mut out: Vec<Change> = vec![];
    let mut ours = false;
    // The part under whose heading we stand.
    let mut at = None;
    for l in text.lines().map(str::trim) {
        if let Some(v) = l.strip_prefix("## ") {
            (ours, at) = (false, None);
            out.push(Change { version: v.into(), about: String::new(), parts: vec![] });
        } else if let Some(c) = out.last_mut().filter(|_| !l.is_empty()) {
            if let Some(a) = l.strip_prefix("**").and_then(|l| l.strip_suffix("**")) {
                ours = false;
                at = Some(part(c, a));
            } else if l.starts_with("**") && l.ends_with("not public)") {
                ours = true;
            } else if ours {
                continue;
            } else if let Some(x) = l.strip_prefix("- ") {
                let (i, x) = match at {
                    Some(i) => (i, x.to_string()),
                    None => {
                        let Some((app, x)) = of(x) else { continue };
                        (part(c, app), x)
                    }
                };
                c.parts[i].1.extend(Some(told(&x)).filter(|t| !t.is_empty()));
            } else {
                c.about = format!("{} {l}", c.about).trim().into();
            }
        }
    }
    for c in &mut out {
        c.parts.retain(|p| !p.1.is_empty());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;




}
