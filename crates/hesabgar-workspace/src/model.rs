//! Workspace document model, object IDs, limits, and structural validation.

use std::collections::BTreeSet;
use std::fmt;

/// Version identifier of the serialized workspace contract.
pub const WORKSPACE_CONTRACT_VERSION: &str = "hesabgar-workspace-v1";

/// Prefix of serialized workspace documents.
pub const WORKSPACE_SERIALIZATION_PREFIX: &str = "hesabgar-workspace-v1:";

/// World-space grid spacing used by the canvas layout.
pub const GRID_SIZE: f64 = 24.0;

/// Minimum allowed viewport zoom.
pub const MIN_ZOOM: f64 = 0.25;

/// Maximum allowed viewport zoom.
pub const MAX_ZOOM: f64 = 4.0;

/// Minimum object card width in world units.
pub const MIN_OBJECT_WIDTH: f64 = 144.0;

/// Minimum object card height in world units.
pub const MIN_OBJECT_HEIGHT: f64 = 96.0;

/// Maximum object card width in world units.
pub const MAX_OBJECT_WIDTH: f64 = 720.0;

/// Maximum object card height in world units.
pub const MAX_OBJECT_HEIGHT: f64 = 480.0;

/// Maximum number of objects in one workspace document.
pub const MAX_OBJECTS: usize = 512;

/// Maximum title length in bytes.
pub const MAX_TITLE_LEN: usize = 120;

/// Maximum content length in bytes.
pub const MAX_CONTENT_LEN: usize = 2048;

/// Maximum absolute world coordinate for object positions and viewport pan.
pub const WORLD_LIMIT: f64 = 100_000.0;

/// Stable identifier of one workspace object.
///
/// IDs start at 1 and are never reused for the lifetime of a workspace.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ObjectId(u64);

impl ObjectId {
    /// Creates an object ID from a raw value.
    ///
    /// Valid workspace documents use IDs greater than zero.
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    /// Returns the raw numeric ID.
    pub const fn get(self) -> u64 {
        self.0
    }
}

impl fmt::Display for ObjectId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

/// Visual connection between two workspace objects.
///
/// Wires are presentation and navigation aids. They do not change
/// mathematical meaning. A wire joins two distinct existing objects and the
/// workspace does not allow duplicate wires.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Wire {
    from: ObjectId,
    to: ObjectId,
}

impl Wire {
    pub(crate) const fn from_parts(from: ObjectId, to: ObjectId) -> Self {
        Self { from, to }
    }

    /// Returns the source object ID.
    pub const fn from(self) -> ObjectId {
        self.from
    }

    /// Returns the target object ID.
    pub const fn to(self) -> ObjectId {
        self.to
    }
}

/// A point in world or screen coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    /// Horizontal coordinate.
    pub x: f64,
    /// Vertical coordinate.
    pub y: f64,
}

impl Point {
    /// Creates a point.
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    /// Returns `true` when both coordinates are finite.
    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
}

/// Width and height of an object card in world units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size {
    /// Card width.
    pub width: f64,
    /// Card height.
    pub height: f64,
}

impl Size {
    /// Creates a size.
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }

    /// Returns `true` when both dimensions are finite.
    pub fn is_finite(self) -> bool {
        self.width.is_finite() && self.height.is_finite()
    }
}

/// Kind of object placed on the mathematical workspace.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ObjectKind {
    /// A mathematical expression.
    Expression,
    /// An equation with an equals sign.
    Equation,
    /// A finite set expression.
    Set,
    /// A plain text note.
    Note,
}

impl ObjectKind {
    /// All object kinds in toolbox order.
    pub const ALL: [Self; 4] = [Self::Expression, Self::Equation, Self::Set, Self::Note];

