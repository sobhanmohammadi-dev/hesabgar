//! Finite sets of canonical symbolic expressions.
//!
//! # Scope
//!
//! A [`Set`] is a finite set whose elements are canonical symbolic
//! expressions. Elements are normalized through expression canonicalization
//! and stored in canonical expression order. Duplicate elements are removed.
//! Sets of sets, infinite sets, and set-builder notation are outside this
//! finite-set scope.
//!
//! # Examples
//!
//! ```
//! use tusi::{Context, Set};
//!
//! let ctx = Context::new();
//! let set = ctx.parse_set("{2, 1, 2}").unwrap();
//! assert_eq!(set.cardinality(), 2);
//! assert!(set.contains(&ctx.integer(1)));
//! assert_eq!(set.to_string(), "{1, 2}");
//! ```

use core::fmt;
use std::collections::BTreeSet;

use crate::symbolic::Expr;

/// Prefix of the versioned set serialization.
pub const SET_SERIALIZATION_PREFIX: &str = "tusi-set-v1:";

/// A finite set of canonical symbolic expressions.
///
/// The elements are stored in canonical order, and duplicates are removed.
/// Two sets are equal when they contain the same canonical elements.
///
/// # Examples
///
/// ```
/// use tusi::Set;
///
/// let set = Set::from_elements([tusi::symbolic::Expr::integer(2), tusi::symbolic::Expr::integer(1)]);
/// assert_eq!(set.to_string(), "{1, 2}");
/// assert_eq!(set.cardinality(), 2);
/// ```
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Set {
    elements: BTreeSet<Expr>,
}

impl Set {
    /// Creates an empty set.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates an empty set.
    pub fn empty() -> Self {
        Self::new()
    }

    /// Creates a set with one element.
    pub fn singleton(element: Expr) -> Self {
        let mut set = Self::new();
        set.insert(element);
        set
    }

    /// Creates a set from any iterable of expressions.
    ///
    /// Duplicate canonical expressions are kept once.
    pub fn from_elements<I>(elements: I) -> Self
    where
        I: IntoIterator<Item = Expr>,
    {
        elements.into_iter().collect()
    }

    /// Returns the number of elements in the set.
    pub fn len(&self) -> usize {
        self.elements.len()
    }

    /// Returns the cardinality of the set.
    pub fn cardinality(&self) -> usize {
        self.elements.len()
    }

    /// Returns `true` when the set has no elements.
    pub fn is_empty(&self) -> bool {
        self.elements.is_empty()
    }

    /// Returns `true` when `element` is a member of the set.
    pub fn contains(&self, element: &Expr) -> bool {
        self.elements.contains(element)
    }

    /// Adds an element and returns `true` when it was not already present.
    pub fn insert(&mut self, element: Expr) -> bool {
        self.elements.insert(element)
    }

    /// Adds all elements from an iterable.
    pub fn extend<I>(&mut self, elements: I)
    where
        I: IntoIterator<Item = Expr>,
    {
        self.elements.extend(elements);
    }

    /// Iterates over the elements in canonical order.
    pub fn iter(&self) -> impl Iterator<Item = &Expr> + '_ {
        self.elements.iter()
    }

    /// Returns the elements in canonical order.
    pub fn elements(&self) -> Vec<Expr> {
        self.elements.iter().cloned().collect()
    }

    /// Returns the union of two sets.
    pub fn union(&self, other: &Self) -> Self {
        self.elements.union(&other.elements).cloned().collect()
    }

    /// Returns the intersection of two sets.
    pub fn intersection(&self, other: &Self) -> Self {
        self.elements
            .intersection(&other.elements)
            .cloned()
            .collect()
    }

    /// Returns the difference `self \ other`.
    pub fn difference(&self, other: &Self) -> Self {
        self.elements.difference(&other.elements).cloned().collect()
    }

    /// Returns `true` when every element of this set is in `other`.
    pub fn is_subset(&self, other: &Self) -> bool {
        self.elements.is_subset(&other.elements)
    }

    /// Returns `true` when this set is a proper subset of `other`.
    pub fn is_proper_subset(&self, other: &Self) -> bool {
        self.is_subset(other) && self != other
    }

    /// Returns `true` when every element of `other` is in this set.
    pub fn is_superset(&self, other: &Self) -> bool {
        self.elements.is_superset(&other.elements)
    }

    /// Returns `true` when this set is a proper superset of `other`.
    pub fn is_proper_superset(&self, other: &Self) -> bool {
        self.is_superset(other) && self != other
    }

    /// Returns a versioned stable serialization of this set.
    ///
    /// The result starts with [`SET_SERIALIZATION_PREFIX`] followed by the
    /// canonical set text.
    ///
    /// # Examples
    ///
    /// ```
    /// use tusi::{Context, Set};
    ///
    /// let ctx = Context::new();
    /// let set = ctx.parse_set("{2, 1, 2}").unwrap();
    /// let text = set.serialize();
    /// assert_eq!(text, "tusi-set-v1:{1, 2}");
    /// assert_eq!(ctx.deserialize_set(&text).unwrap(), set);
    /// ```
    pub fn serialize(&self) -> String {
        format!("{SET_SERIALIZATION_PREFIX}{self}")
    }
}

impl FromIterator<Expr> for Set {
    fn from_iter<T: IntoIterator<Item = Expr>>(iter: T) -> Self {
        Self {
            elements: iter.into_iter().collect(),
        }
    }
}

impl fmt::Display for Set {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("{")?;
        for (index, element) in self.elements.iter().enumerate() {
            if index > 0 {
                f.write_str(", ")?;
            }
            write!(f, "{element}")?;
        }
        f.write_str("}")
    }
}
