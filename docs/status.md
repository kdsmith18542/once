# Status

Once is an experiment in early development. The front end covers much of the grammar. The back end compiles small programs.

## What works

- `once build` compiles programs with functions, recursion, `let` and `var` variables, integers, floats, strings, comparisons, `if`, `while`, `break`, `continue` and `match` to an executable or an object file.
- `once run` compiles a program and runs it. Programs run on Linux, macOS and Windows.
- `print` writes a line of text. `show` turns an `Int`, `Float`, `Bool` or `Str` into text, as in `print(show(42))`.
- The exit code is the value of `main`, or 0 when `main` returns `Unit`. `main` takes no parameters.
- Array reads are checked at run time, and an index outside the array stops the program.
- `once parse`, `hir`, `typecheck`, `effects`, `linearity`, `regions` and `mir` show the result of each compiler stage.
- The linearity check catches direct reuse of a linear value, and one that is never used.
- The language server reports errors as you type, and has basic completion and hover.

Of the files in [`examples`](../examples), `hello_world.onc`, `simple_async.onc` and `hello/main.onc` compile. The others show planned syntax.

## Known limits

Language and code generation:

- There is no syntax for an array literal, and array elements and struct fields can't be assigned to.
- An `if` without an `else` can't return a value from the function.
- `&&` and `||` always evaluate both sides.
- String `+` doesn't work. `%` takes only `Int` values, and a `Float` can't be passed to a generic function.
- `print` and `show` are functions. There are no methods, so `value.show()` from the specification doesn't work.
- Programs can't read input or files, and can't use tasks or channels.
- Regions are inferred, but compiled programs don't allocate or free memory with them. The text that `show` makes is never freed.

Checks:

- The linearity check misses reuse in loops, through a second name, and after `close` or `consume`.
- Effects of called functions aren't counted, and `print` doesn't count as I/O.

Tools:

- `once fmt` and `once fix` overwrite the file. `fmt` removes comments and can change the meaning of an expression by dropping parentheses. Don't use them on files you want to keep.
- A program is one file. `once build-project` makes a separate program from each `.onc` file.
- Actors, WebAssembly output, the capability-aware linker and the optimizer are separate crates that `once` doesn't use.
