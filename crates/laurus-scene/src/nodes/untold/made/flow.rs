use std::{
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};

use super::{
    Frame, Local, Made, Stop, Teller,
    properties::node_name_of,
    values::{soft, surface_field, widest},
};
use crate::{
    id::Id,
    nodes::{
        Node, Nodes, Sort, USUAL,
        untold::{
            read::MODIFIERS,
            report::{NotUntold, Why},
            shelf::{
                At, Page, declared_in, each_expression, each_statement, expressions_of, rooted,
            },
            terms::{Term, Ty, Worn},
            text::{Fragment, Piece},
            tree::{Declared, Does, Expr, Function, Of, Span, Stmt},
            words::Kind,
        },
    },
};

type Writes = (Vec<(Rc<str>, Ty)>, BTreeSet<Rc<str>>);

fn is_returning(stmt: &Stmt) -> bool {
    let mut found = false;

    each_statement(std::slice::from_ref(stmt), &mut |stmt| {
        found |= matches!(stmt.is, Does::Returns(_));
    });

    found
}

fn assigned_in(body: &[Stmt]) -> BTreeSet<Rc<str>> {
    let mut found = BTreeSet::new();

    each_statement(body, &mut |stmt| {
        if let Does::Assigns { into, .. } = &stmt.is {
            found.extend(rooted(into).cloned());
        }

        for expr in expressions_of(stmt) {
            each_expression(expr, &mut |expr| match &expr.is {
                Of::Assigns(_, into, _) => found.extend(rooted(into).cloned()),

                Of::Unary(way, of) if &**way == "++" || &**way == "--" => {
                    found.extend(rooted(of).cloned());
                }

                _ => {}
            });
        }
    });

    found
}

fn declares_an_array(page: &Page, stmts: &[Stmt]) -> bool {
    stmts
        .iter()
        .filter(|stmt| stmt.is == Does::Unknown)
        .any(|stmt| {
            let mut from = stmt.span.from;

            while MODIFIERS.contains(&page.said(from)) {
                from += 1;
            }

            let [first, second, third] = [0, 1, 2].map(|ahead| page.said(from + ahead));

            let is_named_first = second != "[" && third == "[";
            let is_sized_first = second == "[" && Ty::named(first).width().is_some();

            is_named_first || is_sized_first
        })
}

fn shadows(frame: &Frame, stmts: &[Stmt]) -> bool {
    let mut outer = BTreeSet::new();
    let mut found = false;

    for stmt in stmts {
        if let Does::Declares { each, .. } = &stmt.is {
            outer.extend(each.iter().map(|one| Rc::clone(&one.name)));
        }
    }

    for stmt in stmts {
        each_statement(std::slice::from_ref(stmt), &mut |within| {
            if !std::ptr::eq(within, stmt)
                && let Does::Declares { each, .. } = &within.is
            {
                found |= each
                    .iter()
                    .any(|one| outer.contains(&one.name) || frame.local(&one.name).is_some());
            }
        });
    }

    found
}

fn is_literal(expr: &Expr) -> bool {
    match &expr.is {
        Of::Number { .. } | Of::Flag(_) => true,
        Of::Unary(way, of) => &**way == "-" && is_literal(of),

        Of::Call(called, arguments) => {
            matches!(&called.is, Of::Name(name) if Ty::named(name).width().is_some())
                && arguments.iter().all(is_literal)
        }

        _ => false,
    }
}

