//! What hands expect of any text on any system: the clipboard keys, a menu under the right mouse button, and the word at a place.

use std::rc::Rc;

use gpui::{App, CursorStyle, Deferred, Keystroke, Pixels, Point, Role, Window, anchored, deferred, div, prelude::*, px};
use quarter_shell::theme::Theme;

use crate::look::{c, key_text};

/// What the keys and the menu do with a text.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Do {
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    All,
}

/// Ctrl, or Cmd on a Mac. Ctrl and Alt together is AltGr on many keyboards, which writes a letter and orders nothing.
pub fn main_key(k: &Keystroke) -> bool {
    k.modifiers.platform || (k.modifiers.control && !k.modifiers.alt)
}

/// The keys for it: Ctrl and a letter, and the older ones with Insert and Delete.
pub fn asked(k: &Keystroke) -> Option<Do> {
    let m = k.modifiers;
    let (main, shift) = (main_key(k), m.shift);
    let only_shift = shift && !m.control && !m.platform && !m.alt;
    Some(match k.key.as_str() {
        "z" if main => if shift { Do::Redo } else { Do::Undo },
        "y" if main => Do::Redo,
        "x" if main && !shift => Do::Cut,
        "c" if main && !shift => Do::Copy,
        "v" if main => Do::Paste,
        "a" if main && !shift => Do::All,
        "insert" if main && !shift => Do::Copy,
        "insert" if only_shift => Do::Paste,
        "delete" if only_shift => Do::Cut,
        _ => return None,
    })
}

/// The keys that open this menu without a mouse: the menu key of a keyboard, and Shift+F10.
pub fn menu_asked(k: &Keystroke) -> bool {
    let m = k.modifiers;
    match k.key.as_str() {
        "menu" => !m.modified(),
        "f10" => m.shift && !m.control && !m.alt && !m.platform,
        _ => false,
    }
}

/// What a key does in the open menu.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Turn {
    To(usize),
    Pick(Do),
    Shut,
}

/// Up, Down, Home and End go over what can be done now, Enter and Space do it, Escape closes. None for every other key:
/// the menu closes, and the key does what it does without a menu.
pub fn menu_key(k: &Keystroke, rows: &[(Do, bool)], on: Option<usize>) -> Option<Turn> {
    if k.modifiers.modified() {
        return None;
    }
    let can: Vec<usize> = rows.iter().enumerate().filter(|(_, r)| r.1).map(|(i, _)| i).collect();
    let (first, last) = (can.first().copied(), can.last().copied());
    let to = |i: Option<usize>| Some(i.map_or(Turn::Shut, Turn::To));
    match k.key.as_str() {
        "down" => to(can.iter().copied().find(|i| on.is_none_or(|o| *i > o)).or(first)),
        "up" => to(can.iter().rev().copied().find(|i| on.is_none_or(|o| *i < o)).or(last)),
        "home" => to(first),
        "end" => to(last),
        "enter" | "space" => Some(on.and_then(|i| rows.get(i)).filter(|r| r.1).map_or(Turn::Shut, |r| Turn::Pick(r.0))),
        "escape" => Some(Turn::Shut),
        _ => None,
    }
}

