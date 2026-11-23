use crate::visit::VisitorResult;
use super::{Walkable, WalkableMut, WalkableOwned};

macro_rules! visit_bor {
    ($v:ident, $child:ident) => {
        $child.visit($v)
    }
}
macro_rules! visit_mut {
    ($v:ident, $child:ident) => {
        $child.visit_mut($v)
    }
}
macro_rules! visit_owned {
    ($v:ident, $child:ident) => {
        $child.visit_owned($v)
    }
}

// `impl_walk! {Ty, |self, v| { ... }}` implements `Walkable`, `WalkableMut` and `WalkableOwned` for `Ty`, all from
// one body. The body is pasted into each impl unchanged, but:
macro_rules! impl_walk {
    ($ty:ty, |$s:ident, $v:ident| $body:block) => {
        impl<'ast, V: $crate::visit::Visitor<'ast>> Walkable<'ast, V> for $ty {
            fn walk(&'ast $s, $v: &mut V) -> V::Result {
                #[allow(unused_imports)]
                use visit_bor as visit;
                #[allow(unused_variables)]
                { $body }
                V::Result::from_output(Default::default())
            }
        }
        impl<V: $crate::visit::VisitorMut> WalkableMut<V> for $ty {
            fn walk_mut(&mut $s, $v: &mut V) -> V::Result {
                #[allow(unused_imports)]
                use visit_mut as visit;
                #[allow(unused_variables)]
                { $body }
                V::Result::from_output(Default::default())
            }
        }
        impl<V: $crate::visit::VisitorOwned> WalkableOwned<V> for $ty {
            fn walk_owned($s, $v: &mut V) -> V::Result {
                #[allow(unused_imports)]
                use visit_owned as visit;
                #[allow(unreachable_code)]
                { $body }
                V::Result::from_output(Default::default())
            }
        }
    };
}

// `atom! {Ty}` implements the three walk traits for a leaf node, one with no children to visit.
macro_rules! atom {
    ($ty:ty) => {
        impl<'ast, V: $crate::visit::Visitor<'ast>> Walkable<'ast, V> for $ty {
            fn walk(&'ast self, _v: &mut V) -> V::Result {
                V::Result::from_output(Default::default())
            }
        }
        impl<V: $crate::visit::VisitorMut> WalkableMut<V> for $ty {
            fn walk_mut(&mut self, _v: &mut V) -> V::Result {
                V::Result::from_output(Default::default())
            }
        }
        impl<V: $crate::visit::VisitorOwned> WalkableOwned<V> for $ty {
            fn walk_owned(self, _v: &mut V) -> V::Result {
                V::Result::from_output(Default::default())
            }
        }
    };
}

// ast specific impls
impl_walk! {crate::ast::Program, |self, v| {
    let crate::ast::Program { span: _, uses, definitions } = self;
    visit!(v, uses);
    visit!(v, definitions);
}}

impl_walk! {crate::ast::Use, |self, v| {
    let crate::ast::Use { span: _, interface } = self;
    interface.visit()?;
}}

// hir impls

use crate::hir::*;

atom! {Ident}
atom! {IntLit}
atom! {BoolLit}
atom! {CharLit}
atom! {StringLit}
atom! {UOpKind}
atom! {BinOpKind}
atom! {Error}

impl_walk! {crate::hir::Program, |self, v| {
    let Program { span: _, uses, definitions } = self;
    uses.visit(v);
}}

impl_walk! {Interface, |self, v| {
    let Interface { span: _, items } = self;
    visit!(v, items);
}}

impl_walk! {DefinitionKind, |self, v| {
    match self {
        visit!(v, DefinitionKind::Method(method) => method),
        visit!(v, DefinitionKind::GlobDecl(glob_decl) => glob_decl),
        visit!(v, DefinitionKind::Error(error) => error),
    }
}}

impl_walk! {InterfaceItemKind, |self, v| {
    match self {
        visit!(v, InterfaceItemKind::MethodDecl(method_decl) => method_decl),
        visit!(v, InterfaceItemKind::Error(error) => error),
    }
}}

impl_walk! {MethodDecl, |self, v| {
    let MethodDecl { span: _, id, params, ret_types } = self;
    visit!(v, id, params, ret_types)
}}

impl_walk! {Method, |self, v| {
    let Method { span: _, decl, body } = self;
    visit!(v, decl, body)
}}

impl_walk! {MethodBodyKind, |self, v| {
    match self {
        visit!(v, MethodBodyKind::Block(block) => block),
        visit!(v, MethodBodyKind::Error(error) => error),
    }
}}

impl_walk! {GlobDecl, |self, v| {
    let GlobDecl { span: _, id, typ, val } = self;
    visit!(v, typ, id, val) // NB: type before id
}}

