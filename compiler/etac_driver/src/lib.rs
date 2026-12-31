//! Runs the phases of the compiler over the files it's given.

use etac_errors::{DiagBuilder, DiagCtx, build_err_global};
use etac_lexer::Lexer;
use etac_intern::Resolver;
use etac_parse::{Parse, ParsedKind, Parser};
use etac_resolve::ResolveContext;
use etac_session::Session;
use etac_typck::Typck;
use std::{
    io::Write, ops::ControlFlow, path::{Path, PathBuf},
};
use etac_ast::visit::Visitor;

pub struct Config {
    /// Where to find interface files.
    pub lib_root: PathBuf,
    pub files: Vec<String>,
}

#[derive(Clone, Copy)]
enum FileKind {
    Program,
    Interface,
}

impl FileKind {
    fn of(path_str: &str) -> Result<Self, DiagBuilder> {
        match Path::new(path_str).extension().and_then(|ext| ext.to_str()) {
            Some("eta") => Ok(Self::Program),
            Some("eti") => Ok(Self::Interface),
            _ => Err(build_err_global(format!(
                "unknown kind of source file `{path_str}`: expected `.eta` or `.eti`"
            ))),
        }
    }
}

/// Compile every file in `config`, writing diagnostics to `out`. Returns whether any of them were errors.
///
/// An error in one file doesn't stop the others from being checked.
pub fn run(config: Config, out: &mut dyn Write) -> bool {
    let Config { lib_root, files } = config;
    let resolve = ResolveContext::new(lib_root);
    let session = Session::<Parse>::default();
    let dcx = DiagCtx::new();

    for path_str in &files {
        if let Err(d) = parse_file(&session, &resolve, &dcx, path_str) {
            d.finish(&dcx);
        }
    }

    let session = session.advance(Typck::new);

    dcx.emit(session.source_map(), out)
}

pub struct Importer<'a> {
    session: &'a Session<Parse>,
    resolve: &'a ResolveContext,
    dcx: &'a DiagCtx,
}

impl<'a> Visitor<'a> for Importer<'a> {
    type Break = DiagBuilder;

    fn visit_use(&mut self, node: &'a etac_ast::Use) -> ControlFlow<DiagBuilder> {
        let etac_ast::Use { node: _, interface } = node;
        let name = self.session.interner().resolve(&interface.sym);
        if let Err(d) = parse_file(self.session, self.resolve, self.dcx, name) {
            return ControlFlow::Break(d)
        };
        ControlFlow::Continue(())
    }
}

/// `Err` means the file couldn't be loaded. Errors inside of it are reported to `dcx`.
fn parse_file(
    session: &Session<Parse>,
    resolve: &ResolveContext,
    dcx: &DiagCtx,
    path_str: &str,
) -> Result<(), DiagBuilder> {
    let kind = FileKind::of(path_str)?;
    let (path, source) = resolve.read_source(path_str)?;

    let source_map = session.source_map();
    // the same file can be named twice, but its errors should only be reported once
    if source_map.get_file_by_path(&path).is_some() {
        return Ok(());
    }
    let id = source_map.add_file(path, source);
    let file = source_map.get_file(id).expect("file was just added");

    let toks = Lexer::new(file, session.interner()).lex(dcx);
    let mut p = Parser::new(dcx, session.node_ids(), toks);

    match kind {
        FileKind::Program => {
            let program = etac_grammar::program(&mut p);
            let mut loader = Importer { session, resolve, dcx };
            if let ControlFlow::Break(d) = loader.visit_program(&program) {
                return Err(d);
            };
            session.finish_parse(id, ParsedKind::Program(program));
        }
        FileKind::Interface => {
            let interface = etac_grammar::interface(&mut p);
            session.finish_parse(id, ParsedKind::Interface(interface));
        }
    }
    Ok(())
}
