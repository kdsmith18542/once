//! Compiles small Once programs to object files, links them with the system C
//! compiler, runs them and checks what they print and return.

#![cfg(target_os = "linux")]

use once_codegen::RealCraneliftCodegen;
use once_hir::HirBuilder;
use once_lex::Lexer;
use once_linear::LinearityChecker;
use once_mir::MirGenerator;
use once_parse::OnceParser;
use once_rinf::RegionChecker;
use once_ty::effects::EffectChecker;
use once_ty::TypeChecker;
use std::os::unix::process::ExitStatusExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// `print`, and the array length function from once-runtime.
const SUPPORT_C: &str = r#"
#include <stdio.h>
long print(const char *s) { puts(s); fflush(stdout); return 0; }
long once_runtime_load_length(long array) { return ((long *)array)[1]; }
"#;

/// Arrays have no literal syntax, so array tests call Once functions from C.
/// The layout is a two-word header (the second word is the length), then the elements.
const ARRAY_MAIN_C: &str = r#"
#include <stdio.h>
#include <stdlib.h>
extern long run(long array, long index);
static long array[] = { 0, 3, 10, 20, 30, 999 };
int main(int argc, char **argv) {
    (void)argc;
    printf("%ld\n", run((long)array, atol(argv[1])));
    return 0;
}
"#;

/// The trap emitted by a failed bounds check.
const SIGILL: i32 = 4;

