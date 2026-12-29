//! Search everywhere: one box, one list of what an app has: its commands, files, repositories and settings. Shift
//! pressed twice opens it. The app hands over its items; the kit ranks them by what was typed and draws the rows.

use std::time::{Duration, Instant};

use gpui::{Div, FontWeight, Role, SharedString, Stateful, div, prelude::*, px};
use quarter_shell::theme::Theme;

use crate::look::{c, icon};
use crate::scale;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Command,
    File,
    Repo,
    Setting,
    /// A place in the open file: a function, a line.
    Place,
    /// A function or a type of the project.
    Symbol,
    /// A line of the project that holds what was typed.
    Text,
}

impl Kind {
    /// The sign of its rows, and the word at their right end.
    pub fn sign(self) -> (&'static str, &'static str) {
        match self {
            Kind::Command => ("play", "Command"),
            Kind::File => ("file", "File"),
            Kind::Repo => ("folder", "Repository"),
            Kind::Setting => ("settings", "Setting"),
            Kind::Place => ("chevron-right", "In this file"),
            Kind::Symbol => ("chevron-right", "Symbol"),
            Kind::Text => ("search", "Text"),
        }
    }
}

/// One thing that can be found. `id` is the app's own: a command id, a path.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub kind: Kind,
    pub id: String,
    pub title: String,
    pub detail: String,
}

impl Item {
    pub fn new(kind: Kind, id: impl Into<String>, title: impl Into<String>, detail: impl Into<String>) -> Item {
        Item { kind, id: id.into(), title: title.into(), detail: detail.into() }
    }
}

/// An item that matched, and the places in its title of the letters that were typed.
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub item: usize,
    pub marks: Vec<usize>,
    score: i64,
}

/// Where the letters of `query` stand in `title`, in order, and how well: a start of a word and letters side by side
/// count most. None when they are not all there. Spaces in the query are left out.
fn find(query: &str, title: &str) -> Option<(i64, Vec<usize>)> {
    let q: Vec<char> = query.chars().filter(|c| !c.is_whitespace()).flat_map(char::to_lowercase).collect();
    if q.is_empty() {
        return Some((0, vec![]));
    }
    let chars: Vec<(usize, char)> = title.char_indices().collect();
    let mut marks = vec![];
    let (mut score, mut at, mut last) = (0i64, 0usize, None::<usize>);
    for want in q {
        let i = (at..chars.len()).find(|&i| chars[i].1.to_lowercase().eq(std::iter::once(want)))?;
        let start = i == 0 || !chars[i - 1].1.is_alphanumeric() || (chars[i].1.is_uppercase() && chars[i - 1].1.is_lowercase());
        score += 1 + if start { 8 } else { 0 } + if last == Some(i.wrapping_sub(1)) { 5 } else { 0 } - (i as i64 - at as i64).min(10);
        marks.push(chars[i].0);
        last = Some(i);
        at = i + 1;
    }
    // A title that begins with what was typed comes first, and a short one before a long one.
    let typed: String = query.chars().filter(|c| !c.is_whitespace()).flat_map(char::to_lowercase).collect();
    let prefix = title.to_lowercase().starts_with(&typed);
    Some((score + if prefix { 20 } else { 0 } - title.len() as i64 / 16, marks))
}

/// The items that match `query`, best first, at most `most`. With nothing typed they come in the order given.
pub fn search(query: &str, items: &[Item], most: usize) -> Vec<Hit> {
    let mut hits: Vec<Hit> = items.iter().enumerate().filter_map(|(i, it)| find(query, &it.title).map(|(score, marks)| Hit { item: i, marks, score })).collect();
    if !query.trim().is_empty() {
        hits.sort_by(|a, b| b.score.cmp(&a.score).then(items[a.item].kind.cmp(&items[b.item].kind)).then(a.item.cmp(&b.item)));
    }
    hits.truncate(most);
    hits
}

/// Shift, pressed and let go twice, alone and with no other key between: then the box opens. Shift+Enter, Shift+Tab or
/// a capital letter never count, also when they come quickly one after another.
#[derive(Default)]
pub struct DoubleShift {
    last: Option<Instant>,
    down: bool,
    /// No other key went down since Shift did.
    clean: bool,
}

/// How close the two presses are.
pub const TWICE: Duration = Duration::from_millis(400);

impl DoubleShift {
    /// Call it each time the keys held change, with whether Shift alone is held now and whether nothing is. True when
    /// the second bare Shift is let go.
    pub fn changed(&mut self, shift_alone: bool, nothing_held: bool, now: Instant) -> bool {
        if shift_alone && !self.down {
            (self.down, self.clean) = (true, true);
        } else if !shift_alone && self.down {
            self.down = false;
            if !(nothing_held && self.clean) {
                self.last = None;
            } else if self.last.is_some_and(|l| now.duration_since(l) <= TWICE) {
                self.last = None;
                return true;
            } else {
                self.last = Some(now);
            }
        }
        false
    }

    /// The same, from what the window says the modifier keys are now.
    pub fn modifiers(&mut self, m: &gpui::Modifiers, now: Instant) -> bool {
        let alone = m.shift && !(m.control || m.alt || m.platform || m.function);
        self.changed(alone, !m.modified(), now)
    }