/// The menu of a text at `at`. What cannot be done now is grey, and row `on` is the one that the keyboard is at. `run` hears
/// what was picked, or None when the menu only closes. The text keeps the keyboard, and asks [`menu_key`] what a key does.
pub fn menu(t: &Theme, at: Point<Pixels>, rows: &[(Do, bool)], on: Option<usize>, run: impl Fn(Option<Do>, &mut Window, &mut App) + 'static) -> Deferred {
    let run = Rc::new(run);
    let main = if cfg!(target_os = "macos") { "cmd" } else { "ctrl" };
    let rows = rows.iter().enumerate().map(|(i, (what, can))| {
        let (what, can, run) = (*what, *can, run.clone());
        let (name, key) = match what {
            Do::Undo => ("Undo", "z"),
            Do::Redo => ("Redo", "shift-z"),
            Do::Cut => ("Cut", "x"),
            Do::Copy => ("Copy", "c"),
            Do::Paste => ("Paste", "v"),
            Do::All => ("Select all", "a"),
        };
        div().id(("text-menu", i)).debug_selector(move || format!("text-menu {name}")).role(Role::MenuItem).aria_label(name).aria_selected(on == Some(i)).flex().items_center().gap_6().h(px(28.)).px_2p5().rounded(px(8.)).text_color(c(if can { t.ink } else { t.ink_3 }))
            .when(can, |d| d.cursor_pointer().hover(|h| h.bg(c(t.surface_hover))))
            .when(on == Some(i), |d| d.bg(c(t.surface_selected)))
            .child(div().flex_1().whitespace_nowrap().child(name)).child(div().flex_none().text_size(px(crate::scale::NOTE)).text_color(c(t.ink_3)).child(key_text(&format!("{main}-{key}"))))
            .on_click(move |_, w, cx| if can { run(Some(what), w, cx) })
    }).collect::<Vec<_>>();
    let sheet = div().id("text-menu").role(Role::Menu).aria_label("What to do with this text").occlude().flex().flex_col().min_w(px(190.)).p(px(6.)).rounded(px(12.)).shadow_lg().bg(c(t.surface_overlay)).font_family(t.font_ui).text_size(px(crate::scale::BODY)).line_height(px(20.)).cursor(CursorStyle::Arrow)
        .children(rows).on_mouse_down_out(move |_, w, cx| run(None, w, cx));
    deferred(anchored().position(at).snap_to_window_with_margin(px(8.)).child(sheet)).with_priority(12)
}

/// The button beside a message that copies its words, so that an error can go into a message to somebody.
pub fn copy_button(t: &Theme, text: &str) -> impl IntoElement + use<> {
    let text = text.to_string();
    crate::icon_button(t, "copy-message", "copy", "Copy these words", false, move |_, _, cx: &mut App| cx.write_to_clipboard(gpui::ClipboardItem::new_string(text.clone())))
}

/// What a system says about a file, on Linux and a Mac, then on Windows, and what a person reads instead.
const SYSTEM: [(&str, &str); 13] = [
    ("No such file or directory (os error 2)", GONE),
    ("The system cannot find the file specified. (os error 2)", GONE),
    ("The system cannot find the path specified. (os error 3)", GONE),
    ("Permission denied (os error 13)", BARRED),
    ("Operation not permitted (os error 1)", BARRED),
    ("Access is denied. (os error 5)", BARRED),
    ("The process cannot access the file because it is being used by another process. (os error 32)", "another program has it open. Close it there and try again"),
    ("No space left on device (os error 28)", FULL),
    ("There is not enough space on the disk. (os error 112)", FULL),
    ("Read-only file system (os error 30)", "this place can be read and not written"),
    ("Is a directory (os error 21)", "it is a folder and not a file"),
    ("The filename, directory name, or volume label syntax is incorrect. (os error 123)", "a name cannot have one of these: \\ / : * ? \" < > |"),
    ("stream did not contain valid UTF-8", "it is no text file, or not in UTF-8"),
];
const GONE: &str = "the file or its folder is not there";
const BARRED: &str = "this computer does not allow it there";
const FULL: &str = "the disk is full";

/// A message with the system's own phrases in plain words. Every message of every app goes through it. A number that is in no
/// list stays, as it is all that anybody could look up.
pub fn plain_words(text: &str) -> String {
    SYSTEM.iter().fold(text.to_string(), |t, (theirs, ours)| if t.contains(theirs) { t.replace(theirs, ours) } else { t })
}

