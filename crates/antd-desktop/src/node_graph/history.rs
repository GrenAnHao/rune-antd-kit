//! Bounded Undo / Redo snapshot stack for [`super::NodeGraph`].

use std::rc::Rc;

use super::model::{GraphDocument, GraphSelection};

#[derive(Clone, Debug)]
struct HistoryEntry {
    doc: Rc<GraphDocument>,
    selection: GraphSelection,
}

/// Bounded document history supporting `Ctrl+Z` / `Ctrl+Y` and toolbar Undo/Redo.
#[derive(Clone, Debug)]
pub struct GraphHistory {
    undo_stack: Vec<HistoryEntry>,
    redo_stack: Vec<HistoryEntry>,
    max_entries: usize,
}

impl Default for GraphHistory {
    fn default() -> Self {
        Self::new(64)
    }
}

impl GraphHistory {
    pub fn new(max_entries: usize) -> Self {
        Self {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_entries: max_entries.max(4),
        }
    }

    /// Pushes a pre-mutation document snapshot onto the undo stack and clears redo history.
    pub fn push(&mut self, before: GraphDocument) {
        self.push_with_selection(before, GraphSelection::None);
    }

    /// Pushes a pre-mutation document + selection snapshot onto the undo stack.
    pub(crate) fn push_with_selection(&mut self, before: GraphDocument, selection: GraphSelection) {
        self.push_rc_with_selection(Rc::new(before), selection);
    }

    /// Pushes a shared pre-mutation document snapshot without deep-cloning.
    pub(crate) fn push_rc_with_selection(
        &mut self,
        before: Rc<GraphDocument>,
        selection: GraphSelection,
    ) {
        if self.undo_stack.last().is_some_and(|e| *e.doc == *before) {
            return;
        }
        self.undo_stack.push(HistoryEntry {
            doc: before,
            selection,
        });
        if self.undo_stack.len() > self.max_entries {
            let drain = self.undo_stack.len() - self.max_entries;
            self.undo_stack.drain(0..drain);
        }
        self.redo_stack.clear();
    }

    /// Steps one snapshot backward, storing `current` onto redo history.
    pub fn undo(&mut self, current: GraphDocument) -> Option<GraphDocument> {
        self.undo_with_selection(current, GraphSelection::None)
            .map(|(doc, _)| doc)
    }

    /// Steps one snapshot backward, returning the restored document and valid selection.
    pub(crate) fn undo_with_selection(
        &mut self,
        current: GraphDocument,
        current_selection: GraphSelection,
    ) -> Option<(GraphDocument, GraphSelection)> {
        self.undo_rc_with_selection(Rc::new(current), current_selection)
            .map(|(doc, sel)| ((*doc).clone(), sel))
    }

    /// Steps one snapshot backward using shared `Rc<GraphDocument>` handles.
    pub(crate) fn undo_rc_with_selection(
        &mut self,
        current: Rc<GraphDocument>,
        current_selection: GraphSelection,
    ) -> Option<(Rc<GraphDocument>, GraphSelection)> {
        let prev = self.undo_stack.pop()?;
        let restored_sel = if !prev.selection.is_empty() {
            prev.selection.retain_existing(&prev.doc)
        } else {
            current_selection.retain_existing(&prev.doc)
        };
        self.redo_stack.push(HistoryEntry {
            doc: current,
            selection: current_selection,
        });
        Some((prev.doc, restored_sel))
    }

    /// Steps one snapshot forward, storing `current` onto undo history.
    pub fn redo(&mut self, current: GraphDocument) -> Option<GraphDocument> {
        self.redo_with_selection(current, GraphSelection::None)
            .map(|(doc, _)| doc)
    }

    /// Steps one snapshot forward, returning the restored document and valid selection.
    pub(crate) fn redo_with_selection(
        &mut self,
        current: GraphDocument,
        current_selection: GraphSelection,
    ) -> Option<(GraphDocument, GraphSelection)> {
        self.redo_rc_with_selection(Rc::new(current), current_selection)
            .map(|(doc, sel)| ((*doc).clone(), sel))
    }

    /// Steps one snapshot forward using shared `Rc<GraphDocument>` handles.
    pub(crate) fn redo_rc_with_selection(
        &mut self,
        current: Rc<GraphDocument>,
        current_selection: GraphSelection,
    ) -> Option<(Rc<GraphDocument>, GraphSelection)> {
        let next = self.redo_stack.pop()?;
        let restored_sel = if !next.selection.is_empty() {
            next.selection.retain_existing(&next.doc)
        } else {
            current_selection.retain_existing(&next.doc)
        };
        self.undo_stack.push(HistoryEntry {
            doc: current,
            selection: current_selection,
        });
        Some((next.doc, restored_sel))
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn clear(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
    }
}
