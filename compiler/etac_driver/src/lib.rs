//! Runs the phases of the compiler over the files it's given.

use etac_ast::{AstNode, visit::Visitor};
use etac_errors::{DiagBuilder, DiagCtx, build_err, build_err_global};
use etac_lexer::Lexer;
use etac_parse::{Parse, Parsed, ParsedInterface, ParsedProgram, Parser};
use etac_resolve::ResolveContext;
use etac_session::Session;
use etac_source::FileId;
use etac_typck::Typck;
use std::{
    io::{self, Write},
    ops::ControlFlow,
    path::{Path, PathBuf},
};

pub struct Config {
    /// Where to find interface files.
    pub lib_root: PathBuf,
    pub files: Vec<PathBuf>,
}

#[derive(Clone, Copy)]
enum FileKind {
    Program,
    Interface,
}

impl FileKind {
    fn of(path: &Path) -> Result<Self, DiagBuilder> {
        match path.extension().and_then(|ext| ext.to_str()) {
            Some("eta") => Ok(Self::Program),
            Some("eti") => Ok(Self::Interface),
            _ => Err(build_err_global(format!(
                "unknown kind of source file `{}`: expected `.eta` or `.eti`",
                path.display()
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

    for path in &files {
        if let Err(d) = parse_file(&session, &resolve, &dcx, path) {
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
    imports: Vec<FileId>,
}
impl<'a> Importer<'a> {
    fn new(session: &'a Session<Parse>, resolve: &'a ResolveContext, dcx: &'a DiagCtx) -> Self {
        Self { session, resolve, dcx, imports: Vec::new() }
    }
    fn finish(self) -> Box<[FileId]> {
        self.imports.into_boxed_slice()
    }
}

impl<'a> Visitor<'a> for Importer<'a> {
    type Break = DiagBuilder;

    fn visit_use(&mut self, node: &'a etac_ast::Use) -> ControlFlow<DiagBuilder> {
        use ControlFlow::{Break, Continue};
        let etac_ast::Use { node: _, interface } = node;
        let mut name = PathBuf::from(self.session.interner().resolve(&interface.sym));
        name.add_extension("eti");
        let path = self.resolve.canonicalize_lib(&name);
        match std::fs::exists(&path) {
            Ok(true) => (),
            Ok(false) => {
                return ControlFlow::Break(
                    build_err(
                        node.span(),
                        format!("can not find interface `{}`", path.display()),
                        "there is no file for this",
                    )
                    .add_note(format!("looked for `{}`", path.display()))
                    .add_note("`--libpath` sets where to look for interfaces"),
                );
            }
            Err(io) => {
                return ControlFlow::Break(
                    build_err(
                        node.span(),
                        format!("can not read interface `{}`", name.display()),
                        io.to_string(),
                    )
                    .add_note(format!("it's in `{}`", path.display())),
                );
            }
        }

        let fid = parse_file(self.session, self.resolve, self.dcx, &path).map_or_else(Break, Continue)?;
        self.imports.push(fid);
        ControlFlow::Continue(())
    }
}

/// `Err` means the file couldn't be loaded. Errors inside of it are reported to `dcx`.
fn parse_file(
    session: &Session<Parse>,
    resolve: &ResolveContext,
    dcx: &DiagCtx,
    path: &Path,
) -> Result<FileId, DiagBuilder> {
    let kind = FileKind::of(path)?;
    let (path, source) = resolve.read_source(path)?;

    let source_map = session.source_map();
    // the same file can be named twice, but its errors should only be reported once
    if let Some(fid) = source_map.get_fileid(&path) {
        return Ok(fid);
    }
    let id = source_map.add_file(path.into(), source);
    let file = source_map.get_file(id).expect("file was just added");

    let toks = Lexer::new(file, session.interner()).lex(dcx);
    let mut p = Parser::new(dcx, session.node_ids(), toks);

    match kind {
        FileKind::Program => {
            let program = etac_grammar::program(&mut p);
            let mut loader = Importer::new(session, resolve, dcx);
            if let ControlFlow::Break(d) = loader.visit_program(&program) {
                return Err(d);
            };
            let imports = loader.finish();
            let parsed = ParsedProgram { file_id: id, tree: program, imports };
            session.finish_parse(Parsed::Program(parsed));
        }
        FileKind::Interface => {
            let interface = etac_grammar::interface(&mut p);
            let parsed = ParsedInterface { file_id: id, tree: interface };
            session.finish_parse(Parsed::Interface(parsed));
        }
    }
    Ok(id)
}
