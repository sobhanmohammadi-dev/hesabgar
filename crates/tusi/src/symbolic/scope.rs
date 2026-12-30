//! Declared variables, assumptions, and assigned values.

use std::collections::BTreeMap;

use crate::symbolic::diagnostics::{Diagnostic, DiagnosticCode, DiagnosticSeverity};
use crate::symbolic::eval::{Assignment, Value};
use crate::symbolic::expr::{Symbol, SymbolAssumptions};

/// A declared variable with optional assumptions and an optional value.
///
/// # Examples
///
/// ```
/// use tusi::symbolic::{Scope, Symbol, SymbolAssumptions};
/// use tusi::BigRational;
///
/// let x = Symbol::new("x").unwrap();
/// let mut scope = Scope::new();
/// scope.declare(x.clone(), SymbolAssumptions::new().with_integer()).unwrap();
/// scope.assign(x.clone(), tusi::symbolic::Value::Exact(BigRational::from_integer(3))).unwrap();
/// let declaration = scope.declaration(&x).unwrap();
/// assert!(declaration.assumptions().is_integer());
/// assert!(declaration.is_assigned());
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct VariableDeclaration {
    assumptions: SymbolAssumptions,
    value: Option<Value>,
}

impl VariableDeclaration {
    /// Returns the declared assumptions.
    pub fn assumptions(&self) -> SymbolAssumptions {
        self.assumptions
    }

    /// Returns the assigned value when one exists.
    pub fn value(&self) -> Option<&Value> {
        self.value.as_ref()
    }

    /// Returns `true` when a value is assigned.
    pub fn is_assigned(&self) -> bool {
        self.value.is_some()
    }
}

/// A variable scope with declarations and assigned values.
///
/// A scope separates known variables from unknown symbols. Declaring a
/// symbol adds explicit assumptions. Assigning a value either creates a
/// declaration with assumptions inferred from the value, or checks the value
/// against existing assumptions. Contradictory declarations or values
/// return a structured [`Diagnostic`].
///
/// # Examples
///
/// ```
/// use tusi::symbolic::{Context, Scope, Symbol, SymbolAssumptions};
/// use tusi::BigRational;
///
/// let x = Symbol::new("x").unwrap();
/// let mut scope = Scope::new();
/// scope.declare(x.clone(), SymbolAssumptions::new().with_positive()).unwrap();
/// scope.assign(x.clone(), tusi::symbolic::Value::Exact(BigRational::from_integer(2))).unwrap();
/// assert!(scope.contains(&x));
/// let assignment = scope.assignment();
/// let ctx = Context::new();
/// assert_eq!(ctx.eval_exact(&ctx.parse("x + 1").unwrap(), &assignment).unwrap(), BigRational::from_integer(3));
/// ```
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scope {
    declarations: BTreeMap<Symbol, VariableDeclaration>,
}

impl Scope {
    /// Creates an empty scope.
    pub fn new() -> Self {
        Self::default()
    }

    /// Declares a variable or adds compatible assumptions to an existing one.
    ///
    /// # Errors
    ///
    /// Returns a [`Diagnostic`] with code
    /// [`DiagnosticCode::DeclarationConflict`] when the new assumptions
    /// contradict existing assumptions or an assigned value.
    pub fn declare(
        &mut self,
        symbol: Symbol,
        assumptions: SymbolAssumptions,
    ) -> Result<(), Diagnostic> {
        if let Some(existing) = self.declarations.get_mut(&symbol) {
            let Some(merged) = merge_assumptions(existing.assumptions, assumptions) else {
                return Err(Diagnostic::new(
                    DiagnosticCode::DeclarationConflict,
                    DiagnosticSeverity::Error,
                    format!("conflicting assumptions for symbol '{symbol}'"),
                )
                .with_suggestion(format!("use compatible assumptions for '{symbol}'")));
            };
            if let Some(value) = &existing.value {
                check_value(value, merged, &symbol)?;
            }
            existing.assumptions = merged;
        } else {
            self.declarations.insert(
                symbol,
                VariableDeclaration {
                    assumptions,
                    value: None,
                },
            );
        }
        Ok(())
    }

    /// Assigns a value to a symbol.
    ///
    /// If the symbol is not declared yet, this creates a declaration with
    /// assumptions inferred from the value.
    ///
    /// # Errors
    ///
    /// Returns a [`Diagnostic`] with code
    /// [`DiagnosticCode::DeclarationConflict`] when the value contradicts
    /// the declared assumptions.
    pub fn assign(&mut self, symbol: Symbol, value: Value) -> Result<(), Diagnostic> {
        let existing = self.declarations.get(&symbol).map(|decl| decl.assumptions);
        let assumptions = match existing {
            Some(assumptions) => {
                check_value(&value, assumptions, &symbol)?;
                assumptions
            }
            None => assumptions_from_value(&value),
        };
        if let Some(declaration) = self.declarations.get_mut(&symbol) {
            declaration.assumptions = assumptions;
            declaration.value = Some(value);
        } else {
            self.declarations.insert(
                symbol,
                VariableDeclaration {
                    assumptions,
                    value: Some(value),
                },
            );
        }
        Ok(())
    }

