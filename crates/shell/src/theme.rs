//! Light and dark theme tokens, named as in design system v1 (`--q-*`).
//!
//! The surfaces follow crates/kit/tokens.json (2026-12-16): near-white and plain white for light, near-black with no
//! blue tint for dark, and Quarter blue for the one thing that matters. The names and the rest are copied from `quarter-tokens.css` and `quarter-apps.css` / `suite-apps.css`
//! (the design files of Quarter). `var()` references are
//! resolved to the hex they point at, so a renderer never has to chase them.

/// Light is the default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Mode {
    #[default]
    Light,
    Dark,
}

impl Mode {
    pub fn toggled(self) -> Mode {
        match self {
            Mode::Light => Mode::Dark,
            Mode::Dark => Mode::Light,
        }
    }

    /// The `data-theme` value the design system uses.
    pub fn as_str(self) -> &'static str {
        match self {
            Mode::Light => "light",
            Mode::Dark => "dark",
        }
    }
}

/// The apps of the suite. Names are frozen (2026-12-13).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum AppId {
    Voltage,
    Pilot,
    Statics,
    Kernel,
    Entropy,
    Control,
    Wave,
    Hub,
}

impl AppId {
    pub const ALL: [AppId; 8] = [
        AppId::Voltage,
        AppId::Pilot,
        AppId::Statics,
        AppId::Kernel,
        AppId::Entropy,
        AppId::Control,
        AppId::Wave,
        AppId::Hub,
    ];

    pub fn name(self) -> &'static str {
        match self {
            AppId::Voltage => "Voltage",
            AppId::Pilot => "Pilot",
            AppId::Statics => "Statics",
            AppId::Kernel => "Kernel",
            AppId::Entropy => "Entropy",
            AppId::Control => "Control",
            AppId::Wave => "Wave",
            AppId::Hub => "Hub",
        }
    }

    pub fn discipline(self) -> &'static str {
        match self {
            AppId::Voltage => "electrical",
            AppId::Pilot => "aerospace",
            AppId::Statics => "mechanical",
            AppId::Kernel => "computer and software",
            AppId::Entropy => "data science",
            AppId::Control => "control and automation",
            AppId::Wave => "optics",
            AppId::Hub => "launcher",
        }
    }

    /// The `data-app` slug. The design-system mockups still carry the working names
    /// (farad, pitot, collet, crown); this is the final name, lowercased.
    pub fn slug(self) -> &'static str {
        match self {
            AppId::Voltage => "voltage",
            AppId::Pilot => "pilot",
            AppId::Statics => "statics",
            AppId::Kernel => "kernel",
            AppId::Entropy => "entropy",
            AppId::Control => "control",
            AppId::Wave => "wave",
            AppId::Hub => "hub",
        }
    }

    /// The app's accent set for a mode (`--q-app-accent*`): the blue of the Quarter mark, the same for every app
    pub fn accent(self, mode: Mode) -> Accent {
        action_accent(mode)
    }
}

/// One app's accent tokens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Accent {
    /// `--q-app-accent`
    pub accent: &'static str,
    /// `--q-app-accent-hover`
    pub hover: &'static str,
    /// `--q-app-accent-ink`: accent-coloured text on `soft`.
    pub ink: &'static str,
    /// `--q-app-accent-soft`: selected rows, pressed tool strip items.
    pub soft: &'static str,
    /// `--q-app-on-accent`: text on a filled accent.
    pub on_accent: &'static str,
}

/// The full resolved token set for one mode and one app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Theme {
    pub mode: Mode,
    pub app: Option<AppId>,
    pub app_bg: &'static str,
    pub bg: &'static str,
    pub surface: &'static str,
    pub surface_sunken: &'static str,
    pub surface_hover: &'static str,
    pub surface_selected: &'static str,
    pub surface_overlay: &'static str,
    pub field: &'static str,
    pub ink: &'static str,
    pub ink_2: &'static str,
    pub ink_3: &'static str,
    pub ink_on_brand: &'static str,
    pub link: &'static str,
    pub line: &'static str,
    pub line_strong: &'static str,
    pub field_edge: &'static str,
    pub action: &'static str,
    pub action_hover: &'static str,
    pub action_press: &'static str,
    pub action_soft: &'static str,
    pub action_soft_ink: &'static str,
    pub focus: &'static str,
    pub added_ink: &'static str,
    pub added_bg: &'static str,
    pub added_edge: &'static str,
    pub removed_ink: &'static str,
    pub removed_bg: &'static str,
    pub removed_edge: &'static str,
    pub changed_ink: &'static str,
    pub changed_bg: &'static str,
    pub changed_edge: &'static str,
    pub refused_ink: &'static str,
    pub refused_bg: &'static str,
    pub refused_edge: &'static str,
    /// The app's own accent. Kept as the old field name for callers of `Theme::light`.
    pub accent: &'static str,
    pub accent_hover: &'static str,
    pub accent_ink: &'static str,
    pub accent_soft: &'static str,
    pub on_accent: &'static str,
    pub font_ui: &'static str,
    pub font_mono: &'static str,
}

