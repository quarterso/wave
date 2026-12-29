//! The command palette: a registry of commands and a fuzzy filter over their titles.

use crate::keymap::Keymap;

/// Which product family a command belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Capability {
    Compare,
    Checkpoints,
    Runs,
    /// App-level commands: open, settings, account, view.
    App,
}

/// One entry in the command palette.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Command {
    /// Stable id, `app.verb`, for example `voltage.compare-bom`.
    pub id: String,
    /// What the palette shows.
    pub title: String,
    pub capability: Capability,
}

#[derive(Debug, PartialEq, Eq)]
pub struct DuplicateCommand(pub String);

/// One fuzzy hit: the command, its score, and which title characters matched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Match<'a> {
    pub command: &'a Command,
    pub score: i32,
    /// Char indices into the title, for highlighting.
    pub positions: Vec<usize>,
}

/// The command palette registry. Ids are unique.
#[derive(Debug, Default, Clone)]
pub struct Palette {
    commands: Vec<Command>,
}

impl Palette {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(
        &mut self,
        id: &str,
        title: &str,
        capability: Capability,
    ) -> Result<(), DuplicateCommand> {
        if self.get(id).is_some() {
            return Err(DuplicateCommand(id.to_string()));
        }
        self.commands.push(Command {
            id: id.to_string(),
            title: title.to_string(),
            capability,
        });
        Ok(())
    }

    pub fn get(&self, id: &str) -> Option<&Command> {
        self.commands.iter().find(|c| c.id == id)
    }

    pub fn len(&self) -> usize {
        self.commands.len()
    }

