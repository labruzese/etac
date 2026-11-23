//! Walking the AST.
//!
//! A [`Visitor`] has a `visit_*` hook for every node type. Each hook's default walks the node's children with the
//! matching `walk_*` function, so a pass overrides the hooks for the nodes it cares about and calls `walk_*` from them
//! to keep going. [`MutVisitor`](crate::mut_visit::MutVisitor) is the same with `&mut` access to the tree.
//!
//! ```
//! use std::ops::ControlFlow;
//!
//! use etac_ast::ast::{ExprKind, WhileStmt};
//! use etac_ast::visit::{self, Visitor};
//!
//! /// Finds the first `while` loop whose condition is not a plain variable.
//! struct ComplexLoop;
//!
//! impl<'ast> Visitor<'ast> for ComplexLoop {
//!     type Result = ControlFlow<&'ast WhileStmt>;
//!
//!     fn visit_while_stmt(&mut self, node: &'ast WhileStmt) -> Self::Result {
//!         if !matches!(*node.cond, ExprKind::Id(_)) {
//!             return ControlFlow::Break(node);
//!         }
//!         visit::walk_while_stmt(self, node)
//!     }
//! }
//! ```
//!
//! A hook returns [`Visitor::Result`]: `()` by default, or [`ControlFlow<B>`](ControlFlow) for a pass that can stop
//! early. [`try_visit!`] propagates a `Break` the way `?` does, and [`walk_list!`] and [`visit_opt!`] visit each node
//! in a list or option.
//!
//! # Traversal order
//!
//! Children are visited in the order their fields are declared in [`ast`](crate::ast), except that:
//!
//! - [`Decl`] and [`GlobDecl`] visit their type before their name;
//! - [`AssignStmt`] visits its values before its targets;
//! - [`ArrType`] visits its size before its element type, so the sizes of `int[n][m]` come in source order.
//!
//! So a pass sees what a declaration depends on before the name it declares. Spans are never visited.
//!
//! # Interfaces
//!
//! Walking a [`Use`] visits its name and then calls [`Visitor::visit_nested_interface`], which does nothing by default.
//! A pass that should see the declarations a program imports overrides it to look up the interface and visit it.
//!
//! # Adding a node type
//!
//! Add a `visit_*` hook for it to `for_each_visit_hook!` and a walk for it to `common_visitor_and_walkers!`, then
//! visit it from the walk of every node that contains it. Walks destructure their node exhaustively, so a new field is
//! a compile error until it is visited or ignored.

use std::convert::Infallible;
use std::ops::ControlFlow;

use etac_stack::ensure_sufficient_stack;

use crate::ast::*;
use crate::ptr::{P, PVec};

/// The result of a traversal: `()`, or [`ControlFlow<B>`] for one that can stop early.
pub trait VisitorResult {
    type Residual;
    fn output() -> Self;
    fn from_residual(residual: Self::Residual) -> Self;
    fn branch(self) -> ControlFlow<Self::Residual>;
}

impl VisitorResult for () {
    type Residual = Infallible;

    fn output() -> Self {}

    fn from_residual(residual: Infallible) -> Self {
        match residual {}
    }

    fn branch(self) -> ControlFlow<Infallible> {
        ControlFlow::Continue(())
    }
}

impl<B> VisitorResult for ControlFlow<B> {
    type Residual = B;

    fn output() -> Self {
        ControlFlow::Continue(())
    }

    fn from_residual(residual: B) -> Self {
        ControlFlow::Break(residual)
    }

    fn branch(self) -> ControlFlow<B> {
        self
    }
}

/// Returns early from the enclosing function if `$e`, a [`VisitorResult`], is a `Break`.
#[macro_export]
macro_rules! try_visit {
    ($e:expr) => {
        match $crate::visit::VisitorResult::branch($e) {
            ::core::ops::ControlFlow::Continue(()) => (),
            #[allow(unreachable_code)]
            ::core::ops::ControlFlow::Break(r) => {
                return $crate::visit::VisitorResult::from_residual(r);
            }
        }
    };
}

/// Calls `$visitor.$method(elem)` for each `elem` of `$list`, returning early at the first `Break`.
#[macro_export]
macro_rules! walk_list {
    ($visitor:expr, $method:ident, $list:expr $(,)?) => {
        for elem in $list {
            $crate::try_visit!($visitor.$method(elem));
        }
    };
}

