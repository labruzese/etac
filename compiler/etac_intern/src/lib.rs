#![feature(trait_alias)]
use lasso::{RodeoResolver, Spur, ThreadedRodeo};

pub type Symbol = Spur;
pub type Interner = ThreadedRodeo<Symbol>;
pub trait Resolver = lasso::Reader<Symbol>;
pub type ResolverImpl = RodeoResolver<Symbol>;
