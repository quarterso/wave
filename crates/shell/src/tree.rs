//! The side tree: nodes in an arena, expand state, selection, and the flat rows a view draws.

/// Index of a node in its tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeId(pub usize);

/// What a row stands for. The icon follows from this.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeKind {
    Folder,
    File,
    Run,
    Checkpoint,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    pub label: String,
    pub kind: NodeKind,
    pub parent: Option<NodeId>,
    pub children: Vec<NodeId>,
    pub expanded: bool,
}

/// One visible row: the node, its depth, and whether it can expand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub id: NodeId,
    pub depth: usize,
    pub label: String,
    pub has_children: bool,
    pub expanded: bool,
    pub selected: bool,
}

/// A forest of nodes. Roots are shown at depth 0. Everything starts collapsed.
#[derive(Debug, Clone, Default)]
pub struct Tree {
    nodes: Vec<Node>,
    roots: Vec<NodeId>,
    selected: Option<NodeId>,
}

impl Tree {
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a node under `parent`, or as a root. Panics on an id from another tree.
    pub fn add(&mut self, parent: Option<NodeId>, label: &str, kind: NodeKind) -> NodeId {
        let id = NodeId(self.nodes.len());
        self.nodes.push(Node {
            label: label.to_string(),
            kind,
            parent,
            children: Vec::new(),
            expanded: false,
        });
        match parent {
            Some(p) => self.nodes[p.0].children.push(id),
            None => self.roots.push(id),
        }
        id
    }

