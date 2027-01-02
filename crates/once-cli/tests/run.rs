//! Runs the `once` command on small programs and checks what they print and return.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let name = format!("once-cli-test-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed));
        let path = std::env::temp_dir().join(name);
        fs::create_dir(&path).expect("create temporary directory");
        TempDir(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn once(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_once")).current_dir(dir).args(args).output().expect("start once")
}

fn text(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).unwrap()
}

/// Run a program with `once run`.
fn run(source: &str) -> Output {
    let dir = TempDir::new();
    fs::write(dir.0.join("main.onc"), source).unwrap();
    once(&dir.0, &["run", "--input", "main.onc"])
}

#[track_caller]
fn assert_runs(output: &Output, stdout: &str, code: i32) {
    assert_eq!((text(&output.stdout), text(&output.stderr), output.status.code()), (stdout, "", Some(code)));
}

#[track_caller]
fn assert_fails(output: &Output, message: &str) {
    assert_eq!((text(&output.stdout), output.status.code()), ("", Some(1)));
    assert!(text(&output.stderr).contains(message), "{}", text(&output.stderr));
}

#[test]
fn prints_lines_of_text() {
    let output = run(r#"fn main() -> Unit {
        print("Hello, Once!")
        print("")
        print("é 日本 %s")
    }"#);
    assert_runs(&output, "Hello, Once!\n\né 日本 %s\n", 0);
}

