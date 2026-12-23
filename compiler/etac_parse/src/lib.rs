#![feature(const_trait_impl, const_convert)]

use etac_errors::{DiagBuilder, DiagCtx, build_err};
use etac_lexer::{Lexed, SpannedToken, Token, TokenKind as Tk};
use etac_source::Span;
use std::fmt;

pub mod grammar;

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
    pub const fn contains(self, k: Tk) -> bool {
        self.0 & (1 << (k as u8)) != 0
    }
    pub fn iter(self) -> impl Iterator<Item = Tk> {
        Tk::ALL.into_iter().filter(move |k| self.contains(*k))
    }
}
impl fmt::Display for TokenSet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // EOF is in a lot of follow sets and never helps a reader.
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

#[derive(Clone, Copy)]
pub enum Expected {
    Tok(Tk),
    Set(TokenSet),
    Expr,
    Type,
    Stmt,
    Definition,
    InterfaceItem,
    Ident,
    Param,
    GlobalInit,
}
impl fmt::Display for Expected {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Expected::Tok(k) => write!(f, "{k}"),
            Expected::Set(s) => write!(f, "{s}"),
            Expected::Expr => f.write_str("an expression"),
            Expected::Type => f.write_str("a type"),
            Expected::Stmt => f.write_str("a statement"),
            Expected::Definition => f.write_str("a method or global definition"),
            Expected::InterfaceItem => f.write_str("a method declaration"),
            Expected::Ident => f.write_str("an identifier"),
            Expected::Param => f.write_str("a parameter"),
            Expected::GlobalInit => f.write_str("a literal"),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ListType {
    Any,
    NonEmpty,
    Trailing,
}

#[derive(Clone, Copy)]
pub struct Marker(u32);

pub struct Parser<'dcx> {
    toks: Lexed,
    pos: usize,
    last_consumed: u32,
    last_err: Option<usize>,
    recovery: TokenSet,
    next_node: u32,
    dcx: &'dcx DiagCtx,
}

