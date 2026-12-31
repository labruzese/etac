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
etac [-l <dir>] <files...>
```

- `-l`, `--libpath <dir>` — where to find `.eti` interface files
  (default: the current directory). This has no effect yet, since `use`s are
  parsed but not resolved

`.eta` files are parsed as programs and `.eti` files as interfaces. Diagnostics
go to stderr, and the exit status is non-zero if any error was reported. There
is no other output yet: a file without errors prints nothing.

Example:

```sh
etac examples/fibonacci.eta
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

- `etac` — the binary and its command line flags, and the test suite
- `etac_driver` — runs the phases over the files named on the command line
- `etac_session` — what a whole compilation shares: its sources, and the state of
  the current phase, which that phase's crate defines
- `etac_source` — the source map, file ids and spans
- `etac_intern` — string interning
- `etac_errors` — diagnostics: building, collecting and rendering them
- `etac_resolve` — finding and reading files on disk
- `etac_lexer` — tokens and the lexer
- `etac_ast` — the syntax tree, its visitors and its pretty printer
- `etac_macros` — the derive macro for syntax tree nodes
- `etac_parse` — the parser's machinery: token sets, lookahead, error reporting
  and recovery
- `etac_grammar` — the Eta grammar, as a hand-written recursive descent parser
  built on `etac_parse`

## Status

Lexing and parsing are complete; type checking is not implemented yet.

## Acknowledgments
This uses resources (the Eta language specification, example programs, and test
cases) from Cornell's CS 4120 Introduction to Compilers:
https://www.cs.cornell.edu/courses/cs4120/2026sp/

This is an independent personal project, I'm not enrolled in the course. 
