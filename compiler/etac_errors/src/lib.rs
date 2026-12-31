//! Compiler diagnostics.

mod display;

use std::sync::{
    Mutex,
    atomic::{AtomicUsize, Ordering},
};

use etac_source::Span;

/// Collects diagnostics, which are all written out at once by [`emit`](DiagCtx::emit).
#[derive(Default)]
pub struct DiagCtx {
    diagnostics: Mutex<Vec<Diag>>,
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
    pub fn new() -> Self {
        Self::default()
    }

    /// Has an error been reported so far?
    pub fn has_errors(&self) -> bool {
        self.errc.load(Ordering::Relaxed) > 0
    }

    /// Every diagnostic, in source order.
    pub fn into_diagnostics(self) -> Vec<Diag> {
        let mut diagnostics = self.diagnostics.into_inner().unwrap();
        diagnostics.sort_by_key(|d| d.span.map(|s| s.start));
        diagnostics
    }

    pub fn clone_diagnostics(&self) -> Vec<Diag> {
        let mut diagnostics = self.diagnostics.lock().unwrap().clone();
        diagnostics.sort_by_key(|d| d.span.map(|s| s.start));
        diagnostics
    }
}

impl Diag {
    pub fn message(&self) -> &str {
        &self.message
    }
    /// The code it's about. `None` if it isn't about any in particular.
    pub fn span(&self) -> Option<Span> {
        self.span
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
                primary_label,
                secondary_labels: Vec::new(),
                notes: Vec::new(),
            }),
        }
    }

    pub fn finish(self, into: &DiagCtx) {
        match self.diagnostic.level {
            Level::Error => into.errc.fetch_add(1, Ordering::Relaxed),
            Level::Warning => into.warnc.fetch_add(1, Ordering::Relaxed),
        };

        into.diagnostics.lock().unwrap().push(*self.diagnostic)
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
