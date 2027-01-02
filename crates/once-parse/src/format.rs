//! Canonical formatter for Once source code.
//! Pretty-prints AST back to canonical Once syntax.

use crate::*;

pub fn format_program(program: &Program) -> String {
    let mut out = String::new();
    for item in &program.items {
        format_item(item, 0, &mut out);
        out.push('\n');
    }
    out
}

fn indent(depth: usize) -> String {
    "    ".repeat(depth)
}

fn format_item(item: &Item, depth: usize, out: &mut String) {
    match item {
        Item::FnDecl(f) => {
            let vis = if f.is_public { "export " } else { "" };
            out.push_str(&format!("{}{}fn {}", indent(depth), vis, f.name));
            if !f.type_params.is_empty() {
                out.push('<');
                for (i, p) in f.type_params.iter().enumerate() {
                    if i > 0 { out.push_str(", "); }
                    out.push_str(&p.name);
                }
                out.push('>');
            }
            out.push('(');
            for (i, p) in f.params.iter().enumerate() {
                if i > 0 { out.push_str(", "); }
                out.push_str(&p.name);
                if let Some(ty) = &p.type_annotation {
                    out.push_str(": ");
                    format_type(ty, out);
                }
            }
            out.push(')');
            if let Some(ty) = &f.return_type {
                out.push_str(" -> ");
                format_type(ty, out);
            }
            if let Some(eff) = &f.effects {
                out.push_str(&format!(" ![{}]", eff.effects.join(", ")));
            }
            out.push(' ');
            format_block(&f.body, depth, false, out);
        }
        Item::LetDecl(l) => {
            let kw = if l.mutable { "var" } else { "let" };
            out.push_str(&format!("{}{} {}", indent(depth), kw, l.name));
            if let Some(ty) = &l.type_annotation {
                out.push_str(": ");
                format_type(ty, out);
            }
            out.push_str(" = ");
            format_expr(&l.value, depth + 1, true, out);
            out.push(';');
        }
        Item::TypeDecl(t) => {
            out.push_str(&format!("{}type {}", indent(depth), t.name));
            if !t.type_params.is_empty() {
                out.push('<');
                for (i, p) in t.type_params.iter().enumerate() {
                    if i > 0 { out.push_str(", "); }
                    out.push_str(&p.name);
                }
                out.push('>');
            }
            out.push_str(" = ");
            for (i, v) in t.variants.iter().enumerate() {
                if i > 0 { out.push_str(" | "); }
                out.push_str(&v.name);
                if !v.fields.is_empty() {
                    out.push('(');
                    for (j, f) in v.fields.iter().enumerate() {
                        if j > 0 { out.push_str(", "); }
                        format_type(f, out);
                    }
                    out.push(')');
                }
            }
            out.push(';');
        }
        Item::StructDecl(s) => {
            out.push_str(&format!("{}struct {} {{\n", indent(depth), s.name));
            for field in &s.fields {
                out.push_str(&format!("{}    {}: ", indent(depth), field.name));
                format_type(&field.field_type, out);
                out.push_str(",\n");
            }
            out.push_str(&format!("{}}}", indent(depth)));
        }
        Item::TraitDecl(tr) => {
            out.push_str(&format!("{}trait {} {{\n", indent(depth), tr.name));
            for m in &tr.methods {
                format_item(&Item::FnDecl(m.clone()), depth + 1, out);
                out.push('\n');
            }
            out.push_str(&format!("{}}}", indent(depth)));
        }
        Item::ImplBlock(imp) => {
            if let Some(trait_name) = &imp.trait_name {
                out.push_str(&format!("{}impl {} for ", indent(depth), trait_name));
            } else {
                out.push_str(&format!("{}impl ", indent(depth)));
            }
            format_type(&imp.target_type, out);
            out.push_str(" {\n");
            for m in &imp.methods {
                format_item(&Item::FnDecl(m.clone()), depth + 1, out);
                out.push('\n');
            }
            out.push_str(&format!("{}}}", indent(depth)));
        }
        Item::GoalDecl(g) => {
            let vis = if g.is_public { "export " } else { "" };
            out.push_str(&format!("{}{}goal {}", indent(depth), vis, g.name));
            if !g.type_params.is_empty() {
                out.push('<');
                for (i, p) in g.type_params.iter().enumerate() {
                    if i > 0 { out.push_str(", "); }
                    out.push_str(&p.name);
                }
                out.push('>');
            }
            out.push('(');
            for (i, p) in g.params.iter().enumerate() {
                if i > 0 { out.push_str(", "); }
                out.push_str(&p.name);
                if let Some(ty) = &p.type_annotation {
                    out.push_str(": ");
                    format_type(ty, out);
                }
            }
            out.push(')');
            if let Some(ty) = &g.return_type {
                out.push_str(" -> ");
                format_type(ty, out);
            }
            if let Some(eff) = &g.effects {
                for e in &eff.effects { out.push_str(&format!(" !{}", e)); }
            }
            if !g.spec.is_empty() || !g.constraints.is_empty() || !g.examples.is_empty() {
                out.push_str(" {\n");
                if !g.spec.is_empty() {
                    out.push_str(&format!("{}    spec: \"{}\";\n", indent(depth), g.spec.replace('\\', "\\\\").replace('"', "\\\"")));
                }
                if !g.constraints.is_empty() {
                    let items: Vec<String> = g.constraints.iter().map(|c| format!("\"{}\"", c.replace('\\', "\\\\").replace('"', "\\\""))).collect();
                    out.push_str(&format!("{}    constraints: [{}];\n", indent(depth), items.join(", ")));
                }
                if !g.examples.is_empty() {
                    out.push_str(&format!("{}    examples: [\n", indent(depth)));
                    for ex in &g.examples {
                        out.push_str(&format!("{}        in(", indent(depth)));
                        for (i, e) in ex.inputs.iter().enumerate() {
                            if i > 0 { out.push_str(", "); }
                            format_expr(e, depth + 1, true, out);
                        }
                        out.push_str(") -> out ");
                        format_expr(&ex.output, depth + 1, true, out);
                        out.push_str(",\n");
                    }
                    out.push_str(&format!("{}    ];\n", indent(depth)));
                }
            } else {
                out.push(' ');
                format_block(&g.body, depth, false, out);
                return;
            }
            out.push_str(&format!("{}}}", indent(depth)));
        }
        Item::ImportDecl(imp) => {
            out.push_str(&format!("{}import {}", indent(depth), imp.path.join("::")));
            if let Some(alias) = &imp.alias {
                out.push_str(&format!(" as {}", alias));
            }
            if !imp.items.is_empty() {
                out.push_str(&format!(" {{ {} }}", imp.items.join(", ")));
            }
            out.push(';');
        }
        Item::SchemaDecl(s) => {
            out.push_str(&format!("{}schema {} from {} for ", indent(depth), s.name, s.source_type));
            format_type(&s.target_type, out);
            out.push_str(" {\n");
            for (field, path) in &s.fields {
                out.push_str(&format!("{}    {}: \"{}\",\n", indent(depth), field, path));
            }
            out.push_str(&format!("{}}}", indent(depth)));
        }
    }
}

