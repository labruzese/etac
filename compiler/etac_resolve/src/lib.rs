use etac_errors::{DiagBuilder, DiagCtx};
use std::path::{Path, PathBuf};

pub struct ResolveContext {
    source_root: PathBuf,
    lib_root: PathBuf,
}

impl ResolveContext {
    pub fn new(source_root: PathBuf, lib_root: PathBuf) -> Self {
        Self { source_root, lib_root }
    }

    pub fn read_source<'dcx>(&self, path_str: &str, dcx: &'dcx DiagCtx) -> Result<Box<str>, DiagBuilder<'dcx>> {
        let path = self.canonicalize_source(path_str);

        let real_path = std::fs::canonicalize(path)
            .map_err(|io| dcx.build_err_global(format!("can not read source `{path_str}`: {}", io.to_string())))?;

        let source_string = std::fs::read_to_string(&real_path)
            .map_err(|io| dcx.build_err_global(format!("can not read source `{path_str}`: {}", io.to_string())))?;

        Ok(source_string.into_boxed_str())
    }

    pub fn canonicalize_source<'dcx>(&self, path_str: &str) -> PathBuf {
        let path = Path::new(path_str);
        if !path.is_absolute() {
            path.join(&self.source_root)
        } else {
            PathBuf::from(path)
        }
    }

    pub fn canonicalize_lib<'dcx>(&self, path_str: &str) -> PathBuf {
        let path = Path::new(path_str);
        if !path.is_absolute() {
            path.join(&self.lib_root)
        } else {
            PathBuf::from(path)
        }
    }
}
