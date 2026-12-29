//! Tool windows: a strip of tool buttons at the left (and one at the right), and the panels they open and close,
//! docked at the left, the right and the bottom. Which panel is open at each place, and how wide or tall it is, is
//! remembered, so a panel closed today is still closed after a restart. Regions are split by a little room of the soft grey, never by a line.
//! The app says which tools there are and what is in them; the kit draws the strip, the edges and the heads.

use std::path::PathBuf;

use gpui::{AnyElement, CursorStyle, Div, ElementId, SharedString, Stateful, div, prelude::*, px};
use quarter_shell::theme::Theme;
use serde_json::{Value, json};

use crate::look::{c, small_title};
use crate::scale;

/// How wide the edge between two panels is where it can be taken with the mouse. Only its middle line is drawn.
pub const GRIP: f32 = 8.;
/// No panel is remembered smaller or larger than this. [`fit`] holds it inside the window that has it.
pub const MIN: f32 = 80.;
pub const MAX: f32 = 4000.;

/// A remembered size, held inside the room of this window: at least `least`, at most `share` of `room`.
pub fn fit(size: f32, least: f32, share: f32, room: f32) -> f32 {
    size.min((room * share).max(least)).max(least)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Left,
    Right,
    Bottom,
}

impl Place {
    fn ix(self) -> usize {
        self as usize
    }

    fn key(self) -> &'static str {
        ["left", "right", "bottom"][self.ix()]
    }
}

/// Which tool is open at each place and how big each panel is, kept in a small file.
#[derive(Clone, Debug, PartialEq)]
pub struct Dock {
    open: [Option<String>; 3],
    sizes: [f32; 3],
    file: Option<PathBuf>,
}

impl Dock {
    /// What `file` remembers, or `open` and `sizes` when it remembers nothing or cannot be read. Without a file nothing
    /// is kept.
    pub fn load(file: Option<PathBuf>, open: [Option<&str>; 3], sizes: [f32; 3]) -> Dock {
        let mut d = Dock { open: open.map(|o| o.map(String::from)), sizes, file };
        let kept: Option<Value> = d.file.as_ref().and_then(|f| std::fs::read_to_string(f).ok()).and_then(|t| serde_json::from_str(&t).ok());
        if let Some(Value::Object(m)) = kept {
            for p in [Place::Left, Place::Right, Place::Bottom] {
                match m.get(p.key()) {
                    Some(Value::String(s)) if !s.is_empty() => d.open[p.ix()] = Some(s.clone()),
                    Some(Value::Null) => d.open[p.ix()] = None,
                    _ => {}
                }
                if let Some(v) = m.get("sizes").and_then(|s| s.get(p.key())).and_then(Value::as_f64).filter(|v| v.is_finite() && *v > 0.) {
                    d.sizes[p.ix()] = (v as f32).clamp(MIN, MAX);
                }
            }
        }
        d
    }

    /// The tool open at `place`, if one is.
    pub fn shown(&self, place: Place) -> Option<&str> {
        self.open[place.ix()].as_deref()
    }

    pub fn is_open(&self, place: Place, tool: &str) -> bool {
        self.shown(place) == Some(tool)
    }

    /// A press on a tool's button: it opens, or closes when it is the one open. True when it is open now.
    pub fn toggle(&mut self, place: Place, tool: &str) -> bool {
        let now = if self.is_open(place, tool) { None } else { Some(tool) };
        self.set(place, now);
        now.is_some()
    }

    /// Opens a tool at `place`, or closes the place with `None`. Written down only when it changed.
    pub fn set(&mut self, place: Place, tool: Option<&str>) {
        if self.shown(place) != tool {
            self.open[place.ix()] = tool.map(String::from);
            self.save();
        }
    }

    pub fn size(&self, place: Place) -> f32 {
        self.sizes[place.ix()]
    }

    /// While an edge is dragged. Nothing is written until [`Dock::save`], when the mouse lets go.
    pub fn resize(&mut self, place: Place, to: f32) {
        self.sizes[place.ix()] = to;
    }

    /// Writes what is open and the sizes. A file that cannot be written only means it is not remembered.
    pub fn save(&self) {
        let Some(f) = &self.file else { return };
        let mut m = serde_json::Map::new();
        let mut sizes = serde_json::Map::new();
        for p in [Place::Left, Place::Right, Place::Bottom] {
            m.insert(p.key().into(), self.shown(p).map_or(Value::Null, |s| json!(s)));
            sizes.insert(p.key().into(), json!(self.size(p).round()));
        }
        m.insert("sizes".into(), Value::Object(sizes));
        if let Some(dir) = f.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(f, Value::Object(m).to_string());
    }
}

/// The strip of tool buttons: `top` from the top, `bottom` from the bottom, 44 px wide. No line beside it.
pub fn strip(t: &Theme, place: Place, top: impl IntoIterator<Item = AnyElement>, bottom: impl IntoIterator<Item = AnyElement>) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_none()
        .items_center()
        .gap(px(scale::S1))
        .w(px(scale::STRIP))
        .h_full()
        .py(px(scale::S1))
        .bg(c(t.app_bg))
        .children(top)
        .child(div().flex_1())
        .children(bottom)
}