    /// Returns the stable contract name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Expression => "expression",
            Self::Equation => "equation",
            Self::Set => "set",
            Self::Note => "note",
        }
    }

    pub(crate) fn from_str(value: &str) -> Option<Self> {
        match value {
            "expression" => Some(Self::Expression),
            "equation" => Some(Self::Equation),
            "set" => Some(Self::Set),
            "note" => Some(Self::Note),
            _ => None,
        }
    }

    /// Returns the human-readable toolbox label.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Expression => "Expression",
            Self::Equation => "Equation",
            Self::Set => "Set",
            Self::Note => "Note",
        }
    }

    /// Returns the title assigned to a new object of this kind.
    pub const fn default_title(self) -> &'static str {
        self.label()
    }

    /// Returns the initial content assigned to a new object of this kind.
    pub const fn default_content(self) -> &'static str {
        match self {
            Self::Expression => "x + 1",
            Self::Equation => "x^2 = 4",
            Self::Set => "{1, 2}",
            Self::Note => "Write a note.",
        }
    }

    /// Returns the initial card size of a new object of this kind.
    pub const fn default_size(self) -> Size {
        match self {
            Self::Expression | Self::Set | Self::Note => Size::new(240.0, 120.0),
            Self::Equation => Size::new(288.0, 144.0),
        }
    }

    /// Returns `true` for kinds whose content is mathematical text.
    pub const fn is_math(self) -> bool {
        !matches!(self, Self::Note)
    }
}

/// One object in the visual workspace.
#[derive(Clone, Debug, PartialEq)]
pub struct WorkspaceObject {
    pub(crate) id: ObjectId,
    pub(crate) kind: ObjectKind,
    pub(crate) title: String,
    pub(crate) content: String,
    pub(crate) position: Point,
    pub(crate) size: Size,
}

impl WorkspaceObject {
    pub(crate) fn from_parts(
        id: ObjectId,
        kind: ObjectKind,
        title: String,
        content: String,
        position: Point,
        size: Size,
    ) -> Self {
        Self {
            id,
            kind,
            title,
            content,
            position,
            size,
        }
    }

    /// Returns the stable identifier.
    pub const fn id(&self) -> ObjectId {
        self.id
    }

    /// Returns the object kind.
    pub const fn kind(&self) -> ObjectKind {
        self.kind
    }

    /// Returns the display title.
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Returns the mathematical or note content text.
    pub fn content(&self) -> &str {
        &self.content
    }

    /// Returns the top-left world position.
    pub const fn position(&self) -> Point {
        self.position
    }

    /// Returns the card size in world units.
    pub const fn size(&self) -> Size {
        self.size
    }

    /// Returns `true` when a world point lies inside this card.
    pub fn contains(&self, point: Point) -> bool {
        point.is_finite()
            && point.x >= self.position.x
            && point.x <= self.position.x + self.size.width
            && point.y >= self.position.y
            && point.y <= self.position.y + self.size.height
    }
}

/// Stable error category of the workspace document layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkspaceErrorKind {
    /// Invalid version prefix, JSON syntax, or document schema.
    Serialization,
    /// Invalid workspace invariant, such as a duplicate ID or bad range.
    Validation,
    /// The requested object ID is not in the workspace.
    UnknownObject,
    /// A workspace or text limit was exceeded.
    Limit,
}

impl WorkspaceErrorKind {
    /// Returns the stable contract name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Serialization => "serialization",
            Self::Validation => "validation",
            Self::UnknownObject => "unknown_object",
            Self::Limit => "limit",
        }
    }
}

/// Error returned by workspace operations and document loading.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkspaceError {
    /// Stable error category.
    pub kind: WorkspaceErrorKind,
    /// Human-readable message.
    pub message: String,
    /// Byte position in serialized text when known.
    pub position: Option<usize>,
}

impl WorkspaceError {
    /// Creates a serialization error without a source position.
    pub fn serialization(message: impl Into<String>) -> Self {
        Self {
            kind: WorkspaceErrorKind::Serialization,
            message: message.into(),
            position: None,
        }
    }

    pub(crate) fn serialization_at(position: usize, message: impl Into<String>) -> Self {
        Self {
            kind: WorkspaceErrorKind::Serialization,
            message: message.into(),
            position: Some(position),
        }
    }

    /// Creates a validation error.
    pub fn validation(message: impl Into<String>) -> Self {
        Self {
            kind: WorkspaceErrorKind::Validation,
            message: message.into(),
            position: None,
        }
    }

    /// Creates a limit error.
    pub fn limit(message: impl Into<String>) -> Self {
        Self {
            kind: WorkspaceErrorKind::Limit,
            message: message.into(),
            position: None,
        }
    }

    /// Creates an unknown-object error.
    pub fn unknown_object(id: ObjectId) -> Self {
        Self {
            kind: WorkspaceErrorKind::UnknownObject,
            message: format!("workspace object {id} does not exist"),
            position: None,
        }
    }
}

