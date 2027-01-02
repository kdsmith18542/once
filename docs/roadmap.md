# Roadmap

In order. Each step needs tests that compile, run and check real programs.

1. **Safe tools.** `once fmt` keeps comments and meaning, and `once fix` edits the right place. CI checks formatting and lints.
2. **Sound checks.** Linearity across loops, aliases and methods. Effects that reach callers.
3. **Regions.** Compiled programs allocate in regions and free them.
4. **Concurrency.** Tasks, channels and actors that run user code.
5. **Packages.** Enforced capabilities, one lockfile format and signed packages.
6. **WebAssembly.** Real component output.

The goal language in [part 5 of the specification](spec/05-goals.md) is partly available: `once goal eject` checks an explicit candidate against a goal's signature, checks and examples. Full synthesis comes after the core language works.
