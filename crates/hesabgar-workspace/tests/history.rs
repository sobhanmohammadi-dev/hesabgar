//! Integration tests for workspace undo/redo history.

use hesabgar_workspace::{ObjectKind, Point, Workspace, WorkspaceHistory};

fn with_note() -> (Workspace, hesabgar_workspace::ObjectId) {
    let mut workspace = Workspace::new();
    let id = workspace
        .add_object(ObjectKind::Note, Point::new(0.0, 0.0))
        .unwrap();
    (workspace, id)
}

#[test]
fn commits_undo_redo_and_clear_redo_on_new_change() {
    let mut history = WorkspaceHistory::new(Workspace::new());
    assert!(!history.can_undo());
    assert!(!history.can_redo());
    assert!(!history.undo());
    assert!(!history.redo());

    let (workspace, _id) = with_note();
    assert!(history.commit(workspace.clone(), None).unwrap());
    assert!(history.can_undo());
    assert!(!history.can_redo());
    assert_eq!(history.present(), &workspace);
    assert!(!history.commit(workspace.clone(), None).unwrap());

    assert!(history.undo());
    assert_eq!(history.present(), &Workspace::new());
    assert!(history.can_redo());
    assert!(!history.can_undo());
    assert!(history.redo());
    assert_eq!(history.present(), &workspace);

    assert!(history.undo());
    assert!(history.can_redo());
    let mut changed = history.present().clone();
    let new_id = changed
        .add_object(ObjectKind::Note, Point::new(24.0, 0.0))
        .unwrap();
    assert_eq!(new_id.get(), 1);
    assert!(history.commit(changed.clone(), None).unwrap());
    assert!(!history.can_redo());
    assert_eq!(history.present(), &changed);
    assert!(history.undo());
    assert_eq!(history.present(), &Workspace::new());
}

#[test]
fn coalesced_commits_form_one_undo_entry() {
    let mut history = WorkspaceHistory::new(Workspace::new());
    let (workspace, id) = with_note();
    history.commit(workspace.clone(), None).unwrap();
    assert_eq!(history.undo_len(), 1);

    let mut first_edit = workspace.clone();
    first_edit.set_content(id, "a").unwrap();
    history.commit(first_edit, Some("edit:1")).unwrap();
    assert_eq!(history.undo_len(), 2);

    let mut second_edit = history.present().clone();
    second_edit.set_content(id, "ab").unwrap();
    history.commit(second_edit.clone(), Some("edit:1")).unwrap();
    assert_eq!(history.undo_len(), 2);

    assert!(history.undo());
    assert_eq!(
        history.present().object(id).unwrap().content(),
        "Write a note."
    );
    assert!(history.redo());
    assert_eq!(history.present(), &second_edit);
    assert_eq!(history.undo_len(), 2);

    history.seal();
    let mut third_edit = history.present().clone();
    third_edit.set_content(id, "abc").unwrap();
    history.commit(third_edit, Some("edit:1")).unwrap();
    assert_eq!(history.undo_len(), 3);
    assert!(history.undo());
    assert_eq!(history.present().object(id).unwrap().content(), "ab");
}

#[test]
fn history_limit_and_reset_are_respected() {
    let mut history = WorkspaceHistory::with_limit(Workspace::new(), 0);
    assert_eq!(history.limit(), 1);
    let (workspace, id) = with_note();
    history.commit(workspace.clone(), None).unwrap();

    let mut state = history.present().clone();
    state.move_object(id, Point::new(24.0, 0.0)).unwrap();
    history.commit(state, None).unwrap();
    let mut state = history.present().clone();
    state.move_object(id, Point::new(48.0, 0.0)).unwrap();
    history.commit(state.clone(), None).unwrap();
    assert_eq!(history.undo_len(), 1);

    let mut limited = WorkspaceHistory::with_limit(Workspace::new(), 2);
    limited.commit(workspace, None).unwrap();
    let mut state = limited.present().clone();
    state.move_object(id, Point::new(24.0, 0.0)).unwrap();
    limited.commit(state, None).unwrap();
    let mut state = limited.present().clone();
    state.move_object(id, Point::new(48.0, 0.0)).unwrap();
    limited.commit(state.clone(), None).unwrap();
    assert_eq!(limited.undo_len(), 2);
    assert!(limited.undo());
    assert_eq!(
        limited.present().object(id).unwrap().position(),
        Point::new(24.0, 0.0)
    );
    assert!(limited.undo());
    assert_eq!(
        limited.present().object(id).unwrap().position(),
        Point::new(0.0, 0.0)
    );
    assert!(!limited.undo());
    assert!(limited.can_redo());
    assert!(limited.redo());
    assert_eq!(
        limited.present().object(id).unwrap().position(),
        Point::new(24.0, 0.0)
    );
    assert!(limited.redo());
    assert_eq!(limited.present(), &state);

    limited.reset(Workspace::new());
    assert_eq!(limited.present(), &Workspace::new());
    assert!(!limited.can_undo());
    assert!(!limited.can_redo());
    assert_eq!(limited.undo_len(), 0);
    assert_eq!(limited.redo_len(), 0);
}
