//! Editor tabs: open, activate, mark dirty, close (refusing unsaved work unless forced).

/// One open tab. `key` is what makes it unique: a path, or `run:<id>`, or `diff:<a>..<b>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tab {
    pub key: String,
    pub title: String,
    pub dirty: bool,
    pub pinned: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CloseError {
    NotOpen(String),
    /// The tab has unsaved changes. The view asks the person, then calls `force_close`.
    Unsaved(String),
}

/// The tab strip. At most one tab is active; there is an active tab whenever any is open.
#[derive(Debug, Clone, Default)]
pub struct Tabs {
    tabs: Vec<Tab>,
    active: Option<usize>,
}

impl Tabs {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.tabs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tabs.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &Tab> {
        self.tabs.iter()
    }

    pub fn active(&self) -> Option<&Tab> {
        self.active.map(|i| &self.tabs[i])
    }

    fn index(&self, key: &str) -> Option<usize> {
        self.tabs.iter().position(|t| t.key == key)
    }

    /// Open a tab after the active one and make it active. If it is already open, just
    /// activate it. Returns true if a new tab was created.
    pub fn open(&mut self, key: &str, title: &str) -> bool {
        if let Some(i) = self.index(key) {
            self.active = Some(i);
            return false;
        }
        let at = self.active.map(|i| i + 1).unwrap_or(self.tabs.len());
        self.tabs.insert(
            at,
            Tab {
                key: key.to_string(),
                title: title.to_string(),
                dirty: false,
                pinned: false,
            },
        );
        self.active = Some(at);
        true
    }

    pub fn activate(&mut self, key: &str) -> bool {
        match self.index(key) {
            Some(i) => {
                self.active = Some(i);
                true
            }
            None => false,
        }
    }

    pub fn set_dirty(&mut self, key: &str, dirty: bool) -> bool {
        match self.index(key) {
            Some(i) => {
                self.tabs[i].dirty = dirty;
                true
            }
            None => false,
        }
    }

    pub fn set_pinned(&mut self, key: &str, pinned: bool) -> bool {
        match self.index(key) {
            Some(i) => {
                self.tabs[i].pinned = pinned;
                true
            }
            None => false,
        }
    }

    pub fn dirty_keys(&self) -> Vec<&str> {
        self.tabs
            .iter()
            .filter(|t| t.dirty)
            .map(|t| t.key.as_str())
            .collect()
    }

    /// Close a clean tab. A dirty one is refused with `Unsaved`.
    pub fn close(&mut self, key: &str) -> Result<Tab, CloseError> {
        let i = self
            .index(key)
            .ok_or_else(|| CloseError::NotOpen(key.to_string()))?;
        if self.tabs[i].dirty {
            return Err(CloseError::Unsaved(key.to_string()));
        }
        Ok(self.remove_at(i))
    }

    /// Close even with unsaved changes. The person already said discard.
    pub fn force_close(&mut self, key: &str) -> Result<Tab, CloseError> {
        let i = self
            .index(key)
            .ok_or_else(|| CloseError::NotOpen(key.to_string()))?;
        Ok(self.remove_at(i))
    }

    /// Close every clean, unpinned tab but `key`. Returns the keys it left open
    /// because they were dirty.
    pub fn close_others(&mut self, key: &str) -> Vec<String> {
        let keep = key.to_string();
        let others: Vec<String> = self
            .tabs
            .iter()
            .filter(|t| t.key != keep && !t.pinned)
            .map(|t| t.key.clone())
            .collect();
        let mut kept = Vec::new();
        for k in others {
            if let Err(CloseError::Unsaved(k)) = self.close(&k) {
                kept.push(k);
            }
        }
        self.activate(&keep);
        kept
    }

    /// Removing the active tab activates its right neighbour, else its left one.
    fn remove_at(&mut self, i: usize) -> Tab {
        let tab = self.tabs.remove(i);
        self.active = match self.active {
            _ if self.tabs.is_empty() => None,
            Some(a) if a == i => Some(i.min(self.tabs.len() - 1)),
            Some(a) if a > i => Some(a - 1),
            other => other,
        };
        tab
    }

