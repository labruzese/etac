//! The Eta grammar
#![feature(const_trait_impl)]

use etac_ast::*;
use etac_errors::build_err;
use etac_lexer::{SpannedToken, Token, TokenKind as Tk};
use etac_parse::{Expected, List, ListType, Marker, PResult, Parser, Syntax, TokenSet};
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

/// Tokens that recovery inside a statement won't skip.
///
/// Unlike `STMT_FOLLOW`, this leaves out the tokens that can also be part of an expression. Otherwise `a[i j]` would
/// stop at `j` and never find the `]`.
const STMT_RECOVERY: TokenSet = TokenSet::new(&[
    Tk::SemiColon,
    Tk::RCurly,
    Tk::KwIf,
    Tk::KwElse,
    Tk::KwWhile,
    Tk::KwReturn,
]);

// -------------------- SYNTAX -------------------- //

const TYPE: Syntax = Syntax { what: Expected::Type, first: TYPE_FIRST };
const PARAM: Syntax = Syntax { what: Expected::Param, first: DECL_FIRST };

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
    matches!(
        p.rest(),
        [Tk::KwUse, ..]
            | [Tk::Identifier, Tk::Colon, ..]
            | [Tk::Identifier, Tk::LParen, Tk::RParen, ..]
            | [Tk::Identifier, Tk::LParen, Tk::Identifier, Tk::Colon, ..]
    )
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
            // a stray `)` or `]` also stops `skip_until`, but we're still inside the braces
            while p.at_any([Tk::RParen, Tk::RSquare].into()) {
                p.skip_tok();
                p.skip_until([Tk::RCurly].into());
            }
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
    let mut has_definition = false;
    let definitions = p.repeat(TokenSet::EMPTY, |p| {
        // report that uses must come first, but continue normally
        if p.at(Tk::KwUse) {
            if let Ok(u) = use_stmt(p) {
                // junk between two `use`s was already reported, and doesn't make the second one out of order
                if has_definition {
                    p.reject(
                        build_err(
                            u.span(),
                            "`use` must come before definitions",
                            "`use` is not allowed here",
                        )
                        .add_note("move this `use` to the top of the file"),
                    );
                }
                uses.push(u);
            }
            return None;
        }

        let def = definition(p);
        has_definition |= !matches!(def, DefinitionKind::Error(_));
        Some(def)
    });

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

    let items = p.repeat(TokenSet::EMPTY, |p| Some(interface_item(p)));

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
        let err = if p.at(Tk::SemiColon) || at_item(p) {
            p.missing(Expected::InterfaceName)
        } else {
            p.expected(Expected::InterfaceName)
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
    match p.rest() {
        [Tk::Identifier, Tk::LParen, ..] => DefinitionKind::Method(method(p)),
        [Tk::Identifier, Tk::Colon, ..] => DefinitionKind::GlobDecl(glob_decl(p)),
        _ => DefinitionKind::Error(err_item(p, Expected::Definition, [Tk::LParen, Tk::Colon].into())),
    }
}

