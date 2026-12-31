use etac_source::SourceMap;
use std::ops::Deref;

/// What a whole compilation shares: its sources, and the state `S` of the phase that it's in.
///
/// Each phase defines its own state, in its own crate. The methods of `S` can be called on the session directly.
#[derive(Default)]
pub struct Session<S> {
    state: S,
    source_map: SourceMap,
}

impl<S> Session<S> {
    pub fn source_map(&self) -> &SourceMap {
        &self.source_map
    }

    /// Move on to the next phase, whose state is made from this one's.
    pub fn advance<T>(self, next: impl FnOnce(S, &SourceMap) -> T) -> Session<T> {
        Session {
            state: next(self.state, &self.source_map),
            source_map: self.source_map,
        }
    }
}

impl<S> Deref for Session<S> {
    type Target = S;

    fn deref(&self) -> &S {
        &self.state
    }
}
