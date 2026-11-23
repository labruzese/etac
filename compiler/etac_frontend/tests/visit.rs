//! Visitors over trees the frontend parsed, including following a `use` into the interface it names.

use std::collections::HashMap;
use std::ops::ControlFlow;
use std::sync::Arc;

use etac_ast::ast::{Ident, IntLit, Interface, MethodDecl, Program, Use};
use etac_ast::mut_visit::MutVisitor;
use etac_ast::visit::{self, Visitor};
use etac_errors::{dcx::DiagCtx, emitter::IoEmitter};
use etac_frontend::Frontend;
use etac_intern::{EtacInterner, Symbol};
use etac_source::{InterfaceId, SourceId, SourceMap};

fn interner() -> EtacInterner {
    EtacInterner::with_hasher(std::hash::BuildHasherDefault::default())
}

const PROGRAM: &str = "use shapes\nmain() { x: int = area(2, 3); show(x) }";
const SHAPES: &str = "area(w: int, h: int): int\nshow(n: int)";

/// A program and the interfaces its `use`s resolved to, by name.
struct Parsed {
    program: Program,
    interfaces: HashMap<Symbol, Arc<Interface>>,
}

fn parse(interner: &EtacInterner) -> Parsed {
    let dcx = DiagCtx::new(IoEmitter::sink());
    let sm = SourceMap::default();
    let (program, _) = sm.alloc_source("main.eta".to_owned(), PROGRAM.to_owned());
    let (shapes, _) = sm.alloc_source("shapes.eti".to_owned(), SHAPES.to_owned());

    let frontend = Frontend::new(&sm, interner, &dcx, ());
    let program = frontend.program(SourceId::new(program));
    let shapes = frontend.interface(InterfaceId::new(shapes));
    assert!(program.is_clean() && shapes.is_clean());
    drop(frontend);
    dcx.cancel();

    let interfaces = HashMap::from([(interner.get_or_intern("shapes"), shapes.tree)]);
    Parsed {
        program: program.tree,
        interfaces,
    }
}

/// The names of every method declaration it visits, in order.
struct MethodNames<'ast> {
    interfaces: Option<&'ast HashMap<Symbol, Arc<Interface>>>,
    names: Vec<Symbol>,
}

impl<'ast> Visitor<'ast> for MethodNames<'ast> {
    fn visit_nested_interface(&mut self, node: &'ast Use) {
        if let Some(interface) = self.interfaces.and_then(|i| i.get(&node.interface.sym)) {
            self.visit_interface(interface);
        }
    }

    fn visit_method_decl(&mut self, node: &'ast MethodDecl) {
        self.names.push(node.id.sym);
        visit::walk_method_decl(self, node);
    }
}

fn method_names(interner: &EtacInterner, parsed: &Parsed, follow_uses: bool) -> Vec<String> {
    let mut v = MethodNames {
        interfaces: follow_uses.then_some(&parsed.interfaces),
        names: Vec::new(),
    };
    v.visit_program(&parsed.program);
    v.names.iter().map(|s| interner.resolve(s).to_owned()).collect()
}

#[test]
fn a_traversal_stays_in_its_file_by_default() {
    let interner = interner();
    let parsed = parse(&interner);
    assert_eq!(method_names(&interner, &parsed, false), ["main"]);
}

#[test]
fn a_use_is_followed_into_the_interface_it_resolved_to() {
    let interner = interner();
    let parsed = parse(&interner);
    // the interface is visited where its `use` is, before the program's own definitions
    assert_eq!(method_names(&interner, &parsed, true), ["area", "show", "main"]);
}

#[test]
fn a_break_stops_the_traversal() {
    struct FirstIdentNamed(Symbol);
    impl<'ast> Visitor<'ast> for FirstIdentNamed {
        type Result = ControlFlow<&'ast Ident>;
        fn visit_ident(&mut self, node: &'ast Ident) -> Self::Result {
            match node.sym == self.0 {
                true => ControlFlow::Break(node),
                false => ControlFlow::Continue(()),
            }
        }
    }

    let interner = interner();
    let parsed = parse(&interner);
    let show = interner.get_or_intern("show");
    let ControlFlow::Break(found) = FirstIdentNamed(show).visit_program(&parsed.program) else {
        panic!("`show` is called in `main`");
    };
    assert_eq!(found.sym, show);
}

#[test]
fn a_mut_visitor_edits_in_place() {
    struct Double;
    impl MutVisitor for Double {
        fn visit_int_lit(&mut self, node: &mut IntLit) {
            node.value *= 2;
        }
    }

    #[derive(Default)]
    struct Ints(Vec<u64>);
    impl<'ast> Visitor<'ast> for Ints {
        fn visit_int_lit(&mut self, node: &'ast IntLit) {
            self.0.push(node.value);
        }
    }

    let interner = interner();
    let Parsed { mut program, .. } = parse(&interner);
    Double.visit_program(&mut program);
    let mut ints = Ints::default();
    ints.visit_program(&program);
    assert_eq!(ints.0, [4, 6]);
}
