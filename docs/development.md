# Development

## Layout

| Path | Contents |
| --- | --- |
| `crates` | the compiler, runtime and tools; see [Architecture](architecture.md) |
| `tests` | tests that use several crates |
| `examples` | sample programs |
| `docs/spec` | the [language specification](spec/README.md) |

## Building and testing

You need the stable Rust toolchain and a [linker](command-line.md#compiling).

```sh
cargo build --workspace --locked
cargo test --workspace --locked
```

`crates/once-cli/tests/run.rs` builds and runs programs with the `once` command on each system. `tests/run_program_tests.rs` links object files with C code to check single functions. It runs on Linux only.

Test one crate with `cargo test -p once-parse`.

The tests in `tests/benchmark_tests.rs` have time limits, so they run on their own, in a release build:

```sh
cargo test --release --locked --test benchmark_tests -- --test-threads=1
```

The code isn't formatted with `cargo fmt` yet and has `cargo clippy` findings, so CI doesn't check either.

## Workflows

| Workflow | When | What it does |
| --- | --- | --- |
| `ci.yml` | pull requests and `main` | builds, tests and runs the example on Linux, macOS and Windows; runs the benchmarks |
| `codeql.yml` | pull requests, `main` and weekly | scans the Rust code and the workflows |
| `dependency-review.yml` | pull requests | rejects new dependencies with known high-severity vulnerabilities |
| `audit.yml` | dependency changes and weekly | checks `Cargo.lock` against the RustSec database |
| `release.yml` | version tags, and changes to the file itself | builds the release archives; publishes them for a tag |

Every action is pinned to a full commit SHA. Dependabot updates actions and crates weekly.

## Releases

1. Set `version` in `Cargo.toml`, add the version to `CHANGELOG.md` and merge.
2. Tag that commit on `main` as `vVERSION` and push the tag.

`release.yml` checks that the tag matches the version, builds `once` for Linux, macOS and Windows, and creates a GitHub prerelease with the archives and their SHA-256 sums.
