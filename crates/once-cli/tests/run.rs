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