/// ```text
/// interface_item ::= method_decl ";"?
/// ```
fn interface_item(p: &mut Parser) -> InterfaceItemKind {
    match p.rest() {
        [Tk::Identifier, Tk::LParen, ..] => {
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
        [Tk::Identifier, Tk::Colon, ..] => {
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
        [Tk::KwUse, ..] => {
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

    let body = match p.cur() {
        Tk::LCurly => MethodBodyKind::Block(block(p)),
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

    // `{` so that an unclosed `(` doesn't take the body with it
    let params = p.with_recovery([Tk::LCurly].into(), |p| {
        p.delimited(Tk::LParen, Tk::RParen, "method parameters", |p| {
            let params = List {
                elem: PARAM,
                sep: Tk::Comma,
                close: [Tk::RParen].into(),
                shape: ListType::Any,
            };
            p.list(params, |p| param(p).ok())
        })
    });

    let ret_types = if p.eat(Tk::Colon) {
        let types = List {
            elem: TYPE,
            sep: Tk::Comma,
            close: ITEM_FIRST.union([Tk::LCurly, Tk::SemiColon]),
            shape: ListType::NonEmpty,
        };
        // `list` only keeps recovery from skipping the `,`, and a bad type shouldn't take the body with it
        p.with_recovery(types.close, |p| p.list(types, |p| Some(ty(p, Sizes::Forbidden))))
    } else {
        Vec::new()
    };

    MethodDecl {
        node: p.node(p.finish(m)),
        id,
        params: params.unwrap_or_default().into(),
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
    // so that a bad type doesn't take the initializer or the next item with it
    let typ = p.with_recovery(ITEM_FIRST.union([Tk::Assign, Tk::SemiColon]), |p| {
        ty(p, Sizes::Forbidden)
    });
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
        Tk::LSquare,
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
        Tk::Minus | Tk::IntLiteral | Tk::BoolLiteral | Tk::CharLiteral => literal(p),
        _ => {
            let what = match typ {
                TypeKind::Int(_) => Expected::Tok(Tk::IntLiteral),
                TypeKind::Bool(_) => Expected::Tok(Tk::BoolLiteral),
                TypeKind::Array(_) | TypeKind::Error(_) => Expected::GlobalInit,
            };
            let err = if p.at(Tk::SemiColon) || !p.has_tokens() || at_glob_end(p) {
                p.missing(what)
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
    match p.rest() {
        [Tk::Identifier, Tk::LParen, Tk::RParen, next, ..] => matches!(next, Tk::LCurly | Tk::Colon),
        _ => at_item(p),
    }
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
const NAME_FIRST: &str = "the name comes first in a declaration, like `x: int`";

/// ```text
/// block ::= "{" (stmt ";"?)* "}"
/// ```
///
/// Stray `;`s are empty statements. `return` must be the last statement.
fn block(p: &mut Parser) -> Block {
    let m = p.start();

    let mut returned = None;
    let mut return_error = None;

    let stmts = p.delimited(Tk::LCurly, Tk::RCurly, "block", |p| {
        p.with_recovery(STMT_RECOVERY, |p| {
            p.repeat([Tk::RCurly].into(), |p| {
                if p.eat(Tk::SemiColon) {
                    return None;
                }

                // `if` takes the `else` that belongs to it, so this one doesn't. what's after it is still a statement
                if p.at(Tk::KwElse) {
                    p.syntax_err(p.cur_span(), "`else` without an `if`", "this doesn't belong to an `if`")
                        .note("`else` must come right after the body of an `if`, without a `;` in between")
                        .emit(p);
                    p.skip_tok();
                    return None;
                }

                let s = stmt(p);

                match (&s, returned, &mut return_error) {
                    // already has an error
                    (StmtKind::Error(_), ..) => {}
                    (StmtKind::Return(r), None, None) => returned = Some(r.span()),
                    (_, Some(ret_span), None) => {
                        return_error = Some(
                            build_err(s.span(), "this statement is unreachable", "unreachable")
                                .add_label(ret_span, "the block already returned here")
                                .add_note("`return` must be the last statement in a block"),
                        )
                    }
                    (.., Some(d)) => {
                        d.span_mut().unwrap().end = s.span().end;
                        d.set_message("these statements are unreachable");
                    }
                    (_, None, None) => {}
                }
                p.eat(Tk::SemiColon);
                Some(s)
            })
        })
    });

    if let Some(d) = return_error {
        p.reject(d);
    }

    Block {
        node: p.node(p.finish(m)),
        stmts: stmts.unwrap_or_default().into(),
    }
}

/// ```text
/// stmt ::= if | while | return | block | assign | decls | call
/// ```
fn stmt(p: &mut Parser) -> StmtKind {
    match p.cur() {
        Tk::KwIf => StmtKind::If(if_stmt(p)),
        Tk::KwWhile => StmtKind::While(while_stmt(p)),
        Tk::KwReturn => StmtKind::Return(return_stmt(p)),
        Tk::LCurly => StmtKind::Block(block(p)),
        k if k == Tk::Discard || EXPR_FIRST.contains(k) => assign_or_decl(p),
        _ => {
            let mut err = p.expected(Expected::Stmt);
            if p.at_any(TYPE_FIRST) {
                err = err.note(NAME_FIRST);
            }
            let reported = err.emit(p);
            let skipped = p.skip_until(STMT_FOLLOW);
            StmtKind::Error(p.error_node(skipped, reported))
        }
    }
}

/// ```text
/// if ::= "if" expr stmt ("else" stmt)?
/// ```
///
/// `else` binds to the nearest `if`.
fn if_stmt(p: &mut Parser) -> IfStmt {
    let m = p.start();
    p.bump(Tk::KwIf);

    let cond = condition(p);
    let then_branch = body(p);

    // `if c x = 1; else ..`, the `;` would end the `if` and leave the `else` with nothing to belong to
    if let [Tk::SemiColon, Tk::KwElse, ..] = p.rest() {
        p.syntax_err(p.cur_span(), "unexpected `;` before `else`", "remove this `;`")
            .emit(p);
        p.skip_tok();
    }

    let else_branch = p.eat(Tk::KwElse).then(|| Box::new(body(p)));

    IfStmt {
        node: p.node(p.finish(m)),
        cond: Box::new(cond),
        then_branch: Box::new(then_branch),
        else_branch,
    }
}

/// ```text
/// while ::= "while" expr stmt
/// ```
fn while_stmt(p: &mut Parser) -> WhileStmt {
    let m = p.start();
    p.bump(Tk::KwWhile);

    let cond = condition(p);
    let body = body(p);

    WhileStmt {
        node: p.node(p.finish(m)),
        cond: Box::new(cond),
        body: Box::new(body),
    }
}

/// The `stmt` that an `if`, `else` or `while` runs.
///
/// Any statement but a `return`, that can only be written inside of a block.
fn body(p: &mut Parser) -> StmtKind {
    let s = stmt(p);
    if let StmtKind::Return(r) = &s {
        p.reject(
            build_err(
                r.span(),
                "`return` outside of a block",
                "this must be inside of a block",
            )
            .add_note("put `{` and `}` around it"),
        );
    }
    s
}

/// The `expr` of an `if` or `while`.
///
/// A `{` here is either an array literal or the body of a statement whose condition is missing.
fn condition(p: &mut Parser) -> ExprKind {
    if p.at(Tk::LCurly) && !at_array_condition(p) {
        let reported = p.missing(Expected::Expr).emit(p);
        return ExprKind::Error(p.error_node(p.missing_tok_span(), reported));
    }
    // the body is likely a block, so an error in here shouldn't skip into it
    p.with_recovery([Tk::LCurly].into(), expr)
}

/// Is the `{` at the cursor an array literal in a condition, and not the body?
///
/// It has to be the body if there's something in it that no expression contains, or if nothing after it could be the
/// body instead. So this is never wrong about a valid program.
fn at_array_condition(p: &Parser) -> bool {
    const NOT_IN_EXPR: TokenSet = TokenSet::new(&[
        Tk::Assign,
        Tk::Colon,
        Tk::SemiColon,
        Tk::Discard,
        Tk::KwIf,
        Tk::KwElse,
        Tk::KwWhile,
        Tk::KwReturn,
        Tk::KwUse,
        Tk::KwInt,
        Tk::KwBool,
    ]);
    const NOT_A_BODY: TokenSet = TokenSet::new(&[Tk::KwElse, Tk::SemiColon, Tk::RCurly, Tk::EOF]);

    let mut open = 0;
    for (i, &k) in p.rest().iter().enumerate() {
        match k {
            Tk::LParen | Tk::LSquare | Tk::LCurly => open += 1,
            Tk::RParen | Tk::RSquare | Tk::RCurly => open -= 1,
            k if NOT_IN_EXPR.contains(k) => return false,
            _ => {}
        }
        if open == 0 {
            return p.rest().get(i + 1).is_some_and(|&next| !NOT_A_BODY.contains(next));
        }
    }
    // never closed
    false
}

/// ```text
/// return ::= "return" expr,*
/// ```
fn return_stmt(p: &mut Parser) -> ReturnStmt {
    let m = p.start();
    p.bump(Tk::KwReturn);

    // a name or `{` can also start the next statement, but nothing can come after a `return` so it must be a value
    let shape = if p.at_any(EXPR_FIRST) {
        ListType::NonEmpty
    } else {
        ListType::Any
    };
    let values = List {
        elem: EXPR,
        sep: Tk::Comma,
        close: STMT_FOLLOW.union([Tk::EOF]),
        shape,
    };
    let values = p.list(values, |p| Some(expr(p)));

    ReturnStmt { node: p.node(p.finish(m)), values: values.into() }
}

/// One item on the left of a `=`, before we know whether there is a `=` at all.
enum TargetItem {
    Decl(Decl),
    Discard(Span),
    /// `(x)` or `(a[i])`. The parentheses don't get a node, so this is what tells it apart from `x`.
    Parens(Span),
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
    let m = p.start();
    let (first, first_span) = (p.cur(), p.cur_span());
    // right where an error left off, like the `x` in `5 $ x`. if it isn't a statement, that's likely the same problem
    let leftover = p.is_recovering();

    let items = p.with_recovery([Tk::Assign, Tk::Comma].into(), |p| {
        let mut items = vec![target_item(p)];
        while p.eat(Tk::Comma) {
            items.push(target_item(p));
        }
        items
    });

    // `;` is optional, so after `x = y` a line starting with `(` would be a call to `y`
    if matches!(first, Tk::LParen | Tk::StrLiteral) {
        p.syntax_err(
            first_span,
            format!("a statement can not begin with {first}"),
            "not allowed here",
        )
        .silence_if(leftover)
        .emit(p);
    }

    if p.at(Tk::Assign) {
        return StmtKind::Assign(assign(p, m, items));
    }

    if items.iter().all(|i| matches!(i, TargetItem::Decl(_))) {
        let decls = items.into_iter().filter_map(|i| match i {
            TargetItem::Decl(d) => Some(d),
            _ => None,
        });
        return StmtKind::Decls(MultiDeclStmt { decls: decls.collect(), node: p.node(p.finish(m)) });
    }

    // a call is the only expression that's also a statement
    let items = match <[_; 1]>::try_from(items) {
        Ok([TargetItem::Expr(ExprKind::Call(call))]) => return StmtKind::Call(call),
        Ok([TargetItem::Expr(ExprKind::Error(e))]) => return StmtKind::Error(e),
        Ok(item) => item.into(),
        Err(items) => items,
    };

    let err = match &items[..] {
        [TargetItem::Expr(ExprKind::Id(_))] => p.missing(Expected::Set([Tk::Colon, Tk::Assign, Tk::LParen].into())),
        [TargetItem::Expr(ExprKind::Index(_)) | TargetItem::Discard(_)] => p.missing(Expected::Tok(Tk::Assign)),
        [_] => p.syntax_err(
            p.finish(m),
            "this expression is not a statement",
            "expected a procedure call or an assignment",
        ),
        // `x, y: int`
        items if items.iter().any(|i| matches!(i, TargetItem::Decl(_))) => p
            .missing(Expected::Tok(Tk::Assign))
            .note("without a `=`, every variable needs a type, like `x: int, y: int`"),
        _ => p.missing(Expected::Tok(Tk::Assign)),
    };
    let reported = err.silence_if(leftover).emit(p);
    p.skip_until(STMT_FOLLOW);
    StmtKind::Error(p.error_node(p.finish(m), reported))
}

/// The rest of an assignment that starts at `m`, from the `=`.
fn assign(p: &mut Parser, m: Marker, items: Vec<TargetItem>) -> AssignStmt {
    // before the `=` is consumed, so that this is silent if there was already an error right before it
    let targets = items.into_iter().map(|i| into_target(p, i)).collect();
    let eq = p.bump(Tk::Assign).span;

    let values = List {
        elem: EXPR,
        sep: Tk::Comma,
        close: STMT_FOLLOW.union([Tk::Assign]),
        shape: ListType::NonEmpty,
    };
    let values = p.list(values, |p| Some(expr(p)));

    // `a = b = 1`, or the end of `x = 1 +` is missing and this is the next statement
    if p.at(Tk::Assign) {
        p.syntax_err(p.cur_span(), "an assignment can only have one `=`", "unexpected `=`")
            .label(eq, "the first one is here")
            .emit(p);
        p.skip_tok();
        p.skip_until(STMT_FOLLOW);
    }

    AssignStmt { node: p.node(p.finish(m)), targets, values: values.into() }
}

/// ```text
/// target_item ::= "_" | decl | expr
/// ```
fn target_item(p: &mut Parser) -> TargetItem {
    match p.rest() {
        [Tk::Discard, ..] => TargetItem::Discard(p.bump(Tk::Discard).span),
        // `x int` can only be a declaration without its `:`, which `decl` reports
        [Tk::Identifier, Tk::Colon | Tk::KwInt | Tk::KwBool, ..] => TargetItem::Decl(decl(p, Sizes::Allowed)),
        _ => {
            let m = p.start();
            let start = p.cur_span().start;
            match expr(p) {
                e @ (ExprKind::Id(_) | ExprKind::Index(_)) if e.span().start != start => {
                    TargetItem::Parens(p.finish(m))
                }
                e => TargetItem::Expr(e),
            }
        }
    }
}

/// Check after the fact that an item can be assigned to.
///
/// ```text
/// target ::= "_" | decl | ident | primary "[" expr "]"
/// ```
fn into_target(p: &mut Parser, item: TargetItem) -> TargetKind {
    match item {
        TargetItem::Decl(d) => TargetKind::Decl(d),
        TargetItem::Discard(span) => TargetKind::Discard(p.node(span)),
        TargetItem::Parens(span) => {
            let reported = p
                .syntax_err(
                    span,
                    "can not assign to an expression in parentheses",
                    "remove the parentheses",
                )
                .emit(p);
            TargetKind::Error(p.error_node(span, reported))
        }
        TargetItem::Expr(ExprKind::Id(id)) => TargetKind::LValue(LValueKind::Id(id)),
        TargetItem::Expr(ExprKind::Index(index)) => TargetKind::LValue(LValueKind::Index(index)),
        TargetItem::Expr(ExprKind::Error(e)) => TargetKind::Error(e),
        TargetItem::Expr(e) => {
            let reported = p
                .syntax_err(
                    e.span(),
                    "can not assign to this expression",
                    "this can't be assigned to",
                )
                .note("only a variable, an array element or `_` can be assigned to")
                .emit(p);
            TargetKind::Error(p.error_node(e.span(), reported))
        }
    }
}

/// ```text
/// param ::= decl
/// ```
///
/// `Err` if there's no name. Leaves the cursor where the name should be, for the caller to recover.
fn param(p: &mut Parser) -> PResult<Decl> {
    if !p.at(Tk::Identifier) {
        let mut err = p.expected(Expected::Ident);
        if p.at_any(TYPE_FIRST) {
            err = err.note(NAME_FIRST);
        }
        return Err(err.emit(p));
    }
    Ok(decl(p, Sizes::Forbidden))
}

/// ```text
/// decl ::= ident ":" type
/// ```
///
/// The caller has already checked for the name.
fn decl(p: &mut Parser, sizes: Sizes) -> Decl {
    let m = p.start();

    let id = ident_at(p);
    // carry on without the `:`, `a int` still says what the type is
    let _ = p.expect(Tk::Colon);
    let typ = ty(p, sizes);

    Decl { node: p.node(p.finish(m)), id, typ }
}

// ---- types ----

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
    let m = p.start();

    let mut typ = match p.rest() {
        [Tk::KwInt, ..] => {
            let int = p.bump(Tk::KwInt);
            TypeKind::Int(p.node(int.span))
        }
        [Tk::KwBool, ..] => {
            let bool = p.bump(Tk::KwBool);
            TypeKind::Bool(p.node(bool.span))
        }
        // `name:` or `name(` is whatever comes next, so the type was left out
        [Tk::Identifier, Tk::Colon | Tk::LParen, ..] => {
            let reported = p.missing(Expected::Type).emit(p);
            return TypeKind::Error(p.error_node(p.missing_tok_span(), reported));
        }
        // any other name is a type that doesn't exist, like `string`
        [Tk::Identifier, ..] => {
            let span = p.cur_span();
            let reported = p
                .syntax_err(span, "unknown type", "this is not a type")
                .note("the only types are `int`, `bool` and arrays of them, like `int[]`")
                .emit(p);
            p.skip_tok();
            TypeKind::Error(p.error_node(span, reported))
        }
        _ => return TypeKind::Error(p.err_and_recover(Expected::Type, STMT_FOLLOW)),
    };

    // outermost first
    let mut dims = Vec::new();
    while p.at(Tk::LSquare) {
        let dm = p.start();
        let size = p.delimited(Tk::LSquare, Tk::RSquare, "array dimension", |p| {
            (!p.at(Tk::RSquare)).then(|| Box::new(expr(p)))
        });
        dims.push((p.finish(dm), size.ok().flatten()));
    }

    // one error per type is enough, so only look for the first bad size
    let is_sized = |(_, size): &&(Span, Option<_>)| size.is_some();
    match sizes {
        Sizes::Forbidden => {
            if let Some((span, _)) = dims.iter().find(is_sized) {
                p.reject(
                    build_err(*span, "an array size is not allowed here", "remove this size")
                        .add_note("only a variable declared inside a method can have a size"),
                );
            }
        }
        Sizes::Allowed => {
            let mut from_unsized = dims.iter().skip_while(is_sized);
            if let Some((unsized_span, _)) = from_unsized.next()
                && let Some((span, _)) = from_unsized.find(is_sized)
            {
                p.reject(
                    build_err(
                        *span,
                        "an array size can not follow an unsized dimension",
                        "this has a size",
                    )
                    .add_label(*unsized_span, "this doesn't have a size")
                    .add_note("sizes are filled in from the left, like `int[3][]`"),
                );
            }
        }
    }

    // the last dimension is the innermost array. the text of an inner array isn't contiguous (`int` and `[4]` in
    // `int[3][4]`), so they all span the whole type
    let span = p.finish(m);
    for (_, size) in dims.into_iter().rev() {
        typ = TypeKind::Array(ArrType { node: p.node(span), of: Box::new(typ), size });
    }
    typ
}

// ---- expressions ----
//
const EXPR: Syntax = Syntax { what: Expected::Expr, first: EXPR_FIRST };

/// How tightly a prefix operator binds, tighter than any in `infix`.
const PREFIX_BP: u8 = 7;

/// The operator a token stands for between two operands, and how tightly it binds.
///
/// They're all left associative.
fn infix(k: Tk) -> Option<(u8, BinOpKind)> {
    Some(match k {
        Tk::Lor => (1, BinOpKind::LOr),
        Tk::Land => (2, BinOpKind::LAnd),
        Tk::EqEq => (3, BinOpKind::Eq),
        Tk::Neq => (3, BinOpKind::Neq),
        Tk::Lt => (4, BinOpKind::Lt),
        Tk::Le => (4, BinOpKind::Le),
        Tk::Gt => (4, BinOpKind::Gt),
        Tk::Ge => (4, BinOpKind::Ge),
        Tk::Plus => (5, BinOpKind::Add),
        Tk::Minus => (5, BinOpKind::Sub),
        Tk::Star => (6, BinOpKind::Mul),
        Tk::HMul => (6, BinOpKind::HighMul),
        Tk::FSlash => (6, BinOpKind::Div),
        Tk::Percent => (6, BinOpKind::Mod),
        _ => return None,
    })
}

/// ```text
/// expr ::= unop expr | expr binop expr | primary
/// ```
pub fn expr(p: &mut Parser) -> ExprKind {
    expr_bp(p, 0)
}

/// The Pratt loop behind [`expr`]; builds `Unary` and `Binary` nodes.
///
/// Stops at the first operator that binds looser than `min_bp`, that one belongs to a caller.
fn expr_bp(p: &mut Parser, min_bp: u8) -> ExprKind {
    let m = p.start();

    let mut lhs = match p.rest() {
        // part of the literal, the smallest `int` can't be written as the negation of another one. except in `-5[0]`,
        // where the index binds tighter
        [Tk::Minus, Tk::IntLiteral, next, ..] if *next != Tk::LSquare => primary(p),
        [Tk::Minus | Tk::Bang, ..] => {
            let op = unary_op(p);
            let operand = Box::new(expr_bp(p, PREFIX_BP));
            ExprKind::Unary(UnaryExpr { node: p.node(p.finish(m)), op, operand })
        }
        _ => primary(p),
    };

    while let Some((bp, kind)) = infix(p.cur())
        && bp >= min_bp
    {
        let tok = p.cur();
        let span = p.bump(tok).span;
        let op = BinOp { node: p.node(span), kind };

        // `&&` and `||`
        if matches!(tok, Tk::Land | Tk::Lor) && p.at(tok) {
            p.syntax_err(p.cur_span(), format!("unexpected second {tok}"), "remove this")
                .note(format!("a single {tok} already short-circuits"))
                .emit(p);
            p.skip_tok();
        }

        // `+ 1` so that another operator that binds the same ends the rhs, `a - b - c` is `(a - b) - c`
        let rhs = expr_bp(p, bp + 1);
        lhs = ExprKind::Binary(BinaryExpr {
            node: p.node(p.finish(m)),
            op,
            lhs: Box::new(lhs),
            rhs: Box::new(rhs),
        });
    }
    lhs
}

/// Consume a prefix operator the caller has already checked for.
///
/// ```text
/// unop ::= "-" | "!"
/// ```
fn unary_op(p: &mut Parser) -> UOp {
    let tok = p.cur();
    let kind = match tok {
        Tk::Minus => UOpKind::Neg,
        Tk::Bang => UOpKind::Not,
        _ => unreachable!("{tok} isn't a prefix operator"),
    };
    let span = p.bump(tok).span;
    UOp { node: p.node(span), kind }
}

/// ```text
/// primary ::= literal | ident | proc_call | length_call | "(" expr ")" | primary "[" expr "]"
/// ```
fn primary(p: &mut Parser) -> ExprKind {
    let m = p.start();

    let base = match p.rest() {
        [Tk::Identifier, Tk::LParen, ..] => Ok(ExprKind::Call(proc_call(p))),
        [Tk::Identifier, ..] => Ok(ExprKind::Id(ident_at(p))),
        [Tk::KwLength, ..] => length_call(p).map(ExprKind::Length),
        // parentheses only group, so they don't get a node
        [Tk::LParen, ..] => p.delimited(Tk::LParen, Tk::RParen, "parenthesized expression", expr),
        [k, ..] if LIT_FIRST.contains(*k) => literal(p).map(ExprKind::Lit),
        // most likely a bad literal, so whatever comes after it can still be part of this expression
        [Tk::Error, ..] => {
            let reported = p.expected(Expected::Expr).emit(p);
            p.skip_tok();
            Err(reported)
        }
        _ => Ok(ExprKind::Error(p.err_and_recover(Expected::Expr, STMT_FOLLOW))),
    };
    let mut base = base.unwrap_or_else(|reported| ExprKind::Error(p.error_node(p.finish(m), reported)));

    while p.at(Tk::LSquare) {
        let index = index_suffix(p);
        base = ExprKind::Index(ExprIndex {
            node: p.node(p.finish(m)),
            array: Box::new(base),
            index: Box::new(index),
        });
    }
    base
}

/// The `"[" expr "]"` after something being indexed.
fn index_suffix(p: &mut Parser) -> ExprKind {
    p.delimited(Tk::LSquare, Tk::RSquare, "index", expr)
        .unwrap_or_else(|_| unreachable!("the caller checked for the `[`"))
}

/// ```text
/// proc_call ::= ident "(" expr,* ")"
/// ```
fn proc_call(p: &mut Parser) -> ProcCall {
    let m = p.start();

    let id = ident_at(p);
    let args = p.delimited(Tk::LParen, Tk::RParen, "argument list", |p| {
        let args = List {
            elem: EXPR,
            sep: Tk::Comma,
            close: [Tk::RParen].into(),
            shape: ListType::Any,
        };
        p.list(args, |p| Some(expr(p)))
    });

    ProcCall {
        node: p.node(p.finish(m)),
        id,
        args: args.unwrap_or_default().into(),
    }
}

/// ```text
/// length_call ::= "length" "(" expr ")"
/// ```
///
/// `Err` if there's no `(`, which usually means that `length` was used as a name.
fn length_call(p: &mut Parser) -> PResult<LengthCall> {
    let m = p.start();
    p.bump(Tk::KwLength);

    if !p.at(Tk::LParen) {
        return Err(p
            .expected(Expected::Tok(Tk::LParen))
            .note("`length` is a keyword, so it can't be used as a name")
            .emit(p));
    }
    let param = p.delimited(Tk::LParen, Tk::RParen, "argument list", expr)?;

    Ok(LengthCall { node: p.node(p.finish(m)), param: Box::new(param) })
}

// ---- literals & identifiers ----

/// Consume an identifier the caller has already checked for.
fn ident_at(p: &mut Parser) -> Ident {
    let SpannedToken { span, tok } = p.bump(Tk::Identifier);
    let Token::Identifier(sym) = tok else { unreachable!() };
    Ident { node: p.node(span), sym }
}

/// Consume a literal the caller has already checked for.
///
/// ```text
/// literal ::= neg_int_literal | int_literal | bool_literal | char_literal | str_literal | array_lit
/// ```
fn literal(p: &mut Parser) -> PResult<LitKind> {
    let lit = match p.cur_stok().tok {
        Token::Minus | Token::IntLiteral(_) => return int_lit(p),
        Token::BoolLiteral(value) => {
            let span = p.bump(Tk::BoolLiteral).span;
            LitKind::Bool(BoolLit { node: p.node(span), value })
        }
        Token::CharLiteral(value) => {
            let span = p.bump(Tk::CharLiteral).span;
            LitKind::Char(CharLit { node: p.node(span), value })
        }
        Token::StrLiteral(value) => {
            let span = p.bump(Tk::StrLiteral).span;
            LitKind::Array(ArrayLitKind::String(StringLit { node: p.node(span), value }))
        }
        Token::BlockOpen => LitKind::Array(ArrayLitKind::Array(array_lit(p))),
        _ => unreachable!("{} doesn't begin a literal", p.cur()),
    };
    Ok(lit)
}

/// ```text
/// array_lit ::= "{" (expr ("," expr)* ","?)? "}"
/// ```
fn array_lit(p: &mut Parser) -> ArrayLit {
    let m = p.start();

    let value = p.delimited(Tk::LCurly, Tk::RCurly, "array literal", |p| {
        let elems = List {
            elem: EXPR,
            sep: Tk::Comma,
            close: [Tk::RCurly].into(),
            shape: ListType::Trailing,
        };
        p.list(elems, |p| Some(expr(p)))
    });

    ArrayLit {
        node: p.node(p.finish(m)),
        value: value.unwrap_or_default().into(),
    }
}

/// ```text
/// int_lit ::= "-"? IntLiteral
/// ```
fn int_lit(p: &mut Parser) -> PResult<LitKind> {
    let m = p.start();

    let neg = p.eat(Tk::Minus);

    if !p.at(Tk::IntLiteral) {
        let what = Expected::Tok(Tk::IntLiteral);
        let err = if at_glob_end(p) {
            p.missing(what)
        } else {
            p.expected(what)
        };
        return Err(err.emit(p));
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
        return Err(p.reject(etac_lexer::int_too_large(span)));
    }

    Ok(LitKind::Int(IntLit { node: p.node(span), value }))
}