const FONT_MONO: &str = "Geist Mono";

/// The neutral accent when no app is set: the design system's action blue.
fn action_accent(mode: Mode) -> Accent {
    match mode {
        Mode::Light => Accent {
            accent: "#2b7ff5",
            hover: "#1b6fea",
            ink: "#0d5bde",
            soft: "#eaf1fe",
            on_accent: "#ffffff",
        },
        Mode::Dark => Accent {
            accent: "#2b7ff5",
            hover: "#4a93f7",
            ink: "#6ea2f7",
            soft: "#1a2333",
            on_accent: "#ffffff",
        },
    }
}

impl Theme {
    /// The theme for an app in a mode.
    pub fn new(mode: Mode, app: Option<AppId>) -> Theme {
        let acc = app
            .map(|a| a.accent(mode))
            .unwrap_or_else(|| action_accent(mode));
        let mut t = match mode {
            Mode::Light => Theme::base_light(),
            Mode::Dark => Theme::base_dark(),
        };
        t.app = app;
        t.accent = acc.accent;
        t.accent_hover = acc.hover;
        t.accent_ink = acc.ink;
        t.accent_soft = acc.soft;
        t.on_accent = acc.on_accent;
        t
    }

    /// The light theme with an arbitrary accent hex. Kept for the first app binaries.
    pub fn light(accent: &'static str) -> Theme {
        let mut t = Theme::base_light();
        t.accent = accent;
        t
    }

    /// The same app in the other mode.
    pub fn toggled(&self) -> Theme {
        Theme::new(self.mode.toggled(), self.app)
    }

    fn base_light() -> Theme {
        let a = action_accent(Mode::Light);
        Theme {
            mode: Mode::Light,
            app: None,
            app_bg: "#fafafa",
            bg: "#fafafa",
            surface: "#ffffff",
            surface_sunken: "#f5f5f5",
            surface_hover: "#f3f3f3",
            surface_selected: "#efefef",
            surface_overlay: "#ffffff",
            field: "#efefef",
            ink: "#1a1a1a",
            ink_2: "#5c5c5c",
            ink_3: "#6b6b6b",
            ink_on_brand: "#ffffff",
            link: "#0d5bde",
            line: "#ebebeb",
            line_strong: "#dcdcdc",
            field_edge: "#8c8c8c",
            action: "#2b7ff5",
            action_hover: "#1b6fea",
            action_press: "#125bc8",
            action_soft: "#eaf1fe",
            action_soft_ink: "#0d5bde",
            focus: "#1a1a1a3d",
            added_ink: "#0a6e43",
            added_bg: "#e6f3e4",
            added_edge: "#1f8a59",
            removed_ink: "#b01f33",
            removed_bg: "#fbe9e5",
            removed_edge: "#d1364b",
            changed_ink: "#7f4d00",
            changed_bg: "#fbf0d3",
            changed_edge: "#a86c00",
            refused_ink: "#444b57",
            refused_bg: "#f0f0f0",
            refused_edge: "#6b7280",
            accent: a.accent,
            accent_hover: a.hover,
            accent_ink: a.ink,
            accent_soft: a.soft,
            on_accent: a.on_accent,
            font_ui: crate::font::UI,
            font_mono: FONT_MONO,
        }
    }

    fn base_dark() -> Theme {
        let a = action_accent(Mode::Dark);
        Theme {
            mode: Mode::Dark,
            app: None,
            app_bg: "#111111",
            bg: "#111111",
            surface: "#1a1a1a",
            surface_sunken: "#141414",
            surface_hover: "#222222",
            surface_selected: "#262626",
            surface_overlay: "#1c1c1c",
            field: "#242424",
            ink: "#ededed",
            ink_2: "#a6a6a6",
            ink_3: "#969696",
            ink_on_brand: "#ffffff",
            link: "#6ea2f7",
            line: "#262626",
            line_strong: "#333333",
            field_edge: "#6f6f6f",
            action: "#2b7ff5",
            action_hover: "#4a93f7",
            action_press: "#1b6fea",
            action_soft: "#1a2333",
            action_soft_ink: "#6ea2f7",
            focus: "#ffffff59",
            added_ink: "#7fdcaa",
            added_bg: "#12241a",
            added_edge: "#3fae77",
            removed_ink: "#ffa3ae",
            removed_bg: "#2b1518",
            removed_edge: "#e0596b",
            changed_ink: "#f3c969",
            changed_bg: "#2a220f",
            changed_edge: "#c99a2e",
            refused_ink: "#c4c9d1",
            refused_bg: "#222222",
            refused_edge: "#8a919c",
            accent: a.accent,
            accent_hover: a.hover,
            accent_ink: a.ink,
            accent_soft: a.soft,
            on_accent: a.on_accent,
            font_ui: crate::font::UI,
            font_mono: FONT_MONO,
        }
    }

