//! Compiles small Once programs to object files, links them with the system C
//! compiler, runs them and checks what they print and return.

#![cfg(target_os = "linux")]

use once_codegen::RealCraneliftCodegen;
use once_hir::HirBuilder;
use once_lex::Lexer;
use once_linear::LinearityChecker;
use once_mir::{MirGenerator, MirLocation, MirOp};
use once_parse::{format::format_program, OnceParser};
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
#include <string.h>
long print(const char *s) { puts(s); fflush(stdout); return 0; }
long once_runtime_load_length(long array) { return ((long *)array)[1]; }
long once_same_array_int(long a, long b) {
    long *x = (long *)a, *y = (long *)b;
    if (x[1] != y[1]) return 0;
    for (long i = 0; i < x[1]; i++) if (x[2 + i] != y[2 + i]) return 0;
    return 1;
}
long once_same_array_float(long a, long b) {
    long *x = (long *)a, *y = (long *)b;
    if (x[1] != y[1]) return 0;
    for (long i = 0; i < x[1]; i++) {
        double dx, dy;
        memcpy(&dx, &x[2 + i], 8);
        memcpy(&dy, &y[2 + i], 8);
        if (dx != dy) return 0;
    }
    return 1;
}
long once_same_array_text(long a, long b) {
    long *x = (long *)a, *y = (long *)b;
    if (x[1] != y[1]) return 0;
    for (long i = 0; i < x[1]; i++) {
        if (strcmp((const char *)x[2 + i], (const char *)y[2 + i]) != 0) return 0;
    }
    return 1;
}
"#;

/// Calls a Once function from C with an array. The layout is a two-word header (the second word is the length), then the elements.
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

/// Signals raised by a trapped division, which depend on the processor.
const DIVISION_TRAPS: [i32; 3] = [4, 5, 8];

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

/// Run `run` and return what it gives. Exit codes hold only 0 to 255, so these
/// tests print the value from C.
#[track_caller]
fn assert_int(source: &str, expected: i64) {
    let main = "#include <stdio.h>\nextern long run(void);\nint main(void) { printf(\"%ld\", run()); return 0; }";
    let outcome = link_and_run(source, &format!("{SUPPORT_C}{main}"), &[]);
    assert_eq!(outcome.stdout, expected.to_string(), "{source}");
}

/// Like `assert_int`, for a `run` that takes two floats and returns one. Compares every bit.
#[track_caller]
fn assert_float(source: &str, args: (f64, f64), expected: f64) {
    let main = "#include <stdio.h>\n#include <stdlib.h>\n#include <string.h>\n\
        extern double run(double, double);\n\
        int main(int argc, char **argv) {\n\
            (void)argc; double r = run(strtod(argv[1], 0), strtod(argv[2], 0)); long bits;\n\
            memcpy(&bits, &r, 8); printf(\"%ld\", bits); return 0;\n\
        }";
    let args = [args.0.to_string(), args.1.to_string()];
    let outcome = link_and_run(source, &format!("{SUPPORT_C}{main}"), &[&args[0], &args[1]]);
    let result = f64::from_bits(outcome.stdout.parse::<i64>().unwrap() as u64);
    assert_eq!(result.to_bits(), expected.to_bits(), "got {result}, expected {expected}\n{source}");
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
fn array_elements_can_be_assigned() {
    assert_int(
        "fn run() -> Int { var xs = [1, 2, 3] xs[0] = 10 xs[2] = xs[0] + 5 return xs[0] + xs[1] + xs[2] }",
        27,
    );
    assert_int(
        "fn run() -> Int { var xs = [1.5, 2.5] xs[1] = 3.5 if xs[0] < xs[1] { 1 } else { 0 } }",
        1,
    );
    let outcome = run("fn main() -> Int { var xs = [1, 2] let i = 2 xs[i] = 9 return 0 }");
    assert_eq!(outcome.signal, Some(SIGILL), "out-of-bounds assignment should trap");
    assert_eq!(outcome.stdout, "");
}

#[test]
fn arrays_compare_structurally() {
    assert_int(
        "fn run() -> Int {
            let a = [1, 2, 3] let b = [1, 2, 3] let c = [1, 2, 4]
            if a == b && a != c && [1.5, 2.5] == [1.5, 2.5] { 1 } else { 0 }
        }",
        1,
    );
}

