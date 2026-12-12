#![feature(try_trait_v2)]

use etac_intern::Symbol;
use etac_source::Span;

pub mod walk;
pub mod visit;
mod macros;

pub type NodeId = u32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Node {
    pub nid: NodeId,
    pub span: Span,
}

pub struct Error {
    pub node: Node
}

pub enum Fallible<T> {
    Ok(T),
    Err(Error),
}

// Top level

pub struct Program {
    pub node: Node,
    pub uses: Box<Use>,
    pub definitions: Box<DefinitionKind>,
}

pub struct Interface {
    pub node: Node,
    pub items: Vec<InterfaceItemKind>,
}

pub struct Use {
    pub node: Node,
    pub interface: Ident,
}

// Definitions

pub enum DefinitionKind {
    Method(Method),
    GlobDecl(GlobDecl),
    Error(Error),
}

pub enum InterfaceItemKind {
    MethodDecl(MethodDecl),
    Error(Error),
}

pub struct MethodDecl {
    pub node: Node,
    pub id: Ident,
    pub params: Box<Decl>,
    pub ret_types: Box<TypeKind>,
}

pub struct Method {
    pub node: Node,
    pub decl: MethodDecl,
    pub body: MethodBodyKind,
}

pub enum MethodBodyKind {
    Block(Block),
    Error(Error),
}

pub struct GlobDecl {
    pub node: Node,
    pub id: Ident,
    pub typ: TypeKind,
    pub val: Option<GlobDeclValue>,
}

// Statements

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

pub struct AssignStmt {
    pub node: Node,
    pub targets: Vec<TargetKind>,
    pub values: Vec<ExprKind>,
}

pub struct MultiDeclStmt {
    pub node: Node,
    pub decls: Vec<Decl>,
}

pub struct Decl {
    pub node: Node,
    pub id: Ident,
    pub typ: TypeKind,
}

pub struct IfStmt {
    pub node: Node,
    pub cond: Box<ExprKind>,
    pub then_branch: Box<StmtKind>,
    pub else_branch: Option<Box<StmtKind>>,
}

pub struct WhileStmt {
    pub node: Node,
    pub cond: Box<ExprKind>,
    pub body: Box<StmtKind>,
}

pub struct ReturnStmt {
    pub node: Node,
    pub values: Vec<ExprKind>,
}

pub struct ProcCall {
    pub node: Node,
    pub id: Ident,
    pub args: Vec<ExprKind>,
}

pub struct Block {
    pub node: Node,
    pub stmts: Vec<StmtKind>,
}

// Types

pub enum TypeKind {
    Array(ArrType),
    Int(Span),
    Bool(Span),
    Error(Error),
}

pub struct ArrType {
    pub node: Node,
    pub of: Box<TypeKind>,
    pub size: Option<Box<ExprKind>>,
}

// Targets & LValues

pub enum TargetKind {
    LValue(LValueKind),
    Decl(Decl),
    Discard(Span),
    Error(Error),
}

pub enum LValueKind {
    Id(Ident),
    Index(ExprIndex),
}

// ---- Expressions ----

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

pub struct Ident {
    pub node: Node,
    pub sym: Symbol,
}

pub enum GlobDeclValue {
    Literal(LitKind),
    Neg { node: Node, value: IntLit },
}

pub enum LitKind {
    Int(IntLit),
    Bool(BoolLit),
    Char(CharLit),
    Array(ArrayLitKind),
}

pub struct IntLit {
    pub node: Node,
    pub value: u64,
}

pub struct BoolLit {
    pub node: Node,
    pub value: bool,
}

pub struct CharLit {
    pub node: Node,
    pub value: char,
}

pub enum ArrayLitKind {
    String(StringLit),
    Array(ArrayLit),
}

pub struct StringLit {
    pub node: Node,
    pub value: Symbol,
}

pub struct ArrayLit {
    pub node: Node,
    pub value: Vec<ExprKind>,
}

pub struct ExprIndex {
    pub node: Node,
    pub array: Box<ExprKind>,
    pub index: Box<ExprKind>,
}

pub struct LengthCall {
    pub node: Node,
    pub param: Box<ExprKind>,
}

// Operators
pub struct UnaryExpr {
    pub node: Node,
    pub op: UOp,
    pub operand: Box<ExprKind>,
}

pub struct UOp {
    pub node: Node,
    pub kind: UOpKind,
}
// Not a node
pub enum UOpKind {
    Neg,
    Not,
}

pub struct BinaryExpr {
    pub node: Node,
    pub op: BinOp,
    pub lhs: Box<ExprKind>,
    pub rhs: Box<ExprKind>,
}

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

impl ExprKind {
    pub fn node(&self) -> Node {
        match self {
            ExprKind::Id(n) => n.node,
            ExprKind::Lit(l) => l.node(),
            ExprKind::Index(n) => n.node,
            ExprKind::Call(n) => n.node,
            ExprKind::Length(n) => n.node,
            ExprKind::Unary(n) => n.node,
            ExprKind::Binary(n) => n.node,
            ExprKind::Error(e) => e.node,
        }
    }
}

impl LitKind {
    pub fn node(&self) -> Node {
        match self {
            LitKind::Int(n) => n.node,
            LitKind::Bool(n) => n.node,
            LitKind::Char(n) => n.node,
            LitKind::Array(ArrayLitKind::String(n)) => n.node,
            LitKind::Array(ArrayLitKind::Array(n)) => n.node,
        }
    }
}

impl StmtKind {
    pub fn node(&self) -> Node {
        match self {
            StmtKind::Assign(n) => n.node,
            StmtKind::Decls(n) => n.node,
            StmtKind::If(n) => n.node,
            StmtKind::While(n) => n.node,
            StmtKind::Return(n) => n.node,
            StmtKind::Call(n) => n.node,
            StmtKind::Block(n) => n.node,
            StmtKind::Error(e) => e.node,
        }
    }
}

