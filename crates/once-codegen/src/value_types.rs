//! Works out the type of every value in a MIR function.
//!
//! `Float` values live in different registers from all others, so the code
//! generator has to know which values are floats. Mixing the two is an error here
//! instead of wrong results at run time.

use once_hir::HirType;
use once_mir::{MirBinOp, MirFunction, MirLocation, MirOp, MirValue};
use std::collections::HashMap;

/// Types of the locations in a function. `HirType::Hole` marks an unknown type,
/// which is never `Float`.
pub(crate) type ValueTypes = HashMap<MirLocation, HirType>;

/// Parameters and return type of each function in the program, by name.
pub(crate) type Signatures<'a> = HashMap<&'a str, (&'a [(String, HirType)], &'a HirType)>;

/// Infer value types in statement order. MIR writes each location before the
/// statements that read it, so one pass is enough.
pub(crate) fn infer_value_types(
    function: &MirFunction,
    signatures: &Signatures,
) -> Result<ValueTypes, String> {
    let mut types = ValueTypes::new();
    for (i, (_, ty)) in function.params.iter().enumerate() {
        types.insert(MirLocation::Param(i), ty.clone());
    }

    for stmt in &function.body.statements {
        let (dest, ty) = match &stmt.op {
            MirOp::LoadLiteral { value, dest } => (dest, literal_type(value)),
            MirOp::Move { from, to } => (to, type_of(&types, from)),
            MirOp::BinOp {
                op,
                left,
                right,
                dest,
            } => {
                let (left, right) = (type_of(&types, left), type_of(&types, right));
                expect_same_kind(&function.name, &left, &right)?;
                if is_unknown(&left) && is_unknown(&right) {
                    // These do different things for text than for numbers
                    let symbol = match op {
                        MirBinOp::Add => Some("+"),
                        MirBinOp::Eq => Some("=="),
                        MirBinOp::Ne => Some("!="),
                        _ => None,
                    };
                    if let Some(symbol) = symbol {
                        return Err(format!(
                            "in `{}`, `{symbol}` needs a value that is known to be Int, Float, Bool or Str; \
                             a parameter needs a type annotation, and a type parameter can't be used here",
                            function.name
                        ));
                    }
                }
                let ty = match op {
                    MirBinOp::Eq
                    | MirBinOp::Ne
                    | MirBinOp::Lt
                    | MirBinOp::Le
                    | MirBinOp::Gt
                    | MirBinOp::Ge
                    | MirBinOp::And
                    | MirBinOp::Or => HirType::Bool,
                    MirBinOp::Add
                    | MirBinOp::Sub
                    | MirBinOp::Mul
                    | MirBinOp::Div
                    | MirBinOp::Rem
                    | MirBinOp::Move => {
                        if is_unknown(&left) {
                            right
                        } else {
                            left
                        }
                    }
                };
                (dest, ty)
            }
            MirOp::Neg { value, dest } => (dest, type_of(&types, value)),
            MirOp::Call {
                function: callee,
                args,
                result,
            } => {
                let args: Vec<_> = args.iter().map(|arg| type_of(&types, arg)).collect();
                (result, call_type(callee, &args, signatures)?)
            }
            MirOp::MakeArray { elements, dest } => {
                let element = elements.first().map_or(HirType::Hole, |first| type_of(&types, first));
                for other in elements {
                    expect_same_kind(&function.name, &element, &type_of(&types, other))?;
                }
                (dest, HirType::Array(Box::new(element), elements.len()))
            }
            MirOp::LoadLength { dest, .. } => (dest, HirType::Int),
            MirOp::Allocate { dest, .. } => (dest, HirType::Hole),
            MirOp::ChannelRecv { result, .. }
            | MirOp::SpawnTask { result, .. }
            | MirOp::AwaitTask { result, .. }
            | MirOp::CreateGroup { result }
            | MirOp::SpawnInGroup { result, .. }
            | MirOp::AwaitGroup { result, .. } => (result, HirType::Hole),
            MirOp::Return { value: Some(value) } => {
                if function.return_type != HirType::Unit {
                    expect_same_kind(
                        &function.name,
                        &function.return_type,
                        &type_of(&types, value),
                    )?;
                }
                continue;
            }
            MirOp::Return { value: None }
            | MirOp::Drop { .. }
            | MirOp::FreeRegion { .. }
            | MirOp::BoundsCheck { .. }
            | MirOp::ChannelSend { .. }
            | MirOp::Jump { .. }
            | MirOp::Branch { .. }
            | MirOp::Label { .. }
            | MirOp::TryBlock { .. } => continue,
        };
        if let Some(earlier) = types.get(dest) {
            expect_same_kind(&function.name, earlier, &ty)?;
        } else {
            types.insert(dest.clone(), ty);
        }
    }
    Ok(types)
}

