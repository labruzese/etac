use elsa::sync::FrozenVec;
use std::{
    cmp::Ordering,
    collections::HashMap,
    path::{Path, PathBuf},
    range::Range,
    sync::Mutex,
};

/// Dense index, assigned 0, 1, 2, ... in the order files are added.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FileId(u32);

impl FileId {
    pub const DUMMY: Self = FileId(u32::MAX);

    fn from_index(index: usize) -> Self {
        Self(u32::try_from(index).expect("too many source files"))
    }

    pub fn index(self) -> usize {
        self.0 as usize
    }
}

pub type Span = Range<u32>;
pub type LocalSpan = (FileId, Span);

pub struct SourceFile {
    pub path: Box<Path>,
    start: u32,
    pub source: Box<str>,
}

impl SourceFile {
    pub fn start(&self) -> u32 {
        self.start
    }
    pub fn end(&self) -> u32 {
        self.start + self.source.len() as u32
    }
}

#[derive(Default)]
pub struct SourceMap {
    /// Ordered by `start`; only appended to while holding `index`'s lock.
    sources: FrozenVec<Box<SourceFile>>,
    index: Mutex<Index>,
}

#[derive(Default)]
struct Index {
    by_path: HashMap<PathBuf, FileId>,
    /// Where the next file starts.
    end: u32,
}

impl SourceMap {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn file_count(&self) -> usize {
        self.sources.len()
    }

    /// Add a file, or get its id if `path` was already added.
    ///
    /// `path` doesn't have to exist. If it does, it should be canonical.
    pub fn add_file(&self, path: PathBuf, source: impl Into<Box<str>>) -> FileId {
        let mut index = self.index.lock().unwrap();
        if let Some(&id) = index.by_path.get(&path) {
            return id;
        }

        let source = source.into();
        let len = u32::try_from(source.len()).expect("source file too large");

        let start = index.end;
        index.end = start
            .checked_add(len)
            .and_then(|e| e.checked_add(1)) // gap so EOF never equals the next file's start
            .expect("source map address space exhausted");

        let id = FileId::from_index(self.sources.len());

        index.by_path.insert(path.clone(), id);
        self.sources
            .push(Box::new(SourceFile { path: path.into_boxed_path(), start, source }));

        id
    }

    pub fn get_file(&self, fid: FileId) -> Option<&SourceFile> {
        self.sources.get(fid.index())
    }

    pub fn get_file_by_path(&self, path: &Path) -> Option<&SourceFile> {
        let id = *self.index.lock().unwrap().by_path.get(path)?;
        self.get_file(id)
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

        let local = Range { start: span.start - file.start, end: span.end - file.start };
        (FileId::from_index(index), local)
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
