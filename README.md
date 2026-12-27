# etac

A compiler for the Eta programming language, written in Rust.

Eta is a small, statically typed imperative language (`int`, `bool`, arrays,
methods, and `use`-based interface files). `etac` currently performs lexical
and syntactic analysis, with an emphasis on good diagnostics and error 
recovery. 

## Build

The toolchain is pinned to nightly by `rust-toolchain.toml`; `rustup` installs it on first use.

```sh
cargo build --release
```

## Usage

```sh
etac [--dlex] [--dparse] [-l <dir>] <files...>
```

- `--dlex` — print the tokens of every file that gets lexed
- `--dparse` — print the syntax tree of every file that gets parsed, as an
  S-expression followed by the source each node spans
- `-l`, `--libpath <dir>` — where to find `.eti` interface files
  (default: the current directory)

`.eta` files are parsed as programs and `.eti` files as interfaces. The dumps
go to stdout and diagnostics to stderr; the exit status is non-zero if any
error was reported.

Example:

```sh
etac --dparse examples/fibonacci.eta
```

## Tests

```sh
cargo test                               # everything
cargo test --test suite parse/errors     # only the files with this in their name
```

Tests are `.eta` and `.eti` files in `tests/`, with what to expect written in their comments. To add one, add a file.

`//=` is how the code on a line is read, with the grouping made explicit:

```
x = a + b * c            //= x = a + (b * c)
if a if b f() else g()   //= if a { if b { f() } else { g() } }
```

- It's about whatever starts on that line: a `use`, a global, the signature of a method, or a statement along with
  everything inside of it. If several do, they're separated by `; `.
- An operator inside of another one has parentheses, the body of an `if` or `while` has braces, and code that couldn't
  be parsed is `<error>`.
- In `tests/lex` it's the tokens that start on that line, separated by spaces: `4all  //= 4 all`.

`//~` is an error on that line. The text has to be part of the error's message:

```
x: int = '\q'            //~ unknown escape
```

- Every error needs one, so a file without any has to compile.
- Labels and notes aren't checked.

Either one can go on the line below instead. There, `^^^` marks exactly the code that a `//~` points at. Something that's
missing gets a single `^` where it should have been:

```
    x = 1 + ;
//~        ^ expected an expression
```

When a test fails it prints what to write if the new behavior is the right one. Nothing updates the files for you.

Every file is also cut off after each character, to check that the compiler never panics and that printing a tree and
parsing it again changes nothing.

## Layout

The workspace lives under `compiler/`:

- `etac` — the binary
- `etac_cli` — command line flags
- `etac_driver` — runs the phases over the files named on the command line
- `etac_session` — state shared by a whole compilation: sources and interned
  strings
- `etac_source` — the source map, file ids and spans
- `etac_intern` — string interning
- `etac_errors` — diagnostics: building, collecting and rendering them
- `etac_resolve` — finding source and interface files on disk
- `etac_lexer` — tokens and the lexer
- `etac_stack` — lets recursion go as deep as the program being compiled does
- `etac_ast` — the syntax tree, its visitors and its printers
- `etac_parse` — the hand-written recursive descent parser
- `etac_frontend` — lexes and parses whole files, with hooks for the debug
  dumps
- `etac_debug` — support code for the tests

## Status

Lexing and parsing are complete; type checking is in progress.

## Acknowledgments
This uses resources (the Eta language specification, example programs, and test
cases) from Cornell's CS 4120 Introduction to Compilers:
https://www.cs.cornell.edu/courses/cs4120/2026sp/

This is an independent personal project, I'm not enrolled in the course. 
