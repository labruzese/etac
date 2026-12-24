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
    /// Text shown at `span`.
    primary_label: Option<Box<str>>,
    secondary_labels: Vec<Label>,
    notes: Vec<Box<str>>,
}

/// Points at code related to the diagnostic, away from its own span.
#[derive(Debug, PartialEq, Clone)]
struct Label {
    span: Span,
    message: Box<str>,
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

pub fn build_err_global(message: impl Into<Box<str>>) -> DiagBuilder {
    DiagBuilder::new(Level::Error, message.into(), None, None)
}
/// An error at `at`. `label` is the text shown at that span, `None` marks the span without any text.
pub fn build_err(at: Span, message: impl Into<Box<str>>, label: impl Into<Box<str>>) -> DiagBuilder {
    DiagBuilder::new(Level::Error, message.into(), Some(at), Some(label.into()))
}

pub fn build_warn_global(message: impl Into<Box<str>>) -> DiagBuilder {
    DiagBuilder::new(Level::Warning, message.into(), None, None)
}
/// A warning at `at`. `label` is the text shown at that span, `None` marks the span without any text.
pub fn build_warn(at: Span, message: impl Into<Box<str>>, label: impl Into<Box<str>>) -> DiagBuilder {
    DiagBuilder::new(Level::Warning, message.into(), Some(at), Some(label.into()))
}

impl DiagBuilder {
    fn new(level: Level, message: Box<str>, span: Option<Span>, primary_label: Option<Box<str>>) -> Self {
        Self {
            diagnostic: Box::new(Diag {
                level,
                message,
                span,
                primary_label: primary_label.map(Into::into),
                secondary_labels: Vec::new(),
                notes: Vec::new(),
            }),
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
    pub fn set_message(&mut self, message: impl Into<Box<str>>) {
        self.diagnostic.message = message.into();
    }
    pub fn span_mut(&mut self) -> Option<&mut Span> {
        (&mut self.diagnostic.span).into()
    }
    /// Replaces the text shown at the diagnostic's own span, for callers that know more than whoever built it.
    ///
    /// Panics on a global diagnostic, since it has no span to label.
    pub fn set_primary_label(&mut self, message: impl Into<Box<str>>) {
        assert!(
            self.diagnostic.span.is_some(),
            "a global diagnostic can't have a primary label"
        );
        self.diagnostic.primary_label = Some(message.into());
    }
    /// Adds a secondary label, pointing at other code related to the diagnostic.
    pub fn add_label(mut self, at: Span, message: impl Into<Box<str>>) -> Self {
        self.diagnostic
            .secondary_labels
            .push(Label { span: at, message: message.into() });
        self
    }
    pub fn add_note(mut self, message: impl Into<Box<str>>) -> Self {
        self.diagnostic.notes.push(message.into());
        self
    }
}

impl Default for Diag {
    fn default() -> Self {
        Self {
            level: Level::Error,
            message: "default diagnostic".into(),
            span: None,
            primary_label: None,
            secondary_labels: Default::default(),
            notes: Default::default(),
        }
    }
}
