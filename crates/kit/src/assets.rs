//! Icons and fonts, built into every app. Icons: Lucide (ISC, see assets/LUCIDE-LICENSE.txt), and a few of
//! our own (the marks of the apps, as the brand has them; checkpoint, history, alert). Fonts: the interface font for words, in
//! assets/fonts and named in `quarter_shell::font` (Latin, Greek and the usual signs; the system fills in
//! others, such as ⌘ and ↕), Geist Mono for code, and Geist Regular for the words painted into a drawing, which has Ω and arrows (OFL-1.1, assets/fonts/OFL.txt).

use std::borrow::Cow;

use gpui::{App, AssetSource, SharedString};

pub type Files = &'static [(&'static str, &'static [u8])];

/// The kit's icons, and the files an app adds, such as its own icons.
pub struct Assets(pub Files);

macro_rules! icons {
    ($($name:literal),* $(,)?) => {
        const ICONS: Files = &[$((concat!("icons/", $name, ".svg"), include_bytes!(concat!("../assets/icons/", $name, ".svg")))),*];
    };
}

icons!(
    "alert",
    "arrow-down-to-dot",
    "arrow-right",
    "arrow-up-from-dot",
    "arrow-up-right",
    "bevel-edge", "circle-dot", "round-edge", "expand", "grid-3x3", "layers", "rocket", "rotate-3d", "ruler", "slice", "weight",
    "book-open",
    "bot",
    "box",
    "braces",
    "bug",
    "camera",
    "case-sensitive",
    "chart-line",
    "check",
    "checkpoint",
    "chevron-down",
    "chevron-right",
    "chevron-up",
    "circle-check",
    "circle-x",
    "clock",
    "columns-2",
    "control",
    "copy",
    "cpu",
    "database",
    "dot",
    "download",
    "ellipsis",
    "entropy",
    "equal",
    "external-link",
    "eye",
    "eye-off",
    "file",
    "file-code",
    "file-text",
    "flask-conical",
    "folder",
    "folder-open",
    "folder-plus",
    "git-branch",
    "git-commit-horizontal",
    "git-fork",
    "ground",
    "hammer",
    "hash",
    "history",
    "hub",
    "image",
    "info",
    "kernel",
    "keyboard",
    "link",
    "list-todo",
    "list-tree",
    "lock",
    "maximize",
    "message-square",
    "minus",
    "monitor",
    "moon",
    "package",
    "palette",
    "panel-bottom",
    "panel-left",
    "panel-right",
    "parentheses",
    "pause",
    "pilot",
    "pin",
    "pin-off",
    "plane",
    "play",
    "plus",
    "redo-2",
    "redo-dot",
    "refresh-cw",
    "regex",
    "replace",
    "rotate-ccw",
    "save",
    "search",
    "settings",
    "shield-check",
    "sparkles",
    "split",
    "square",
    "statics",
    "sun",
    "terminal",
    "trash",
    "undo-2",
    "voltage",
    "wave",
    "whole-word",
    "wire",
    "x",
    "zap",
    "house", "layout-grid", "star", "sliders", "smile", "calendar", "bell", "lightbulb",
);

macro_rules! brand {
    ($($name:literal),* $(,)?) => {
        const BRAND: Files = &[$((concat!("brand/", $name, ".svg"), include_bytes!(concat!("../assets/brand/", $name, ".svg")))),*];
    };
}

// The quarter slice, the same with the wordmark, and the mark of each app in the blue gradient, for light and for dark. In
// full colour, so they are shown with `img` (see `brand`), not as a one-colour icon.
brand!(
    "mark", "mark-dark", "lockup-light", "lockup-dark", "lockup-large-light", "lockup-large-dark",
    "kernel", "kernel-dark", "voltage", "voltage-dark", "statics", "statics-dark", "pilot", "pilot-dark",
    "entropy", "entropy-dark", "wave", "wave-dark", "control", "control-dark",
);

impl AssetSource for Assets {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        Ok(ICONS.iter().chain(BRAND).chain(self.0).find(|(p, _)| *p == path).map(|(_, b)| Cow::Borrowed(*b)))
    }

    fn list(&self, path: &str) -> anyhow::Result<Vec<SharedString>> {
        Ok(ICONS.iter().chain(BRAND).chain(self.0).filter(|(p, _)| p.starts_with(path)).map(|(p, _)| SharedString::from(*p)).collect())
    }
}

