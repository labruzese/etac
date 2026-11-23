use super::{DiagBuilder, DiagCtx, Diagnostic, Label, LabelKind};

use crate::Level;
#[cfg(debug_assertions)]
use crate::drop_bomb::DropBomb;
use crate::guarantee::{EmissionGuarantee, Recorded};

use etac_source::Span;

use std::marker::PhantomData;
use std::sync::atomic::Ordering;

impl<'dcx, G: EmissionGuarantee> DiagBuilder<'dcx, G> {
    /// Create a new diagnostic at a location with a message.
    pub(super) fn new(dcx: &'dcx DiagCtx, level: Level, span: Span, message: impl Into<String>) -> Self {
        Self {
            dcx,
            guarantee: PhantomData,
            diagnostic: Box::new(Diagnostic {
                level,
                message: message.into(),
                labels: Vec::new(),
                loc: Some(span),
                notes: Vec::new(),
            }),
            #[cfg(debug_assertions)]
            bomb: DropBomb::new("Diag dropped without writing diagnostic to context"),
        }
    }

    /// Create a new diagnostic that doesn't have a location
    pub(super) fn new_unspanned(dcx: &'dcx DiagCtx, level: Level, message: impl Into<String>) -> Self {
        Self {
            dcx,
            guarantee: PhantomData,
            diagnostic: Box::new(Diagnostic {
                level,
                message: message.into(),
                labels: Vec::new(),
                loc: None,
                notes: Vec::new(),
            }),
            #[cfg(debug_assertions)]
            bomb: DropBomb::new("Diag dropped without writing diagnostic to context"),
        }
    }

    /// Point the primary label at the diagnostic's own span.
    pub fn with_message(mut self, msg: impl Into<String>) -> Self {
        self.diagnostic.labels.push(Label {
            span: self
                .diagnostic
                .loc
                .unwrap_or_else(|| panic!("can not add primary label to a diagnostic without a location")),
            message: msg.into(),
            kind: LabelKind::Primary,
        });
        self
    }

    /// Add a secondary label at another span. This works on a diagnostic without a location of its own, too.
    pub fn with_label(mut self, span: Span, msg: impl Into<String>) -> Self {
        self.diagnostic.labels.push(Label {
            span,
            message: msg.into(),
            kind: LabelKind::Secondary,
        });
        self
    }

    /// Add a note, shown after the source snippet. A diagnostic can have several; they are shown in the order they
    /// were added.
    pub fn with_note(mut self, note: impl Into<String>) -> Self {
        self.diagnostic.notes.push(note.into());
        self
    }

    /// Report a fully-built diagnostic.
    pub fn finish(#[allow(unused_mut)] mut self) -> G {
        let level = self.diagnostic.level;
        match level {
            Level::Error => self.dcx.err_count.fetch_add(1, Ordering::Release),
            Level::Warning => self.dcx.warn_count.fetch_add(1, Ordering::Release),
        };

        #[cfg(debug_assertions)]
        self.bomb.defuse();

        self.dcx.diagnostics.push(self.diagnostic);
        G::emitted(Recorded)
    }

    /// Throw the diagnostic away deliberately (drop without panic in debug mode)
    pub fn cancel(#[allow(unused_mut)] mut self) {
        #[cfg(debug_assertions)]
        self.bomb.defuse();
    }
}