    /// Every token as `(css name, value)`, with the design system's names.
    pub fn css_vars(&self) -> Vec<(&'static str, &'static str)> {
        vec![
            ("--q-app-bg", self.app_bg),
            ("--q-bg", self.bg),
            ("--q-surface", self.surface),
            ("--q-surface-sunken", self.surface_sunken),
            ("--q-surface-hover", self.surface_hover),
            ("--q-surface-selected", self.surface_selected),
            ("--q-surface-overlay", self.surface_overlay),
            ("--q-field", self.field),
            ("--q-ink", self.ink),
            ("--q-ink-2", self.ink_2),
            ("--q-ink-3", self.ink_3),
            ("--q-ink-on-brand", self.ink_on_brand),
            ("--q-link", self.link),
            ("--q-line", self.line),
            ("--q-line-strong", self.line_strong),
            ("--q-field-edge", self.field_edge),
            ("--q-action", self.action),
            ("--q-action-hover", self.action_hover),
            ("--q-action-press", self.action_press),
            ("--q-action-soft", self.action_soft),
            ("--q-action-soft-ink", self.action_soft_ink),
            ("--q-focus", self.focus),
            ("--q-added-ink", self.added_ink),
            ("--q-added-bg", self.added_bg),
            ("--q-added-edge", self.added_edge),
            ("--q-removed-ink", self.removed_ink),
            ("--q-removed-bg", self.removed_bg),
            ("--q-removed-edge", self.removed_edge),
            ("--q-changed-ink", self.changed_ink),
            ("--q-changed-bg", self.changed_bg),
            ("--q-changed-edge", self.changed_edge),
            ("--q-refused-ink", self.refused_ink),
            ("--q-refused-bg", self.refused_bg),
            ("--q-refused-edge", self.refused_edge),
            ("--q-app-accent", self.accent),
            ("--q-app-accent-hover", self.accent_hover),
            ("--q-app-accent-ink", self.accent_ink),
            ("--q-app-accent-soft", self.accent_soft),
            ("--q-app-on-accent", self.on_accent),
            ("--q-font-ui", self.font_ui),
            ("--q-font-mono", self.font_mono),
        ]
    }

    /// Look one token up by its css name.
    pub fn var(&self, name: &str) -> Option<&'static str> {
        self.css_vars()
            .into_iter()
            .find(|(n, _)| *n == name)
            .map(|(_, v)| v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_is_the_default_mode() {
        assert_eq!(Mode::default(), Mode::Light);
    }

    #[test]
    fn switching_mode_keeps_the_app_and_changes_every_surface() {
        let light = Theme::new(Mode::Light, Some(AppId::Voltage));
        let dark = light.toggled();
        assert_eq!(dark.mode, Mode::Dark);
        assert_eq!(dark.app, Some(AppId::Voltage));
        assert_eq!(dark.accent, "#2b7ff5");
        assert_eq!(dark.var("--q-bg"), Some("#111111"));
        assert_eq!(dark.toggled(), light);
        for name in [
            "--q-bg",
            "--q-surface",
            "--q-ink",
            "--q-line",
        ] {
            assert_ne!(light.var(name), dark.var(name), "{name} did not switch");
        }
    }

    /// WCAG 2.1 asks 4.5 to 1 of small text. The pale ink was at 4.2 on a row under the pointer.
    #[test]
    fn small_text_can_be_read_on_every_surface() {
        let light = |hex: &str| {
            let of = |i: usize| {
                let v = f64::from(u8::from_str_radix(&hex[i..i + 2], 16).unwrap()) / 255.;
                if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
            };
            0.2126 * of(1) + 0.7152 * of(3) + 0.0722 * of(5)
        };
        for mode in [Mode::Light, Mode::Dark] {
            let t = Theme::new(mode, None);
            for ink in [t.ink_2, t.ink_3] {
                for on in [t.app_bg, t.bg, t.surface, t.surface_sunken, t.surface_hover, t.surface_selected, t.surface_overlay, t.field] {
                    let (a, b) = (light(ink), light(on));
                    let ratio = (a.max(b) + 0.05) / (a.min(b) + 0.05);
                    assert!(ratio >= 4.5, "{ink} on {on}, {mode:?}: {ratio:.2}");
                }
            }
        }
    }

    #[test]
    fn every_app_has_the_one_blue_in_both_modes() {
        for mode in [Mode::Light, Mode::Dark] {
            assert!(AppId::ALL.iter().all(|a| a.accent(mode).accent.eq_ignore_ascii_case(crate::accent::BLUE)));
        }
    }

    #[test]
    fn css_names_are_design_system_names_and_unique() {
        let t = Theme::new(Mode::Light, Some(AppId::Kernel));
        let vars = t.css_vars();
        assert!(vars
            .iter()
            .all(|(n, v)| n.starts_with("--q-") && !v.is_empty()));
        let mut names: Vec<_> = vars.iter().map(|(n, _)| *n).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), vars.len());
        assert_eq!(t.var("--q-app-accent"), Some("#2b7ff5"));
        assert_eq!(t.var("--q-nope"), None);
    }

    #[test]
    fn no_app_falls_back_to_the_action_blue() {
        let t = Theme::new(Mode::Light, None);
        assert_eq!(t.accent, t.action);
    }
}