impl fmt::Display for WorkspaceError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.kind.as_str(), self.message)?;
        if let Some(position) = self.position {
            write!(formatter, " at byte {position}")?;
        }
        Ok(())
    }
}

impl std::error::Error for WorkspaceError {}

/// Visual workspace document.
#[derive(Clone, Debug, PartialEq)]
pub struct Workspace {
    pub(crate) next_id: u64,
    pub(crate) objects: Vec<WorkspaceObject>,
    pub(crate) wires: Vec<Wire>,
}

impl Default for Workspace {
    fn default() -> Self {
        Self::new()
    }
}

impl Workspace {
    /// Creates an empty workspace with no objects.
    pub const fn new() -> Self {
        Self {
            next_id: 1,
            objects: Vec::new(),
            wires: Vec::new(),
        }
    }

    pub(crate) fn from_parts(
        next_id: u64,
        objects: Vec<WorkspaceObject>,
        wires: Vec<Wire>,
    ) -> Self {
        Self {
            next_id,
            objects,
            wires,
        }
    }

    /// Returns the number of objects.
    pub fn len(&self) -> usize {
        self.objects.len()
    }

    /// Returns `true` when the workspace has no objects.
    pub fn is_empty(&self) -> bool {
        self.objects.is_empty()
    }

    /// Returns the next numeric ID that will be assigned.
    pub const fn next_id(&self) -> u64 {
        self.next_id
    }

    /// Returns objects from back to front (z-order).
    pub fn objects(&self) -> &[WorkspaceObject] {
        &self.objects
    }

    /// Returns one object by stable ID.
    pub fn object(&self, id: ObjectId) -> Option<&WorkspaceObject> {
        self.objects.iter().find(|object| object.id == id)
    }

    /// Adds an object with default title, content, and size.
    ///
    /// The position must be finite and within [`WORLD_LIMIT`].
    pub fn add_object(
        &mut self,
        kind: ObjectKind,
        position: Point,
    ) -> Result<ObjectId, WorkspaceError> {
        if self.objects.len() >= MAX_OBJECTS {
            return Err(WorkspaceError::limit(format!(
                "workspace object limit {MAX_OBJECTS} reached"
            )));
        }
        if !valid_position(position) {
            return Err(WorkspaceError::validation(format!(
                "position ({}, {}) is outside the workspace bounds",
                position.x, position.y
            )));
        }
        let next_id = self
            .next_id
            .checked_add(1)
            .ok_or_else(|| WorkspaceError::limit("workspace object ID space is exhausted"))?;
        let id = ObjectId::new(self.next_id);
        self.next_id = next_id;
        self.objects.push(WorkspaceObject::from_parts(
            id,
            kind,
            kind.default_title().to_string(),
            kind.default_content().to_string(),
            position,
            kind.default_size(),
        ));
        Ok(id)
    }

    /// Removes an object by ID and returns it when found.
    ///
    /// Wires connected to the removed object are removed too.
    pub fn remove_object(&mut self, id: ObjectId) -> Option<WorkspaceObject> {
        let index = self.objects.iter().position(|object| object.id == id)?;
        self.wires.retain(|wire| wire.from != id && wire.to != id);
        Some(self.objects.remove(index))
    }

    /// Returns all visual wires in insertion order.
    pub fn wires(&self) -> &[Wire] {
        &self.wires
    }

    /// Adds a wire between two distinct existing objects.
    ///
    /// Returns `Ok(true)` when the wire was added, or `Ok(false)` when the same
    /// wire already exists. A missing endpoint returns an unknown-object error
    /// and a self-wire returns a validation error.
    pub fn add_wire(&mut self, from: ObjectId, to: ObjectId) -> Result<bool, WorkspaceError> {
        if from == to {
            return Err(WorkspaceError::validation(
                "a wire must connect two different objects",
            ));
        }
        for id in [from, to] {
            if self.object(id).is_none() {
                return Err(WorkspaceError::unknown_object(id));
            }
        }
        let wire = Wire::from_parts(from, to);
        if self.wires.contains(&wire) {
            return Ok(false);
        }
        self.wires.push(wire);
        Ok(true)
    }

