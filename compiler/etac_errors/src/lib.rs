//! Compiler diagnostics.

mod display;

use elsa::sync::FrozenVec;
use std::sync::{Mutex, atomic::AtomicUsize};

use etac_source::Span;

pub struct DiagCtx {
    diagnostics: FrozenVec<Box<Diag>>,
    writer: std::sync::Mutex<Box<dyn std::io::Write>>,
    errc: AtomicUsize,
    warnc: AtomicUsize,
}

#[derive(Clone)]
pub struct DiagBuilder<'dcx> {
    diag_ctx: &'dcx DiagCtx,
    diagnostic: Box<Diag>,
}

#[derive(Debug, PartialEq, Clone)]
pub struct Diag {
    level: Level,
    message: Box<str>,
    span: Option<Span>,
    labels: Vec<Label>,
    notes: Vec<String>,
}

#[derive(Debug, PartialEq, Clone)]
struct Label {
    message: String,
    kind: LabelKind,
}

#[derive(Debug, PartialEq, Clone)]
pub enum LabelKind {
    /// Label about the diagnostic
    Primary,
    /// Label related to the diagnostic
    Secondary(Span),
}

#[derive(Debug, PartialEq, Clone)]
pub enum Level {
    Error,
    Warning,
}

impl DiagCtx {
    pub fn new(writer: Box<dyn std::io::Write + Send>) -> Self {
        Self {
            diagnostics: FrozenVec::new(),
            writer: Mutex::new(writer),
            errc: 0.into(),
            warnc: 0.into(),
        }
    }

    pub fn build_err_global(&self, message: Box<str>) -> DiagBuilder<'_> {
        self._build_err(None, message)
    }
    pub fn build_err(&self, at: Span, message: Box<str>) -> DiagBuilder<'_> {
        self._build_err(Some(at), message)
    }
    fn _build_err(&self, at: Option<Span>, message: Box<str>) -> DiagBuilder<'_> {
        DiagBuilder::new(&self, Level::Error, message, at, Vec::new(), Vec::new())
    }

    pub fn build_warn_global(&self, message: Box<str>) -> DiagBuilder<'_> {
        self._build_warn(None, message)
    }
    pub fn build_warn(&self, at: Span, message: Box<str>) -> DiagBuilder<'_> {
        self._build_warn(Some(at), message)
    }
    fn _build_warn(&self, at: Option<Span>, message: Box<str>) -> DiagBuilder<'_> {
        DiagBuilder::new(&self, Level::Warning, message, at, Vec::new(), Vec::new())
    }
}

impl<'dcx> DiagBuilder<'dcx> {
    fn new(
        dcx: &'dcx DiagCtx,
        level: Level,
        message: Box<str>,
        span: Option<Span>,
        labels: Vec<Label>,
        notes: Vec<String>,
    ) -> Self {
        Self {
            diag_ctx: dcx,
            diagnostic: Box::new(Diag {
                level,
                message,
                span,
                labels,
                notes,
            }),
        }
    }

    pub fn finish(self) {
        match self.diagnostic.level {
            Level::Error => self.diag_ctx.errc.fetch_add(1, std::sync::atomic::Ordering::Release),
            Level::Warning => self.diag_ctx.warnc.fetch_add(1, std::sync::atomic::Ordering::Release),
        };

        self.diag_ctx.diagnostics.push(self.diagnostic)
    }

    pub fn set_level(&mut self, level: Level) {
        self.diagnostic.level = level;
    }
    pub fn set_message(&mut self, message: Box<str>) {
        self.diagnostic.message = message;
    }
    pub fn span_mut(&mut self) -> Option<&mut Span> {
        (&mut self.diagnostic.span).into()
    }
    pub fn add_label(mut self, kind: LabelKind, message: String) -> Self {
        assert!(self.diagnostic.span.is_some() || matches!(kind, LabelKind::Secondary(_)));

        let label = Label { message, kind };

        self.diagnostic.labels.push(label);
        self
    }
    pub fn add_note(mut self, message: String) -> Self {
        self.diagnostic.notes.push(message);
        self
    }
}

impl<'dcx> std::fmt::Debug for DiagBuilder<'dcx> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DiagBuilder")
            .field("diagnostic", &self.diagnostic)
            .finish()
    }
}
impl<'dcx> PartialEq for DiagBuilder<'dcx> {
    fn eq(&self, other: &Self) -> bool {
        self.diagnostic == other.diagnostic
    }
}

#[doc(hidden)]
impl<'dcx> Default for DiagBuilder<'dcx> {
    fn default() -> Self {
        unimplemented!("this should never be called")
    }
}
