use lasso::{Spur, RodeoResolver, ThreadedRodeo};

pub type Symbol = Spur;
pub type Interner = ThreadedRodeo<Symbol>;
pub type Resolver = RodeoResolver<Symbol>;
