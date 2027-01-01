# Changelog

Once has no releases yet.

## Unreleased

- The compiler pipeline: lexer, parser, name resolution, type and effect checking, linearity checking, region inference, MIR and Cranelift code generation for small programs. Tests compile, link and run programs.
- `once run` runs the program, and `once build` makes an executable. Both link with the system's linker, on Linux, macOS and Windows.
- `print` comes with Once, and `show` turns a number or a `Bool` into text.
- The `once` command, a language server and a project build tool.
- Creating a task group in the runtime no longer hangs.
- The unused WebAssembly packages are gone from `once-wasm`, and `Cargo.lock` is committed.