fn format_type(ty: &Type, out: &mut String) {
    match ty {
        Type::Ident(n) => out.push_str(n),
        Type::Unit => out.push_str("Unit"),
        Type::Int => out.push_str("Int"),
        Type::Bool => out.push_str("Bool"),
        Type::Float => out.push_str("Float"),
        Type::Str => out.push_str("Str"),
        Type::Hole => out.push('_'),
        Type::Linear(t) => { out.push_str("lin "); format_type(t, out); }
        Type::Affine(t) => { out.push_str("aff "); format_type(t, out); }
        Type::Array(t, n) => { out.push('['); format_type(t, out); out.push_str(&format!("; {}", n)); out.push(']'); }
        Type::Generic(name, args) => {
            out.push_str(name);
            out.push('<');
            for (i, a) in args.iter().enumerate() {
                if i > 0 { out.push_str(", "); }
                format_type(a, out);
            }
            out.push('>');
        }
        Type::Tuple(types) => {
            out.push('(');
            for (i, t) in types.iter().enumerate() {
                if i > 0 { out.push_str(", "); }
                format_type(t, out);
            }
            out.push(')');
        }
        Type::Function(args, ret) => {
            out.push_str("fn(");
            for (i, a) in args.iter().enumerate() {
                if i > 0 { out.push_str(", "); }
                format_type(a, out);
            }
            out.push_str(") -> ");
            format_type(ret, out);
        }
    }
}

