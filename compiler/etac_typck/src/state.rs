use etac_intern::ResolverImpl;
use etac_parse::{Parse, Parsed, ParsedKind};
use etac_source::{FileId, SourceMap};

/// The state of a session after everything is parsed.
pub struct Typck {
    resolver: ResolverImpl,
    /// Indexed by [`FileId`].
    parsed: Box<[Parsed]>,
}

impl Typck {
    /// Panics if a file in `source_map` doesn't have exactly one tree.
    pub fn new(parse: Parse, source_map: &SourceMap) -> Self {
        let (resolver, parsed) = parse.finish(source_map);
        Self { resolver, parsed }
    }

    pub fn resolver(&self) -> &ResolverImpl {
        &self.resolver
    }

    pub fn parsed(&self, id: FileId) -> &ParsedKind {
        &self.parsed[id.index()].kind
    }

    /// Every file, in order of its id.
    pub fn parsed_files(&self) -> &[Parsed] {
        &self.parsed
    }
}
