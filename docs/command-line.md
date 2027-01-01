# Command-line reference

`once --help` lists the commands, and `once COMMAND --help` shows one command's options. [Status](status.md#known-limits) says which commands have gaps.

## Compiling

| Command | What it does |
| --- | --- |
| `once build --input FILE [--output FILE]` | compile to an object file, `main.o` by default |
| `once build-project [--project DIR]` | build a project that has a `once.toml` |
| `once run --input FILE` | compile, then print the program's strings |
| `once test [--dir DIR] [--filter TEXT] [--deterministic]` | run the test functions in `tests/` or `DIR` |
| `once new NAME` | create a project directory |

## Compiler stages

Each takes `--input FILE`.

| Command | What it shows |
| --- | --- |
| `once parse` | the syntax tree |
| `once hir` | the tree after name resolution |
| `once typecheck` | type errors |
| `once effects` | effect errors |
| `once linearity` | linear values that are reused or never used |
| `once regions` | the inferred regions |
| `once mir` | the mid-level representation |
| `once codegen` | the generated code |

`once analyze FILE [--output FILE]` writes all stages as JSON.

## Help with errors

| Command | What it does |
| --- | --- |
| `once explain TOPIC FILE` | explain `regions`, `effects`, `linearity` or `escape-analysis` for a file |
| `once explain --error-code CODE` | explain an error code, such as `E001` |
| `once lint FILE` | report style problems |

## Changing source files

`fmt` and `fix` overwrite the input file.

| Command | What it does |
| --- | --- |
| `once fmt FILE` | format the file; removes comments |
| `once fix FILE` | insert missing `consume` calls |
| `once goal eject --file FILE NAME` | write a copy of the file, `*.ejected.onc`, with the goal `NAME` turned into a function |

## Editors

`once lsp` starts the language server on standard input and output. `--port PORT` uses TCP instead.
