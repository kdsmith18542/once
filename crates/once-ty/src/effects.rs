//! Effects system for the Once language
//! 
//! Implements row-polymorphic effects for:
//! - Async/await operations
//! - Channel communication
//! - Spawn operations
//! - Error handling
//! - Resource management

use once_hir::*;
use super::{Type, SourceSpan};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt;
use thiserror::Error;


/// Effect system errors with optional source location
#[derive(Error, Debug, Clone)]
pub enum EffectError {
    #[error("Effect mismatch: expected {expected}, found {found}")]
    EffectMismatch { expected: String, found: String, span: Option<SourceSpan> },
    
    #[error("Unhandled effect: {name}")]
    UnhandledEffect { name: String, span: Option<SourceSpan> },
    
    #[error("Effect row constraint unsatisfiable: {0}")]
    UnsatisfiableConstraint(String),
    
    #[error("Effect row unification failed: {0}")]
    UnificationFailed(String),
    
    #[error("Effect row contains duplicate labels: {0}")]
    DuplicateLabels(String),
}

impl EffectError {
    pub fn span(&self) -> Option<SourceSpan> {
        match self {
            EffectError::EffectMismatch { span, .. } => *span,
            EffectError::UnhandledEffect { span, .. } => *span,
            _ => None,
        }
    }

    pub fn diagnostic(&self) -> String {
        match self.span() {
            Some(span) => format!("{} at {}", self, span),
            None => self.to_string(),
        }
    }
}

/// Effect labels for different operations (aligned with ONCE-003 spec)
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EffectLabel {
    /// I/O operations (file, network, console)
    Io,
    /// Network operations
    Net,
    /// Spawn operations (creating tasks/actors)
    Spawn,
    /// Time operations (timers, sleep)
    Time,
    /// Foreign function interface
    Ffi,
    /// Non-deterministic operations
    NonDet,
    /// Custom effect (for extensions)
    Custom(String),
}

impl fmt::Display for EffectLabel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EffectLabel::Io => write!(f, "io"),
            EffectLabel::Net => write!(f, "net"),
            EffectLabel::Spawn => write!(f, "spawn"),
            EffectLabel::Time => write!(f, "time"),
            EffectLabel::Ffi => write!(f, "ffi"),
            EffectLabel::NonDet => write!(f, "nondet"),
            EffectLabel::Custom(name) => write!(f, "{}", name),
        }
    }
}

/// Effect rows for row-polymorphic effects
#[derive(Debug, Clone, PartialEq)]
pub enum EffectRow {
    /// Empty effect row (no effects)
    Empty,
    /// Effect row with a single effect
    Single { label: EffectLabel, ty: Type },
    /// Effect row with multiple effects
    Cons { label: EffectLabel, ty: Type, tail: Box<EffectRow> },
    /// Effect row variable (for row polymorphism)
    Var(EffectRowVar),
    /// Union of effect rows
    Union(Box<EffectRow>, Box<EffectRow>),
    /// Intersection of effect rows
    Intersection(Box<EffectRow>, Box<EffectRow>),
}

/// Effect row variables
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct EffectRowVar(pub usize);

impl fmt::Display for EffectRowVar {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ρ{}", self.0)
    }
}

impl fmt::Display for EffectRow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EffectRow::Empty => write!(f, "∅"),
            EffectRow::Single { label, ty } => write!(f, "{}: {}", label, ty),
            EffectRow::Cons { label, ty, tail } => {
                write!(f, "{}: {} | {}", label, ty, tail)
            }
            EffectRow::Var(var) => write!(f, "{}", var),
            EffectRow::Union(left, right) => write!(f, "{} ∪ {}", left, right),
            EffectRow::Intersection(left, right) => write!(f, "{} ∩ {}", left, right),
        }
    }
}

/// Effectful types
#[derive(Debug, Clone, PartialEq)]
pub struct EffectfulType {
    pub base_type: Type,
    pub effects: EffectRow,
}

impl fmt::Display for EffectfulType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} @ {}", self.base_type, self.effects)
    }
}

