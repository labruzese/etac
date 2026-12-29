/// ```text
/// b ::= Bool | Int
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Base {
    /// `⟦Bool⟧ = { true, false }`
    Bool,

    /// `⟦Int⟧ = { x ∈ ℤ : -2⁶³ ≤ x ≤ 2⁶³ - 1 }`
    Int,
}

/// ```text
/// t ::= b[]ᵏ, k ≥ 0
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Core {
    /// The type under all the array layers
    pub base: Base,
    /// The number of array layers, `k`
    pub depth: u32,
}

/// Opened layer of a [`Core`] (for matching).
///
/// ```text
/// t ::= Bool | Int | Array(t)
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Bool,
    Int,
    /// An array, with its element type
    Array(Core),
}

impl Core {
    pub const BOOL: Self = Self { base: Base::Bool, depth: 0 };
    pub const INT: Self = Self { base: Base::Int, depth: 0 };

    /// `t ↦ t[]`
    pub const fn array(self) -> Self {
        Self { base: self.base, depth: self.depth + 1 }
    }

    /// Exposes the outermost layer of the type.
    pub const fn kind(self) -> Kind {
        match (self.depth, self.base) {
            (0, Base::Bool) => Kind::Bool,
            (0, Base::Int) => Kind::Int,
            (k, base) => Kind::Array(Self { base, depth: k - 1 }),
        }
    }
}

/// ```text
/// T ::= t_1 × ... × t_N, N ≥ 0
/// ```
pub type Tuple = Box<[Core]>;

/// ```text
/// F ::= T → T'
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Signature {
    /// The parameter types, `T`
    pub domain: Tuple,
    /// The result types, `T'`
    pub codomain: Tuple,
}

/// ```text
/// R ::= Void | Unit
/// ```
///
/// Variant order matters: `Void < Unit`, so [`Outcome::lub`] is `max`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Outcome {
    /// `⟦Void⟧ = ∅`
    Void,

    /// `⟦Unit⟧ = { () }`
    Unit,
}

impl Outcome {
    /// `⟦lub(R1, R2)⟧ = ⟦R1⟧ ∪ ⟦R2⟧`
    pub fn lub(self, other: Self) -> Self {
        self.max(other)
    }
}

/// An entry in the typing context `Γ`.
///
/// ```text
/// σ ::= var t | ret T | fn T → T'
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Binding {
    /// A variable of type `t`
    Var(Core),
    /// The enclosing function's result types, bound to `ρ`
    Ret(Tuple),
    /// A function or procedure
    Fn(Signature),
}
