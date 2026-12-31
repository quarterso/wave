//! The colours that are not surfaces or inks of the theme: the series of a chart or a graph, the words of code, the wire
//! of a schematic, a tick on the accent. One palette for every app: an app names a colour from here or from the theme,
//! and never writes one of its own (a test in `tokens` reads every app's window code for it).

use gpui::Hsla;
use quarter_shell::theme::{Mode, Theme};

use crate::look::c;

/// The series of a chart, the lanes of a graph, the modes of a flight: calm colours that are easy to tell apart.
pub use crate::chart::INKS as SERIES;

/// A series colour, going round when there are more series than colours.
pub fn series(i: usize) -> Hsla {
    c(SERIES[i % SERIES.len()])
}

/// The ramp of a heat map, such as a noise map: dark blue at 0, through green and yellow, to red at 1.
pub fn heat(level: f32) -> Hsla {
    let level = level.clamp(0., 1.);
    gpui::hsla((1. - level) * 0.66, 0.85, 0.15 + 0.4 * level, 1.)
}

/// The kinds of words in code, as an editor colours them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Code {
    Keyword,
    Function,
    Type,
    Text,
    Number,
    Comment,
    Property,
    Heading,
    Operator,
}

/// The colour of a kind of word in code, for light and dark: close to the suite's blues and greens.
pub fn code(t: &Theme, k: Code) -> Hsla {
    let pick = |l: &str, d: &str| c(if t.mode == Mode::Light { l } else { d });
    match k {
        Code::Keyword => pick("#0b4fc4", "#7fb0ff"),
        Code::Function => pick("#6b3fa0", "#c9a7ff"),
        Code::Type => pick("#0b6e74", "#6fd0c8"),
        Code::Text => pick("#1d7a3a", "#8fd19e"),
        Code::Number => pick("#a64b00", "#f0b272"),
        Code::Comment => pick("#6c7584", "#838b98"),
        Code::Property => pick("#8a3a5b", "#eaa3bf"),
        Code::Heading => pick("#0b4fc4", "#9dbef9"),
        Code::Operator => pick("#4a5260", "#b3bac6"),
    }
}

/// The wire of a schematic: the teal of a type in code.
pub fn wire(t: &Theme) -> Hsla {
    code(t, Code::Type)
}

/// A tick or a sign that stands on the accent: white in both modes.
pub fn on_accent() -> Hsla {
    c("#ffffff")
}

/// The paper under a picture that was made for white, such as a plot from a notebook: white in both modes.
pub fn paper() -> Hsla {
    c("#ffffff")
}

/// The sixteen named colours of a terminal. Dark text colours on white for light mode, so a program's yellow is
/// readable; light ones on the near-black for dark mode, as Kernel's terminal has them.
const TERMINAL_LIGHT: [u32; 16] = [
    0x1b1f27, 0xb01f33, 0x1d7a3a, 0x8a5a00, 0x0b4fc4, 0x8a3a8f, 0x0b6e74, 0x5a6372, 0x7d8696, 0xd1364b, 0x1f8a59, 0xa86c00, 0x0e63f1,
    0xa64aab, 0x0f8a92, 0x14171c,
];
const TERMINAL_DARK: [u32; 16] = [
    0x3a3e46, 0xff8f9c, 0x8fd19e, 0xf3c969, 0x8ab4ff, 0xdba0e0, 0x6fd0c8, 0xc4c9d1, 0x6f7682, 0xffa3ae, 0xa5e3b3, 0xffdc8f, 0xa9c8ff,
    0xe8bcec, 0x93e2db, 0xeceef1,
];

/// One of the sixteen named colours of a terminal, for the theme's mode.
pub fn terminal(t: &Theme, i: usize) -> Hsla {
    let table = if t.mode == Mode::Light { &TERMINAL_LIGHT } else { &TERMINAL_DARK };
    gpui::rgb(table[i % 16]).into()
}
