//! The Eta grammar
#![feature(const_trait_impl, const_convert)]

use etac_ast::*;
use etac_errors::build_err;
use etac_lexer::{SpannedToken, Token, TokenKind as Tk};
use etac_parse::{Expected, ListType, PResult, Parser, TokenSet};
use etac_source::Span;

// ------------------ SETS ------------------ //

/// Tokens that can begin a literal.
const LIT_FIRST: TokenSet = TokenSet::new(&[
    Tk::Minus,
    Tk::IntLiteral,
    Tk::BoolLiteral,
    Tk::CharLiteral,
    Tk::StrLiteral,
    Tk::LCurly, /* arr_lit */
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
    Tk::LCurly,
    Tk::Identifier,
    Tk::Discard,
]);

/// Tokens that can begin a top-level item.
const ITEM_FIRST: TokenSet = TokenSet::new(&[Tk::Identifier, Tk::KwUse]);

/// A declaration starts with an identifier; the `:` is resolved by lookahead.
const DECL_FIRST: TokenSet = TokenSet::new(&[Tk::Identifier]);

/// Where a statement can end.
const STMT_FOLLOW: TokenSet = TokenSet::new(&[Tk::SemiColon, Tk::RCurly, Tk::KwElse]).union(STMT_FIRST);

// ------------------- HELPERS -------------------- //

/// Is the cursor at the start of an item?
///
/// - `use`
/// - `name:`
/// - `name()`
/// - `name(arg:`
///
/// _`name(` with anything else after it is a call._
fn at_item(p: &Parser) -> bool {
    p.at(Tk::KwUse)
        || p.matches([[Tk::Identifier].into(), [Tk::Colon].into()])
        || p.matches([[Tk::Identifier].into(), [Tk::LParen].into(), [Tk::RParen].into()])
        || p.matches([
            [Tk::Identifier].into(),
            [Tk::LParen].into(),
            [Tk::Identifier].into(),
            [Tk::Colon].into(),
        ])
}

/// Skip to the start of an item, a token in `also`, or `EOF`.
///
/// Steps over balanced `{ .. }`, so the contents of a body that is being skipped don't look like items.
fn skip_to_item(p: &mut Parser, also: TokenSet) -> Span {
    let m = p.start();
    while p.has_tokens() && !p.at_any(also) && !at_item(p) {
        if p.at(Tk::LCurly) {
            p.skip_tok();
            p.skip_until([Tk::RCurly].into());
            if p.at(Tk::RCurly) {
                p.skip_tok();
            }
        } else {
            p.skip_tok();
        }
    }
    p.finish(m)
}

/// Report that an item was expected, then skip to the next one.
///
/// `after_name` is what can follow the name of an item.
fn err_item(p: &mut Parser, what: Expected, after_name: TokenSet) -> Error {
    let m = p.start();

    // a name is a fine way to start an item, the problem is what comes after it
    let err = if p.at(Tk::Identifier) {
        let name = p.cur_span();
        p.skip_tok();
        p.expected(Expected::Set(after_name)).label(name, "after this name")
    } else {
        let err = p.expected(what);
        if p.at_any(TYPE_FIRST) {
            err.note("a type goes after a `:`, like `x: int` or `f(): int`")
        } else if p.at(Tk::KwLength) {
            err.note("`length` is a keyword, so it can't be used as a name")
        } else if p.at_any([Tk::KwIf, Tk::KwElse, Tk::KwWhile, Tk::KwReturn].into()) {
            err.note("statements can only appear inside a method")
        } else {
            err
        }
    };
    let reported = err.emit(p);

    skip_to_item(p, TokenSet::EMPTY);
    p.error_node(p.finish(m), reported)
}

/// Forces parser to consume past `before` to ensure we don't hang
fn force_progress(p: &mut Parser, before: usize) {
    if p.pos() == before && p.has_tokens() {
        p.skip_tok();
    }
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
    let mut definitions = Vec::new();

    while p.has_tokens() {
        let start = p.pos();

        // report that uses must come first, but continue normally
        if p.at(Tk::KwUse) {
            if let Ok(u) = use_stmt(p) {
                p.reject(
                    build_err(
                        u.span(),
                        "`use` must come before definitions",
                        "`use` is not allowed here",
                    )
                    .add_note("move this `use` to the top of the file"),
                );
                uses.push(u);
            }
            continue;
        }

        definitions.push(definition(p));
        force_progress(p, start);
    }

    if definitions.is_empty() {
        p.reject(build_err(
            p.missing_tok_span(),
            "a program must contain at least one definition",
            "expected a method or global definition",
        ));
    }

    Program {
        node: p.node(p.finish(m)),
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
        p.reject(build_err(
            p.missing_tok_span(),
            "an interface must declare at least one method",
            "expected a method declaration",
        ));
    }

    Interface { node: p.node(p.finish(m)), items: items.into() }
}