    /// Ctrl+Tab and Ctrl+Shift+Tab: cycle, wrapping at the ends.
    pub fn cycle(&mut self, forward: bool) {
        let n = self.tabs.len();
        if let Some(a) = self.active {
            self.active = Some(if forward {
                (a + 1) % n
            } else {
                (a + n - 1) % n
            });
        }
    }

    /// Drag a tab to a new position. The active tab stays the same tab.
    pub fn move_tab(&mut self, key: &str, to: usize) -> bool {
        let Some(from) = self.index(key) else {
            return false;
        };
        let active_key = self.active().map(|t| t.key.clone());
        let tab = self.tabs.remove(from);
        let to = to.min(self.tabs.len());
        self.tabs.insert(to, tab);
        self.active = active_key.and_then(|k| self.index(&k));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(t: &Tabs) -> Vec<&str> {
        t.iter().map(|t| t.key.as_str()).collect()
    }

    fn active(t: &Tabs) -> Option<&str> {
        t.active().map(|t| t.key.as_str())
    }

    #[test]
    fn open_inserts_after_active_and_reopen_only_activates() {
        let mut t = Tabs::new();
        assert!(t.open("a.csv", "a"));
        assert!(t.open("b.csv", "b"));
        t.activate("a.csv");
        assert!(t.open("c.csv", "c"));
        assert_eq!(keys(&t), ["a.csv", "c.csv", "b.csv"]);
        assert!(!t.open("b.csv", "b"));
        assert_eq!(t.len(), 3);
        assert_eq!(active(&t), Some("b.csv"));
    }

    #[test]
    fn closing_active_moves_right_then_left_then_none() {
        let mut t = Tabs::new();
        for k in ["a", "b", "c"] {
            t.open(k, k);
        }
        t.activate("b");
        t.close("b").unwrap();
        assert_eq!(active(&t), Some("c"));
        t.close("c").unwrap();
        assert_eq!(active(&t), Some("a"));
        t.close("a").unwrap();
        assert_eq!(active(&t), None);
        assert_eq!(t.close("a"), Err(CloseError::NotOpen("a".into())));
    }

    #[test]
    fn closing_an_inactive_tab_keeps_the_active_one() {
        let mut t = Tabs::new();
        for k in ["a", "b", "c"] {
            t.open(k, k);
        }
        t.close("a").unwrap();
        assert_eq!(active(&t), Some("c"));
    }

    #[test]
    fn dirty_tabs_refuse_close_until_forced_or_saved() {
        let mut t = Tabs::new();
        t.open("bom.csv", "bom.csv");
        t.set_dirty("bom.csv", true);
        assert_eq!(t.dirty_keys(), ["bom.csv"]);
        assert_eq!(
            t.close("bom.csv"),
            Err(CloseError::Unsaved("bom.csv".into()))
        );
        assert_eq!(t.len(), 1);
        t.set_dirty("bom.csv", false);
        assert!(t.close("bom.csv").is_ok());
        t.open("x", "x");
        t.set_dirty("x", true);
        assert!(t.force_close("x").unwrap().dirty);
        assert!(t.is_empty());
    }

    #[test]
    fn close_others_keeps_dirty_and_pinned() {
        let mut t = Tabs::new();
        for k in ["a", "b", "c", "d"] {
            t.open(k, k);
        }
        t.set_dirty("b", true);
        t.set_pinned("d", true);
        let kept = t.close_others("c");
        assert_eq!(kept, ["b"]);
        assert_eq!(keys(&t), ["b", "c", "d"]);
        assert_eq!(active(&t), Some("c"));
    }

    #[test]
    fn cycle_wraps_and_move_keeps_active() {
        let mut t = Tabs::new();
        for k in ["a", "b", "c"] {
            t.open(k, k);
        }
        t.cycle(true);
        assert_eq!(active(&t), Some("a"));
        t.cycle(false);
        assert_eq!(active(&t), Some("c"));
        t.move_tab("c", 0);
        assert_eq!(keys(&t), ["c", "a", "b"]);
        assert_eq!(active(&t), Some("c"));
    }
}
