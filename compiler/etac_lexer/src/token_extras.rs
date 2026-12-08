use etac_intern::Resolver;
use std::fmt;

use crate::{Token, TokenKind};

impl TokenKind {
    pub const COUNT: usize = 41;
    pub const ALL: [TokenKind; Self::COUNT] = [
        TokenKind::EOF,
        TokenKind::Error,
        TokenKind::KwUse,
        TokenKind::KwLength,
        TokenKind::KwWhile,
        TokenKind::KwIf,
        TokenKind::KwElse,
        TokenKind::KwReturn,
        TokenKind::KwInt,
        TokenKind::KwBool,
        TokenKind::SemiColon,
        TokenKind::Discard,
        TokenKind::Colon,
        TokenKind::Assign,
        TokenKind::Comma,
        TokenKind::LParen,
        TokenKind::RParen,
        TokenKind::LBracket,
        TokenKind::RBracket,
        TokenKind::BlockOpen,
        TokenKind::BlockClose,
        TokenKind::Star,
        TokenKind::HMul,
        TokenKind::FSlash,
        TokenKind::Percent,
        TokenKind::Bang,
        TokenKind::Minus,
        TokenKind::Plus,
        TokenKind::EqEq,
        TokenKind::Neq,
        TokenKind::Gt,
        TokenKind::Ge,
        TokenKind::Lt,
        TokenKind::Le,
        TokenKind::Land,
        TokenKind::Lor,
        TokenKind::BoolLiteral,
        TokenKind::CharLiteral,
        TokenKind::StrLiteral,
        TokenKind::IntLiteral,
        TokenKind::Identifier,
    ];
}

impl fmt::Display for TokenKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            TokenKind::EOF => "end of file",
            TokenKind::Error => "error",
            TokenKind::KwUse => "`use`",
            TokenKind::KwLength => "`length`",
            TokenKind::KwWhile => "`while`",
            TokenKind::KwIf => "`if`",
            TokenKind::KwElse => "`else`",
            TokenKind::KwReturn => "`return`",
            TokenKind::KwInt => "`int`",
            TokenKind::KwBool => "`bool`",
            TokenKind::SemiColon => "`;`",
            TokenKind::Discard => "`_`",
            TokenKind::Colon => "`:`",
            TokenKind::Assign => "`=`",
            TokenKind::Comma => "`,`",
            TokenKind::LParen => "`(`",
            TokenKind::RParen => "`)`",
            TokenKind::LBracket => "`[`",
            TokenKind::RBracket => "`]`",
            TokenKind::BlockOpen => "`{`",
            TokenKind::BlockClose => "`}`",
            TokenKind::Star => "`*`",
            TokenKind::HMul => "`*>>`",
            TokenKind::FSlash => "`/`",
            TokenKind::Percent => "`%`",
            TokenKind::Bang => "`!`",
            TokenKind::Minus => "`-`",
            TokenKind::Plus => "`+`",
            TokenKind::EqEq => "`==`",
            TokenKind::Neq => "`!=`",
            TokenKind::Gt => "`>`",
            TokenKind::Ge => "`>=`",
            TokenKind::Lt => "`<`",
            TokenKind::Le => "`<=`",
            TokenKind::Land => "`&`",
            TokenKind::Lor => "`|`",
            TokenKind::BoolLiteral => "a boolean literal",
            TokenKind::CharLiteral => "a character literal",
            TokenKind::StrLiteral => "a string literal",
            TokenKind::IntLiteral => "an integer literal",
            TokenKind::Identifier => "an identifier",
        })
    }
}
impl Token {
    #[inline]
    pub fn kind(&self) -> TokenKind {
        match self {
            Token::EOF => TokenKind::EOF,
            Token::Error(_) => TokenKind::Error,
            Token::KwUse => TokenKind::KwUse,
            Token::KwLength => TokenKind::KwLength,
            Token::KwWhile => TokenKind::KwWhile,
            Token::KwIf => TokenKind::KwIf,
            Token::KwElse => TokenKind::KwElse,
            Token::KwReturn => TokenKind::KwReturn,
            Token::KwInt => TokenKind::KwInt,
            Token::KwBool => TokenKind::KwBool,
            Token::SemiColon => TokenKind::SemiColon,
            Token::Discard => TokenKind::Discard,
            Token::Colon => TokenKind::Colon,
            Token::Assign => TokenKind::Assign,
            Token::Comma => TokenKind::Comma,
            Token::LParen => TokenKind::LParen,
            Token::RParen => TokenKind::RParen,
            Token::LBracket => TokenKind::LBracket,
            Token::RBracket => TokenKind::RBracket,
            Token::BlockOpen => TokenKind::BlockOpen,
            Token::BlockClose => TokenKind::BlockClose,
            Token::Star => TokenKind::Star,
            Token::HMul => TokenKind::HMul,
            Token::FSlash => TokenKind::FSlash,
            Token::Percent => TokenKind::Percent,
            Token::Bang => TokenKind::Bang,
            Token::Minus => TokenKind::Minus,
            Token::Plus => TokenKind::Plus,
            Token::EqEq => TokenKind::EqEq,
            Token::Neq => TokenKind::Neq,
            Token::Gt => TokenKind::Gt,
            Token::Ge => TokenKind::Ge,
            Token::Lt => TokenKind::Lt,
            Token::Le => TokenKind::Le,
            Token::Land => TokenKind::Land,
            Token::Lor => TokenKind::Lor,
            Token::BoolLiteral(..) => TokenKind::BoolLiteral,
            Token::CharLiteral(..) => TokenKind::CharLiteral,
            Token::StrLiteral(..) => TokenKind::StrLiteral,
            Token::IntLiteral(..) => TokenKind::IntLiteral,
            Token::Identifier(..) => TokenKind::Identifier,
        }
    }
}