fn literal_type(value: &MirValue) -> HirType {
    match value {
        MirValue::Int(_) => HirType::Int,
        MirValue::Float(_) => HirType::Float,
        MirValue::Bool(_) => HirType::Bool,
        MirValue::String(_) => HirType::Str,
        MirValue::Unit => HirType::Unit,
    }
}

fn type_of(types: &ValueTypes, location: &MirLocation) -> HirType {
    if let MirLocation::Index { base, .. } = location {
        return match type_of(types, base) {
            HirType::Array(element, _) => *element,
            _ => HirType::Hole,
        };
    }
    types.get(location).cloned().unwrap_or(HirType::Hole)
}

/// Whether the type isn't known. A parameter without an annotation has the type `Unit` in MIR.
fn is_unknown(ty: &HirType) -> bool {
    matches!(ty, HirType::Hole | HirType::Unit | HirType::Ident(_))
}

fn expect_same_kind(function: &str, left: &HirType, right: &HirType) -> Result<(), String> {
    if (*left == HirType::Float) == (*right == HirType::Float) {
        Ok(())
    } else {
        Err(format!(
            "in `{function}`, a Float value meets a value that is not known to be Float; \
             parameters that hold Float values need a type annotation"
        ))
    }
}

/// The type of a call's result, with type parameters replaced by what the arguments give them.
fn call_type(callee: &str, args: &[HirType], signatures: &Signatures) -> Result<HirType, String> {
    let Some((params, return_type)) = signatures.get(callee) else {
        return Ok(if callee == "show" { HirType::Str } else { HirType::Hole });
    };
    let mut type_args = HashMap::new();
    for ((name, param), arg) in params.iter().zip(args) {
        bind_type_args(param, arg, &mut type_args).map_err(|()| {
            format!(
                "passing a Float value to parameter `{name}` of `{callee}` is only supported \
             when the parameter is declared as Float"
            )
        })?;
    }
    Ok(substitute(return_type, &type_args))
}

/// Match an argument type against a parameter type. Fails where one is `Float` and
/// the other is not, because generic functions are compiled once, for integers and pointers.
fn bind_type_args(
    param: &HirType,
    arg: &HirType,
    type_args: &mut HashMap<String, HirType>,
) -> Result<(), ()> {
    match (param, arg) {
        // The element type of `[]` isn't known, and nothing reads an element
        (HirType::Array(..), HirType::Array(_, 0)) => Ok(()),
        (HirType::Array(param, _), HirType::Array(arg, _)) => bind_type_args(param, arg, type_args),
        (HirType::Generic(_, params), HirType::Generic(_, args))
        | (HirType::Tuple(params), HirType::Tuple(args)) => params
            .iter()
            .zip(args)
            .try_for_each(|(param, arg)| bind_type_args(param, arg, type_args)),
        _ if contains_float(param) != contains_float(arg) => Err(()),
        (HirType::Ident(name), _) => {
            type_args.entry(name.clone()).or_insert_with(|| arg.clone());
            Ok(())
        }
        _ => Ok(()),
    }
}

fn contains_float(ty: &HirType) -> bool {
    match ty {
        HirType::Float => true,
        HirType::Linear(inner) | HirType::Affine(inner) | HirType::Array(inner, _) => {
            contains_float(inner)
        }
        HirType::Generic(_, types) | HirType::Tuple(types) => types.iter().any(contains_float),
        HirType::Ident(_)
        | HirType::Unit
        | HirType::Int
        | HirType::Bool
        | HirType::Str
        | HirType::Hole
        | HirType::Function(..) => false,
    }
}

fn substitute(ty: &HirType, type_args: &HashMap<String, HirType>) -> HirType {
    match ty {
        HirType::Ident(name) => type_args.get(name).unwrap_or(ty).clone(),
        HirType::Array(element, size) => {
            HirType::Array(Box::new(substitute(element, type_args)), *size)
        }
        _ => ty.clone(),
    }
}