/// Effect constraints
#[derive(Debug, Clone, PartialEq)]
pub enum EffectConstraint {
    /// Effect row equality
    Equal { left: EffectRow, right: EffectRow },
    /// Effect row subsumption (left subsumes right)
    Subsumes { left: EffectRow, right: EffectRow },
    /// Effect row disjointness
    Disjoint { left: EffectRow, right: EffectRow },
    /// Effect row contains specific effect
    Contains { row: EffectRow, effect: EffectLabel },
    /// Effect row does not contain specific effect
    NotContains { row: EffectRow, effect: EffectLabel },
}

/// Effect environment for tracking effects
#[derive(Debug, Clone)]
pub struct EffectEnv {
    /// Effect row bindings
    pub bindings: HashMap<String, EffectRow>,
    /// Effect constraints
    pub constraints: Vec<EffectConstraint>,
    /// Next effect row variable ID
    pub next_row_var_id: usize,
    /// Effect row variables
    pub row_vars: HashSet<EffectRowVar>,
}

impl EffectEnv {
    pub fn new() -> Self {
        Self {
            bindings: HashMap::new(),
            constraints: Vec::new(),
            next_row_var_id: 0,
            row_vars: HashSet::new(),
        }
    }

    pub fn fresh_row_var(&mut self) -> EffectRowVar {
        let var = EffectRowVar(self.next_row_var_id);
        self.next_row_var_id += 1;
        self.row_vars.insert(var.clone());
        var
    }

    pub fn add_constraint(&mut self, constraint: EffectConstraint) {
        self.constraints.push(constraint);
    }
}

/// Effect checker for Once programs
pub struct EffectChecker {
    pub env: EffectEnv,
    /// Final effect row for every declared function (annotated or inferred).
    pub function_effects: BTreeMap<String, EffectRow>,
    errors: Vec<EffectError>,
}

fn collect_functions(hir: &HirProgram) -> Vec<&HirFnDecl> {
    let mut functions = Vec::new();
    for item in &hir.items {
        match item {
            HirItem::FnDecl(f) => functions.push(f),
            HirItem::TraitDecl(t) => functions.extend(t.methods.iter()),
            HirItem::ImplBlock(i) => functions.extend(i.methods.iter()),
            _ => {}
        }
    }
    functions
}

impl EffectChecker {
    pub fn new() -> Self {
        Self {
            env: EffectEnv::new(),
            function_effects: BTreeMap::new(),
            errors: Vec::new(),
        }
    }

    fn effect_label(name: &str) -> EffectLabel {
        match name {
            "io" => EffectLabel::Io,
            "spawn" => EffectLabel::Spawn,
            "time" => EffectLabel::Time,
            "net" => EffectLabel::Net,
            "ffi" => EffectLabel::Ffi,
            "nondet" => EffectLabel::NonDet,
            other => EffectLabel::Custom(other.to_string()),
        }
    }

    fn declared_effect_row(&self, fn_decl: &HirFnDecl) -> EffectRow {
        let mut declared = EffectRow::Empty;
        if let Some(effects_row) = &fn_decl.effects {
            for effect_name in &effects_row.effects {
                if effect_name == "pure" {
                    continue;
                }
                let label = Self::effect_label(effect_name);
                declared = self.union_effect_rows(
                    declared,
                    EffectRow::Single { label, ty: Type::Unit },
                );
            }
        }
        self.canonical_effect_row(declared)
    }

    fn effect_set(&self, row: &EffectRow) -> BTreeSet<EffectLabel> {
        let mut labels = BTreeSet::new();
        match row {
            EffectRow::Empty => {}
            EffectRow::Single { label, .. } => {
                labels.insert(label.clone());
            }
            EffectRow::Cons { label, tail, .. } => {
                labels.insert(label.clone());
                labels.extend(self.effect_set(tail));
            }
            EffectRow::Var(_) => {}
            EffectRow::Union(left, right) | EffectRow::Intersection(left, right) => {
                labels.extend(self.effect_set(left));
                labels.extend(self.effect_set(right));
            }
        }
        labels
    }

    fn canonical_effect_row(&self, row: EffectRow) -> EffectRow {
        let mut canonical = EffectRow::Empty;
        for label in self.effect_set(&row) {
            canonical = self.union_effect_rows(
                canonical,
                EffectRow::Single { label, ty: Type::Unit },
            );
        }
        canonical
    }

