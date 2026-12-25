use std::{
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};

use super::{
    MOST_TEXTS, NotUntold, Written,
    read::tree_of,
    report::Lines,
    tree::{Does, Expr, Function, Of, Span, Stmt, Struct, Tree},
    words::Words,
};

pub struct Page {
    pub name: String,
    pub says: String,
    pub words: Words,
    pub tree: Tree,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct At {
    pub page: usize,
    pub nth: usize,
}

#[derive(Default)]
pub struct Shelf {
    pub pages: Vec<Page>,
    pub functions: BTreeMap<Rc<str>, Vec<At>>,
    pub structs: BTreeMap<Rc<str>, At>,
    pub constants: BTreeMap<Rc<str>, At>,
}

impl Page {
    pub fn line_of(&self, word: usize) -> u32 {
        self.words
            .each
            .get(word)
            .or_else(|| self.words.each.last())
            .map_or(1, |word| word.line)
    }

    pub fn lines_of(&self, span: Span) -> Lines {
        Lines {
            first: self.line_of(span.from),
            last: self.line_of(span.to.saturating_sub(1).max(span.from)),
        }
    }

    pub fn said(&self, word: usize) -> &str {
        self.words.each.get(word).map_or("", |word| &word.says)
    }
}

impl Shelf {
    pub fn read(texts: &[Written<'_>]) -> Result<Self, NotUntold> {
        if texts.len() > MOST_TEXTS {
            return Err(NotUntold::IsTooLong);
        }

        let mut shelf = Self::default();

        for (at, text) in texts.iter().enumerate() {
            let words = Words::of(text.says)?;
            let tree = tree_of(&words)?;

            for (nth, function) in tree.functions.iter().enumerate() {
                shelf
                    .functions
                    .entry(Rc::clone(&function.name))
                    .or_default()
                    .push(At { page: at, nth });
            }

            for (nth, found) in tree.structs.iter().enumerate() {
                shelf
                    .structs
                    .insert(Rc::clone(&found.name), At { page: at, nth });
            }

            for (nth, constant) in tree.constants.iter().enumerate() {
                shelf
                    .constants
                    .insert(Rc::clone(&constant.name), At { page: at, nth });
            }

            shelf.pages.push(Page {
                name: text.name.to_owned(),
                says: text.says.to_owned(),
                words,
                tree,
            });
        }

        Ok(shelf)
    }

    pub fn function(&self, at: At) -> &Function {
        &self.pages[at.page].tree.functions[at.nth]
    }

    pub fn structure(&self, name: &str) -> Option<&Struct> {
        self.structs
            .get(name)
            .map(|at| &self.pages[at.page].tree.structs[at.nth])
    }

    pub fn has_effect(&self, expr: &Expr) -> bool {
        let mut found = false;

        each_expression(expr, &mut |expr| match &expr.is {
            Of::Assigns(..) => found = true,
            Of::Unary(way, _) if &**way == "++" || &**way == "--" => found = true,

            Of::Call(called, _) => {
                if let Of::Name(name) = &called.is {
                    found |= self.functions.get(name).into_iter().flatten().any(|at| {
                        self.function(*at)
                            .takes
                            .iter()
                            .any(|parameter| parameter.is_written)
                    });
                }
            }

            _ => {}
        });

        found
    }

    pub fn one_function(&self, name: &str) -> Option<At> {
        match self.functions.get(name)?.as_slice() {
            [at] => Some(*at),
            _ => None,
        }
    }
}

pub fn each_statement<'a>(body: &'a [Stmt], seen: &mut impl FnMut(&'a Stmt)) {
    for stmt in body {
        seen(stmt);

        match &stmt.is {
            Does::If {
                then, otherwise, ..
            } => {
                each_statement(then, seen);
                each_statement(otherwise, seen);
            }

            Does::Block(within) => each_statement(within, seen),

            Does::Loops {
                begins,
                steps,
                body,
                ..
            } => {
                each_statement(begins, seen);
                each_statement(steps, seen);
                each_statement(body, seen);
            }

            _ => {}
        }
    }
}

pub fn declared_in(body: &[Stmt], into: &mut BTreeSet<Rc<str>>) {
    each_statement(body, &mut |stmt| {
        if let Does::Declares { each, .. } = &stmt.is {
            into.extend(each.iter().map(|one| Rc::clone(&one.name)));
        }
    });
}

pub fn rooted(expr: &Expr) -> Option<&Rc<str>> {
    match &expr.is {
        Of::Name(name) => Some(name),
        Of::Member(of, _) | Of::Index(of, _) => rooted(of),
        _ => None,
    }
}

pub fn each_expression<'a>(expr: &'a Expr, seen: &mut impl FnMut(&'a Expr)) {
    seen(expr);

    match &expr.is {
        Of::Number { .. } | Of::Flag(_) | Of::Name(_) => {}
        Of::Member(of, _) | Of::Unary(_, of) | Of::Cast(_, of) => each_expression(of, seen),

        Of::Index(one, other) | Of::Binary(_, one, other) | Of::Assigns(_, one, other) => {
            each_expression(one, seen);
            each_expression(other, seen);
        }

        Of::Call(called, each) => {
            each_expression(called, seen);

            for argument in each {
                each_expression(argument, seen);
            }
        }

        Of::Many { each, .. } => {
            for argument in each {
                each_expression(argument, seen);
            }
        }

        Of::Choice(when, then, otherwise) => {
            each_expression(when, seen);
            each_expression(then, seen);
            each_expression(otherwise, seen);
        }
    }
}

pub fn expressions_of(stmt: &Stmt) -> Vec<&Expr> {
    match &stmt.is {
        Does::Declares { each, .. } => each.iter().filter_map(|one| one.begins.as_ref()).collect(),
        Does::Assigns { into, value, .. } => vec![into, value],
        Does::Evaluates(expr) | Does::Returns(Some(expr)) => vec![expr],
        Does::If { when, .. } => vec![when],
        Does::Loops { while_, .. } => while_.iter().collect(),
        Does::Returns(None) | Does::Block(_) | Does::Jumps(_) | Does::Unknown => Vec::new(),
    }
}
