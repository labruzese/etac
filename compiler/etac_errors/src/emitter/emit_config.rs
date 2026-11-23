use std::ffi::OsStr;
use std::io::IsTerminal;

/// Whether what is written to standard error should be colored
///
/// only when it is a terminal, where the escape codes are colors and not noise in a log file, and the user has not
/// asked for no color by setting [`NO_COLOR`].
///
/// [`NO_COLOR`]: https://no-color.org
pub fn stderr_wants_color() -> bool {
    std::io::stderr().is_terminal() && std::env::var_os("NO_COLOR").as_deref().is_none_or(OsStr::is_empty)
}

/// How diagnostics are rendered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EmitConfig {
    color: bool,
    compact: bool,
}

impl EmitConfig {
    /// Colored, not compact.
    pub const fn new() -> Self {
        EmitConfig {
            color: true,
            compact: false,
        }
    }

    /// Whether to color the output with ANSI escape codes.
    #[must_use]
    pub const fn with_color(mut self, color: bool) -> Self {
        self.color = color;
        self
    }

    /// Whether to leave out the blank lines that pad a report.
    #[must_use]
    pub const fn with_compact(mut self, compact: bool) -> Self {
        self.compact = compact;
        self
    }

    // Make a renderer from this config
    pub(super) fn renderer(self) -> ariadne::Config {
        // spans are byte offsets
        ariadne::Config::new()
            .with_color(self.color)
            .with_compact(self.compact)
            .with_index_type(ariadne::IndexType::Byte)
    }
}

impl Default for EmitConfig {
    fn default() -> Self {
        EmitConfig::new().with_color(stderr_wants_color())
    }
}
