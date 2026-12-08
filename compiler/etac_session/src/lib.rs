use etac_intern::{Interner, ResolverImpl};
use etac_source::SourceMap;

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
}

pub struct Typck {
    resolver: ResolverImpl,
}

impl Default for Session<Parse> {
    fn default() -> Self {
        Self {
            source_map: SourceMap::new(),
            state: Parse {
                interner: Interner::new(),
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

    pub fn into_typck(self) -> Session<Typck> {
        Session {
            source_map: self.source_map,
            state: Typck {
                resolver: self.state.interner.into_resolver(),
            },
        }
    }
}

impl Session<Typck> {
    pub fn resolver(&self) -> &ResolverImpl {
        &self.state.resolver
    }
}