    /// Removes a wire. Returns `true` when a matching wire existed.
    pub fn remove_wire(&mut self, from: ObjectId, to: ObjectId) -> bool {
        let wire = Wire::from_parts(from, to);
        let before = self.wires.len();
        self.wires.retain(|item| *item != wire);
        self.wires.len() != before
    }

    /// Returns `true` when a wire connects `from` to `to`.
    pub fn has_wire(&self, from: ObjectId, to: ObjectId) -> bool {
        self.wires.contains(&Wire::from_parts(from, to))
    }

    /// Arranges objects in a deterministic grid without overlap.
    ///
    /// The grid has `ceil(sqrt(n))` columns, 48 world units between cards, and
    /// starts at `(0, 0)`. Returns `true` when any position changed.
    pub fn auto_layout(&mut self) -> bool {
        if self.objects.is_empty() {
            return false;
        }
        let columns = (self.objects.len() as f64).sqrt().ceil().max(1.0) as usize;
        let cell_width = self
            .objects
            .iter()
            .map(|object| object.size.width)
            .fold(0.0_f64, f64::max)
            + 48.0;
        let cell_height = self
            .objects
            .iter()
            .map(|object| object.size.height)
            .fold(0.0_f64, f64::max)
            + 48.0;
        let mut changed = false;
        for (index, object) in self.objects.iter_mut().enumerate() {
            let column = index % columns;
            let row = index / columns;
            let position = Point::new(column as f64 * cell_width, row as f64 * cell_height);
            if object.position != position {
                object.position = position;
                changed = true;
            }
        }
        changed
    }

    /// Moves an object to a new top-left world position.
    pub fn move_object(&mut self, id: ObjectId, position: Point) -> Result<(), WorkspaceError> {
        if !valid_position(position) {
            return Err(WorkspaceError::validation(format!(
                "position ({}, {}) is outside the workspace bounds",
                position.x, position.y
            )));
        }
        let object = self
            .objects
            .iter_mut()
            .find(|object| object.id == id)
            .ok_or_else(|| WorkspaceError::unknown_object(id))?;
        object.position = position;
        Ok(())
    }

    /// Resizes an object card within the allowed minimum and maximum sizes.
    pub fn resize_object(&mut self, id: ObjectId, size: Size) -> Result<(), WorkspaceError> {
        if !valid_size(size) {
            return Err(WorkspaceError::validation(format!(
                "size {} x {} is outside the allowed card size range",
                size.width, size.height
            )));
        }
        let object = self
            .objects
            .iter_mut()
            .find(|object| object.id == id)
            .ok_or_else(|| WorkspaceError::unknown_object(id))?;
        object.size = size;
        Ok(())
    }

    /// Replaces the display title.
    pub fn set_title(
        &mut self,
        id: ObjectId,
        title: impl Into<String>,
    ) -> Result<(), WorkspaceError> {
        let title = title.into();
        if title.len() > MAX_TITLE_LEN {
            return Err(WorkspaceError::limit(format!(
                "title length {} exceeds limit {MAX_TITLE_LEN}",
                title.len()
            )));
        }
        let object = self
            .objects
            .iter_mut()
            .find(|object| object.id == id)
            .ok_or_else(|| WorkspaceError::unknown_object(id))?;
        object.title = title;
        Ok(())
    }

    /// Replaces the expression or note content text.
    pub fn set_content(
        &mut self,
        id: ObjectId,
        content: impl Into<String>,
    ) -> Result<(), WorkspaceError> {
        let content = content.into();
        if content.len() > MAX_CONTENT_LEN {
            return Err(WorkspaceError::limit(format!(
                "content length {} exceeds limit {MAX_CONTENT_LEN}",
                content.len()
            )));
        }
        let object = self
            .objects
            .iter_mut()
            .find(|object| object.id == id)
            .ok_or_else(|| WorkspaceError::unknown_object(id))?;
        object.content = content;
        Ok(())
    }

    /// Moves an object to the front of the z-order.
    ///
    /// Returns `true` when the object exists.
    pub fn bring_to_front(&mut self, id: ObjectId) -> bool {
        let Some(index) = self.objects.iter().position(|object| object.id == id) else {
            return false;
        };
        let object = self.objects.remove(index);
        self.objects.push(object);
        true
    }

