use etac_errors::{DiagBuilder, build_err_global};
use std::path::PathBuf;

pub struct ResolveContext {
    source_root: PathBuf,
    lib_root: PathBuf,
}

impl ResolveContext {
    pub fn new(source_root: PathBuf, lib_root: PathBuf) -> Self {
        Self { source_root, lib_root }
    }

    /// The canonical path of a source file, and its text.
    pub fn read_source(&self, path_str: &str) -> Result<(PathBuf, Box<str>), DiagBuilder> {
        let path = self.canonicalize_source(path_str);

        let real_path = std::fs::canonicalize(path)
            .map_err(|io| build_err_global(format!("can not read source `{path_str}`: {}", io.to_string())))?;

        let source_string = std::fs::read_to_string(&real_path)
            .map_err(|io| build_err_global(format!("can not read source `{path_str}`: {}", io.to_string())))?;

        Ok((real_path, source_string.into_boxed_str()))
    }

    pub fn canonicalize_source<'dcx>(&self, path_str: &str) -> PathBuf {
        // an absolute path replaces the root
        self.source_root.join(path_str)
    }

    pub fn canonicalize_lib<'dcx>(&self, path_str: &str) -> PathBuf {
        // an absolute path replaces the root
        self.lib_root.join(path_str)
    }
}
