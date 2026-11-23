//! The driver for the compiler
use etac_cli::Flags;
use etac_errors::dcx::DiagCtx;
use etac_frontend::{Debugger, Frontend};
use etac_resolve::{File, Resolver};
use etac_session::Session;

pub use crate::status::{CompilationFailure, CompilationSuccess};

mod status;

type CompilationResult = std::result::Result<CompilationSuccess, CompilationFailure>;

pub fn run(flags: &Flags) -> CompilationResult {
    let session = Session::new();
    let dcx = DiagCtx::default();

    let mut resolver = Resolver::new(&flags.source_path, &flags.lib_path);

    let files: Vec<File> = flags
        .source_files
        .iter()
        .filter_map(|path| match resolver.classify_cli(&session.sources(), &dcx, path) {
            Ok(file) => file,
            Err(diag) => {
                let _ = diag.finish();
                None
            }
        })
        .collect();

    {
        // debug info goes to stdout, diagnostics to the dcx's emitter (stderr)
        let debugger = Debugger::new(std::io::stdout(), &session.sources())
            .tokens(flags.dlex)
            .trees(flags.dparse);
        let frontend = Frontend::new(&session.sources(), &session.interner(), &dcx, debugger);

        let mut programs = Vec::new();
        for file in files {
            match file {
                File::Program(id) => programs.push((id, frontend.program(id))),
                // nothing uses an interface named on the command line, it only gets checked
                File::Interface(id) => {
                    let _ = frontend.interface(id);
                }
            }
        }

        // TODO: resolve each program's `use`s here, with `&mut resolver` and `&frontend`, into a table of the
        // interfaces they name (reporting the ones that can't be found). The passes after this then follow a `use`
        // by looking it up there, from `Visitor::visit_nested_interface`, without doing any I/O or reporting
        // themselves.
    }

    let result = match dcx.has_errors() {
        true => Err((&dcx).into()),
        false => Ok((&dcx).into()),
    };

    dcx.emit_diagnostics(&session.sources());
    result
}