impl Teller<'_> {
    pub fn body_of(&mut self, frame: &mut Frame, function: &Function) -> Made<Term> {
        let Some((last, before)) = function.body.split_last() else {
            return soft(Why::IsNotUnderstood);
        };
        let Does::Returns(Some(returned)) = &last.is else {
            return soft(Why::ReturnsEarly);
        };
        let assigned = assigned_in(&function.body);

        for stmt in before {
            self.executes(frame, stmt, &assigned)?;
        }

        self.changes_nothing(returned)?;

        let gives = Ty::named(&function.gives);
        let mark = self.mark(frame);
        let term = self.term(frame, returned)?;

        let term = self.settled(frame, term, &gives)?;

        self.tells(frame, &mark, last.span);

        self.ran.push((frame.page, function.span.from));

        Ok(term)
    }

    fn settled(&mut self, frame: &mut Frame, term: Term, ty: &Ty) -> Made<Term> {
        match (ty, &term) {
            (Ty::Struct(_), Term::Built(..))
            | (Ty::Surface, Term::Surface(_) | Term::Wire(..))
            | (Ty::Float(4), Term::Read(_) | Term::Tint(_))
            | (Ty::Float(3), Term::Cells(_))
            | (Ty::Float(2), Term::Faced(_)) => Ok(term),

            (Ty::Float(_) | Ty::Bool(_) | Ty::Int(_) | Ty::Uint(_), _) => {
                self.coerced(frame, term, ty)
            }

            _ if term.ty() == *ty => Ok(term),
            _ => soft(Why::IsOfAKindNoWireCarries(ty.spelt())),
        }
    }

    fn unset(&self, ty: &Ty) -> Term {
        match ty {
            Ty::Struct(name) => match self.shelf.structure(name) {
                Some(found) => Term::Built(
                    Rc::clone(name),
                    found
                        .fields
                        .iter()
                        .map(|field| (Rc::clone(&field.name), self.unset(&Ty::named(&field.of))))
                        .collect(),
                ),
                None => Term::Unset(ty.clone()),
            },
            ty => Term::Unset(ty.clone()),
        }
    }

    fn calls_the_node(&mut self, frame: &mut Frame, term: &mut Term, name: &str, created: usize) {
        let Term::Wire(wire, _) = term else {
            return;
        };

        if frame.created.get(created..).and_then(<[Id]>::last) != Some(&wire.from) {
            return;
        }

        let anew = node_name_of(name);

        if anew == "value" && name != "value" {
            return;
        }

        let before = wire.from.clone();
        let Ok(anew) = frame.nodes.calls(&before, &anew) else {
            return;
        };

        wire.from = anew.clone();

        for id in &mut frame.created {
            if *id == before {
                *id = anew.clone();
            }
        }

        for read in &mut frame.reads {
            if read.id == before {
                read.id = anew.clone();
            }
        }

        for group in &mut frame.groups {
            renamed(&mut group.gives, &before, &anew);
        }
    }

    fn named_value(&mut self, frame: &mut Frame, name: &str, term: &Term) -> Made<Option<Term>> {
        let Term::Is(numbers, ty) = term else {
            return Ok(None);
        };

        let node = match (ty, numbers.as_slice()) {
            (Ty::Float(1), [number]) => Node::new(Sort::Number)
                .saying(USUAL, crate::value::as_it_is_said(*number))
                .saying(crate::nodes::OFFERED, false),

            (Ty::Float(3), [red, green, blue])
                if [red, green, blue]
                    .iter()
                    .all(|part| (0.0..=1.0).contains(*part)) =>
            {
                Node::new(Sort::Colour)
                    .saying(
                        USUAL,
                        [*red, *green, *blue].map(crate::value::as_it_is_said),
                    )
                    .saying(crate::nodes::OFFERED, false)
            }

            (Ty::Bool(1), [flag]) => Node::new(Sort::Switch)
                .saying(USUAL, *flag > 0.5)
                .saying(crate::nodes::OFFERED, false),

            _ => return Ok(None),
        };
        let id = self.node(frame, &node_name_of(name), node)?;

        Ok(Some(self.first_of(id, ty.clone())))
    }

    fn declaration(
        &mut self,
        frame: &mut Frame,
        of: &str,
        one: &Declared,
        assigned: &BTreeSet<Rc<str>>,
    ) -> Made<()> {
        let ty = Ty::named(of);
        let is_holdable = ty.carries().is_some() || matches!(ty, Ty::Struct(_) | Ty::Float(4));

        if !is_holdable {
            return soft(Why::IsOfAKindNoWireCarries(ty.spelt()));
        }

        let is_assigned_once = !assigned.contains(&one.name);
        let term = match &one.begins {
            None => self.unset(&ty),

            Some(begins) => {
                let created = frame.created.len();
                let term = self.term(frame, begins)?;
                let mut term = self.settled(frame, term, &ty)?;

                if is_assigned_once
                    && is_literal(begins)
                    && let Some(named) = self.named_value(frame, &one.name, &term)?
                {
                    term = named;
                } else {
                    self.calls_the_node(frame, &mut term, &one.name, created);
                }

                term
            }
        };

        let defined = one
            .begins
            .as_ref()
            .filter(|_| is_assigned_once)
            .map(|begins| (frame.page, begins.clone()));

        frame.declares(&one.name, Local { ty, term, defined });

        Ok(())
    }

    fn sets(&mut self, frame: &mut Frame, into: &Expr, value: Term) -> Made<()> {
        match &into.is {
            Of::Name(name) => {
                let Some(ty) = frame.local(name).map(|local| local.ty.clone()) else {
                    return soft(Why::Works("writing what is not its own"));
                };
                let value = self.settled(frame, value, &ty)?;

                if let Some(local) = frame.local_mut(name) {
                    local.term = value;
                    local.defined = None;
                }

                Ok(())
            }

            Of::Member(of, part) => {
                let base = self.held(frame, of)?;

                let becomes = match base {
                    Term::Surface(mut worn) => {
                        self.sets_a_field(frame, &mut worn, part, value)?;
                        Term::Surface(worn)
                    }

                    Term::Wire(wire, Ty::Surface) => {
                        let mut worn = Box::new(Worn {
                            base: Some(wire),
                            set: BTreeMap::new(),
                        });

                        self.sets_a_field(frame, &mut worn, part, value)?;
                        Term::Surface(worn)
                    }

                    Term::Built(name, mut fields) => {
                        let ty = self
                            .shelf
                            .structure(&name)
                            .and_then(|found| found.fields.iter().find(|field| field.name == *part))
                            .map(|field| Ty::named(&field.of));
                        let Some(ty) = ty else {
                            return soft(Why::IsNotUnderstood);
                        };
                        let value = self.settled(frame, value, &ty)?;

                        fields.insert(Rc::clone(part), value);
                        Term::Built(name, fields)
                    }

                    base => self.parts_set(frame, &base, part, value)?,
                };

                self.sets(frame, of, becomes)
            }

            _ => soft(Why::Works("writing into an array")),
        }
    }

    fn held(&mut self, frame: &mut Frame, expr: &Expr) -> Made<Term> {
        match &expr.is {
            Of::Name(name) => frame
                .local(name)
                .map(|local| local.term.clone())
                .ok_or(Stop::Soft(Why::Works("writing what is not its own"))),

            Of::Member(of, part) => match self.held(frame, of)? {
                Term::Built(_, fields) => fields
                    .get(part)
                    .cloned()
                    .ok_or(Stop::Soft(Why::IsNotUnderstood)),
                _ => self.say(frame, expr),
            },

            _ => soft(Why::Works("writing into an array")),
        }
    }

    fn sets_a_field(
        &mut self,
        frame: &mut Frame,
        worn: &mut Worn,
        part: &str,
        value: Term,
    ) -> Made<()> {
        let Some((field, ty)) = surface_field(part) else {
            return soft(Why::Calls(format!("a surface's {part}")));
        };
        let value = self.settled(frame, value, &ty)?;

        worn.set.insert(field, value);

        if field == "glow" {
            worn.set.remove("nits");
        }

        Ok(())
    }

    fn parts_set(&mut self, frame: &mut Frame, base: &Term, part: &str, value: Term) -> Made<Term> {
        let Ty::Float(width @ (2 | 3)) = base.ty() else {
            return soft(Why::Swizzles);
        };
        let lane = match part {
            "x" | "r" => 0,
            "y" | "g" => 1,
            "z" | "b" => 2,
            _ => return soft(Why::Swizzles),
        };

        if lane >= usize::from(width) {
            return soft(Why::Swizzles);
        }

        let value = self.coerced(frame, value, &Ty::Float(1))?;
        let mut lanes = Vec::new();

        for at in 0..usize::from(width) {
            lanes.push(if at == lane {
                value.clone()
            } else {
                self.component(frame, base, at)?
            });
        }

        if let Some(numbers) = lanes
            .iter()
            .map(|term| term.constant().and_then(<[f32]>::first).copied())
            .collect::<Option<Vec<_>>>()
        {
            return Ok(Term::Is(numbers, base.ty()));
        }

        if width == 3 {
            let id = self.made_of_sockets(
                frame,
                "together",
                Node::new(Sort::Together),
                &[("x", &lanes[0]), ("y", &lanes[1]), ("z", &lanes[2])],
            )?;

            return Ok(self.first_of(id, Ty::Float(3)));
        }

        self.two_of(frame, &lanes[0], &lanes[1])
    }

    fn combines_into(
        &mut self,
        frame: &mut Frame,
        way: &str,
        into: &Expr,
        value: &Expr,
    ) -> Made<()> {
        if way == "="
            && let Of::Member(of, part) = &into.is
            && let Of::Call(called, arguments) = &value.is
            && matches!(&called.is, Of::Member(place, turned)
                if &**turned == "alongTurned" && matches!(&place.is, Of::Name(name) if &**name == "place"))
            && &**part == "grainAlong"
            && let [degrees] = arguments.as_slice()
        {
            let degrees = self.term(frame, degrees)?;
            let degrees = self.coerced(frame, degrees, &Ty::Float(1))?;
            let base = self.held(frame, of)?;

            let becomes = match base {
                Term::Surface(mut worn) => {
                    worn.set.insert("grainAlong", degrees);
                    Term::Surface(worn)
                }

                _ => return soft(Why::Calls("a surface's grainAlong".to_owned())),
            };

            return self.sets(frame, of, becomes);
        }

        if way == "="
            && let Of::Member(of, part) = &into.is
            && &**part == "glow"
            && let Term::Surface(mut worn) = self.held(frame, of)?
        {
            self.glows(frame, &mut worn, value)?;

            return self.sets(frame, of, Term::Surface(worn));
        }

        let value = if way == "=" {
            self.term(frame, value)?
        } else {
            let way = way.trim_end_matches('=');

            if !matches!(way, "+" | "-" | "*" | "/" | "%") {
                return soft(Why::Works("that assignment"));
            }

            let current = self.term(frame, into)?;
            let by = self.term(frame, value)?;

            let ty = widest(&current.ty(), &by.ty()).ok_or(Stop::Soft(Why::Swizzles))?;

            self.combined(frame, way, (&current, &by), &ty)?
        };

        self.sets(frame, into, value)
    }

    fn changes_nothing(&self, expr: &Expr) -> Made<()> {
        if self.shelf.has_effect(expr) {
            return soft(Why::ChangesWithinAnExpression);
        }

        Ok(())
    }

    pub fn executes(
        &mut self,
        frame: &mut Frame,
        stmt: &Stmt,
        assigned: &BTreeSet<Rc<str>>,
    ) -> Made<()> {
        self.works()?;

        for expr in expressions_of(stmt) {
            self.changes_nothing(expr)?;
        }

        let mark = self.mark(frame);

        match &stmt.is {
            Does::Declares { of, each } => {
                for one in each {
                    self.declaration(frame, of, one, assigned)?;
                }
            }

            Does::Assigns { way, into, value } => {
                self.combines_into(frame, way, into, value)?;
            }

            Does::If {
                when,
                then,
                otherwise,
            } => self.chooses(frame, when, (then, otherwise), assigned)?,

            Does::Block(within) => {
                self.within(frame, within, assigned)?;
            }

            Does::Loops { .. } => return soft(Why::Loops),
            Does::Jumps(_) => return soft(Why::Jumps),
            Does::Returns(_) => return soft(Why::ReturnsEarly),
            Does::Evaluates(_) | Does::Unknown => return soft(Why::IsNotUnderstood),
        }

        self.tells(frame, &mark, stmt.span);

        Ok(())
    }

    fn within(
        &mut self,
        frame: &mut Frame,
        body: &[Stmt],
        assigned: &BTreeSet<Rc<str>>,
    ) -> Made<()> {
        frame.scopes.push(BTreeMap::new());

        let made = body
            .iter()
            .try_for_each(|stmt| self.executes(frame, stmt, assigned));

        frame.scopes.pop();

        made
    }

    fn chooses(
        &mut self,
        frame: &mut Frame,
        when: &Expr,
        (then, otherwise): (&[Stmt], &[Stmt]),
        assigned: &BTreeSet<Rc<str>>,
    ) -> Made<()> {
        let share = self.term(frame, when)?;

        if share.ty() != Ty::Bool(1) {
            return soft(Why::Compares);
        }

        if let Some(numbers) = share.constant() {
            let (taken, left) = if numbers[0] > 0.5 {
                (then, otherwise)
            } else {
                (otherwise, then)
            };

            self.never_runs(frame, left);

            return self.within(frame, taken, assigned);
        }

        let mark = self.mark(frame);
        let before = frame.scopes.clone();

        self.within(frame, then, assigned)?;

        let after_then = std::mem::replace(&mut frame.scopes, before);

        self.within(frame, otherwise, assigned)?;

        if self.has_kept_since(&mark) {
            return soft(Why::ChoosesWhereAWayMayBreak);
        }

        for (depth, scope) in after_then.iter().enumerate() {
            for (name, then) in scope {
                let Some(otherwise) = frame.scopes.get(depth).and_then(|scope| scope.get(name))
                else {
                    continue;
                };

                if then.term == otherwise.term {
                    continue;
                }

                let (then, otherwise) = (then.term.clone(), otherwise.term.clone());

                let merged = self.merged(frame, (&otherwise, &then), &share)?;

                if let Some(local) = frame.scopes[depth].get_mut(name) {
                    local.term = merged;
                    local.defined = None;
                }
            }
        }

        Ok(())
    }

    fn never_runs(&mut self, frame: &Frame, stmts: &[Stmt]) {
        let (Some(first), Some(last)) = (stmts.first(), stmts.last()) else {
            return;
        };
        let page = self.page(frame);

        let lines = page.lines_of(Span {
            from: first.span.from,
            to: last.span.to,
        });

        self.report.never_run.push((page.name.clone(), lines));
    }

    fn merged(
        &mut self,
        frame: &mut Frame,
        (otherwise, then): (&Term, &Term),
        share: &Term,
    ) -> Made<Term> {
        match (otherwise, then) {
            (Term::Surface(a), Term::Surface(b)) if a.base == b.base => {
                let fields: BTreeSet<&'static str> =
                    a.set.keys().chain(b.set.keys()).copied().collect();
                let mut worn = Worn {
                    base: a.base.clone(),
                    set: BTreeMap::new(),
                };

                for field in fields {
                    if a.set.get(field) == b.set.get(field) {
                        if let Some(term) = a.set.get(field) {
                            worn.set.insert(field, term.clone());
                        }

                        continue;
                    }

                    if field == "nits" || field == "grainAlong" {
                        return soft(Why::Calls(format!("choosing a surface's {field}")));
                    }

                    let one = self.field_of(frame, a, field)?;
                    let other = self.field_of(frame, b, field)?;

                    let merged = self.merged(frame, (&one, &other), share)?;

                    worn.set.insert(field, merged);

                    if field == "glow" {
                        worn.set.remove("nits");
                    }
                }

                Ok(Term::Surface(Box::new(worn)))
            }

            (Term::Built(name, a), Term::Built(_, b)) => {
                let mut fields = BTreeMap::new();

                for (field, one) in a {
                    let other = b.get(field).unwrap_or(one);
                    let merged = if one == other {
                        one.clone()
                    } else {
                        self.merged(frame, (one, other), share)?
                    };

                    fields.insert(Rc::clone(field), merged);
                }

                Ok(Term::Built(Rc::clone(name), fields))
            }

            (one, other) => {
                let one = self.materialized(frame, one)?;
                let other = self.materialized(frame, other)?;

                let ty = widest(&one.ty(), &other.ty()).ok_or(Stop::Soft(Why::Swizzles))?;

                self.mixed(frame, (&one, &other), share, &ty)
            }
        }
    }

    fn written_by(&self, frame: &Frame, stmts: &[Stmt]) -> Writes {
        let mut declared = BTreeSet::new();
        let mut fresh = Vec::new();
        let mut names = assigned_in(stmts);

        declared_in(stmts, &mut declared);

        for stmt in stmts {
            if let Does::Declares { of, each } = &stmt.is {
                fresh.extend(each.iter().map(|one| (Rc::clone(&one.name), Ty::named(of))));
            }
        }

        let page = self.page(frame);

        each_statement(stmts, &mut |stmt| {
            let mut mentioned = BTreeSet::new();

            if stmt.is == Does::Unknown {
                let words = stmt.span.from..stmt.span.to;

                mentioned.extend(
                    words
                        .clone()
                        .filter(|word| page.words.each[*word].kind == Kind::Name)
                        .map(|word| Rc::clone(&page.words.each[word].says)),
                );

                if let [Some(of), Some(name)] = [0, 1].map(|ahead| {
                    page.words
                        .each
                        .get(stmt.span.from + ahead)
                        .filter(|word| word.kind == Kind::Name)
                }) {
                    fresh.push((Rc::clone(&name.says), Ty::named(&of.says)));
                    declared.insert(Rc::clone(&name.says));
                }
            }

            for expr in expressions_of(stmt) {
                each_expression(expr, &mut |expr| {
                    let Of::Call(called, arguments) = &expr.is else {
                        return;
                    };
                    let Of::Name(name) = &called.is else {
                        return;
                    };
                    let Some(at) = self.shelf.one_function(name) else {
                        return;
                    };

                    for (parameter, argument) in self.shelf.function(at).takes.iter().zip(arguments)
                    {
                        if parameter.is_written {
                            mentioned.extend(rooted(argument).cloned());
                        }
                    }
                });
            }

            names.extend(mentioned);
        });

        let mut written: Vec<(Rc<str>, Ty)> = names
            .iter()
            .filter(|name| !declared.contains(*name))
            .filter_map(|name| {
                frame
                    .local(name)
                    .filter(|local| !matches!(local.ty, Ty::Place | Ty::Properties))
                    .map(|local| (Rc::clone(name), local.ty.clone()))
            })
            .collect();

        written.extend(fresh);

        (written, declared)
    }

    fn kept_as_code(
        &mut self,
        frame: &mut Frame,
        stmts: &[Stmt],
        (why, returns): (Why, Option<&Ty>),
    ) -> Made<Option<Term>> {
        let (Some(first), Some(last)) = (stmts.first(), stmts.last()) else {
            return Ok(None);
        };

        let span = Span {
            from: first.span.from,
            to: last.span.to,
        };

        if declares_an_array(self.page(frame), stmts) {
            return soft(Why::Works("declaring an array"));
        }

        if shadows(frame, stmts) {
            return soft(Why::ShadowsAName);
        }

        let (written, mut declared) = self.written_by(frame, stmts);
        let whole: BTreeSet<Rc<str>> = written.iter().map(|(name, _)| Rc::clone(name)).collect();

        declared.retain(|name| frame.local(name).is_none() || whole.contains(name));

        let mut fragment = self.gathered(frame, span, (&declared, &whole))?;

        self.keeps(frame, span, why);

        if let Some(gives) = returns {
            let gives = gives.clone();
            let term = self.code_node(frame, "code", &fragment, &gives)?;

            return Ok(Some(term));
        }

        let mut becomes = Vec::new();

        for (name, ty) in &written {
            let returned = |fragment: &Fragment, field: Option<&str>| {
                let tail = field.map_or_else(|| ";".to_owned(), |field| format!(".{field};"));
                let mut anew = fragment.clone();

                let taken = anew.takes.iter().position(|taken| taken.like == **name);

                match taken {
                    Some(taken) => {
                        anew.says("\nreturn ");
                        anew.main.push(Piece::Takes(taken));
                        anew.says(tail);
                    }

                    None => anew.says(format!("\nreturn {name}{tail}")),
                }

                anew
            };

            let term = match ty {
                Ty::Struct(of) => {
                    let Some(found) = self.shelf.structure(of) else {
                        return soft(Why::IsNotUnderstood);
                    };
                    let mut fields = BTreeMap::new();

                    for field in &found.fields {
                        let ty = Ty::named(&field.of);
                        let fragment = returned(&fragment, Some(&field.name));
                        let like = node_name_of(&field.name);

                        let term = self.code_node(frame, &like, &fragment, &ty)?;

                        fields.insert(Rc::clone(&field.name), term);
                    }

                    Term::Built(Rc::clone(of), fields)
                }

                ty if ty.carries().is_some() && !matches!(ty, Ty::Picture | Ty::Sides) => {
                    let fragment = returned(&fragment, None);

                    self.code_node(frame, &node_name_of(name), &fragment, ty)?
                }

                ty => {
                    let mut kept = fragment.clone();

                    let main = std::mem::take(&mut kept.main);

                    kept.ty = ty.clone();
                    kept.lines
                        .push((format!("{}:{}", frame.page, span.from), main));
                    Term::Kept(Rc::new(kept))
                }
            };

            becomes.push((Rc::clone(name), ty.clone(), term));
        }

        fragment.main.clear();

        for (name, ty, term) in becomes {
            match frame.local_mut(&name) {
                Some(local) => {
                    local.term = term;
                    local.defined = None;
                }

                None => frame.declares(
                    &name,
                    Local {
                        ty,
                        term,
                        defined: None,
                    },
                ),
            }
        }

        Ok(None)
    }

    fn surface_at(&self) -> Result<At, NotUntold> {
        self.shelf
            .functions
            .get("surfaceAt")
            .and_then(|found| found.iter().find(|at| at.page == 0))
            .copied()
            .filter(|at| Ty::named(&self.shelf.function(*at).gives) == Ty::Surface)
            .ok_or(NotUntold::HasNoSurface)
    }

    fn begun(&mut self) -> Made<(Frame, At, crate::material::Values)> {
        let at = self.surface_at()?;
        let mut frame = Frame {
            scopes: vec![BTreeMap::new()],
            page: at.page,
            ..Frame::default()
        };

        let values = self.offers_properties(&mut frame)?;

        for parameter in &self.shelf.function(at).takes {
            let ty = Ty::named(&parameter.of);
            let term = match ty {
                Ty::Place => Term::Place,
                Ty::Properties => Term::Properties,
                _ => return Err(NotUntold::HasNoSurface.into()),
            };

            frame.declares(
                &parameter.name,
                Local {
                    ty,
                    term,
                    defined: None,
                },
            );
        }

        Ok((frame, at, values))
    }

    fn ends(&mut self, mut frame: Frame, surface: &Term) -> Made<Nodes> {
        let end = Node::new(Sort::End);

        self.made_of_sockets(&mut frame, "end", end, &[("surface", surface)])?;

        Ok(frame.nodes)
    }

    fn written_and_handed_whole(&self, frame: &Frame, function: &Function) -> BTreeSet<Rc<str>> {
        let page = self.page(frame);
        let words = function.inside.from..function.inside.to;

        if !self.writes_what_it_is_given(function) {
            return BTreeSet::new();
        }

        function
            .takes
            .iter()
            .map(|parameter| &parameter.name)
            .filter(|name| {
                words
                    .clone()
                    .any(|word| page.said(word) == &***name && page.said(word + 1) != ".")
            })
            .cloned()
            .collect()
    }

    fn writes_what_it_is_given(&self, function: &Function) -> bool {
        let mut written = assigned_in(&function.body);

        each_statement(&function.body, &mut |stmt| {
            for expr in expressions_of(stmt) {
                each_expression(expr, &mut |expr| {
                    let Of::Call(called, arguments) = &expr.is else {
                        return;
                    };
                    let Of::Name(name) = &called.is else {
                        return;
                    };

                    for at in self.shelf.functions.get(name).into_iter().flatten() {
                        for (parameter, argument) in
                            self.shelf.function(*at).takes.iter().zip(arguments)
                        {
                            if parameter.is_written {
                                written.extend(rooted(argument).cloned());
                            }
                        }
                    }
                });
            }
        });

        function
            .takes
            .iter()
            .any(|parameter| written.contains(&parameter.name))
    }

    pub(super) fn whole_of_it(&mut self) -> Made<(Nodes, crate::material::Values)> {
        let (mut frame, at, values) = self.begun()?;
        let function = self.shelf.function(at);
        let assigned = assigned_in(&function.body);
        let body = &function.body;

        if self.writes_what_it_is_given(function) {
            return soft(Why::WritesWhatItIsGiven);
        }

        let mut returned = None;

        for (nth, stmt) in body.iter().enumerate() {
            let is_the_end = nth + 1 == body.len() && matches!(stmt.is, Does::Returns(Some(_)));
            let mark = self.mark(&frame);
            let before = frame.scopes.clone();

            let done = if is_the_end {
                match &stmt.is {
                    Does::Returns(Some(value)) => self
                        .changes_nothing(value)
                        .and_then(|()| self.term(&mut frame, value))
                        .and_then(|term| {
                            let term = self.settled(&mut frame, term, &Ty::Surface)?;

                            self.tells(&frame, &mark, stmt.span);

                            returned = Some(term);
                            Ok(())
                        }),
                    _ => soft(Why::ReturnsEarly),
                }
            } else if is_returning(stmt) {
                soft(Why::ReturnsEarly)
            } else {
                self.executes(&mut frame, stmt, &assigned)
            };

            match done {
                Ok(()) => {}

                Err(Stop::Soft(why)) => {
                    self.goes_back(&mut frame, &mark);
                    frame.scopes = before;

                    if is_the_end || is_returning(stmt) {
                        returned =
                            self.kept_as_code(&mut frame, &body[nth..], (why, Some(&Ty::Surface)))?;
                        break;
                    }

                    self.kept_as_code(&mut frame, std::slice::from_ref(stmt), (why, None))?;
                }

                Err(hard) => return Err(hard),
            }
        }

        let surface = returned.ok_or(Stop::Hard(NotUntold::HasNoSurface))?;

        Ok((self.ends(frame, &surface)?, values))
    }

    pub(super) fn as_one_piece(&mut self, why: Why) -> Made<(Nodes, crate::material::Values)> {
        let (mut frame, at, values) = self.begun()?;
        let function = self.shelf.function(at);
        let mut declared = BTreeSet::new();

        declared_in(&function.body, &mut declared);

        let whole = self.written_and_handed_whole(&frame, function);
        let mut fragment = self.gathered(&mut frame, function.inside, (&declared, &whole))?;

        for page in &self.shelf.pages {
            for directive in &page.tree.directives {
                let words = &page.words.each[directive.from..directive.to];
                let (Some(first), Some(last)) = (words.first(), words.last()) else {
                    continue;
                };

                if words.get(1).is_some_and(|word| &*word.says == "include") {
                    continue;
                }

                fragment.lines.push((
                    format!("#{}:{}", page.name, directive.from),
                    vec![Piece::Says(page.says[first.from..last.to].to_owned())],
                ));
            }
        }

        let term = self.code_node(&mut frame, "code", &fragment, &Ty::Surface)?;
        let page = self.page(&frame);

        self.report.is_one_piece = true;
        self.report.kept.clear();
        self.keeps_lines(&page.name, page.lines_of(function.span), why);

        Ok((self.ends(frame, &term)?, values))
    }
}

fn renamed(term: &mut Term, before: &Id, anew: &Id) {
    match term {
        Term::Wire(wire, _) if wire.from == *before => wire.from = anew.clone(),
        Term::Built(_, fields) => fields
            .values_mut()
            .for_each(|field| renamed(field, before, anew)),
        _ => {}
    }
}