/// ```text
/// use ::= "use" ident ";"?
/// ```
fn use_stmt(p: &mut Parser) -> PResult<Use> {
    let m = p.start();

    // "use"
    p.bump(Tk::KwUse);

    // ident, unless it's the name of the next item
    if !p.at(Tk::Identifier) || at_item(p) {
        let err = if p.at(Tk::SemiColon) || !p.has_tokens() || at_item(p) {
            p.syntax_err(
                p.missing_tok_span(),
                "expected the name of an interface after `use`",
                "expected a name here",
            )
        } else {
            p.syntax_err(
                p.cur_span(),
                format!("expected the name of an interface, found {}", p.cur()),
                "expected a name",
            )
        };
        let reported = err
            .note("`use` takes the name of an interface file without its extension, like `use io`")
            .emit(p);
        skip_to_item(p, [Tk::SemiColon].into());
        p.eat(Tk::SemiColon);
        return Err(reported);
    }
    let interface = ident_at(p);
    p.eat(Tk::SemiColon);
    Ok(Use { node: p.node(p.finish(m)), interface })
}

/// ```text
/// definition ::= method | glob_decl
/// ```
fn definition(p: &mut Parser) -> DefinitionKind {
    match p.slice::<2>() {
        [Tk::Identifier, Tk::LParen] => DefinitionKind::Method(method(p)),
        [Tk::Identifier, Tk::Colon] => DefinitionKind::GlobDecl(glob_decl(p)),
        _ => DefinitionKind::Error(err_item(p, Expected::Definition, [Tk::LParen, Tk::Colon].into())),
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
            if p.at(Tk::LCurly) {
                let body = block(p);
                p.reject(
                    build_err(
                        body.span(),
                        "an interface can not implement a method",
                        "this body is not allowed here",
                    )
                    .add_label(decl.span(), "declared here")
                    .add_note("interfaces only declare methods, move the body into an `.eta` file"),
                );
            }
            p.eat(Tk::SemiColon);
            InterfaceItemKind::MethodDecl(decl)
        }
        // neither of these belong here however they're written, so skip them whole instead of also
        // reporting what's wrong inside
        [Tk::Identifier, Tk::Colon] => {
            let m = p.start();
            p.bump(Tk::Identifier);
            p.bump(Tk::Colon);
            skip_to_item(p, [Tk::SemiColon].into());
            p.eat(Tk::SemiColon);
            let span = p.finish(m);
            let reported = p.reject(
                build_err(span, "an interface can not declare a global", "global not allowed here")
                    .add_note("interfaces only declare methods, move this global into an `.eta` file"),
            );
            InterfaceItemKind::Error(p.error_node(span, reported))
        }
        [Tk::KwUse, _] => {
            let m = p.start();
            p.bump(Tk::KwUse);
            skip_to_item(p, [Tk::SemiColon].into());
            p.eat(Tk::SemiColon);
            let span = p.finish(m);
            let reported = p.reject(
                build_err(
                    span,
                    "an interface can not `use` another interface",
                    "`use` is not allowed here",
                )
                .add_note("interfaces only declare methods, move this `use` into the `.eta` file that needs it"),
            );
            InterfaceItemKind::Error(p.error_node(span, reported))
        }
        _ => InterfaceItemKind::Error(err_item(p, Expected::InterfaceItem, [Tk::LParen].into())),
    }
}

/// ```text
/// method ::= method_decl block
/// ```
fn method(p: &mut Parser) -> Method {
    let m = p.start();

    let decl = method_decl(p);

    let body = match p.slice::<1>() {
        [Tk::LCurly] => MethodBodyKind::Block(block(p)),
        _ => {
            let end = p.missing_tok_span();

            // which of these it is depends on whether there's a body further on
            let mut junk_before_body = p.expected(Expected::Tok(Tk::LCurly));
            if p.at_any(TYPE_FIRST) {
                junk_before_body = junk_before_body.note("return types go after a `:`, like `f(): int`");
            }
            let no_body = p
                .syntax_err(end, "this method has no body", format!("expected {}", Tk::LCurly))
                .label(decl.span(), "declared here")
                .note("a method can be used before it is defined, so there is no need to forward declare it")
                .note("move method declarations to an interface (`.eti`)");

            let skipped = skip_to_item(p, [Tk::LCurly].into());

            if p.at(Tk::LCurly) {
                junk_before_body.emit(p);
                MethodBodyKind::Block(block(p))
            } else {
                let reported = no_body.emit(p);
                MethodBodyKind::Error(p.error_node(skipped, reported))
            }
        }
    };

    Method { node: p.node(p.finish(m)), decl, body }
}

