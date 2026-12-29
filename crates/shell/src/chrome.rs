//! The window chrome around the editor: tool strip, bottom panels, status bar.

/// Where a tool strip item sits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StripGroup {
    /// Top of the strip: views of the side tree (project, runs, checkpoints).
    Top,
    /// Bottom of the strip: bottom panel toggles and settings.
    Bottom,
}

/// One icon on the tool strip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StripItem {
    pub id: String,
    /// Tooltip text.
    pub title: String,
    /// Icon name from the design system icon set.
    pub icon: String,
    pub group: StripGroup,
    /// The command the click runs.
    pub command: String,
}

/// The slim strip on the left. At most one item per group is pressed.
#[derive(Debug, Clone, Default)]
pub struct ToolStrip {
    items: Vec<StripItem>,
    pressed_top: Option<String>,
    pressed_bottom: Option<String>,
}

impl ToolStrip {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(&mut self, id: &str, title: &str, icon: &str, group: StripGroup, command: &str) {
        self.items.push(StripItem {
            id: id.into(),
            title: title.into(),
            icon: icon.into(),
            group,
            command: command.into(),
        });
    }

    pub fn items(&self, group: StripGroup) -> impl Iterator<Item = &StripItem> {
        self.items.iter().filter(move |i| i.group == group)
    }

    fn slot(&mut self, group: StripGroup) -> &mut Option<String> {
        match group {
            StripGroup::Top => &mut self.pressed_top,
            StripGroup::Bottom => &mut self.pressed_bottom,
        }
    }

    /// Click an item: press it, or unpress it if it was pressed. Returns its command.
    pub fn click(&mut self, id: &str) -> Option<String> {
        let item = self.items.iter().find(|i| i.id == id)?.clone();
        let slot = self.slot(item.group);
        if slot.as_deref() == Some(id) {
            *slot = None;
        } else {
            *slot = Some(id.to_string());
        }
        Some(item.command)
    }

    pub fn is_pressed(&self, id: &str) -> bool {
        self.pressed_top.as_deref() == Some(id) || self.pressed_bottom.as_deref() == Some(id)
    }
}

/// One docked panel at the bottom: problems, runs, agent log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Panel {
    pub id: String,
    pub title: String,
    /// A count on the panel's tab, such as the number of problems.
    pub badge: Option<u32>,
}

/// The bottom panel area. One panel shows at a time, or none.
#[derive(Debug, Clone)]
pub struct BottomPanels {
    panels: Vec<Panel>,
    open: Option<String>,
    /// Height in logical pixels, clamped to `MIN_HEIGHT..`.
    height: u32,
}

impl Default for BottomPanels {
    fn default() -> Self {
        BottomPanels {
            panels: Vec::new(),
            open: None,
            height: 240,
        }
    }
}

impl BottomPanels {
    pub const MIN_HEIGHT: u32 = 80;

    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(&mut self, id: &str, title: &str) {
        self.panels.push(Panel {
            id: id.into(),
            title: title.into(),
            badge: None,
        });
    }

    pub fn panels(&self) -> &[Panel] {
        &self.panels
    }

    pub fn open(&self) -> Option<&Panel> {
        self.open
            .as_deref()
            .and_then(|id| self.panels.iter().find(|p| p.id == id))
    }

    /// Show a panel, or hide it if it is the one showing.
    pub fn toggle(&mut self, id: &str) -> bool {
        if !self.panels.iter().any(|p| p.id == id) {
            return false;
        }
        if self.open.as_deref() == Some(id) {
            self.open = None;
        } else {
            self.open = Some(id.into());
        }
        true
    }

    pub fn hide(&mut self) {
        self.open = None;
    }

