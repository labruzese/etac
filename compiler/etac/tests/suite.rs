//! Checks the `.eta` and `.eti` files in `tests/` against the expectations written in their comments.
//!
//! `x = a + b * c   //= x = a + (b * c)` is how the code on that line is read. In `tests/parse` that's whatever starts
//! on the line, printed by [`etac_ast::pretty`]. In `tests/lex` it's the tokens that start there.
//!
//! `x = 1 + ;   //~ expected an expression` is an error on that line. It has to be part of the error's message. Every
//! error needs one of these, so a file without any must compile.
//!
//! Either one can go on a line of its own, and is then about the line above it. There, a `//~` can also mark the exact
//! code with `^^^` in front of the message.

use etac_ast::{AstNode, GlobDecl, Interface, MethodDecl, Program, StmtKind, Use, pretty, visit::*, walk::Walkable};
use etac_errors::DiagCtx;
use etac_intern::Interner;
use etac_lexer::{Lexer, Token};
use etac_parse::{Parse, Parser};
use etac_session::Session;
use etac_source::Span;
use libtest_mimic::{Arguments, Trial};
use std::{
    convert::Infallible,
    fmt::Write,
    fs,
    ops::ControlFlow,
    panic::catch_unwind,
    path::{Path, PathBuf},
    process::ExitCode,
};

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests");

fn main() -> ExitCode {
    let mut trials = Vec::new();
    for (dir, phase) in [
        ("lex", Phase::Lex),
        ("parse", Phase::Parse),
        ("../examples", Phase::Parse),
    ] {
        let mut paths = Vec::new();
        find_sources(&Path::new(ROOT).join(dir), &mut paths);
        assert!(!paths.is_empty(), "no tests in {ROOT}/{dir}");
        // it uses objects, which aren't part of Eta yet
        paths.retain(|path| !path.ends_with("kmp_test.eta"));
        for path in paths {
            let name = path.strip_prefix(ROOT).unwrap().display().to_string();
            trials.push(Trial::test(name.clone(), move || {
                let source = fs::read_to_string(&path)?;
                let kind = match path.extension().unwrap().to_str() {
                    Some("eti") => FileKind::Interface,
                    _ => FileKind::Program,
                };
                let problems = check(&name, &source, phase, kind);
                if problems.is_empty() {
                    Ok(())
                } else {
                    Err(problems.into())
                }
            }));
        }
    }
    libtest_mimic::run(&Arguments::from_args(), trials).exit_code()
}

fn find_sources(dir: &Path, out: &mut Vec<PathBuf>) {
    let entries = fs::read_dir(dir).unwrap_or_else(|e| panic!("can not read {}: {e}", dir.display()));
    let mut paths: Vec<_> = entries.map(|e| e.unwrap().path()).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            find_sources(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "eta" || ext == "eti") {
            out.push(path);
        }
    }
}

#[derive(Clone, Copy)]
enum Phase {
    Lex,
    Parse,
}

#[derive(Clone, Copy)]
enum FileKind {
    Program,
    Interface,
}

// ---- running the compiler ----

struct Output {
    errors: Vec<Error>,
    /// What each piece of the source was read as, and the offset it starts at.
    readings: Vec<(u32, String)>,
    /// The whole tree. Empty if there isn't one.
    printed: String,
}

struct Error {
    message: String,
    span: Span,
}

fn compile(source: &str, phase: Phase, kind: FileKind) -> Output {
    let session = Session::<Parse>::default();
    let dcx = DiagCtx::new();
    let sources = session.source_map();
    // so that `file` doesn't start at 0, and a span that isn't relative to its start is wrong
    sources.add_file("padding".into(), "padding");
    let file = sources.get_file(sources.add_file("test".into(), source)).unwrap();
    let base = file.start();

    let symbols = session.interner();
    let toks = Lexer::new(file, symbols).lex(&dcx);

    let (mut readings, mut printed) = (Vec::new(), String::new());
    match phase {
        Phase::Lex => {
            for t in &toks.stoks {
                let text = match t.tok {
                    Token::EOF => continue,
                    Token::Error => pretty::ERROR.to_owned(),
                    Token::BoolLiteral(b) => b.to_string(),
                    Token::IntLiteral(i) => i.to_string(),
                    Token::CharLiteral(c) => pretty::char_lit(c),
                    Token::StrLiteral(s) => pretty::string_lit(symbols.resolve(&s)),
                    Token::Identifier(s) => symbols.resolve(&s).to_owned(),
                    // anything else is always written the same way
                    _ => source[(t.span.start - base) as usize..(t.span.end - base) as usize].to_owned(),
                };
                readings.push((t.span.start, text));
            }
        }
        Phase::Parse => {
            let mut p = Parser::new(&dcx, session.node_ids(), toks);
            let mut reader = Reader { source, base, symbols, readings: Vec::new(), covered: None };
            printed = match kind {
                FileKind::Program => {
                    let tree: Program = etac_grammar::program(&mut p);
                    let ControlFlow::Continue(()) = tree.visit(&mut reader);
                    pretty::program(&tree, symbols)
                }
                FileKind::Interface => {
                    let tree: Interface = etac_grammar::interface(&mut p);
                    let ControlFlow::Continue(()) = tree.visit(&mut reader);
                    pretty::interface(&tree, symbols)
                }
            };
            readings = reader.readings;
        }
    }

    for (start, _) in &mut readings {
        *start -= base;
    }

    let errors = dcx.clone_diagnostics().into_iter().map(|d| {
        let Span { start, end } = d.span().expect("errors in a file say where they are");
        let span = Span { start: start - base, end: end - base };
        Error { message: d.message().to_owned(), span }
    });
    let errors = errors.collect();
    // how they look isn't checked, only that this doesn't panic
    dcx.emit_with_options(sources, &mut std::io::sink(), false, false);
    Output { errors, readings, printed }
}