#[test]
fn shows_values_as_text() {
    let output = run(r#"fn half(x: Float) -> Float { x / 2.0 }
    fn main() -> Unit {
        print(show(0 - 9223372036854775807 - 1))
        print(show(half(5.0)))
        print(show(0.1))
        print(show(100.0))
        print(show(1.0 / 0.0))
        print(show(1 < 2))
        print(show("text"))
    }"#);
    assert_runs(&output, "-9223372036854775808\n2.5\n0.1\n100.0\ninf\ntrue\ntext\n", 0);
}

#[test]
fn show_needs_a_known_type() {
    assert_fails(&run("fn main() -> Unit { print(show(print(\"x\"))) }"), "Unit does not implement Show");
    let inferred = "fn say(x) -> Unit { print(show(x)) }\nfn main() -> Unit { say(3) }";
    assert_fails(&run(inferred), "a parameter needs a type annotation");
}

#[test]
fn the_value_of_main_is_the_exit_code() {
    assert_runs(&run("fn main() -> Int { 7 }"), "", 7);
}

#[test]
fn control_flow_and_calls() {
    let output = run(r#"fn gcd(a: Int, b: Int) -> Int { if b == 0 { a } else { gcd(b, a % b) } }
    fn mix(a: Int, b: Float, c: Int, d: Float, e: Int, f: Float, g: Int) -> Float {
        if a + c + e + g == 16 { b + d + f } else { 0.0 }
    }
    fn main() -> Unit {
        var i = 0
        while i < 10 {
            i += 1
            if i == 2 { continue }
            if i == 4 { break }
            print(show(i))
        }
        print(show(gcd(1071, 462)))
        print(show(mix(1, 0.5, 3, 0.25, 5, 0.125, 7)))
    }"#);
    assert_runs(&output, "1\n3\n21\n0.875\n", 0);
}

#[test]
fn functions_may_have_the_names_of_c_functions() {
    let output = run(r#"fn malloc(x: Int) -> Int { x + 1 }
    fn puts(x: Int) -> Int { malloc(x) }
    fn write(x: Int) -> Int { puts(x) }
    fn main() -> Unit { print(show(write(1))) }"#);
    assert_runs(&output, "2\n", 0);
}

/// The frame has to be larger than the page that Windows adds to a stack at a time.
#[test]
fn functions_with_large_stack_frames() {
    let count = 1500;
    let mut source = "fn sum(x: Int) -> Int {\n".to_string();
    for i in 0..count {
        source += &format!("let v{i} = x + {i}\n");
    }
    source += "var total = 0\n";
    for i in 0..count {
        source += &format!("total += v{i}\n");
    }
    source += "total }\nfn main() -> Unit { print(show(sum(1))) }";
    assert_runs(&run(&source), &format!("{}\n", count * (count + 1) / 2), 0);
}

#[test]
fn a_program_that_traps_keeps_its_output() {
    let output = run("fn main() -> Unit { print(\"before\")\n let x = 1 / 0\n print(\"after\") }");
    assert_eq!(text(&output.stdout), "before\n");
    assert!(text(&output.stderr).contains("The program stopped"), "{}", text(&output.stderr));
    assert!(!matches!(output.status.code(), Some(0 | 1)), "{}", output.status);
}

#[test]
fn main_must_fit_an_executable() {
    assert_fails(&run("fn f() -> Int { 1 }"), "the program has no `main` function");
    assert_fails(&run("fn main(x: Int) -> Int { x }"), "`main` must take no parameters");
    assert_fails(&run("fn main() -> Bool { true }"), "return Unit or Int");
}

#[test]
fn build_writes_an_executable_or_an_object_file() {
    let dir = TempDir::new();
    let exe = std::env::consts::EXE_SUFFIX;
    fs::write(dir.0.join("hello.onc"), "fn main() -> Unit { print(\"Hello\") }").unwrap();

    // The second build replaces the first one's file. A linker would read @other as a list of options.
    for (args, name) in [(&[][..], "hello"), (&[], "hello"), (&["--output", "@other"], "@other")] {
        let build = once(&dir.0, &[&["build", "--input", "hello.onc"], args].concat());
        assert!(build.status.success(), "{}", text(&build.stderr));
        let output = Command::new(dir.0.join(format!("{name}{exe}"))).output().unwrap();
        assert_runs(&output, "Hello\n", 0);
    }

    let build = once(&dir.0, &["build", "--input", "hello.onc", "--output", "hello.o"]);
    assert!(build.status.success(), "{}", text(&build.stderr));
    assert!(dir.0.join("hello.o").is_file());
}

#[test]
fn build_keeps_the_source_file() {
    let dir = TempDir::new();
    let source = "fn main() -> Unit { }";
    fs::write(dir.0.join("hello.onc"), source).unwrap();
    let build = once(&dir.0, &["build", "--input", "hello.onc", "--output", "hello.onc"]);
    assert!(!build.status.success());
    assert_eq!(fs::read_to_string(dir.0.join("hello.onc")).unwrap(), source);
}

#[test]
fn a_new_project_runs_and_builds() {
    let dir = TempDir::new();
    assert!(once(&dir.0, &["new", "demo"]).status.success());
    let project = dir.0.join("demo");
    assert_runs(&once(&project, &["run", "--input", "main.onc"]), "Hello, Once!\n", 0);

    let build = once(&dir.0, &["build-project", "--project", "demo"]);
    assert!(build.status.success(), "{}", text(&build.stderr));
    let program = project.join("target").join(format!("main{}", std::env::consts::EXE_SUFFIX));
    assert_runs(&Command::new(program).output().unwrap(), "Hello, Once!\n", 0);
}

#[cfg(unix)]
#[test]
fn a_missing_linker_is_explained() {
    let dir = TempDir::new();
    fs::write(dir.0.join("main.onc"), "fn main() -> Unit { }").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_once"))
        .current_dir(&dir.0)
        .args(["run", "--input", "main.onc"])
        .env("PATH", &dir.0)
        .output()
        .unwrap();
    assert_fails(&output, "`cc` isn't installed. Install");
}

// Early return

#[test]
fn return_leaves_the_function_from_any_depth() {
    let output = run(r#"fn sign(x: Int) -> Int { if x < 0 { return -1 } if x == 0 { return 0 } 1 }
    fn find(xs: [Int; 4], wanted: Int) -> Int {
        var i = 0
        for x in xs { if x == wanted { return i } i += 1 }
        -1
    }
    fn compare(a: Int, b: Int) -> Str {
        while a > 0 {
            if b > 0 { if a > b { return "more" } else { return "less" } } else { return "none" }
        }
        "zero"
    }
    fn main() -> Int {
        print(show(sign(-5)) + show(sign(0)) + show(sign(9)))
        print(show(find([4, 8, 15, 16], 15)) + show(find([4, 8, 15, 16], 1)))
        print(compare(3, 1) + compare(1, 3) + compare(1, 0) + compare(0, 0))
        if sign(2) == 1 { return 3 }
        print("not reached")
        4
    }"#);
    assert_runs(&output, "-101\n2-1\nmorelessnonezero\n", 3);
}

#[test]
fn return_in_one_branch_leaves_the_value_to_the_others() {
    let output = run(r#"fn half(x: Float) -> Float { let y = if x < 0.0 { return 0.0 } else { x }; y / 2.0 }
    fn pick(n: Int) -> Int { let m = match n { 1 => { return 100 } 2 => 20, _ => 30 } m + 1 }
    fn positive(n: Int) -> Bool { n > 0 && { return false } }
    fn main() -> Unit {
        print(show(half(-3.0)) + " " + show(half(3.0)))
        print(show(pick(1)) + " " + show(pick(2)) + " " + show(pick(3)))
        print(show(positive(1)) + " " + show(positive(-1)))
    }"#);
    assert_runs(&output, "0.0 1.5\n100 21 31\nfalse false\n", 0);
}

#[test]
fn code_after_a_return_does_not_run() {
    let output = run(r#"fn first(x: Int) -> Int { return x; let y = 5.5; print("not reached") y }
    fn branches(x: Int) -> Float { if x > 1 { return 1.5 } else { return 2.5 } print("not reached") }
    fn arms(x: Bool) -> Str { match x { true => { return "yes" } false => { return "no" } } }
    fn main() -> Unit {
        print(show(first(4)) + " " + show(branches(1)) + " " + show(branches(2)))
        print(arms(true) + " " + arms(false))
    }"#);
    assert_runs(&output, "4 2.5 1.5\nyes no\n", 0);
}

#[test]
fn returned_values_must_fit_the_function() {
    let check = |body: &str, message: &str| {
        assert_fails(&run(&format!("fn f(x: Int) -> Int {{ {body} }}\nfn main() -> Unit {{ }}")), message);
    };
    check("if x < 0 { return \"a\" } 1", "Cannot unify types: Str and Int");
    check("if x < 0 { return } 1", "Cannot unify types: Unit and Int");
    check("if x < 0 { return 1 }", "Cannot unify types: Unit and Int");
    check("while true { return 1 }", "Cannot unify types: Unit and Int");
    check("match x { 1 => { return 1 } 2 => { return 2 } }", "Non-exhaustive match");
    check("match x { 1 => { return 1 } y if y > 2 => { return 2 } }", "Non-exhaustive match");
}

#[test]
fn a_linear_value_must_be_used_before_every_return() {
    let source = |body: &str| {
        format!(
            "fn take(x: lin Int) -> Bool {{ let y = x; true }}
             fn f(x: lin Int, n: Int) -> Bool {{ {body} }}
             fn main() -> Unit {{ }}"
        )
    };
    for body in [
        "if n > 1 { return take(x) } take(x)",
        "if n > 1 { return take(x) } else { print(\"no\") } take(x)",
        "match n { 1 => { return take(x) } _ => print(\"no\") } take(x)",
        "match n { 1 => { return take(x) } _ => { return take(x) } }",
    ] {
        assert_runs(&run(&source(body)), "", 0);
    }
    for body in ["if n > 1 { return true } take(x)", "match n { 1 => { return true } _ => { return take(x) } }"] {
        assert_fails(&run(&source(body)), "x (not consumed)");
    }
    // The right side may not run
    assert_fails(&run(&source("n > 1 && take(x)")), "usage mismatch");
}

// && and ||

#[test]
fn and_or_stop_when_the_answer_is_known() {
    let output = run(r#"fn t(name: Str) -> Bool { print(name) true }
    fn f(name: Str) -> Bool { print(name) false }
    fn main() -> Unit {
        print(show(f("a") && t("b")))
        print(show(t("c") && f("d")))
        print(show(t("e") || t("f")))
        print(show(f("g") || t("h")))
        print(show(f("i") && t("j") || t("k") && t("l")))
        print(show(t("m") && (f("n") || f("o")) && t("p")))
        let xs = [1, 2]
        var i = 0
        while i < 2 && xs[i] > 0 { i += 1 }
        print(show(i))
    }"#);
    assert_runs(
        &output,
        "a\nfalse\nc\nd\nfalse\ne\ntrue\ng\nh\ntrue\ni\nk\nl\ntrue\nm\nn\no\nfalse\n2\n",
        0,
    );
}

// Text

#[test]
fn plus_joins_text() {
    let output = run(r#"fn repeat(text: Str, n: Int) -> Str {
        var result = ""
        var i = 0
        while i < n { result += text i += 1 }
        result
    }
    fn greet(name) -> Str { "Hello, " + name + "!" }
    fn main() -> Unit {
        print(greet("é日本"))
        print(repeat("ab", 3) + "" + show(1) + show(2.5) + show(true))
        print("[" + repeat("x", 0) + "]")
        if repeat("0123456789", 2000) == repeat("01234567890123456789", 1000) { print("long") }
    }"#);
    assert_runs(&output, "Hello, é日本!\nababab12.5true\n[]\nlong\n", 0);
}

#[test]
fn text_is_compared_by_its_characters() {
    let output = run(r#"fn name(text: Str) -> Int { match text { "ab" => 1, "abc" => 2, _ => 3 } }
    fn main() -> Unit {
        print(show("a" + "b" == "ab") + show("a" + "b" != "ab") + show("a" + "b" == "abc") + show("" == "a"))
        print(show(name("a" + "b")) + show(name("ab" + "c")) + show(name("")))
    }"#);
    assert_runs(&output, "truefalsefalsefalse\n123\n", 0);
}

#[test]
fn operators_reject_types_they_do_not_work_on() {
    for (expr, message) in [
        ("\"a\" + 1", "Cannot unify types: Str and Int"),
        ("\"a\" - \"b\"", "`-` doesn't work on Str values"),
        ("true + true", "`+` doesn't work on Bool values"),
        ("[1] + [2]", "`+` doesn't work on [Int; 1] values"),
    ] {
        assert_fails(&run(&format!("fn main() -> Unit {{ let x = {expr} }}")), message);
    }
    let unknown = "fn twice(text) -> Str { text + text }\nfn main() -> Unit { print(twice(\"a\")) }";
    assert_fails(&run(unknown), "`+` needs a value that is known to be");
    let generic = "fn same<T>(a: T, b: T) -> Bool { a == b }\nfn main() -> Unit { print(show(same(\"a\", \"b\"))) }";
    assert_fails(&run(generic), "`==` needs a value that is known to be");
}

// Array literals

#[test]
fn array_literals_hold_each_type() {
    let output = run(r#"fn sum(xs: [Float; 3]) -> Float { var total = 0.0 for x in xs { total += x } total }
    fn first<T>(xs: [T; 2]) -> T { xs[0] }
    fn squares(n: Int) -> [Int; 3] { let m = n + 1; [n * n, m * m, (m + 1) * (m + 1),] }
    fn count(xs: [Float; 0]) -> Int { var n = 0 for x in xs { n += 1 } n }
    fn main() -> Unit {
        let xs = squares(3)
        print(show(xs[0]) + " " + show(xs[1]) + " " + show(xs[2]))
        print(show(sum([1.5, 2.25, -4.0])))
        print(first(["a" + "b", "c"]) + show(first([true, false])))
        for row in [[1, 2], [3, 4]] { for x in row { print(show(x)) } }
        print(show(count([])))
        let ys = if xs[0] == 9 { [1.5, 2.5] } else { [3.5, 4.5] }
        print(show(ys[1]) + show([10, 20][1]))
    }"#);
    assert_runs(&output, "9 16 25\n-0.25\nabtrue\n1\n2\n3\n4\n0\n2.520\n", 0);
}

#[test]
fn array_elements_are_evaluated_in_order() {
    let output = run(r#"fn say(n: Int) -> Int { print(show(n)) n * 10 }
    fn stop(n: Int) -> Int { let xs = [say(n), { return 0 }, say(3)]; 1 }
    fn main() -> Int { let xs = [say(1), say(2)] stop(5) + xs[1] }"#);
    assert_runs(&output, "1\n2\n5\n", 20);
}

#[test]
fn an_index_outside_an_array_literal_stops_the_program() {
    for index in ["2", "0 - 1"] {
        let output = run(&format!("fn main() -> Unit {{ let xs = [1, 2] let i = {index} print(\"a\") print(show(xs[i])) }}"));
        assert_eq!(text(&output.stdout), "a\n");
        assert!(text(&output.stderr).contains("The program stopped"), "{}", text(&output.stderr));
        assert!(!matches!(output.status.code(), Some(0 | 1)), "{}", output.status);
    }
}

#[test]
fn array_literals_that_cannot_work_are_explained() {
    for (body, message) in [
        ("let xs = [1, \"a\"]", "Cannot unify types: Int and Str"),
        ("let xs: [Int; 2] = [1, 2, 3]", "Cannot unify types: [Int; 3] and [Int; 2]"),
        ("let xs = [1 2]", "Expected ',' or ']'"),
        ("let n = 1\n[n, 2]", "end the statement before it with ';'"),
        ("let xs = []\nprint(show(xs[0]))", "`show` needs a value that is known to be"),
    ] {
        assert_fails(&run(&format!("fn main() -> Unit {{ {body} }}")), message);
    }
}

/// `-`, `(` and `[` would continue other expressions.
#[test]
fn a_statement_can_follow_a_block_without_a_semicolon() {
    let output = run(r#"fn minus(n: Int) -> Int { while n > 5 { return n } -1 }
    fn parentheses(n: Int) -> Int { if n > 5 { return n } (n + 1) * 2 }
    fn brackets(n: Int) -> [Int; 2] { for x in [1] { } [n, n + 1] }
    fn main() -> Unit {
        print(show(minus(1)) + show(minus(6)))
        print(show(parentheses(1)) + show(parentheses(6)))
        print(show(brackets(1)[1]))
    }"#);
    assert_runs(&output, "-16\n46\n2\n", 0);
}

// Formatting and fixes

#[test]
fn fmt_preserves_program_meaning() {
    let dir = TempDir::new();
    let source = r#"fn main() -> Unit {
        let a = (1 + 2) * 3
        let b = 20 - (5 + 4)
        let c = (1 + 2) * (3 + 4)
        let d = -(a + b)
        let zero = 0
        print(show(a))
        print(show(b))
        print(show(c))
        print(show(d))
        if a > b { print("yes") } else { print("no") }
        print(show(zero))
    }
"#;
    fs::write(dir.0.join("main.onc"), source).unwrap();
    let before = once(&dir.0, &["run", "--input", "main.onc"]);
    assert_eq!(before.status.code(), Some(0), "{}", text(&before.stderr));

    let formatted = once(&dir.0, &["fmt", "main.onc"]);
    assert_eq!(formatted.status.code(), Some(0), "{}", text(&formatted.stderr));
    let after_text = fs::read_to_string(dir.0.join("main.onc")).unwrap();
    for expected in ["(1 + 2) * 3", "20 - (5 + 4)", "(1 + 2) * (3 + 4)", "-(a + b)"] {
        assert!(after_text.contains(expected), "missing `{expected}` in\n{after_text}");
    }

    let after = once(&dir.0, &["run", "--input", "main.onc"]);
    assert_eq!((text(&after.stdout), text(&after.stderr)), (text(&before.stdout), text(&before.stderr)));
    assert_eq!(after.status.code(), Some(0));

    let second = once(&dir.0, &["fmt", "main.onc"]);
    assert_eq!(second.status.code(), Some(0));
    assert!(text(&second.stdout).contains("Already formatted"));

    // --check leaves an unformatted file untouched and exits 1.
    fs::write(dir.0.join("rough.onc"), "fn main()->Unit{print(\"x\")}\n").unwrap();
    let rough_before = fs::read_to_string(dir.0.join("rough.onc")).unwrap();
    let checked = once(&dir.0, &["fmt", "rough.onc", "--check"]);
    assert_eq!(checked.status.code(), Some(1));
    assert!(text(&checked.stderr).contains("is not formatted"));
    assert_eq!(fs::read_to_string(dir.0.join("rough.onc")).unwrap(), rough_before);
}

#[test]
fn effects_command_reports_transitive_effects() {
    let dir = TempDir::new();
    fs::write(
        dir.0.join("main.onc"),
        "fn leaf() -> Unit { print(\"x\") }\nfn middle() -> Unit { leaf() }\nfn main() -> Unit { middle() }\n",
    )
    .unwrap();
    let output = once(&dir.0, &["explain", "effects", "main.onc"]);
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    let stdout = text(&output.stdout);
    for name in ["leaf", "middle", "main"] {
        assert!(stdout.contains(name), "{name} missing from\n{stdout}");
    }
    assert!(stdout.contains("Io"), "{stdout}");
}

#[test]
fn fix_inserts_consume_inside_the_right_function() {
    let dir = TempDir::new();
    let source = "fn kept(a: Int) -> Unit {\n    print(\"kept\")\n}\n\nfn needs(x: lin Int) -> Unit {\n    let y = 1\n}\n\nfn main() -> Unit { }\n";
    fs::write(dir.0.join("main.onc"), source).unwrap();
    let output = once(&dir.0, &["fix", "main.onc"]);
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    let updated = fs::read_to_string(dir.0.join("main.onc")).unwrap();
    assert!(updated.contains("consume(x);"), "{updated}");
    let kept_body = updated.split("fn needs").next().unwrap();
    assert!(!kept_body.contains("consume("), "{updated}");
    let needs_body = updated.split("fn needs").nth(1).unwrap().split("fn main").next().unwrap();
    assert!(needs_body.contains("consume(x);"), "{updated}");
    // The fixed file parses and passes the linearity stage.
    let check = once(&dir.0, &["linearity", "--input", "main.onc"]);
    assert_eq!(check.status.code(), Some(0), "{}", text(&check.stdout));
}

#[test]
fn strings_can_be_ordered() {
    let output = run(r#"fn main() -> Unit {
        print(show("a" < "b"))
        print(show("ab" < "abc"))
        print(show("abc" > "ab"))
        print(show("b" <= "b"))
        print(show("a" >= "b"))
        print(show("" < "a"))
    }"#);
    assert_runs(&output, "true\ntrue\ntrue\ntrue\nfalse\ntrue\n", 0);
}

#[test]
fn array_elements_can_be_assigned() {
    let output = run(r#"fn main() -> Unit {
        var xs = [1, 2, 3]
        xs[1] = xs[0] + 40
        print(show(xs[0]) + " " + show(xs[1]) + " " + show(xs[2]))
        var ys = ["a", "b"]
        ys[1] = "c"
        print(ys[0] + ys[1])
    }"#);
    assert_runs(&output, "1 41 3\nac\n", 0);
    let immutable = run("fn main() -> Unit { let xs = [1, 2] xs[0] = 3 }");
    assert_fails(&immutable, "Cannot assign to 'xs'");
}

#[test]
fn match_exhaustiveness_requires_a_catch_all_for_numbers_and_strings() {
    let check = |source: &str, message: &str| {
        assert_fails(&run(source), message);
    };
    check(
        "fn main() -> Int { let x = match 1 { 1 => 2, 2 => 3 } x }",
        "Non-exhaustive match",
    );
    check(
        "fn main() -> Int { let x = match \"a\" { \"a\" => 1 } x }",
        "Non-exhaustive match",
    );
    check(
        "fn main() -> Int { let x = match 1 { 1 => 2, other if other > 0 => 3 } x }",
        "Non-exhaustive match",
    );
    let with_catch_all = run("fn main() -> Unit { print(show(match 9 { 1 => 2, _ => 3 })) }");
    assert_runs(&with_catch_all, "3\n", 0);
    let with_binding = run("fn main() -> Unit { print(show(match 9 { 1 => 2, other => other })) }");
    assert_runs(&with_binding, "9\n", 0);
    let bools = run("fn main() -> Unit { print(show(match false { true => 1, false => 0 })) }");
    assert_runs(&bools, "0\n", 0);
}

#[test]
fn match_arms_can_return_without_braces() {
    let output = run(r#"fn classify(n: Int) -> Int {
        match n {
            0 => return 10,
            1 => return 20,
            _ => 30
        }
    }
    fn main() -> Unit {
        print(show(classify(0)) + " " + show(classify(1)) + " " + show(classify(2)))
    }"#);
    assert_runs(&output, "10 20 30\n", 0);
}

#[test]
fn arrays_compare_structurally() {
    let output = run(r#"fn main() -> Unit {
        var xs = [1, 2, 3]
        print(show(xs == [1, 2, 3]) + " " + show(xs != [1, 2, 3]))
        print(show(xs == [1, 2, 4]) + " " + show(xs != [1, 2, 4]))
        var texts = ["a", "b"]
        print(show(texts == ["a", "b"]) + " " + show(texts == ["a", "c"]))
        print(show([1.5, 2.5] == [1.5, 2.5]) + " " + show([1.5] != [2.5]))
    }"#);
    assert_runs(&output, "true false\nfalse true\ntrue false\ntrue true\n", 0);
}

#[test]
fn arrays_can_be_shown() {
    let output = run(r#"fn main() -> Unit {
        print(show([1, 2, 3]))
        print(show([1.5, 2.0]))
        print(show([true, false]))
        print(show(["a", "b"]))
    }"#);
    assert_runs(&output, "[1, 2, 3]\n[1.5, 2.0]\n[true, false]\n[a, b]\n", 0);
}

// Verified goals

const GOAL_FACTORIAL: &str = r#"goal factorial(n: Int) -> Int {
    spec: "Calculates the factorial of a non-negative integer n.";
    constraints: ["Must be pure with no side effects"];
    examples: [
        in(0) -> out 1,
        in(1) -> out 1,
        in(5) -> out 120,
    ];
}"#;

#[test]
fn goal_eject_verifies_examples_and_writes_output() {
    let dir = TempDir::new();
    fs::write(dir.0.join("goal.onc"), GOAL_FACTORIAL).unwrap();
    fs::write(
        dir.0.join("candidate_good.onc"),
        "fn factorial(n: Int) -> Int {\n    if n <= 1 { return 1 }\n    return n * factorial(n - 1)\n}\n",
    )
    .unwrap();
    let output = once(&dir.0, &[
        "goal", "eject", "factorial",
        "--file", "goal.onc",
        "--candidate", "candidate_good.onc",
    ]);
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    assert!(text(&output.stdout).contains("3 example(s) executed"));
    let ejected = fs::read_to_string(dir.0.join("goal.ejected.onc")).unwrap();
    assert!(ejected.contains("fn factorial(n: Int) -> Int"));
    assert!(!ejected.contains("goal factorial"));
}

#[test]
fn goal_eject_rejects_bad_candidate_without_writing() {
    let dir = TempDir::new();
    fs::write(dir.0.join("goal.onc"), GOAL_FACTORIAL).unwrap();
    fs::write(
        dir.0.join("candidate_bad.onc"),
        "fn factorial(n: Int) -> Int {\n    return 0\n}\n",
    )
    .unwrap();
    let output = once(&dir.0, &[
        "goal", "eject", "factorial",
        "--file", "goal.onc",
        "--candidate", "candidate_bad.onc",
    ]);
    assert_eq!(output.status.code(), Some(1));
    assert!(text(&output.stderr).contains("example 0 failed"), "{}", text(&output.stderr));
    assert!(!dir.0.join("goal.ejected.onc").exists());
}

#[test]
fn programs_with_many_functions_and_loops_compile() {
    let count = 60;
    let mut source = String::new();
    for i in 0..count {
        source += &format!(
            "fn f{i}(n: Int) -> Int {{ for x in [1, 2] {{ if x == n {{ return {i} }} }} match n {{ 3 => 1, _ => 2 }} }}\n"
        );
    }
    source += "fn main() -> Int { f59(2) + f0(3) }";
    assert_runs(&run(&source), "", 60);
}
