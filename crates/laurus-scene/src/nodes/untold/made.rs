mod calls;
mod code;
mod flow;
mod properties;
mod values;

use std::{
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};

#[cfg(test)]
use super::Accounted;
use super::{
    ReadAsNodes, Written,
    report::{Kept, Lines, NotUntold, Report, Why},
    shelf::{Page, Shelf},
    terms::{Sign, Term, Ty},
    tree::{Expr, Span},
};
use crate::{
    id::Id,
    material::Values,
    nodes::{As, MOST_NODES, Node, Nodes, Sort, Wire},
};

pub const MOST_WORK: usize = 1 << 17;

#[derive(Debug)]
pub enum Stop {
    Soft(Why),
    Hard(NotUntold),
}

impl From<NotUntold> for Stop {
    fn from(why: NotUntold) -> Self {
        Self::Hard(why)
    }
}

pub type Made<T> = Result<T, Stop>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Manner {
    Grouped,
    Textual,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Local {
    pub ty: Ty,
    pub term: Term,
    pub defined: Option<(usize, Expr)>,
}

#[derive(Clone)]
pub struct Group {
    pub name: Rc<str>,
    pub given: Vec<Term>,
    pub gives: Term,
}

#[derive(Clone)]
pub struct Read {
    pub property: Rc<str>,
    pub spot: Term,
    pub strength: Option<Term>,
    pub id: Id,
}

#[derive(Default)]
pub struct Frame {
    pub nodes: Nodes,
    pub created: Vec<Id>,
    pub scopes: Vec<BTreeMap<Rc<str>, Local>>,
    pub properties: BTreeMap<Rc<str>, Term>,
    pub signs: BTreeMap<Id, Sign>,
    pub groups: Vec<Group>,
    pub reads: Vec<Read>,
    pub page: usize,
    pub depth: usize,
}

pub struct Mark {
    created: usize,
    kept: usize,
    count: usize,
    groups: usize,
    reads: usize,
    told: usize,
    ran: usize,
    never_run: usize,
}

pub struct Teller<'a> {
    pub shelf: &'a Shelf,
    pub values: &'a Values,
    pub manner: Manner,
    pub report: Report,
    pub count: usize,
    work: usize,
    pub calls: Vec<Rc<str>>,
    pub told: Vec<(usize, usize)>,
    pub ran: Vec<(usize, usize)>,
    pub used: BTreeSet<Rc<str>>,
}

impl Frame {
    pub fn local(&self, name: &str) -> Option<&Local> {
        self.scopes.iter().rev().find_map(|scope| scope.get(name))
    }

    pub fn local_mut(&mut self, name: &str) -> Option<&mut Local> {
        self.scopes
            .iter_mut()
            .rev()
            .find_map(|scope| scope.get_mut(name))
    }

    pub fn declares(&mut self, name: &Rc<str>, local: Local) {
        if self.scopes.is_empty() {
            self.scopes.push(BTreeMap::new());
        }

        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(Rc::clone(name), local);
        }
    }
}

impl<'a> Teller<'a> {
    fn new(shelf: &'a Shelf, values: &'a Values, manner: Manner) -> Self {
        Self {
            shelf,
            values,
            manner,
            report: Report::default(),
            count: 0,
            work: 0,
            calls: Vec::new(),
            told: Vec::new(),
            ran: Vec::new(),
            used: BTreeSet::new(),
        }
    }

