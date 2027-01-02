# Command-line reference

`once --help` lists the commands, and `once COMMAND --help` shows one command's options. [Status](status.md#known-limits) says which commands have gaps.

## Compiling

| Command | What it does |
| --- | --- |
| `once build --input FILE [--output FILE]` | compile to an executable, or to an object file if the output's name ends in `.o` or `.obj` |
| `once build-project [--project DIR]` | compile each `.onc` file of a project to an executable in `target` |
| `once run --input FILE` | compile and run a program, and exit with its exit code |
| `once test [--dir DIR] [--filter TEXT] [--deterministic]` | run the test functions in `tests/` or `DIR` |
| `once new NAME` | create a project directory with a program that runs |

`once build` names the executable after the input file and writes it to the current directory. An object file has none of Once's built-in functions. The code that links to it provides those that the program uses: `print`, `once_show_int`, `once_show_float`, `once_show_bool`, `once_join_text`, `once_same_text`, `once_runtime_load_length`, and `malloc` for array literals.

`build`, `build-project` and `run` need the system's linker to make an executable. On Linux and macOS that is `cc`. On Windows it is the linker of the Visual Studio Build Tools, which `once` finds without a developer prompt.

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
| `once fmt FILE [--check]` | format the file, keeping expression grouping and visibility; removes comments. `--check` exits 1 without writing when changes are needed |
| `once fix FILE` | insert `consume(name);` for unconsumed linear values inside the declaring function; leaves reuse and other issues for manual review |
| `once goal eject NAME --file FILE [--candidate FILE] [--solver stub\|http]` | verify a candidate (or synthesized implementation) against the goal contract and examples, then write `*.ejected.onc`; a failed check writes nothing |

## Editors

`once lsp` starts the language server on standard input and output. `--port PORT` uses TCP instead.