impl<'dcx> Parser<'dcx> {
    pub fn new(offset: u32, dcx: &'dcx DiagCtx, toks: Lexed) -> Self {
        let last_consumed = toks.stoks.first().map_or(0, |spanned_tok| spanned_tok.span.start);
        Self {
            toks,
            pos: 0,
            last_consumed,
            last_err: None,
            recovery: TokenSet::EMPTY,
            next_node: offset,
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
    /// Kind of the token `N` past the current one, `EOF` if that runs off the end.
    pub fn lookahead<const N: usize>(&self) -> Tk {
        self.toks.kinds.get(self.pos + N).copied().unwrap_or(Tk::EOF)
    }
    /// Kind of the next N tokens; first token is the current one
    pub fn slice<const N: usize>(&self) -> &[Tk] {
        &self.toks.kinds[self.pos..self.pos + N]
    }
    /// Is the current token `k`?
    pub fn at(&self, k: Tk) -> bool {
        self.cur() == k
    }
    /// Is the current token in `ks`?
    pub fn at_any(&self, ks: TokenSet) -> bool {
        ks.contains(self.cur())
    }
    /// Is the current token _not_ `EOF`?
    pub fn has_tokens(&self) -> bool {
        !self.at(Tk::EOF)
    }
    /// Like `at`, but `N` tokens ahead.
    pub fn lookahead_at<const N: usize>(&self, k: Tk) -> bool {
        self.lookahead::<N>() == k
    }
    /// Do the next `N` tokens, including the current one, match `tl`?
    pub fn matches<const N: usize>(&self, tl: [TokenSet; N]) -> bool {
        let kinds = &self.toks.kinds[self.pos..];
        if N > kinds.len() {
            return false;
        }
        tl.iter().zip(kinds).all(|(ts, k)| ts.contains(*k))
    }
    /// Index of the current token.
    pub fn pos(&self) -> usize {
        self.pos
    }
    /// Span of the current token.
    pub fn cur_span(&self) -> Span {
        self.toks.stoks[self.pos()].span
    }
    /// Empty span right after the last consumed token, for pointing at something that isn't there.
    pub fn missing_tok_span(&self) -> Span {
        Span { start: self.last_consumed, end: self.last_consumed }
    }
    /// Consume the current token, which must be `k`. Use `expect` if it might not be.
    pub fn bump(&mut self, k: Tk) -> &SpannedToken {
        debug_assert!(self.at(k), "bump({k}) but the cursor is at {}", self.cur());
        self.bump_any()
    }
    /// Consume the current token, whatever it is. Doesn't move past `EOF`.
    pub fn bump_any(&mut self) -> &SpannedToken {
        let tk = &self.toks.stoks[self.pos()];
        if self.has_tokens() {
            self.pos += 1;
            self.last_consumed = tk.span.end;
        }
        self.take_lex_err().map(|d| d.finish(self.dcx));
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
    /// Span from `m` through the last consumed token. Empty if nothing was consumed.
    pub fn finish(&self, m: Marker) -> Span {
        Span { start: m.0, end: self.last_consumed.max(m.0) }
    }

    /// Add `extra` to the tokens recovery won't skip. Returns the old set for `leave_recovery`.
    pub fn enter_recovery(&mut self, extra: TokenSet) -> TokenSet {
        let saved = self.recovery;
        self.recovery = saved.union(extra);
        saved
    }
    /// Restore the set returned by `enter_recovery`.
    pub fn leave_recovery(&mut self, saved: TokenSet) {
        self.recovery = saved;
    }

    /// Has an error already been raised at this token?
    fn suppressed(&self) -> bool {
        self.last_err.is_some_and(|pos| pos == self.pos())
    }
    /// Take the lexer's diagnostic if the current token is a lex error.
    fn take_lex_err(&mut self) -> Option<DiagBuilder> {
        match self.toks.stoks[self.pos()].tok {
            Token::Error(ref mut d) => d.take(),
            _ => None,
        }
    }
    /// Mark the current token as errored without emitting anything. `err_expected` returns `None`
    /// until the cursor moves.
    pub fn log_err_here(&mut self) {
        self.last_err = Some(self.pos());
    }

    /// Emit `d` and mark the current token as errored. Doesn't check for suppression.
    pub fn report(&mut self, d: DiagBuilder) {
        self.last_err = Some(self.pos());
        d.finish(self.dcx);
    }
    /// Build an "expected `what`" error at the current token, or the lexer's error if it has one.
    /// `None` if this token already errored. Doesn't emit or move, pass the result to `report`.
    pub fn err_expected(&mut self, what: Expected) -> Option<DiagBuilder> {
        if self.suppressed() {
            return None;
        }
        self.log_err_here();

        Some(self.take_lex_err().unwrap_or_else(|| {
            build_err(
                self.cur_span(),
                format!("expected {what}, found {}", self.cur()),
                format!("expected {what}"),
            )
        }))
    }
    /// Where diagnostics are emitted.
    pub fn dcx(&self) -> &'dcx DiagCtx {
        self.dcx
    }

    /// Skip to the next token in `stop`, stepping over balanced delimiters. Also stops at an
    /// unmatched closer or `EOF`. Returns the skipped span.
    pub fn skip_until(&mut self, stop: TokenSet) -> Span {
        let m = self.start();
        let mut depth = 0u32;
        while !(depth == 0 && stop.contains(self.cur())) && self.has_tokens() {
            match self.cur() {
                Tk::LParen | Tk::LBracket | Tk::BlockOpen => depth += 1,
                Tk::RParen | Tk::RBracket | Tk::BlockClose if depth > 0 => depth -= 1,
                Tk::RParen | Tk::RBracket | Tk::BlockClose if depth == 0 => break,
                _ => {}
            }
            self.bump_any();
        }
        self.finish(m)
    }

    /// Report that `what` was expected, then skip to `stop` or the recovery set. The returned error
    /// node covers the skipped tokens.
    pub fn err_and_recover(&mut self, what: Expected, stop: TokenSet) -> etac_ast::Error {
        if let Some(d) = self.err_expected(what) {
            self.report(d);
        }
        let id = self.next_node;
        self.next_node += 1;
        etac_ast::Error {
            node: etac_ast::Node { nid: id, span: self.skip_until(stop.union(self.recovery)) },
        }
    }

    /// Consume `k` or report it missing. If `k` is one token ahead, drops the token in the
    /// way (unless it's in the recovery set) and consumes `k`, but still returns `Err`.
    pub fn expect(&mut self, k: Tk) -> Result<(), ()> {
        self.eat(k).ok_or_else(|| {
            match (
                self.err_expected(Expected::Tok(k)),
                self.lookahead_at::<1>(k) && !self.at_any(self.recovery),
            ) {
                // diagnostic for expectation failure, attach help
                (Some(d), true) => {
                    self.report(d.add_note("try deleting this token"));
                    self.bump_any();
                    self.bump(k);
                }
                // cascade prevented, no diagnostic to attach help to
                (None, true) => {
                    (/* maybe add a help message here */);
                    self.bump_any();
                    self.bump(k);
                }
                (Some(d), false) => self.report(d),
                (None, false) => (),
            }
        })
    }

    /// Parse a list of elements separated by `sep`, up to but not including `close`.
    ///
    /// Only `Trailing` allows a trailing `sep`; otherwise `what` is reported as missing after it.
    /// Only `NonEmpty` rejects an empty list, calling `parse_elem` at `close` to raise an error.
    ///
    /// `parse_elem` reports its own errors and returns `None` to leave an element out. It must
    /// consume something when at `elem_first_set`, otherwise this never terminates.
    pub fn seperated<T>(
        &mut self,
        sep: Tk,
        elem_first_set: TokenSet,
        close: TokenSet,
        what: Expected,
        shape: ListType,
        mut parse_elem: impl FnMut(&mut Self) -> Option<T>,
    ) -> Vec<T> {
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
                let begin_elem = self.at_any(elem_first_set);
                if !begin_elem && at_close(self) {
                    match shape {
                        ListType::Any | ListType::NonEmpty => {
                            if let Some(d) = self.err_expected(what) {
                                self.report(d);
                            }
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
            if self.at_any(elem_first_set) {
                if let Some(d) = self.err_expected(Expected::Tok(sep)) {
                    self.report(d);
                }
                continue;
            }

            // something else
            let _ = self.err_and_recover(Expected::Tok(sep), stop);

            // still a problem after moving to recovery checkpoint
            if !self.eat(sep) || at_close(self) {
                break;
            }
        }

        buf
    }

    /// Consume `close`, reporting and skipping any junk before it. If there is no `close`, reports
    /// `construct_name` as unclosed at `open` and returns `false`.
    pub fn expect_close(&mut self, close: Tk, open: Span, construct_name: &str) -> bool {
        if self.eat(close) {
            return true;
        }

        // look for closer.
        let junk = self.skip_until(TokenSet::of(close).union(self.recovery));

        if self.at(close) {
            if junk.end > junk.start && !self.suppressed() {
                self.report(build_err(
                    junk,
                    format!("unexpected tokens in this {construct_name}"),
                    format!("expected {close} here"),
                ));
            }
            self.bump(close);
            return true;
        }

        // unclosed

        if !self.suppressed() {
            self.report(
                build_err(
                    open,
                    format!("unclosed {construct_name}"),
                    format!("this {construct_name} is never closed"),
                )
                .add_note(format!("expected {close} to close it")),
            );
        }
        false
    }
}
