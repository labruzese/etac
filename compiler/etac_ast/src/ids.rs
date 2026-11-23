use crate::ast::*;

macro_rules! impl_nodeid {
    ($($ty:ty),+) => {
        $(
            impl crate::ast::Node for $ty {
                fn id(&self) -> NodeId {
                    std::ptr::from_ref(self).addr()
                }
            }
        )+
    }
}

impl_nodeid! {
    ArrType, ArrayLit, ArrayLitKind, AssignStmt, BinOp, BinOpKind, BinaryExpr, Block, BoolLit, CharLit, Decl,
    DefinitionKind, Error, ExprIndex, ExprKind, GlobDecl, GlobDeclValue, Ident, IfStmt, IntLit, Interface,
    InterfaceItemKind, LValueKind, LengthCall, LitKind, Method, MethodBodyKind, MethodDecl, MultiDeclStmt, ProcCall,
    Program, ReturnStmt, StmtKind, StringLit, TargetKind, TypeKind, UOp, UOpKind, UnaryExpr, Use, WhileStmt
}