/// The edge between two regions: a 1 px line, with room around it to take it with the mouse. `tall` is an edge that
/// runs from top to bottom. The app adds what a drag does.
pub fn grip(t: &Theme, id: impl Into<ElementId>, tall: bool, dragged: bool) -> Stateful<Div> {
    // No line at rest: only while it is dragged does the edge show, in the accent.
    let line = c(if dragged { t.action } else { "#00000000" });
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .bg(c(crate::tokens::colour(t, "canvas")))
        .when(tall, |d| d.w(px(GRIP)).h_full().cursor(CursorStyle::ResizeLeftRight).child(div().w(px(scale::LINE)).h_full().bg(line)))
        .when(!tall, |d| d.h(px(GRIP)).w_full().cursor(CursorStyle::ResizeUpDown).child(div().h(px(scale::LINE)).w_full().bg(line)))
}

/// A docked panel: the surface, no rounded box around it. Its edges are the grips and lines next to it.
pub fn panel(t: &Theme) -> Div {
    div().flex().flex_col().bg(c(t.surface)).rounded(px(RADIUS)).overflow_hidden()
}

/// A region of a page: the white surface with soft round corners, no line. Put regions side by side in [`split`]; the
/// room between them is the window's grey.
pub fn region(t: &Theme) -> Div {
    div().bg(c(t.surface)).rounded(px(RADIUS)).overflow_hidden()
}

/// The corners of a region.
pub const RADIUS: f32 = 12.;

/// A whole page of regions beside the rail, as Kernel has it: the window's grey at the right and the bottom, as between
/// them. The rail is at the left and the top bar above, so no room there.
pub fn page(t: &Theme) -> Div {
    div().flex().pr(px(scale::GAP)).pb(px(scale::GAP)).bg(c(crate::tokens::colour(t, "canvas")))
}

/// A row of regions with a little room between each two, of the window's soft grey. No line: spacing separates them.
pub fn split(t: &Theme) -> Div {
    div().flex().gap(px(scale::GAP)).bg(c(crate::tokens::colour(t, "canvas")))
}

/// The head of a docked panel: its name at the left, its own buttons at the right. No line below.
pub fn head(t: &Theme, title: impl Into<SharedString>, buttons: impl IntoIterator<Item = AnyElement>) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(scale::S1))
        .h(px(scale::TAB))
        .pl(px(scale::S3))
        .pr(px(scale::S1))
        .child(small_title(t, title).text_size(px(scale::LABEL)))
        .child(div().flex_1())
        .children(buttons)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("quarter-dock-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d.join("dock.json")
    }

    #[test]
    fn a_press_opens_a_tool_and_the_second_press_closes_it() {
        let mut d = Dock::load(None, [None, None, None], [260., 400., 220.]);
        assert!(d.toggle(Place::Left, "files"));
        assert_eq!(d.shown(Place::Left), Some("files"));
        assert!(d.toggle(Place::Left, "git"), "another tool takes the place");
        assert_eq!(d.shown(Place::Left), Some("git"));
        assert!(!d.toggle(Place::Left, "git"));
        assert_eq!(d.shown(Place::Left), None);
    }

    #[test]
    fn a_closed_panel_stays_closed_after_a_restart() {
        let f = file("closed");
        let mut d = Dock::load(Some(f.clone()), [Some("files"), None, None], [260., 400., 220.]);
        assert_eq!(d.shown(Place::Left), Some("files"), "the first start has the defaults");
        d.toggle(Place::Left, "files");
        d.set(Place::Right, Some("agent"));
        let again = Dock::load(Some(f.clone()), [Some("files"), None, None], [260., 400., 220.]);
        assert_eq!(again.shown(Place::Left), None, "closed stays closed");
        assert_eq!(again.shown(Place::Right), Some("agent"));
        let _ = std::fs::remove_dir_all(f.parent().unwrap());
    }

    #[test]
    fn sizes_are_kept_when_the_mouse_lets_go() {
        let f = file("sizes");
        let mut d = Dock::load(Some(f.clone()), [None, None, None], [260., 400., 220.]);
        d.resize(Place::Bottom, 301.4);
        assert_eq!(Dock::load(Some(f.clone()), [None, None, None], [260., 400., 220.]).size(Place::Bottom), 220., "not while it is dragged");
        d.save();
        assert_eq!(Dock::load(Some(f.clone()), [None, None, None], [260., 400., 220.]).size(Place::Bottom), 301.);
        let _ = std::fs::remove_dir_all(f.parent().unwrap());
    }

    #[test]
    fn a_huge_size_is_held_inside_the_window() {
        let f = file("huge");
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(&f, r#"{"left":"files","sizes":{"left":1e9,"bottom":-5}}"#).unwrap();
        let d = Dock::load(Some(f.clone()), [None, None, None], [260., 400., 220.]);
        assert_eq!(d.size(Place::Left), MAX);
        assert_eq!(d.size(Place::Bottom), 220., "a size below nothing is no size");
        assert_eq!(fit(d.size(Place::Left), 180., 0.4, 900.), 360.);
        assert_eq!(fit(100., 180., 0.4, 900.), 180.);
        let _ = std::fs::remove_dir_all(f.parent().unwrap());
    }

    #[test]
    fn a_broken_file_gives_the_defaults() {
        let f = file("broken");
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(&f, "{ not json").unwrap();
        let d = Dock::load(Some(f.clone()), [Some("files"), None, None], [260., 400., 220.]);
        assert_eq!(d.shown(Place::Left), Some("files"));
        assert_eq!(d.size(Place::Left), 260.);
        let _ = std::fs::remove_dir_all(f.parent().unwrap());
    }
}
