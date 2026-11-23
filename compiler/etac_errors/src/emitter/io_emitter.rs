use super::{EmitConfig, make_report, source_cache::SourceCache};
use crate::dcx::Diagnostic;
use etac_source::SourceMap;
use std::io::Write;

pub struct IoEmitter {
    writer: Option<Box<dyn Write + Send>>,
    conf: EmitConfig,
}

impl IoEmitter {
    /// An emitter for standard error, colored if [`stderr_wants_color`].
    pub fn stderr() -> Self {
        Self::with_config(Box::new(std::io::stderr()), EmitConfig::default())
    }
    pub fn sink() -> Self {
        IoEmitter {
            writer: None,
            conf: EmitConfig::default(),
        }
    }
    pub fn with_config(writer: Box<dyn Write + Send>, conf: EmitConfig) -> Self {
        Self {
            writer: Some(writer),
            conf,
        }
    }
}

impl IoEmitter {
    /// Render each of `diags` in turn, looking their spans up in `sm`.
    pub fn emit(&mut self, sm: &SourceMap, diags: impl IntoIterator<Item = Diagnostic>) {
        let Some(writer) = &mut self.writer else { return };
        let mut sources = SourceCache::new(sm);
        for diag in diags {
            let _ = make_report(&diag, sm, self.conf).write(&mut sources, &mut *writer);
            // The renderer hangs notes off the source snippet, and drops them when there is none to show.
            if diag.loc.is_none() && diag.labels.is_empty() {
                for note in &diag.notes {
                    let _ = writeln!(writer, "    Note: {note}");
                }
            }
        }
    }
}

impl std::fmt::Debug for IoEmitter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IoEmitter")
            .field("writer", &"Box<dyn Write>")
            .field("conf", &self.conf)
            .finish()
    }
}