    pub fn is_empty(&self) -> bool {
        self.commands.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &Command> {
        self.commands.iter()
    }

    /// Case-blind substring match on the title, in registration order.
    pub fn search(&self, query: &str) -> Vec<&Command> {
        let q = query.to_lowercase();
        self.commands
            .iter()
            .filter(|c| c.title.to_lowercase().contains(&q))
            .collect()
    }

    /// Fuzzy filter, best first. Every query character must appear in the title in order
    /// (case-blind, spaces in the query ignored). Ties keep registration order.
    /// An empty query returns everything in registration order with score 0.
    pub fn filter(&self, query: &str) -> Vec<Match<'_>> {
        let mut hits: Vec<(usize, Match<'_>)> = self
            .commands
            .iter()
            .enumerate()
            .filter_map(|(i, c)| {
                fuzzy_score(query, &c.title).map(|(score, positions)| {
                    (
                        i,
                        Match {
                            command: c,
                            score,
                            positions,
                        },
                    )
                })
            })
            .collect();
        hits.sort_by(|(ia, a), (ib, b)| b.score.cmp(&a.score).then(ia.cmp(ib)));
        hits.into_iter().map(|(_, m)| m).collect()
    }

    /// The rows the palette draws for a query: title plus its first keybinding, if any.
    pub fn rows(&self, query: &str, keymap: &Keymap) -> Vec<(String, String, Option<String>)> {
        self.filter(query)
            .into_iter()
            .map(|m| {
                let key = keymap
                    .chords_for(&m.command.id)
                    .first()
                    .map(|c| c.to_string());
                (m.command.id.clone(), m.command.title.clone(), key)
            })
            .collect()
    }
}

/// Score a fuzzy match, or `None` if the query is not a subsequence of the text.
///
/// Greedy left-to-right, which is enough for palette-sized titles:
/// +1 per matched char, +5 if it starts a word, +4 if it follows the previous match,
/// +3 if it is the first char of the title, -1 per skipped char before the first match.
pub fn fuzzy_score(query: &str, text: &str) -> Option<(i32, Vec<usize>)> {
    let q: Vec<char> = query
        .chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect();
    if q.is_empty() {
        return Some((0, Vec::new()));
    }
    let t: Vec<char> = text.chars().collect();
    let tl: Vec<char> = t
        .iter()
        .map(|c| c.to_lowercase().next().unwrap_or(*c))
        .collect();
    let mut positions = Vec::with_capacity(q.len());
    let mut score = 0i32;
    let mut qi = 0;
    for (ti, ch) in tl.iter().enumerate() {
        if qi == q.len() {
            break;
        }
        if *ch != q[qi] {
            continue;
        }
        score += 1;
        let word_start = ti == 0
            || !t[ti - 1].is_alphanumeric()
            || (t[ti].is_uppercase() && t[ti - 1].is_lowercase());
        if word_start {
            score += 5;
        }
        if ti == 0 {
            score += 3;
        }
        if positions.last().is_some_and(|p| p + 1 == ti) {
            score += 4;
        }
        positions.push(ti);
        qi += 1;
    }
    if qi < q.len() {
        return None;
    }
    score -= positions[0] as i32;
    Some((score, positions))
}

/// The commands every app has, before its own.
pub fn base_palette() -> Palette {
    let mut p = Palette::new();
    for (id, title) in [
        ("app.open", "Open folder"),
        ("app.settings", "Settings"),
        ("app.account", "Quarter account"),
        ("app.palette", "Show command palette"),
        ("tab.close", "Close tab"),
        ("tab.next", "Next tab"),
        ("tab.prev", "Previous tab"),
        ("view.tree", "Toggle side tree"),
        ("view.panels", "Toggle bottom panels"),
        ("view.theme", "Switch light and dark theme"),
    ] {
        p.register(id, title, Capability::App)
            .expect("base ids are unique");
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keymap::base_keymap;

    fn sample() -> Palette {
        let mut p = base_palette();
        p.register(
            "voltage.compare-bom",
            "Compare two BOMs",
            Capability::Compare,
        )
        .unwrap();
        p.register(
            "voltage.compare-netlist",
            "Compare netlists",
            Capability::Compare,
        )
        .unwrap();
        p.register(
            "kernel.restore",
            "Restore checkpoint",
            Capability::Checkpoints,
        )
        .unwrap();
        p.register("entropy.runs", "Compare two runs", Capability::Runs)
            .unwrap();
        p
    }

    fn ids<'a>(m: &[Match<'a>]) -> Vec<&'a str> {
        m.iter().map(|m| m.command.id.as_str()).collect()
    }

    #[test]
    fn fuzzy_matches_initials_and_skips_non_subsequences() {
        let p = sample();
        let hits = p.filter("ctb");
        assert_eq!(ids(&hits)[0], "voltage.compare-bom");
        assert!(p.filter("zzz").is_empty());
        assert!(p.filter("bomcompare").is_empty(), "order matters");
    }

    #[test]
    fn fuzzy_prefers_word_starts_and_runs() {
        let p = sample();
        let hits = p.filter("rest");
        assert_eq!(ids(&hits)[0], "kernel.restore");
        // The three "Compare" titles tie and keep registration order; "Show command
        // palette" also matches c-o-m-p, but later in the title, so it ranks last.
        let hits = p.filter("comp");
        assert_eq!(
            ids(&hits),
            [
                "voltage.compare-bom",
                "voltage.compare-netlist",
                "entropy.runs",
                "app.palette"
            ]
        );
    }

    #[test]
    fn fuzzy_is_case_blind_and_ignores_spaces_and_reports_positions() {
        let p = sample();
        let hits = p.filter("CLOSE t");
        assert_eq!(ids(&hits)[0], "tab.close");
        assert_eq!(hits[0].positions, vec![0, 1, 2, 3, 4, 6]);
    }

    #[test]
    fn empty_query_lists_everything_in_order() {
        let p = sample();
        let hits = p.filter("");
        assert_eq!(hits.len(), p.len());
        assert_eq!(hits[0].command.id, "app.open");
    }

    #[test]
    fn rows_show_the_keybinding() {
        let p = sample();
        let rows = p.rows("open folder", &base_keymap());
        assert_eq!(
            rows[0],
            (
                "app.open".into(),
                "Open folder".into(),
                Some("Cmd+O".into())
            )
        );
    }

    #[test]
    fn palette_refuses_duplicate_ids() {
        let mut p = base_palette();
        let n = p.len();
        assert_eq!(
            p.register("app.open", "Again", Capability::App),
            Err(DuplicateCommand("app.open".into()))
        );
        assert_eq!(p.len(), n);
    }
}