/// Calls `$visitor.$method(x)` if `$opt` is `Some(x)`, returning early if it breaks.
#[macro_export]
macro_rules! visit_opt {
    ($visitor:expr, $method:ident, $opt:expr $(,)?) => {
        if let Some(x) = $opt {
            $crate::try_visit!($visitor.$method(x));
        }
    };
}

pub use crate::{try_visit, visit_opt, walk_list};

/// Dispatch: `node.visit(v)` calls the hook for the node's type, or visits each node in a container.
///
/// Every step down the tree goes through here, so this is also where a traversal makes sure it has the stack to go
/// on: a visitor can follow a tree of any depth.
pub(crate) trait Visitable<'ast, V: Visitor<'ast>> {
    fn visit(&'ast self, visitor: &mut V) -> V::Result;
}

/// Recursion: `node.walk_ref(v)` visits each of the node's children, without calling the node's own hook.
pub(crate) trait Walkable<'ast, V: Visitor<'ast>> {
    fn walk_ref(&'ast self, visitor: &mut V) -> V::Result;
}

impl<'ast, V: Visitor<'ast>, T: Visitable<'ast, V>> Visitable<'ast, V> for P<T> {
    fn visit(&'ast self, visitor: &mut V) -> V::Result {
        (**self).visit(visitor)
    }
}

impl<'ast, V: Visitor<'ast>, T: Visitable<'ast, V>> Visitable<'ast, V> for Option<T> {
    fn visit(&'ast self, visitor: &mut V) -> V::Result {
        match self {
            Some(node) => node.visit(visitor),
            None => V::Result::output(),
        }
    }
}

impl<'ast, V: Visitor<'ast>, T: Visitable<'ast, V>> Visitable<'ast, V> for PVec<T> {
    fn visit(&'ast self, visitor: &mut V) -> V::Result {
        for node in self {
            try_visit!(node.visit(visitor));
        }
        V::Result::output()
    }
}

// The helpers below build the parts of `common_visitor_and_walkers!` that depend on how a node is passed.
// `mut_visit.rs` defines the same macros for `&mut`.

/// Visits each node in turn, returning early at the first `Break`.
macro_rules! visit_visitable {
    ($visitor:expr, $($node:expr),* $(,)?) => {{
        $(try_visit!(Visitable::visit($node, $visitor));)*
    }};
}

macro_rules! impl_visitable {
    (|&$lt:lifetime $self:ident: $SelfTy:ty, $vis:ident: &mut $vis_ty:ident| $block:block) => {
        impl<$lt, $vis_ty: Visitor<$lt>> Visitable<$lt, $vis_ty> for $SelfTy {
            #[inline]
            fn visit(&$lt $self, $vis: &mut $vis_ty) -> V::Result {
                $block
            }
        }
    };
}

macro_rules! impl_walkable {
    (|&$lt:lifetime $self:ident: $SelfTy:ty, $vis:ident: &mut $vis_ty:ident| $block:block) => {
        impl<$lt, $vis_ty: Visitor<$lt>> Walkable<$lt, $vis_ty> for $SelfTy {
            fn walk_ref(&$lt $self, $vis: &mut $vis_ty) -> V::Result {
                $block
            }
        }
    };
}

macro_rules! fn_visit {
    ($($visit:ident($Ty:ty) => $walk:ident;)*) => {
        $(
            #[doc = concat!(
                "Visits a [`", stringify!($Ty), "`]. By default, walks it with [`", stringify!($walk), "`]."
            )]
            fn $visit(&mut self, node: &'ast $Ty) -> Self::Result {
                Walkable::walk_ref(node, self)
            }
        )*
    };
}

macro_rules! impl_visitable_visit {
    ($($visit:ident($Ty:ty) => $walk:ident;)*) => {
        $(impl_visitable!(|&'ast self: $Ty, visitor: &mut V| {
            ensure_sufficient_stack(|| visitor.$visit(self))
        });)*
    };
}

