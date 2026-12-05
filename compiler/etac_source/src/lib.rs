use dashmap::DashMap;
use elsa::sync::FrozenVec;
use std::{cmp::Ordering, path::{Path, PathBuf}, range::Range, sync::Mutex};

pub type Span = Range<u32>;
pub type LocalSpan = (FileId, Range<u32>);

pub type FileId = usize;

pub struct SourceFile {
    pub path: Box<Path>,
    start: u32,
    pub source: Box<str>,
}

impl SourceFile {
    fn end(&self) -> u32 {
        self.start + self.source.len() as u32
    }
}

pub struct SourceMap {
    /// Ordered by `start`; only appended to while holding `end`'s lock.
    sources: FrozenVec<Box<SourceFile>>,
    by_path: DashMap<PathBuf, FileId>,
    end: Mutex<u32>,
}

impl SourceMap {
    pub fn new() -> Self {
        Self {
            sources: FrozenVec::new(),
            by_path: DashMap::new(),
            end: Mutex::new(0),
        }
    }

    pub fn add_file(&self, path: PathBuf, source: impl Into<Box<str>>) -> FileId {
        let source = source.into();
        let len = u32::try_from(source.len()).expect("source file too large");

        let mut end = self.end.lock().unwrap();
        let start = *end;
        *end = start
            .checked_add(len)
            .and_then(|e| e.checked_add(1)) // gap so EOF never equals the next file's start
            .expect("source map address space exhausted");

        let id = self.sources.len();

        let cpath = std::fs::canonicalize(path).expect("path should have been validated when reading `source`");
        self.by_path.insert(cpath.clone(), id);
        self.sources.push(Box::new(SourceFile {
            path: cpath.into_boxed_path(),
            start,
            source,
        }));

        id
    }

    pub fn get_file(&self, fid: FileId) -> Option<&SourceFile> {
        self.sources.get(fid)
    }

    pub fn get_file_by_path(&self, path: &Path) -> Option<&SourceFile> {
        self.get_file(*self.by_path.get(path)?.value())
    }

    pub fn localize_span(&self, span: Span) -> LocalSpan {
        let index = match self.sources_binary_search(|f| f.start.cmp(&span.start)) {
            Ok(i) => i,
            Err(0) => panic!("span {span:?} starts before the first source file"),
            Err(i) => i - 1,
        };

        let file = self.sources.get(index).unwrap();
        assert!(
            span.end >= span.start && span.end <= file.end(),
            "span {span:?} is not inside {:?}",
            file.path,
        );

        let local = Range {
            start: span.start - file.start,
            end: span.end - file.start,
        };
        (index, local)
    }

    fn sources_binary_search(&self, mut f: impl FnMut(&SourceFile) -> Ordering) -> Result<usize, usize> {
        let mut lo = 0;
        let mut hi = self.sources.len();
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            let item = self.sources.get(mid).expect("index < len is always present");
            match f(item) {
                Ordering::Less => lo = mid + 1,
                Ordering::Greater => hi = mid,
                Ordering::Equal => return Ok(mid),
            }
        }
        Err(lo)
    }
}