fn format_block(block: &Block, depth: usize, inline: bool, out: &mut String) {
    if block.statements.is_empty() {
        out.push_str("{}");
        return;
    }
    if inline && block.statements.len() == 1 {
        if let Stmt::Expr(e) = &block.statements[0] {
            format_expr(e, depth, true, out);
            return;
        }
    }
    out.push_str("{\n");
    for (i, stmt) in block.statements.iter().enumerate() {
        let mut text = String::new();
        format_stmt(stmt, depth + 1, &mut text);
        // A following statement could otherwise continue this expression (for example
        // `f()` followed by `[1]` or `-1`). Semicolons keep the statements separate.
        if i + 1 < block.statements.len() && matches!(stmt, Stmt::Expr(_)) {
            text.push(';');
        }
        out.push_str(&text);
        out.push('\n');
    }
    out.push_str(&format!("{}}}", indent(depth)));
}

fn format_stmt(stmt: &Stmt, depth: usize, out: &mut String) {
    match stmt {
        Stmt::Let(l) => {
            let kw = if l.mutable { "var" } else { "let" };
            out.push_str(&format!("{}{} {}", indent(depth), kw, l.name));
            if let Some(ty) = &l.type_annotation {
                out.push_str(": ");
                format_type(ty, out);
            }
            out.push_str(" = ");
            format_expr(&l.value, depth + 1, true, out);
            out.push(';');
        }
        Stmt::Return(r) => {
            out.push_str(&format!("{}return", indent(depth)));
            if let Some(v) = &r.value {
                out.push(' ');
                format_expr(v, depth + 1, true, out);
            }
            out.push(';');
        }
        Stmt::Expr(e) => {
            out.push_str(&indent(depth));
            format_expr(e, depth, true, out);
        }
        Stmt::Using(u) => {
            out.push_str(&format!("{}using {} = ", indent(depth), u.name));
            format_expr(&u.init, depth + 1, true, out);
            out.push(' ');
            format_block(&u.body, depth, false, out);
        }
        Stmt::Continue => {
            out.push_str(&format!("{}continue;", indent(depth)));
        }
        Stmt::Break => {
            out.push_str(&format!("{}break;", indent(depth)));
        }
    }
}

/// Format a float with a decimal point, since `2` would read back as an Int.
fn format_float(n: f64) -> String {
    let text = n.to_string();
    if text.contains('.') { text } else { format!("{}.0", text) }
}

fn binary_precedence(op: &BinaryOp) -> u8 {
    match op {
        BinaryOp::Assign
        | BinaryOp::AddAssign
        | BinaryOp::SubAssign
        | BinaryOp::MulAssign
        | BinaryOp::DivAssign
        | BinaryOp::RemAssign => 1,
        BinaryOp::Or => 2,
        BinaryOp::And => 3,
        BinaryOp::Eq | BinaryOp::Ne => 4,
        BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge => 5,
        BinaryOp::Add | BinaryOp::Sub => 6,
        BinaryOp::Mul | BinaryOp::Div | BinaryOp::Rem => 7,
    }
}

