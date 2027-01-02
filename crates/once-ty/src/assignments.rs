//! Checks that only variables declared with `var` are assigned to, and that
//! `break` and `continue` appear inside a loop.

use crate::{SourceSpan, TypeError};
use once_hir::*;
use std::collections::HashMap;

pub(crate) fn check(hir: &HirProgram) -> Vec<TypeError> {
    let mut checker = AssignmentChecker::default();
    for item in &hir.items {
        match item {
            HirItem::FnDecl(function) => checker.function(function),
            HirItem::TraitDecl(decl) => decl.methods.iter().for_each(|m| checker.function(m)),
            HirItem::ImplBlock(block) => block.methods.iter().for_each(|m| checker.function(m)),
            HirItem::LetDecl(_) | HirItem::TypeDecl(_) | HirItem::StructDecl(_) => {}
        }
    }
    checker.errors
}

#[derive(Default)]
struct AssignmentChecker<'a> {
    /// Names in scope and whether they can be assigned to, innermost scope last
    scopes: Vec<HashMap<&'a str, bool>>,
    loop_depth: usize,
    errors: Vec<TypeError>,
}

impl<'a> AssignmentChecker<'a> {
    fn bind(&mut self, name: &'a str, mutable: bool) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name, mutable);
        }
    }

    fn function(&mut self, function: &'a HirFnDecl) {
        self.scopes.push(HashMap::new());
        for param in &function.params {
            self.bind(&param.name, false);
        }
        self.block(&function.body);
        self.scopes.pop();
    }

    fn block(&mut self, block: &'a HirBlock) {
        self.scopes.push(HashMap::new());
        for stmt in &block.statements {
            self.stmt(stmt);
        }
        self.scopes.pop();
    }

    fn loop_body(&mut self, body: &'a HirBlock) {
        self.loop_depth += 1;
        self.block(body);
        self.loop_depth -= 1;
    }

    fn stmt(&mut self, stmt: &'a HirStmt) {
        match stmt {
            HirStmt::Let(let_stmt) => {
                self.expr(&let_stmt.value);
                self.bind(&let_stmt.name, let_stmt.mutable);
            }
            HirStmt::Return(return_stmt) => {
                if let Some(value) = &return_stmt.value {
                    self.expr(value);
                }
            }
            HirStmt::Expr(expr) => self.expr(expr),
            HirStmt::Using(using_stmt) => {
                self.expr(&using_stmt.init);
                self.scopes.push(HashMap::new());
                self.bind(&using_stmt.name, false);
                self.block(&using_stmt.body);
                self.scopes.pop();
            }
            HirStmt::Continue(span) => self.loop_control("continue", *span),
            HirStmt::Break(span) => self.loop_control("break", *span),
        }
    }

    fn loop_control(&mut self, keyword: &'static str, span: Option<HirSpan>) {
        if self.loop_depth == 0 {
            self.errors.push(TypeError::OutsideLoop {
                keyword,
                span: source_span(span),
            });
        }
    }

    fn expr(&mut self, expr: &'a HirExpr) {
        match expr {
            HirExpr::Literal(..) | HirExpr::Ident(..) => {}
            HirExpr::Binary {
                left,
                op,
                right,
                span,
            } => {
                self.expr(left);
                self.expr(right);
                if matches!(op, HirBinaryOp::Assign) {
                    // The type checker reports names that are not in scope
                    if let Some(name) = lvalue_root(left) {
                        let mutable = self.scopes.iter().rev().find_map(|s| s.get(name));
                        if mutable == Some(&false) {
                            self.errors.push(TypeError::AssignToImmutable {
                                name: name.to_string(),
                                span: source_span(*span),
                            });
                        }
                    }
                }
            }
            HirExpr::Unary { operand, .. } => self.expr(operand),
            HirExpr::Call { args, .. } => args.iter().for_each(|arg| self.expr(arg)),
            HirExpr::Block(block, _) => self.block(block),
            HirExpr::If {
                condition,
                then_branch,
                else_branch,
                ..
            } => {
                self.expr(condition);
                self.block(then_branch);
                if let Some(else_branch) = else_branch {
                    self.expr(else_branch);
                }
            }
            HirExpr::Match { expr, arms, .. } => {
                self.expr(expr);
                for arm in arms {
                    self.scopes.push(HashMap::new());
                    self.pattern(&arm.pattern);
                    if let Some(guard) = &arm.guard {
                        self.expr(guard);
                    }
                    self.expr(&arm.body);
                    self.scopes.pop();
                }
            }
            HirExpr::For {
                item,
                collection,
                body,
                ..
            } => {
                self.expr(collection);
                self.scopes.push(HashMap::new());
                self.bind(item, false);
                self.loop_body(body);
                self.scopes.pop();
            }
            HirExpr::While {
                condition, body, ..
            } => {
                self.expr(condition);
                self.loop_body(body);
            }
            HirExpr::Array { elements, .. } => elements.iter().for_each(|element| self.expr(element)),
            HirExpr::Index { base, index, .. } => {
                self.expr(base);
                self.expr(index);
            }
            HirExpr::Try(inner, _) => self.expr(inner),
            HirExpr::Struct { fields, .. } => fields.iter().for_each(|(_, value)| self.expr(value)),
            HirExpr::FieldAccess { base, .. } => self.expr(base),
        }
    }

    fn pattern(&mut self, pattern: &'a HirPattern) {
        match pattern {
            HirPattern::Ident(name) => self.bind(name, false),
            HirPattern::EnumVariant { fields, .. } => fields.iter().for_each(|f| self.pattern(f)),
            HirPattern::Literal(_) | HirPattern::Wildcard => {}
        }
    }
}

fn lvalue_root(expr: &HirExpr) -> Option<&str> {
    match expr {
        HirExpr::Ident(name, _) => Some(name),
        HirExpr::Index { base, .. } | HirExpr::FieldAccess { base, .. } => lvalue_root(base),
        _ => None,
    }
}

fn source_span(span: Option<HirSpan>) -> Option<SourceSpan> {
    span.map(|s| SourceSpan {
        start: s.start,
        end: s.end,
        line: s.line,
        column: s.column,
    })
}
