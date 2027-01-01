# Security policy

## Supported versions

Once is in early development and has no releases. Security fixes go into the `main` branch.

## Reporting a vulnerability

Please don't report a vulnerability in a public issue, pull request or discussion. [Report it privately on GitHub](https://github.com/kdsmith18542/once/security/advisories/new) instead. You need a GitHub account, and only you and the maintainer can see the report.

Please include:

- the commit, the Rust version and the operating system
- the source file and the command that show the problem
- what an attacker could do with it

The maintainer will answer in the report, and you can work on the fix together there. Please keep the problem private until a fix is out. The published advisory can credit you if you like.

## What counts as a vulnerability

For example:

- a source file or project that makes the compiler, the build tool or the language server run code, or write outside the chosen output paths
- a problem in the GitHub Actions workflows or in a dependency that affects people who build Once

A compiler crash, or a program that compiles wrongly, is a bug, so open a [public issue](https://github.com/kdsmith18542/once/issues) for it.

These limits are known, so they aren't vulnerabilities by themselves:

- The safety checks of the language are incomplete. [Status](docs/status.md#known-limits) lists the gaps, and compiled programs shouldn't be trusted with untrusted input.
- Capabilities in `once.toml` aren't enforced in a way that contains a hostile package.
- Lockfile hashes detect accidental changes, not tampering.
