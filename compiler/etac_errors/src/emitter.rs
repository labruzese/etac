use crate::Level;
use crate::dcx::{Diagnostic, LabelKind};
use ariadne::{Report, ReportKind};
use etac_source::{FileId, SourceMap};
mod emit_config;
mod io_emitter;
mod source_cache;
pub use emit_config::EmitConfig;
pub use io_emitter::IoEmitter;

// core logic that any emitter uses to make a report
fn make_report(
    diag: &Diagnostic,
    sm: &SourceMap,
    conf: EmitConfig,
) -> ariadne::Report<'static, source_cache::RenderSpan> {
    let kind = match diag.level {
        Level::Error => ReportKind::Error,
        Level::Warning => ReportKind::Warning,
    };

    // The renderer wants a position for the report itself. A diagnostic without a location takes it from its first
    // label, and one with no labels either shows no source at all, so the placeholder is never looked up.
    let position = diag
        .loc
        .or_else(|| diag.labels.first().map(|label| label.span))
        .map_or((FileId::DUMMY, 0..0), |span| sm.local_span(span));

    let mut report = Report::build(kind, position)
        .with_config(conf.renderer())
        .with_message(&diag.message);
    for note in &diag.notes {
        report = report.with_note(note);
    }
    for label in &diag.labels {
        let color = match label.kind {
            LabelKind::Primary => ariadne::Color::Red,
            LabelKind::Secondary => ariadne::Color::Yellow,
        };
        report = report.with_label(
            ariadne::Label::new(sm.local_span(label.span))
                .with_message(&label.message)
                .with_color(color),
        );
    }
    // The renderer only shows where a report is if a label points there. A diagnostic that has a location but was
    // given no primary label still has to say where it is, so mark the spot without a message.
    if let Some(loc) = diag.loc
        && !diag.labels.iter().any(|label| label.kind == LabelKind::Primary)
    {
        report = report.with_label(ariadne::Label::new(sm.local_span(loc)).with_color(ariadne::Color::Red));
    }
    report.finish()
}
