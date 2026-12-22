//! The Eta grammar

use crate::{Parser, TokenSet};
use etac_ast::*;
use etac_errors::{DiagBuilder, build_err};
use etac_lexer::{Token, TokenKind as Tk};
use etac_source::Span;
use std::{
    fmt,
    sync::atomic::{AtomicU32, Ordering},
};

// ------------------ SETS ------------------ //

/// Tokens that can begin a literal.
const LIT_FIRST: TokenSet = TokenSet::new(&[
    Tk::IntLiteral,
    Tk::BoolLiteral,
    Tk::CharLiteral,
    Tk::StrLiteral,
    Tk::LBracket, /* arr_lit */
]);

/// Tokens that can begin an expression.
const EXPR_FIRST: TokenSet =
    TokenSet::new(&[Tk::Identifier, Tk::KwLength, Tk::LParen, Tk::Minus, Tk::Bang]).union(LIT_FIRST);

/// Tokens that can begin a type.
const TYPE_FIRST: TokenSet = TokenSet::new(&[Tk::KwInt, Tk::KwBool]);

/// Tokens that can begin a statement. No `(`
const STMT_FIRST: TokenSet = TokenSet::new(&[
    Tk::KwIf,
    Tk::KwWhile,
    Tk::KwReturn,
    Tk::LParen,
    Tk::Identifier,
    Tk::Discard,
]);

/// Tokens that can begin a top-level item.
const ITEM_FIRST: TokenSet = TokenSet::new(&[Tk::Identifier, Tk::KwUse]);

/// A declaration starts with an identifier; the `:` is resolved by lookahead.
const DECL_FIRST: TokenSet = TokenSet::new(&[Tk::Identifier]);

/// Where a statement can end.
const STMT_FOLLOW: TokenSet = TokenSet::new(&[Tk::SemiColon, Tk::RBracket, Tk::KwElse]).union(STMT_FIRST);

// ------------------- HELPERS -------------------- //

/// Skip to what looks like the start of an item (`use`, `name(` or `name:`), a token in `also`,
/// or `EOF`. Ignores nesting, so a call or declaration inside a body also counts.
fn skip_to_item(p: &mut Parser, also: TokenSet) -> Span {
    let m = p.start();
    while !p.at_eof() {
        if p.at(Tk::KwUse) {
            break;
        }
        if p.at_any(also) {
            break;
        }
        if p.matches([[Tk::Identifier].into(), [Tk::LParen, Tk::Colon].into()]) {
            break;
        }
        p.bump_any();
    }
    p.finish(m)
}

/// Forces parser to consume past `before` to ensure we don't hang
fn force_progress(p: &mut Parser, before: usize) {
    if p.pos() == before && !p.at_eof() {
        p.bump_any();
    }
}

/// Assigns id's to nodes. This is not associated with any parser, since in an entire compilation we
/// want each node to have it's own ID.
fn node(span: Span) -> Node {
    static LAST_NID: AtomicU32 = AtomicU32::new(0);
    let nid = LAST_NID.fetch_add(1, Ordering::Relaxed) + 1;
    Node { nid, span }
}

// -------------- RECURSIVE DECENT ---------------- //

/// ```text
/// program ::= use* defintion+
/// ```

pub fn program(p: &mut Parser) -> Program {
    let m = p.start();

    // use*
    let mut uses = Vec::new();
    while p.at(Tk::KwUse) {
        uses.extend(use_stmt(p))
    }

    // definition+
    let definitions = Vec::new();
    let start = p.pos();

    let mut v = Vec::new();
    while !p.at_eof() {
        // report that uses must come first, but continue normally
        if p.at(Tk::KwUse) {
            let u = use_stmt(p);
            p.report(
                build_err(
                    u.as_ref().map_or(p.cur_span(), |u| u.span()),
                    "`use` must come before definitions".into(),
                )
                .add_label(LabelKind::Primary, "`use` is not allowed here".into())
                .add_note("move this `use` to the top of the file".into()),
            );
            uses.extend(u);
            continue;
        }

        v.push(definition(p));
        force_progress(p, start);
    }

    if definitions.is_empty() {
        p.report(
            build_err(
                p.missing_tok_span(),
                "a program must contain at least one definition".into(),
            )
            .add_label(LabelKind::Primary, "expected a method or global definition".into()),
        );
    }

    Program {
        node: node(p.finish(m)),
        uses: uses.into(),
        definitions: definitions.into(),
    }
}

/// ```text
/// interface ::= interface_item+
/// ```
pub fn interface(p: &mut Parser) -> Interface {
    todo!()
}

/// ```text
/// use ::= "use" ident ";"?
/// ```
///
/// `None` when there was no name to import.
fn use_stmt(p: &mut Parser) -> Option<Use> {
    todo!()
}

/// ```text
/// definition ::= method | glob_decl
/// ```
fn definition(p: &mut Parser) -> DefinitionKind {
    todo!()
}

/// ```text
/// interface_item ::= method_decl ";"?
/// ```
fn interface_item(p: &mut Parser) -> InterfaceItemKind {
    todo!()
}

/// ```text
/// method ::= method_decl block
/// ```
fn method(p: &mut Parser) -> Method {
    todo!()
}

/// ```text
/// method_decl ::= ident "(" decl,* ")" (":" type,+)?
/// ```
fn method_decl(p: &mut Parser) -> MethodDecl {
    todo!()
}

