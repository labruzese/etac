use etac_ast::NodeIdGen;
use etac_intern::{Interner, ResolverImpl};
use etac_source::SourceMap;
use etac_typck::Checker;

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

pub struct Parse {
    interner: Interner,
    node_ids: NodeIdGen,
}

pub struct Typck {
    resolver: ResolverImpl,
    checkers: Box<[Checker]>,
}

impl Default for Session<Parse> {
    fn default() -> Self {
        Self {
            source_map: SourceMap::new(),
            state: Parse { interner: Interner::new(), node_ids: NodeIdGen::default() },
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

    pub fn into_typck(self) -> Session<Typck> {
        let fc = self.source_map.file_count();
        Session {
            source_map: self.source_map,
            state: Typck { 
                resolver: self.state.interner.into_resolver(),
                checkers: Vec::with_capacity(fc).into_boxed_slice(),
            },
        }
    }
}

impl Session<Typck> {
    pub fn resolver(&self) -> &ResolverImpl {
        &self.state.resolver
    }
}
