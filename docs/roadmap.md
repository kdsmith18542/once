# Roadmap

In order. Each step needs tests that compile, run and check real programs.

1. **Core programs.** Assignment, signed division and remainder, `break` and `continue`, early `return`, floats, string concatenation and array literals.
2. **Running programs.** A link step, and a small library with a working `print`.
3. **Safe tools.** `once fmt` keeps comments and meaning, and `once fix` edits the right place. CI checks formatting and lints.
4. **Sound checks.** Linearity across loops, aliases and methods. Effects that reach callers.
5. **Regions.** Compiled programs allocate in regions and free them.
6. **Concurrency.** Tasks, channels and actors that run user code.
7. **Packages.** Enforced capabilities, one lockfile format and signed packages.
8. **WebAssembly.** Real component output.

The goal language in [part 5 of the specification](spec/05-goals.md) comes after the core language works.