    pub fn page(&self, frame: &Frame) -> &'a Page {
        &self.shelf.pages[frame.page]
    }

    pub fn works(&mut self) -> Made<()> {
        self.work += 1;

        if self.work > MOST_WORK {
            return Err(NotUntold::IsTooMuch.into());
        }

        Ok(())
    }

    pub fn mark(&self, frame: &Frame) -> Mark {
        Mark {
            created: frame.created.len(),
            kept: self.report.kept.len(),
            count: self.count,
            groups: frame.groups.len(),
            reads: frame.reads.len(),
            told: self.told.len(),
            ran: self.ran.len(),
            never_run: self.report.never_run.len(),
        }
    }

    pub fn goes_back(&mut self, frame: &mut Frame, mark: &Mark) {
        for id in frame.created.drain(mark.created..) {
            frame.nodes.each.remove(&id);
        }

        frame.groups.truncate(mark.groups);
        frame.reads.truncate(mark.reads);
        self.told.truncate(mark.told);
        self.ran.truncate(mark.ran);
        self.report.never_run.truncate(mark.never_run);
        self.report.kept.truncate(mark.kept);
        self.count = mark.count;
    }

    pub fn has_kept_since(&self, mark: &Mark) -> bool {
        self.report.kept.len() > mark.kept
    }

    pub fn tells(&mut self, frame: &Frame, mark: &Mark, span: Span) {
        let page = self.page(frame);
        let lines = page.lines_of(span);

        let is_kept_here = self.report.kept[mark.kept..].iter().any(|kept| {
            kept.file == page.name
                && kept.lines.first <= lines.last
                && lines.first <= kept.lines.last
        });

        if !is_kept_here {
            self.told.push((frame.page, span.from));
        }
    }

    pub fn keeps(&mut self, frame: &Frame, span: Span, why: Why) {
        let page = self.page(frame);

        self.keeps_lines(&page.name, page.lines_of(span), why);
    }

    pub fn keeps_lines(&mut self, file: &str, lines: Lines, why: Why) {
        self.report.kept.push(Kept {
            file: file.to_owned(),
            lines,
            why,
        });
    }

    pub fn node(&mut self, frame: &mut Frame, like: &str, node: Node) -> Made<Id> {
        let known =
            Id::new(like).filter(|id| frame.nodes.get(id) == Some(&node) && node.is != Sort::Code);

        if let Some(id) = known {
            return Ok(id);
        }

        self.count += 1 + node.within.count() * usize::from(node.is != Sort::Group);

        if self.count > MOST_NODES {
            return Err(NotUntold::IsTooMuch.into());
        }

        let id = frame
            .nodes
            .adds(node, like)
            .map_err(|_| NotUntold::IsTooMuch)?;

        frame.created.push(id.clone());

        Ok(id)
    }

    pub fn wired(&self, frame: &Frame, id: &Id, output: &str, ty: Ty) -> Term {
        Term::Wire(frame.nodes.wire_from(id, output), ty)
    }

    pub fn first_of(&self, id: Id, ty: Ty) -> Term {
        Term::Wire(Wire::first_of(id), ty)
    }
}

fn is_whole_and_right(nodes: &Nodes) -> bool {
    nodes.faults().is_empty()
        && Nodes::read(nodes.table()).is_ok_and(|read| read == *nodes)
        && [As::Read, As::Worn]
            .into_iter()
            .all(|told_as| nodes.told(told_as).is_ok())
}

pub(super) fn untold(texts: &[Written<'_>], values: &Values) -> Result<ReadAsNodes, NotUntold> {
    let shelf = Shelf::read(texts)?;

    let has_macros = shelf
        .pages
        .iter()
        .any(|page| !page.tree.directives.is_empty());
    let mut why = if has_macros {
        Why::HasMacros
    } else {
        Why::MakesTooManyNodes
    };

    let manners: &[Manner] = if has_macros {
        &[]
    } else {
        &[Manner::Grouped, Manner::Textual]
    };

    for manner in manners {
        let mut teller = Teller::new(&shelf, values, *manner);

        match teller.whole_of_it() {
            Ok((nodes, values)) if is_whole_and_right(&nodes) => {
                return Ok(teller.finished(nodes, values));
            }

            Ok(_) | Err(Stop::Soft(Why::MakesTooManyNodes) | Stop::Hard(NotUntold::IsTooMuch)) => {}
            Err(Stop::Soft(soft)) => why = soft,
            Err(Stop::Hard(hard)) => return Err(hard),
        }
    }

    let mut teller = Teller::new(&shelf, values, Manner::Textual);

    match teller.as_one_piece(why) {
        Ok((nodes, values)) if is_whole_and_right(&nodes) => Ok(teller.finished(nodes, values)),
        Ok(_) | Err(Stop::Soft(_)) => Err(NotUntold::IsTooMuch),
        Err(Stop::Hard(hard)) => Err(hard),
    }
}

impl Teller<'_> {
    fn finished(mut self, nodes: Nodes, values: Values) -> ReadAsNodes {
        for page in &self.shelf.pages {
            for comment in &page.words.comments {
                self.report.comments.push(Kept {
                    file: page.name.clone(),
                    lines: Lines {
                        first: comment.line,
                        last: comment.line,
                    },
                    why: Why::IsNotUnderstood,
                });
            }
        }

        if let Some(page) = self.shelf.pages.first() {
            for function in &page.tree.functions {
                if &*function.name != "surfaceAt" && !self.used.contains(&function.name) {
                    self.report
                        .never_called
                        .push((function.name.to_string(), page.lines_of(function.span)));
                }
            }
        }

        self.report.kept.sort_by(|one, other| {
            (&one.file, one.lines.first, one.lines.last).cmp(&(
                &other.file,
                other.lines.first,
                other.lines.last,
            ))
        });
        self.report.kept.dedup();

        self.report
            .never_run
            .sort_by_key(|(file, lines)| (file.clone(), lines.first, lines.last));
        self.report.never_run.dedup();

        let told: BTreeSet<(usize, usize)> = self.told.into_iter().collect();

        self.report.told_as_nodes = if self.report.is_one_piece {
            0
        } else {
            told.len()
        };

        ReadAsNodes {
            nodes,
            values,
            report: self.report,
            #[cfg(test)]
            accounted: Accounted {
                told,
                ran: self.ran.into_iter().collect(),
            },
        }
    }
}