pub struct TokenDisplay<R: Resolver> {
    tok: Token,
    res: R,
}

impl<R: etac_intern::Resolver> TokenDisplay<R> {
    pub fn new(tok: Token, res: R) -> Self {
        TokenDisplay { tok, res }
    }
}

impl<R: etac_intern::Resolver> fmt::Display for TokenDisplay<R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match &self.tok {
            Token::BoolLiteral(v) => return write!(f, "BoolLiteral({v})"),
            Token::CharLiteral(v) => return write!(f, "CharLiteral({})", v.escape_default()),
            Token::StrLiteral(v) => return write!(f, "StrLiteral({})", self.res.resolve(&v).escape_default()),
            Token::IntLiteral(v) => return write!(f, "IntLiteral({v})"),
            Token::Identifier(v) => return write!(f, "Identifier({})", self.res.resolve(&v).escape_default()),

            Token::EOF => "EOF",
            Token::Error(_) => "Error",
            Token::KwUse => "KwUse",
            Token::KwLength => "KwLength",
            Token::KwWhile => "KwWhile",
            Token::KwIf => "KwIf",
            Token::KwElse => "KwElse",
            Token::KwReturn => "KwReturn",
            Token::KwInt => "KwInt",
            Token::KwBool => "KwBool",
            Token::SemiColon => "SemiColon",
            Token::Discard => "Discard",
            Token::Colon => "Colon",
            Token::Assign => "Assign",
            Token::Comma => "Comma",
            Token::LParen => "LParen",
            Token::RParen => "RParen",
            Token::LBracket => "LBracket",
            Token::RBracket => "RBracket",
            Token::BlockOpen => "BlockOpen",
            Token::BlockClose => "BlockClose",
            Token::Star => "Star",
            Token::HMul => "HMul",
            Token::FSlash => "FSlash",
            Token::Percent => "Percent",
            Token::Bang => "Bang",
            Token::Minus => "Minus",
            Token::Plus => "Plus",
            Token::EqEq => "EqEq",
            Token::Neq => "Neq",
            Token::Gt => "Gt",
            Token::Ge => "Ge",
            Token::Lt => "Lt",
            Token::Le => "Le",
            Token::Land => "Land",
            Token::Lor => "Lor",
        };
        f.write_str(name)
    }
}
