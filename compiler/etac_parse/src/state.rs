use etac_ast::{Interface, Program};
use etac_intern::{Interner, ResolverImpl};
use etac_source::{FileId, SourceMap};
use std::sync::Mutex;

/// The state of a session while files are being parsed.
#[derive(Default)]
pub struct Parsing {
    interner: Interner,
    /// In the order files finished parsing, which isn't necessarily the order of their ids.
    parsed: Mutex<Vec<ParsedFile>>,
}

/// The state of a session after everything is parsed.
pub struct Parsed {
    resolver: ResolverImpl,
    /// Indexed by [`FileId`].
    parsed: Box<[ParsedFile]>,
}

pub struct ParsedProgram {
    pub file_id: FileId,
    pub tree: Program,
    pub imports: Box<[FileId]>,
}

pub struct ParsedInterface {
    pub file_id: FileId,
    pub tree: Interface,
}

pub enum ParsedFile {
    Program(ParsedProgram),
    Interface(ParsedInterface),
}

impl ParsedFile {
    fn file_id(&self) -> FileId {
        match self {
            ParsedFile::Program(parsed_program) => parsed_program.file_id,
            ParsedFile::Interface(parsed_interface) => parsed_interface.file_id,
        }
    }
}

impl Parsing {
    pub fn interner(&self) -> &Interner {
        &self.interner
    }

    /// Stores the tree of a file. Must be called exactly once for every file in the source map.
    pub fn finish_parse(&self, parsed: ParsedFile) {
        self.parsed.lock().unwrap().push(parsed);
    }

    /// Move on to the next phase, once every file is parsed.
    ///
    /// Panics if a file in `source_map` doesn't have exactly one tree.
    pub fn finish(self, source_map: &SourceMap) -> Parsed {
        let mut parsed = self.parsed.into_inner().unwrap();
        parsed.sort_unstable_by_key(|p| p.file_id());
        assert!(
            parsed
                .iter()
                .map(|p| p.file_id().index())
                .eq(0..source_map.file_count()),
            "every source file must be parsed exactly once"
        );
        Parsed {
            resolver: self.interner.into_resolver(),
            parsed: parsed.into_boxed_slice(),
        }
    }
}

impl Parsed {
    pub fn resolver(&self) -> &ResolverImpl {
        &self.resolver
    }

    pub fn parsed_file(&self, id: FileId) -> &ParsedFile {
        &self.parsed[id.index()]
    }

    /// Every file, in order of its id.
    pub fn parsed_files(&self) -> &[ParsedFile] {
        &self.parsed
    }
}