/// ```text
/// glob_decl ::= ident ":" type ("=" glob_decl_value)? ";"?
/// ```
fn glob_decl(p: &mut Parser) -> GlobDecl {
    todo!()
}

/// ```text
/// glob_decl_value ::= literal | "-" int_literal
/// ```
fn glob_decl_value(p: &mut Parser) -> Option<GlobDeclValue> {
    todo!()
}

// ---- statements ----

/// ```text
/// block ::= "{" (stmt ";"?)* "}"
/// ```
///
/// Stray `;`s are empty statements. `return` must be the last statement.
fn block(p: &mut Parser) -> Block {
    todo!()
}

/// ```text
/// stmt ::= if | while | return | block | assign | decls | call
/// ```
///
/// Recursion point: needs `ensure_sufficient_stack`.
fn stmt(p: &mut Parser) -> StmtKind {
    todo!()
}

/// ```text
/// if ::= "if" expr stmt ("else" stmt)?
/// ```
///
/// `else` binds to the nearest `if`.
fn if_stmt(p: &mut Parser) -> IfStmt {
    todo!()
}

/// ```text
/// while ::= "while" expr stmt
/// ```
fn while_stmt(p: &mut Parser) -> WhileStmt {
    todo!()
}

/// The `expr` of an `if` or `while`.
///
/// A `{` here is either an array literal or the body of a statement whose condition is missing.
fn condition(p: &mut Parser) -> ExprKind {
    todo!()
}

/// ```text
/// return ::= "return" expr,* ";"?
/// ```
fn return_stmt(p: &mut Parser) -> ReturnStmt {
    todo!()
}

/// One item on the left of a `=`, before we know whether there is a `=` at all.
enum TargetItem {
    Decl(Decl),
    Discard(Span),
    Expr(ExprKind),
}

/// ```text
/// assign ::= target,+ "=" expr,+
/// decls  ::= decl,+
/// call   ::= proc_call
/// ```
///
/// All three start the same way: parse the prefix, then let the existence of `=` decide.
fn assign_or_decl(p: &mut Parser) -> StmtKind {
    todo!()
}

/// ```text
/// target_item ::= "_" | decl | expr
/// ```
fn target_item(p: &mut Parser) -> TargetItem {
    todo!()
}

/// Check after the fact that an item can be assigned to.
///
/// ```text
/// target ::= "_" | decl | ident | primary "[" expr "]"
/// ```
fn into_target(p: &mut Parser, item: TargetItem) -> TargetKind {
    todo!()
}

/// ```text
/// decl ::= ident ":" type
/// ```
fn decl(p: &mut Parser) -> Decl {
    todo!()
}

// ---- types ----

/// Whether `[expr]` dimensions are allowed. Globals must be declared unsized.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Sizes {
    Allowed,
    Forbidden,
}

/// ```text
/// type ::= ("int" | "bool") ("[" expr? "]")*
/// ```
///
/// The first dimension written is the outermost array: `int[3][4]` is an array of 3 `int[4]`s.
fn ty(p: &mut Parser, sizes: Sizes) -> TypeKind {
    todo!()
}

// ---- expressions ----

/// ```text
/// expr ::= unop expr | expr binop expr | primary
/// ```
pub fn expr(p: &mut Parser) -> ExprKind {
    todo!()
}

/// The Pratt loop behind [`expr`]; builds `Unary` and `Binary` nodes.
///
/// `negated` says the expression is the operand of a unary `-`, the one place the literal
/// `9223372036854775808` may be written.
///
/// Recursion point: needs `ensure_sufficient_stack`.
fn expr_bp(p: &mut Parser, min_bp: u8, negated: bool) -> ExprKind {
    todo!()
}

/// ```text
/// unop ::= "-" | "!"
/// ```
fn unary_op(p: &mut Parser) -> UOp {
    todo!()
}

/// ```text
/// primary ::= literal | ident | proc_call | length_call | "(" expr ")" | primary "[" expr "]"
/// ```
fn primary(p: &mut Parser, negated: bool) -> ExprKind {
    todo!()
}

/// The `"[" expr "]"` after something being indexed.
fn index_suffix(p: &mut Parser) -> ExprKind {
    todo!()
}

/// ```text
/// proc_call ::= ident "(" expr,* ")"
/// ```
fn proc_call(p: &mut Parser) -> ProcCall {
    todo!()
}

/// ```text
/// length_call ::= "length" "(" expr ")"
/// ```
fn length_call(p: &mut Parser) -> LengthCall {
    todo!()
}

// ---- literals & identifiers ----

/// Consume an identifier the caller has already checked for.
fn ident_at(p: &mut Parser) -> Ident {
    todo!()
}

/// Consume an identifier, reporting if there isn't one.
fn ident(p: &mut Parser) -> Option<Ident> {
    todo!()
}

/// Consume a literal the caller has already checked for.
///
/// ```text
/// literal ::= int_literal | bool_literal | char_literal | str_literal | array_lit
/// ```
fn lit_at(p: &mut Parser) -> LitKind {
    todo!()
}

/// Consume an integer literal the caller has already checked for.
fn int_lit_at(p: &mut Parser) -> IntLit {
    todo!()
}

/// ```text
/// array_lit ::= "{" (expr ("," expr)* ","?)? "}"
/// ```
fn array_lit(p: &mut Parser) -> ArrayLit {
    todo!()
}
