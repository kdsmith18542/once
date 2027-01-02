# Status

Once is an experiment in early development. The front end covers much of the grammar. The back end compiles small programs.

## What works

- `once build` compiles programs with functions, recursion, `let` and `var` variables, integers, floats, strings, arrays, comparisons, `if`, `while`, `for`, `break`, `continue` and `match` to an executable or an object file.
- `once run` compiles a program and runs it. Programs run on Linux, macOS and Windows.
- `match` checks `Bool` and enum cases for exhaustiveness, and requires a catch-all arm for number and string matches.
- `print` writes a line of text. `show` turns an `Int`, `Float`, `Bool`, `Str` or an array of them into text, as in `print(show(42))` or `print(show([1, 2, 3]))`.
- The exit code is the value of `main`, or 0 when `main` returns `Unit`. `main` takes no parameters.
- `return` leaves a function from anywhere in its body, including directly from a `match` arm (`0 => return 1`).
- `&&` and `||` evaluate the right side only when the left side doesn't decide the result.
- `+` joins two strings, and `==`, `!=`, `<`, `<=`, `>`, `>=` compare strings by their characters.
- `[1, 2, 3]` makes an array. Its type is `[Int; 3]`, and arrays of different lengths have different types.
- Array reads and assignments are checked at run time, and an index outside the array stops the program. `==` and `!=` compare arrays structurally.
- `once parse`, `hir`, `typecheck`, `effects`, `linearity`, `regions` and `mir` show the result of each compiler stage.
- The linearity check catches direct reuse of a linear value, and one that is never used.
- `once goal eject` verifies a candidate implementation against a `goal` declaration's signature, type/effect/linearity/region/MIR checks and executable examples before writing `*.ejected.onc`. Any failure writes nothing. `--solver stub` is an explicit placeholder and `--solver http` uses a configured HTTPS OpenAI-compatible endpoint.
- The language server reports errors as you type, and has basic completion and hover.

Of the files in [`examples`](../examples), `hello_world.onc`, `simple_async.onc` and `hello/main.onc` compile. The others show planned syntax.

## Known limits

Language and code generation:

- Struct fields can't be assigned to. Arrays can't be joined.
- `+`, `-`, `*` and `/` don't work on values of a type parameter. `+`, `==` and `!=` need an operand whose type is known, so a parameter may need a type annotation.
- `%` takes only `Int` values, and a `Float` can't be passed to a generic function.
- `print` and `show` are functions. There are no methods, so `value.show()` from the specification doesn't work.
- Programs can't read input or files, and can't use tasks or channels.
- Regions are inferred, but compiled programs don't allocate or free memory with them. Arrays and the text that `+` and `show` make are never freed.

Checks:

- Linearity checking handles direct reuse, simple aliases, loops and use after `consume`/`close`/`drop`, but doesn't track linear values through aggregates or across function boundaries.
- Effect inference follows calls through private functions, but only a few built-ins are modelled (`print`, `send` and `recv` are I/O; `spawn` and `await` are spawn).

Tools:

- `once fmt` and `once fix` overwrite the file. `fmt` removes comments; it preserves expression grouping, visibility and statement boundaries. Don't use them on files whose comments you want to keep. `fix` only inserts `consume(name);` for unconsumed linear values inside their declaring function and leaves other issues for manual review.
- A program is one file. `once build-project` makes a separate program from each `.onc` file.
- Goal examples execute literal inputs and outputs only, and `--solver stub` produces placeholder bodies that still have to pass the verification gate.
- Actors, WebAssembly output, the capability-aware linker and the optimizer are separate crates that `once` doesn't use.
