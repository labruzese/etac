use etac_source::{FileId, SourceMap};
use std::collections::HashMap;
use std::sync::Arc;

/// A span as the renderer wants it: the file, and a range of offsets into it.
pub type RenderSpan = (FileId, std::ops::Range<usize>);

/// The renderer's view of a [`SourceMap`]. It keeps the renderer's own line index of each file it shows, for as long
/// as one batch of diagnostics takes to write.
pub struct SourceCache<'sm> {
    sm: &'sm SourceMap,
    indexed: HashMap<FileId, ariadne::Source<Arc<str>>>,
}

impl<'sm> SourceCache<'sm> {
    pub fn new(sm: &'sm SourceMap) -> Self {
        SourceCache {
            sm,
            indexed: HashMap::new(),
        }
    }
}

impl ariadne::Cache<FileId> for SourceCache<'_> {
    type Storage = Arc<str>;

    fn fetch(&mut self, id: &FileId) -> Result<&ariadne::Source<Self::Storage>, impl std::fmt::Debug> {
        let sm = self.sm;
        Ok::<_, std::convert::Infallible>(
            self.indexed
                .entry(*id)
                .or_insert_with(|| ariadne::Source::from(sm.get_source(*id).source.clone())),
        )
    }

    fn display<'a>(&self, id: &'a FileId) -> Option<impl std::fmt::Display + 'a> {
        Some(self.sm.get_source(*id).name.clone())
    }
}
