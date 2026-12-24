use std::{collections::HashMap, ffi::OsStr, io::IsTerminal, ops::Range};

use crate::{Diag, DiagCtx, Level};
use ariadne::{Config, Report, ReportKind};
use etac_source::{FileId, SourceMap};

fn make_report(
    source_map: &SourceMap,
    diag: &Diag,
    color: bool,
    compact: bool,
) -> ariadne::Report<'static, (FileId, Range<usize>)> {
    let kind = match diag.level {
        Level::Error => ReportKind::Error,
        Level::Warning => ReportKind::Warning,
    };

    let span = diag.span.unwrap_or_default();
    let (file_id, span) = source_map.localize_span(span);
    let span = span.start as usize..span.end as usize;

    let mut report = Report::build(kind, (file_id, span.clone()))
        .with_config(Config::new().with_color(color).with_compact(compact))
        .with_message(&diag.message);

    for note in &diag.notes {
        report = report.with_note(note);
    }

    // a diagnostic with a span always points at it, even without any text to show there
    if diag.span.is_some() {
        let mut label = ariadne::Label::new((file_id, span)).with_color(ariadne::Color::Red);
        if let Some(message) = &diag.primary_label {
            label = label.with_message(message);
        }
        report = report.with_label(label);
    }

    for label in &diag.secondary_labels {
        let (file_id, span) = source_map.localize_span(label.span);
        let span = span.start as usize..span.end as usize;
        report = report.with_label(
            ariadne::Label::new((file_id, span))
                .with_message(&label.message)
                .with_color(ariadne::Color::Yellow),
        );
    }

    report.finish()
}

pub fn stderr_wants_color() -> bool {
    std::io::stderr().is_terminal() && std::env::var_os("NO_COLOR").as_deref().is_none_or(OsStr::is_empty)
}

struct DiagCache<'sm> {
    map: &'sm SourceMap,
    sources: HashMap<FileId, ariadne::Source<&'sm str>>,
}

impl<'sm> DiagCache<'sm> {
    pub fn new(map: &'sm SourceMap) -> Self {
        Self {
            map,
            sources: HashMap::new(),
        }
    }
}

impl<'sm> ariadne::Cache<FileId> for DiagCache<'sm> {
    type Storage = &'sm str;

    fn fetch(&mut self, id: &FileId) -> Result<&ariadne::Source<&'sm str>, impl std::fmt::Debug> {
        let file = self.map.get_file(*id).ok_or_else(|| format!("unknown file id {id}"))?;
        Ok::<_, String>(
            self.sources
                .entry(*id)
                .or_insert_with(|| ariadne::Source::from(&*file.source)),
        )
    }

    fn display<'a>(&self, id: &'a FileId) -> Option<impl std::fmt::Display + 'a> {
        // ariadne is dumb and ties the lifetime to FileId and ours is tied to 'self so we're just cloning for now
        self.map.get_file(*id).map(|f| f.path.display().to_string())
    }
}

impl DiagCtx {
    /// Write out every diagnostic, in source order.
    pub fn emit(&mut self, source_map: &SourceMap) {
        self.emit_with_options(source_map, stderr_wants_color(), false)
    }
    pub fn emit_with_options(&mut self, source_map: &SourceMap, color: bool, compact: bool) {
        let mut cache = DiagCache::new(source_map);
        let mut writer = self.writer.lock().unwrap();
        let mut diagnostics: Vec<&Diag> = self.diagnostics.iter().collect();
        diagnostics.sort_by_key(|d| d.span.map(|s| s.start));
        for diag in diagnostics {
            let _ = make_report(source_map, diag, color, compact).write(&mut cache, &mut *writer);
        }
    }
}
