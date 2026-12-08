use crate::*;
use paste::paste;

macro_rules! visit_shared {
    ($node:ident) => {
        paste!{
            fn [<visit_ $node:snake>](&mut self, node: &'ast $node) -> Self::Result {
                use crate::walk::Walkable;
                node.walk(self)
            }
        }
    }
}

macro_rules! visit_mut {
    ($node:ident) => {
        paste!{
            fn [<visit_ $node:snake>](&mut self, node: &mut $node) -> Self::Result {
                use crate::walk::WalkableMut;
                node.walk(self)
            }
        }
    }
}

macro_rules! impl_visitable {
    ($node:ident) => {
        impl<'ast, V: Visitor<'ast>> Visitable<'ast, V> for $node {
            fn visit(&'ast self, v: &mut V) -> V::Result {
                paste! { v.[<visit_ $node:snake>](self) }
            }
        }
    }
}

macro_rules! impl_visitable_mut {
    ($node:ident) => {
        impl<V: VisitorMut> VisitableMut<V> for $node {
            fn visit(&mut self, v: &mut V) -> V::Result {
                paste! { v.[<visit_ $node:snake>](self) }
            }
        }
    }
}

pub trait Visitor<'ast>: Sized {
    type Result: std::ops::Try + Default;

    for_each_ast_node!(visit_shared);
}
pub trait VisitorMut: Sized {
    type Result: std::ops::Try + Default;

    for_each_ast_node!(visit_mut);
}

pub trait Visitable<'ast, V: Visitor<'ast>> {
    #[must_use]
    fn visit(&'ast self, v: &mut V) -> V::Result;
}

pub trait VisitableMut<V: VisitorMut> {
    #[must_use]
    fn visit(&mut self, v: &mut V) -> V::Result;
}

for_each_ast_node!(impl_visitable);

for_each_ast_node!(impl_visitable_mut);


// Box
impl<'ast, V: Visitor<'ast>, T: Visitable<'ast, V> + ?Sized> Visitable<'ast, V> for Box<T> {
    fn visit(&'ast self, v: &mut V) -> V::Result {
        (**self).visit(v)
    }
}
impl<V: VisitorMut, T: VisitableMut<V> + ?Sized> VisitableMut<V> for Box<T> {
    fn visit(&mut self, v: &mut V) -> V::Result {
        (**self).visit(v)
    }
}