    /// Whether `function`'s final effect row contains `effect`.
    pub fn has_effect(&self, function: &str, effect: &EffectLabel) -> bool {
        self.function_effects
            .get(function)
            .is_some_and(|row| self.effect_set(row).contains(effect))
    }

    pub fn check(&mut self, hir: &HirProgram) -> Result<(), Vec<EffectError>> {
        let functions = collect_functions(hir);

        // Module-level lets are evaluated in the shared environment.
        let mut global_env = self.env.clone();
        for item in &hir.items {
            if let HirItem::LetDecl(let_decl) = item {
                let effects = self.check_expr(&let_decl.value, &mut global_env)?;
                let effects = self.canonical_effect_row(effects);
                global_env.bindings.insert(let_decl.name.clone(), effects);
            }
        }
        self.env = global_env;

        for function in &functions {
            let declared = self.declared_effect_row(function);
            self.function_effects.insert(function.name.clone(), declared);
        }

        // Infer unannotated private functions to a fixed point so called
        // functions contribute their effects transitively.
        let max_iterations = functions.len().max(1) + 2;
        for _ in 0..max_iterations {
            let mut changed = false;
            for function in &functions {
                let body_effects = self.infer_body_effects(function)?;
                let target = if function.effects.is_some() {
                    self.declared_effect_row(function)
                } else {
                    self.canonical_effect_row(body_effects)
                };
                let previous = self
                    .function_effects
                    .get(&function.name)
                    .cloned()
                    .unwrap_or(EffectRow::Empty);
                if self.effect_set(&previous) != self.effect_set(&target) {
                    self.function_effects.insert(function.name.clone(), target);
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }

        // Validate every function against its declared effects (or the
        // public-function requirement to declare effects explicitly).
        for function in &functions {
            let body_effects = self.canonical_effect_row(self.infer_body_effects(function)?);
            let span = function.span.map(|hs| SourceSpan {
                start: hs.start,
                end: hs.end,
                line: hs.line,
                column: hs.column,
            });
            if function.is_public && function.effects.is_none() {
                if !self.effect_set(&body_effects).is_empty() {
                    self.errors.push(EffectError::UnhandledEffect {
                        name: format!(
                            "Exported function '{}' must declare effects explicitly. Use '!effects' annotation.",
                            function.name
                        ),
                        span,
                    });
                }
            } else if function.effects.is_some() {
                let declared = self.declared_effect_row(function);
                if !self.effect_set(&body_effects).is_subset(&self.effect_set(&declared)) {
                    self.errors.push(EffectError::UnhandledEffect {
                        name: format!(
                            "Function '{}' has unhandled effects. Body effects: {}, Declared: {}",
                            function.name, body_effects, declared
                        ),
                        span,
                    });
                }
            }
        }

        // Store the final inferred rows for unannotated functions.
        for function in &functions {
            if function.effects.is_none() {
                let body = self.canonical_effect_row(self.infer_body_effects(function)?);
                self.function_effects.insert(function.name.clone(), body);
            }
        }

        self.solve_constraints()?;

        if self.errors.is_empty() {
            Ok(())
        } else {
            Err(self.errors.clone())
        }
    }

    fn infer_body_effects(&self, fn_decl: &HirFnDecl) -> Result<EffectRow, Vec<EffectError>> {
        let mut fn_env = self.env.clone();
        self.check_block(&fn_decl.body, &mut fn_env)
    }

    fn check_block(&self, block: &HirBlock, env: &mut EffectEnv) -> Result<EffectRow, Vec<EffectError>> {
        let mut combined_effects = EffectRow::Empty;

        for stmt in &block.statements {
            let stmt_effects = self.check_stmt(stmt, env)?;
            combined_effects = self.union_effect_rows(combined_effects, stmt_effects);
        }

        Ok(combined_effects)
    }

    fn check_stmt(&self, stmt: &HirStmt, env: &mut EffectEnv) -> Result<EffectRow, Vec<EffectError>> {
        match stmt {
            HirStmt::Let(let_stmt) => {
                let value_effects = self.check_expr(&let_stmt.value, env)?;
                let value_effects = self.canonical_effect_row(value_effects);
                env.bindings.insert(let_stmt.name.clone(), value_effects.clone());
                Ok(value_effects)
            }
            HirStmt::Return(return_stmt) => {
                if let Some(expr) = &return_stmt.value {
                    self.check_expr(expr, env)
                } else {
                    Ok(EffectRow::Empty)
                }
            }
            HirStmt::Expr(expr) => self.check_expr(expr, env),
            HirStmt::Continue(_) | HirStmt::Break(_) => Ok(EffectRow::Empty),
            HirStmt::Using(using_stmt) => {
                let init_effects = self.check_expr(&using_stmt.init, env)?;
                env.bindings.insert(using_stmt.name.clone(), init_effects.clone());
                let mut body_env = env.clone();
                let body_effects = self.check_block(&using_stmt.body, &mut body_env)?;
                Ok(self.union_effect_rows(init_effects, body_effects))
            }
        }
    }

    fn check_expr(&self, expr: &HirExpr, env: &mut EffectEnv) -> Result<EffectRow, Vec<EffectError>> {
        match expr {
            HirExpr::Literal(_, _) => Ok(EffectRow::Empty),
            HirExpr::Ident(name, _) => {
                if let Some(effects) = env.bindings.get(name) {
                    Ok(effects.clone())
                } else {
                    Ok(EffectRow::Empty)
                }
            }
            HirExpr::Call { function, args, .. } => {
                let mut arg_effects = EffectRow::Empty;
                for arg in args {
                    let arg_effect = self.check_expr(arg, env)?;
                    arg_effects = self.union_effect_rows(arg_effects, arg_effect);
                }

                let call_effects = match function.as_str() {
                    "spawn" | "await" => EffectRow::Single {
                        label: EffectLabel::Spawn,
                        ty: Type::Unit,
                    },
                    "send" | "recv" | "print" => EffectRow::Single {
                        label: EffectLabel::Io,
                        ty: Type::Unit,
                    },
                    _ => self
                        .function_effects
                        .get(function)
                        .cloned()
                        .unwrap_or(EffectRow::Empty),
                };

                Ok(self.union_effect_rows(arg_effects, call_effects))
            }
            HirExpr::Unary { operand, .. } => self.check_expr(operand, env),
            HirExpr::Binary { left, op: _, right, .. } => {
                let left_effects = self.check_expr(left, env)?;
                let right_effects = self.check_expr(right, env)?;
                Ok(self.union_effect_rows(left_effects, right_effects))
            }
            HirExpr::Block(block, _) => {
                let mut block_env = env.clone();
                self.check_block(block, &mut block_env)
            }
            HirExpr::If { condition, then_branch, else_branch, .. } => {
                let cond_effects = self.check_expr(condition, env)?;
                let mut then_env = env.clone();
                let then_effects = self.check_block(then_branch, &mut then_env)?;
                let mut combined = self.union_effect_rows(cond_effects, then_effects);
                if let Some(else_expr) = else_branch {
                    let mut else_env = env.clone();
                    let else_effects = self.check_expr(else_expr, &mut else_env)?;
                    combined = self.union_effect_rows(combined, else_effects);
                }
                Ok(combined)
            }
            HirExpr::Match { expr: scrutinee, arms, .. } => {
                let mut combined = self.check_expr(scrutinee, env)?;
                for arm in arms {
                    let mut arm_env = env.clone();
                    let arm_effects = self.check_expr(&arm.body, &mut arm_env)?;
                    combined = self.union_effect_rows(combined, arm_effects);
                }
                Ok(combined)
            }
            HirExpr::For { item: _, collection, body, .. } => {
                let coll_effects = self.check_expr(collection, env)?;
                let mut body_env = env.clone();
                let body_effects = self.check_block(body, &mut body_env)?;
                Ok(self.union_effect_rows(coll_effects, body_effects))
            }
            HirExpr::Array { elements, .. } => {
                let mut effects = EffectRow::Empty;
                for element in elements {
                    let element_effects = self.check_expr(element, env)?;
                    effects = self.union_effect_rows(effects, element_effects);
                }
                Ok(effects)
            }
            HirExpr::Index { base, index, .. } => {
                let base_effects = self.check_expr(base, env)?;
                let index_effects = self.check_expr(index, env)?;
                Ok(self.union_effect_rows(base_effects, index_effects))
            }
            HirExpr::Try(inner, _) => self.check_expr(inner, env),
            HirExpr::Struct { name: _, fields, .. } => {
                let mut effects = EffectRow::Empty;
                for (_, val) in fields {
                    let val_effects = self.check_expr(val, env)?;
                    effects = self.union_effect_rows(effects, val_effects);
                }
                Ok(effects)
            }
            HirExpr::FieldAccess { base, field: _, .. } => self.check_expr(base, env),
            HirExpr::While { condition, body, .. } => {
                let cond_effects = self.check_expr(condition, env)?;
                let mut body_env = env.clone();
                let body_effects = self.check_block(body, &mut body_env)?;
                Ok(self.union_effect_rows(cond_effects, body_effects))
            }
        }
    }

    pub fn union_effect_rows(&self, left: EffectRow, right: EffectRow) -> EffectRow {
        match (left, right) {
            (EffectRow::Empty, right) => right,
            (left, EffectRow::Empty) => left,
            (left, right) => EffectRow::Union(Box::new(left), Box::new(right)),
        }
    }

    fn solve_constraints(&mut self) -> Result<(), Vec<EffectError>> {
        // Simple constraint solver for effects
        // In a full implementation, this would use sophisticated unification
        for constraint in &self.env.constraints {
            match constraint {
                EffectConstraint::Equal { left, right } => {
                    if !self.unify_effect_rows(left, right) {
                        self.errors.push(EffectError::UnificationFailed(
                            format!("Cannot unify {} and {}", left, right)
                        ));
                    }
                }
                EffectConstraint::Subsumes { left, right } => {
                    if !self.subsumes_effect_rows(left, right) {
                        self.errors.push(EffectError::UnsatisfiableConstraint(
                            format!("{} does not subsume {}", left, right)
                        ));
                    }
                }
                EffectConstraint::Disjoint { left, right } => {
                    if !self.disjoint_effect_rows(left, right) {
                        self.errors.push(EffectError::UnsatisfiableConstraint(
                            format!("{} and {} are not disjoint", left, right)
                        ));
                    }
                }
                EffectConstraint::Contains { row, effect } => {
                    if !self.contains_effect(row, effect) {
                        self.errors.push(EffectError::UnhandledEffect {
                            name: format!("Effect row {} does not contain {}", row, effect),
                            span: None,
                        });
                    }
                }
                EffectConstraint::NotContains { row, effect } => {
                    if self.contains_effect(row, effect) {
                        self.errors.push(EffectError::UnhandledEffect {
                            name: format!("Effect row {} contains {}", row, effect),
                            span: None,
                        });
                    }
                }
            }
        }

        if self.errors.is_empty() {
            Ok(())
        } else {
            Err(self.errors.clone())
        }
    }

    fn unify_effect_rows(&self, left: &EffectRow, right: &EffectRow) -> bool {
        match (left, right) {
            (EffectRow::Empty, EffectRow::Empty) => true,
            (EffectRow::Var(_), _) | (_, EffectRow::Var(_)) => true, // Variables can unify with anything
            (EffectRow::Single { label: l1, ty: t1 }, EffectRow::Single { label: l2, ty: t2 }) => {
                l1 == l2 && self.unify_types(t1, t2)
            }
            (EffectRow::Cons { label: l1, ty: t1, tail: tail1 }, EffectRow::Cons { label: l2, ty: t2, tail: tail2 }) => {
                l1 == l2 && self.unify_types(t1, t2) && self.unify_effect_rows(tail1, tail2)
            }
            (EffectRow::Union(l1, r1), EffectRow::Union(l2, r2)) => {
                self.unify_effect_rows(l1, l2) && self.unify_effect_rows(r1, r2)
            }
            _ => false,
        }
    }

    fn subsumes_effect_rows(&self, left: &EffectRow, right: &EffectRow) -> bool {
        match (left, right) {
            (_, EffectRow::Empty) => true,
            (EffectRow::Empty, _) => false,
            (EffectRow::Single { label, .. }, right) => self.contains_effect(right, label),
            (EffectRow::Cons { label, tail, .. }, right) => {
                self.contains_effect(right, label) && self.subsumes_effect_rows(tail, right)
            }
            (EffectRow::Union(l1, r1), right) => {
                self.subsumes_effect_rows(l1, right) && self.subsumes_effect_rows(r1, right)
            }
            // If right is a single/cons/union, we need to check if every element of right is in left
            (left, EffectRow::Single { label, .. }) => self.contains_effect(left, label),
            (left, EffectRow::Cons { label, tail, .. }) => {
                self.contains_effect(left, label) && self.subsumes_effect_rows(left, tail)
            }
            (left, EffectRow::Union(l2, r2)) => {
                self.subsumes_effect_rows(left, l2) && self.subsumes_effect_rows(left, r2)
            }
            (EffectRow::Var(_), _) | (_, EffectRow::Var(_)) => true,
            _ => self.unify_effect_rows(left, right),
        }
    }

    fn disjoint_effect_rows(&self, left: &EffectRow, right: &EffectRow) -> bool {
        // Simplified disjointness check
        match (left, right) {
            (EffectRow::Empty, _) | (_, EffectRow::Empty) => true,
            (EffectRow::Var(_), _) | (_, EffectRow::Var(_)) => true,
            _ => !self.unify_effect_rows(left, right),
        }
    }

    pub fn contains_effect(&self, row: &EffectRow, effect: &EffectLabel) -> bool {
        match row {
            EffectRow::Empty => false,
            EffectRow::Single { label, .. } => label == effect,
            EffectRow::Cons { label, tail, .. } => label == effect || self.contains_effect(tail, effect),
            EffectRow::Var(_) => true, // Variables may contain any effect
            EffectRow::Union(left, right) => self.contains_effect(left, effect) || self.contains_effect(right, effect),
            EffectRow::Intersection(left, right) => self.contains_effect(left, effect) && self.contains_effect(right, effect),
        }
    }

    fn unify_types(&self, left: &Type, right: &Type) -> bool {
        match (left, right) {
            (Type::Var(_), _) | (_, Type::Var(_)) => true,
            (Type::Unit, Type::Unit) => true,
            (Type::Int, Type::Int) => true,
            (Type::Bool, Type::Bool) => true,
            (Type::Float, Type::Float) => true,
            (Type::Str, Type::Str) => true,
            (Type::Function { params: p1, return_type: r1 }, Type::Function { params: p2, return_type: r2 }) => {
                p1.len() == p2.len() && 
                p1.iter().zip(p2.iter()).all(|(a, b)| self.unify_types(a, b)) &&
                self.unify_types(r1, r2)
            }
            _ => false,
        }
    }
}

/// Effect inference for Once programs
pub struct EffectInferencer {
    checker: EffectChecker,
}

impl EffectInferencer {
    pub fn new() -> Self {
        Self {
            checker: EffectChecker::new(),
        }
    }

    pub fn infer(&mut self, hir: &HirProgram) -> Result<EffectfulType, Vec<EffectError>> {
        self.checker.check(hir)?;
        let effects = self
            .checker
            .function_effects
            .get("main")
            .cloned()
            .unwrap_or(EffectRow::Empty);
        Ok(EffectfulType {
            base_type: Type::Unit,
            effects,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use once_hir::{HirProgram, HirItem, HirFnDecl, HirBlock, HirStmt, HirExpr, HirLiteral};

    #[test]
    fn test_effect_row_union() {
        let checker = EffectChecker::new();
        
        let left = EffectRow::Single {
            label: EffectLabel::Spawn,
            ty: Type::Unit,
        };
        let right = EffectRow::Single {
            label: EffectLabel::Io,
            ty: Type::Unit,
        };
        
        let union = checker.union_effect_rows(left, right);
        assert!(matches!(union, EffectRow::Union(_, _)));
    }

    #[test]
    fn test_effect_contains() {
        let checker = EffectChecker::new();
        
        let row = EffectRow::Single {
            label: EffectLabel::Spawn,
            ty: Type::Unit,
        };
        
        assert!(checker.contains_effect(&row, &EffectLabel::Spawn));
        assert!(!checker.contains_effect(&row, &EffectLabel::Io));
    }

    #[test]
    fn test_empty_effect_row() {
        let checker = EffectChecker::new();
        
        let row = EffectRow::Empty;
        
        assert!(!checker.contains_effect(&row, &EffectLabel::Spawn));
        assert!(!checker.contains_effect(&row, &EffectLabel::Io));
    }
}