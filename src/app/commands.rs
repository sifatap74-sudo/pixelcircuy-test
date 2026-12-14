use pixelcircuit::core::breadboard::BreadboardId;
use pixelcircuit::core::topology::{ComponentId, TopologyStore, WireId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Selectable {
    Component(ComponentId),
    Breadboard(BreadboardId),
    Wire(WireId),
}

#[derive(Debug, Clone)]
pub struct HistoryEntry {
    pub label: String,
    pub before: TopologyStore,
    pub after: TopologyStore,
}

#[derive(Debug, Default)]
pub struct CommandHistory {
    undo_stack: Vec<HistoryEntry>,
    redo_stack: Vec<HistoryEntry>,
    max_depth: usize,
}

impl CommandHistory {
    pub fn new(max_depth: usize) -> Self {
        Self {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_depth: max_depth.max(16),
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn record_transition(
        &mut self,
        label: impl Into<String>,
        before: TopologyStore,
        after: TopologyStore,
    ) {
        if before.topology_version() == after.topology_version() {
            return;
        }
        if self.undo_stack.len() >= self.max_depth {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(HistoryEntry {
            label: label.into(),
            before,
            after,
        });
        self.redo_stack.clear();
    }

    pub fn execute<F>(&mut self, label: impl Into<String>, topo: &mut TopologyStore, op: F) -> bool
    where
        F: FnOnce(&mut TopologyStore) -> bool,
    {
        let before = topo.clone();
        if !op(topo) {
            return false;
        }
        let after = topo.clone();
        self.record_transition(label, before, after);
        true
    }

    pub fn undo(&mut self, topo: &mut TopologyStore) -> Option<String> {
        let entry = self.undo_stack.pop()?;
        *topo = entry.before.clone();
        let label = entry.label.clone();
        self.redo_stack.push(entry);
        Some(label)
    }

    pub fn redo(&mut self, topo: &mut TopologyStore) -> Option<String> {
        let entry = self.redo_stack.pop()?;
        *topo = entry.after.clone();
        let label = entry.label.clone();
        self.undo_stack.push(entry);
        Some(label)
    }

    pub fn clear(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
    }
}