#[test]
fn assigning_array_elements_requires_a_mutable_array() {
    assert_rejected(
        "fn main() -> Int { let xs = [1, 2] xs[0] = 3 return 0 }",
        "type: [AssignToImmutable",
    );
    assert_rejected(
        "fn f(xs: [Int; 2]) -> Int { xs[0] = 3 return 0 } fn main() -> Int { return 0 }",
        "type: [AssignToImmutable",
    );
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

// Division and remainder

#[test]
fn division_truncates_toward_zero() {
    for (a, b) in [(17, 5), (-17, 5), (17, -5), (-17, -5), (-7, 2), (6, 3), (-6, 3), (0, -4), (1, 9)] {
        assert_int(&format!("fn run() -> Int {{ return {a} / {b} }}"), a / b);
    }
}

#[test]
fn remainder_has_the_sign_of_the_dividend() {
    for (a, b) in [(17, 5), (-17, 5), (17, -5), (-17, -5), (-7, 2), (6, 3), (-6, 3), (0, -4), (1, 9)] {
        assert_int(&format!("fn run() -> Int {{ return {a} % {b} }}"), a % b);
    }
}

#[test]
fn remainder_binds_like_multiplication() {
    assert_int("fn run() -> Int { return 1 + 17 % 5 * 3 }", 7);
    assert_int("fn run() -> Int { return 20 / 3 % 4 }", 2);
    assert_int("fn run() -> Int { let x = 7 return -x % 4 }", -3);
}

#[test]
fn division_works_at_the_ends_of_the_range() {
    let source = |expr: &str| {
        format!("fn run() -> Int {{ let min = -9223372036854775807 - 1 let one = -1 return {expr} }}")
    };
    assert_int(&source("min / 2"), i64::MIN / 2);
    assert_int(&source("min % 10"), i64::MIN % 10);
    assert_int(&source("min % one"), 0);
}

#[test]
fn impossible_divisions_trap() {
    for expr in ["5 / zero", "5 % zero", "min / one"] {
        let outcome = run(&format!(
            "fn main() -> Int {{
                let zero = 0 let one = -1 let min = -9223372036854775807 - 1
                let result = {expr}
                print(\"after\")
                return result
            }}"
        ));
        assert!(outcome.signal.is_some_and(|s| DIVISION_TRAPS.contains(&s)), "{expr}: {:?}", outcome.signal);
        assert_eq!(outcome.stdout, "");
    }
}

#[test]
fn formatting_keeps_operators_and_literals() {
    let parse = |source: &str| OnceParser::parse(Lexer::new(source).collect()).unwrap();
    let source = "fn main() -> Int { var x = 7 x %= 4 x += 1 let y = -2.0 * 1.5 return -(x + 1) % 3 }";
    let formatted = format_program(&parse(source));
    for expected in ["x %= 4", "x += 1", "-2.0 * 1.5", "-(x + 1) % 3"] {
        assert!(formatted.contains(expected), "{expected} is missing from\n{formatted}");
    }
}

#[test]
fn formatting_keeps_array_literals_apart_from_the_statement_before() {
    let parse = |source: &str| OnceParser::parse(Lexer::new(source).collect()).unwrap();
    let formatted = format_program(&parse("fn f() -> [Int; 2] { print(\"a\"); [1, -2,] } fn g() -> Int { f(); -1 }"));
    assert!(formatted.contains("print(\"a\");\n    [1, -2]\n"), "{formatted}");
    assert!(formatted.contains("f();\n    -1\n"), "{formatted}");
    assert_eq!(format_program(&parse(&formatted)), formatted);
}

