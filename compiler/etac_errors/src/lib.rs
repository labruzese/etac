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

#[derive(Debug, Clone, PartialEq, Default)]
pub struct DiagBuilder {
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
}

pub fn build_err_global(message: Box<str>) -> DiagBuilder {
    _build_err(None, message)
}
pub fn build_err(at: Span, message: Box<str>) -> DiagBuilder {
    _build_err(Some(at), message)
}
fn _build_err(at: Option<Span>, message: Box<str>) -> DiagBuilder {
    DiagBuilder::new(Level::Error, message, at, Vec::new(), Vec::new())
}

pub fn build_warn_global(message: Box<str>) -> DiagBuilder {
    _build_warn(None, message)
}
pub fn build_warn(at: Span, message: Box<str>) -> DiagBuilder {
    _build_warn(Some(at), message)
}
fn _build_warn(at: Option<Span>, message: Box<str>) -> DiagBuilder {
    DiagBuilder::new(Level::Warning, message, at, Vec::new(), Vec::new())
}

impl DiagBuilder {
    fn new(level: Level, message: Box<str>, span: Option<Span>, labels: Vec<Label>, notes: Vec<String>) -> Self {
        Self {
            diagnostic: Box::new(Diag { level, message, span, labels, notes }),
        }
    }

    pub fn finish<'dcx>(self, into: &'dcx DiagCtx) {
        match self.diagnostic.level {
            Level::Error => into.errc.fetch_add(1, std::sync::atomic::Ordering::Release),
            Level::Warning => into.warnc.fetch_add(1, std::sync::atomic::Ordering::Release),
        };

        into.diagnostics.push(self.diagnostic)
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

impl Default for Diag {
    fn default() -> Self {
        Self {
            level: Level::Error,
            message: "default diagnostic".into(),
            span: None,
            labels: Default::default(),
            notes: Default::default(),
        }
    }
}