macro_rules! fn_walk {
    ($($visit:ident($Ty:ty) => $walk:ident;)*) => {
        $(
            #[doc = concat!("Visits each child of a [`", stringify!($Ty), "`].")]
            pub fn $walk<'ast, V: Visitor<'ast>>(visitor: &mut V, node: &'ast $Ty) -> V::Result {
                Walkable::walk_ref(node, visitor)
            }
        )*
    };
}

/// Calls `$macro!` with a `visit_hook(Node) => walk_fn;` entry for every node type.
macro_rules! for_each_visit_hook {
    ($macro:ident!) => {
        $macro! {
            visit_arr_type(ArrType) => walk_arr_type;
            visit_array_lit(ArrayLit) => walk_array_lit;
            visit_array_lit_kind(ArrayLitKind) => walk_array_lit_kind;
            visit_assign_stmt(AssignStmt) => walk_assign_stmt;
            visit_bin_op(BinOp) => walk_bin_op;
            visit_bin_op_kind(BinOpKind) => walk_bin_op_kind;
            visit_binary_expr(BinaryExpr) => walk_binary_expr;
            visit_block(Block) => walk_block;
            visit_bool_lit(BoolLit) => walk_bool_lit;
            visit_char_lit(CharLit) => walk_char_lit;
            visit_decl(Decl) => walk_decl;
            visit_definition_kind(DefinitionKind) => walk_definition_kind;
            visit_error(Error) => walk_error;
            visit_expr_index(ExprIndex) => walk_expr_index;
            visit_expr_kind(ExprKind) => walk_expr_kind;
            visit_glob_decl(GlobDecl) => walk_glob_decl;
            visit_glob_decl_value(GlobDeclValue) => walk_glob_decl_value;
            visit_ident(Ident) => walk_ident;
            visit_if_stmt(IfStmt) => walk_if_stmt;
            visit_int_lit(IntLit) => walk_int_lit;
            visit_interface(Interface) => walk_interface;
            visit_interface_item_kind(InterfaceItemKind) => walk_interface_item_kind;
            visit_length_call(LengthCall) => walk_length_call;
            visit_lit_kind(LitKind) => walk_lit_kind;
            visit_lvalue_kind(LValueKind) => walk_lvalue_kind;
            visit_method(Method) => walk_method;
            visit_method_body_kind(MethodBodyKind) => walk_method_body_kind;
            visit_method_decl(MethodDecl) => walk_method_decl;
            visit_multi_decl_stmt(MultiDeclStmt) => walk_multi_decl_stmt;
            visit_proc_call(ProcCall) => walk_proc_call;
            visit_program(Program) => walk_program;
            visit_return_stmt(ReturnStmt) => walk_return_stmt;
            visit_stmt_kind(StmtKind) => walk_stmt_kind;
            visit_string_lit(StringLit) => walk_string_lit;
            visit_target_kind(TargetKind) => walk_target_kind;
            visit_type_kind(TypeKind) => walk_type_kind;
            visit_unary_expr(UnaryExpr) => walk_unary_expr;
            visit_uop(UOp) => walk_uop;
            visit_uop_kind(UOpKind) => walk_uop_kind;
            visit_use(Use) => walk_use;
            visit_while_stmt(WhileStmt) => walk_while_stmt;
        }
    };
}
pub(crate) use for_each_visit_hook;

