# Changelog

Once has no releases yet.

## Unreleased

- The compiler pipeline: lexer, parser, name resolution, type and effect checking, linearity checking, region inference, MIR and Cranelift code generation for small programs. Tests compile, link and run programs.
- `once run` runs the program, and `once build` makes an executable. Both link with the system's linker, on Linux, macOS and Windows.
- `print` comes with Once, and `show` turns a number or a `Bool` into text.
- `return` works inside an `if`, a loop or a `match`, and `&&` and `||` stop when the left side decides the result.
- `+` joins strings, `==` compares them by their characters, and `[1, 2, 3]` makes an array.
- Arithmetic on values that aren't numbers is a type error, and so is an array of the wrong length.
- Checking a program no longer takes twice as long for each function, `for` loop and `match` arm.
- The `once` command, a language server and a project build tool.
- Creating a task group in the runtime no longer hangs.
- The unused WebAssembly packages are gone from `once-wasm`, and `Cargo.lock` is committed.
