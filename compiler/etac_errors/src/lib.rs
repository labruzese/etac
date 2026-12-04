//! Compiler diagnostics.

mod display;

use elsa::sync::FrozenVec;
use std::{sync::{Mutex, atomic::AtomicUsize}};

use etac_source::Span;

pub struct DiagCtx {
    diagnostics: FrozenVec<Box<Diag>>,
    writer: std::sync::Mutex<Box<dyn std::io::Write>>,
    errc: AtomicUsize,
    warnc: AtomicUsize,
}

pub struct DiagBuilder<'dcx> {
    diag_ctx: &'dcx DiagCtx,
    diagnostic: Box<Diag>,
}

#[derive(Debug)]
pub struct Diag {
    level: Level,
    message: String,
    span: Option<Span>,
    labels: Vec<Label>,
    notes: Vec<String>,
}

#[derive(Debug)]
struct Label {
    message: String,
    kind: LabelKind,
}

#[derive(Debug)]
pub enum LabelKind {
    /// Label about the diagnostic
    Primary,
    /// Label related to the diagnostic
    Secondary(Span),
}

#[derive(Debug)]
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

    pub fn build_err_global(&self, message: String) -> DiagBuilder<'_> {
        self._build_err(None, message)
    }
    pub fn build_err(&self, at: Span, message: String) -> DiagBuilder<'_> {
        self._build_err(Some(at), message)
    }
    fn _build_err(&self, at: Option<Span>, message: String) -> DiagBuilder<'_> {
        DiagBuilder::new(&self, Level::Error, message, at, Vec::new(), Vec::new())
    }

    pub fn build_warn_global(&self, message: String) -> DiagBuilder<'_> {
        self._build_warn(None, message)
    }
    pub fn build_warn(&self, at: Span, message: String) -> DiagBuilder<'_> {
        self._build_warn(Some(at), message)
    }
    fn _build_warn(&self, at: Option<Span>, message: String) -> DiagBuilder<'_> {
        DiagBuilder::new(&self, Level::Warning, message, at, Vec::new(), Vec::new())
    }
}

impl<'dcx> DiagBuilder<'dcx> {
    fn new(
        dcx: &'dcx DiagCtx,
        level: Level,
        message: String,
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
    pub fn set_message(&mut self, message: String) {
        self.diagnostic.message = message;
    }
    pub fn set_loc(&mut self, span: Span) {
        self.diagnostic.span = Some(span);
    }
    pub fn add_label(&mut self, kind: LabelKind, message: String) {
        assert!(self.diagnostic.span.is_some() || matches!(kind, LabelKind::Secondary(_)));

        let label = Label {
            span: match kind {
                LabelKind::Primary => self.diagnostic.span.unwrap(),
                LabelKind::Secondary(span) => span,
            },
            message,
            kind,
        };

        self.diagnostic.labels.push(label);
    }
    pub fn add_note(&mut self, message: String) {
        self.diagnostic.notes.push(message);
    }
}
