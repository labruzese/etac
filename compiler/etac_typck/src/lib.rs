mod state;
pub mod types;

use std::collections::HashMap;

use etac_ast::NodeId;
use etac_errors::DiagCtx;
use etac_intern::{ResolverImpl, Symbol};
use etac_source::Span;
pub use state::Typck;

use crate::types::{Binding, Core};

pub struct Entry {
    pub binding: Binding,
    pub span: Span,
}

pub type Globals = HashMap<Symbol, Entry>;
pub type ExprTys = HashMap<NodeId, Core>;

#[allow(unused)]
pub struct Checker<'a> {
    names: &'a ResolverImpl,
    dcx: &'a DiagCtx,

    globals: &'a Globals,
    ret: &'a [Core],
    locals: HashMap<Symbol, (Core, Span)>,
    declared: Vec<Symbol>,

    types: &'a mut ExprTys,
}
