# Once

[![CI](https://img.shields.io/github/actions/workflow/status/kdsmith18542/once/ci.yml?branch=main&label=CI)](https://github.com/kdsmith18542/once/actions/workflows/ci.yml?query=branch%3Amain)
[![CodeQL](https://img.shields.io/github/actions/workflow/status/kdsmith18542/once/codeql.yml?branch=main&label=CodeQL)](https://github.com/kdsmith18542/once/actions/workflows/codeql.yml?query=branch%3Amain)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#license)
[![Rust](https://img.shields.io/badge/Rust-stable-dea584)](https://www.rust-lang.org/tools/install)

A systems programming language with inferred regions, linear types and tracked effects.

Once aims to make memory and resource safety a property of the language, with no garbage collector and no lifetimes in user code. The compiler is written in Rust and generates native code with [Cranelift](https://cranelift.dev/).

**Once is in early development.** The compiler turns small programs into object files, and most of the language isn't usable yet. [Status](docs/status.md) lists what works today.

## Design

- **Inferred regions.** The compiler works out how long each value lives and frees memory in bulk.
- **Linear types.** A file or a socket must be used exactly once, so it can't leak or be closed twice.
- **Tracked effects.** A function's type says whether it does I/O, uses the network or starts tasks.
- **Message passing.** Tasks and actors own their data and talk through channels.
- **Declared capabilities.** A package states which effects it needs, and the build rejects anything more.

These are the goals of the [language specification](docs/spec/README.md), which is a draft. The [roadmap](docs/roadmap.md) shows the order of the work.

## Quick start

You need [Rust](https://www.rust-lang.org/tools/install) (stable) and a C compiler.

```sh
git clone https://github.com/kdsmith18542/once.git
cd once
cargo build --release
```

Compile the example to an object file:

```sh
./target/release/once build --input examples/hello_world.onc --output hello.o
```

Once has no link step or standard library for compiled programs yet, so `print` has to come from C. On Linux x86-64:

```sh
cat > print.c <<'EOF'
#include <stdio.h>
void print(const char *s) { puts(s); }
EOF
cc -no-pie hello.o print.c -o hello
./hello
```

This prints `Hello, Once!`.

## Documentation

| Page | Contents |
| --- | --- |
| [Status](docs/status.md) | what works today, and known limits |
| [Command-line reference](docs/command-line.md) | every command of `once` |
| [Roadmap](docs/roadmap.md) | what comes next |
| [Language specification](docs/spec/README.md) | the draft design of the language, in nine parts |
| [Architecture](docs/architecture.md) | the compiler's stages and crates |
| [Development](docs/development.md) | building, testing, CI and releases |

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) and the [code of conduct](CODE_OF_CONDUCT.md).

## Security

Please report vulnerabilities privately. The [security policy](SECURITY.md) explains how.

## License

Licensed under either the [MIT License](LICENSE-MIT) or the [Apache License 2.0](LICENSE-APACHE), at your option.
