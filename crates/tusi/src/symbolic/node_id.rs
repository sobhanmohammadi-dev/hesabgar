//! Stable node identifiers for an expression state.

use crate::symbolic::expr::{Expr, ExprKind};

/// Identifier of one expression node within a [`NodeIdMap`].
///
/// IDs are assigned in pre-order, starting at `1`, and are unique within one
/// map. They are state-local: the same canonical expression produces the same
/// map, but IDs do not yet track nodes across transformations.
///
/// # Examples
///
/// ```
/// use tusi::symbolic::Context;
///
/// let ctx = Context::new();
/// let expr = ctx.parse("x + 1").unwrap();
/// let map = expr.node_ids();
/// assert_eq!(map.root_id().value(), 1);
/// assert_eq!(map.ids().len(), 3);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeId(u64);

impl NodeId {
    pub(crate) const fn new(value: u64) -> Self {
        Self(value)
    }

    /// Returns the numeric identifier.
    ///
    /// IDs from [`Expr::node_ids`] start at `1`.
    ///
    /// Cost: `O(1)`.
    pub const fn value(self) -> u64 {
        self.0
    }
}

/// Deterministic node identifiers and paths for one canonical expression.
///
/// Child paths are slices of zero-based child indices from the root. The
/// child order is the canonical expression order:
///
/// - sums and products: terms or factors in sorted order;
/// - powers: `[base, exponent]`;
/// - roots: `[radicand]`;
/// - functions: arguments in stored order;
/// - literals and symbols: no children.
///
/// The map stores no internal expression variants. Each entry exposes only
/// its ID, child path, and subtree value through public methods.
///
/// # Examples
///
/// ```
/// use tusi::symbolic::Context;
///
/// let ctx = Context::new();
/// let expr = ctx.parse("x + 1").unwrap();
/// let map = expr.node_ids();
/// let root = map.root_id();
/// assert_eq!(map.node(root), Some(&expr));
/// assert_eq!(map.path(root), Some(&[][..]));
/// for id in map.ids() {
///     assert!(map.node(id).is_some());
/// }
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NodeIdMap {
    root: NodeId,
    entries: Vec<NodeEntry>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct NodeEntry {
    id: NodeId,
    path: Vec<usize>,
    node: Expr,
}

impl NodeIdMap {
    /// Returns the identifier of the root node.
    ///
    /// Cost: `O(1)`.
    pub fn root_id(&self) -> NodeId {
        self.root
    }

    /// Returns all node identifiers in pre-order.
    ///
    /// Cost: `O(n)` where `n` is the node count.
    pub fn ids(&self) -> Vec<NodeId> {
        self.entries.iter().map(|entry| entry.id).collect()
    }

    /// Returns the number of nodes in the expression.
    ///
    /// Cost: `O(1)`.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `false`; a map always contains at least a root node.
    ///
    /// This method exists to pair with [`NodeIdMap::len`].
    ///
    /// Cost: `O(1)`.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Returns the child-index path of a node.
    ///
    /// Returns `None` when the identifier does not belong to this map.
    ///
    /// Cost: `O(n)` lookup.
    pub fn path(&self, id: NodeId) -> Option<&[usize]> {
        self.entries
            .iter()
            .find(|entry| entry.id == id)
            .map(|entry| entry.path.as_slice())
    }

    /// Returns the subtree at a node.
    ///
    /// Returns `None` when the identifier does not belong to this map.
    ///
    /// Cost: `O(n)` lookup.
    pub fn node(&self, id: NodeId) -> Option<&Expr> {
        self.entries
            .iter()
            .find(|entry| entry.id == id)
            .map(|entry| &entry.node)
    }

    /// Returns the identifier at a child-index path.
    ///
    /// The empty path selects the root. Returns `None` when no node has that
    /// path.
    ///
    /// Cost: `O(n)` lookup.
    pub fn id_at(&self, path: &[usize]) -> Option<NodeId> {
        self.entries
            .iter()
            .find(|entry| entry.path.as_slice() == path)
            .map(|entry| entry.id)
    }
}

impl Expr {
    /// Assigns deterministic node identifiers to this expression state.
    ///
    /// IDs are assigned in pre-order from `1`. The map is a separate overlay:
    /// expression equality, hashing, printing, and serialization do not
    /// change.
    ///
    /// # Examples
    ///
    /// ```
    /// use tusi::symbolic::Context;
    ///
    /// let ctx = Context::new();
    /// let expr = ctx.parse("x^2").unwrap();
    /// let map = expr.node_ids();
    /// assert_eq!(map.len(), expr.node_count());
    /// let exponent = map.id_at(&[1]).unwrap();
    /// assert_eq!(map.node(exponent).map(ToString::to_string).as_deref(), Some("2"));
    /// ```
    pub fn node_ids(&self) -> NodeIdMap {
        let mut entries = Vec::with_capacity(self.node_count());
        let mut path = Vec::new();
        let mut next = 1_u64;
        collect_nodes(self, &mut path, &mut entries, &mut next);
        let root = entries
            .first()
            .map(|entry| entry.id)
            .unwrap_or_else(|| NodeId::new(1));
        NodeIdMap { root, entries }
    }
}

fn collect_nodes(expr: &Expr, path: &mut Vec<usize>, entries: &mut Vec<NodeEntry>, next: &mut u64) {
    let id = NodeId::new(*next);
    *next += 1;
    entries.push(NodeEntry {
        id,
        path: path.clone(),
        node: expr.clone(),
    });
    match &expr.kind {
        ExprKind::Integer(_) | ExprKind::Rational(_) | ExprKind::Symbol(_) => {}
        ExprKind::Add(children) | ExprKind::Mul(children) => {
            for (index, child) in children.iter().enumerate() {
                path.push(index);
                collect_nodes(child, path, entries, next);
                path.pop();
            }
        }
        ExprKind::Pow(base, exponent) => {
            path.push(0);
            collect_nodes(base, path, entries, next);
            path.pop();
            path.push(1);
            collect_nodes(exponent, path, entries, next);
            path.pop();
        }
        ExprKind::Root { radicand, .. } => {
            path.push(0);
            collect_nodes(radicand, path, entries, next);
            path.pop();
        }
        ExprKind::Function(_, args) => {
            for (index, arg) in args.iter().enumerate() {
                path.push(index);
                collect_nodes(arg, path, entries, next);
                path.pop();
            }
        }
    }
}
