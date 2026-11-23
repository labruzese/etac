use std::{convert::Infallible, ops::ControlFlow};

/// The result of a traversal: `()`, or [`ControlFlow<B>`] for a traversal that can stop early.
///
/// This is what lets the same traversal code serve both visitors that always visit the whole tree and visitors that
/// stop at the first `Break`.
///
/// Pick one of the two implementations as your visitor's
/// [`Result`](crate::visit::Visitor::Result); there should be no need to implement this trait for anything else.
///
/// The methods are used behind [`try_visit!`](crate::try_visit!), which is very similar to `?`.
pub trait VisitorResult {
    /// What an early exit carries: `B` for `ControlFlow<B>`, or [`Infallible`] for `()`, which can't exit early.
    type Output: Default;
    type Residual;
    /// The result of a traversal that ran to completion: `()` or `ControlFlow::Continue(())`.
    fn from_output(o: Self::Output) -> Self;
    /// The result of a traversal that stopped early: `ControlFlow::Break(r)`.
    fn from_residual(r: Self::Residual) -> Self;
    /// Whether to keep going (`Continue(())`) or stop (`Break` with the residual).
    fn branch(self) -> ControlFlow<Self::Residual, Self::Output>;
}

impl VisitorResult for () {
    type Output = ();
    type Residual = Infallible;
    fn from_output(_: ()) -> Self {}
    fn from_residual(_: !) -> Self {
    }
    fn branch(self) -> ControlFlow<Infallible> {
        ControlFlow::Continue(())
    }
}

impl<B, C: Default> VisitorResult for ControlFlow<B, C> {
    type Output = C;
    type Residual = B;
    fn from_output(o: C) -> Self {
        ControlFlow::Continue(o)
    }
    fn from_residual(r: B) -> Self {
        ControlFlow::Break(r)
    }
    fn branch(self) -> ControlFlow<B, C> {
        self
    }
}
