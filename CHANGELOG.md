# Changelog

Once has no releases yet.

## Unreleased

- The compiler pipeline: lexer, parser, name resolution, type and effect checking, linearity checking, region inference, MIR and Cranelift code generation for small programs. Tests compile, link and run programs on Linux.
- The `once` command, a language server and a project build tool.
- Creating a task group in the runtime no longer hangs.
- The unused WebAssembly packages are gone from `once-wasm`, and `Cargo.lock` is committed.