fn expr_precedence(expr: &Expr) -> u8 {
    match expr {
        Expr::Binary { op, .. } => binary_precedence(op),
        Expr::Unary { .. } | Expr::Try(..) => 8,
        Expr::Call { .. } | Expr::Index { .. } | Expr::FieldAccess { .. } => 9,
        _ => 10,
    }
}

/// Format an expression, adding parentheses when its precedence is lower than `min_precedence`.
fn format_expr_at(expr: &Expr, depth: usize, min_precedence: u8, out: &mut String) {
    let parens = expr_precedence(expr) < min_precedence;
    if parens { out.push('('); }
    format_expr_prec(expr, depth, out);
    if parens { out.push(')'); }
}

fn format_expr(expr: &Expr, depth: usize, _inline: bool, out: &mut String) {
    format_expr_prec(expr, depth, out);
}

fn format_expr_prec(expr: &Expr, depth: usize, out: &mut String) {
    match expr {
        Expr::Literal(l, _) => match l {
            Literal::Int(n) => out.push_str(&n.to_string()),
            Literal::Float(n) => out.push_str(&format_float(*n)),
            Literal::String(s) => out.push_str(&format!("\"{}\"", s)),
            Literal::Bool(b) => out.push_str(&b.to_string()),
            Literal::Unit => out.push_str("()"),
        },
        Expr::Ident(n, _) => out.push_str(n),
        Expr::Call { function, args, .. } => {
            out.push_str(&format!("{}(", function));
            for (i, a) in args.iter().enumerate() {
                if i > 0 { out.push_str(", "); }
                format_expr_at(a, depth, 0, out);
            }
            out.push(')');
        }
        Expr::Binary { left, op, right, .. } => {
            let precedence = binary_precedence(op);
            let right_assoc = matches!(
                op,
                BinaryOp::Assign
                    | BinaryOp::AddAssign
                    | BinaryOp::SubAssign
                    | BinaryOp::MulAssign
                    | BinaryOp::DivAssign
                    | BinaryOp::RemAssign
            );
            let left_min = if right_assoc { precedence + 1 } else { precedence };
            let right_min = if right_assoc { precedence } else { precedence + 1 };
            format_expr_at(left, depth, left_min, out);
            out.push(' ');
            out.push_str(match op {
                BinaryOp::Add => "+",
                BinaryOp::Sub => "-",
                BinaryOp::Mul => "*",
                BinaryOp::Div => "/",
                BinaryOp::Rem => "%",
                BinaryOp::Eq => "==",
                BinaryOp::Ne => "!=",
                BinaryOp::Lt => "<",
                BinaryOp::Le => "<=",
                BinaryOp::Gt => ">",
                BinaryOp::Ge => ">=",
                BinaryOp::And => "&&",
                BinaryOp::Or => "||",
                BinaryOp::Assign => "=",
                BinaryOp::AddAssign => "+=",
                BinaryOp::SubAssign => "-=",
                BinaryOp::MulAssign => "*=",
                BinaryOp::DivAssign => "/=",
                BinaryOp::RemAssign => "%=",
            });
            out.push(' ');
            format_expr_at(right, depth, right_min, out);
        }
        Expr::Unary { op: UnaryOp::Neg, operand, .. } => {
            out.push('-');
            if matches!(operand.as_ref(), Expr::Unary { .. }) {
                out.push('(');
                format_expr_prec(operand, depth, out);
                out.push(')');
            } else {
                format_expr_at(operand, depth, 8, out);
            }
        }
        Expr::Block(b, _) => format_block(b, depth, false, out),
        Expr::If { condition, then_branch, else_branch, .. } => {
            out.push_str("if ");
            format_condition(condition, depth, out);
            out.push(' ');
            format_block(then_branch, depth, false, out);
            if let Some(else_expr) = else_branch {
                out.push_str(" else ");
                match else_expr.as_ref() {
                    Expr::If { .. } => format_expr_prec(else_expr, depth, out),
                    Expr::Block(b, _) => format_block(b, depth, false, out),
                    _ => format_expr_at(else_expr, depth, 0, out),
                }
            }
        }
        Expr::Match { expr, arms, .. } => {
            out.push_str("match ");
            let parens = !matches!(
                expr.as_ref(),
                Expr::Literal(..)
                    | Expr::Ident(..)
                    | Expr::Array { .. }
                    | Expr::Block(..)
                    | Expr::If { .. }
                    | Expr::Match { .. }
                    | Expr::For { .. }
                    | Expr::While { .. }
            ) && !matches!(expr.as_ref(), Expr::Call { function, .. } if function == "spawn");
            if parens { out.push('('); }
            format_expr_prec(expr, depth, out);
            if parens { out.push(')'); }
            out.push_str(" {\n");
            for arm in arms {
                out.push_str(&indent(depth + 1));
                format_pattern(&arm.pattern, out);
                if let Some(ref guard) = arm.guard {
                    out.push_str(" if ");
                    format_expr_at(guard, depth + 1, 0, out);
                }
                out.push_str(" => ");
                format_expr_at(&arm.body, depth + 1, 0, out);
                out.push_str(",\n");
            }
            out.push_str(&format!("{}}}", indent(depth)));
        }
        Expr::For { item, collection, body, .. } => {
            out.push_str(&format!("for {} in ", item));
            format_condition(collection, depth, out);
            out.push(' ');
            format_block(body, depth, false, out);
        }
        Expr::While { condition, body, .. } => {
            out.push_str("while ");
            format_condition(condition, depth, out);
            out.push(' ');
            format_block(body, depth, false, out);
        }
        Expr::Array { elements, .. } => {
            out.push('[');
            for (i, element) in elements.iter().enumerate() {
                if i > 0 { out.push_str(", "); }
                format_expr_at(element, depth, 0, out);
            }
            out.push(']');
        }
        Expr::Index { base, index, .. } => {
            let parens = !matches!(
                base.as_ref(),
                Expr::Literal(..)
                    | Expr::Ident(..)
                    | Expr::Call { .. }
                    | Expr::Index { .. }
                    | Expr::FieldAccess { .. }
                    | Expr::Array { .. }
                    | Expr::Struct { .. }
            );
            if parens { out.push('('); }
            format_expr_prec(base, depth, out);
            if parens { out.push(')'); }
            out.push('[');
            format_expr_at(index, depth, 0, out);
            out.push(']');
        }
        Expr::Try(inner, _) => {
            out.push_str("try ");
            format_expr_at(inner, depth, 8, out);
        }
        Expr::Struct { name, fields, .. } => {
            out.push_str(name);
            out.push_str(" { ");
            for (i, (n, e)) in fields.iter().enumerate() {
                if i > 0 { out.push_str(", "); }
                out.push_str(&format!("{}: ", n));
                format_expr_at(e, depth, 0, out);
            }
            out.push_str(" }");
        }
        Expr::FieldAccess { base, field, .. } => {
            let parens = !matches!(
                base.as_ref(),
                Expr::Literal(..)
                    | Expr::Ident(..)
                    | Expr::Call { .. }
                    | Expr::Index { .. }
                    | Expr::FieldAccess { .. }
                    | Expr::Array { .. }
                    | Expr::Struct { .. }
            );
            if parens { out.push('('); }
            format_expr_prec(base, depth, out);
            if parens { out.push(')'); }
            out.push('.');
            out.push_str(field);
        }
    }
}

