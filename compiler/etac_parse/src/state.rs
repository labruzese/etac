use etac_ast::{Interface, NodeIdGen, Program};
use etac_intern::{Interner, ResolverImpl};
use etac_source::{FileId, SourceMap};
use std::sync::Mutex;

/// The state of a session while files are being parsed.
#[derive(Default)]
pub struct Parse {
    interner: Interner,
    node_ids: NodeIdGen,
    /// In the order files finished parsing, which isn't necessarily the order of their ids.
    parsed: Mutex<Vec<Parsed>>,
}

/// The syntax tree of one file.
pub struct Parsed {
    pub file_id: FileId,
    pub kind: ParsedKind,
}

pub enum ParsedKind {
    Program(Program),
    Interface(Interface),
}

impl Parse {
    pub fn interner(&self) -> &Interner {
        &self.interner
    }
    pub fn node_ids(&self) -> &NodeIdGen {
        &self.node_ids
    }

    /// Stores the tree of a file. Must be called exactly once for every file in the source map.
    pub fn finish_parse(&self, file_id: FileId, kind: ParsedKind) {
        self.parsed.lock().unwrap().push(Parsed { file_id, kind });
    }

    /// The names in every file, and the trees indexed by [`FileId`].
    ///
    /// Panics if a file in `source_map` doesn't have exactly one tree.
    pub fn finish(self, source_map: &SourceMap) -> (ResolverImpl, Box<[Parsed]>) {
        let mut parsed = self.parsed.into_inner().unwrap();
        parsed.sort_unstable_by_key(|p| p.file_id);
        assert!(
            parsed.iter().map(|p| p.file_id.index()).eq(0..source_map.file_count()),
            "every source file must be parsed exactly once"
        );
        (self.interner.into_resolver(), parsed.into_boxed_slice())
    }
}
