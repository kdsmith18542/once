# Roadmap

In order. Each step needs tests that compile, run and check real programs.

1. **Core programs.** Early `return`, short-circuit `&&` and `||`, string concatenation and array literals.
2. **Safe tools.** `once fmt` keeps comments and meaning, and `once fix` edits the right place. CI checks formatting and lints.
3. **Sound checks.** Linearity across loops, aliases and methods. Effects that reach callers.
4. **Regions.** Compiled programs allocate in regions and free them.
5. **Concurrency.** Tasks, channels and actors that run user code.
6. **Packages.** Enforced capabilities, one lockfile format and signed packages.
7. **WebAssembly.** Real component output.

The goal language in [part 5 of the specification](spec/05-goals.md) comes after the core language works.
