extern crate self as etac_ast;

use etac_intern::Symbol;
use etac_macros::AstNode;
use etac_source::Span;

mod macros;
pub mod pretty;
pub mod visit;
pub mod walk;

/// Identifies a node within its file. Nodes in different files can have the same id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NodeId(u32);

/// Assigns ids to nodes, counting up from 0. Every node in a file must get its id from the same one.
#[derive(Default)]
pub struct NodeIdGen(u32);

impl NodeIdGen {
    pub fn fresh(&mut self) -> NodeId {
        let id = NodeId(self.0);
        self.0 += 1;
        id
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Node {
    pub nid: NodeId,
    pub span: Span,
}
pub trait AstNode {
    fn node(&self) -> Node;
    fn nid(&self) -> NodeId {
        self.node().nid
    }
    fn span(&self) -> Span {
        self.node().span
    }
}
impl AstNode for Node {
    fn node(&self) -> Node {
        *self
    }
}

#[derive(AstNode)]
pub struct Error {
    pub node: Node,
}

// Top level

#[derive(AstNode)]
pub struct Program {
    pub node: Node,
    pub uses: Box<[Use]>,
    pub definitions: Box<[DefinitionKind]>,
}

#[derive(AstNode)]
pub struct Interface {
    pub node: Node,
    pub items: Box<[InterfaceItemKind]>,
}

#[derive(AstNode)]
pub struct Use {
    pub node: Node,
    pub interface: Ident,
}

// Definitions

#[derive(AstNode)]
pub enum DefinitionKind {
    Method(Method),
    GlobDecl(GlobDecl),
    Error(Error),
}

#[derive(AstNode)]
pub enum InterfaceItemKind {
    MethodDecl(MethodDecl),
    Error(Error),
}

#[derive(AstNode)]
pub struct MethodDecl {
    pub node: Node,
    pub id: Ident,
    pub params: Box<[Decl]>,
    pub ret_types: Box<[TypeKind]>,
}

#[derive(AstNode)]
pub struct Method {
    pub node: Node,
    pub decl: MethodDecl,
    pub body: MethodBodyKind,
}

#[derive(AstNode)]
pub enum MethodBodyKind {
    Block(Block),
    Error(Error),
}

#[derive(AstNode)]
pub struct GlobDecl {
    pub node: Node,
    pub id: Ident,
    pub typ: TypeKind,
    pub val: Option<LitKind>,
}

// Statements

#[derive(AstNode)]
pub enum StmtKind {
    Assign(AssignStmt),
    Decls(MultiDeclStmt),
    If(IfStmt),
    While(WhileStmt),
    Return(ReturnStmt),
    Call(ProcCall),
    Block(Block),
    Error(Error),
}

#[derive(AstNode)]
pub struct AssignStmt {
    pub node: Node,
    pub targets: Box<[TargetKind]>,
    pub values: Box<[ExprKind]>,
}

#[derive(AstNode)]
pub struct MultiDeclStmt {
    pub node: Node,
    pub decls: Box<[Decl]>,
}

#[derive(AstNode)]
pub struct Decl {
    pub node: Node,
    pub id: Ident,
    pub typ: TypeKind,
}

#[derive(AstNode)]
pub struct IfStmt {
    pub node: Node,
    pub cond: Box<ExprKind>,
    pub then_branch: Box<StmtKind>,
    pub else_branch: Option<Box<StmtKind>>,
}

#[derive(AstNode)]
pub struct WhileStmt {
    pub node: Node,
    pub cond: Box<ExprKind>,
    pub body: Box<StmtKind>,
}

#[derive(AstNode)]
pub struct ReturnStmt {
    pub node: Node,
    pub values: Box<[ExprKind]>,
}

#[derive(AstNode)]
pub struct ProcCall {
    pub node: Node,
    pub id: Ident,
    pub args: Box<[ExprKind]>,
}

#[derive(AstNode)]
pub struct Block {
    pub node: Node,
    pub stmts: Box<[StmtKind]>,
}

// Types

#[derive(AstNode)]
pub enum TypeKind {
    Array(ArrType),
    Int(Node),
    Bool(Node),
    Error(Error),
}

#[derive(AstNode)]
pub struct ArrType {
    pub node: Node,
    pub of: Box<TypeKind>,
    pub size: Option<Box<ExprKind>>,
}

// Targets & LValues

#[derive(AstNode)]
pub enum TargetKind {
    LValue(LValueKind),
    Decl(Decl),
    Discard(Node),
    Error(Error),
}

#[derive(AstNode)]
pub enum LValueKind {
    Id(Ident),
    Index(ExprIndex),
}

// ---- Expressions ----

#[derive(AstNode)]
pub enum ExprKind {
    Id(Ident),
    Lit(LitKind),
    Index(ExprIndex),
    Call(ProcCall),
    Length(LengthCall),
    Unary(UnaryExpr),
    Binary(BinaryExpr),
    Error(Error),
}

#[derive(AstNode)]
pub struct Ident {
    pub node: Node,
    pub sym: Symbol,
}

#[derive(AstNode)]
pub enum LitKind {
    NegInt(NegIntLit),
    Int(IntLit),
    Bool(BoolLit),
    Char(CharLit),
    Array(ArrayLitKind),
}

#[derive(AstNode)]
pub struct NegIntLit {
    pub node: Node,
    pub value: u64,
}

#[derive(AstNode)]
pub struct IntLit {
    pub node: Node,
    pub value: u64,
}

#[derive(AstNode)]
pub struct BoolLit {
    pub node: Node,
    pub value: bool,
}

#[derive(AstNode)]
pub struct CharLit {
    pub node: Node,
    pub value: char,
}

#[derive(AstNode)]
pub enum ArrayLitKind {
    String(StringLit),
    Array(ArrayLit),
}

#[derive(AstNode)]
pub struct StringLit {
    pub node: Node,
    pub value: Symbol,
}

#[derive(AstNode)]
pub struct ArrayLit {
    pub node: Node,
    pub value: Box<[ExprKind]>,
}

#[derive(AstNode)]
pub struct ExprIndex {
    pub node: Node,
    pub array: Box<ExprKind>,
    pub index: Box<ExprKind>,
}

#[derive(AstNode)]
pub struct LengthCall {
    pub node: Node,
    pub param: Box<ExprKind>,
}

// Operators
#[derive(AstNode)]
pub struct UnaryExpr {
    pub node: Node,
    pub op: UOp,
    pub operand: Box<ExprKind>,
}

#[derive(AstNode)]
pub struct UOp {
    pub node: Node,
    pub kind: UOpKind,
}
// Not a node
pub enum UOpKind {
    Neg,
    Not,
}

#[derive(AstNode)]
pub struct BinaryExpr {
    pub node: Node,
    pub op: BinOp,
    pub lhs: Box<ExprKind>,
    pub rhs: Box<ExprKind>,
}

#[derive(AstNode)]
pub struct BinOp {
    pub node: Node,
    pub kind: BinOpKind,
}
// Not a node
pub enum BinOpKind {
    Add,
    Sub,
    Mul,
    HighMul,
    Div,
    Mod,
    Eq,
    Neq,
    Lt,
    Gt,
    Le,
    Ge,
    LAnd,
    LOr,
}
