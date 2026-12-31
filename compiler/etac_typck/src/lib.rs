#![allow(unused)]
mod state;
pub mod types;

use std::collections::HashMap;

use etac_ast::NodeId;
use etac_errors::DiagCtx;
use etac_intern::{Resolver, Symbol};
use etac_source::Span;
pub use state::Typck;

use crate::types::{Binding, Tuple};

pub struct Decl {
    pub binding: Binding,
    pub span: Span,
}

pub struct Scope {
    locals: HashMap<Symbol, Decl>,
    ret: Option<Tuple>,
}

pub struct Env {
    // inner to outer
    scopes: Vec<Scope>,
}

pub struct Checked {
    globals: HashMap<Symbol, Decl>,
    envs: HashMap<NodeId, Env>,
}

// todo: implement some helpers on checked, like enter scope

pub struct Checker<'a, R: Resolver> {
    names: &'a R,
    dcx: &'a DiagCtx,
}

impl<'a, R: Resolver> Checker<'a, R> {
    pub fn new(names: &'a R, dcx: &'a DiagCtx) -> Self {
        Self { names, dcx }
    }

    pub fn check(&mut self) -> Checked {
        // make module for global pass

        // make module for rd

        todo!()
    }
}
