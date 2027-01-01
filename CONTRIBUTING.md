# Contributing

Bug reports and pull requests are welcome.

## Reporting a bug

Open an [issue](https://github.com/kdsmith18542/once/issues) with the smallest `.onc` file that shows the problem, the command you ran and its output. Report security problems [privately](SECURITY.md).

## Sending a change

1. For a change to the language or a large feature, open an issue first.
2. Make the change on a branch, with a test that fails without it.
3. Run `cargo test --workspace --locked`.
4. Open a pull request against `main`. CI must pass before it is merged.

Keep a pull request to one subject. If it changes what compiles, update [Status](docs/status.md).

[Development](docs/development.md) explains the layout, the tests and the workflows.

## License

Contributions are licensed under the same terms as Once, [MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE), at the user's option.
