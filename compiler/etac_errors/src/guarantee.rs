/// Proof that an error was recorded in the diagnostic context.
#[must_use = "consider returning this guarantee as proof that the error has been reported"]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct ErrorGuaranteed;

/// Proof that a warning was recorded in the diagnostic context.
#[must_use = "consider returning this guarantee as proof that the error has been reported"]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct WarningGuaranteed;

#[non_exhaustive]
pub struct Recorded;

/// What finishing a diagnostic gives back: an [`ErrorGuaranteed`] for an error, and `()` for anything less.
///
/// It is the type parameter of a [`DiagBuilder`](crate::dcx::DiagBuilder), fixed by how the diagnostic was started,
/// so the type of the builder says whether what it reports is an error.
pub trait EmissionGuarantee: Sized {
    /// Only the diagnostic context can name a [`Recorded`], so only it can call this.
    #[doc(hidden)]
    fn emitted(recorded: Recorded) -> Self;
}


impl EmissionGuarantee for ErrorGuaranteed {
    fn emitted(_: Recorded) -> Self {
        ErrorGuaranteed
    }
}

impl EmissionGuarantee for WarningGuaranteed {
    fn emitted(_: Recorded) -> Self {
        WarningGuaranteed
    }
}
