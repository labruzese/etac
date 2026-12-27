//! Prints the tree as Eta source, with the grouping made explicit.
//!
//! - An operator that is the operand of another one gets parentheses: `a + b * c` is `a + (b * c)`.
//! - The bodies of `if` and `while` always get braces: `if a if b f()` is `if a { if b { f() } }`.
//! - Statements in a block are separated by `;`, so every definition is on one line.
//! - Code that couldn't be parsed is `<error>`.
//!
//! Parsing the output of a tree without errors gives back a tree that prints the same.

use crate::*;
use etac_intern::Resolver;

/// What stands in for code that couldn't be parsed.
pub const ERROR: &str = "<error>";

pub fn program(n: &Program, symbols: &impl Resolver) -> String {
    print(symbols, |p| p.program(n))
}

pub fn interface(n: &Interface, symbols: &impl Resolver) -> String {
    print(symbols, |p| p.interface(n))
}

pub fn use_stmt(n: &Use, symbols: &impl Resolver) -> String {
    print(symbols, |p| p.use_stmt(n))
}

pub fn method_decl(n: &MethodDecl, symbols: &impl Resolver) -> String {
    print(symbols, |p| p.method_decl(n))
}

pub fn glob_decl(n: &GlobDecl, symbols: &impl Resolver) -> String {
    print(symbols, |p| p.glob_decl(n))
}

pub fn stmt(n: &StmtKind, symbols: &impl Resolver) -> String {
    print(symbols, |p| p.stmt(n))
}

/// A character literal for `c`.
pub fn char_lit(c: char) -> String {
    let mut out = String::from('\'');
    escape(c, '\'', &mut out);
    out.push('\'');
    out
}

/// A string literal for `s`.
pub fn string_lit(s: &str) -> String {
    let mut out = String::from('"');
    for c in s.chars() {
        escape(c, '"', &mut out);
    }
    out.push('"');
    out
}

fn escape(c: char, quote: char, out: &mut String) {
    match c {
        '\n' => out.push_str("\\n"),
        '\t' => out.push_str("\\t"),
        '\r' => out.push_str("\\r"),
        '\0' => out.push_str("\\0"),
        '\\' => out.push_str("\\\\"),
        _ if c == quote => out.extend(['\\', c]),
        // invisible, or not assigned to anything
        _ if c.escape_debug().nth(1) == Some('u') => out.push_str(&format!("\\x{{{:x}}}", u32::from(c))),
        _ => out.push(c),
    }
}

fn print<R: Resolver>(symbols: &R, f: impl FnOnce(&mut Printer<R>)) -> String {
    let mut p = Printer { symbols, out: String::new() };
    f(&mut p);
    p.out
}

struct Printer<'a, R> {
    symbols: &'a R,
    out: String,
}

