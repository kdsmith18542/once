# Once

[![CI](https://github.com/kdsmith18542/once/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/kdsmith18542/once/actions/workflows/ci.yml?query=branch%3Amain)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#license)
[![Rust 2021](https://img.shields.io/badge/Rust-2021-orange)](Cargo.toml)
[![Security Policy](https://img.shields.io/badge/security-policy-blue.svg)](SECURITY.md)

A systems programming language with inferred regions, linear types and tracked effects.

Once aims to make memory and resource safety a property of the language, with no garbage collector and no lifetimes in user code. The compiler is written in Rust and generates native code with [Cranelift](https://cranelift.dev/).

**Once is in early development.** Small programs compile and run, and most of the language isn't usable yet. [Status](docs/status.md) lists what works today.

## Design

- **Inferred regions.** The compiler works out how long each value lives and frees memory in bulk.
- **Linear types.** A file or a socket must be used exactly once, so it can't leak or be closed twice.
- **Tracked effects.** A function's type says whether it does I/O, uses the network or starts tasks.
- **Message passing.** Tasks and actors own their data and talk through channels.
- **Declared capabilities.** A package states which effects it needs, and the build rejects anything more.

These are the goals of the [language specification](docs/spec/README.md), which is a draft. The [roadmap](docs/roadmap.md) shows the order of the work.

## Status

Version 0.1.0, pre-release. CI builds and tests the compiler on Linux x64, Linux ARM64, macOS Intel and Windows, and a nightly workflow tests Apple silicon. There are no binary releases yet.

| Capability | Status |
|---|---|
| Lexer, parser, name resolution and compiler stages (`parse`, `hir`, `typecheck`, `effects`, `linearity`, `regions`, `mir`, `codegen`) | Available |
| Type, effect and linearity checks | Partial |
| Region inference | Available |
| Native code generation with Cranelift | Available for small programs |
| `once run` and `once build` | Available |
| `once goal eject` with `spec`, `constraints` and `examples` | Available for explicit candidate files |
| Language server | Partial |
| WebAssembly component emission | Not implemented |
| Actors, optimizer, linker, lockfile and standard library runtime | Not connected to `once` |

## Quick start

You need [Rust](https://www.rust-lang.org/tools/install) (stable) and a linker. Linux and macOS use the one that comes with a C compiler: the `gcc` or `clang` package, or the Xcode command line tools. Windows uses the one in the Visual Studio Build Tools.

```sh
git clone https://github.com/kdsmith18542/once.git
cd once
cargo build --release
```

Run the example:

```sh
./target/release/once run --input examples/hello_world.onc
```

This prints `Hello, Once!`. To keep the program, build it:

```sh
./target/release/once build --input examples/hello_world.onc
./hello_world
```

## Verified goals

A `goal` declares intent with `spec:` and `constraints:` clauses and executable `examples:`. `once goal eject` obtains a candidate from `--candidate FILE` (or `--solver stub|http` for synthesis), runs the signature, type, effect, linearity, region and MIR checks, executes every example, and only then splices the implementation into `<file>.ejected.onc`. A failed check writes nothing.

```sh
./target/release/once goal eject factorial \
  --file examples/goal_factorial/goal.onc \
  --candidate examples/goal_factorial/candidate_good.onc
```

See [`examples/goal_factorial`](examples/goal_factorial/) for a candidate that passes and one that is rejected.

## Limitations

- Most of the language isn't usable yet; only small programs compile and run.
- The safety checks are incomplete. [Status](docs/status.md#known-limits) lists the gaps, and compiled programs shouldn't be trusted with untrusted input.
- Regions are inferred, but compiled programs don't allocate or free memory with them yet.
- `once fmt` and `once fix` overwrite the file; `fmt` removes comments (it keeps expression grouping and visibility), and `fix` only inserts `consume(name);` for unconsumed linear values. Don't use them on files whose comments you want to keep.
- WebAssembly component output is not implemented; `once-wasm` only models capability interfaces and contracts.
- The actors, optimizer, linker, lockfile and standard library crates are not used by the `once` command yet.
- CI runs on hosted runners. The Apple silicon job runs nightly rather than on every pull request.

## Documentation

| Page | Contents |
|---|---|
| [Status](docs/status.md) | what works today, and known limits |
| [Command-line reference](docs/command-line.md) | every command of `once` |
| [Roadmap](docs/roadmap.md) | what comes next |
| [Language specification](docs/spec/README.md) | the draft design of the language, in nine parts |
| [Architecture](docs/architecture.md) | the compiler's stages and crates |
| [Development](docs/development.md) | building, testing, CI and releases |
| [Security policy](SECURITY.md) | reporting vulnerabilities and scope |
| [Changelog](CHANGELOG.md) | changes and release notes |
| [Examples](examples/) | sample programs and verified goals |

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) and the [code of conduct](CODE_OF_CONDUCT.md).

## Security

Please report vulnerabilities privately. The [security policy](SECURITY.md) explains how.

## License

Licensed under either the [MIT License](LICENSE-MIT) or the [Apache License 2.0](LICENSE-APACHE), at your option.
