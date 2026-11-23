//! Changing the AST in place.
//!
//! [`MutVisitor`] has the same hooks as [`Visitor`](crate::visit::Visitor), each given `&mut` access to its node, and
//! the same `walk_*` functions. A hook can change a node's fields or replace the node with `*node = ...`. There is no
//! early exit: every hook returns `()`.
//!
//! ```
//! use etac_ast::ast::IntLit;
//! use etac_ast::mut_visit::MutVisitor;
//!
//! /// Replaces every integer literal with `0`.
//! struct ZeroInts;
//!
//! impl MutVisitor for ZeroInts {
//!     fn visit_int_lit(&mut self, node: &mut IntLit) {
//!         node.value = 0;
//!     }
//! }
//! ```
//!
//! A `MutVisitor` doesn't go into the interfaces a program `use`s: they are shared between programs.

use etac_stack::ensure_sufficient_stack;

use crate::ast::*;
use crate::ptr::{P, PVec};
use crate::visit::VisitorResult;

mod sealed {
    use crate::visit::VisitorResult;

    /// Gives [`MutVisitor`](super::MutVisitor) the `Result` the shared walks return, fixed to `()`.
    pub trait MutVisitorResult {
        type Result: VisitorResult;
    }

    impl<T> MutVisitorResult for T {
        type Result = ();
    }
}

use sealed::MutVisitorResult;

/// Dispatch: `node.visit_mut(v)` calls the hook for the node's type, or visits each node in a container.
pub(crate) trait MutVisitable<V: MutVisitor> {
    fn visit_mut(&mut self, visitor: &mut V);
}

/// Recursion: `node.walk_mut(v)` visits each of the node's children, without calling the node's own hook.
pub(crate) trait MutWalkable<V: MutVisitor> {
    fn walk_mut(&mut self, visitor: &mut V);
}

impl<V: MutVisitor, T: MutVisitable<V>> MutVisitable<V> for P<T> {
    fn visit_mut(&mut self, visitor: &mut V) {
        (**self).visit_mut(visitor)
    }
}

impl<V: MutVisitor, T: MutVisitable<V>> MutVisitable<V> for Option<T> {
    fn visit_mut(&mut self, visitor: &mut V) {
        if let Some(node) = self {
            node.visit_mut(visitor)
        }
    }
}

impl<V: MutVisitor, T: MutVisitable<V>> MutVisitable<V> for PVec<T> {
    fn visit_mut(&mut self, visitor: &mut V) {
        for node in self {
            node.visit_mut(visitor);
        }
    }
}

// The `&mut` versions of the helpers in `visit.rs`, used by `common_visitor_and_walkers!` below.

macro_rules! visit_visitable {
    ($visitor:expr, $($node:expr),* $(,)?) => {{
        $(MutVisitable::visit_mut($node, $visitor);)*
    }};
}

macro_rules! impl_visitable {
    (|&mut $self:ident: $SelfTy:ty, $vis:ident: &mut $vis_ty:ident| $block:block) => {
        impl<$vis_ty: MutVisitor> MutVisitable<$vis_ty> for $SelfTy {
            #[inline]
            fn visit_mut(&mut $self, $vis: &mut $vis_ty) {
                $block
            }
        }
    };
}

macro_rules! impl_walkable {
    (|&mut $self:ident: $SelfTy:ty, $vis:ident: &mut $vis_ty:ident| $block:block) => {
        impl<$vis_ty: MutVisitor> MutWalkable<$vis_ty> for $SelfTy {
            fn walk_mut(&mut $self, $vis: &mut $vis_ty) -> V::Result {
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
            fn $visit(&mut self, node: &mut $Ty) {
                MutWalkable::walk_mut(node, self)
            }
        )*
    };
}

macro_rules! impl_visitable_visit {
    ($($visit:ident($Ty:ty) => $walk:ident;)*) => {
        $(impl_visitable!(|&mut self: $Ty, visitor: &mut V| {
            ensure_sufficient_stack(|| visitor.$visit(self))
        });)*
    };
}

macro_rules! fn_walk {
    ($($visit:ident($Ty:ty) => $walk:ident;)*) => {
        $(
            #[doc = concat!("Visits each child of a [`", stringify!($Ty), "`].")]
            pub fn $walk<V: MutVisitor>(visitor: &mut V, node: &mut $Ty) {
                MutWalkable::walk_mut(node, visitor)
            }
        )*
    };
}

crate::visit::common_visitor_and_walkers!((mut) MutVisitor);
