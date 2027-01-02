# Changelog

Once has no releases yet.

## Unreleased

- `once fmt` preserves operator precedence, unary/postfix grouping, visibility modifiers and statement boundaries; `once fmt --check` reports unformatted files without writing. Parenthesized uppercase identifiers and match scrutinees now round-trip through the parser and formatter.
- Effect checking now counts effects of called functions transitively (including recursion to a fixed point), treats `print` as I/O, enforces declared effects on exported and annotated functions, and reports inferred function effects in `once effects` and `once analyze`.
- Linearity checking now tracks `consume`/`close`/`drop` state, rejects use after consumption, tracks aliases of linear values, rejects linear captures in `for` and `while` loops, and checks consumption consistency across branches and match arms.
- `once fix` now inserts `consume(name);` inside the declaring function (or before a returning path) instead of generating invalid `.consume()` method syntax, and refuses to write output that does not parse.
- `once goal eject` parses `spec`/`constraints`/`examples` clauses, verifies a candidate (or `--solver http` synthesis) through the compiler pipeline, MIR checks and example execution, and writes `*.ejected.onc` only on success. Failed synthesis is an error; `--solver stub` is explicit opt-in, and `--solver http` requires an `https://` endpoint.
- `once-std` memory helpers track allocation layouts for matching frees and copy tests check pointers before dereferencing.
- Dependencies updated and unused ones removed: `logos` 0.16, `thiserror` 2, `sha2` 0.11, `reqwest` 0.13, `bincode` 2, `time` instead of `chrono`, and no wasmtime/wasmparser in `once-wasm`.
- CI packages the compiler for Linux x64, Linux ARM64, Windows x64, macOS x64 and macOS ARM64 on every run, verifies checksums and archive contents, smoke-tests packaged binaries on native platforms and gates dependency audits. A nightly Apple silicon workflow tests and packages `aarch64-apple-darwin`.
- Releases are created manually from the CI-built, CI-tested archives for the current `main` commit after checking the version and tag; pushing a tag alone no longer builds or publishes a release.
- The compiler pipeline: lexer, parser, name resolution, type and effect checking, linearity checking, region inference, MIR and Cranelift code generation for small programs. Tests compile, link and run programs.
- `once run` runs the program, and `once build` makes an executable. Both link with the system's linker, on Linux, macOS and Windows.
- `print` comes with Once, and `show` turns a number, a `Bool`, text or an array of those into text.
- `return` works inside an `if`, a loop or a `match` (including directly in a match arm), and `&&` and `||` stop when the left side decides the result.
- Match exhaustiveness is checked for `Bool`, enums, numbers and strings; a guarded arm does not count as a catch-all.
- `+` joins strings, comparisons order them by character bytes, and `[1, 2, 3]` makes an array. Array elements of a mutable array can be assigned (`xs[i] = value`) with runtime bounds checks, and `==`/`!=` compare arrays structurally (including strings and floats).
- Arithmetic on values that aren't numbers is a type error, and so is an array of the wrong length.
- Checking a program no longer takes twice as long for each function, `for` loop and `match` arm.
- The `once` command, a language server and a project build tool.
- Creating a task group in the runtime no longer hangs.
- The unused WebAssembly packages are gone from `once-wasm`, and `Cargo.lock` is committed.