    /// Returns the topmost object under a world point.
    pub fn hit_test(&self, point: Point) -> Option<ObjectId> {
        self.objects
            .iter()
            .rev()
            .find(|object| object.contains(point))
            .map(WorkspaceObject::id)
    }

    /// Validates all structural workspace invariants.
    ///
    /// This checks IDs, ID ordering, positions, sizes, and text limits. It
    /// does not parse mathematical content; use [`ObjectPreview`](crate::ObjectPreview)
    /// or `hesabgar-core` for mathematical validation.
    pub fn validate(&self) -> Result<(), WorkspaceError> {
        if self.next_id == 0 {
            return Err(WorkspaceError::validation(
                "next_id must be greater than zero",
            ));
        }
        if self.objects.len() > MAX_OBJECTS {
            return Err(WorkspaceError::limit(format!(
                "workspace has {} objects, limit is {MAX_OBJECTS}",
                self.objects.len()
            )));
        }
        let mut seen = BTreeSet::new();
        for object in &self.objects {
            if object.id.get() == 0 {
                return Err(WorkspaceError::validation(
                    "workspace object ID must be greater than zero",
                ));
            }
            if object.id.get() >= self.next_id {
                return Err(WorkspaceError::validation(format!(
                    "object ID {} must be less than next_id {}",
                    object.id, self.next_id
                )));
            }
            if !seen.insert(object.id.get()) {
                return Err(WorkspaceError::validation(format!(
                    "duplicate workspace object ID {}",
                    object.id
                )));
            }
            if object.title.len() > MAX_TITLE_LEN {
                return Err(WorkspaceError::limit(format!(
                    "object {} title length {} exceeds limit {MAX_TITLE_LEN}",
                    object.id,
                    object.title.len()
                )));
            }
            if object.content.len() > MAX_CONTENT_LEN {
                return Err(WorkspaceError::limit(format!(
                    "object {} content length {} exceeds limit {MAX_CONTENT_LEN}",
                    object.id,
                    object.content.len()
                )));
            }
            if !valid_position(object.position) {
                return Err(WorkspaceError::validation(format!(
                    "object {} position ({}, {}) is outside the workspace bounds",
                    object.id, object.position.x, object.position.y
                )));
            }
            if !valid_size(object.size) {
                return Err(WorkspaceError::validation(format!(
                    "object {} size {} x {} is outside the allowed card size range",
                    object.id, object.size.width, object.size.height
                )));
            }
        }
        let mut seen_wires = BTreeSet::new();
        for wire in &self.wires {
            if wire.from == wire.to {
                return Err(WorkspaceError::validation(
                    "a wire must connect two different objects",
                ));
            }
            for endpoint in [wire.from, wire.to] {
                if self.object(endpoint).is_none() {
                    return Err(WorkspaceError::validation(format!(
                        "wire endpoint {endpoint} does not exist"
                    )));
                }
            }
            if !seen_wires.insert((wire.from, wire.to)) {
                return Err(WorkspaceError::validation(format!(
                    "duplicate wire {} -> {}",
                    wire.from, wire.to
                )));
            }
        }
        Ok(())
    }

    /// Serializes the workspace with the `hesabgar-workspace-v1:` prefix.
    ///
    /// # Errors
    ///
    /// Returns a validation or limit error when the workspace is invalid.
    pub fn serialize(&self) -> Result<String, WorkspaceError> {
        crate::codec::serialize(self)
    }

    /// Parses and validates a versioned workspace document.
    ///
    /// # Errors
    ///
    /// Returns a serialization error for a bad prefix, malformed JSON, or bad
    /// schema. Returns a validation or limit error when the decoded document
    /// violates workspace invariants.
    pub fn deserialize(text: &str) -> Result<Self, WorkspaceError> {
        crate::codec::deserialize(text)
    }
}

pub(crate) fn valid_position(position: Point) -> bool {
    position.is_finite()
        && (-WORLD_LIMIT..=WORLD_LIMIT).contains(&position.x)
        && (-WORLD_LIMIT..=WORLD_LIMIT).contains(&position.y)
}

pub(crate) fn valid_size(size: Size) -> bool {
    size.is_finite()
        && (MIN_OBJECT_WIDTH..=MAX_OBJECT_WIDTH).contains(&size.width)
        && (MIN_OBJECT_HEIGHT..=MAX_OBJECT_HEIGHT).contains(&size.height)
}