/// Collects what starts on each line of a file: `use`s, method signatures, globals and statements.
///
/// A statement inside of another one is only collected if it starts on a later line.
struct Reader<'a> {
    source: &'a str,
    base: u32,
    symbols: &'a Interner,
    readings: Vec<(u32, String)>,
    /// The line that the innermost statement around the current one starts on.
    covered: Option<usize>,
}

impl<'ast> Visitor<'ast> for Reader<'_> {
    type Break = Infallible;

    fn visit_use(&mut self, n: &'ast Use) -> ControlFlow<Infallible> {
        self.readings
            .push((n.node.span.start, pretty::use_stmt(n, self.symbols)));
        ControlFlow::Continue(())
    }
    fn visit_method_decl(&mut self, n: &'ast MethodDecl) -> ControlFlow<Infallible> {
        self.readings
            .push((n.node.span.start, pretty::method_decl(n, self.symbols)));
        ControlFlow::Continue(())
    }
    fn visit_glob_decl(&mut self, n: &'ast GlobDecl) -> ControlFlow<Infallible> {
        self.readings
            .push((n.node.span.start, pretty::glob_decl(n, self.symbols)));
        ControlFlow::Continue(())
    }
    fn visit_stmt_kind(&mut self, n: &'ast StmtKind) -> ControlFlow<Infallible> {
        let start = n.span().start;
        let line = Some(line_and_col(self.source, (start - self.base) as usize).0);
        if self.covered != line {
            self.readings.push((start, pretty::stmt(n, self.symbols)));
        }
        let outer = std::mem::replace(&mut self.covered, line);
        n.walk(self)?;
        self.covered = outer;
        ControlFlow::Continue(())
    }
}

/// Both count from 0, and columns are in characters.
fn line_and_col(source: &str, offset: usize) -> (usize, usize) {
    let before = &source[..offset];
    let line_start = before.rfind('\n').map_or(0, |i| i + 1);
    (before.matches('\n').count(), before[line_start..].chars().count())
}

// ---- expectations ----

/// A `//=` or `//~` comment. Lines count from 0.
struct Annotation {
    kind: AnnotationKind,
    /// The line it's written on.
    at: usize,
    /// The line it's about.
    about: usize,
    text: String,
}

enum AnnotationKind {
    Reading,
    /// The columns that the `^^^` cover, if there are any.
    Error(Option<Columns>),
}

#[derive(Clone, Copy, PartialEq)]
struct Columns {
    start: usize,
    len: usize,
}

/// Split a line at its annotation: what's before it, the character after `//`, and what's after that.
fn split_annotation(line: &str) -> Option<(&str, char, &str)> {
    let at = line.rfind("//=").max(line.rfind("//~"))?;
    let marker = line[at + 2..].chars().next()?;
    Some((&line[..at], marker, &line[at + 3..]))
}

/// Is there nothing but an annotation on this line?
fn only_annotation(line: &str) -> bool {
    split_annotation(line).is_some_and(|(before, ..)| before.trim().is_empty())
}

/// The closest line at or above `line` that isn't only an annotation.
fn annotated_line(lines: &[&str], line: usize) -> Option<usize> {
    let line = line.min(lines.len().checked_sub(1)?);
    (0..=line).rev().find(|&i| !only_annotation(lines[i]))
}

fn annotations(lines: &[&str]) -> Result<Vec<Annotation>, String> {
    let mut found = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        let Some((before, marker, after)) = split_annotation(line) else {
            continue;
        };
        let about = annotated_line(lines, at).ok_or_else(|| format!("{}: there is no line above this one", at + 1))?;

        let mut text = after.trim();
        let mut columns = None;
        if marker == '~' && text.starts_with('^') {
            if about == at {
                return Err(format!("{}: `^` only works on a line of its own", at + 1));
            }
            let message = text.trim_start_matches('^');
            columns = Some(Columns {
                start: before.chars().count() + 3 + after.chars().take_while(|c| c.is_whitespace()).count(),
                len: text.len() - message.len(),
            });
            text = message.trim();
        }
        if text.is_empty() {
            return Err(format!("{}: this comment is missing what to expect", at + 1));
        }

        let kind = if marker == '=' {
            AnnotationKind::Reading
        } else {
            AnnotationKind::Error(columns)
        };
        found.push(Annotation { kind, at, about, text: text.to_owned() });
    }
    Ok(found)
}