/// Whether an expression ending in an uppercase identifier would absorb a following `{`
/// as a struct literal (so it needs parentheses before a block).
fn ends_with_uppercase_ident(expr: &Expr) -> bool {
    match expr {
        Expr::Ident(name, _) => name.chars().next().is_some_and(|c| c.is_uppercase()),
        Expr::Unary { operand, .. } => ends_with_uppercase_ident(operand),
        Expr::Try(inner, _) => ends_with_uppercase_ident(inner),
        Expr::Binary { right, .. } => ends_with_uppercase_ident(right),
        _ => false,
    }
}

fn format_condition(expr: &Expr, depth: usize, out: &mut String) {
    let parens = ends_with_uppercase_ident(expr);
    if parens { out.push('('); }
    format_expr_prec(expr, depth, out);
    if parens { out.push(')'); }
}

fn format_pattern(pat: &Pattern, out: &mut String) {
    match pat {
        Pattern::Literal(l) => match l {
            Literal::Int(n) => out.push_str(&n.to_string()),
            Literal::Float(n) => out.push_str(&format_float(*n)),
            Literal::String(s) => out.push_str(&format!("\"{}\"", s)),
            Literal::Bool(b) => out.push_str(&b.to_string()),
            Literal::Unit => out.push_str("()"),
        },
        Pattern::Ident(n) => out.push_str(n),
        Pattern::Wildcard => out.push('_'),
        Pattern::EnumVariant { name, fields } => {
            out.push_str(name);
            out.push('(');
            for (i, f) in fields.iter().enumerate() {
                if i > 0 { out.push_str(", "); }
                format_pattern(f, out);
            }
            out.push(')');
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use once_lex::Lexer;

    fn parse(source: &str) -> Program {
        OnceParser::parse(Lexer::new(source).collect()).unwrap()
    }

    fn format(source: &str) -> String {
        format_program(&parse(source))
    }

    #[track_caller]
    fn assert_roundtrip(source: &str) -> String {
        let formatted = format(source);
        assert_eq!(format(&formatted), formatted, "formatting changed again:\n{formatted}");
        formatted
    }

    #[test]
    fn formatting_keeps_precedence_with_parentheses() {
        let formatted = assert_roundtrip(
            "fn f(a: Int, b: Int, c: Int) -> Int { return (1 + 2) * 3 + 1 - (2 - 3) + (a || b) && c || a - (b + c) - (a - b) }",
        );
        for expected in [
            "(1 + 2) * 3",
            "1 - (2 - 3)",
            "(a || b) && c",
            "a - (b + c)",
            "a - b",
        ] {
            assert!(formatted.contains(expected), "missing `{expected}` in\n{formatted}");
        }
    }

    #[test]
    fn formatting_keeps_unary_and_postfix_grouping() {
        let formatted = assert_roundtrip(
            "fn f(a: Int, b: Int) -> Int { let x = -(a + b) let y = -(-a) return (a + b)[0] + (-a)[1] + (f(a)) }",
        );
        for expected in ["-(a + b)", "-(-a)", "(a + b)[0]", "(-a)[1]"] {
            assert!(formatted.contains(expected), "missing `{expected}` in\n{formatted}");
        }
    }

    #[test]
    fn formatting_keeps_conditions_and_match_scrutinees_parseable() {
        let formatted = assert_roundtrip(
            "fn f(Foo: Int, a: Int, b: Int) -> Int { if (Foo) { 1 } else { 2 } while (Foo) { break } for x in (Foo) { } match (a + b) { 0 => 1, _ => 2 } }",
        );
        for expected in ["if (Foo)", "while (Foo)", "for x in (Foo)", "match (a + b)"] {
            assert!(formatted.contains(expected), "missing `{expected}` in\n{formatted}");
        }
    }

    #[test]
    fn formatting_keeps_visibility_and_statement_boundaries() {
        let formatted = assert_roundtrip(
            "export fn first(x: Int) -> Int { if x > 0 { return x } return 0 } fn second() -> Int { first(1); (2 + 3) }",
        );
        assert!(formatted.contains("export fn first"), "{formatted}");
        assert!(formatted.contains("first(1);\n    (2 + 3)") || formatted.contains("first(1);\n    2 + 3"), "{formatted}");
        assert_eq!(format(&format(&formatted)), formatted);
    }
}