pub fn load_fonts(cx: &App) -> anyhow::Result<()> {
    macro_rules! font {
        ($f:literal) => {
            Cow::Borrowed(include_bytes!(concat!("../assets/fonts/", $f)).as_slice())
        };
    }
    cx.text_system().add_fonts(vec![font!("Geist-Regular.ttf"), font!("Geist-Medium.ttf"), font!("Geist-SemiBold.ttf"), font!("GeistMono-Regular.ttf"), font!("GeistMono-Medium.ttf")])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_marks_of_the_apps_are_all_of_one_blue() {
        for a in ["kernel", "voltage", "pilot", "statics", "entropy", "wave", "hub"] {
            let b = Assets(&[]).load(&format!("icons/{a}.svg")).unwrap().unwrap();
            let s = String::from_utf8_lossy(&b).into_owned();
            let inks: Vec<&str> = s.split("=\"#").skip(1).filter_map(|x| x.split('"').next()).collect();
            assert!(!inks.is_empty() && inks.iter().all(|i| *i == "2B7FF5") && !s.contains("currentColor"), "{a}: {inks:?}");
            assert!(s.contains("stroke-width=\"1.6\""), "{a}: a mark that is bolder or thinner than the others");
        }
    }

    /// The mark of every app and the lockup are there for light and for dark, in the three blues that the tokens have for it.
    #[test]
    fn every_app_has_its_mark_in_the_blue_gradient() {
        use quarter_shell::theme::{AppId, Mode};
        for mode in [Mode::Light, Mode::Dark] {
            let blues = ["brand_from", "brand_mid", "brand_to"].map(|n| crate::tokens::tokens().colour(mode, n).to_string());
            let lockups = [crate::brand::HEAD, crate::brand::ABOUT].map(|h| crate::brand::lockup_file(mode, h));
            for file in AppId::ALL.map(|a| crate::brand::app_mark_file(a, mode)).into_iter().chain(lockups) {
                let b = Assets(&[]).load(file).unwrap().unwrap_or_else(|| panic!("{file} is not there"));
                let s = String::from_utf8_lossy(&b).to_lowercase();
                let stops: Vec<&str> = s.split("stop-color=\"").skip(1).filter_map(|x| x.split('"').next()).collect();
                assert_eq!(stops, blues, "{file}");
            }
        }
    }

    /// A picture of a file is made at twice the file's own size and then shrunk without smaller steps, so a file that is much
    /// larger than what is shown gets rough edges. Each file is as large as it is shown.
    #[test]
    fn the_brand_files_are_as_large_as_they_are_shown() {
        use quarter_shell::theme::{AppId, Mode};
        use crate::brand::{ABOUT, BAR, HEAD, LOCKUP};
        for mode in [Mode::Light, Mode::Dark] {
            let lockups = [HEAD, ABOUT].map(|h| (crate::brand::lockup_file(mode, h), h * LOCKUP, h));
            for (file, w, h) in lockups.into_iter().chain([(crate::brand::app_mark_file(AppId::Hub, mode), BAR, BAR)]) {
                let b = Assets(&[]).load(file).unwrap().unwrap();
                assert!(String::from_utf8_lossy(&b).contains(&format!("width=\"{w}\" height=\"{h}\">")), "{file} is not {w} by {h}");
            }
        }
    }

    /// The files of the interface font are of the family that the theme asks for, in the three weights. With another name the
    /// window would take a font of the system and say nothing.
    #[test]
    fn the_interface_font_is_the_one_that_the_theme_names() {
        let files: [(&[u8], usize); 3] = [
            (include_bytes!("../assets/fonts/Geist-Regular.ttf"), 400),
            (include_bytes!("../assets/fonts/Geist-Medium.ttf"), 500),
            (include_bytes!("../assets/fonts/Geist-SemiBold.ttf"), 600),
        ];
        let family: Vec<u8> = quarter_shell::font::UI.encode_utf16().flat_map(u16::to_be_bytes).collect();
        for (b, weight) in files {
            let two = |i: usize| usize::from(u16::from_be_bytes([b[i], b[i + 1]]));
            // The list at the start of the file: for each table its name of four letters, a sum, and where it begins.
            let table = |name: &str| (0..two(4)).map(|i| 12 + 16 * i).find(|i| &b[*i..*i + 4] == name.as_bytes()).map(|i| (two(i + 8) << 16) + two(i + 10)).unwrap();
            assert_eq!(two(table("OS/2") + 4), weight);
            assert!(b[table("name")..].windows(family.len()).any(|w| w == family), "the file of weight {weight} is not {}", quarter_shell::font::UI);
        }
    }

    #[test]
    fn every_icon_is_a_picture_and_an_unknown_one_is_not_there() {
        for (p, b) in ICONS.iter().chain(BRAND) {
            assert!(String::from_utf8_lossy(b).contains("<svg"), "{p}");
        }
        assert!(Assets(&[]).load("icons/nope.svg").unwrap().is_none());
    }
}