// ---- checking them ----

/// Everything that's wrong with a test, or an empty string.
fn check(name: &str, source: &str, phase: Phase, kind: FileKind) -> String {
    let lines: Vec<_> = source.lines().collect();
    let annotations = match annotations(&lines) {
        Ok(a) => a,
        Err(e) => return format!("tests/{name}:{e}"),
    };
    let output = compile(source, phase, kind);

    let mut out = String::new();
    check_readings(name, source, &lines, &annotations, &output, &mut out);
    check_errors(name, source, &lines, &annotations, &output, &mut out);
    // this takes quadratic time, so only do it for small files
    if out.is_empty() && source.len() < 2000 {
        check_prefixes(name, source, phase, kind, &mut out);
    }
    out
}

fn check_readings(
    name: &str,
    source: &str,
    lines: &[&str],
    annotations: &[Annotation],
    output: &Output,
    out: &mut String,
) {
    let sep = if name.starts_with("lex") { " " } else { "; " };
    for a in annotations.iter().filter(|a| matches!(a.kind, AnnotationKind::Reading)) {
        let on_line = output
            .readings
            .iter()
            .filter(|(start, _)| line_and_col(source, *start as usize).0 == a.about);
        let actual = on_line.map(|(_, text)| text.as_str()).collect::<Vec<_>>().join(sep);
        if actual == a.text {
            continue;
        }
        let code = split_annotation(lines[a.about])
            .map_or(lines[a.about], |(before, ..)| before)
            .trim();
        let _ = writeln!(out, "tests/{name}:{}: this is read differently", a.at + 1);
        let _ = writeln!(out, "    code:     {code}");
        let _ = writeln!(out, "    expected: {}", a.text);
        let _ = writeln!(
            out,
            "    actual:   {}",
            if actual.is_empty() {
                "nothing starts here"
            } else {
                &actual
            }
        );
    }
}

fn check_errors(
    name: &str,
    source: &str,
    lines: &[&str],
    annotations: &[Annotation],
    output: &Output,
    out: &mut String,
) {
    let mut expected: Vec<_> = annotations
        .iter()
        .filter_map(|a| match a.kind {
            AnnotationKind::Error(columns) => Some((a, columns)),
            AnnotationKind::Reading => None,
        })
        .collect();

    for e in &output.errors {
        let (start, end) = (e.span.start as usize, e.span.end as usize);
        let (line, col) = line_and_col(source, start);
        // an error at the end of the file can be below the last line of code
        let about = annotated_line(lines, line).unwrap_or(0);
        // only up to the end of the line, and at least one for something that's missing
        let on_line = source[start..end].lines().next().unwrap_or("");
        let columns = Columns { start: col, len: on_line.chars().count().max(1) };

        let matching = expected.iter().position(|(a, wanted)| {
            a.about == about && e.message.contains(&a.text) && wanted.is_none_or(|wanted| wanted == columns)
        });
        if let Some(i) = matching {
            expected.remove(i);
            continue;
        }

        let _ = writeln!(out, "tests/{name}:{}: unexpected error. to expect it, write", about + 1);
        let _ = writeln!(out, "{}", lines.get(about).unwrap_or(&""));
        // carets can't go under the `//~`
        if line == about && col >= 3 {
            let _ = writeln!(
                out,
                "//~{}{} {}",
                " ".repeat(col - 3),
                "^".repeat(columns.len),
                e.message
            );
        } else {
            let _ = writeln!(out, "//~ {}", e.message);
        }
    }
    for (a, columns) in expected {
        let at = if columns.is_some() { " at the `^`" } else { "" };
        let _ = writeln!(
            out,
            "tests/{name}:{}: there is no error{at} that says `{}`",
            a.at + 1,
            a.text
        );
    }
}

/// Cut the file off after every character, and check what has to be true of any input: the compiler doesn't panic, and
/// printing a tree without errors and parsing that gives the same tree.
fn check_prefixes(name: &str, source: &str, phase: Phase, kind: FileKind, out: &mut String) {
    let ends = source.char_indices().map(|(i, _)| i).chain([source.len()]);
    // the whole file first, it's the easiest one to look into
    for end in ends.rev() {
        let (line, col) = line_and_col(source, end);
        let at = format!("tests/{name}:{}:{}", line + 1, col + 1);

        let Ok(first) = catch_unwind(|| compile(&source[..end], phase, kind)) else {
            let _ = writeln!(out, "{at}: panicked when the file ends here");
            return;
        };
        if !first.errors.is_empty() || matches!(phase, Phase::Lex) {
            continue;
        }
        let second = compile(&first.printed, phase, kind);
        if !second.errors.is_empty() || first.printed != second.printed {
            let _ = writeln!(
                out,
                "{at}: when the file ends here, its tree doesn't survive being printed and parsed"
            );
            let _ = writeln!(out, "printed:\n{}\nprinted again:\n{}", first.printed, second.printed);
            for e in &second.errors {
                let _ = writeln!(out, "error: {}", e.message);
            }
            return;
        }
    }
}
