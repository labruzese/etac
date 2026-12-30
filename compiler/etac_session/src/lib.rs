use etac_ast::NodeIdGen;
use etac_intern::{Interner, ResolverImpl};
use etac_source::{FileId, SourceMap};
use std::sync::Mutex;

mod sealed {
    pub trait Sealed {}
}

pub trait State: sealed::Sealed + Send + Sync {}

impl sealed::Sealed for Parse {}
impl sealed::Sealed for Typck {}
impl State for Parse {}
impl State for Typck {}

pub struct Session<S: State = Parse> {
    state: S,
    source_map: SourceMap,
}

/// The syntax tree of one file.
pub struct Parsed {
    pub file_id: FileId,
    pub kind: ParsedKind,
}

pub enum ParsedKind {
    Program(etac_ast::Program),
    Interface(etac_ast::Interface),
}

pub struct Parse {
    interner: Interner,
    node_ids: NodeIdGen,
    /// In the order files finished parsing, which isn't necessarily the order of their ids.
    parsed: Mutex<Vec<Parsed>>,
}

pub struct Typck {
    resolver: ResolverImpl,
    /// Indexed by [`FileId`].
    parsed: Box<[Parsed]>,
}

impl Default for Session<Parse> {
    fn default() -> Self {
        Self {
            source_map: SourceMap::new(),
            state: Parse {
                interner: Interner::new(),
                node_ids: NodeIdGen::default(),
                parsed: Mutex::default(),
            },
        }
    }
}

impl<S: State> Session<S> {
    pub fn source_map(&self) -> &SourceMap {
        &self.source_map
    }
}

impl Session<Parse> {
    pub fn interner(&self) -> &Interner {
        &self.state.interner
    }
    pub fn node_ids(&self) -> &NodeIdGen {
        &self.state.node_ids
    }

    /// Stores the tree of a file. Must be called exactly once for every file in the source map.
    pub fn finish_parse(&self, file_id: FileId, kind: ParsedKind) {
        self.state.parsed.lock().unwrap().push(Parsed { file_id, kind });
    }

    /// Panics if a file in the source map doesn't have exactly one tree.
    pub fn into_typck(self) -> Session<Typck> {
        let mut parsed = self.state.parsed.into_inner().unwrap();
        parsed.sort_unstable_by_key(|p| p.file_id);
        assert!(
            parsed
                .iter()
                .map(|p| p.file_id.index())
                .eq(0..self.source_map.file_count()),
            "every source file must be parsed exactly once"
        );

        Session {
            source_map: self.source_map,
            state: Typck {
                resolver: self.state.interner.into_resolver(),
                parsed: parsed.into_boxed_slice(),
            },
        }
    }
}

impl Session<Typck> {
    pub fn resolver(&self) -> &ResolverImpl {
        &self.state.resolver
    }

    pub fn parsed(&self, id: FileId) -> &ParsedKind {
        &self.state.parsed[id.index()].kind
    }

    /// Every file, in order of its id.
    pub fn parsed_files(&self) -> &[Parsed] {
        &self.state.parsed
    }
}
