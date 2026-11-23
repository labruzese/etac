use super::{DiagBuilder, DiagCtx};
use crate::Level;
#[cfg(debug_assertions)]
use crate::drop_bomb::DropBomb;
use crate::emitter::IoEmitter;
use crate::guarantee::WarningGuaranteed;
use etac_source::{SourceMap, Span};
use std::sync::{Mutex, PoisonError, atomic::Ordering};

impl Default for DiagCtx {
    fn default() -> Self {
        Self::new(IoEmitter::stderr())
    }
}
impl DiagCtx {
    #[must_use]
    pub fn new(emitter: IoEmitter) -> Self {
        Self {
            diagnostics: elsa::sync::FrozenVec::new(),
            emitter: Mutex::new(emitter),
            err_count: 0.into(),
            warn_count: 0.into(),
            #[cfg(debug_assertions)]
            bomb: DropBomb::new("DiagCtx dropped without writing diagnostics to emitter"),
        }
    }

    /// Start building an error at `span`.
    pub fn new_err(&self, span: Span, msg: impl Into<String>) -> DiagBuilder<'_> {
        DiagBuilder::new(self, Level::Error, span, msg)
    }

    /// Start building a location-less error.
    pub fn new_err_unspanned(&self, msg: impl Into<String>) -> DiagBuilder<'_> {
        DiagBuilder::new_unspanned(self, Level::Error, msg)
    }

    /// Start building a warning at `span`.
    pub fn new_warn(&self, span: Span, msg: impl Into<String>) -> DiagBuilder<'_, WarningGuaranteed> {
        DiagBuilder::new(self, Level::Warning, span, msg)
    }

    /// Start building the error for a file that could not be read.
    pub fn new_err_io(&self, path: impl std::fmt::Display, io_err: std::io::Error) -> DiagBuilder<'_> {
        self.new_err_unspanned(format!("cannot read `{path}`: {io_err}"))
    }

    pub fn err_count(&self) -> usize {
        self.err_count.load(Ordering::Acquire)
    }

    pub fn warn_count(&self) -> usize {
        self.warn_count.load(Ordering::Acquire)
    }

    pub fn has_errors(&self) -> bool {
        self.err_count() > 0
    }

    /// Write every diagnostic reported so far to the emitter, in the order they appear in the source.
    pub fn emit_diagnostics(mut self, source_map: &SourceMap) {
        // In source order, whatever order they were reported in: a file's lexical errors are all reported before
        // its syntax errors, and threads report as they go. Spans are offsets into the whole compilation, so this
        // also keeps each file's diagnostics together. Those without a location come first, and the sort is stable,
        // so diagnostics at the same place stay in the order they were reported.
        let mut diagnostics = self.diagnostics.into_vec();
        diagnostics.sort_by_key(|diag| diag.loc.map(|loc| loc.lo));

        let emitter = self.emitter.get_mut().unwrap_or_else(PoisonError::into_inner);
        emitter.emit(source_map, diagnostics.into_iter().map(|diag| *diag));
        #[cfg(debug_assertions)]
        self.bomb.defuse();
    }

    /// deliberately don't emit the diagnostics to emitter
    #[allow(unused_mut)]
    pub fn cancel(mut self) {
        #[cfg(debug_assertions)]
        self.bomb.defuse();
    }
}