impl_walk! {StmtKind, |self, v| {
    match self {
        visit!(v, StmtKind::Assign(assign_stmt)   => assign_stmt),
        visit!(v, StmtKind::Decls(multi_decl_stmt) => multi_decl_stmt),
        visit!(v, StmtKind::If(if_stmt)           => if_stmt),
        visit!(v, StmtKind::While(while_stmt)     => while_stmt),
        visit!(v, StmtKind::Return(return_stmt)   => return_stmt),
        visit!(v, StmtKind::Call(proc_call)       => proc_call),
        visit!(v, StmtKind::Block(block)          => block),
        visit!(v, StmtKind::Error(error)          => error),
    }
}}

impl_walk! {AssignStmt, |self, v| {
    let AssignStmt { span: _, targets, values } = self;
    visit!(v, values, targets) // NB: values before targets
}}

impl_walk! {MultiDeclStmt, |self, v| {
    let MultiDeclStmt { span: _, decls } = self;
    visit!(v, decls)
}}

impl_walk! {Decl, |self, v| {
    let Decl { span: _, id, typ } = self;
    visit!(v, typ, id) // NB: type before id
}}

impl_walk! {IfStmt, |self, v| {
    let IfStmt { span: _, cond, then_branch, else_branch } = self;
    visit!(v, cond, then_branch, else_branch)
}}

impl_walk! {WhileStmt, |self, v| {
    let WhileStmt { span: _, cond, body } = self;
    visit!(v, cond, body)
}}

impl_walk! {ReturnStmt, |self, v| {
    let ReturnStmt { span: _, values } = self;
    visit!(v, values)
}}

impl_walk! {ProcCall, |self, v| {
    let ProcCall { span: _, id, args } = self;
    visit!(v, id, args)
}}

impl_walk! {Block, |self, v| {
    let Block { span: _, stmts } = self;
    visit!(v, stmts)
}}

impl_walk! {TypeKind, |self, v| {
    match self {
        visit!(v, TypeKind::Array(arr_type) => arr_type),
        TypeKind::Int(_span) | TypeKind::Bool(_span) => {}
        visit!(v, TypeKind::Error(error) => error),
    }
}}

impl_walk! {ArrType, |self, v| {
    let ArrType { span: _, of, size } = self;
    visit!(v, size, of) // NB: size before element type
}}

impl_walk! {TargetKind, |self, v| {
    match self {
        visit!(v, TargetKind::LValue(lvalue_kind) => lvalue_kind),
        visit!(v, TargetKind::Decl(decl)          => decl),
        TargetKind::Discard(_span)      => {}
        visit!(v, TargetKind::Error(error)        => error),
    }
}}

impl_walk! {LValueKind, |self, v| {
    match self {
        visit!(v, LValueKind::Id(ident)           => ident),
        visit!(v, LValueKind::Index(expr_index)   => expr_index),
    }
}}

impl_walk! {ExprKind, |self, v| {
    match self {
        visit!(v, ExprKind::Id(ident)             => ident),
        visit!(v, ExprKind::Lit(lit_kind)         => lit_kind),
        visit!(v, ExprKind::Index(expr_index)     => expr_index),
        visit!(v, ExprKind::Call(proc_call)       => proc_call),
        visit!(v, ExprKind::Length(length_call)   => length_call),
        visit!(v, ExprKind::Unary(unary_expr)     => unary_expr),
        visit!(v, ExprKind::Binary(binary_expr)   => binary_expr),
        visit!(v, ExprKind::Error(error)          => error),
    }
}}

impl_walk! {GlobDeclValue, |self, v| {
    match self {
        visit!(v, GlobDeclValue::Literal(lit_kind) => lit_kind),
        visit!(v, GlobDeclValue::Neg{ span: _, value } => value),
    }
}}

impl_walk! {LitKind, |self, v| {
    match self {
        visit!(v, LitKind::Int(int_lit) => int_lit),
        visit!(v, LitKind::Bool(bool_lit) => bool_lit),
        visit!(v, LitKind::Char(char_lit) => char_lit),
        visit!(v, LitKind::Array(array_lit_kind) => array_lit_kind),
    }
}}

impl_walk! {ArrayLitKind, |self, v| {
    match self {
        visit!(v, ArrayLitKind::String(string_lit) => string_lit),
        visit!(v, ArrayLitKind::Array(array_lit)   => array_lit),
    }
}}

impl_walk! {ArrayLit, |self, v| {
    let ArrayLit { span: _, value } = self;
    visit!(v, value)
}}

impl_walk! {ExprIndex, |self, v| {
    let ExprIndex { span: _, array, index } = self;
    visit!(v, array, index)
}}

impl_walk! {LengthCall, |self, v| {
    let LengthCall { span: _, param } = self;
    visit!(v, param)
}}

impl_walk! {UnaryExpr, |self, v| {
    let UnaryExpr { span: _, op, operand } = self;
    visit!(v, op, operand)
}}

impl_walk! {UOp, |self, v| {
    let UOp { span: _, kind } = self;
    visit!(v, kind)
}}

impl_walk! {BinaryExpr, |self, v| {
    let BinaryExpr { span: _, op, lhs, rhs } = self;
    visit!(v, op, lhs, rhs)
}}

impl_walk! {BinOp, |self, v| {
    let BinOp { span: _, kind } = self;
    visit!(v, kind)
}}
