# Status

Once is an experiment in early development. The front end covers much of the grammar. The back end compiles small programs.

## What works

- `once build` compiles functions made of `print` calls, integer arithmetic, `if` on a boolean, and `while` to a native object file.
- `once parse`, `hir`, `typecheck`, `effects`, `linearity`, `regions` and `mir` show the result of each compiler stage.
- The linearity check catches direct reuse of a linear value, and one that is never used.
- The language server reports errors as you type, and has basic completion and hover.

Of the files in [`examples`](../examples), `hello_world.onc` and `simple_async.onc` compile. The others show planned syntax.

## Known limits

Language and code generation:

- Reading a variable or a parameter fails or can give the wrong value.
- A function can't call another function in the same file, apart from `print`.
- Comparisons don't have type `Bool`, so they can't be used as conditions.
- A variable can't be assigned a new value.
- `%` divides instead of giving the remainder. Integer division is unsigned, string `+` and `Float` values don't work, and `break` and `continue` do nothing.
- There is no link step and no library for compiled programs to link to.
- Regions are inferred, but compiled programs don't allocate or free memory with them.

Checks:

- The linearity check misses reuse in loops, through a second name, and after `close` or `consume`.
- Effects of called functions aren't counted, and `print` doesn't count as I/O.
- Array bounds checks don't use the array's real length.

Tools:

- `once run` prints the strings in a program instead of running it.
- `once fmt` and `once fix` overwrite the file. `fmt` removes comments and can change the meaning of an expression by dropping parentheses. Don't use them on files you want to keep.
- `once new` makes a project that doesn't compile yet.
- Actors, WebAssembly output, the capability-aware linker and the optimizer are separate crates that `once` doesn't use.