impl<R: Resolver> Printer<'_, R> {
    fn text(&mut self, s: &str) {
        self.out.push_str(s);
    }

    /// `items` with `sep` between them.
    fn list<T>(&mut self, items: &[T], sep: &str, mut item: impl FnMut(&mut Self, &T)) {
        for (i, it) in items.iter().enumerate() {
            if i > 0 {
                self.text(sep);
            }
            item(self, it);
        }
    }

    // ---- top level ----

    fn program(&mut self, n: &Program) {
        for u in &n.uses {
            self.use_stmt(u);
            self.text("\n");
        }
        for d in &n.definitions {
            match d {
                DefinitionKind::Method(m) => self.method(m),
                DefinitionKind::GlobDecl(g) => self.glob_decl(g),
                DefinitionKind::Error(_) => self.text(ERROR),
            }
            self.text("\n");
        }
    }

    fn interface(&mut self, n: &Interface) {
        for item in &n.items {
            match item {
                InterfaceItemKind::MethodDecl(d) => self.method_decl(d),
                InterfaceItemKind::Error(_) => self.text(ERROR),
            }
            self.text("\n");
        }
    }

    fn use_stmt(&mut self, n: &Use) {
        self.text("use ");
        self.ident(&n.interface);
    }

    fn method(&mut self, n: &Method) {
        self.method_decl(&n.decl);
        self.text(" ");
        match &n.body {
            MethodBodyKind::Block(b) => self.block(b),
            MethodBodyKind::Error(_) => self.text(ERROR),
        }
    }

    fn method_decl(&mut self, n: &MethodDecl) {
        self.ident(&n.id);
        self.text("(");
        self.list(&n.params, ", ", Self::decl);
        self.text(")");
        if !n.ret_types.is_empty() {
            self.text(": ");
            self.list(&n.ret_types, ", ", Self::ty);
        }
    }

    fn glob_decl(&mut self, n: &GlobDecl) {
        self.ident(&n.id);
        self.text(": ");
        self.ty(&n.typ);
        if let Some(val) = &n.val {
            self.text(" = ");
            self.lit(val);
        }
    }

    // ---- statements ----

    fn stmt(&mut self, n: &StmtKind) {
        match n {
            StmtKind::Assign(a) => {
                self.list(&a.targets, ", ", Self::target);
                self.text(" = ");
                self.list(&a.values, ", ", Self::expr);
            }
            StmtKind::Decls(d) => self.list(&d.decls, ", ", Self::decl),
            StmtKind::If(i) => {
                self.text("if ");
                self.expr(&i.cond);
                self.body(&i.then_branch);
                if let Some(e) = &i.else_branch {
                    self.text(" else");
                    self.body(e);
                }
            }
            StmtKind::While(w) => {
                self.text("while ");
                self.expr(&w.cond);
                self.body(&w.body);
            }
            StmtKind::Return(r) => {
                self.text("return");
                if !r.values.is_empty() {
                    self.text(" ");
                    self.list(&r.values, ", ", Self::expr);
                }
            }
            StmtKind::Call(c) => self.call(c),
            StmtKind::Block(b) => self.block(b),
            StmtKind::Error(_) => self.text(ERROR),
        }
    }

    /// The statement an `if`, `else` or `while` runs, with braces if it doesn't have its own.
    fn body(&mut self, n: &StmtKind) {
        self.text(" ");
        match n {
            StmtKind::Block(b) => self.block(b),
            _ => {
                self.text("{ ");
                self.stmt(n);
                self.text(" }");
            }
        }
    }

    fn block(&mut self, n: &Block) {
        if n.stmts.is_empty() {
            return self.text("{}");
        }
        self.text("{ ");
        self.list(&n.stmts, "; ", Self::stmt);
        self.text(" }");
    }

    fn target(&mut self, n: &TargetKind) {
        match n {
            TargetKind::LValue(LValueKind::Id(id)) => self.ident(id),
            TargetKind::LValue(LValueKind::Index(i)) => self.index(i),
            TargetKind::Decl(d) => self.decl(d),
            TargetKind::Discard(_) => self.text("_"),
            TargetKind::Error(_) => self.text(ERROR),
        }
    }

    fn decl(&mut self, n: &Decl) {
        self.ident(&n.id);
        self.text(": ");
        self.ty(&n.typ);
    }

    fn ty(&mut self, n: &TypeKind) {
        // the element type is written first, then the dimensions from the outermost array in
        let mut dims = Vec::new();
        let mut elem = n;
        while let TypeKind::Array(a) = elem {
            dims.push(&a.size);
            elem = &a.of;
        }
        self.text(match elem {
            TypeKind::Int(_) => "int",
            TypeKind::Bool(_) => "bool",
            TypeKind::Error(_) => ERROR,
            TypeKind::Array(_) => unreachable!("the loop above ends at an element type"),
        });
        for size in dims {
            self.text("[");
            if let Some(size) = size {
                self.expr(size);
            }
            self.text("]");
        }
    }

    // ---- expressions ----

    fn expr(&mut self, n: &ExprKind) {
        match n {
            ExprKind::Id(id) => self.ident(id),
            ExprKind::Lit(l) => self.lit(l),
            ExprKind::Index(i) => self.index(i),
            ExprKind::Call(c) => self.call(c),
            ExprKind::Length(l) => {
                self.text("length(");
                self.expr(&l.param);
                self.text(")");
            }
            ExprKind::Unary(u) => {
                self.text(match u.op.kind {
                    UOpKind::Neg => "-",
                    UOpKind::Not => "!",
                });
                // `-(5)` negates a literal, `-5` is one
                let is_int = matches!(*u.operand, ExprKind::Lit(LitKind::Int(_)));
                self.operand(&u.operand, is_int || is_neg_int(&u.operand));
            }
            ExprKind::Binary(b) => {
                self.operand(&b.lhs, false);
                self.text(match b.op.kind {
                    BinOpKind::Add => " + ",
                    BinOpKind::Sub => " - ",
                    BinOpKind::Mul => " * ",
                    BinOpKind::HighMul => " *>> ",
                    BinOpKind::Div => " / ",
                    BinOpKind::Mod => " % ",
                    BinOpKind::Eq => " == ",
                    BinOpKind::Neq => " != ",
                    BinOpKind::Lt => " < ",
                    BinOpKind::Gt => " > ",
                    BinOpKind::Le => " <= ",
                    BinOpKind::Ge => " >= ",
                    BinOpKind::LAnd => " & ",
                    BinOpKind::LOr => " | ",
                });
                self.operand(&b.rhs, false);
            }
            ExprKind::Error(_) => self.text(ERROR),
        }
    }

    /// An expression inside of another one, with parentheses if it's an operator or if `parens` is set.
    fn operand(&mut self, n: &ExprKind, parens: bool) {
        if parens || matches!(n, ExprKind::Unary(_) | ExprKind::Binary(_)) {
            self.text("(");
            self.expr(n);
            self.text(")");
        } else {
            self.expr(n);
        }
    }

    fn index(&mut self, n: &ExprIndex) {
        self.operand(&n.array, is_neg_int(&n.array));
        self.text("[");
        self.expr(&n.index);
        self.text("]");
    }

    fn call(&mut self, n: &ProcCall) {
        self.ident(&n.id);
        self.text("(");
        self.list(&n.args, ", ", Self::expr);
        self.text(")");
    }

    fn lit(&mut self, n: &LitKind) {
        match n {
            LitKind::NegInt(i) => self.text(&format!("-{}", i.value)),
            LitKind::Int(i) => self.text(&i.value.to_string()),
            LitKind::Bool(b) => self.text(if b.value { "true" } else { "false" }),
            LitKind::Char(c) => self.text(&char_lit(c.value)),
            LitKind::Array(ArrayLitKind::String(s)) => {
                let s = string_lit(self.symbols.resolve(&s.value));
                self.text(&s);
            }
            LitKind::Array(ArrayLitKind::Array(a)) => {
                self.text("{");
                self.list(&a.value, ", ", Self::expr);
                self.text("}");
            }
        }
    }

    fn ident(&mut self, n: &Ident) {
        self.out.push_str(self.symbols.resolve(&n.sym));
    }
}

fn is_neg_int(n: &ExprKind) -> bool {
    matches!(n, ExprKind::Lit(LitKind::NegInt(_)))
}