// Assignment

#[test]
fn variables_declared_with_var_can_change() {
    assert_int("fn run() -> Int { var x = 1 x = x + 4; x = x * 3 return x }", 15);
    assert_int("fn run() -> Int { var x: Int = 1 let old = x x = 9 return old * 10 + x }", 19);
    assert_int("fn run() -> Int { var b = false b = 3 > 2 if b { 1 } else { 0 } }", 1);
    assert_prints("fn main() -> Int { var s = \"a\" print(s) s = \"b\" print(s) return 0 }", "a\nb\n");
}

#[test]
fn compound_assignment() {
    assert_int("fn run() -> Int { var x = 10 x += 5 x -= 3 x *= 1 + 2 x /= 5 x %= 4 return x }", 3);
    assert_int("fn run() -> Int { var x = -7 x /= 2 return x }", -3);
}

#[test]
fn inner_blocks_change_outer_variables() {
    assert_int(
        "fn run() -> Int {
            var x = 1
            if true { x = 2 if x == 2 { x += 10 } } else { x = 50 }
            { x = x * 2 }
            return x
        }",
        24,
    );
    // An inner declaration hides the outer variable until its block ends
    assert_int("fn run() -> Int { var x = 1 if true { var x = 5 x = 6 } return x }", 1);
}

#[test]
fn match_arms_can_assign() {
    assert_int(
        "fn run() -> Int { var x = 0 match 2 { 1 => x = 10, other => x = other * 7 } return x }",
        14,
    );
}

#[test]
fn only_var_can_be_assigned() {
    for source in [
        "fn main() -> Int { let x = 1 x = 2 return x }",
        "fn main() -> Int { let x = 1 x += 2 return x }",
        "fn main() -> Int { const x = 1 x = 2 return x }",
        "fn main() -> Int { var x = 1 if true { let x = 2 x = 3 } return x }",
        "fn f(n: Int) -> Int { n = 2 return n } fn main() -> Int { return f(1) }",
        "fn main() -> Int { match 1 { n => n = 2 } return 0 }",
        "fn f(xs: [Int; 3]) -> Unit { for x in xs { x = 1 } } fn main() -> Int { return 0 }",
    ] {
        assert_rejected(source, "type: [AssignToImmutable");
    }
    assert_rejected("fn main() -> Int { y = 2 return 0 }", "type: [UndefinedVariable");
    assert_rejected("fn main() -> Int { 1 = 2 return 0 }", "parse");
}

#[test]
fn assignment_keeps_the_variable_type() {
    assert_rejected("fn main() -> Int { var x = 1 x = \"text\" return 0 }", "type");
    assert_rejected("fn main() -> Int { var x = 1 x = 2.5 return 0 }", "type");
    assert_rejected("fn main() -> Int { var x = 1 if x = 2 { 1 } else { 0 } }", "type");
}

#[test]
fn resources_cannot_be_overwritten() {
    assert_rejected(
        "fn f(a: lin Int, b: lin Int) -> Int { var x: lin Int = a x = b consume(x) return 0 }
         fn consume(x: lin Int) -> Unit { let y = x }
         fn main() -> Int { return 0 }",
        "type: [LinearValueReused(\"Resource not properly consumed: assigning to 'x'",
    );
}

// Loops

#[test]
fn while_counts() {
    assert_int("fn run() -> Int { var i = 0 var sum = 0 while i < 10 { i += 1 sum += i } return sum }", 55);
    assert_int(
        "fn gcd(a: Int, b: Int) -> Int {
            var x = a var y = b
            while y != 0 { let rest = x % y x = y y = rest }
            return x
        }
        fn run() -> Int { return gcd(1071, 462) }",
        21,
    );
}