/// ```text
/// method_decl ::= ident "(" decl,* ")" (":" type,+)?
/// ```
fn method_decl(p: &mut Parser) -> MethodDecl {
    let m = p.start();

    let id = ident_at(p);

    let params = match p.slice::<1>() {
        [Tk::LParen] => {
            let open = p.bump(Tk::LParen).span;
            // `{` so that an unclosed `(` doesn't take the body with it
            let saved = p.enter_recovery([Tk::RParen, Tk::Comma, Tk::LCurly].into());
            let params = p.seperated(
                /* by */ Tk::Comma,
                /* first */ DECL_FIRST,
                /* close */ [Tk::RParen].into(),
                /* error */ Expected::Param,
                /* list */ ListType::Any,
                /* elem */ |p| Some(decl(p)),
            );
            p.expect_close(Tk::RParen, open, "method parameters");
            p.leave_recovery(saved);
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
            /* first */ TYPE_FIRST,
            /* close */ ITEM_FIRST.union([Tk::LCurly, Tk::SemiColon]),
            /* error */ Expected::Type,
            /* list */ ListType::NonEmpty,
            /* elem */ |p| Some(ty(p, Sizes::Allowed)),
        )
    } else {
        Vec::new()
    };

    MethodDecl {
        node: p.node(p.finish(m)),
        id,
        params: params.into(),
        ret_types: ret_types.into(),
    }
}

/// ```text
/// glob_decl ::= ident ":" type ("=" glob_decl_value)? ";"?
/// ```
fn glob_decl(p: &mut Parser) -> GlobDecl {
    let m = p.start();

    let id = ident_at(p);
    p.bump(Tk::Colon);
    let typ = ty(p, Sizes::Forbidden);
    let val = if p.at(Tk::Assign) {
        glob_init(p, &typ).ok()
    } else {
        None
    };
    p.eat(Tk::SemiColon);

    GlobDecl { node: p.node(p.finish(m)), id, typ, val }
}

/// ```text
/// glob_init ::= "=" glob_decl_value
/// ```
fn glob_init(p: &mut Parser, typ: &TypeKind) -> PResult<LitKind> {
    /// Tokens after a literal that make it part of a bigger expression.
    const EXPR_CONT: TokenSet = TokenSet::new(&[
        Tk::Star,
        Tk::HMul,
        Tk::FSlash,
        Tk::Percent,
        Tk::Plus,
        Tk::Minus,
        Tk::Lt,
        Tk::Le,
        Tk::Gt,
        Tk::Ge,
        Tk::EqEq,
        Tk::Neq,
        Tk::Land,
        Tk::Lor,
        Tk::LBracket,
        Tk::LParen,
    ]);
    const ONLY_LITERALS: &str = "a global can only be initialized with an integer, character or boolean literal";

    let m = p.start();
    p.bump(Tk::Assign);

    // nothing is allowed here, so don't also report what's wrong with the value
    if let TypeKind::Array(_) = typ {
        skip_glob_value(p);
        return Err(p.reject(
            build_err(
                p.finish(m),
                "a global array can not be initialized",
                "remove this initializer",
            )
            .add_label(typ.span(), "this is an array type")
            .add_note("assign to it inside a method instead"),
        ));
    }

    let lit = match p.cur() {
        Tk::Minus | Tk::IntLiteral => int_lit(p),
        Tk::BoolLiteral => {
            let SpannedToken { span, tok } = p.bump(Tk::BoolLiteral);
            let Token::BoolLiteral(value) = tok else { unreachable!() };
            Ok(LitKind::Bool(BoolLit { node: p.node(span), value }))
        }
        Tk::CharLiteral => {
            let SpannedToken { span, tok } = p.bump(Tk::CharLiteral);
            let Token::CharLiteral(value) = tok else { unreachable!() };
            Ok(LitKind::Char(CharLit { node: p.node(span), value }))
        }
        _ => {
            let what = match typ {
                TypeKind::Int(_) => Expected::Tok(Tk::IntLiteral),
                TypeKind::Bool(_) => Expected::Tok(Tk::BoolLiteral),
                TypeKind::Array(_) | TypeKind::Error(_) => Expected::GlobalInit,
            };
            let err = if p.at(Tk::SemiColon) || !p.has_tokens() || at_glob_end(p) {
                p.syntax_err(
                    p.missing_tok_span(),
                    format!("expected {what} after `=`"),
                    format!("expected {what} here"),
                )
            } else {
                p.expected(what).note(ONLY_LITERALS)
            };
            Err(err.emit(p))
        }
    };

    if lit.is_ok() && p.at_any(EXPR_CONT) {
        let reported = p
            .syntax_err(
                p.cur_span(),
                "a global can not be initialized with an expression",
                "the initializer must end before this",
            )
            .note(ONLY_LITERALS)
            .emit(p);
        skip_glob_value(p);
        return Err(reported);
    }
    if lit.is_err() {
        skip_glob_value(p);
    }
    lit
}

