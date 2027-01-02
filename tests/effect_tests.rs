//! Effect system tests for the Once language
//!
//! Verifies row-polymorphic effect tracking.

use once_hir::*;
use once_ty::effects::{EffectChecker, EffectRow, EffectLabel};

/// Test that pure literals produce no effects
#[test]
fn test_pure_literal_effects() {
    let program = HirProgram {
        items: vec![
            HirItem::FnDecl(HirFnDecl {
                name: "main".to_string(),
                type_params: vec![],
                params: vec![],
                return_type: Some(HirType::Unit),
                effects: None,
                body: HirBlock {
                    statements: vec![
                        HirStmt::Return(HirReturnStmt { value: None, span: None }),
                    ],
                    span: None,
                },
                is_public: false,
                span: None,
            }),
        ],
        imports: vec![],
    };

    let mut checker = EffectChecker::new();
    let result = checker.check(&program);
    assert!(result.is_ok(), "Pure function should have no effect errors");
}

/// Test effect row union
#[test]
fn test_effect_row_union() {
    use once_ty::Type;

    let checker = EffectChecker::new();

    let io = EffectRow::Single {
        label: EffectLabel::Io,
        ty: Type::Unit,
    };
    let spawn = EffectRow::Single {
        label: EffectLabel::Spawn,
        ty: Type::Unit,
    };

    let union = checker.union_effect_rows(io.clone(), spawn.clone());
    assert!(matches!(union, EffectRow::Union(_, _)));

    // Union with empty should return the other
    let union_empty = checker.union_effect_rows(EffectRow::Empty, io.clone());
    assert_eq!(union_empty, io);
}

/// Test effect contains check
#[test]
fn test_effect_contains() {
    use once_ty::Type;

    let checker = EffectChecker::new();

    let row = EffectRow::Single {
        label: EffectLabel::Io,
        ty: Type::Unit,
    };

    assert!(checker.contains_effect(&row, &EffectLabel::Io));
    assert!(!checker.contains_effect(&row, &EffectLabel::Spawn));
}

/// Test empty effect row
#[test]
fn test_empty_effect_row() {
    let checker = EffectChecker::new();
    let row = EffectRow::Empty;

    assert!(!checker.contains_effect(&row, &EffectLabel::Io));
    assert!(!checker.contains_effect(&row, &EffectLabel::Spawn));
}

fn check_source(source: &str) -> (Result<(), Vec<once_ty::effects::EffectError>>, EffectChecker) {
    let ast = once_parse::OnceParser::parse(once_lex::Lexer::new(source).collect()).expect("parse");
    let hir = once_hir::HirBuilder::new().build(ast).expect("hir");
    let mut checker = EffectChecker::new();
    let result = checker.check(&hir);
    (result, checker)
}

#[test]
fn print_counts_as_io_and_private_functions_infer_effects() {
    let (result, checker) = check_source("fn main() -> Unit { print(\"hello\") }");
    assert!(result.is_ok(), "{result:?}");
    assert!(checker.has_effect("main", &EffectLabel::Io));
}

#[test]
fn callers_inherit_effects_transitively() {
    let (result, checker) = check_source(
        "fn leaf() -> Unit { print(\"hello\") }
         fn middle() -> Unit { leaf() }
         fn main() -> Unit { middle() }",
    );
    assert!(result.is_ok(), "{result:?}");
    for name in ["leaf", "middle", "main"] {
        assert!(checker.has_effect(name, &EffectLabel::Io), "{name}: {:?}", checker.function_effects);
    }
}

#[test]
fn exported_functions_must_declare_effects() {
    let (result, _) = check_source("export fn hello() -> Unit { print(\"hello\") }");
    assert!(result.is_err());
    assert!(result.unwrap_err().iter().any(|error| matches!(
        error,
        once_ty::effects::EffectError::UnhandledEffect { .. }
    )));
}

#[test]
fn declared_effects_must_cover_transitive_calls() {
    let (result, _) = check_source(
        "fn helper() -> Unit { print(\"hello\") }
         fn caller() -> Unit !spawn { helper() }",
    );
    assert!(result.is_err());
    assert!(result.unwrap_err().iter().any(|error| matches!(
        error,
        once_ty::effects::EffectError::UnhandledEffect { .. }
    )));
}

#[test]
fn declared_effects_cover_transitive_calls() {
    let (result, checker) = check_source(
        "export fn run() -> Unit !io { helper() }
         fn helper() -> Unit { print(\"hello\") }",
    );
    assert!(result.is_ok(), "{result:?}");
    assert!(checker.has_effect("run", &EffectLabel::Io));
    assert!(checker.has_effect("helper", &EffectLabel::Io));
}

#[test]
fn let_bindings_carry_effects_and_recursion_converges() {
    let (result, checker) = check_source(
        "fn countdown(n: Int) -> Unit {
             if n > 0 { print(\"tick\") countdown(n - 1) }
         }
         fn main() -> Unit { let x = countdown(2) }",
    );
    assert!(result.is_ok(), "{result:?}");
    assert!(checker.has_effect("countdown", &EffectLabel::Io));
    assert!(checker.has_effect("main", &EffectLabel::Io));
}
