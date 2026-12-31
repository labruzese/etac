#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Base {
    Bool,
    Int,
    Any,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Core {
    pub base: Base,
    pub depth: u32,
}

/// Opened layer of a [`Core`] (for matching).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Bool,
    Int,
    Any,
    Array(Core),
}

impl Core {
    pub const BOOL: Self = Self { base: Base::Bool, depth: 0 };
    pub const INT: Self = Self { base: Base::Int, depth: 0 };
    pub const ANY: Self = Self { base: Base::Any, depth: 0 };

    /// `t ↦ t[]`
    pub const fn array(self) -> Self {
        Self { base: self.base, depth: self.depth + 1 }
    }

    /// Exposes the outermost layer of the type.
    pub const fn kind(self) -> Kind {
        match (self.depth, self.base) {
            (0, Base::Bool) => Kind::Bool,
            (0, Base::Int) => Kind::Int,
            (0, Base::Any) => Kind::Any,
            (k, base) => Kind::Array(Self { base, depth: k - 1 }),
        }
    }

    pub fn unify(self, other: Self) -> Option<Self> {
        match (self.base, other.base) {
            (Base::Any, _) if self.depth <= other.depth => Some(other),
            (_, Base::Any) if other.depth <= self.depth => Some(self),
            _ => (self == other).then_some(self),
        }
    }
}

pub type Tuple = Box<[Core]>;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Signature {
    pub domain: Tuple,
    pub codomain: Tuple,
}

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
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Binding {
    /// A variable of type `t`
    Var(Core),
    /// A function or procedure
    Fn(Signature),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unify() {
        let (any, int) = (Core::ANY, Core::INT);
        for (a, b, expected) in [
            (int, int, Some(int)),
            (int, Core::BOOL, None),
            (int, int.array(), None),
            (any, int.array(), Some(int.array())),
            // `{}`
            (any.array(), int.array().array(), Some(int.array().array())),
            (any.array(), int, None),
            (any, any.array(), Some(any.array())),
        ] {
            assert_eq!(a.unify(b), expected, "{a:?} and {b:?}");
            assert_eq!(b.unify(a), expected, "{b:?} and {a:?}");
        }
    }
}