/// The word at a place, or the one sign there. A number with its sign, point and unit is one: "-12.5".
pub fn word_at(s: &str, at: usize) -> (usize, usize) {
    let part = |ch: char| ch.is_alphanumeric() || matches!(ch, '_' | '.' | '-');
    let from = s[..at].char_indices().rev().take_while(|(_, ch)| part(*ch)).last().map_or(at, |(i, _)| i);
    let to = s[at..].char_indices().find(|(_, ch)| !part(*ch)).map_or(s.len(), |(i, _)| at + i);
    if from < to {
        // The full stop at the end of a sentence is not of the word.
        let trimmed = s[from..to].trim_end_matches('.').len();
        return if trimmed > 0 && from + trimmed >= at { (from, from + trimmed) } else { (from, to) };
    }
    (at, s[at..].chars().next().map_or(at, |ch| at + ch.len_utf8()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clipboard_keys_and_no_others() {
        let k = |s: &'static str| asked(&Keystroke::parse(s).unwrap());
        assert_eq!((k("ctrl-c"), k("ctrl-v"), k("ctrl-x"), k("ctrl-a")), (Some(Do::Copy), Some(Do::Paste), Some(Do::Cut), Some(Do::All)));
        assert_eq!((k("ctrl-insert"), k("shift-insert"), k("shift-delete")), (Some(Do::Copy), Some(Do::Paste), Some(Do::Cut)));
        assert_eq!((k("ctrl-z"), k("ctrl-shift-z"), k("ctrl-y")), (Some(Do::Undo), Some(Do::Redo), Some(Do::Redo)));
        // AltGr and C is a letter of Polish.
        assert_eq!((k("ctrl-alt-c"), k("c"), k("delete"), k("insert"), k("shift-a")), (None, None, None, None, None));
        // The apps copy their whole result with it.
        assert_eq!(k("ctrl-shift-c"), None);
    }

    #[test]
    fn keys_go_over_the_menu_and_leave_out_what_is_grey() {
        let rows = [(Do::Undo, false), (Do::Cut, true), (Do::Copy, false), (Do::Paste, true)];
        let k = |s: &'static str, on| menu_key(&Keystroke::parse(s).unwrap(), &rows, on);
        assert_eq!((k("down", None), k("down", Some(1)), k("down", Some(3))), (Some(Turn::To(1)), Some(Turn::To(3)), Some(Turn::To(1))));
        assert_eq!((k("up", None), k("up", Some(1)), k("home", Some(3)), k("end", None)), (Some(Turn::To(3)), Some(Turn::To(3)), Some(Turn::To(1)), Some(Turn::To(3))));
        assert_eq!((k("enter", Some(3)), k("enter", None), k("escape", Some(1))), (Some(Turn::Pick(Do::Paste)), Some(Turn::Shut), Some(Turn::Shut)));
        assert_eq!((k("a", Some(1)), k("ctrl-c", Some(1)), k("tab", Some(1))), (None, None, None));
        let asks = |s: &'static str| menu_asked(&Keystroke::parse(s).unwrap());
        assert_eq!((asks("menu"), asks("shift-f10"), asks("f10"), asks("ctrl-shift-f10")), (true, true, false, false));
    }

    #[test]
    fn what_the_system_says_is_told_in_plain_words() {
        // The real sentence of the system this runs on.
        let e = std::fs::read(std::env::temp_dir().join("quarter-no-such-folder").join("board.csv")).unwrap_err();
        assert_eq!(plain_words(&format!("Could not open board.csv: {e}.")), "Could not open board.csv: the file or its folder is not there.");
        let windows = "Not saved: The process cannot access the file because it is being used by another process. (os error 32).";
        assert_eq!(plain_words(windows), "Not saved: another program has it open. Close it there and try again.");
        assert_eq!(plain_words("Odd thing (os error 77)."), "Odd thing (os error 77).");
        assert!(SYSTEM.iter().all(|(theirs, ours)| !ours.contains("os error") && SYSTEM.iter().filter(|x| x.0.contains(theirs)).count() == 1));
    }

    #[test]
    fn a_word_is_a_number_with_its_sign_too() {
        let s = "margin -12.5 MPa. Done";
        let w = |at| { let (a, b) = word_at(s, at); &s[a..b] };
        assert_eq!((w(2), w(9), w(14), w(20)), ("margin", "-12.5", "MPa", "Done"));
        assert_eq!(word_at("", 0), (0, 0));
        assert_eq!(word_at("é", 0), (0, 2));
    }
}
