use crate::{Parser, TokenSet};
use etac_errors::{DiagBuilder, build_err};
use etac_lexer::TokenKind as Tk;
use etac_source::Span;
use std::fmt;

/// Proof that an error was reported.
#[derive(Debug, Clone, Copy)]
pub struct Reported(());

/// `Err` means that whatever went wrong has already been reported.
pub type PResult<T> = Result<T, Reported>;

/// An unreported error about the token at the cursor. Holds nothing if the error is silent (cascade prevention)
#[must_use = "nothing is reported until `emit` is called"]
pub struct SyntaxErr(Option<DiagBuilder>);

impl SyntaxErr {
    pub fn label(self, at: Span, message: impl Into<Box<str>>) -> Self {
        Self(self.0.map(|d| d.add_label(at, message)))
    }
    pub fn note(self, message: impl Into<Box<str>>) -> Self {
        Self(self.0.map(|d| d.add_note(message)))
    }
    /// Don't report this if `silent`, for when an earlier error is what caused it but the cursor has moved on since.
    pub fn silence_if(self, silent: bool) -> Self {
        Self(self.0.filter(|_| !silent))
    }
    /// Report the error and start recovering, which lasts until the grammar next consumes a token.
    pub fn emit(self, p: &mut Parser) -> Reported {
        if let Some(d) = self.0 {
            d.finish(p.dcx);
        }
        p.recovering = true;
        Reported(())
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
    InterfaceName,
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
            Expected::InterfaceName => f.write_str("the name of an interface"),
            Expected::Ident => f.write_str("an identifier"),
            Expected::Param => f.write_str("a parameter"),
            Expected::GlobalInit => f.write_str("a literal"),
        }
    }
}

impl Parser<'_> {
    /// `what` should be at the cursor but isn't.
    ///
    /// If the current token is one that recovery won't skip, it belongs to an enclosing rule and `what` is missing
    /// before it. Otherwise the token itself is what's wrong.
    pub fn expected(&self, what: Expected) -> SyntaxErr {
        if !self.has_tokens() || self.at_any(self.recovery) {
            return self.missing(what);
        }
        self.syntax_err(
            self.cur_span(),
            format!("expected {what}, found {}", self.cur()),
            format!("expected {what}"),
        )
    }

    /// `what` was left out before the cursor.
    ///
    /// `expected` works this out from the recovery set, but you might know better.
    pub fn missing(&self, what: Expected) -> SyntaxErr {
        self.syntax_err(
            self.missing_tok_span(),
            format!("expected {what}"),
            format!("expected {what} here"),
        )
    }

    /// Like `expected`, but with a custom message.
    ///
    /// Whether it's silent is decided here and not in `emit`
    pub fn syntax_err(&self, at: Span, message: impl Into<Box<str>>, label: impl Into<Box<str>>) -> SyntaxErr {
        let silent = self.recovering || self.at(Tk::Error);
        SyntaxErr((!silent).then(|| build_err(at, message, label)))
    }

    /// Report something that parsed fine but isn't allowed. Doesn't affect errors about the cursor.
    pub fn reject(&self, d: DiagBuilder) -> Reported {
        d.finish(self.dcx);
        Reported(())
    }
}
