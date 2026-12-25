use std::{
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};

use super::{
    Frame, Group, Local, Made, Manner, Read, Stop, Teller,
    properties::node_name_of,
    values::{retyped, soft, widest},
};
use crate::{
    nodes::{
        Carries, DEEPEST_GROUP, EASED, GIVES, HOLDS, HOLDS_CHANNELS, HOLDS_COLOUR, HOLDS_FINISH,
        HOLDS_RELIEF, Node, OF, STOPS, Said, Sort, TAKES, VALUE,
        told::goes_by_metres,
        untold::{
            report::Why,
            shelf::{At, each_expression, each_statement, expressions_of},
            terms::{Term, Ty, Usual, Worn},
            tree::{Does, Expr, Function, Of},
        },
    },
    value::as_it_is_said,
};

const RAMP_STOPS: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fades {
    Never,
    ByMetres,
    ByTheSpot,
}

fn is_a_name(expr: &Expr, name: &str) -> bool {
    matches!(&expr.is, Of::Name(found) if &**found == name)
}

fn method<'e>(expr: &'e Expr, name: &str) -> Option<(&'e Expr, &'e [Expr])> {
    let Of::Call(called, arguments) = &expr.is else {
        return None;
    };
    let Of::Member(of, part) = &called.is else {
        return None;
    };

    (&**part == name).then_some((of, arguments))
}

fn function_call<'e>(expr: &'e Expr, name: &str) -> Option<&'e [Expr]> {
    let Of::Call(called, arguments) = &expr.is else {
        return None;
    };

    is_a_name(called, name).then_some(arguments)
}

fn product(expr: &Expr) -> Option<(&Expr, &Expr)> {
    match &expr.is {
        Of::Binary(way, left, right) if &**way == "*" => Some((left, right)),
        _ => None,
    }
}

fn is_nothing(expr: &Expr) -> bool {
    match &expr.is {
        Of::Number { value, .. } => *value == 0.0,
        _ => product(expr).is_some_and(|(left, right)| is_nothing(left) || is_nothing(right)),
    }
}

pub fn same(one: &Expr, other: &Expr, step: Option<u32>) -> bool {
    if let Some(step) = step
        && is_a_name(one, "place")
    {
        return method(other, "stepped").is_some_and(|(of, arguments)| {
            is_a_name(of, "place")
                && matches!(arguments, [Expr { is: Of::Number { value, .. }, .. }] if *value == f64::from(step))
        });
    }

    let all = |one: &[Expr], other: &[Expr]| {
        one.len() == other.len()
            && one
                .iter()
                .zip(other)
                .all(|(one, other)| same(one, other, step))
    };

    match (&one.is, &other.is) {
        (Of::Number { value: a, .. }, Of::Number { value: b, .. }) => a == b,
        (Of::Flag(a), Of::Flag(b)) => a == b,
        (Of::Name(a), Of::Name(b)) => a == b,
        (Of::Member(a, x), Of::Member(b, y)) => x == y && same(a, b, step),
        (Of::Index(a, x), Of::Index(b, y)) => same(a, b, step) && same(x, y, step),
        (Of::Call(a, x), Of::Call(b, y)) => same(a, b, step) && all(x, y),
        (Of::Many { of: a, each: x }, Of::Many { of: b, each: y }) => a == b && all(x, y),

        (Of::Unary(a, x), Of::Unary(b, y)) | (Of::Cast(a, x), Of::Cast(b, y)) => {
            a == b && same(x, y, step)
        }

        (Of::Binary(a, x, z), Of::Binary(b, y, w)) => {
            a == b && same(x, y, step) && same(z, w, step)
        }

        (Of::Choice(a, x, z), Of::Choice(b, y, w)) => {
            same(a, b, step) && same(x, y, step) && same(z, w, step)
        }

        _ => false,
    }
}