    /// Returns the declaration for a symbol when it is declared.
    pub fn declaration(&self, symbol: &Symbol) -> Option<&VariableDeclaration> {
        self.declarations.get(symbol)
    }

    /// Returns the declared assumptions for a symbol.
    ///
    /// Unknown symbols return `None`.
    pub fn assumptions(&self, symbol: &Symbol) -> Option<SymbolAssumptions> {
        self.declarations
            .get(symbol)
            .map(|declaration| declaration.assumptions)
    }

    /// Returns the assigned value for a symbol when one exists.
    pub fn value(&self, symbol: &Symbol) -> Option<&Value> {
        self.declarations
            .get(symbol)
            .and_then(|declaration| declaration.value.as_ref())
    }

    /// Returns `true` when the symbol is declared or assigned.
    pub fn contains(&self, symbol: &Symbol) -> bool {
        self.declarations.contains_key(symbol)
    }

    /// Returns `true` when the symbol has an assigned value.
    pub fn is_assigned(&self, symbol: &Symbol) -> bool {
        self.declarations
            .get(symbol)
            .is_some_and(|declaration| declaration.value.is_some())
    }

    /// Returns the number of declared symbols.
    pub fn len(&self) -> usize {
        self.declarations.len()
    }

    /// Returns `true` when no symbol is declared.
    pub fn is_empty(&self) -> bool {
        self.declarations.is_empty()
    }

    /// Returns the declared symbols in sorted order.
    pub fn symbols(&self) -> Vec<Symbol> {
        self.declarations.keys().cloned().collect()
    }

    /// Builds an evaluation [`Assignment`] from all assigned values.
    ///
    /// Declared symbols without values are not included.
    pub fn assignment(&self) -> Assignment {
        let mut assignment = Assignment::new();
        for (symbol, declaration) in &self.declarations {
            if let Some(value) = &declaration.value {
                assignment.insert(symbol.clone(), value.clone());
            }
        }
        assignment
    }
}

fn merge_assumptions(
    existing: SymbolAssumptions,
    added: SymbolAssumptions,
) -> Option<SymbolAssumptions> {
    if (existing.is_positive() && added.is_negative())
        || (existing.is_negative() && added.is_positive())
    {
        return None;
    }
    let mut merged = existing;
    if added.is_complex() {
        merged = merged.with_complex();
    }
    if added.is_real() {
        merged = merged.with_real();
    }
    if added.is_rational() {
        merged = merged.with_rational();
    }
    if added.is_integer() {
        merged = merged.with_integer();
    }
    if added.is_nonzero() {
        merged = merged.with_nonzero();
    }
    if added.is_positive() {
        merged = merged.with_positive();
    }
    if added.is_negative() {
        merged = merged.with_negative();
    }
    Some(merged)
}

fn assumptions_from_value(value: &Value) -> SymbolAssumptions {
    match value {
        Value::Exact(value) => {
            let mut assumptions = if value.is_integer() {
                SymbolAssumptions::new().with_integer()
            } else {
                SymbolAssumptions::new().with_rational()
            };
            if value.numerator().is_positive() {
                assumptions = assumptions.with_positive();
            } else if value.numerator().is_negative() {
                assumptions = assumptions.with_negative();
            }
            assumptions
        }
        Value::Approximate { value, bound } => {
            let raw = value.to_f64();
            let margin = bound.absolute();
            let mut assumptions = SymbolAssumptions::new().with_real();
            if raw > margin {
                assumptions = assumptions.with_positive();
            } else if raw < -margin {
                assumptions = assumptions.with_negative();
            }
            assumptions
        }
    }
}

fn check_value(
    value: &Value,
    assumptions: SymbolAssumptions,
    symbol: &Symbol,
) -> Result<(), Diagnostic> {
    let valid = match value {
        Value::Exact(value) => {
            let integer_ok = !assumptions.is_integer() || value.is_integer();
            let positive_ok = !assumptions.is_positive() || value.numerator().is_positive();
            let negative_ok = !assumptions.is_negative() || value.numerator().is_negative();
            let nonzero_ok = !assumptions.is_nonzero() || !value.numerator().is_zero();
            integer_ok && positive_ok && negative_ok && nonzero_ok
        }
        Value::Approximate { value, bound } => {
            let exact_domain_ok = !(assumptions.is_integer() || assumptions.is_rational());
            let raw = value.to_f64();
            let margin = bound.absolute();
            let positive_ok = !assumptions.is_positive() || raw > margin;
            let negative_ok = !assumptions.is_negative() || raw < -margin;
            let nonzero_ok = !assumptions.is_nonzero() || raw.abs() > margin;
            exact_domain_ok && positive_ok && negative_ok && nonzero_ok
        }
    };
    if valid {
        Ok(())
    } else {
        Err(Diagnostic::new(
            DiagnosticCode::DeclarationConflict,
            DiagnosticSeverity::Error,
            format!("value conflicts with declared domain for symbol '{symbol}'"),
        )
        .with_suggestion("change the declaration or assign a compatible value"))
    }
}