    pub fn set_badge(&mut self, id: &str, badge: Option<u32>) {
        if let Some(p) = self.panels.iter_mut().find(|p| p.id == id) {
            p.badge = badge;
        }
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn resize(&mut self, height: u32) {
        self.height = height.max(Self::MIN_HEIGHT);
    }
}

/// Which side of the status bar a segment sits on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

/// How a segment is coloured, mapped to the `--q-added/changed/removed/refused` tokens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Neutral,
    Ok,
    Warn,
    Bad,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Segment {
    pub id: String,
    pub text: String,
    pub side: Side,
    /// Lower comes first (leftmost on the left, rightmost on the right is the highest).
    pub order: i32,
    pub tone: Tone,
}

/// One line at the bottom: account, engine, sync state, cursor.
#[derive(Debug, Clone, Default)]
pub struct StatusBar {
    segments: Vec<Segment>,
}

impl StatusBar {
    pub fn new() -> Self {
        Self::default()
    }

    /// Add or replace a segment by id.
    pub fn set(&mut self, id: &str, text: &str, side: Side, order: i32, tone: Tone) {
        let seg = Segment {
            id: id.into(),
            text: text.into(),
            side,
            order,
            tone,
        };
        match self.segments.iter_mut().find(|s| s.id == id) {
            Some(s) => *s = seg,
            None => self.segments.push(seg),
        }
    }

    /// Change only the text and tone of an existing segment.
    pub fn update(&mut self, id: &str, text: &str, tone: Tone) -> bool {
        match self.segments.iter_mut().find(|s| s.id == id) {
            Some(s) => {
                s.text = text.into();
                s.tone = tone;
                true
            }
            None => false,
        }
    }

    pub fn remove(&mut self, id: &str) -> bool {
        let n = self.segments.len();
        self.segments.retain(|s| s.id != id);
        self.segments.len() != n
    }

    /// The segments of one side in draw order.
    pub fn side(&self, side: Side) -> Vec<&Segment> {
        let mut v: Vec<&Segment> = self.segments.iter().filter(|s| s.side == side).collect();
        v.sort_by_key(|s| s.order);
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_presses_one_per_group_and_click_again_unpresses() {
        let mut s = ToolStrip::new();
        s.add("project", "Project", "folder", StripGroup::Top, "view.tree");
        s.add("runs", "Runs", "play", StripGroup::Top, "view.runs");
        s.add(
            "problems",
            "Problems",
            "alert",
            StripGroup::Bottom,
            "panel.problems",
        );
        assert_eq!(s.click("project").as_deref(), Some("view.tree"));
        s.click("problems");
        s.click("runs");
        assert!(!s.is_pressed("project"));
        assert!(s.is_pressed("runs") && s.is_pressed("problems"));
        s.click("runs");
        assert!(!s.is_pressed("runs"));
        assert_eq!(s.click("nope"), None);
        assert_eq!(s.items(StripGroup::Top).count(), 2);
    }

    #[test]
    fn panels_show_one_at_a_time() {
        let mut p = BottomPanels::new();
        p.add("problems", "Problems");
        p.add("agent", "Agent log");
        assert!(p.open().is_none());
        p.toggle("problems");
        p.toggle("agent");
        assert_eq!(p.open().unwrap().id, "agent");
        p.toggle("agent");
        assert!(p.open().is_none());
        assert!(!p.toggle("missing"));
        p.set_badge("problems", Some(3));
        assert_eq!(p.panels()[0].badge, Some(3));
        p.resize(10);
        assert_eq!(p.height(), BottomPanels::MIN_HEIGHT);
    }

    #[test]
    fn status_bar_orders_by_side_and_replaces_by_id() {
        let mut b = StatusBar::new();
        b.set("engine", "Engine ready", Side::Left, 10, Tone::Ok);
        b.set("account", "Signed in", Side::Left, 0, Tone::Neutral);
        b.set("sync", "Offline, 12 days left", Side::Right, 0, Tone::Warn);
        let left: Vec<_> = b.side(Side::Left).iter().map(|s| s.id.as_str()).collect();
        assert_eq!(left, ["account", "engine"]);
        b.set("engine", "Engine refused", Side::Left, 10, Tone::Bad);
        assert_eq!(b.side(Side::Left).len(), 2);
        assert!(b.update("sync", "Synced", Tone::Ok));
        assert_eq!(b.side(Side::Right)[0].text, "Synced");
        assert!(b.remove("sync"));
        assert!(!b.remove("sync"));
    }
}
