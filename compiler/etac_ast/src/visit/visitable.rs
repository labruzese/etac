use super::{Visitor, VisitorResult};
use crate::ptr::{P, PVec};
use crate::visit;

macro_rules! for_each_ast_node {
    ($other_macro:ident) => {
        $other_macro! {
            Program           => visit_program,
            Interface         => visit_interface,
            Use               => visit_use,
            DefinitionKind    => visit_definition_kind,
            InterfaceItemKind => visit_interface_item_kind,
            MethodDecl        => visit_method_decl,
            Method            => visit_method,
            MethodBodyKind    => visit_method_body_kind,
            GlobDecl          => visit_glob_decl,
            StmtKind          => visit_stmt_kind,
            AssignStmt        => visit_assign_stmt,
            MultiDeclStmt     => visit_multi_decl_stmt,
            Decl              => visit_decl,
            IfStmt            => visit_if_stmt,
            WhileStmt         => visit_while_stmt,
            ReturnStmt        => visit_return_stmt,
            ProcCall          => visit_proc_call,
            Block             => visit_block,
            TypeKind          => visit_type_kind,
            ArrType           => visit_arr_type,
            TargetKind        => visit_target_kind,
            LValueKind        => visit_lvalue_kind,
            ExprKind          => visit_expr_kind,
            Ident             => visit_ident,
            GlobDeclValue     => visit_glob_decl_value,
            LitKind           => visit_lit_kind,
            IntLit            => visit_int_lit,
            BoolLit           => visit_bool_lit,
            CharLit           => visit_char_lit,
            ArrayLitKind      => visit_array_lit_kind,
            StringLit         => visit_string_lit,
            ArrayLit          => visit_array_lit,
            ExprIndex         => visit_expr_index,
            LengthCall        => visit_length_call,
            UnaryExpr         => visit_unary_expr,
            UOp               => visit_uop,
            UOpKind           => visit_uop_kind,
            BinaryExpr        => visit_binary_expr,
            BinOp             => visit_bin_op,
            BinOpKind         => visit_bin_op_kind,
            Error             => visit_error,
        }
    }
}

macro_rules! make_visitor {
    ($($ty:ty => $m:ident),* $(,)?) => {
        /// A pass over the AST that reads it.
        ///
        /// There is one hook per AST node type. Each hook's default body walks the node's children with
        /// [`Walkable::walk`], so a visitor that overrides nothing visits the whole tree and does nothing.
        /// Override the hooks for the nodes you care about, and call `node.walk(self)` from them to keep
        /// descending into the tree.
        ///
        /// Nodes are borrowed for `'ast`, the lifetime of the tree, so a visitor can keep references to the
        /// nodes it is handed.
        ///
        /// See the [module docs](mod@crate::visit) for a guide and examples.
        pub trait Visitor<'ast>: Sized {
            /// What every hook returns: `()` for a pass that always visits the whole tree, or
            /// [`ControlFlow<B>`](std::ops::ControlFlow) for one that can stop early by returning
            /// `ControlFlow::Break(B)`. See [`VisitorResult`].
            type Result: VisitorResult;
            $(
                #[doc = concat!(
                    "Called for each [`", stringify!($ty), "`](crate::", stringify!($ty), "). ",
                    "By default, walks its children with [`Walkable::walk`]."
                )]
                fn $m(&mut self, node: &'ast $ty) -> Self::Result {
                    Walkable::walk(node, self)
                }
            )*
        }
        $(
            impl<'ast, V: Visitor<'ast>> Visitable<'ast, V> for $ty {
                #[inline]
                fn visit(&'ast self, v: &mut V) -> V::Result { ensure_sufficient_stack(|| v.$m(self)) }
            }
        )*
    }
}

pub mod borrowed {
    use super::*;

    for_each_ast_node!(make_visitor);

    /// Dispatch for [`Visitor`]: `node.visit(v)` calls the hook for the type of `node`.
    ///
    /// For an AST node of type `Foo`, `node.visit(v)` is `v.visit_foo(node)`. It is also implemented for containers of
    /// nodes, so it works on any field of a node without unwrapping it first:
    ///
    /// - [`P<T>`](crate::ptr::P) and `Box<T>` visit the `T`.
    /// - `Option<T>` visits the `T` if there is one, and does nothing for `None`.
    /// - [`PVec<T>`](crate::ptr::PVec), `Vec<T>` and `[T]` visit each element in order, stopping at the first one that
    ///   returns `Break`.
    ///
    /// Inside a hook, call `.visit(self)` on the node's *children*. Calling it on the node the hook was given calls the
    /// same hook again and recurses forever; use [`Walkable::walk`](crate::walk::Walkable::walk) to visit the node's
    /// children instead.
    ///
    /// Visiting a node also makes sure there is stack left to do it, so a traversal that goes from node to node this
    /// way can follow a tree of any depth. Calling a hook directly (`v.visit_foo(node)`) skips that.
    pub trait Visitable<'ast, V: Visitor<'ast>> {
        /// Call `v`'s hook for this node, or for each node in this container.
        fn visit(&'ast self, v: &mut V) -> V::Result;
    }
}

pub mod mutable {
    use super::*;

