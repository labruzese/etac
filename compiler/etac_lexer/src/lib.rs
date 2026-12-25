use etac_errors::{DiagBuilder, DiagCtx, build_err};
use etac_intern::{Interner, Symbol};
use etac_source::{SourceFile, Span};
use logos::Logos;

macro_rules! intern {
    ($lexer:expr, $s:expr) => {
        $lexer.extras.interner.get_or_intern($s)
    };
}

pub struct Lexed {
    pub kinds: Box<[TokenKind]>,
    pub stoks: Box<[SpannedToken]>,
}

pub struct Lexer<'s> {
    file: &'s SourceFile,
    interner: &'s Interner,
}

impl<'s> Lexer<'s> {
    pub fn new(file: &'s SourceFile, interner: &'s Interner) -> Self {
        Self { file, interner }
    }

    /// Errors are reported to `dcx` here, and leave a `Token::Error` in their place.
    pub fn lex(self, dcx: &DiagCtx) -> Lexed {
        let source: &str = &self.file.source;
        let start = self.file.start();
        let eof_span = Span { start: self.file.end(), end: self.file.end() };
        let mut llexer = logos::Lexer::<Token>::with_extras(source, self);
        let mut tbuf = Vec::with_capacity(source.len() / 8);
        let mut kbuf = Vec::with_capacity(source.len() / 8);
        while let Some(ltok) = llexer.next() {
            let span = normalize_span(start, llexer.span());
            let tok = match ltok {
                Ok(tok) => tok,
                Err(d) => {
                    d.finish(dcx);
                    Token::Error
                }
            };
            kbuf.push(tok.kind());
            tbuf.push(SpannedToken { tok, span });
        }
        kbuf.push(TokenKind::EOF);
        tbuf.push(SpannedToken { tok: Token::EOF, span: eof_span });
        Lexed {
            kinds: kbuf.into_boxed_slice(),
            stoks: tbuf.into_boxed_slice(),
        }
    }
}

mod strings;
pub mod token_extras;

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TokenKind {
    EOF,
    Error,
    KwUse,
    KwLength,
    KwWhile,
    KwIf,
    KwElse,
    KwReturn,
    KwInt,
    KwBool,
    SemiColon,
    Discard,
    Colon,
    Assign,
    Comma,
    LParen,
    RParen,
    LBracket,
    RBracket,
    LCurly,
    RCurly,
    Star,
    HMul,
    FSlash,
    Percent,
    Bang,
    Minus,
    Plus,
    EqEq,
    Neq,
    Gt,
    Ge,
    Lt,
    Le,
    Land,
    Lor,
    BoolLiteral,
    CharLiteral,
    StrLiteral,
    IntLiteral,
    Identifier,
}

#[derive(Clone, Copy)]
pub struct SpannedToken {
    pub tok: Token,
    pub span: Span,
}

#[derive(Logos, Clone, Copy)]
#[logos(skip(r"[ \t\n\f\r]+"))]
#[logos(skip(r"//[^\n]*", allow_greedy = true))]
#[logos(extras = Lexer<'s>)]
#[logos(error(DiagBuilder, ukn_tok_cb))]
pub enum Token {
    EOF,
    /// Something that isn't a token.
    Error,
    #[token("use")]
    KwUse,
    #[token("length")]
    KwLength,
    #[token("while")]
    KwWhile,
    #[token("if")]
    KwIf,
    #[token("else")]
    KwElse,
    #[token("return")]
    KwReturn,
    #[token("int")]
    KwInt,
    #[token("bool")]
    KwBool,
    #[token(";")]
    SemiColon,
    #[token("_")]
    Discard,
    #[token(":")]
    Colon,
    #[token("=")]
    Assign,
    #[token(",")]
    Comma,
    #[token("(")]
    LParen,
    #[token(")")]
    RParen,
    #[token("[")]
    LBracket,
    #[token("]")]
    RBracket,
    #[token("{")]
    BlockOpen,
    #[token("}")]
    BlockClose,
    #[token("*")]
    Star,
    #[token("*>>")]
    HMul,
    #[token("/")]
    FSlash,
    #[token("%")]
    Percent,
    #[token("!")]
    Bang,
    #[token("-")]
    Minus,
    #[token("+")]
    Plus,
    #[token("==")]
    EqEq,
    #[token("!=")]
    Neq,
    #[token(">")]
    Gt,
    #[token(">=")]
    Ge,
    #[token("<")]
    Lt,
    #[token("<=")]
    Le,
    #[token("&")]
    Land,
    #[token("|")]
    Lor,

    #[token("true", |_|true)]
    #[token("false", |_|false)]
    BoolLiteral(bool),

    #[regex(r"'([^'\\]|\\(.|x\{[0-9A-Fa-f]{1,6}\}))*'", strings::parse_char)]
    #[regex(r"'([^'\\\n\r]|\\.)*\\?", strings::unterminated_char)]
    CharLiteral(char),

    #[regex(
        r#""([^"\\]|\\(.|x\{[0-9A-Fa-f]{1,6}\}))*""#,
        |lex| { strings::parse_str(lex).map(|s| intern!(lex, s)) }
    )]
    #[regex(r#""([^"\\\n\r]|\\.)*\\?"#, strings::unterminated_str)]
    StrLiteral(Symbol),

    #[regex(r"[1-9][0-9]*|0", parse_int)]
    IntLiteral(u64),

    #[regex(
        r"[a-zA-Z][a-zA-Z0-9_']*", 
        |lex| intern!(lex, lex.slice())
    )]
    Identifier(Symbol),
}

pub const MAX_INT_LITERAL: u64 = 1 << 63;

pub fn int_too_large(at: Span) -> DiagBuilder {
    build_err(
        at,
        "illegal integer literal: this integer literal is too large to be stored in any Eta type",
        "this integer is too large",
    )
    .add_note("an `int` is 64 bits: from -9223372036854775808 to 9223372036854775807")
}

fn parse_int<'s>(lex: &mut logos::Lexer<'s, Token>) -> Result<u64, DiagBuilder> {
    // The token is all digits, so the only way this fails to parse is by not fitting.
    match lex.slice().parse::<u64>() {
        Ok(value) if value <= MAX_INT_LITERAL => Ok(value),
        _ => Err(int_too_large(current_span(lex))),
    }
}

#[inline]
fn current_span<'s>(lex: &logos::Lexer<'s, Token>) -> Span {
    normalize_span(lex.extras.file.start(), lex.span())
}

#[inline]
fn normalize_span(base: u32, span: std::ops::Range<usize>) -> Span {
    Span { start: base + span.start as u32, end: base + span.end as u32 }
}

fn ukn_tok_cb<'s>(lex: &mut logos::Lexer<'s, Token>) -> DiagBuilder {
    build_err(current_span(lex), "unknown token", "this token")
}
