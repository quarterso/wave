//! The app shell every Quarter app shares, with no UI toolkit in it.
//!
//! The IDE layout model as plain data: tool strip, side tree, tabs, bottom panels,
//! status bar, command palette (registry, fuzzy filter, keybindings), and light and dark
//! theme tokens named as in design system v1 (`--q-*`) with each app's accent.
//! The GPUI (or Slint) layer draws them later; nothing here depends on either.

use std::collections::BTreeMap;

/// The five fixed regions of every app window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Region {
    /// The narrow strip of tool icons on the left.
    ToolStrip,
    /// The project tree: files, runs, checkpoints.
    Tree,
    /// The editor tabs in the middle.
    Tabs,
    /// Docked panels at the bottom: problems, runs, agent log.
    BottomPanels,
    /// One line at the bottom: account, engine, sync state.
    StatusBar,
}

impl Region {
    pub const ALL: [Region; 5] = [
        Region::ToolStrip,
        Region::Tree,
        Region::Tabs,
        Region::BottomPanels,
        Region::StatusBar,
    ];
}

/// Which regions are shown. All are shown by default.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    visible: BTreeMap<Region, bool>,
}

impl Default for Layout {
    fn default() -> Self {
        Layout {
            visible: Region::ALL.iter().map(|r| (*r, true)).collect(),
        }
    }
}

impl Layout {
    pub fn is_visible(&self, r: Region) -> bool {
        self.visible.get(&r).copied().unwrap_or(false)
    }

    /// Hide or show a region. The tabs always stay: an app with no editor is not an app.
    pub fn toggle(&mut self, r: Region) {
        if r == Region::Tabs {
            return;
        }
        let v = self.is_visible(r);
        self.visible.insert(r, !v);
    }
}

pub mod release;
pub mod chrome;
pub mod font;
pub mod keymap;
pub mod palette;
pub mod tabs;
pub mod theme;
pub mod tree;

pub use chrome::{
    BottomPanels, Panel, Segment, Side, StatusBar, StripGroup, StripItem, Tone, ToolStrip,
};
pub use keymap::{base_keymap, Chord, Conflict, KeyError, Keymap, Mods};
pub use palette::{
    base_palette, fuzzy_score, Capability, Command, DuplicateCommand, Match, Palette,
};
pub use tabs::{CloseError, Tab, Tabs};
pub use theme::{Accent, AppId, Mode, Theme};
pub use tree::{Node, NodeId, NodeKind, Row, Tree};

/// The colour of every mark: the blue of the Quarter logo, the same for all the apps.
pub mod accent {
    pub const BLUE: &str = "#2B7FF5";
    pub const VOLTAGE: &str = BLUE;
    pub const PILOT: &str = BLUE;
    pub const STATICS: &str = BLUE;
    /// The working name of Statics. Kept until `apps/collet` is renamed.
    pub const COLLET: &str = STATICS;
    pub const KERNEL: &str = BLUE;
    pub const ENTROPY: &str = BLUE;
    pub const HUB: &str = BLUE;
}

/// An app's identity: what it prints and the accent it draws with.
#[derive(Debug, Clone)]
pub struct AppInfo {
    pub name: &'static str,
    pub discipline: &'static str,
    pub accent: &'static str,
}

impl AppInfo {
    /// The identity of one of the suite's apps.
    pub fn of(app: AppId) -> AppInfo {
        AppInfo {
            name: app.name(),
            discipline: app.discipline(),
            accent: app.accent(Mode::Light).accent,
        }
    }

    /// "Voltage": an app is called by its name alone. The hub is "Quarter Hub".
    pub fn title(&self) -> String {
        self.name.to_string()
    }
}

/// Print the app's title and its palette. What every app binary does for now.
pub fn describe(app: &AppInfo, palette: &Palette) -> String {
    let mut out = format!("{} ({})\n", app.title(), app.discipline);
    for c in palette.iter() {
        out.push_str(&format!("  {:<28} {}\n", c.id, c.title));
    }
    out
}

/// The whole window model for one app: every region's state plus palette, keys and theme.
#[derive(Debug, Clone)]
pub struct Shell {
    pub app: AppId,
    pub layout: Layout,
    pub tool_strip: ToolStrip,
    pub tree: Tree,
    pub tabs: Tabs,
    pub panels: BottomPanels,
    pub status: StatusBar,
    pub palette: Palette,
    pub keymap: Keymap,
    mode: Mode,
}

/// What running a command did, for the view to react to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// The shell handled it.
    Done,
    /// The shell refused (for example closing a tab with unsaved changes).
    Refused(String),
    /// Not a shell command: the app handles it.
    App(String),
    Unknown(String),
}

impl Shell {
    /// A new window in light mode with the base palette, keymap, strip and panels.
    pub fn new(app: AppId) -> Shell {
        let mut tool_strip = ToolStrip::new();
        tool_strip.add("project", "Project", "folder", StripGroup::Top, "view.tree");
        tool_strip.add(
            "problems",
            "Problems",
            "alert",
            StripGroup::Bottom,
            "panel.problems",
        );
        tool_strip.add(
            "agent",
            "Agent log",
            "sparkle",
            StripGroup::Bottom,
            "panel.agent",
        );
        let mut panels = BottomPanels::new();
        panels.add("problems", "Problems");
        panels.add("runs", "Runs");
        panels.add("agent", "Agent log");
        let mut status = StatusBar::new();
        status.set("account", "Not signed in", Side::Left, 0, Tone::Warn);
        status.set("engine", "Engine idle", Side::Left, 10, Tone::Neutral);
        Shell {
            app,
            layout: Layout::default(),
            tool_strip,
            tree: Tree::new(),
            tabs: Tabs::new(),
            panels,
            status,
            palette: base_palette(),
            keymap: base_keymap(),
            mode: Mode::default(),
        }
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    pub fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
    }