    /// Any key that goes down. The window has to see every one, so it is called where keys are caught first.
    pub fn other_key(&mut self) {
        (self.clean, self.last) = (false, None);
    }
}

/// One row of the list: the sign of its kind, the title with the typed letters marked, its detail, its kind.
pub fn row(t: &Theme, ix: usize, item: &Item, marks: &[usize], on: bool) -> Stateful<Div> {
    let (sign, word) = item.kind.sign();
    let mut parts: Vec<Div> = vec![];
    let mut plain = String::new();
    for (i, ch) in item.title.char_indices() {
        if marks.contains(&i) {
            if !plain.is_empty() {
                parts.push(div().child(std::mem::take(&mut plain)));
            }
            parts.push(div().font_weight(FontWeight::SEMIBOLD).text_color(c(t.link)).child(ch.to_string()));
        } else {
            plain.push(if ch == ' ' { '\u{a0}' } else { ch });
        }
    }
    parts.push(div().child(plain));
    div()
        .id(("everywhere", ix))
        .role(Role::ListItem)
        .aria_label(SharedString::from(item.title.clone()))
        .aria_selected(on)
        .flex()
        .flex_none()
        .items_center()
        .gap(px(scale::S2))
        .h(px(scale::FORM_ROW))
        .px(px(scale::S3))
        .cursor_pointer()
        .when(on, |d| d.bg(c(t.surface_selected)))
        .when(!on, |d| d.hover(|h| h.bg(c(t.surface_hover))))
        .child(icon(sign, scale::TITLE, c(if on { t.action } else { t.ink_3 })))
        .child(div().flex().flex_none().max_w(px(360.)).overflow_hidden().whitespace_nowrap().children(parts))
        .child(div().flex_1().min_w_0().truncate().text_size(px(scale::LABEL)).text_color(c(t.ink_3)).child(item.detail.clone()))
        .child(div().flex_none().text_size(px(scale::NOTE)).text_color(c(t.ink_3)).child(word))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items() -> Vec<Item> {
        vec![
            Item::new(Kind::File, "src/git.rs", "git.rs", "src"),
            Item::new(Kind::Command, "view.git", "Show Git", ""),
            Item::new(Kind::Command, "git.commit", "Git: commit", ""),
            Item::new(Kind::Repo, "/w/digits", "digits", "/w"),
            Item::new(Kind::Setting, "look.theme", "Theme", "Look"),
        ]
    }

    #[test]
    fn one_list_has_commands_files_and_repositories() {
        let all = items();
        let hits = search("git", &all, 10);
        let kinds: Vec<Kind> = hits.iter().map(|h| all[h.item].kind).collect();
        assert!(kinds.contains(&Kind::Command) && kinds.contains(&Kind::File) && kinds.contains(&Kind::Repo), "{kinds:?}");
        // A title that begins with it comes before one where the letters are spread.
        let first = &all[hits[0].item];
        assert!(first.title.to_lowercase().starts_with("git"), "{first:?}");
        assert_eq!(all[hits.last().unwrap().item].title, "digits");
        // Letters spread over far words come after the word itself.
        let more = vec![Item::new(Kind::Command, "a", "Go to the picked test", ""), Item::new(Kind::Command, "b", "Show Git", "")];
        assert_eq!(more[search("git", &more, 2)[0].item].id, "b");
    }

    #[test]
    fn the_typed_letters_are_marked_and_a_miss_is_left_out() {
        let all = items();
        let h = search("thm", &all, 10);
        assert_eq!(h.len(), 1);
        assert_eq!(all[h[0].item].id, "look.theme");
        assert_eq!(h[0].marks, vec![0, 1, 3]);
        assert!(search("zzz", &all, 10).is_empty());
        assert_eq!(search("", &all, 3).iter().map(|h| h.item).collect::<Vec<_>>(), vec![0, 1, 2], "nothing typed: as given");
    }

    #[test]
    fn shift_twice_opens_and_shift_with_a_key_does_not() {
        let t0 = Instant::now();
        let ms = |n| t0 + Duration::from_millis(n);
        let tap = |d: &mut DoubleShift, at: u64| {
            d.changed(true, false, ms(at));
            d.changed(false, true, ms(at + 60))
        };
        let mut d = DoubleShift::default();
        assert!(!tap(&mut d, 0));
        assert!(tap(&mut d, 200), "the second bare press opens it when it is let go");
        let mut d = DoubleShift::default();
        tap(&mut d, 0);
        assert!(!tap(&mut d, 900), "too far apart");
        // Shift+Enter twice, quickly: never.
        let mut d = DoubleShift::default();
        for at in [0, 150, 300] {
            d.changed(true, false, ms(at));
            d.other_key();
            assert!(!d.changed(false, true, ms(at + 60)));
        }
        // Shift with Ctrl is no bare Shift.
        let mut d = DoubleShift::default();
        tap(&mut d, 0);
        d.changed(true, false, ms(100));
        d.changed(false, false, ms(120));
        assert!(!d.changed(false, true, ms(160)));
    }
}
