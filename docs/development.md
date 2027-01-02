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
| `ci.yml` | pull requests, `main` and manual dispatch | builds, tests and runs the example on Linux x64, Linux ARM64, macOS Intel and Windows (`test`); runs the benchmarks separately; audits `Cargo.lock` against the RustSec database (`audit`); builds and packages Linux x64, Linux ARM64, Windows x64, macOS x64 and macOS ARM64 archives; verifies each archive's checksum/layout and runs the packaged binary where native; the `coverage` and `Checks` jobs aggregate every platform, artifact and audit |
| `dependency-review.yml` | pull requests | rejects new dependencies with known high-severity vulnerabilities |
| `apple-silicon.yml` | nightly and manual dispatch | runs the workspace tests, packages `aarch64-apple-darwin` and smoke-tests the packaged binary on an Apple silicon Mac |
| `release.yml` | manual dispatch | validates a version and creates a GitHub prerelease from the CI-built, CI-verified archives for the newest `main` commit |

CodeQL default setup scans the Rust and Python code and the workflow files on pushes, pull requests and weekly. Every action is pinned to a full commit SHA. Dependabot updates actions and crates weekly. `Checks` requires the test matrix, package jobs, cross-verification, coverage summary and dependency audit.

Packages contain the `once` binary (`once.exe` on Windows), `README.md`, the
MIT and Apache licences, `CHANGELOG.md` and `VERSION`, with a per-archive
`.sha256` file and a combined `SHA256SUMS`.

## Releases

1. Set `version` in the `[workspace.package]` section of `Cargo.toml` and add the version to `CHANGELOG.md`; merge to `main`.
2. Wait for `ci.yml` to pass on `main`. Rehearse the release checks without creating a tag or release:

   ```sh
   gh workflow run release.yml -f version=0.1.0
   ```

3. Publish the prerelease:

   ```sh
   gh workflow run release.yml -f version=0.1.0 -f publish=true
   ```

`release.yml` requires the version to match `Cargo.toml`, finds the successful
`ci.yml` push run for the same `main` commit, downloads only those
CI-built/tested archives and checksums, verifies them, and creates tag
`vVERSION` and a GitHub prerelease. Pushing a tag alone does not build or
publish a release.