    /// The resolved tokens for this app in the current mode.
    pub fn theme(&self) -> Theme {
        Theme::new(self.mode, Some(self.app))
    }

    /// Run a command by id. Shell commands change state here; others go back to the app.
    pub fn run(&mut self, id: &str) -> Outcome {
        match id {
            "view.theme" => self.mode = self.mode.toggled(),
            "view.tree" => self.layout.toggle(Region::Tree),
            "view.panels" => {
                if self.panels.open().is_some() {
                    self.panels.hide();
                } else if let Some(first) = self.panels.panels().first().map(|p| p.id.clone()) {
                    self.panels.toggle(&first);
                }
            }
            "tab.next" => self.tabs.cycle(true),
            "tab.prev" => self.tabs.cycle(false),
            "tab.close" => {
                if let Some(key) = self.tabs.active().map(|t| t.key.clone()) {
                    if let Err(e) = self.tabs.close(&key) {
                        return Outcome::Refused(format!("{e:?}"));
                    }
                }
            }
            _ if id.starts_with("panel.") => {
                if !self.panels.toggle(&id["panel.".len()..]) {
                    return Outcome::Unknown(id.into());
                }
            }
            _ if self.palette.get(id).is_some() => return Outcome::App(id.into()),
            _ => return Outcome::Unknown(id.into()),
        }
        Outcome::Done
    }

    /// A key press: look the chord up and run what it is bound to.
    pub fn key(&mut self, chord: &str) -> Option<Outcome> {
        let c = Chord::parse(chord).ok()?;
        let id = self.keymap.lookup(&c)?.to_string();
        Some(self.run(&id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_regions_start_visible_and_tabs_never_hide() {
        let mut l = Layout::default();
        assert!(Region::ALL.iter().all(|r| l.is_visible(*r)));
        l.toggle(Region::Tree);
        assert!(!l.is_visible(Region::Tree));
        l.toggle(Region::Tabs);
        assert!(l.is_visible(Region::Tabs));
    }

    #[test]
    fn palette_search_is_case_blind() {
        let mut p = base_palette();
        p.register("x.compare", "Compare two BOMs", Capability::Compare)
            .unwrap();
        let hits: Vec<_> = p.search("bom").iter().map(|c| c.id.clone()).collect();
        assert_eq!(hits, ["x.compare"]);
    }

    #[test]
    fn titles() {
        let v = AppInfo {
            name: "Voltage",
            discipline: "electrical",
            accent: accent::VOLTAGE,
        };
        assert_eq!(v.title(), "Voltage");
        let h = AppInfo {
            name: "Hub",
            discipline: "launcher",
            accent: accent::HUB,
        };
        assert_eq!(h.title(), "Hub");
        assert_eq!(Theme::light(accent::HUB).accent, "#2B7FF5");
    }

    #[test]
    fn app_info_of_uses_frozen_names() {
        assert_eq!(AppInfo::of(AppId::Statics).title(), "Statics");
        assert_eq!(AppInfo::of(AppId::Hub).title(), "Hub");
        assert_eq!(accent::COLLET, accent::STATICS);
        assert!(AppInfo::of(AppId::Voltage)
            .accent
            .eq_ignore_ascii_case(accent::VOLTAGE));
    }

    #[test]
    fn shell_switches_theme_by_key_and_by_command() {
        let mut s = Shell::new(AppId::Entropy);
        assert_eq!(s.mode(), Mode::Light);
        assert_eq!(s.theme().accent, "#2b7ff5");
        assert_eq!(s.key("Cmd+Alt+T"), Some(Outcome::Done));
        assert_eq!(s.mode(), Mode::Dark);
        assert_eq!(s.theme().accent, "#2b7ff5");
        assert_eq!(s.run("view.theme"), Outcome::Done);
        assert_eq!(s.mode(), Mode::Light);
    }

    #[test]
    fn shell_routes_tabs_panels_and_app_commands() {
        let mut s = Shell::new(AppId::Voltage);
        s.palette
            .register(
                "voltage.compare-bom",
                "Compare two BOMs",
                Capability::Compare,
            )
            .unwrap();
        s.tabs.open("boards/main/bom.csv", "bom.csv");
        s.tabs.set_dirty("boards/main/bom.csv", true);
        assert!(matches!(s.key("Cmd+W"), Some(Outcome::Refused(_))));
        assert_eq!(s.tabs.len(), 1);
        s.tabs.set_dirty("boards/main/bom.csv", false);
        assert_eq!(s.key("cmd+w"), Some(Outcome::Done));
        assert!(s.tabs.is_empty());
        assert_eq!(s.run("view.panels"), Outcome::Done);
        assert_eq!(s.panels.open().unwrap().id, "problems");
        assert_eq!(s.run("panel.agent"), Outcome::Done);
        assert_eq!(s.panels.open().unwrap().id, "agent");
        assert_eq!(s.run("view.tree"), Outcome::Done);
        assert!(!s.layout.is_visible(Region::Tree));
        assert_eq!(
            s.run("voltage.compare-bom"),
            Outcome::App("voltage.compare-bom".into())
        );
        assert_eq!(s.run("nope"), Outcome::Unknown("nope".into()));
        assert_eq!(s.key("Cmd+Shift+F12"), None);
    }
}
