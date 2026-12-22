//! The Eta grammar

use crate::{Expected, ListType, Parser, TokenSet};
use etac_ast::*;
use etac_errors::build_err;
use etac_lexer::TokenKind as Tk;
use etac_source::Span;
use std::sync::atomic::{AtomicU32, Ordering};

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
    while p.has_tokens() {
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
    if p.pos() == before && p.has_tokens() {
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
    while p.has_tokens() {
        // report that uses must come first, but continue normally
        if p.at(Tk::KwUse) {
            let at = p.cur_span();
            let u = use_stmt(p);
            p.report(
                build_err(
                    u.as_ref().map_or(at, |u| u.span()),
                    "`use` must come before definitions",
                    "`use` is not allowed here",
                )
                .add_note("move this `use` to the top of the file"),
            );
            uses.extend(u);
            continue;
        }

        v.push(definition(p));
        force_progress(p, start);
    }

    if definitions.is_empty() {
        p.report(build_err(
            p.missing_tok_span(),
            "a program must contain at least one definition",
            "expected a method or global definition",
        ));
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
    let m = p.start();

    let mut items = Vec::new();

    while p.has_tokens() {
        let start = p.pos();
        items.push(interface_item(p));
        force_progress(p, start);
    }

    if items.is_empty() {
        p.report(build_err(
            p.missing_tok_span(),
            "an interface must declare at least one method",
            "expected a method definition",
        ));
    }

    Interface { node: node(p.finish(m)), items: items.into() }
}

/// ```text
/// use ::= "use" ident ";"?
/// ```
///
/// `None` when there was no name to import.
fn use_stmt(p: &mut Parser) -> Option<Use> {
    let m = p.start();

    // "use"
    p.bump(Tk::KwUse);

    // ident
    let Some(interface) = ident(p) else {
        const STOP: TokenSet = ITEM_FIRST.union([Tk::SemiColon]);
        p.skip_until(STOP);
        p.eat(Tk::SemiColon);
        return None;
    };
    p.eat(Tk::SemiColon);
    Some(Use { node: node(p.finish(m)), interface })
}

/// ```text
/// definition ::= method | glob_decl
/// ```
fn definition(p: &mut Parser) -> DefinitionKind {
    match p.slice::<2>() {
        [Tk::Identifier, Tk::LParen] => DefinitionKind::Method(method(p)),
        [Tk::Identifier, Tk::Colon] => DefinitionKind::GlobDecl(glob_decl(p)),
        _ => {
            p.err_expected(Expected::Definition);
            DefinitionKind::Error(Error { node: node(skip_to_item(p, TokenSet::EMPTY)) })
        }
    }
}

/// ```text
/// interface_item ::= method_decl ";"?
/// ```
fn interface_item(p: &mut Parser) -> InterfaceItemKind {
    match p.slice::<2>() {
        [Tk::Identifier, Tk::LParen] => {
            let decl = method_decl(p);
            // report a following block
            if p.at(Tk::BlockOpen) {
                let body = block(p);
                p.report(
                    build_err(
                        body.span(),
                        "interfaces can not supply implementations",
                        "this implementation",
                    )
                    .add_label(decl.span(), "declared here")
                    .add_note("interfaces can only declare method; only `.eta` files can implement them"),
                );
            }
            p.eat(Tk::SemiColon);
            InterfaceItemKind::MethodDecl(decl)
        }
        [Tk::Identifier, Tk::Colon] => {
            let g = glob_decl(p);
            p.report(
                build_err(
                    g.span(),
                    "an interface cannot declare a global",
                    "global declaration not allowed in an interface",
                )
                .add_note("move this global into the `.eta` file that defines it"),
            );
            InterfaceItemKind::Error(Error { node: node(g.span()) })
        }
        [Tk::KwUse, _] => {
            let at = p.cur_span();
            let u = use_stmt(p);
            let uspan = u.as_ref().map_or(at, |u| u.span());
            p.report(build_err(
                uspan,
                "an interface cannot `use` another interface",
                "`use` is not allowed here",
            ));
            InterfaceItemKind::Error(Error { node: node(uspan) })
        }
        _ => {
            p.err_expected(Expected::InterfaceItem);
            InterfaceItemKind::Error(Error { node: node(skip_to_item(p, TokenSet::EMPTY)) })
        }
    }
}

/// ```text
/// method ::= method_decl block
/// ```
fn method(p: &mut Parser) -> Method {
    let m = p.start();

    let decl = method_decl(p);

    let body = match p.slice::<1>() {
        [Tk::BlockOpen] => MethodBodyKind::Block(block(p)),
        _ => {
            p.report(
                build_err(
                    p.missing_tok_span(),
                    "this method has no body",
                    format!("expected {}", Tk::BlockOpen),
                )
                .add_label(decl.span(), "declared here")
                .add_note("a method can be used before it is defined, so there is no need to forward declare it")
                .add_note("move method declarations to an interface (`.eti`)"),
            );
            MethodBodyKind::Error(Error { node: node(skip_to_item(p, [Tk::BlockOpen].into())) })
        }
    };

    Method { node: node(p.finish(m)), decl, body }
}

/// ```text
/// method_decl ::= ident "(" decl,* ")" (":" type,+)?
/// ```
fn method_decl(p: &mut Parser) -> MethodDecl {
    let m = p.start();

    let id = ident_at(p);

    let params = match p.slice::<1>() {
        [Tk::LParen] => {
            let open = p.bump(Tk::LParen);
            let saved = p.enter_recovery([Tk::RParen, Tk::Comma].into());
            let params = p.seperated(
                /* by */ Tk::Comma,
                /* close */ [Tk::RParen].into(),
                /* first */ DECL_FIRST,
                /* error */ Expected::Param,
                /* list */ ListType::Any,
                /* elem */ |p| Some(decl(p)),
            );
            p.leave_recovery(saved);
            p.expect_close(Tk::RParen, open, "method parameters");
            params
        }
        _ => {
            let _result = p.expect(Tk::LParen);
            Vec::new()
        }
    };

    let ret_types = if p.eat(Tk::Colon) {
        p.seperated(
            /* by */ Tk::Comma,
            /* close */ ITEM_FIRST.union([Tk::BlockOpen]),
            /* first */ TYPE_FIRST,
            /* error */ Expected::Type,
            /* list */ ListType::NonEmpty,
            /* elem */ |p| Some(ty(p, Sizes::Allowed)),
        )
    } else {
        Vec::new()
    };

    MethodDecl {
        node: node(p.finish(m)),
        id,
        params: params.into(),
        ret_types: ret_types.into(),
    }
}

/// ```text
/// glob_decl ::= ident ":" type ("=" glob_decl_value)? ";"?
/// ```
fn glob_decl(p: &mut Parser) -> GlobDecl {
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
/// literal ::= neg_int_literal | int_literal | bool_literal | char_literal | str_literal | array_lit
/// ```
fn lit_at(p: &mut Parser) -> LitKind {
    todo!()
}

/// ```text
/// array_lit ::= "{" (expr ("," expr)* ","?)? "}"
/// ```
fn array_lit(p: &mut Parser) -> ArrayLit {
    todo!()
}
