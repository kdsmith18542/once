# Architecture

`once build` passes a file through these stages:

```text
source → tokens → syntax tree → HIR → type, effect, linearity and region checks → MIR → Cranelift → object file → linker → executable
```

Each stage is a crate under [`crates`](../crates).

## Used by the `once` command

| Crate | Role |
| --- | --- |
| `once-lex` | tokens, with the `logos` crate |
| `once-parse` | recursive-descent parser, syntax tree and formatter |
| `once-hir` | name resolution and imports |
| `once-ty` | Hindley-Milner type inference and effect rows |
| `once-linear` | linear and affine use checks |
| `once-rinf` | region inference and escape analysis |
| `once-mir` | the mid-level representation, its lowering and its verifier |
| `once-codegen` | Cranelift code generation |
| `once-runtime` | scheduler, channels, task groups and memory regions |
| `once-build` | projects, dependencies, build cache and FFI checks |
| `once-explain` | explanations of regions, effects and linearity |
| `once-lsp` | the language server |
| `once-cli` | the `once` command |

`once` links each program to a small library, [`crates/once-cli/program-runtime`](../crates/once-cli/program-runtime/lib.rs), which has `print` and `show`. The build of `once-cli` compiles the library and puts it in the `once` command. Compiled programs don't link to `once-runtime` or `once-std` yet.

## Not connected yet

| Crate | Planned role |
| --- | --- |
| `once-actors` | actors with mailboxes and supervision |
| `once-bounds` | proofs that remove array bounds checks |
| `once-opt` | MIR optimizations |
| `once-onceo` | object format with type, effect and region summaries |
| `once-linker` | linking with capability checks |
| `once-lockfile` | dependency lockfile |
| `once-std` | resources such as files and sockets, and core types |
| `once-wasm` | WebAssembly components |

The [specification](spec/README.md) describes the intended semantics. [Part 9](spec/09-mir.md) covers MIR.
