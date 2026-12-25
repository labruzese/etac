use crate::*;
use paste::paste;
use std::ops::ControlFlow;

macro_rules! visit_shared {
    ($node:ident) => {
        paste! {
            fn [<visit_ $node:snake>](&mut self, node: &'ast $node) -> ControlFlow<Self::Break> {
                use crate::walk::Walkable;
                node.walk(self)
            }
        }
    };
}

macro_rules! visit_mut {
    ($node:ident) => {
        paste! {
            fn [<visit_ $node:snake>](&mut self, node: &mut $node) -> ControlFlow<Self::Break> {
                use crate::walk::WalkableMut;
                node.walk(self)
            }
        }
    };
}

macro_rules! impl_visitable {
    ($node:ident) => {
        impl<'ast, V: Visitor<'ast>> Visitable<'ast, V> for $node {
            fn visit(&'ast self, v: &mut V) -> ControlFlow<V::Break> {
                paste! { v.[<visit_ $node:snake>](self) }
            }
        }
    };
}

macro_rules! impl_visitable_mut {
    ($node:ident) => {
        impl<V: VisitorMut> VisitableMut<V> for $node {
            fn visit(&mut self, v: &mut V) -> ControlFlow<V::Break> {
                paste! { v.[<visit_ $node:snake>](self) }
            }
        }
    };
}

/// A traversal of the tree, with a `visit_*` method for every node.
///
/// Each method defaults to visiting the node's children. Overriding one replaces that, so call `node.walk(self)` to
/// carry on into the children, or leave it out to skip them.
pub trait Visitor<'ast>: Sized {
    /// What a traversal that stops early stops with. [`Infallible`](std::convert::Infallible) if it never does.
    type Break;

    for_each_ast_node!(visit_shared);
}
/// Like [`Visitor`], but the nodes can be changed.
pub trait VisitorMut: Sized {
    /// What a traversal that stops early stops with. [`Infallible`](std::convert::Infallible) if it never does.
    type Break;

    for_each_ast_node!(visit_mut);
}

pub trait Visitable<'ast, V: Visitor<'ast>> {
    #[must_use]
    fn visit(&'ast self, v: &mut V) -> ControlFlow<V::Break>;
}

pub trait VisitableMut<V: VisitorMut> {
    #[must_use]
    fn visit(&mut self, v: &mut V) -> ControlFlow<V::Break>;
}

for_each_ast_node!(impl_visitable);

for_each_ast_node!(impl_visitable_mut);

// Box
impl<'ast, V: Visitor<'ast>, T: Visitable<'ast, V> + ?Sized> Visitable<'ast, V> for Box<T> {
    fn visit(&'ast self, v: &mut V) -> ControlFlow<V::Break> {
        (**self).visit(v)
    }
}
impl<V: VisitorMut, T: VisitableMut<V> + ?Sized> VisitableMut<V> for Box<T> {
    fn visit(&mut self, v: &mut V) -> ControlFlow<V::Break> {
        (**self).visit(v)
    }
}