    pub trait Visitable<V: Visitor> {
        /// Call `v`'s hook for this node, or for each node in this container.
        fn visit(&mut self, v: &mut V) -> V::Result;
    }
}

pub mod owned {
    use super::*;

    pub trait Visitable<V: Visitor> {
        /// Call `v`'s hook for this node, or for each node in this container, consuming it.
        fn visit(self, v: &mut V) -> V::Result;
    }
}

// ---- Box<T> ----

impl<'ast, V: borrowed::Visitor<'ast>, T: borrowed::Visitable<'ast, V> + ?Sized> borrowed::Visitable<'ast, V> for Box<T> {
    #[inline]
    fn visit(&'ast self, v: &mut V) -> V::Result {
        (**self).visit(v)
    }
}
impl<V: mutable::Visitor, T: mutable::Visitable<V> + ?Sized> mutable::Visitable<V> for Box<T> {
    #[inline]
    fn visit(&mut self, v: &mut V) -> V::Result {
        (**self).visit(v)
    }
}
impl<V: owned::Visitor, T: owned::Visitable<V>> owned::Visitable<V> for Box<T> {
    #[inline]
    fn visit(self, v: &mut V) -> V::Result {
        (*self).visit(v)
    }
}

// ---- P<T> ----

impl<'ast, V: borrowed::Visitor<'ast>, T: borrowed::Visitable<'ast, V>> borrowed::Visitable<'ast, V> for P<T> {
    #[inline]
    fn visit(&'ast self, v: &mut V) -> V::Result {
        (**self).visit(v)
    }
}
impl<V: mutable::Visitor, T: mutable::Visitable<V>> mutable::Visitable<V> for P<T> {
    #[inline]
    fn visit(&mut self, v: &mut V) -> V::Result {
        (**self).visit(v)
    }
}
impl<V: owned::Visitor, T: owned::Visitable<V>> owned::Visitable<V> for P<T> {
    #[inline]
    fn visit(self, v: &mut V) -> V::Result {
        self.into_inner().visit(v)
    }
}

// ---- Option<T> ----

impl<'ast, V: borrowed::Visitor<'ast>, T: borrowed::Visitable<'ast, V>> borrowed::Visitable<'ast, V> for Option<T> {
    fn visit(&'ast self, v: &mut V) -> V::Result {
        if let Some(x) = self {
            visit!(x.visit(v));
        }
        V::Result::output()
    }
}
impl<V: mutable::Visitor, T: mutable::Visitable<V>> mutable::Visitable<V> for Option<T> {
    fn visit(&mut self, v: &mut V) -> V::Result {
        if let Some(x) = self {
            visit!(x.visit(v));
        }
        V::Result::output()
    }
}
impl<V: owned::Visitor, T: owned::Visitable<V>> owned::Visitable<V> for Option<T> {
    fn visit(self, v: &mut V) -> V::Result {
        if let Some(x) = self {
            visit!(x.visit(v));
        }
        V::Result::output()
    }
}

// ---- [T] ----

impl<'ast, V: borrowed::Visitor<'ast>, T: borrowed::Visitable<'ast, V>> borrowed::Visitable<'ast, V> for [T] {
    fn visit(&'ast self, v: &mut V) -> V::Result {
        for x in self {
            visit!(x.visit(v));
        }
        V::Result::output()
    }
}
impl<V: mutable::Visitor, T: mutable::Visitable<V>> mutable::Visitable<V> for [T] {
    fn visit(&mut self, v: &mut V) -> V::Result {
        for x in self {
            visit!(x.visit(v));
        }
        V::Result::output()
    }
}
// Slices have no owned impl: you can't move out of a `[T]`

// ---- Vec<T> ----

impl<'ast, V: borrowed::Visitor<'ast>, T: borrowed::Visitable<'ast, V>> borrowed::Visitable<'ast, V> for Vec<T> {
    #[inline]
    fn visit(&'ast self, v: &mut V) -> V::Result {
        self.as_slice().visit(v)
    }
}
impl<V: mutable::Visitor, T: mutable::Visitable<V>> mutable::Visitable<V> for Vec<T> {
    #[inline]
    fn visit(&mut self, v: &mut V) -> V::Result {
        self.as_mut_slice().visit(v)
    }
}
impl<V: owned::Visitor, T: owned::Visitable<V>> owned::Visitable<V> for Vec<T> {
    fn visit(self, v: &mut V) -> V::Result {
        for x in self {
            visit!(x.visit(v));
        }
        V::Result::output()
    }
}

// ---- PVec<T> ----

impl<'ast, V: borrowed::Visitor<'ast>, T: borrowed::Visitable<'ast, V>> borrowed::Visitable<'ast, V> for PVec<T> {
    #[inline]
    fn visit(&'ast self, v: &mut V) -> V::Result {
        self.as_slice().visit(v)
    }
}
impl<V: mutable::Visitor, T: mutable::Visitable<V>> mutable::Visitable<V> for PVec<T> {
    #[inline]
    fn visit(&mut self, v: &mut V) -> V::Result {
        self.as_mut_slice().visit_mut(v)
    }
}
impl<V: owned::Visitor, T: owned::Visitable<V>> owned::Visitable<V> for PVec<T> {
    #[inline]
    fn visit(self, v: &mut V) -> V::Result {
        self.into_vec().visit(v)
    }
}
