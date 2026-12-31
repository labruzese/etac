#![feature(const_trait_impl, const_convert)]

use etac_ast::{Node, NodeIdGen};
use etac_errors::DiagCtx;
use etac_lexer::{Lexed, SpannedToken, TokenKind as Tk};
use etac_source::Span;
use std::fmt;

mod report;
mod state;

pub use report::{Expected, PResult, Reported, SyntaxErr};
pub use state::{Parsed, ParsedFile, ParsedInterface, ParsedProgram, Parsing};

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct TokenSet(u64);

impl TokenSet {
    pub const EMPTY: Self = Self(0);
    pub const fn new(ks: &[Tk]) -> Self {
        let (mut b, mut i) = (0u64, 0);
        while i < ks.len() {
            b |= Self::of(ks[i]).0;
            i += 1;
        }
        Self(b)
    }
    pub const fn of(k: Tk) -> Self {
        Self(1 << (k as u8))
    }
    pub const fn union(self, o: impl [const] Into<Self>) -> Self {
        Self(self.0 | o.into().0)
    }
    pub const fn without(self, k: Tk) -> Self {
        Self(self.0 & !Self::of(k).0)
    }
    pub const fn contains(self, k: Tk) -> bool {
        self.0 & (1 << (k as u8)) != 0
    }
    pub fn iter(self) -> impl Iterator<Item = Tk> {
        Tk::ALL.into_iter().filter(move |k| self.contains(*k))
    }
}
impl fmt::Display for TokenSet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // EOF is in a lot of follow sets and isn't helpful.
        let named: Vec<_> = self.iter().filter(|k| *k != Tk::EOF && *k != Tk::Error).collect();
        match named.as_slice() {
            [] => f.write_str("nothing"),
            [one] => write!(f, "{one}"),
            [a, b] => write!(f, "{a} or {b}"),
            [rest @ .., last] => {
                f.write_str("one of ")?;
                for k in rest {
                    write!(f, "{k}, ")?;
                }
                write!(f, "or {last}")
            }
        }
    }
}
const impl<const N: usize> From<[Tk; N]> for TokenSet {
    fn from(value: [Tk; N]) -> Self {
        Self::new(&value)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ListType {
    Any,
    NonEmpty,
    Trailing,
}

/// What to call it in an error, and the tokens it can begin with.
#[derive(Clone, Copy)]
pub struct Syntax {
    pub what: Expected,
    pub first: TokenSet,
}

/// The shape of a list, for `Parser::list`.
#[derive(Clone, Copy)]
pub struct List {
    pub elem: Syntax,
    pub sep: Tk,
    /// What can follow the list. Never consumed.
    pub close: TokenSet,
    pub shape: ListType,
}

#[derive(Clone, Copy)]
pub struct Marker(u32);

pub struct Parser<'s> {
    toks: Lexed,
    pos: usize,
    last_consumed: u32,
    /// Set by an error and cleared once the grammar consumes a token. Errors about the cursor are silent until then.
    recovering: bool,
    recovery: TokenSet,
    node_ids: NodeIdGen,
    dcx: &'s DiagCtx,
}

impl<'s> Parser<'s> {
    pub fn new(dcx: &'s DiagCtx, toks: Lexed) -> Self {
        let last_consumed = toks.stoks.first().map_or(0, |spanned_tok| spanned_tok.span.start);
        Self {
            toks,
            pos: 0,
            last_consumed,
            recovering: false,
            recovery: TokenSet::EMPTY,
            node_ids: NodeIdGen::default(),
            dcx,
        }
    }

    /// Value of the current token
    pub fn cur_stok(&self) -> &SpannedToken {
        &self.toks.stoks[self.pos]
    }
    /// Kind of the current token.
    pub fn cur(&self) -> Tk {
        self.toks.kinds[self.pos]
    }
    /// Kinds of the remaining tokens, starting with the current one. Always ends with `EOF`.
    ///
    /// When matching on this, end the pattern with `..` unless it's meant to reach the end of the file.
    pub fn rest(&self) -> &[Tk] {
        &self.toks.kinds[self.pos..]
    }
    /// Is the current token `k`?
    pub fn at(&self, k: Tk) -> bool {
        self.cur() == k
    }
    /// Is the current token in `ks`?
    pub fn at_any(&self, ks: TokenSet) -> bool {
        ks.contains(self.cur())
    }
    /// Has the grammar not consumed anything since the last error?
    pub fn is_recovering(&self) -> bool {
        self.recovering
    }
    /// Is the current token _not_ `EOF`?
    pub fn has_tokens(&self) -> bool {
        !self.at(Tk::EOF)
    }
    /// Span of the current token.
    pub fn cur_span(&self) -> Span {
        self.toks.stoks[self.pos].span
    }
    /// Empty span right after the last consumed token, for pointing at something that isn't there.
    pub fn missing_tok_span(&self) -> Span {
        Span { start: self.last_consumed, end: self.last_consumed }
    }
    /// Consume the current token, which must be `k`. Use `expect` if it might not be.
    ///
    /// The grammar is making progress again, so this ends recovery.
    pub fn bump(&mut self, k: Tk) -> SpannedToken {
        debug_assert!(self.at(k), "bump({k}) but the cursor is at {}", self.cur());
        self.recovering = false;
        self.advance()
    }
    /// Throw away the current token, whatever it is. Doesn't move past `EOF`, and doesn't end recovery.
    pub fn skip_tok(&mut self) {
        // the lexer reported this one, so whatever is wrong after it is likely the same problem
        self.recovering |= self.at(Tk::Error);
        self.advance();
    }
    fn advance(&mut self) -> SpannedToken {
        let tk = self.toks.stoks[self.pos];
        if self.has_tokens() {
            self.pos += 1;
            self.last_consumed = tk.span.end;
        }
        tk
    }
    /// Consume the current token if it's `k`. No error if it isn't.
    pub fn eat(&mut self, k: Tk) -> bool {
        let eat = self.at(k);
        if eat {
            self.bump(k);
        }
        eat
    }

    /// Start a span at the current token. End it with `finish`.
    pub fn start(&self) -> Marker {
        Marker(self.cur_span().start)
    }
    /// Span from `m` through the last consumed token. If nothing was consumed, it's the same as `missing_tok_span`.
    pub fn finish(&self, m: Marker) -> Span {
        Span { start: m.0.min(self.last_consumed), end: self.last_consumed }
    }

    /// Run `body` with `extra` added to the tokens recovery won't skip.
    pub fn with_recovery<T>(&mut self, extra: TokenSet, body: impl FnOnce(&mut Self) -> T) -> T {
        let saved = self.recovery;
        self.recovery = saved.union(extra);
        let out = body(self);
        self.recovery = saved;
        out
    }

    /// Skip to the next token in `stop`, stepping over balanced delimiters. Also stops at `EOF`, or at a closer whose
    /// opener was before the skipped tokens. Returns the skipped span.
    pub fn skip_until(&mut self, stop: TokenSet) -> Span {
        let m = self.start();

        // the closer of everything that's open, and all of the closers that would match something at that point
        let mut open: Vec<(Tk, TokenSet)> = Vec::new();
        while self.has_tokens() && !(open.is_empty() && stop.contains(self.cur())) {
            let closers = open.last().map_or(TokenSet::EMPTY, |&(_, closers)| closers);
            match self.cur() {
                Tk::LParen => open.push((Tk::RParen, closers.union([Tk::RParen]))),
                Tk::LSquare => open.push((Tk::RSquare, closers.union([Tk::RSquare]))),
                // a `)` or `]` can't close anything outside of the innermost `{`
                Tk::LCurly => open.push((Tk::RCurly, [Tk::RCurly].into())),
                // also closes anything left open inside of it
                k if closers.contains(k) => while open.pop().is_some_and(|(c, _)| c != k) {},
                // opened before we started skipping, so it belongs to an enclosing rule
                Tk::RCurly => break,
                Tk::RParen | Tk::RSquare if open.is_empty() => break,
                // anything else, or a stray `)` or `]`
                _ => {}
            }
            self.skip_tok();
        }
        self.finish(m)
    }

    /// Report that `what` was expected, then skip to `stop` or the recovery set. The returned error
    /// node covers the skipped tokens.
    pub fn err_and_recover(&mut self, what: Expected, stop: TokenSet) -> etac_ast::Error {
        let reported = self.expected(what).emit(self);
        let skipped = self.skip_until(stop.union(self.recovery));
        self.error_node(skipped, reported)
    }
    /// A new node covering `span`.
    pub fn node(&mut self, span: Span) -> Node {
        Node { nid: self.node_ids.fresh(), span }
    }
    /// A node for code that couldn't be parsed.
    pub fn error_node(&mut self, span: Span, _: Reported) -> etac_ast::Error {
        etac_ast::Error { node: self.node(span) }
    }

    /// Consume `k` or report it missing. If `k` is one token ahead, drops the token in the
    /// way (unless it's in the recovery set) and consumes `k`, but still returns `Err`.
    pub fn expect(&mut self, k: Tk) -> PResult<()> {
        if self.eat(k) {
            return Ok(());
        }
        let err = self.expected(Expected::Tok(k));
        if self.rest().get(1) == Some(&k) && !self.at_any(self.recovery) {
            let reported = err.note("try deleting this token").emit(self);
            self.skip_tok();
            self.bump(k);
            return Err(reported);
        }
        Err(err.emit(self))
    }

    /// Parse elements until `close` or `EOF`, neither of which is consumed.
    ///
    /// `parse_elem` reports its own errors and returns `None` to leave an element out. If it doesn't consume anything
    /// the current token is dropped, so this always terminates.
    pub fn repeat<T>(&mut self, close: TokenSet, mut parse_elem: impl FnMut(&mut Self) -> Option<T>) -> Vec<T> {
        let mut buf = Vec::new();
        while self.has_tokens() && !self.at_any(close) {
            let before = self.pos;
            buf.extend(parse_elem(self));
            if self.pos == before {
                debug_assert!(self.recovering, "stuck at {} without reporting an error", self.cur());
                self.skip_tok();
            }
        }
        buf
    }

    /// Parse `open body close`. `Err` means there was no `open`, and `body` didn't run.
    ///
    /// Recovery inside `body` won't skip `close`. Anything `body` leaves before `close` is reported and skipped. If
    /// there is no `close`, `construct_name` is reported as unclosed.
    pub fn delimited<T>(
        &mut self,
        open: Tk,
        close: Tk,
        construct_name: &str,
        body: impl FnOnce(&mut Self) -> T,
    ) -> PResult<T> {
        let before = self.pos;
        // `expect` can fail and still consume `open`, if all that was wrong is a stray token before it
        if let Err(reported) = self.expect(open)
            && self.pos == before
        {
            return Err(reported);
        }
        let open = self.toks.stoks[self.pos - 1].span;

        let out = self.with_recovery(TokenSet::of(close), body);
        self.expect_close(close, open, construct_name);
        Ok(out)
    }

    /// Parse a list of elements separated by `sep`, up to but not including `close`.
    ///
    /// Only `Trailing` allows a trailing `sep`; otherwise `elem` is reported as missing after it.
    /// Only `NonEmpty` rejects an empty list, calling `parse_elem` at `close` to raise an error.
    ///
    /// `parse_elem` reports its own errors and returns `None` to leave an element out. It must
    /// consume something when at `elem.first`, otherwise this never terminates. Recovery inside it won't skip `sep`.
    pub fn list<T>(&mut self, list: List, parse_elem: impl FnMut(&mut Self) -> Option<T>) -> Vec<T> {
        self.with_recovery(TokenSet::of(list.sep), |p| p.list_elems(list, parse_elem))
    }
    fn list_elems<T>(&mut self, list: List, mut parse_elem: impl FnMut(&mut Self) -> Option<T>) -> Vec<T> {
        let List { elem, sep, close, shape } = list;
        let mut buf = Vec::new();
        let stop = close.union(TokenSet::of(sep));

        if self.at_any(close) {
            match shape {
                ListType::Any => return buf,
                ListType::NonEmpty => (),
                ListType::Trailing => return buf,
            }
        }

        loop {
            if let Some(e) = parse_elem(self) {
                buf.push(e);
            }

            let at_close = |s: &mut Self| s.at_any(close) || !s.has_tokens();

            if self.eat(sep) {
                // a sep here indicates another element, tokens that are in both close and
                // elem_first mean that the element is here. without a seperator the same tokens
                // mean that the list ended and something new began. this is required to make `;`
                // optional
                let begin_elem = self.at_any(elem.first);
                if !begin_elem && at_close(self) {
                    match shape {
                        ListType::Any | ListType::NonEmpty => {
                            self.missing(elem.what).emit(self);
                        }
                        ListType::Trailing => (),
                    }
                    break;
                }
                continue;
            }

            if at_close(self) {
                break;
            }

            // another element with no seperator
            if self.at_any(elem.first) {
                self.expected(Expected::Tok(sep)).emit(self);
                continue;
            }

            // this token belongs to an enclosing rule, which knows better what's missing
            if self.at_any(self.recovery) {
                break;
            }

            // something else
            let err = self.expected(Expected::Tok(sep));
            self.skip_until(stop.union(self.recovery));

            // the list ended without its `close`, and the enclosing rule can say that better
            if self.at_any(self.recovery) && !self.at_any(stop) {
                break;
            }
            err.emit(self);

            // still a problem after moving to recovery checkpoint
            if !self.eat(sep) || at_close(self) {
                break;
            }
        }

        buf
    }

    /// Consume `close`, reporting and skipping any junk before it. If there is no `close`, reports
    /// `construct_name` as unclosed at `open`.
    fn expect_close(&mut self, close: Tk, open: Span, construct_name: &str) {
        if self.eat(close) {
            return;
        }

        // built before skipping, a lex error in the junk is no reason to hide this
        let unclosed = self
            .syntax_err(
                open,
                format!("unclosed {construct_name}"),
                format!("this {construct_name} is never closed"),
            )
            .note(format!("expected {close} to close it"));

        // look for closer.
        // remove comma because we're skipping through something, these comma's aren't for the outer
        // construct
        let junk = self.skip_until(self.recovery.without(Tk::Comma).union([close]));

        if self.at(close) {
            self.syntax_err(
                junk,
                format!("unexpected tokens in this {construct_name}"),
                format!("expected {close} here"),
            )
            .emit(self);
            self.bump(close);
            return;
        }

        unclosed.emit(self);
    }
}
