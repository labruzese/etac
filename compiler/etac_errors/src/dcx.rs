#[cfg(debug_assertions)]
use crate::drop_bomb::DropBomb;
use crate::{
    Level,
    emitter::IoEmitter,
    guarantee::{EmissionGuarantee, ErrorGuaranteed},
};
use etac_source::Span;
use std::{
    marker::PhantomData,
    sync::{Mutex, atomic::AtomicUsize},
};
mod builder;
mod context;

/// What a [`Label`] is for. How each kind looks is up to the emitter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LabelKind {
    /// Points at the diagnostic's own span: what went wrong.
    Primary,
    /// Points somewhere else that helps explain it.
    Secondary,
}

#[derive(Debug)]
pub struct Label {
    pub span: Span,
    pub message: String,
    pub kind: LabelKind,
}

#[derive(Debug)]
pub struct Diagnostic {
    pub level: Level,
    pub message: String,
    pub loc: Option<Span>,
    pub labels: Vec<Label>,
    pub notes: Vec<String>,
}

/// Collects the diagnostics of a compilation, and writes them out at the end.
///
/// Reporting goes through `&self` and the context is `Send + Sync`, so every thread of a compilation reports to the
/// same one.
pub struct DiagCtx {
    diagnostics: elsa::sync::FrozenVec<Box<Diagnostic>>,
    emitter: Mutex<IoEmitter>,
    err_count: AtomicUsize,
    warn_count: AtomicUsize,
    #[cfg(debug_assertions)]
    bomb: DropBomb,
}

/// A diagnostic under construction, knowing its [`DiagCtx`].
///
/// [`Drop`] bomb will panic in debug mode if dropped without [`finish`](DiagBuilder::finish) or
/// [`cancel`](DiagBuilder::cancel).
#[must_use = "a diagnostic is not reported until you `.finish()` it (or `.cancel()` it)"]
pub struct DiagBuilder<'dcx, G: EmissionGuarantee = ErrorGuaranteed> {
    pub(crate) dcx: &'dcx DiagCtx,
    diagnostic: Box<Diagnostic>,
    /// What [`finish`](Self::finish) returns: proof of an error if this is one, and nothing if it is a warning.
    guarantee: PhantomData<G>,
    #[cfg(debug_assertions)]
    bomb: DropBomb,
}

const fn assert_send_sync<T: Send + Sync>() {}
const _: () = assert_send_sync::<DiagCtx>();
const _: () = assert_send_sync::<DiagBuilder<'static>>();