impl Teller<'_> {
    fn expanded(&self, frame: &Frame, expr: &Expr, left: &mut usize) -> Option<Expr> {
        *left = left.checked_sub(1)?;

        if let Of::Name(name) = &expr.is
            && let Some(local) = frame.local(name)
        {
            return match &local.defined {
                Some((page, defined)) if *page == frame.page => {
                    self.expanded(frame, &defined.clone(), left)
                }

                _ => Some(expr.clone()),
            };
        }

        let mut boxed = |expr: &Expr| Some(Box::new(self.expanded(frame, expr, left)?));

        let is = match &expr.is {
            Of::Member(of, part) => Of::Member(boxed(of)?, Rc::clone(part)),
            Of::Index(of, at) => Of::Index(boxed(of)?, boxed(at)?),
            Of::Unary(way, of) => Of::Unary(Rc::clone(way), boxed(of)?),
            Of::Cast(way, of) => Of::Cast(Rc::clone(way), boxed(of)?),
            Of::Binary(way, a, b) => Of::Binary(Rc::clone(way), boxed(a)?, boxed(b)?),
            Of::Choice(a, b, c) => Of::Choice(boxed(a)?, boxed(b)?, boxed(c)?),

            Of::Call(called, arguments) => {
                let called = boxed(called)?;
                let arguments = arguments
                    .iter()
                    .map(|argument| self.expanded(frame, argument, left))
                    .collect::<Option<Vec<_>>>()?;

                Of::Call(called, arguments)
            }

            other => other.clone(),
        };

        Some(Expr {
            is,
            span: expr.span,
            deep: expr.deep,
        })
    }

    pub fn call(&mut self, frame: &mut Frame, called: &Expr, arguments: &[Expr]) -> Made<Term> {
        match &called.is {
            Of::Name(name) => {
                let ty = Ty::named(name);

                if matches!(
                    ty,
                    Ty::Float(_) | Ty::Int(_) | Ty::Uint(_) | Ty::Bool(_) | Ty::Half(_)
                ) {
                    return self.built(frame, &ty, arguments);
                }

                if self.shelf.functions.contains_key(name) {
                    return self.call_own(frame, name, arguments);
                }

                self.call_known(frame, name, arguments)
            }

            Of::Member(of, part) => self.method(frame, of, part, arguments),
            _ => soft(Why::IsNotUnderstood),
        }
    }

    fn built(&mut self, frame: &mut Frame, ty: &Ty, arguments: &[Expr]) -> Made<Term> {
        let terms = arguments
            .iter()
            .map(|argument| self.term(frame, argument))
            .collect::<Made<Vec<_>>>()?;
        let width = ty.width().unwrap_or(1) as usize;

        if !matches!(ty, Ty::Float(_)) {
            return match terms.as_slice() {
                [one] if one.constant().is_some() => self.coerced(frame, one.clone(), ty),
                _ => soft(Why::IsOfAKindNoWireCarries(ty.spelt())),
            };
        }

        if terms
            .iter()
            .any(|term| !matches!(term.ty(), Ty::Float(_) | Ty::Int(_) | Ty::Uint(_)))
        {
            return soft(Why::IsOfAKindNoWireCarries("what is no number".to_owned()));
        }

        let is_all_constant = terms.iter().all(|term| term.constant().is_some());

        if let [one] = terms.as_slice() {
            let from = one.ty().width().unwrap_or(1) as usize;

            if one.constant().is_some() {
                return self.coerced(frame, retyped(one.clone(), Ty::Float(from as u8)), ty);
            }

            if !matches!(one.ty(), Ty::Float(_)) {
                return soft(Why::IsOfAKindNoWireCarries(one.ty().spelt()));
            }

            return match (from, width) {
                _ if from == width => Ok(one.clone()),
                (1, 2 | 3) => Ok(retyped(one.clone(), ty.clone())),
                (_, 1) => self.component(frame, one, 0),
                _ => soft(Why::Swizzles),
            };
        }

        let total: usize = terms
            .iter()
            .map(|term| term.ty().width().unwrap_or(1) as usize)
            .sum();

        if total != width {
            return soft(Why::IsNotUnderstood);
        }

        if is_all_constant {
            let numbers = terms
                .iter()
                .filter_map(|term| term.constant())
                .flatten()
                .copied()
                .collect();

            return Ok(Term::Is(numbers, ty.clone()));
        }

        if width == 2 {
            return soft(Why::MakesTwoNumbers);
        }

        if width != 3 {
            return soft(Why::IsOfAKindNoWireCarries(ty.spelt()));
        }

        if let [two, nothing] = terms.as_slice()
            && two.ty() == Ty::Float(2)
            && nothing.constant() == Some(&[0.0])
            && matches!(two, Term::Wire(..) | Term::Usual(_))
        {
            let wired = self.materialized(frame, two)?;

            return Ok(retyped(wired, ty.clone()));
        }

        let mut lanes = Vec::new();

        for term in &terms {
            for lane in 0..term.ty().width().unwrap_or(1) as usize {
                lanes.push(self.component(frame, term, lane)?);
            }
        }

        let id = self.made_of_sockets(
            frame,
            "together",
            Node::new(Sort::Together),
            &[("x", &lanes[0]), ("y", &lanes[1]), ("z", &lanes[2])],
        )?;

        Ok(self.first_of(id, ty.clone()))
    }

    fn numbers(&mut self, frame: &mut Frame, argument: &Expr) -> Made<Term> {
        let term = self.term(frame, argument)?;

        self.coerced(frame, term, &Ty::Float(1))
    }

    fn call_known(&mut self, frame: &mut Frame, name: &str, arguments: &[Expr]) -> Made<Term> {
        let unsaid = || Stop::Soft(Why::Calls(name.to_owned()));

        match (name, arguments) {
            ("Surface", [place]) if is_a_name(place, "place") => Ok(Term::Surface(Box::default())),

            ("noise", [at]) => self.grain(frame, at, 1, None),

            ("rough", [at, octaves]) => {
                let octaves = self.octaves(frame, octaves)?;

                self.grain(frame, at, octaves, None)
            }

            ("grained", [at, octaves, width]) => {
                let octaves = self.octaves(frame, octaves)?;

                self.grain(frame, at, octaves, Some(width))
            }

            ("celled", [at]) => self.cells(frame, at),

            ("divided" | "powered" | "remainder", [a, b]) => {
                let way = match name {
                    "divided" => "divide",
                    "powered" => "power",
                    _ => "remainder",
                };
                let (a, b) = (self.term(frame, a)?, self.term(frame, b)?);

                let ty = widest(&a.ty(), &b.ty()).ok_or_else(unsaid)?;

                self.reckoned(frame, way, (&a, &b), &ty)
            }

            ("remapped", [value, from, to, held]) => {
                let value = self.numbers(frame, value)?;
                let [from_least, from_most] = self.pair(frame, from)?;
                let [to_least, to_most] = self.pair(frame, to)?;
                let Of::Flag(held) = held.is else {
                    return Err(unsaid());
                };

                self.remap(
                    frame,
                    &value,
                    (&from_least, &from_most),
                    (&to_least, &to_most),
                    held,
                )
            }

            ("ramped", _) => self.ramp(frame, arguments, false),

            ("layered", [under, over, share]) => {
                let under = self.term(frame, under)?;
                let over = self.term(frame, over)?;
                let share = self.numbers(frame, share)?;

                let id = self.made_of_sockets(
                    frame,
                    "layer",
                    Node::new(Sort::Layer),
                    &[("under", &under), ("over", &over), ("share", &share)],
                )?;

                Ok(Term::Surface(Box::new(Worn {
                    base: Some(crate::nodes::Wire::first_of(id)),
                    set: BTreeMap::new(),
                })))
            }

            (
                "surfaced",
                [
                    colour,
                    metal,
                    roughness,
                    reflectance,
                    occlusion,
                    normal,
                    glow,
                ],
            ) => {
                let mut worn = Worn::default();

                for (field, argument, width) in [
                    ("colour", colour, 3),
                    ("metal", metal, 1),
                    ("roughness", roughness, 1),
                    ("reflectance", reflectance, 1),
                    ("occlusion", occlusion, 1),
                    ("normal", normal, 3),
                ] {
                    let term = self.term(frame, argument)?;
                    let term = self.coerced(frame, term, &Ty::Float(width))?;

                    worn.set.insert(field, term);
                }

                self.glows(frame, &mut worn, glow)?;

                Ok(Term::Surface(Box::new(worn)))
            }

            ("saturate", [a]) => {
                let a = self.term(frame, a)?;

                self.unary_of(frame, "held", &a, |number| number.clamp(0.0, 1.0))
            }

            ("abs", [a]) => {
                let a = self.term(frame, a)?;

                self.unary_of(frame, "size", &a, f32::abs)
            }

            ("floor", [a]) => {
                let a = self.term(frame, a)?;

                self.unary_of(frame, "whole", &a, f32::floor)
            }

            ("frac", [a]) => {
                let a = self.term(frame, a)?;

                self.unary_of(frame, "fraction", &a, |number| number - number.floor())
            }

            ("sin" | "cos", [a]) => {
                let a = self.term(frame, a)?;
                let way = if name == "sin" { "sine" } else { "cosine" };

                if a.constant().is_some() {
                    return Err(unsaid());
                }

                self.shaped(frame, way, &a)
            }

            ("sqrt", [a]) => self.root(frame, a),

            ("min" | "max", [a, b]) => {
                let (a, b) = (self.term(frame, a)?, self.term(frame, b)?);

                let ty = widest(&a.ty(), &b.ty()).ok_or_else(unsaid)?;
                let way = if name == "min" { "least" } else { "greatest" };

                self.reckoned(frame, way, (&a, &b), &ty)
            }

            ("clamp", [value, least, most]) => {
                let value = self.term(frame, value)?;
                let least = self.term(frame, least)?;
                let most = self.term(frame, most)?;
                let ty = value.ty();
                let is_all = |term: &Term, number: f32| {
                    term.constant()
                        .is_some_and(|numbers| numbers.iter().all(|one| *one == number))
                };

                if is_all(&least, 0.0) && is_all(&most, 1.0) {
                    return self.shaped(frame, "held", &value);
                }

                let at_least = self.reckoned(frame, "greatest", (&value, &least), &ty)?;

                self.reckoned(frame, "least", (&at_least, &most), &ty)
            }

            ("lerp", [a, b, share]) => {
                let a = self.term(frame, a)?;
                let b = self.term(frame, b)?;
                let share = self.term(frame, share)?;

                if !matches!(share.ty(), Ty::Float(1) | Ty::Int(1)) {
                    return Err(Stop::Soft(Why::MixesByMoreThanOneShare));
                }

                let ty = widest(&a.ty(), &b.ty()).ok_or_else(unsaid)?;

                if !matches!(ty, Ty::Float(_)) {
                    return Err(unsaid());
                }

                self.mixed(frame, (&a, &b), &share, &ty)
            }

            ("smoothstep", [least, most, value]) => self.smoothed(frame, (least, most), value),

            ("pow", [a, b]) => {
                let (a, b) = (self.term(frame, a)?, self.term(frame, b)?);

                let ty = widest(&a.ty(), &b.ty()).ok_or_else(unsaid)?;
                let base = self.sign(frame, &a);
                let is_safe = base.is_above_nothing()
                    || base.is_not_below
                        && b.constant()
                            .is_some_and(|numbers| numbers.iter().all(|number| *number > 0.0));

                if !is_safe {
                    return Err(Stop::Soft(Why::RaisesWhatMayBeBelowNothing));
                }

                self.reckoned(frame, "power", (&a, &b), &ty)
            }

            ("dot", [a, b]) => {
                let a = self.term(frame, a)?;
                let b = self.term(frame, b)?;

                let is_lightness =
                    b.constant() == Some(&[0.2126, 0.7152, 0.0722]) && a.ty() == Ty::Float(3);

                if !is_lightness {
                    return Err(unsaid());
                }

                let apart =
                    self.made_of_sockets(frame, "apart", Node::new(Sort::Apart), &[(VALUE, &a)])?;

                Ok(self.wired(frame, &apart, "light", Ty::Float(1)))
            }

            _ => Err(unsaid()),
        }
    }

    fn unary_of(
        &mut self,
        frame: &mut Frame,
        way: &str,
        term: &Term,
        does: impl Fn(f32) -> f32,
    ) -> Made<Term> {
        match term {
            Term::Is(numbers, ty @ Ty::Float(_)) => Ok(Term::Is(
                numbers.iter().copied().map(does).collect(),
                ty.clone(),
            )),
            _ => self.shaped(frame, way, term),
        }
    }

    fn root(&mut self, frame: &mut Frame, argument: &Expr) -> Made<Term> {
        if let Some([value, floor]) = function_call(argument, "max")
            && is_a_floor_of_nothing(floor)
        {
            let value = self.term(frame, value)?;

            return self.shaped(frame, "root", &value);
        }

        let value = self.term(frame, argument)?;

        if !self.sign(frame, &value).is_not_below {
            return soft(Why::TakesTheRootOfWhatMayBeBelowNothing);
        }

        self.shaped(frame, "root", &value)
    }

    fn smoothed(
        &mut self,
        frame: &mut Frame,
        (least, most): (&Expr, &Expr),
        value: &Expr,
    ) -> Made<Term> {
        let least = self.term(frame, least)?;
        let most = self.term(frame, most)?;
        let value = self.term(frame, value)?;
        let is_all = |term: &Term, number: f32| {
            term.constant()
                .is_some_and(|numbers| numbers.iter().all(|one| *one == number))
        };

        if is_all(&least, 0.0) && is_all(&most, 1.0) {
            let ty = value.ty();

            return self.shaped(frame, "eased", &retyped(value, ty));
        }

        let is_of_numbers = [&least, &most, &value]
            .iter()
            .all(|term| matches!(term.ty(), Ty::Float(1) | Ty::Int(1)));
        let is_one_edge = least.constant().is_some() && least == most;

        if !is_of_numbers || is_one_edge {
            return soft(Why::Calls("smoothstep".to_owned()));
        }

        let value = self.coerced(frame, value, &Ty::Float(1))?;
        let stretched = self.remap(
            frame,
            &value,
            (&least, &most),
            (&Term::number(0.0), &Term::number(1.0)),
            true,
        )?;

        self.shaped(frame, "eased", &stretched)
    }

    fn remap(
        &mut self,
        frame: &mut Frame,
        value: &Term,
        (from_least, from_most): (&Term, &Term),
        (to_least, to_most): (&Term, &Term),
        is_held: bool,
    ) -> Made<Term> {
        let node = Node::new(Sort::Remap).saying("held", is_held);
        let id = self.made_of_sockets(
            frame,
            "remap",
            node,
            &[
                (VALUE, value),
                ("from_least", from_least),
                ("from_most", from_most),
                ("to_least", to_least),
                ("to_most", to_most),
            ],
        )?;

        Ok(self.first_of(id, Ty::Float(1)))
    }

    fn pair(&mut self, frame: &mut Frame, expr: &Expr) -> Made<[Term; 2]> {
        if let Some([one, other]) = function_call(expr, "float2") {
            return Ok([self.numbers(frame, one)?, self.numbers(frame, other)?]);
        }

        let term = self.term(frame, expr)?;

        match term.constant() {
            Some([one, other]) => Ok([Term::number(*one), Term::number(*other)]),
            _ => soft(Why::Swizzles),
        }
    }

    pub fn glows(&mut self, frame: &mut Frame, worn: &mut Worn, glow: &Expr) -> Made<()> {
        if let Some((left, right)) = product(glow) {
            let mark = self.mark(frame);
            let left = self.term(frame, left)?;
            let right = self.term(frame, right)?;

            let pair = match (left.ty(), right.ty()) {
                (Ty::Float(3), Ty::Float(1)) => Some((left, right)),
                (Ty::Float(1), Ty::Float(3)) => Some((right, left)),
                _ => None,
            };

            if let Some((colour, nits)) = pair {
                worn.set.insert("glow", colour);
                worn.set.insert("nits", nits);

                return Ok(());
            }

            self.goes_back(frame, &mark);
        }

        let term = self.term(frame, glow)?;
        let term = self.coerced(frame, term, &Ty::Float(3))?;

        worn.set.insert("glow", term);
        worn.set.remove("nits");

        Ok(())
    }

    fn octaves(&mut self, frame: &mut Frame, argument: &Expr) -> Made<u32> {
        let term = self.term(frame, argument)?;

        self.whole_of(&term)
            .filter(|octaves| *octaves >= 1)
            .map(|octaves| octaves.min(8))
            .ok_or(Stop::Soft(Why::Calls(
                "rough of no fixed detail".to_owned(),
            )))
    }

    fn fades(&self, frame: &Frame, node: &Node) -> Fades {
        let Some(wire) = node.wire("where") else {
            return Fades::ByMetres;
        };
        let gives = frame
            .nodes
            .get(&wire.from)
            .and_then(|from| from.output(wire.gives.as_deref()))
            .map(|output| output.gives);

        if gives == Some(Carries::Spot) {
            Fades::ByTheSpot
        } else if goes_by_metres(&frame.nodes, wire) {
            Fades::ByMetres
        } else {
            Fades::Never
        }
    }

    fn grain(
        &mut self,
        frame: &mut Frame,
        at: &Expr,
        octaves: u32,
        width: Option<&Expr>,
    ) -> Made<Term> {
        let is_still = width.is_none_or(is_nothing);
        let split = product(at);
        let mark = self.mark(frame);
        let mut wanted = Fades::Never;

        if let (Some(width), Some((_, scale))) = (width.filter(|_| !is_still), split) {
            let (by, by_scale) = product(width).ok_or_else(|| {
                Stop::Soft(Why::Calls("grained by a width of its own".to_owned()))
            })?;

            if !same(by_scale, scale, None) {
                return soft(Why::Calls("grained by a width of its own".to_owned()));
            }

            wanted = if method(by, "metresAcross").is_some_and(|(of, _)| is_a_name(of, "place")) {
                Fades::ByMetres
            } else if method(by, "width").is_some() {
                Fades::ByTheSpot
            } else {
                return soft(Why::Calls("grained by a width of its own".to_owned()));
            };
        } else if !is_still {
            return soft(Why::Calls("grained by a width of its own".to_owned()));
        }

        if let Some((place, scale)) = split {
            let place = self.term(frame, place)?;
            let scale = self.term(frame, scale)?;

            if scale.ty() == Ty::Float(1) && matches!(place.ty(), Ty::Float(1..=3) | Ty::Spot) {
                let mut node = Node::new(Sort::Noise).saying("detail", f64::from(octaves));

                self.sets_a_socket(frame, &mut node, ("where", &place))?;
                self.sets_a_socket(frame, &mut node, ("scale", &scale))?;

                if self.fades(frame, &node) == wanted {
                    let id = self.node(frame, "noise", node)?;

                    return Ok(self.first_of(id, Ty::Float(1)));
                }
            }

            self.goes_back(frame, &mark);
        }

        if !is_still {
            return soft(Why::Calls("grained by a width of its own".to_owned()));
        }

        let mut place = self.term(frame, at)?;
        let mut node = Node::new(Sort::Noise)
            .saying("detail", f64::from(octaves))
            .saying("scale", 1.0);

        self.sets_a_socket(frame, &mut node, ("where", &place))?;

        if self.fades(frame, &node) != Fades::Never {
            let wired = self.materialized(frame, &place)?;

            place = self.reckoned(
                frame,
                "multiply",
                (&retyped(wired, Ty::Float(3)), &Term::number(1.0)),
                &Ty::Float(3),
            )?;
            node.says.remove("where");
            self.sets_a_socket(frame, &mut node, ("where", &place))?;
        }

        let id = self.node(frame, "noise", node)?;

        Ok(self.first_of(id, Ty::Float(1)))
    }

    fn cells(&mut self, frame: &mut Frame, at: &Expr) -> Made<Term> {
        let split = product(at);
        let mark = self.mark(frame);

        if let Some((place, scale)) = split {
            let place = self.term(frame, place)?;
            let scale = self.term(frame, scale)?;

            if scale.ty() == Ty::Float(1) && matches!(place.ty(), Ty::Float(1..=3) | Ty::Spot) {
                let id = self.made_of_sockets(
                    frame,
                    "cells",
                    Node::new(Sort::Cells),
                    &[("where", &place), ("scale", &scale)],
                )?;

                return Ok(Term::Cells(id));
            }

            self.goes_back(frame, &mark);
        }

        let place = self.term(frame, at)?;
        let id = self.made_of_sockets(
            frame,
            "cells",
            Node::new(Sort::Cells).saying("scale", 1.0),
            &[("where", &place)],
        )?;

        Ok(Term::Cells(id))
    }

    fn stops_of(&mut self, frame: &mut Frame, stops: &Expr) -> Made<Vec<[f64; 4]>> {
        let unsaid = || Stop::Soft(Why::Calls("ramped by stops that move".to_owned()));
        let Of::Many { each, .. } = &stops.is else {
            return Err(unsaid());
        };

        if each.is_empty() || each.len() > RAMP_STOPS {
            return Err(unsaid());
        }

        each.iter()
            .map(|stop| {
                let arguments = function_call(stop, "float4").ok_or_else(unsaid)?;
                let mut numbers = Vec::new();

                for argument in arguments {
                    let term = self.term(frame, argument)?;

                    numbers.extend_from_slice(term.constant().ok_or_else(unsaid)?);
                }

                let numbers: [f32; 4] = numbers.try_into().map_err(|_| unsaid())?;

                Ok(numbers.map(as_it_is_said))
            })
            .collect()
    }

    pub fn ramp(&mut self, frame: &mut Frame, arguments: &[Expr], is_a_curve: bool) -> Made<Term> {
        let unsaid = || Stop::Soft(Why::Calls("ramped".to_owned()));
        let [value, eased, stops] = arguments else {
            return Err(unsaid());
        };
        let Of::Flag(eased) = eased.is else {
            return Err(unsaid());
        };
        let value = self.numbers(frame, value)?;
        let stops = self.stops_of(frame, stops)?;

        if is_a_curve && stops.iter().any(|stop| stop[2] != 0.0 || stop[3] != 0.0) {
            return Err(unsaid());
        }

        let sort = if is_a_curve { Sort::Curve } else { Sort::Ramp };
        let node = Node::new(sort)
            .saying(EASED, eased)
            .saying(STOPS, Said::Stops(stops));

        let id = self.made_of_sockets(frame, sort.about().name, node, &[(VALUE, &value)])?;
        let ty = if is_a_curve {
            Ty::Float(1)
        } else {
            Ty::Float(3)
        };

        Ok(self.first_of(id, ty))
    }

    fn sides(&mut self, frame: &mut Frame, of: &str, repeats: &Expr) -> Made<Term> {
        let repeats = self.numbers(frame, repeats)?;
        let node = Node::new(Sort::Sides).saying(OF, of);

        let id = self.made_of_sockets(frame, "sides", node, &[("repeats", &repeats)])?;

        Ok(self.first_of(id, Ty::Sides))
    }

    fn tiled(
        &mut self,
        frame: &mut Frame,
        spot: &Expr,
        way: &str,
        arguments: &[Expr],
    ) -> Made<Term> {
        let mut turned = None;
        let mut scaled = None;
        let mut moved = None;
        let mut base = spot;
        let mut steps = vec![(way, arguments)];

        while let Some((of, part, arguments)) = method_of(base)
            && matches!(part, "turned" | "scaled" | "moved")
        {
            let order = |way: &str| match way {
                "turned" => 0,
                "scaled" => 1,
                _ => 2,
            };
            let is_before = steps
                .last()
                .is_some_and(|(later, _)| order(part) < order(later));

            if !is_before {
                break;
            }

            steps.push((part, arguments));
            base = of;
        }

        for (way, arguments) in steps {
            let [argument] = arguments else {
                return soft(Why::Calls(way.to_owned()));
            };

            match way {
                "turned" => turned = Some(argument),
                "scaled" => scaled = Some(argument),
                _ => moved = Some(argument),
            }
        }

        let base = self.term(frame, base)?;
        let mut node = Node::new(Sort::Tiled);

        self.sets_a_socket(frame, &mut node, ("where", &base))?;

        if let Some(turned) = turned {
            let degrees = function_call(turned, "radians")
                .and_then(<[Expr]>::first)
                .ok_or(Stop::Soft(Why::Calls("turned by radians".to_owned())))?;
            let degrees = self.numbers(frame, degrees)?;

            self.sets_a_socket(frame, &mut node, ("turned", &degrees))?;
        }

        if let Some(scaled) = scaled {
            let [across, down] = match function_call(scaled, "float2") {
                Some([across, down]) => [self.numbers(frame, across)?, self.numbers(frame, down)?],

                _ => {
                    let times = self.term(frame, scaled)?;

                    if times.ty() == Ty::Float(1) {
                        [times.clone(), times]
                    } else {
                        self.pair(frame, scaled)?
                    }
                }
            };

            self.sets_a_socket(frame, &mut node, ("across", &across))?;
            self.sets_a_socket(frame, &mut node, ("down", &down))?;
        }

        if let Some(moved) = moved {
            let by = self.term(frame, moved)?;

            if by.ty() != Ty::Float(2) {
                return soft(Why::Calls("moved".to_owned()));
            }

            self.sets_a_socket(frame, &mut node, ("moved", &by))?;
        }

        let id = self.node(frame, "tiled", node)?;

        Ok(self.first_of(id, Ty::Spot))
    }

    fn picture_of(&mut self, frame: &mut Frame, expr: &Expr) -> Made<Rc<str>> {
        match self.say(frame, expr)? {
            Term::Picture(property) => Ok(property),
            _ => soft(Why::Calls("a picture that is not a property".to_owned())),
        }
    }

    fn read(
        &mut self,
        frame: &mut Frame,
        property: &Rc<str>,
        spot: &Term,
        strength: Option<&Term>,
    ) -> Made<crate::id::Id> {
        let known = frame.reads.iter().find(|read| {
            read.property == *property && read.spot == *spot && read.strength.as_ref() == strength
        });

        if let Some(known) = known {
            return Ok(known.id.clone());
        }

        let like = node_name_of(property);
        let first = crate::id::Id::new(&like)
            .filter(|id| {
                frame
                    .nodes
                    .get(id)
                    .is_some_and(|node| node.is == Sort::Picture)
            })
            .ok_or(Stop::Soft(Why::Calls("a picture".to_owned())))?;
        let is_first = !frame.reads.iter().any(|read| read.id == first);
        let own = frame
            .nodes
            .get(&first)
            .cloned()
            .unwrap_or_else(|| Node::new(Sort::Picture));

        let mut node = if is_first {
            own
        } else {
            let mut node = Node::new(Sort::Picture).saying(HOLDS, &*own.text(HOLDS));
            let wire = frame.nodes.wire_from(&first, "picture");

            node.says.insert("from".to_owned(), Said::Wire(wire));
            node
        };

        self.sets_a_socket(frame, &mut node, ("where", spot))?;

        if let Some(strength) = strength {
            self.sets_a_socket(frame, &mut node, ("strength", strength))?;
        }

        let id = if is_first {
            frame.nodes.each.insert(first.clone(), node);
            first
        } else {
            self.node(frame, &format!("{like}-again"), node)?
        };

        frame.reads.push(Read {
            property: Rc::clone(property),
            spot: spot.clone(),
            strength: strength.cloned(),
            id: id.clone(),
        });

        Ok(id)
    }

    fn holds_of(&self, frame: &Frame, id: &crate::id::Id) -> String {
        frame
            .nodes
            .get(id)
            .map(|node| node.text(HOLDS))
            .unwrap_or_default()
    }

    pub fn read_part(&mut self, frame: &mut Frame, id: &crate::id::Id, part: &str) -> Made<Term> {
        let holds = self.holds_of(frame, id);
        let output = match (holds.as_str(), part) {
            (HOLDS_COLOUR, "rgb" | "xyz") => ("colour", 3),
            (HOLDS_COLOUR, "a" | "w") => ("alpha", 1),
            (HOLDS_FINISH, "g" | "y") => ("roughness", 1),
            (HOLDS_FINISH, "b" | "z") => ("metal", 1),
            (HOLDS_CHANNELS, "r" | "x") => ("red", 1),
            (HOLDS_CHANNELS, "g" | "y") => ("green", 1),
            (HOLDS_CHANNELS, "b" | "z") => ("blue", 1),
            (HOLDS_CHANNELS, "a" | "w") => ("alpha", 1),

            (holds, "r" | "x")
                if ![HOLDS_COLOUR, HOLDS_FINISH, HOLDS_CHANNELS, HOLDS_RELIEF].contains(&holds) =>
            {
                (VALUE, 1)
            }

            (HOLDS_COLOUR, "r" | "x" | "g" | "y" | "b" | "z") => {
                let colour = self.wired(frame, id, "colour", Ty::Float(3));
                let lane = "xyz"
                    .find(part)
                    .or_else(|| "rgb".find(part))
                    .unwrap_or_default();

                return self.component(frame, &colour, lane);
            }

            _ => return soft(Why::Swizzles),
        };

        Ok(self.wired(frame, id, output.0, Ty::Float(output.1)))
    }

    fn method(
        &mut self,
        frame: &mut Frame,
        of: &Expr,
        part: &str,
        arguments: &[Expr],
    ) -> Made<Term> {
        let base = self.say(frame, of)?;
        let unsaid = || Stop::Soft(Why::Calls(part.to_owned()));

        match (&base, part, arguments) {
            (Term::Place, "own", []) => Ok(Term::Usual(Usual::Own)),
            (Term::Place, "varied", []) => Ok(Term::Usual(Usual::Varied)),
            (Term::Place, "ownNormal", []) => Ok(Term::Usual(Usual::OwnNormal)),
            (Term::Place, "metresAcross", []) => Ok(Term::Usual(Usual::Across)),
            (Term::Place, "chance", []) => Ok(Term::Usual(Usual::Chance)),

            (Term::Place, "set", [number]) => {
                let term = self.term(frame, number)?;
                let number = self.whole_of(&term).filter(|number| *number <= 7);

                match number.ok_or_else(unsaid)? {
                    0 => Ok(Term::Usual(Usual::Spot)),

                    number => {
                        let node = Node::new(Sort::Spot).saying("set", f64::from(number));
                        let id = self.node(frame, &format!("spot-{number}"), node)?;

                        Ok(self.first_of(id, Ty::Spot))
                    }
                }
            }

            (Term::Place, "ofTheWorld", [repeats]) => self.sides(frame, "world", repeats),
            (Term::Place, "ofItsOwn", [repeats]) => self.sides(frame, "own", repeats),

            (Term::Place, "facedBy", [normal, sharpness]) => {
                let normal = self.term(frame, normal)?;
                let sharpness = self.numbers(frame, sharpness)?;

                let id = self.made_of_sockets(
                    frame,
                    "facing",
                    Node::new(Sort::Facing),
                    &[("normal", &normal), ("sharpness", &sharpness)],
                )?;

                Ok(Term::Faced(id))
            }

            (Term::Place, "tint", []) => {
                let id = self.node(frame, "tint", Node::new(Sort::Tint))?;

                Ok(Term::Tint(id))
            }

            (Term::Place, "leaned", [relief, strength]) => {
                let (picture, spot) = method(relief, "reliefAt").ok_or_else(unsaid)?;
                let [spot] = spot else {
                    return Err(unsaid());
                };
                let property = self.picture_of(frame, picture)?;
                let spot = self.term(frame, spot)?;
                let strength = self.numbers(frame, strength)?;

                let id = self.read(frame, &property, &spot, Some(&strength))?;

                if self.holds_of(frame, &id) != HOLDS_RELIEF {
                    return Err(unsaid());
                }

                Ok(self.wired(frame, &id, "normal", Ty::Float(3)))
            }

            (Term::Place, "raisedBy", [here, right, down, deep]) => {
                self.relief(frame, [here, right, down], deep)
            }

            (base, "turned" | "scaled" | "moved", _) if base.ty() == Ty::Spot => {
                self.tiled(frame, of, part, arguments)
            }

            (Term::Picture(property), "at", [spot]) => {
                let property = Rc::clone(property);
                let spot = self.term(frame, spot)?;

                if spot.ty() != Ty::Spot {
                    return Err(unsaid());
                }

                let id = self.read(frame, &property, &spot, None)?;

                if self.holds_of(frame, &id) == HOLDS_RELIEF {
                    return Err(unsaid());
                }

                Ok(Term::Read(id))
            }

            (base, "read", [picture]) if base.ty() == Ty::Sides => {
                let base = base.clone();
                let property = self.picture_of(frame, picture)?;

                let id = self.read(frame, &property, &base, None)?;

                if self.holds_of(frame, &id) == HOLDS_RELIEF {
                    return Err(unsaid());
                }

                Ok(Term::Read(id))
            }

            (base, "leaned", [place, picture, strength])
                if base.ty() == Ty::Sides && is_a_name(place, "place") =>
            {
                let base = base.clone();
                let property = self.picture_of(frame, picture)?;
                let strength = self.numbers(frame, strength)?;

                let id = self.read(frame, &property, &base, Some(&strength))?;

                if self.holds_of(frame, &id) != HOLDS_RELIEF {
                    return Err(unsaid());
                }

                Ok(self.wired(frame, &id, "normal", Ty::Float(3)))
            }

            _ => Err(unsaid()),
        }
    }

    fn relief(&mut self, frame: &mut Frame, rises: [&Expr; 3], deep: &Expr) -> Made<Term> {
        let unsaid = || Stop::Soft(Why::Calls("raisedBy of what is no one height".to_owned()));
        let mut left = 4000;

        let [here, right, down] = rises.map(|rise| self.expanded(frame, rise, &mut left));

        let (Some(here), Some(right), Some(down)) = (here, right, down) else {
            return Err(unsaid());
        };

        if !same(&here, &right, Some(0)) || !same(&here, &down, Some(1)) {
            return Err(unsaid());
        }

        let height = self.term(frame, rises[0])?;
        let height = self.coerced(frame, height, &Ty::Float(1))?;
        let deep = self.numbers(frame, deep)?;

        let id = self.made_of_sockets(
            frame,
            "relief",
            Node::new(Sort::Relief),
            &[("height", &height), ("deep", &deep)],
        )?;

        Ok(self.first_of(id, Ty::Float(3)))
    }

    fn call_own(&mut self, frame: &mut Frame, name: &Rc<str>, arguments: &[Expr]) -> Made<Term> {
        let unsaid = || Stop::Soft(Why::Calls(name.to_string()));
        let at = self.shelf.one_function(name).ok_or_else(unsaid)?;
        let function = self.shelf.function(at);

        if function.takes.len() != arguments.len() || self.calls.contains(name) {
            return Err(unsaid());
        }

        if let Some(why) = self.not_straight(at) {
            return Err(Stop::Soft(why));
        }

        if name.ends_with("Works")
            && function
                .takes
                .first()
                .is_some_and(|first| Ty::named(&first.of) == Ty::Place)
        {
            return self.call_works(frame, at, arguments);
        }

        if self.manner == Manner::Textual {
            return soft(Why::MakesTooManyNodes);
        }

        let mut given = Vec::new();
        let mut params = Vec::new();

        for (parameter, argument) in function.takes.iter().zip(arguments) {
            let ty = Ty::named(&parameter.of);

            match ty {
                Ty::Place if is_a_name(argument, "place") => {}
                Ty::Properties if is_a_name(argument, "my") => {}
                Ty::Place | Ty::Properties => return Err(unsaid()),

                ty => {
                    let term = self.term(frame, argument)?;
                    let term = self.coerced(frame, term, &ty)?;

                    given.push(term);
                    params.push((Rc::clone(&parameter.name), ty));
                }
            }
        }

        let gives = Ty::named(&function.gives);
        let used = self.properties_used(at);

        let is_groupable = frame.depth < DEEPEST_GROUP
            && !name.ends_with("Rises")
            && params
                .iter()
                .all(|(_, ty)| ty.carries().is_some() && *ty != Ty::Picture)
            && self.gives_of(&gives).is_some()
            && used
                .iter()
                .all(|property| matches!(frame.properties.get(property), Some(Term::Wire(..))));

        self.used.insert(Rc::clone(name));
        self.calls.push(Rc::clone(name));

        let made = if is_groupable {
            self.grouped(frame, at, (&params, &given), &used)
        } else {
            self.inlined(frame, at, (&params, &given))
        };

        self.calls.pop();

        made
    }

    fn call_works(&mut self, frame: &mut Frame, at: At, arguments: &[Expr]) -> Made<Term> {
        let function = self.shelf.function(at);
        let gives = Ty::named(&function.gives);
        let carried = gives
            .carries()
            .filter(|carries| {
                !matches!(carries, Carries::Picture | Carries::Sides | Carries::Switch)
            })
            .ok_or(Stop::Soft(Why::IsOfAKindNoWireCarries(gives.spelt())))?;
        let mut given = Vec::new();
        let mut takes = Vec::new();

        for (parameter, argument) in function.takes.iter().zip(arguments).skip(1) {
            let ty = Ty::named(&parameter.of);
            let carries = ty
                .carries()
                .filter(|carries| *carries != Carries::Picture)
                .ok_or(Stop::Soft(Why::IsOfAKindNoWireCarries(ty.spelt())))?;
            let taken = node_name_of(&parameter.name);

            if crate::nodes::told::called(
                &crate::id::Id::new(&taken).ok_or(Stop::Soft(Why::IsNotUnderstood))?,
            ) != *parameter.name
                || !crate::nodes::may_name_what_is_taken(&taken)
            {
                return soft(Why::IsNotUnderstood);
            }

            let term = self.term(frame, argument)?;
            let term = self.coerced(frame, term, &ty)?;

            takes.push((taken.clone(), carries));
            given.push((taken, term));
        }

        let page = &self.shelf.pages[at.page];
        let inside = function.inside;
        let words = &page.words.each;

        let text = match (words.get(inside.from), words.get(inside.to.wrapping_sub(1))) {
            (Some(first), Some(last)) if inside.to > inside.from => {
                let start = page.says[..first.from]
                    .rfind('\n')
                    .map_or(0, |found| found + 1);

                crate::nodes::untold::text::dedented(&format!("x\n{}", &page.says[start..last.to]))
                    .trim_start_matches("x\n")
                    .to_owned()
            }

            _ => String::new(),
        };
        let gives_named = carried.name();

        let mut node = Node::new(Sort::Code)
            .saying(TAKES, Said::Named(takes))
            .saying(GIVES, gives_named)
            .saying(crate::nodes::TEXT, &*text);

        for (name, term) in &given {
            self.sets_a_socket(frame, &mut node, (name, term))?;
        }

        let like = node_name_of(function.name.trim_end_matches("Works"));
        let id = self.node(frame, &like, node)?;

        self.used.insert(Rc::clone(&function.name));

        Ok(match gives {
            Ty::Surface => Term::Surface(Box::new(Worn {
                base: Some(crate::nodes::Wire::first_of(id)),
                set: BTreeMap::new(),
            })),
            gives => self.first_of(id, gives),
        })
    }

    fn gives_of(&self, gives: &Ty) -> Option<Vec<(Rc<str>, Ty)>> {
        match gives {
            Ty::Struct(name) => self.shelf.structure(name).and_then(|found| {
                found
                    .fields
                    .iter()
                    .map(|field| {
                        let ty = Ty::named(&field.of);

                        ty.carries()
                            .filter(|carries| *carries != Carries::Picture)
                            .map(|_| (Rc::clone(&field.name), ty))
                    })
                    .collect()
            }),

            ty => ty
                .carries()
                .filter(|carries| *carries != Carries::Picture)
                .map(|_| vec![(Rc::from("out"), ty.clone())]),
        }
    }

    pub fn properties_used(&self, at: At) -> BTreeSet<Rc<str>> {
        let mut found = BTreeSet::new();
        let mut seen = BTreeSet::new();
        let mut left = vec![at];

        while let Some(at) = left.pop() {
            let function = self.shelf.function(at);

            if !seen.insert(Rc::clone(&function.name)) {
                continue;
            }

            each_statement(&function.body, &mut |stmt| {
                for expr in expressions_of(stmt) {
                    each_expression(expr, &mut |expr| match &expr.is {
                        Of::Member(of, part) if is_a_name(of, "my") => {
                            found.insert(Rc::clone(part));
                        }

                        Of::Name(name) => {
                            left.extend(self.shelf.one_function(name));
                        }

                        _ => {}
                    });
                }
            });
        }

        found
    }

    pub fn not_straight(&self, at: At) -> Option<Why> {
        let function: &Function = self.shelf.function(at);

        if function.takes.iter().any(|parameter| parameter.is_written) {
            return Some(Why::Works("writing what it is given"));
        }

        let mut why = None;
        let last = function.body.last().map(|stmt| stmt.span);

        each_statement(&function.body, &mut |stmt| {
            let found = match &stmt.is {
                Does::Loops { .. } => Some(Why::Loops),
                Does::Jumps(_) => Some(Why::Jumps),
                Does::Unknown => Some(Why::IsNotUnderstood),
                Does::Returns(_) if Some(stmt.span) != last => Some(Why::ReturnsEarly),
                _ => None,
            };

            why = why.clone().or(found);
        });

        why
    }

    fn inlined(
        &mut self,
        frame: &mut Frame,
        at: At,
        (params, given): (&[(Rc<str>, Ty)], &[Term]),
    ) -> Made<Term> {
        let function = self.shelf.function(at);
        let scope = params
            .iter()
            .zip(given)
            .map(|((name, ty), term)| {
                let local = Local {
                    ty: ty.clone(),
                    term: term.clone(),
                    defined: None,
                };

                (Rc::clone(name), local)
            })
            .collect();
        let (page, scopes) = (
            frame.page,
            std::mem::replace(&mut frame.scopes, vec![scope]),
        );

        frame.page = at.page;

        let made = self.body_of(frame, function);

        frame.page = page;
        frame.scopes = scopes;

        made
    }

    fn grouped(
        &mut self,
        frame: &mut Frame,
        at: At,
        (params, given): (&[(Rc<str>, Ty)], &[Term]),
        used: &BTreeSet<Rc<str>>,
    ) -> Made<Term> {
        let function = self.shelf.function(at);
        let gives = Ty::named(&function.gives);
        let outputs = self
            .gives_of(&gives)
            .ok_or(Stop::Soft(Why::IsOfAKindNoWireCarries(gives.spelt())))?;

        let mut all_given: Vec<Term> = given.to_vec();

        all_given.extend(
            used.iter()
                .filter_map(|property| frame.properties.get(property).cloned()),
        );

        let known = frame
            .groups
            .iter()
            .find(|group| group.name == function.name && group.given == all_given);

        if let Some(known) = known {
            return Ok(known.gives.clone());
        }

        let mut within = Frame {
            page: at.page,
            depth: frame.depth + 1,
            scopes: vec![BTreeMap::new()],
            ..Frame::default()
        };
        let mut node = Node::new(Sort::Group);
        let mut taken = Vec::new();

        let names = params
            .iter()
            .map(|(name, ty)| (Rc::clone(name), ty.clone(), true))
            .chain(used.iter().map(|property| {
                let ty = frame.properties.get(property).map_or(Ty::Unknown, Term::ty);

                (Rc::clone(property), ty, false)
            }))
            .zip(&all_given);

        for ((name, ty, is_a_param), term) in names {
            let carries = ty
                .carries()
                .ok_or(Stop::Soft(Why::IsOfAKindNoWireCarries(ty.spelt())))?;
            let mut like = node_name_of(&name);

            if !crate::nodes::may_name_what_is_taken(&like) {
                like = format!("{like}-in");
            }

            let takes = Node::new(Sort::Takes).saying(OF, carries.name());
            let sign = self.sign(frame, term);
            let id = self.node(&mut within, &like, takes)?;
            let inside = self.first_of(id.clone(), ty.clone());

            within.signs.insert(id.clone(), sign);
            taken.push((id.to_string(), term.clone()));

            if is_a_param {
                within.declares(
                    &name,
                    Local {
                        ty,
                        term: inside,
                        defined: None,
                    },
                );
            } else {
                within.properties.insert(name, inside);
            }
        }

        let term = self.body_of(&mut within, function)?;
        let mut outs = Vec::new();

        for (name, ty) in &outputs {
            let one = match &term {
                Term::Built(_, fields) => fields
                    .get(name)
                    .cloned()
                    .filter(|term| !matches!(term, Term::Unset(_)))
                    .ok_or(Stop::Soft(Why::Works("leaving a field unset")))?,
                term => term.clone(),
            };
            let carries = ty
                .carries()
                .ok_or(Stop::Soft(Why::IsOfAKindNoWireCarries(ty.spelt())))?;
            let mut like = node_name_of(name);

            if !crate::nodes::may_name_what_is_taken(&like)
                || crate::id::Id::new(&like).is_some_and(|id| within.nodes.each.contains_key(&id))
            {
                like = format!("{like}-out");
            }

            let gives_node = Node::new(Sort::Gives).saying(OF, carries.name());
            let id = self.made_of_sockets(&mut within, &like, gives_node, &[(VALUE, &one)])?;

            outs.push((id.to_string(), Rc::clone(name), ty.clone()));
        }

        node.within = std::mem::take(&mut within.nodes);

        for (name, term) in &taken {
            self.sets_a_socket(frame, &mut node, (name, term))?;
        }

        let like = node_name_of(&function.name);
        let id = self.node(frame, &like, node)?;
        let made = match &gives {
            Ty::Struct(name) => Term::Built(
                Rc::clone(name),
                outs.iter()
                    .map(|(out, field, ty)| {
                        (Rc::clone(field), self.wired(frame, &id, out, ty.clone()))
                    })
                    .collect(),
            ),
            Ty::Surface => Term::Surface(Box::new(Worn {
                base: outs
                    .first()
                    .map(|(out, _, _)| frame.nodes.wire_from(&id, out)),
                set: BTreeMap::new(),
            })),
            ty => outs
                .first()
                .map(|(out, _, _)| self.wired(frame, &id, out, ty.clone()))
                .ok_or(Stop::Soft(Why::IsNotUnderstood))?,
        };

        frame.groups.push(Group {
            name: Rc::clone(&function.name),
            given: all_given,
            gives: made.clone(),
        });

        Ok(made)
    }
}

fn method_of(expr: &Expr) -> Option<(&Expr, &str, &[Expr])> {
    let Of::Call(called, arguments) = &expr.is else {
        return None;
    };
    let Of::Member(of, part) = &called.is else {
        return None;
    };

    Some((of, part, arguments))
}

fn is_a_floor_of_nothing(expr: &Expr) -> bool {
    match &expr.is {
        Of::Number { value, .. } => *value == 0.0,

        Of::Call(called, arguments) => {
            matches!(&called.is, Of::Name(name) if Ty::named(name).width().is_some())
                && arguments.iter().all(is_a_floor_of_nothing)
        }

        _ => false,
    }
}
