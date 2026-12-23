use std::{
    collections::{BTreeMap, HashMap},
    ops::RangeInclusive,
    ptr,
    sync::Arc,
};

use rhai::{AST, ASTNode, Expr, Position, Stmt};

use crate::{
    error::Where,
    tongue::{Taken, engine},
};

const OF_NO_NAME: &str = "anon$";
pub const NAMELESS: &str = "a function of no name";

pub type Address = usize;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub function: Arc<str>,
    pub line: usize,
    pub ends: Where,
}

struct Body {
    lines: RangeInclusive<usize>,
    begins: BTreeMap<usize, (usize, Address)>,
}

#[derive(Default)]
pub struct Runs {
    places: HashMap<Address, Place>,
    bodies: Vec<Body>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Halts {
    At(usize),
    Nowhere,
    NotRead,
}

pub fn address_of(node: ASTNode<'_>) -> Option<Address> {
    match node {
        ASTNode::Stmt(statement) => Some(ptr::from_ref(statement).addr()),
        ASTNode::Expr(expression) => Some(ptr::from_ref(expression).addr()),
        _ => None,
    }
}

fn begun_by(node: ASTNode<'_>) -> Option<(Address, Position)> {
    let ASTNode::Stmt(statement) = node else {
        return None;
    };

    let (begun, at) = match statement {
        Stmt::Noop(_) | Stmt::Block(_) => return None,
        Stmt::Expr(whole) if matches!(**whole, Expr::Stmt(_)) => return None,
        Stmt::Expr(whole) => (ASTNode::Expr(whole), whole.start_position()),
        Stmt::Assignment(assigned) => (node, assigned.1.lhs.start_position()),
        statement => (node, statement.position()),
    };

    Some((address_of(begun)?, at))
}

impl Runs {
    pub fn of(tree: &AST) -> Self {
        let mut runs = Self::default();

        for (.., function) in tree.shared_lib().iter_script_fn_info() {
            let mut alone = tree.clone_functions_only();
            let named: Arc<str> = if function.name.starts_with(OF_NO_NAME) {
                NAMELESS.into()
            } else {
                function.name.as_str().into()
            };
            let mut begins: BTreeMap<usize, (usize, Address)> = BTreeMap::new();

            alone.retain_functions(|_, _, name, takes| {
                name == function.name && takes == function.params.len()
            });
            alone.walk(&mut |path: &[ASTNode<'_>]| {
                let begun = path.last().copied().and_then(begun_by);

                if let Some((address, at)) = begun
                    && let (Some(line), Some(column)) = (at.line(), at.position())
                {
                    let first = begins.entry(line).or_insert((column, address));

                    *first = (*first).min((column, address));
                    runs.places.insert(
                        address,
                        Place {
                            function: Arc::clone(&named),
                            line,
                            ends: function.body.end_position().into(),
                        },
                    );
                }

                true
            });

            let ends = [
                function.body.start_position().line(),
                function.body.end_position().line(),
            ];
            let lines = || ends.into_iter().flatten().chain(begins.keys().copied());

            if let (Some(least), Some(most)) = (lines().min(), lines().max()) {
                runs.bodies.push(Body {
                    lines: least..=most,
                    begins,
                });
            }
        }

        runs
    }

    pub fn places(&self) -> impl Iterator<Item = (Address, &Place)> {
        self.places.iter().map(|(address, place)| (*address, place))
    }

    pub fn first_from(&self, line: usize) -> Option<(usize, Address)> {
        let around = || self.bodies.iter().filter(|body| body.lines.contains(&line));
        let reaches = |body: &&Body| body.lines.end() - body.lines.start();

        around()
            .filter(|body| body.begins.contains_key(&line))
            .max_by_key(reaches)
            .or_else(|| around().min_by_key(reaches))
            .and_then(|body| body.begins.range(line..).next())
            .map(|(line, (_, address))| (*line, *address))
    }
}

pub fn where_it_halts(text: &str, line: usize) -> Halts {
    let engine = engine(&Arc::default(), &Taken::default(), []);

    match engine.compile(text) {
        Ok(tree) => Runs::of(&tree)
            .first_from(line)
            .map_or(Halts::Nowhere, |(line, _)| Halts::At(line)),
        Err(_) => Halts::NotRead,
    }
}
