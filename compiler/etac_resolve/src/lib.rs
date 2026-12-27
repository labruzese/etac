use etac_errors::{DiagBuilder, build_err_global};
use std::path::PathBuf;

pub struct ResolveContext {
    lib_root: PathBuf,
}

impl ResolveContext {
    pub fn new(lib_root: PathBuf) -> Self {
        Self { lib_root }
    }

    /// The canonical path of a source file, and its text.
    pub fn read_source(&self, path_str: &str) -> Result<(PathBuf, Box<str>), DiagBuilder> {
        let real_path = std::fs::canonicalize(path_str)
            .map_err(|io| build_err_global(format!("can not read source `{path_str}`: {}", io)))?;

        let source_string = std::fs::read_to_string(&real_path)
            .map_err(|io| build_err_global(format!("can not read source `{path_str}`: {}", io)))?;

        Ok((real_path, source_string.into_boxed_str()))
    }

    pub fn canonicalize_lib(&self, path_str: &str) -> PathBuf {
        // an absolute path replaces the root
        self.lib_root.join(path_str)
    }
}
