//! Undo and redo history for visual workspace edits.

use crate::model::{Workspace, WorkspaceError};

/// Maximum number of undo snapshots kept by a history.
pub const MAX_HISTORY_ENTRIES: usize = 64;

/// Snapshot-based undo/redo history for one workspace document.
///
/// The history stores complete validated workspace snapshots. A commit with a
/// coalescing key merges consecutive edits in the same group into one undo
/// entry, which keeps typing and palette insertion from creating one entry per
/// character.
#[derive(Clone, Debug, PartialEq)]
pub struct WorkspaceHistory {
    present: Workspace,
    past: Vec<Workspace>,
    future: Vec<Workspace>,
    last_coalesce_key: Option<String>,
    limit: usize,
}

impl WorkspaceHistory {
    /// Creates a history with the default snapshot limit.
    pub fn new(workspace: Workspace) -> Self {
        Self::with_limit(workspace, MAX_HISTORY_ENTRIES)
    }

    /// Creates a history with an explicit snapshot limit.
    ///
    /// A zero limit is treated as one.
    pub fn with_limit(workspace: Workspace, limit: usize) -> Self {
        Self {
            present: workspace,
            past: Vec::new(),
            future: Vec::new(),
            last_coalesce_key: None,
            limit: limit.max(1),
        }
    }

    /// Returns the current workspace snapshot.
    pub fn present(&self) -> &Workspace {
        &self.present
    }

    /// Returns the configured snapshot limit.
    pub fn limit(&self) -> usize {
        self.limit
    }

    /// Returns the number of available undo entries.
    pub fn undo_len(&self) -> usize {
        self.past.len()
    }

    /// Returns the number of available redo entries.
    pub fn redo_len(&self) -> usize {
        self.future.len()
    }

    /// Returns `true` when an undo entry exists.
    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    /// Returns `true` when a redo entry exists.
    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }

    /// Commits a validated next workspace snapshot.
    ///
    /// Returns `Ok(true)` when the snapshot changed, or `Ok(false)` when it is
    /// identical to the present snapshot. A non-identical commit clears the
    /// redo stack. Consecutive commits with the same `Some(key)` coalesce into
    /// one undo entry; `None` always creates a separate entry.
    ///
    /// # Errors
    ///
    /// Returns a validation or limit error without changing the history when
    /// the next snapshot is structurally invalid.
    pub fn commit(
        &mut self,
        next: Workspace,
        coalesce_key: Option<&str>,
    ) -> Result<bool, WorkspaceError> {
        next.validate()?;
        if next == self.present {
            return Ok(false);
        }
        let same_group =
            coalesce_key.is_some() && self.last_coalesce_key.as_deref() == coalesce_key;
        if !same_group {
            self.past.push(self.present.clone());
            if self.past.len() > self.limit {
                self.past.remove(0);
            }
        }
        self.present = next;
        self.future.clear();
        self.last_coalesce_key = coalesce_key.map(str::to_string);
        Ok(true)
    }

    /// Breaks the current coalescing group without changing the workspace.
    pub fn seal(&mut self) {
        self.last_coalesce_key = None;
    }

    /// Moves one snapshot back.
    ///
    /// Returns `true` when an undo entry was available.
    pub fn undo(&mut self) -> bool {
        let Some(previous) = self.past.pop() else {
            return false;
        };
        let current = std::mem::replace(&mut self.present, previous);
        self.future.push(current);
        self.last_coalesce_key = None;
        true
    }

    /// Moves one snapshot forward.
    ///
    /// Returns `true` when a redo entry was available.
    pub fn redo(&mut self) -> bool {
        let Some(next) = self.future.pop() else {
            return false;
        };
        let current = std::mem::replace(&mut self.present, next);
        self.past.push(current);
        if self.past.len() > self.limit {
            self.past.remove(0);
        }
        self.last_coalesce_key = None;
        true
    }

    /// Replaces the present snapshot and clears undo and redo entries.
    pub fn reset(&mut self, workspace: Workspace) {
        self.present = workspace;
        self.past.clear();
        self.future.clear();
        self.last_coalesce_key = None;
    }
}
