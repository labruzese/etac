use crate::{
    visit::{Visitor, VisitorMut},
    *,
};

macro_rules! impl_walkable {
    ($t:ident, |$self:ident, $v:ident| $fn:tt) => {
        impl<'ast, V: Visitor<'ast>> Walkable<'ast, V> for $t {
            #[allow(unused_variables, unused_braces)]
            fn walk(&'ast $self, $v: &mut V) -> V::Result {
                #[allow(unused_imports)]
                use crate::visit::Visitable;
                #[allow(unused_variables)]
                $fn
            }
        }
        impl<V: VisitorMut> WalkableMut<V> for $t {
            #[allow(unused_variables, unused_braces)]
            fn walk(&mut $self, $v: &mut V) -> V::Result {
                #[allow(unused_imports)]
                use crate::visit::VisitableMut;
                $fn
            }
        }
    }
}

pub trait Walkable<'ast, V: Visitor<'ast>> {
    /// Visit each of this node's children with `v`.
    fn walk(&'ast self, v: &mut V) -> V::Result;
}

pub trait WalkableMut<V: VisitorMut> {
    /// Visit each of this node's children with `v`.
    fn walk(&mut self, v: &mut V) -> V::Result;
}

impl_walkable!(Ident, |self, v| { Default::default() });
impl_walkable!(IntLit, |self, v| { Default::default() });
impl_walkable!(BoolLit, |self, v| { Default::default() });
impl_walkable!(CharLit, |self, v| { Default::default() });
impl_walkable!(StringLit, |self, v| { Default::default() });
impl_walkable!(UOpKind, |self, v| { Default::default() });
impl_walkable!(BinOpKind, |self, v| { Default::default() });
impl_walkable!(Error, |self, v| { Default::default() });

impl_walkable!(Program, |self, v| {
    let Program { uses, definitions, span: _ } = self;
    uses.visit(v)?;
    definitions.visit(v)?;
    Default::default()
});

impl_walkable!(Interface, |self, v| {
    let Interface { items, span: _ } = self;
    for item in items {
        item.visit(v)?;
    }
    Default::default()
});

impl_walkable!(Use, |self, v| {
    let Use { span: _, interface } = self;
    interface.visit(v)?;
    Default::default()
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
    let MethodDecl { id, params, ret_types, span: _ } = self;
    id.visit(v)?;
    params.visit(v)?;
    ret_types.visit(v)?;
    Default::default()
});

impl_walkable!(Method, |self, v| {
    let Method { decl, body, span: _ } = self;
    decl.visit(v)?;
    body.visit(v)?;
    Default::default()
});

impl_walkable!(MethodBodyKind, |self, v| {
    match self {
        MethodBodyKind::Block(block) => block.visit(v),
        MethodBodyKind::Error(error) => error.visit(v),
    }
});

impl_walkable! {GlobDecl, |self, v| {
    let GlobDecl {id, typ, val, span:_ } = self;
    typ.visit(v)?;
    id.visit(v)?;
    if let Some(s) = val {
        s.visit(v)?;
    }
    Default::default()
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
    let AssignStmt { targets, values, span: _ } = self;
    for value in values {
        value.visit(v)?;
    }
    for target in targets {
        target.visit(v)?;
    }
    Default::default()
});

impl_walkable! {MultiDeclStmt, |self, v| {
    let MultiDeclStmt { decls, span:_ } = self;
    for decl in decls {
        decl.visit(v)?;
    }
    Default::default()
}}

impl_walkable!(Decl, |self, v| {
    let Decl { id, typ, span: _ } = self;
    typ.visit(v)?;
    id.visit(v)?;
    Default::default()
});

impl_walkable!(IfStmt, |self, v| {
    let IfStmt { cond, then_branch, else_branch, span: _ } = self;
    cond.visit(v)?;
    then_branch.visit(v)?;
    if let Some(eb) = else_branch {
        eb.visit(v)?;
    }
    Default::default()
});

impl_walkable!(WhileStmt, |self, v| {
    let WhileStmt { cond, body, span: _ } = self;
    cond.visit(v)?;
    body.visit(v)?;
    Default::default()
});

impl_walkable!(ReturnStmt, |self, v| {
    let ReturnStmt { values, span: _ } = self;
    for value in values {
        value.visit(v)?;
    }
    Default::default()
});

impl_walkable!(ProcCall, |self, v| {
    let ProcCall { id, args, span: _ } = self;
    id.visit(v)?;
    for arg in args {
        arg.visit(v)?;
    }
    Default::default()
});

impl_walkable!(Block, |self, v| {
    let Block { stmts, span: _ } = self;
    for stmt in stmts {
        stmt.visit(v)?;
    }
    Default::default()
});

impl_walkable!(TypeKind, |self, v| {
    match self {
        TypeKind::Array(arr_type) => arr_type.visit(v),
        TypeKind::Int(_span) | TypeKind::Bool(_span) => Default::default(),
        TypeKind::Error(error) => error.visit(v),
    }
});

impl_walkable!(ArrType, |self, v| {
    let ArrType { of, size, span: _ } = self;
    if let Some(s) = size {
        s.visit(v)?;
    }
    of.visit(v)?;
    Default::default()
});

impl_walkable! {TargetKind, |self, v| {
    match self {
        TargetKind::LValue(lvalue_kind) => lvalue_kind.visit(v),
        TargetKind::Decl(decl)          => decl.visit(v),
        TargetKind::Discard(_span)      => Default::default(),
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

impl_walkable!(GlobDeclValue, |self, v| {
    match self {
        GlobDeclValue::Literal(lit_kind) => lit_kind.visit(v),
        GlobDeclValue::Neg { value, span: _ } => value.visit(v),
    }
});

impl_walkable!(LitKind, |self, v| {
    match self {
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
    let ArrayLit { value, span: _ } = self;
    for item in value {
        item.visit(v)?;
    }
    Default::default()
});

impl_walkable!(ExprIndex, |self, v| {
    let ExprIndex { array, index, span: _ } = self;
    array.visit(v)?;
    index.visit(v)?;
    Default::default()
});

impl_walkable!(LengthCall, |self, v| {
    let LengthCall { param, span: _ } = self;
    param.visit(v)?;
    Default::default()
});

impl_walkable!(UnaryExpr, |self, v| {
    let UnaryExpr { op, operand, span: _ } = self;
    op.visit(v)?;
    operand.visit(v)?;
    Default::default()
});

impl_walkable!(UOp, |self, v| {
    let UOp { kind, span: _ } = self;
    kind.visit(v)?;
    Default::default()
});

impl_walkable!(BinaryExpr, |self, v| {
    let BinaryExpr { op, lhs, rhs, span: _ } = self;
    lhs.visit(v)?;
    op.visit(v)?;
    rhs.visit(v)?;
    Default::default()
});

impl_walkable!(BinOp, |self, v| {
    let BinOp { kind, span: _ } = self;
    kind.visit(v)?;
    Default::default()
});
