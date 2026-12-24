use crate::{
    visit::{Visitor, VisitorMut},
    *,
};
use std::ops::ControlFlow;

macro_rules! impl_walkable {
    ($t:ident, |$self:ident, $v:ident| $fn:tt) => {
        impl<'ast, V: Visitor<'ast>> Walkable<'ast, V> for $t {
            #[allow(unused_variables, unused_braces)]
            fn walk(&'ast $self, $v: &mut V) -> ControlFlow<V::Break> {
                #[allow(unused_imports)]
                use crate::visit::Visitable;
                #[allow(unused_variables)]
                $fn
            }
        }
        impl<V: VisitorMut> WalkableMut<V> for $t {
            #[allow(unused_variables, unused_braces)]
            fn walk(&mut $self, $v: &mut V) -> ControlFlow<V::Break> {
                #[allow(unused_imports)]
                use crate::visit::VisitableMut;
                $fn
            }
        }
    }
}

pub trait Walkable<'ast, V: Visitor<'ast>> {
    /// Visit each of this node's children with `v`.
    fn walk(&'ast self, v: &mut V) -> ControlFlow<V::Break>;
}

pub trait WalkableMut<V: VisitorMut> {
    /// Visit each of this node's children with `v`.
    fn walk(&mut self, v: &mut V) -> ControlFlow<V::Break>;
}

impl_walkable!(Node, |self, v| { ControlFlow::Continue(()) });

impl_walkable!(Ident, |self, v| { 
    let Ident { node, sym: _ } = self;
    node.visit(v)?;
    ControlFlow::Continue(())
});

impl_walkable!(NegIntLit, |self, v| {
    let NegIntLit{ node, value: _ } = self;
    node.visit(v)?;
    ControlFlow::Continue(())
});

impl_walkable!(IntLit, |self, v| { 
    let IntLit { node, value: _ } = self;
    node.visit(v)?;
    ControlFlow::Continue(())
});

impl_walkable!(BoolLit, |self, v| { 
    let BoolLit { node, value: _ } = self;
    node.visit(v)?;
    ControlFlow::Continue(())
});

impl_walkable!(CharLit, |self, v| { 
    let CharLit { node, value: _ } = self;
    node.visit(v)?;
    ControlFlow::Continue(())
});

impl_walkable!(StringLit, |self, v| { 
    let StringLit { node, value: _ } = self;
    node.visit(v)?;
    ControlFlow::Continue(())
});

impl_walkable!(Error, |self, v| { 
    let Error { node } = self;
    node.visit(v)?;
    ControlFlow::Continue(())
});

impl_walkable!(Program, |self, v| {
    let Program { node, uses, definitions } = self;
    node.visit(v)?;
    for u in uses {
        u.visit(v)?;
    }
    for definition in definitions {
        definition.visit(v)?;
    }
    ControlFlow::Continue(())
});

impl_walkable!(Interface, |self, v| {
    let Interface { node, items } = self;
    node.visit(v)?;
    for item in items {
        item.visit(v)?;
    }
    ControlFlow::Continue(())
});

impl_walkable!(Use, |self, v| {
    let Use { node, interface } = self;
    node.visit(v)?;
    interface.visit(v)?;
    ControlFlow::Continue(())
});

impl_walkable!(DefinitionKind, |self, v| {
    match self {
        DefinitionKind::Method(method) => method.visit(v),
        DefinitionKind::GlobDecl(glob_decl) => glob_decl.visit(v),
        DefinitionKind::Error(error) => error.visit(v),
    }
});

impl_walkable!(InterfaceItemKind, |self, v| {
    match self {
        InterfaceItemKind::MethodDecl(method_decl) => method_decl.visit(v),
        InterfaceItemKind::Error(error) => error.visit(v),
    }
});

impl_walkable!(MethodDecl, |self, v| {
    let MethodDecl { node, id, params, ret_types } = self;
    node.visit(v)?;
    id.visit(v)?;
    for param in params {
        param.visit(v)?;
    }
    for ret_type in ret_types {
        ret_type.visit(v)?;
    }
    ControlFlow::Continue(())
});

impl_walkable!(Method, |self, v| {
    let Method { node, decl, body } = self;
    node.visit(v)?;
    decl.visit(v)?;
    body.visit(v)?;
    ControlFlow::Continue(())
});

impl_walkable!(MethodBodyKind, |self, v| {
    match self {
        MethodBodyKind::Block(block) => block.visit(v),
        MethodBodyKind::Error(error) => error.visit(v),
    }
});

impl_walkable! {GlobDecl, |self, v| {
    let GlobDecl { node, id, typ, val } = self;
    node.visit(v)?;
    typ.visit(v)?;
    id.visit(v)?;
    if let Some(s) = val {
        s.visit(v)?;
    }
    ControlFlow::Continue(())
}}

impl_walkable!(StmtKind, |self, v| {
    match self {
        StmtKind::Assign(assign_stmt) => assign_stmt.visit(v),
        StmtKind::Decls(multi_decl_stmt) => multi_decl_stmt.visit(v),
        StmtKind::If(if_stmt) => if_stmt.visit(v),
        StmtKind::While(while_stmt) => while_stmt.visit(v),
        StmtKind::Return(return_stmt) => return_stmt.visit(v),
        StmtKind::Call(proc_call) => proc_call.visit(v),
        StmtKind::Block(block) => block.visit(v),
        StmtKind::Error(error) => error.visit(v),
    }
});

impl_walkable!(AssignStmt, |self, v| {
    let AssignStmt { node, targets, values } = self;
    node.visit(v)?;
    for value in values {
        value.visit(v)?;
    }
    for target in targets {
        target.visit(v)?;
    }
    ControlFlow::Continue(())
});

impl_walkable! {MultiDeclStmt, |self, v| {
    let MultiDeclStmt { node, decls } = self;
    node.visit(v)?;
    for decl in decls {
        decl.visit(v)?;
    }
    ControlFlow::Continue(())
}}

impl_walkable!(Decl, |self, v| {
    let Decl { node, id, typ } = self;
    node.visit(v)?;
    typ.visit(v)?;
    id.visit(v)?;
    ControlFlow::Continue(())
});

impl_walkable!(IfStmt, |self, v| {
    let IfStmt { node, cond, then_branch, else_branch } = self;
    node.visit(v)?;
    cond.visit(v)?;
    then_branch.visit(v)?;
    if let Some(eb) = else_branch {
        eb.visit(v)?;
    }
    ControlFlow::Continue(())
});

impl_walkable!(WhileStmt, |self, v| {
    let WhileStmt { node, cond, body } = self;
    node.visit(v)?;
    cond.visit(v)?;
    body.visit(v)?;
    ControlFlow::Continue(())
});

impl_walkable!(ReturnStmt, |self, v| {
    let ReturnStmt { node, values } = self;
    node.visit(v)?;
    for value in values {
        value.visit(v)?;
    }
    ControlFlow::Continue(())
});

impl_walkable!(ProcCall, |self, v| {
    let ProcCall { node, id, args } = self;
    node.visit(v)?;
    id.visit(v)?;
    for arg in args {
        arg.visit(v)?;
    }
    ControlFlow::Continue(())
});

impl_walkable!(Block, |self, v| {
    let Block { node, stmts } = self;
    node.visit(v)?;
    for stmt in stmts {
        stmt.visit(v)?;
    }
    ControlFlow::Continue(())
});

impl_walkable!(TypeKind, |self, v| {
    match self {
        TypeKind::Array(arr_type) => arr_type.visit(v),
        TypeKind::Int(node) | TypeKind::Bool(node) => node.visit(v),
        TypeKind::Error(error) => error.visit(v),
    }
});

impl_walkable!(ArrType, |self, v| {
    let ArrType { node, of, size } = self;
    node.visit(v)?;
    if let Some(s) = size {
        s.visit(v)?;
    }
    of.visit(v)?;
    ControlFlow::Continue(())
});

impl_walkable! {TargetKind, |self, v| {
    match self {
        TargetKind::LValue(lvalue_kind) => lvalue_kind.visit(v),
        TargetKind::Decl(decl)          => decl.visit(v),
        TargetKind::Discard(node)       => node.visit(v),
        TargetKind::Error(error)        => error.visit(v),
    }
}}

impl_walkable!(LValueKind, |self, v| {
    match self {
        LValueKind::Id(ident) => ident.visit(v),
        LValueKind::Index(expr_index) => expr_index.visit(v),
    }
});

impl_walkable!(ExprKind, |self, v| {
    match self {
        ExprKind::Id(ident) => ident.visit(v),
        ExprKind::Lit(lit_kind) => lit_kind.visit(v),
        ExprKind::Index(expr_index) => expr_index.visit(v),
        ExprKind::Call(proc_call) => proc_call.visit(v),
        ExprKind::Length(length_call) => length_call.visit(v),
        ExprKind::Unary(unary_expr) => unary_expr.visit(v),
        ExprKind::Binary(binary_expr) => binary_expr.visit(v),
        ExprKind::Error(error) => error.visit(v),
    }
});


impl_walkable!(LitKind, |self, v| {
    match self {
        LitKind::NegInt(neg_int_lit) => neg_int_lit.visit(v),
        LitKind::Int(int_lit) => int_lit.visit(v),
        LitKind::Bool(bool_lit) => bool_lit.visit(v),
        LitKind::Char(char_lit) => char_lit.visit(v),
        LitKind::Array(array_lit_kind) => array_lit_kind.visit(v),
    }
});

impl_walkable!(ArrayLitKind, |self, v| {
    match self {
        ArrayLitKind::String(string_lit) => string_lit.visit(v),
        ArrayLitKind::Array(array_lit) => array_lit.visit(v),
    }
});

impl_walkable!(ArrayLit, |self, v| {
    let ArrayLit { node, value } = self;
    node.visit(v)?;
    for item in value {
        item.visit(v)?;
    }
    ControlFlow::Continue(())
});

impl_walkable!(ExprIndex, |self, v| {
    let ExprIndex { node, array, index } = self;
    node.visit(v)?;
    array.visit(v)?;
    index.visit(v)?;
    ControlFlow::Continue(())
});

impl_walkable!(LengthCall, |self, v| {
    let LengthCall { node, param } = self;
    node.visit(v)?;
    param.visit(v)?;
    ControlFlow::Continue(())
});

impl_walkable!(UnaryExpr, |self, v| {
    let UnaryExpr { node, op, operand } = self;
    node.visit(v)?;
    op.visit(v)?;
    operand.visit(v)?;
    ControlFlow::Continue(())
});

impl_walkable!(UOp, |self, v| {
    let UOp { node, kind: _ } = self;
    node.visit(v)?;
    ControlFlow::Continue(())
});

impl_walkable!(BinaryExpr, |self, v| {
    let BinaryExpr { node, op, lhs, rhs } = self;
    node.visit(v)?;
    lhs.visit(v)?;
    op.visit(v)?;
    rhs.visit(v)?;
    ControlFlow::Continue(())
});

impl_walkable!(BinOp, |self, v| {
    let BinOp { node, kind: _ } = self;
    node.visit(v)?;
    ControlFlow::Continue(())
});