/// The visitor trait and the walks, written once for [`Visitor`] (`Visitor<'ast>`) and
/// [`MutVisitor`](crate::mut_visit::MutVisitor) (`(mut) MutVisitor`). Nodes are taken as `&$($lt)? $($mut)? Node`,
/// and the helper macros in scope where this is invoked decide how a child is visited.
macro_rules! common_visitor_and_walkers {
    ($(($mut:ident))? $Visitor:ident$(<$lt:lifetime>)?) => {
        /// A pass over the AST. See the [module docs](self).
        pub trait $Visitor<$($lt)?>: Sized $(${ignore($mut)} + MutVisitorResult<Result = ()>)? {
            $(
                ${ignore($lt)}
                /// What every hook returns: `()`, or `ControlFlow<B>` for a pass that can stop early.
                type Result: VisitorResult = ();

                /// Called after a `use`'s name has been visited. Does nothing by default.
                ///
                /// Override it to go into the interface the `use` names. The lookup should only read: resolve every
                /// `use` (and report the ones that fail) before the pass runs.
                fn visit_nested_interface(&mut self, node: &$lt Use) -> Self::Result {
                    let _ = node;
                    Self::Result::output()
                }
            )?

            crate::visit::for_each_visit_hook! { fn_visit! }
        }

        crate::visit::for_each_visit_hook! { impl_visitable_visit! }

        // Top level

        impl_walkable!(|&$($lt)? $($mut)? self: Program, vis: &mut V| {
            let Program { span: _, uses, definitions } = self;
            visit_visitable!(vis, uses, definitions);
            V::Result::output()
        });

        impl_walkable!(|&$($lt)? $($mut)? self: Interface, vis: &mut V| {
            let Interface { span: _, items } = self;
            visit_visitable!(vis, items);
            V::Result::output()
        });

        impl_walkable!(|&$($lt)? $($mut)? self: Use, vis: &mut V| {
            let Use { span: _, interface } = self;
            visit_visitable!(vis, interface);
            // NB: only a `Visitor` goes into the interface, which is shared by every `use` of it.
            $(${ignore($lt)} $crate::try_visit!(vis.visit_nested_interface(self));)?
            V::Result::output()
        });

        // Definitions

        impl_walkable!(|&$($lt)? $($mut)? self: DefinitionKind, vis: &mut V| {
            match self {
                DefinitionKind::Method(method) => visit_visitable!(vis, method),
                DefinitionKind::GlobDecl(glob_decl) => visit_visitable!(vis, glob_decl),
                DefinitionKind::Error(error) => visit_visitable!(vis, error),
            }
            V::Result::output()
        });

        impl_walkable!(|&$($lt)? $($mut)? self: InterfaceItemKind, vis: &mut V| {
            match self {
                InterfaceItemKind::MethodDecl(method_decl) => visit_visitable!(vis, method_decl),
                InterfaceItemKind::Error(error) => visit_visitable!(vis, error),
            }
            V::Result::output()
        });

        impl_walkable!(|&$($lt)? $($mut)? self: MethodDecl, vis: &mut V| {
            let MethodDecl { span: _, id, params, ret_types } = self;
            visit_visitable!(vis, id, params, ret_types);
            V::Result::output()
        });

        impl_walkable!(|&$($lt)? $($mut)? self: Method, vis: &mut V| {
            let Method { span: _, decl, body } = self;
            visit_visitable!(vis, decl, body);
            V::Result::output()
        });

        impl_walkable!(|&$($lt)? $($mut)? self: MethodBodyKind, vis: &mut V| {
            match self {
                MethodBodyKind::Block(block) => visit_visitable!(vis, block),
                MethodBodyKind::Error(error) => visit_visitable!(vis, error),
            }
            V::Result::output()
        });

        impl_walkable!(|&$($lt)? $($mut)? self: GlobDecl, vis: &mut V| {
            let GlobDecl { span: _, id, typ, val } = self;
            visit_visitable!(vis, typ, id, val); // NB: type before name
            V::Result::output()
        });

        impl_walkable!(|&$($lt)? $($mut)? self: GlobDeclValue, vis: &mut V| {
            match self {
                GlobDeclValue::Literal(lit_kind) => visit_visitable!(vis, lit_kind),
                GlobDeclValue::Neg { span: _, value } => visit_visitable!(vis, value),
            }
            V::Result::output()
        });

        // Statements

        impl_walkable!(|&$($lt)? $($mut)? self: StmtKind, vis: &mut V| {
            match self {
                StmtKind::Assign(assign_stmt) => visit_visitable!(vis, assign_stmt),
                StmtKind::Decls(multi_decl_stmt) => visit_visitable!(vis, multi_decl_stmt),
                StmtKind::If(if_stmt) => visit_visitable!(vis, if_stmt),
                StmtKind::While(while_stmt) => visit_visitable!(vis, while_stmt),
                StmtKind::Return(return_stmt) => visit_visitable!(vis, return_stmt),
                StmtKind::Call(proc_call) => visit_visitable!(vis, proc_call),
                StmtKind::Block(block) => visit_visitable!(vis, block),
                StmtKind::Error(error) => visit_visitable!(vis, error),
            }
            V::Result::output()
        });

        impl_walkable!(|&$($lt)? $($mut)? self: AssignStmt, vis: &mut V| {
            let AssignStmt { span: _, targets, values } = self;
            visit_visitable!(vis, values, targets); // NB: values before targets
            V::Result::output()
        });

        impl_walkable!(|&$($lt)? $($mut)? self: MultiDeclStmt, vis: &mut V| {
            let MultiDeclStmt { span: _, decls } = self;
            visit_visitable!(vis, decls);
            V::Result::output()
        });

        impl_walkable!(|&$($lt)? $($mut)? self: Decl, vis: &mut V| {
            let Decl { span: _, id, typ } = self;
            visit_visitable!(vis, typ, id); // NB: type before name
            V::Result::output()
        });

        impl_walkable!(|&$($lt)? $($mut)? self: IfStmt, vis: &mut V| {
            let IfStmt { span: _, cond, then_branch, else_branch } = self;
            visit_visitable!(vis, cond, then_branch, else_branch);
            V::Result::output()
        });

        impl_walkable!(|&$($lt)? $($mut)? self: WhileStmt, vis: &mut V| {
            let WhileStmt { span: _, cond, body } = self;
            visit_visitable!(vis, cond, body);
            V::Result::output()
        });

        impl_walkable!(|&$($lt)? $($mut)? self: ReturnStmt, vis: &mut V| {
            let ReturnStmt { span: _, values } = self;
            visit_visitable!(vis, values);
            V::Result::output()
        });

        impl_walkable!(|&$($lt)? $($mut)? self: ProcCall, vis: &mut V| {
            let ProcCall { span: _, id, args } = self;
            visit_visitable!(vis, id, args);
            V::Result::output()
        });

        impl_walkable!(|&$($lt)? $($mut)? self: Block, vis: &mut V| {
            let Block { span: _, stmts } = self;
            visit_visitable!(vis, stmts);
            V::Result::output()
        });

        // Types

        impl_walkable!(|&$($lt)? $($mut)? self: TypeKind, vis: &mut V| {
            match self {
                TypeKind::Array(arr_type) => visit_visitable!(vis, arr_type),
                TypeKind::Int(_) | TypeKind::Bool(_) => {}
                TypeKind::Error(error) => visit_visitable!(vis, error),
            }
            V::Result::output()
        });

        impl_walkable!(|&$($lt)? $($mut)? self: ArrType, vis: &mut V| {
            let ArrType { span: _, of, size } = self;
            visit_visitable!(vis, size, of); // NB: size before element type
            V::Result::output()
        });

        // Targets

        impl_walkable!(|&$($lt)? $($mut)? self: TargetKind, vis: &mut V| {
            match self {
                TargetKind::LValue(lvalue_kind) => visit_visitable!(vis, lvalue_kind),
                TargetKind::Decl(decl) => visit_visitable!(vis, decl),
                TargetKind::Discard(_) => {}
                TargetKind::Error(error) => visit_visitable!(vis, error),
            }
            V::Result::output()
        });

        impl_walkable!(|&$($lt)? $($mut)? self: LValueKind, vis: &mut V| {
            match self {
                LValueKind::Id(ident) => visit_visitable!(vis, ident),
                LValueKind::Index(expr_index) => visit_visitable!(vis, expr_index),
            }
            V::Result::output()
        });

        // Expressions

        impl_walkable!(|&$($lt)? $($mut)? self: ExprKind, vis: &mut V| {
            match self {
                ExprKind::Id(ident) => visit_visitable!(vis, ident),
                ExprKind::Lit(lit_kind) => visit_visitable!(vis, lit_kind),
                ExprKind::Index(expr_index) => visit_visitable!(vis, expr_index),
                ExprKind::Call(proc_call) => visit_visitable!(vis, proc_call),
                ExprKind::Length(length_call) => visit_visitable!(vis, length_call),
                ExprKind::Unary(unary_expr) => visit_visitable!(vis, unary_expr),
                ExprKind::Binary(binary_expr) => visit_visitable!(vis, binary_expr),
                ExprKind::Error(error) => visit_visitable!(vis, error),
            }
            V::Result::output()
        });

        impl_walkable!(|&$($lt)? $($mut)? self: LitKind, vis: &mut V| {
            match self {
                LitKind::Int(int_lit) => visit_visitable!(vis, int_lit),
                LitKind::Bool(bool_lit) => visit_visitable!(vis, bool_lit),
                LitKind::Char(char_lit) => visit_visitable!(vis, char_lit),
                LitKind::Array(array_lit_kind) => visit_visitable!(vis, array_lit_kind),
            }
            V::Result::output()
        });

        impl_walkable!(|&$($lt)? $($mut)? self: ArrayLitKind, vis: &mut V| {
            match self {
                ArrayLitKind::String(string_lit) => visit_visitable!(vis, string_lit),
                ArrayLitKind::Array(array_lit) => visit_visitable!(vis, array_lit),
            }
            V::Result::output()
        });

        impl_walkable!(|&$($lt)? $($mut)? self: ArrayLit, vis: &mut V| {
            let ArrayLit { span: _, value } = self;
            visit_visitable!(vis, value);
            V::Result::output()
        });

        impl_walkable!(|&$($lt)? $($mut)? self: ExprIndex, vis: &mut V| {
            let ExprIndex { span: _, array, index } = self;
            visit_visitable!(vis, array, index);
            V::Result::output()
        });

        impl_walkable!(|&$($lt)? $($mut)? self: LengthCall, vis: &mut V| {
            let LengthCall { span: _, param } = self;
            visit_visitable!(vis, param);
            V::Result::output()
        });

        impl_walkable!(|&$($lt)? $($mut)? self: UnaryExpr, vis: &mut V| {
            let UnaryExpr { span: _, op, operand } = self;
            visit_visitable!(vis, op, operand);
            V::Result::output()
        });

        impl_walkable!(|&$($lt)? $($mut)? self: UOp, vis: &mut V| {
            let UOp { span: _, kind } = self;
            visit_visitable!(vis, kind);
            V::Result::output()
        });

        impl_walkable!(|&$($lt)? $($mut)? self: BinaryExpr, vis: &mut V| {
            let BinaryExpr { span: _, op, lhs, rhs } = self;
            visit_visitable!(vis, op, lhs, rhs);
            V::Result::output()
        });

        impl_walkable!(|&$($lt)? $($mut)? self: BinOp, vis: &mut V| {
            let BinOp { span: _, kind } = self;
            visit_visitable!(vis, kind);
            V::Result::output()
        });

        // Leaves

        impl_walkable!(|&$($lt)? $($mut)? self: Ident, _vis: &mut V| {
            let Ident { span: _, sym: _ } = self;
            V::Result::output()
        });

        impl_walkable!(|&$($lt)? $($mut)? self: IntLit, _vis: &mut V| {
            let IntLit { span: _, value: _ } = self;
            V::Result::output()
        });

        impl_walkable!(|&$($lt)? $($mut)? self: BoolLit, _vis: &mut V| {
            let BoolLit { span: _, value: _ } = self;
            V::Result::output()
        });

        impl_walkable!(|&$($lt)? $($mut)? self: CharLit, _vis: &mut V| {
            let CharLit { span: _, value: _ } = self;
            V::Result::output()
        });

        impl_walkable!(|&$($lt)? $($mut)? self: StringLit, _vis: &mut V| {
            let StringLit { span: _, value: _ } = self;
            V::Result::output()
        });

        impl_walkable!(|&$($lt)? $($mut)? self: UOpKind, _vis: &mut V| {
            match self {
                UOpKind::Neg | UOpKind::Not => {}
            }
            V::Result::output()
        });

        impl_walkable!(|&$($lt)? $($mut)? self: BinOpKind, _vis: &mut V| {
            match self {
                BinOpKind::Add | BinOpKind::Sub | BinOpKind::Mul | BinOpKind::HighMul | BinOpKind::Div
                | BinOpKind::Mod | BinOpKind::Eq | BinOpKind::Neq | BinOpKind::Lt | BinOpKind::Gt | BinOpKind::Le
                | BinOpKind::Ge | BinOpKind::LAnd | BinOpKind::LOr => {}
            }
            V::Result::output()
        });

        impl_walkable!(|&$($lt)? $($mut)? self: Error, _vis: &mut V| {
            let Error { span: _, reported: _ } = self;
            V::Result::output()
        });

        crate::visit::for_each_visit_hook! { fn_walk! }
    };
}
pub(crate) use common_visitor_and_walkers;

common_visitor_and_walkers!(Visitor<'ast>);