#[test]
fn break_leaves_the_loop() {
    assert_int("fn run() -> Int { while true { break } return 7 }", 7);
    assert_int("fn run() -> Int { var i = 0 while true { if i == 5 { break } i += 1 } return i }", 5);
    assert_prints(
        "fn main() -> Int { while true { print(\"in\") break print(\"never\") } print(\"out\") return 0 }",
        "in\nout\n",
    );
}

#[test]
fn continue_checks_the_condition_again() {
    assert_int(
        "fn run() -> Int {
            var i = 0 var sum = 0
            while i < 10 { i += 1 if i % 2 == 0 { continue } sum += i }
            return sum
        }",
        25,
    );
}

#[test]
fn break_and_continue_apply_to_the_innermost_loop() {
    assert_int(
        "fn run() -> Int {
            var i = 0 var total = 0
            while true {
                i += 1
                if i > 4 { break }
                if i == 2 { continue }
                var j = 0
                while true {
                    j += 1
                    if j == 2 { continue }
                    if j > i { break }
                    total += i * 10 + j
                }
                total += 1000
            }
            return total
        }",
        // i = 1: 11; i = 3: 31 + 33; i = 4: 41 + 43 + 44; and 1000 for each
        3203,
    );
}

#[test]
fn leaving_a_using_block_drops_its_value() {
    for keyword in ["break", "continue", "return 0"] {
        let source = format!(
            "fn main() -> Int {{ while true {{ using a = 1 {{ using b = 2 {{ {keyword} }} }} }} return 0 }}"
        );
        let hir = HirBuilder::new().build(OnceParser::parse(Lexer::new(&source).collect()).unwrap()).unwrap();
        let regions = RegionChecker::new().check(&hir).unwrap();
        let mir = MirGenerator::new().generate(&hir, regions).unwrap();
        let ops: Vec<_> = mir.functions[0].body.statements.iter().map(|s| &s.op).collect();
        let first_drop = ops.iter().position(|op| matches!(op, MirOp::Drop { .. })).unwrap();
        assert!(
            matches!(
                ops[first_drop..first_drop + 3],
                [
                    MirOp::Drop { location: MirLocation::Local(1) },
                    MirOp::Drop { location: MirLocation::Local(0) },
                    MirOp::Jump { .. } | MirOp::Return { .. }
                ]
            ),
            "{:?}", &ops[first_drop..]
        );
    }
}

#[test]
fn for_loops_break_and_continue() {
    let sum = |body: &str| {
        let source = format!(
            "fn run(xs: [Int; 3], i: Int) -> Int {{ var sum = i for x in xs {{ {body} }} return sum }}"
        );
        run_on_array(&source, "0").stdout
    };
    assert_eq!(sum("sum += x"), "60\n");
    assert_eq!(sum("if x == 20 { continue } sum += x"), "40\n");
    assert_eq!(sum("if x == 20 { break } sum += x"), "10\n");
}

#[test]
fn break_and_continue_need_a_loop() {
    assert_rejected("fn main() -> Int { break return 0 }", "type: [OutsideLoop");
    assert_rejected("fn main() -> Int { if true { continue } return 0 }", "type: [OutsideLoop");
    assert_rejected("fn main() -> Int { while true { break } break return 0 }", "type: [OutsideLoop");
}

// Floats

#[test]
fn float_arithmetic() {
    let source = |expr: &str| format!("fn run(a: Float, b: Float) -> Float {{ return {expr} }}");
    let (a, b) = (7.25, -2.5);
    assert_float(&source("a + b"), (a, b), a + b);
    assert_float(&source("a - b"), (a, b), a - b);
    assert_float(&source("a * b"), (a, b), a * b);
    assert_float(&source("a / b"), (a, b), a / b);
    assert_float(&source("-a"), (a, b), -a);
    assert_float(&source("-a"), (0.0, b), -0.0);
    assert_float(&source("(a + 0.1) * -1.5 - b / 4.0"), (a, b), (a + 0.1) * -1.5 - b / 4.0);
    assert_float(&source("a / b"), (1.0, 0.0), f64::INFINITY);
}