/// Is the cursor at the item after a global?
///
/// Like `at_item`, but right after `=`, a lone `f()` is more likely to be a call than a method, so that needs a `{` or
/// `:` after it.
fn at_glob_end(p: &Parser) -> bool {
    at_item(p)
        && (!p.matches([[Tk::Identifier].into(), [Tk::LParen].into(), [Tk::RParen].into()])
            || p.lookahead_at::<3>(Tk::LCurly)
            || p.lookahead_at::<3>(Tk::Colon))
}

/// Skip whatever was written as the value of a global, up to a `;`, the next item, or `EOF`.
fn skip_glob_value(p: &mut Parser) {
    loop {
        p.skip_until(ITEM_FIRST.union([Tk::SemiColon]));
        if !p.at(Tk::Identifier) || at_glob_end(p) {
            break;
        }
        p.skip_tok();
    }
}

// ---- statements ----

/// ```text
/// block ::= "{" (stmt ";"?)* "}"
/// ```
///
/// Stray `;`s are empty statements. `return` must be the last statement.
fn block(p: &mut Parser) -> Block {
    let m = p.start();
    let open = p.bump(Tk::LCurly);

    let saved = p.enter_recovery(STMT_FOLLOW);
    let mut returned = None;
    let mut stmts = Vec::new();
    let mut return_error = None;
    let mut post_ret_stmts = 0;

    while !p.at(Tk::RCurly) && p.has_tokens() {
        if p.eat(Tk::SemiColon) {
            continue;
        }

        let before = p.pos();
        let s = stmt(p);

        match (&s, returned, &mut return_error) {
            (StmtKind::Return(r), None, None) => returned = Some(r.span()),
            (_, Some(ret_span), None) => 
                return_error = Some(build_err(s.span(), "this statement is unreachable", "unreachable").add_label(ret_span, "the block already returned here").add_note("`return` must be the last statement in a block")),
            (_, _, Some(mut d)) => {
                post_ret_stmts += 1;
                d.span_mut().unwrap().end = s.span().end;
                if post_ret_stmts > 1 {
                    d.set_message("these statements are unreachable");
                }
            }
            (_, _, _) => unreachable!()
        }
        stmts.push(s);
        p.eat(Tk::SemiColon);
        force_progress(p, before);
    }
     p.leave_recovery(saved);
     p.expect_close(Tk::RCurly, open.span, "block");
     Block {
         node: p.node(p.finish(m)),
         stmts: stmts.into(),
     }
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
fn ident(p: &mut Parser) -> PResult<Ident> {
    todo!()
}

/// Consume a literal the caller has already checked for.
///
/// ```text
/// literal ::= neg_int_literal | int_literal | bool_literal | char_literal | str_literal | array_lit
/// ```
fn literal(p: &mut Parser) -> PResult<LitKind> {
    todo!()
}

/// Consume an int / neg int.
fn int_lit(p: &mut Parser) -> PResult<LitKind> {
    let m = p.start();

    let mut neg = false;
    while p.eat(Tk::Minus) {
        neg.toggle();
    }

    if !p.at(Tk::IntLiteral) {
        return Err(p.expected(Expected::Tok(Tk::IntLiteral)).emit(p));
    }

    let Token::IntLiteral(value) = p.bump(Tk::IntLiteral).tok else {
        unreachable!()
    };

    let span = p.finish(m);

    if neg {
        return Ok(LitKind::NegInt(NegIntLit { node: p.node(span), value }));
    }

    // lexer accepts MAX_INT + 1, reject here
    if value > i64::MAX as u64 {
        return Err(p.reject(
            build_err(
                span,
                "illegal integer literal: this integer literal is too large to be stored in any Eta type",
                "this integer is too large",
            )
            .add_note("an `int` is 64 bits: from -9223372036854775808 to 9223372036854775807"),
        ));
    }

    Ok(LitKind::Int(IntLit { node: p.node(span), value }))
}

/// ```text
/// array_lit ::= "{" (expr ("," expr)* ","?)? "}"
/// ```
fn array_lit(p: &mut Parser) -> ArrayLit {
    todo!()
}