struct Outcome {
    stdout: String,
    code: Option<i32>,
    signal: Option<i32>,
}

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let name = format!("once-run-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed));
        let path = std::env::temp_dir().join(name);
        std::fs::create_dir(&path).expect("create temporary directory");
        TempDir(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Run every compiler stage and return the object file.
fn compile(source: &str) -> Result<Vec<u8>, String> {
    let tokens: Vec<_> = Lexer::new(source).collect();
    let ast = OnceParser::parse(tokens).map_err(|e| format!("parse: {e}"))?;
    let hir = HirBuilder::new().build(ast).map_err(|e| format!("hir: {e:?}"))?;
    TypeChecker::new().check(&hir).map_err(|e| format!("type: {e:?}"))?;
    EffectChecker::new().check(&hir).map_err(|e| format!("effect: {e:?}"))?;
    LinearityChecker::new().check(&hir).map_err(|e| format!("linearity: {e:?}"))?;
    let regions = RegionChecker::new().check(&hir).map_err(|e| format!("region: {e:?}"))?;
    let mir = MirGenerator::new().generate(&hir, regions).map_err(|e| format!("mir: {e:?}"))?;
    RealCraneliftCodegen::new()
        .and_then(|mut codegen| codegen.generate(&mir))
        .map_err(|e| format!("codegen: {e}"))
}

fn link_and_run(source: &str, c_source: &str, args: &[&str]) -> Outcome {
    let object = compile(source).unwrap_or_else(|e| panic!("{e}\n{source}"));
    let dir = TempDir::new();
    let (object_path, c_path, exe_path) =
        (dir.0.join("program.o"), dir.0.join("support.c"), dir.0.join("program"));
    std::fs::write(&object_path, object).unwrap();
    std::fs::write(&c_path, c_source).unwrap();

    let link = Command::new("cc")
        .arg("-no-pie")
        .args([&c_path, &object_path])
        .arg("-o")
        .arg(&exe_path)
        .output()
        .expect("run cc");
    assert!(link.status.success(), "link failed: {}", String::from_utf8_lossy(&link.stderr));

    let mut child = Command::new(&exe_path)
        .args(args)
        .stdout(Stdio::piped())
        .spawn()
        .expect("start program");
    let deadline = Instant::now() + Duration::from_secs(20);
    while child.try_wait().unwrap().is_none() {
        if Instant::now() > deadline {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("program did not finish:\n{source}");
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let output = child.wait_with_output().unwrap();
    Outcome {
        stdout: String::from_utf8(output.stdout).unwrap(),
        code: output.status.code(),
        signal: output.status.signal(),
    }
}

fn run(source: &str) -> Outcome {
    link_and_run(source, SUPPORT_C, &[])
}

fn run_on_array(source: &str, index: &str) -> Outcome {
    link_and_run(source, &format!("{SUPPORT_C}{ARRAY_MAIN_C}"), &[index])
}

#[track_caller]
fn assert_exit(source: &str, expected: i32) {
    assert_eq!(run(source).code, Some(expected), "{source}");
}

#[track_caller]
fn assert_prints(source: &str, expected: &str) {
    assert_eq!(run(source).stdout, expected, "{source}");
}

#[track_caller]
fn assert_rejected(source: &str, stage: &str) {
    match compile(source) {
        Ok(_) => panic!("accepted:\n{source}"),
        Err(e) => assert!(e.starts_with(stage), "expected a {stage} error, got {e}\n{source}"),
    }
}

// Variables

#[test]
fn variables_keep_their_own_values() {
    assert_exit("fn main() -> Int { let x = 5 return x }", 5);
    assert_exit("fn main() -> Int { let a = 111 let ta = 122 return ta }", 122);
    assert_exit("fn main() -> Int { let a = 1 let b = 20 let c = 100 return c + b - a }", 119);
}

#[test]
fn shadowing_reads_the_latest_binding() {
    assert_exit("fn main() -> Int { let x = 5 let x = x + 2 return x * 3 }", 21);
}

#[test]
fn nested_blocks_do_not_overwrite_outer_variables() {
    assert_exit(
        "fn main() -> Int {
            let x = 7
            if true { let y = 90 let x = y + 1 print(\"inner\") }
            return x
        }",
        7,
    );
}

#[test]
fn variable_types_end_with_their_block() {
    assert_exit(
        "fn main() -> Int {
            let x = 7
            if true { let x = \"text\" print(x) }
            return x + 1
        }",
        8,
    );
    assert_rejected("fn main() -> Int { if true { let y = 1 } return y }", "type");
}

#[test]
fn parameters_are_read_in_order() {
    assert_exit(
        "fn sub(a: Int, b: Int) -> Int { let c = a - b return c }
         fn main() -> Int { return sub(50, 8) }",
        42,
    );
}

#[test]
fn match_binds_the_matched_value() {
    assert_exit(
        "fn pick(n: Int) -> Int { match n { 1 => 10, other => other + 1 } }
         fn main() -> Int { return pick(1) + pick(4) }",
        15,
    );
}

// Calls

#[test]
fn functions_call_each_other_in_any_order() {
    assert_exit(
        "fn main() -> Int { return twice(4) + 1 }
         fn twice(n: Int) -> Int { return add(n, n) }
         fn add(a: Int, b: Int) -> Int { return a + b }",
        9,
    );
}

#[test]
fn recursion_returns_the_right_value() {
    assert_exit(
        "fn fact(n: Int) -> Int { if n <= 1 { 1 } else { n * fact(n - 1) } }
         fn main() -> Int { return fact(5) }",
        120,
    );
    assert_exit(
        "fn fib(n: Int) -> Int {
            if n < 2 { return n } else { return fib(n - 1) + fib(n - 2) }
        }
        fn main() -> Int { return fib(10) }",
        55,
    );
}

#[test]
fn mutual_recursion() {
    assert_exit(
        "fn even(n: Int) -> Bool { if n == 0 { true } else { odd(n - 1) } }
         fn odd(n: Int) -> Bool { if n == 0 { false } else { even(n - 1) } }
         fn main() -> Int { if even(10) { 1 } else { 2 } }",
        1,
    );
}

#[test]
fn unit_functions_can_be_called() {
    assert_prints(
        "fn greet(name: Str) -> Unit { print(\"hello\") print(name) }
         fn twice() -> Unit { greet(\"a\") return greet(\"b\") }
         fn main() -> Int { twice() return 0 }",
        "hello\na\nhello\nb\n",
    );
}

#[test]
fn generic_functions_take_different_types() {
    assert_exit(
        "fn id<T>(x: T) -> T { return x }
         fn main() -> Int { if id(true) { id(6) } else { 0 } }",
        6,
    );
}

#[test]
fn functions_with_different_types_check_independently() {
    assert_exit(
        "fn number() -> Int { return 3 }
         fn flag() -> Bool { return true }
         fn a() -> Int { let n = number() return n + 1 }
         fn b() -> Bool { let f = flag() return f }
         fn main() -> Int { if b() { a() } else { 0 } }",
        4,
    );
}

#[test]
fn inferred_parameter_types_are_shared_with_callers() {
    let inc = "fn inc(n) -> Int { return n + 1 }";
    assert_exit(&format!("{inc} fn main() -> Int {{ return inc(4) }}"), 5);
    assert_rejected(&format!("{inc} fn main() -> Int {{ return inc(\"a\") }}"), "type");
}

#[test]
fn bad_calls_are_rejected() {
    assert_rejected("fn f(n: Int) -> Int { return n } fn main() -> Int { return f(true) }", "type");
    assert_rejected("fn f(n: Int) -> Int { return n } fn main() -> Int { return f(1, 2) }", "type");
    assert_rejected("fn f() -> Bool { return true } fn main() -> Int { return f() }", "type");
    assert_rejected("fn main() -> Int { return missing() }", "type");
}

// Comparisons

#[test]
fn comparisons_choose_the_branch() {
    for (condition, expected) in [
        ("1 < 2", 1), ("2 < 1", 0), ("2 <= 2", 1), ("3 <= 2", 0),
        ("2 > 1", 1), ("1 > 2", 0), ("2 >= 2", 1), ("1 >= 2", 0),
        ("4 == 4", 1), ("4 == 5", 0), ("4 != 5", 1), ("4 != 4", 0),
        ("0 - 1 < 0", 1), ("!(1 < 2)", 0), ("true == false", 0),
        ("1 < 2 && 3 < 2", 0), ("1 < 2 || 3 < 2", 1),
    ] {
        assert_exit(&format!("fn main() -> Int {{ if {condition} {{ 1 }} else {{ 0 }} }}"), expected);
    }
}

#[test]
fn conditional_values_come_from_the_branch_taken() {
    let source = |n: i32| {
        format!(
            "fn size(n: Int) -> Int {{
                let s = if n < 10 {{ 1 }} else if n < 100 {{ 2 }} else {{ 3 }}
                return s * 10
            }}
            fn main() -> Int {{ return size({n}) }}"
        )
    };
    assert_exit(&source(5), 10);
    assert_exit(&source(50), 20);
    assert_exit(&source(500), 30);
}

#[test]
fn comparisons_control_while() {
    assert_prints(
        "fn skip(n: Int) -> Unit { while n < 3 { print(\"loop\") return } print(\"after\") }
         fn main() -> Int { skip(1) skip(5) return 0 }",
        "loop\nafter\n",
    );
}

#[test]
fn while_evaluates_its_condition_once_per_check() {
    assert_prints(
        "fn check() -> Bool { print(\"check\") return false }
         fn main() -> Int { while check() { print(\"body\") } return 0 }",
        "check\n",
    );
}

#[test]
fn comparisons_are_not_integers() {
    assert_rejected("fn main() -> Int { return 1 == 1 }", "type");
    assert_rejected("fn main() -> Int { if 1 { 1 } else { 0 } }", "type");
    assert_rejected("fn main() -> Int { if 1 && 2 { 1 } else { 0 } }", "type");
    assert_rejected("fn main() -> Int { if 1 < true { 1 } else { 0 } }", "type");
}

// Arrays

const INDEX: &str = "fn run(xs: [Int; 3], i: Int) -> Int { return xs[i] }";

#[test]
fn array_elements_are_read_in_bounds() {
    for (index, expected) in [("0", "10\n"), ("1", "20\n"), ("2", "30\n")] {
        assert_eq!(run_on_array(INDEX, index).stdout, expected);
    }
}

#[test]
fn array_reads_out_of_bounds_trap() {
    for index in ["3", "1000000", "-1"] {
        let outcome = run_on_array(INDEX, index);
        assert_eq!(outcome.signal, Some(SIGILL), "index {index} printed {:?}", outcome.stdout);
        assert_eq!(outcome.stdout, "");
    }
}

#[test]
fn for_visits_each_element() {
    let outcome = run_on_array(
        "fn run(xs: [Int; 3], i: Int) -> Int {
            for x in xs { if x == 20 { print(\"twenty\") } else { print(\"other\") } }
            return i
        }",
        "0",
    );
    assert_eq!(outcome.stdout, "other\ntwenty\nother\n0\n");
}
