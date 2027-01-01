//! Visual workspace document model for hesabgar.
//!
//! The workspace document is separate from the Tusi AST. Objects store stable
//! [`ObjectId`] values, display titles, expression text, world positions, and
//! card sizes. Layout helpers convert between world and screen coordinates and
//! snap positions to a grid. Validation and previews call the public
//! `hesabgar-core` service API; the workspace never stores or manipulates AST
//! nodes.
//!
//! Serialized workspaces use the strict versioned prefix
//! `hesabgar-workspace-v1:`.
//!
//! # Example
//!
//! ```
//! use hesabgar_core::Service;
//! use hesabgar_workspace::{ObjectKind, Point, Workspace};
//!
//! let mut workspace = Workspace::new();
//! let id = workspace
//!     .add_object(ObjectKind::Expression, Point::new(120.0, 96.0))
//!     .expect("valid position");
//! workspace.set_content(id, "x + x").expect("short content");
//!
//! let wire = workspace.serialize().expect("valid workspace");
//! assert!(wire.starts_with("hesabgar-workspace-v1:"));
//! let loaded = Workspace::deserialize(&wire).expect("valid workspace document");
//! assert_eq!(loaded, workspace);
//!
//! let preview = workspace.preview(id, &Service::new()).expect("object exists");
//! assert!(format!("{preview:?}").contains("2*x"));
//! ```

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod codec;
mod expression;
mod history;
mod layout;
mod model;
mod preview;
mod session;
mod solve;

pub use expression::{ExpressionSession, ExpressionSessionError};
pub use history::{MAX_HISTORY_ENTRIES, WorkspaceHistory};
pub use layout::{Viewport, snap_point, snap_to_grid};
pub use model::{
    GRID_SIZE, MAX_CONTENT_LEN, MAX_OBJECT_HEIGHT, MAX_OBJECT_WIDTH, MAX_OBJECTS, MAX_TITLE_LEN,
    MAX_ZOOM, MIN_OBJECT_HEIGHT, MIN_OBJECT_WIDTH, MIN_ZOOM, ObjectId, ObjectKind, Point, Size,
    WORKSPACE_CONTRACT_VERSION, WORKSPACE_SERIALIZATION_PREFIX, WORLD_LIMIT, Wire, Workspace,
    WorkspaceError, WorkspaceErrorKind, WorkspaceObject,
};
pub use preview::{ObjectPreview, preview_object};
pub use session::{
    MAX_SESSION_STEPS, MAX_SESSION_TEXT_LEN, SESSION_SERIALIZATION_PREFIX, WorkspaceSession,
};
pub use solve::{
    DEFAULT_ANIMATION_DURATION_MS, MAX_ANIMATION_DURATION_MS, SolveSession, SolveSessionError,
    StepAnimation, TextHighlight, TextSegment, highlight_segments,
};