    pub fn get(&self, id: NodeId) -> Option<&Node> {
        self.nodes.get(id.0)
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub fn is_expanded(&self, id: NodeId) -> bool {
        self.get(id).is_some_and(|n| n.expanded)
    }

    /// Expand a node. Leaves do not expand. Returns whether anything changed.
    pub fn expand(&mut self, id: NodeId) -> bool {
        match self.nodes.get_mut(id.0) {
            Some(n) if !n.children.is_empty() && !n.expanded => {
                n.expanded = true;
                true
            }
            _ => false,
        }
    }

    /// Collapse a node. If the selection was hidden inside it, the selection moves up to it.
    pub fn collapse(&mut self, id: NodeId) -> bool {
        let changed = match self.nodes.get_mut(id.0) {
            Some(n) if n.expanded => {
                n.expanded = false;
                true
            }
            _ => false,
        };
        if changed {
            if let Some(sel) = self.selected {
                if self.is_ancestor(id, sel) {
                    self.selected = Some(id);
                }
            }
        }
        changed
    }

    pub fn toggle(&mut self, id: NodeId) -> bool {
        if self.is_expanded(id) {
            self.collapse(id)
        } else {
            self.expand(id)
        }
    }

    /// Expand every ancestor of `id` so it is visible, then select it.
    pub fn reveal(&mut self, id: NodeId) {
        let mut cur = self.get(id).and_then(|n| n.parent);
        while let Some(p) = cur {
            self.nodes[p.0].expanded = true;
            cur = self.nodes[p.0].parent;
        }
        self.selected = Some(id);
    }

    pub fn expand_all(&mut self) {
        for n in &mut self.nodes {
            n.expanded = !n.children.is_empty();
        }
    }

    pub fn collapse_all(&mut self) {
        for n in &mut self.nodes {
            n.expanded = false;
        }
        self.selected = self.selected.map(|s| self.root_of(s));
    }

    pub fn select(&mut self, id: NodeId) {
        if self.get(id).is_some() {
            self.selected = Some(id);
        }
    }

    pub fn selected(&self) -> Option<NodeId> {
        self.selected
    }

    fn root_of(&self, mut id: NodeId) -> NodeId {
        while let Some(p) = self.nodes[id.0].parent {
            id = p;
        }
        id
    }

    fn is_ancestor(&self, anc: NodeId, of: NodeId) -> bool {
        let mut cur = self.get(of).and_then(|n| n.parent);
        while let Some(p) = cur {
            if p == anc {
                return true;
            }
            cur = self.nodes[p.0].parent;
        }
        false
    }

    /// The rows a view draws, depth-first, skipping children of collapsed nodes.
    pub fn visible_rows(&self) -> Vec<Row> {
        let mut out = Vec::new();
        let mut stack: Vec<(NodeId, usize)> = self.roots.iter().rev().map(|r| (*r, 0)).collect();
        while let Some((id, depth)) = stack.pop() {
            let n = &self.nodes[id.0];
            out.push(Row {
                id,
                depth,
                label: n.label.clone(),
                has_children: !n.children.is_empty(),
                expanded: n.expanded,
                selected: self.selected == Some(id),
            });
            if n.expanded {
                stack.extend(n.children.iter().rev().map(|c| (*c, depth + 1)));
            }
        }
        out
    }

    /// Move the selection to the next or previous visible row (arrow keys).
    pub fn move_selection(&mut self, down: bool) {
        let rows = self.visible_rows();
        if rows.is_empty() {
            return;
        }
        let pos = self
            .selected
            .and_then(|s| rows.iter().position(|r| r.id == s));
        let next = match (pos, down) {
            (None, _) => 0,
            (Some(i), true) => (i + 1).min(rows.len() - 1),
            (Some(i), false) => i.saturating_sub(1),
        };
        self.selected = Some(rows[next].id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small project: two boards and a run log.
    fn sample() -> (Tree, NodeId, NodeId, NodeId) {
        let mut t = Tree::new();
        let boards = t.add(None, "boards", NodeKind::Folder);
        let main = t.add(Some(boards), "main-rev-c", NodeKind::Folder);
        let bom = t.add(Some(main), "bom.csv", NodeKind::File);
        t.add(Some(main), "netlist.net", NodeKind::File);
        t.add(Some(boards), "power-rev-a", NodeKind::Folder);
        t.add(None, "runs", NodeKind::Folder);
        (t, boards, main, bom)
    }

    fn labels(t: &Tree) -> Vec<String> {
        t.visible_rows()
            .iter()
            .map(|r| format!("{}{}", "  ".repeat(r.depth), r.label))
            .collect()
    }

    #[test]
    fn starts_collapsed_and_expand_shows_children_in_order() {
        let (mut t, boards, main, _) = sample();
        assert_eq!(labels(&t), ["boards", "runs"]);
        assert!(t.expand(boards));
        assert!(!t.expand(boards), "already open");
        assert_eq!(
            labels(&t),
            ["boards", "  main-rev-c", "  power-rev-a", "runs"]
        );
        t.toggle(main);
        assert_eq!(
            labels(&t),
            [
                "boards",
                "  main-rev-c",
                "    bom.csv",
                "    netlist.net",
                "  power-rev-a",
                "runs"
            ]
        );
    }

    #[test]
    fn leaves_do_not_expand() {
        let (mut t, _, _, bom) = sample();
        assert!(!t.expand(bom));
        assert!(!t.is_expanded(bom));
    }

    #[test]
    fn collapsing_hides_the_selection_by_moving_it_up() {
        let (mut t, boards, _, bom) = sample();
        t.reveal(bom);
        assert!(t.visible_rows().iter().any(|r| r.id == bom && r.selected));
        t.collapse(boards);
        assert_eq!(t.selected(), Some(boards));
        assert_eq!(labels(&t), ["boards", "runs"]);
        // The inner folder keeps its own expand state for next time.
        t.expand(boards);
        assert_eq!(labels(&t).len(), 6);
    }

    #[test]
    fn expand_all_collapse_all_and_arrow_keys() {
        let (mut t, boards, _, _) = sample();
        t.expand_all();
        assert_eq!(t.visible_rows().len(), t.len());
        t.move_selection(true);
        t.move_selection(true);
        assert_eq!(t.get(t.selected().unwrap()).unwrap().label, "main-rev-c");
        t.collapse_all();
        assert_eq!(t.selected(), Some(boards));
        t.move_selection(false);
        assert_eq!(t.selected(), Some(boards));
    }
}