#[test]
fn float_comparisons() {
    for (condition, expected) in [
        ("1.5 < 2.5", 1), ("2.5 < 1.5", 0), ("-1.5 < 0.5", 1), ("-2.5 < -1.5", 1),
        ("2.5 <= 2.5", 1), ("2.5 > 2.25", 1), ("-3.5 > -2.5", 0), ("2.5 >= 2.75", 0),
        ("0.5 == 0.5", 1), ("0.1 + 0.2 == 0.3", 0), ("0.5 != 0.25", 1), ("-0.0 == 0.0", 1),
    ] {
        assert_exit(&format!("fn main() -> Int {{ if {condition} {{ 1 }} else {{ 0 }} }}"), expected);
    }
}

#[test]
fn not_a_number_equals_nothing() {
    for (condition, expected) in [("n == n", 0), ("n != n", 1), ("n < 1.0", 0), ("n >= 1.0", 0)] {
        assert_exit(
            &format!("fn main() -> Int {{ let n = 0.0 / 0.0 if {condition} {{ 1 }} else {{ 0 }} }}"),
            expected,
        );
    }
}

#[test]
fn floats_pass_through_calls_branches_and_loops() {
    assert_float(
        "fn pick(first: Bool, a: Float, n: Int, b: Float) -> Float { if first { a } else if n > 2 { b } else { 0.5 } }
         fn run(a: Float, b: Float) -> Float { return pick(true, a, 1, b) * 100.0 + pick(false, a, 3, b) }",
        (1.5, 2.25),
        152.25,
    );
    assert_float(
        "fn run(a: Float, b: Float) -> Float {
            var x = a var i = 0
            while true { if i == 10 { break } i += 1 if i == 3 { continue } x *= b x += 0.5 }
            return x
        }",
        (1.0, 0.5),
        {
            let mut x = 1.0;
            for _ in 0..9 { x = x * 0.5 + 0.5; }
            x
        },
    );
    assert_float(
        "fn power(x: Float, n: Int) -> Float { if n == 0 { 1.0 } else { x * power(x, n - 1) } }
         fn run(a: Float, b: Float) -> Float { return power(a, 5) + b }",
        (1.5, 0.25),
        7.84375,
    );
    assert_exit("fn main() -> Int { match 2.5 { 1.5 => 1, 2.5 => 2, other => 3 } }", 2);
}

#[test]
fn float_arrays() {
    let main = "#include <stdio.h>\nextern double run(long);\n\
        static struct { long header[2]; double elements[3]; } array = { { 0, 3 }, { 1.5, 2.25, -4.0 } };\n\
        int main(void) { printf(\"%g\", run((long)&array)); return 0; }";
    let source = "fn run(xs: [Float; 3]) -> Float {
        var sum = xs[1] * 100.0
        for x in xs { if x < 0.0 { continue } sum += x }
        return sum
    }";
    assert_eq!(link_and_run(source, &format!("{SUPPORT_C}{main}"), &[]).stdout, "228.75");
}

#[test]
fn floats_do_not_mix_with_other_types() {
    for expr in ["1 + 2.5", "2.5 < 1", "5.5 % 2.0", "-\"a\"", "-true"] {
        assert_rejected(&format!("fn main() -> Int {{ let x = {expr} return 0 }}"), "type");
    }
}

#[test]
fn unsupported_float_uses_are_reported() {
    for source in [
        "fn id<T>(x: T) -> T { return x } fn main() -> Int { let x = id(2.5) return 0 }",
        "fn first<T>(xs: [T; 3]) -> T { return xs[0] } fn f(xs: [Float; 3]) -> Float { return first(xs) } fn main() -> Int { return 0 }",
        "fn half(x) -> Float { return x / 2.0 } fn main() -> Int { let x = half(5.0) return 0 }",
    ] {
        assert_rejected(source, "codegen");
    }
}
