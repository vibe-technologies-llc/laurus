use std::rc::Rc;

use laurus_core::steps::divided;

use super::{Frame, Made, Stop, Teller};
use crate::{
    id::Id,
    nodes::{
        Carries, FARTHEST, Node, OF, Said, Sort, Unwired, VALUE, WAY,
        untold::{
            report::Why,
            terms::{Sign, Term, Ty, Usual, Worn},
            tree::{Expr, Of},
        },
    },
    value::{Value, as_it_is_said},
};

pub const LANES: [&str; 3] = ["x", "y", "z"];
pub const SURFACE_FIELDS: [(&str, &str, u8); 20] = [
    ("colour", "colour", 3),
    ("metal", "metal", 1),
    ("roughness", "roughness", 1),
    ("reflectance", "reflectance", 1),
    ("occlusion", "occlusion", 1),
    ("normal", "normal", 3),
    ("glow", "glow", 3),
    ("nits", "nits", 1),
    ("alpha", "opacity", 1),
    ("letsThrough", "lets_through", 1),
    ("sheen", "sheen", 3),
    ("sheenRoughness", "sheen_roughness", 1),
    ("seeps", "seeps", 1),
    ("seepsMillimetres", "seeps_millimetres", 3),
    ("seepsForward", "seeps_forward", 1),
    ("coat", "coat", 1),
    ("coatRoughness", "coat_roughness", 1),
    ("coatNormal", "coat_normal", 3),
    ("grain", "grain", 1),
    ("grainAlong", "grain_turned", 1),
];

pub fn soft<T>(why: Why) -> Made<T> {
    Err(Stop::Soft(why))
}

pub fn surface_field(name: &str) -> Option<(&'static str, Ty)> {
    SURFACE_FIELDS
        .iter()
        .find(|(field, _, _)| *field == name && name != "nits")
        .map(|(field, _, width)| (*field, Ty::Float(*width)))
}

pub fn usual_of_a_field(field: &str) -> Option<Term> {
    let three = |number: f32| Term::Is(vec![number; 3], Ty::Float(3));

    Some(match field {
        "colour" => three(0.5),
        "metal" | "letsThrough" | "seeps" | "seepsForward" | "coat" | "grain" => Term::number(0.0),
        "roughness" => Term::number(0.6),
        "reflectance" => Term::number(0.04),
        "occlusion" | "alpha" => Term::number(1.0),
        "normal" | "coatNormal" => Term::Usual(Usual::Normal),
        "glow" | "sheen" => three(0.0),
        "sheenRoughness" => Term::number(0.5),
        "seepsMillimetres" => three(10.0),
        "coatRoughness" => Term::number(0.05),
        _ => return None,
    })
}

fn said_of_numbers(numbers: &[f32], takes: Carries) -> Made<Said> {
    let numbers: Vec<f64> = numbers.iter().copied().map(as_it_is_said).collect();

    if numbers
        .iter()
        .any(|number| !number.is_finite() || number.abs() > FARTHEST)
    {
        return soft(Why::Works("numbers so large"));
    }

    let wide = takes.numbers().unwrap_or(1);
    let is_all_alike = numbers.windows(2).all(|pair| pair[0] == pair[1]);

    Ok(match numbers[..] {
        [one] => Said::Value(Value::Number(one)),

        [one, ..] if is_all_alike && numbers.len() <= wide && numbers.len() == wide => {
            Said::Value(Value::Number(one))
        }

        [one, other] if wide == 2 => Said::Two([one, other]),
        [one, other] if wide == 3 => Said::Value(Value::Three([one, other, 0.0])),
        [one, other, third] if wide == 3 => Said::Value(Value::Three([one, other, third])),
        _ => return soft(Why::Swizzles),
    })
}

impl Teller<'_> {
    pub fn materialized(&mut self, frame: &mut Frame, term: &Term) -> Made<Term> {
        match term {
            Term::Usual(usual) => {
                let (like, node, output) = match usual {
                    Usual::Spot => ("spot", Node::new(Sort::Spot), "where"),
                    Usual::Seconds => ("seconds", Node::new(Sort::Seconds), VALUE),
                    Usual::Own => ("place", Node::new(Sort::Place), "own"),
                    Usual::Normal => ("place", Node::new(Sort::Place), "normal"),
                    Usual::Across => ("place", Node::new(Sort::Place), "across"),
                    Usual::World => ("place", Node::new(Sort::Place), "world"),
                    Usual::Varied => ("place", Node::new(Sort::Place), "varied"),
                    Usual::OwnNormal => ("place", Node::new(Sort::Place), "own_normal"),
                    Usual::Chance => ("place", Node::new(Sort::Place), "chance"),
                };

                let id = self.node(frame, like, node)?;

                Ok(self.wired(frame, &id, output, usual.ty()))
            }

            Term::Cells(id) => {
                let mut together = Node::new(Sort::Together);

                for (lane, output) in LANES.iter().zip(["middle", "edge", "chance"]) {
                    let wire = frame.nodes.wire_from(id, output);

                    together = together.saying(lane, wire);
                }

                let id = self.node(frame, "together", together)?;

                Ok(self.first_of(id, Ty::Float(3)))
            }

            Term::Surface(worn) => self.surface(frame, worn, "surface"),
            other => Ok(other.clone()),
        }
    }

    pub fn said(
        &mut self,
        frame: &mut Frame,
        term: &Term,
        (takes, unwired): (Carries, Unwired),
    ) -> Made<Option<Said>> {
        match term {
            Term::Is(numbers, ty) => {
                if matches!(ty, Ty::Bool(_))
                    || takes.numbers().is_some()
                    || takes == Carries::Switch
                {
                    said_of_numbers(numbers, takes).map(Some)
                } else {
                    soft(Why::Works("a number where no number goes"))
                }
            }

            Term::Wire(wire, _) => {
                let gives = frame
                    .nodes
                    .get(&wire.from)
                    .and_then(|node| node.output(wire.gives.as_deref()))
                    .map(|output| output.gives);

                if gives.is_some_and(|gives| gives.joins(takes)) {
                    Ok(Some(Said::Wire(wire.clone())))
                } else {
                    soft(Why::Swizzles)
                }
            }

            Term::Usual(usual) => {
                let is_as_unwired = matches!(
                    (usual, unwired),
                    (Usual::Spot, Unwired::Spot)
                        | (Usual::Own, Unwired::OwnPlace)
                        | (Usual::Normal, Unwired::Normal)
                ) && takes != Carries::Sides;

                if is_as_unwired {
                    Ok(None)
                } else {
                    let wired = self.materialized(frame, term)?;

                    self.said(frame, &wired, (takes, unwired))
                }
            }

            Term::Surface(worn) => {
                if **worn == Worn::default() && unwired == Unwired::PlainSurface {
                    Ok(None)
                } else {
                    let wired = self.materialized(frame, term)?;

                    self.said(frame, &wired, (takes, unwired))
                }
            }

            Term::Cells(_) => {
                let wired = self.materialized(frame, term)?;

                self.said(frame, &wired, (takes, unwired))
            }

            Term::Kept(fragment) => soft(Why::IsOfAKindNoWireCarries(fragment.ty.spelt())),

            Term::Picture(_)
            | Term::Read(_)
            | Term::Tint(_)
            | Term::Faced(_)
            | Term::Built(..)
            | Term::Unset(_)
            | Term::Place
            | Term::Properties => soft(Why::IsOfAKindNoWireCarries(term.ty().spelt())),
        }
    }

    pub fn sets_a_socket(
        &mut self,
        frame: &mut Frame,
        node: &mut Node,
        (name, term): (&str, &Term),
    ) -> Made<()> {
        let Some(socket) = node.socket(name) else {
            return soft(Why::IsNotUnderstood);
        };

        let takes = if socket.also == Some(Carries::Sides) && term.ty() == Ty::Sides {
            Carries::Sides
        } else {
            socket.takes
        };

        if let Some(said) = self.said(frame, term, (takes, socket.unwired))? {
            node.says.insert(name.to_owned(), said);
        }

        Ok(())
    }

    pub fn made_of_sockets(
        &mut self,
        frame: &mut Frame,
        like: &str,
        mut node: Node,
        sockets: &[(&str, &Term)],
    ) -> Made<Id> {
        for socket in sockets {
            self.sets_a_socket(frame, &mut node, *socket)?;
        }

        self.node(frame, like, node)
    }

    pub fn surface(&mut self, frame: &mut Frame, worn: &Worn, like: &str) -> Made<Term> {
        if let Some(base) = &worn.base {
            let base = Term::Wire(base.clone(), Ty::Surface);

            return if worn.set.is_empty() {
                Ok(base)
            } else {
                self.surface_over(frame, &base, worn, like)
            };
        }

        let mut node = Node::new(Sort::Surface);

        for (field, socket, _) in SURFACE_FIELDS {
            if let Some(term) = worn.set.get(field) {
                self.sets_a_socket(frame, &mut node, (socket, term))?;
            }
        }

        if worn.set.contains_key("glow") && !worn.set.contains_key("nits") {
            self.sets_a_socket(frame, &mut node, ("nits", &Term::number(1.0)))?;
        }

        let id = self.node(frame, like, node)?;

        Ok(self.first_of(id, Ty::Surface))
    }

    pub fn as_a_number_of_switch(&self, frame: &Frame, term: &Term) -> bool {
        match term {
            Term::Wire(wire, _) => frame
                .nodes
                .get(&wire.from)
                .and_then(|node| node.output(wire.gives.as_deref()))
                .is_some_and(|output| output.gives == Carries::Number),
            _ => false,
        }
    }

    pub fn sign(&mut self, frame: &Frame, term: &Term) -> Sign {
        match term {
            Term::Is(numbers, _) => Sign::of_numbers(numbers),
            Term::Wire(wire, _) => self.sign_of_a_node(frame, &wire.from, 0),
            _ => Sign::default(),
        }
    }

    fn sign_of_a_node(&mut self, frame: &Frame, id: &Id, deep: u32) -> Sign {
        let not_below = Sign {
            is_nonzero: false,
            is_not_below: true,
        };
        let Some(node) = frame.nodes.get(id).filter(|_| deep < 16) else {
            return Sign::default();
        };

        let of_socket = |teller: &mut Self, name: &str| match node.says.get(name) {
            Some(Said::Wire(wire)) => teller.sign_of_a_node(frame, &wire.from, deep + 1),
            Some(Said::Value(Value::Number(number))) => Sign::of_numbers(&[*number as f32]),

            Some(Said::Value(Value::Three(three))) => {
                Sign::of_numbers(&three.map(|part| part as f32))
            }

            Some(Said::Two(two)) => Sign::of_numbers(&two.map(|part| part as f32)),
            _ => Sign::default(),
        };

        match node.is {
            Sort::Number => {
                let [least, most] = [node.number("least"), node.number("most")];

                Sign {
                    is_nonzero: least > 0.0 || most < 0.0,
                    is_not_below: least >= 0.0,
                }
            }

            Sort::Colour | Sort::Switch | Sort::Noise | Sort::Cells => not_below,
            Sort::Takes => frame.signs.get(id).copied().unwrap_or_default(),

            Sort::Shaped => match node.text(WAY).as_str() {
                "held" | "size" | "eased" => not_below,
                _ => Sign::default(),
            },

            Sort::Reckon => {
                let [a, b] = [of_socket(self, "a"), of_socket(self, "b")];

                match node.text(WAY).as_str() {
                    "multiply" | "divide" => Sign {
                        is_nonzero: a.is_nonzero && b.is_nonzero,
                        is_not_below: a.is_not_below && b.is_not_below,
                    },
                    "add" => Sign {
                        is_nonzero: a.is_not_below
                            && b.is_not_below
                            && (a.is_nonzero || b.is_nonzero),
                        is_not_below: a.is_not_below && b.is_not_below,
                    },
                    "greatest" => Sign {
                        is_nonzero: a.is_above_nothing() || b.is_above_nothing(),
                        is_not_below: a.is_not_below || b.is_not_below,
                    },
                    "least" => Sign {
                        is_nonzero: a.is_nonzero && b.is_nonzero,
                        is_not_below: a.is_not_below && b.is_not_below,
                    },
                    _ => Sign::default(),
                }
            }

            _ => Sign::default(),
        }
    }

    pub fn component(&mut self, frame: &mut Frame, term: &Term, part: usize) -> Made<Term> {
        let width = term.ty().width().unwrap_or(1) as usize;

        match term {
            Term::Is(numbers, Ty::Float(_)) => numbers
                .get(if width == 1 { 0 } else { part })
                .map(|number| Term::number(*number))
                .ok_or(Stop::Soft(Why::Swizzles)),

            _ if width == 1 => Ok(term.clone()),

            Term::Wire(..) | Term::Usual(_) if width <= 3 && part < width => {
                let apart =
                    self.made_of_sockets(frame, "apart", Node::new(Sort::Apart), &[(VALUE, term)])?;

                Ok(self.wired(frame, &apart, LANES[part], Ty::Float(1)))
            }

            _ => soft(Why::Swizzles),
        }
    }

    pub fn coerced(&mut self, frame: &mut Frame, term: Term, ty: &Ty) -> Made<Term> {
        let from = term.ty();

        if from == *ty {
            return Ok(term);
        }

        match (&term, ty) {
            (Term::Is(numbers, _), Ty::Float(width) | Ty::Int(width) | Ty::Uint(width)) => {
                let width = *width as usize;
                let numbers: Vec<f32> = match numbers.len() {
                    1 => vec![numbers[0]; width],
                    many if many >= width => numbers[..width].to_vec(),
                    _ => return soft(Why::Swizzles),
                };
                let numbers = if matches!(ty, Ty::Float(_)) {
                    numbers
                } else {
                    numbers.iter().map(|number| number.trunc()).collect()
                };

                Ok(Term::Is(numbers, ty.clone()))
            }

            _ => match (&from, ty) {
                (Ty::Float(1), Ty::Float(width)) if *width <= 3 => Ok(retyped(term, ty.clone())),
                (Ty::Float(2), Ty::Float(3)) => soft(Why::IsNotUnderstood),
                (Ty::Float(_), Ty::Float(1)) => self.component(frame, &term, 0),
                (Ty::Bool(1), Ty::Float(1)) => Ok(retyped(term, ty.clone())),
                _ => soft(Why::IsOfAKindNoWireCarries(from.spelt())),
            },
        }
    }

    pub fn term(&mut self, frame: &mut Frame, expr: &Expr) -> Made<Term> {
        self.works()?;

        let mark = self.mark(frame);

        match self.say(frame, expr) {
            Ok(term) => Ok(term),

            Err(Stop::Soft(why)) => {
                self.goes_back(frame, &mark);
                self.in_lines(frame, expr, why)
            }

            Err(hard) => Err(hard),
        }
    }

    pub fn say(&mut self, frame: &mut Frame, expr: &Expr) -> Made<Term> {
        match &expr.is {
            Of::Number {
                value,
                is_whole,
                is_unsigned,
                is_half,
            } => {
                let ty = match (is_half, is_whole, is_unsigned) {
                    (true, ..) => return soft(Why::IsOfAKindNoWireCarries("half".to_owned())),
                    (_, true, true) => Ty::Uint(1),
                    (_, true, false) => Ty::Int(1),
                    _ => Ty::Float(1),
                };

                Ok(Term::Is(vec![*value as f32], ty))
            }

            Of::Flag(flag) => Ok(Term::Is(vec![f32::from(u8::from(*flag))], Ty::Bool(1))),
            Of::Name(name) => self.named(frame, name),
            Of::Member(of, part) => self.member(frame, of, part),
            Of::Call(called, arguments) => self.call(frame, called, arguments),
            Of::Binary(way, left, right) => self.binary(frame, way, (left, right)),
            Of::Unary(way, of) => self.unary(frame, way, of),
            Of::Choice(when, then, otherwise) => self.choice(frame, when, (then, otherwise)),
            Of::Index(..) => soft(Why::Works("indexing")),
            Of::Many { .. } => soft(Why::Works("arrays")),
            Of::Cast(..) => soft(Why::Works("casts")),
            Of::Assigns(..) => soft(Why::Works("assigning within an expression")),
        }
    }

    fn named(&mut self, frame: &mut Frame, name: &Rc<str>) -> Made<Term> {
        if let Some(local) = frame.local(name) {
            return match &local.term {
                Term::Unset(_) => soft(Why::Works("reading what was never set")),
                Term::Kept(fragment) => soft(Why::IsOfAKindNoWireCarries(fragment.ty.spelt())),
                term => Ok(term.clone()),
            };
        }

        if let Some(at) = self.shelf.constants.get(name) {
            let constant = &self.shelf.pages[at.page].tree.constants[at.nth];
            let (page, scopes) = (frame.page, std::mem::take(&mut frame.scopes));

            frame.page = at.page;

            let made = if self.calls.contains(&constant.name) {
                soft(Why::Works("a constant made of itself"))
            } else {
                self.calls.push(Rc::clone(&constant.name));

                let made = self
                    .say(frame, &constant.value)
                    .and_then(|term| self.coerced(frame, term, &Ty::named(&constant.of)));

                self.calls.pop();
                made
            };

            frame.page = page;
            frame.scopes = scopes;

            return made.and_then(|term| {
                if term.constant().is_some() {
                    Ok(term)
                } else {
                    soft(Why::Works("a constant that is worked out"))
                }
            });
        }

        match &**name {
            "place" => Ok(Term::Place),
            "my" => Ok(Term::Properties),
            _ => soft(Why::IsNotUnderstood),
        }
    }

    fn member(&mut self, frame: &mut Frame, of: &Expr, part: &Rc<str>) -> Made<Term> {
        if let Of::Call(called, arguments) = &of.is
            && matches!(&called.is, Of::Name(name) if &**name == "ramped")
            && &**part == "x"
        {
            return self.ramp(frame, arguments, true);
        }

        let base = self.say(frame, of)?;

        match &base {
            Term::Properties => frame
                .properties
                .get(part)
                .cloned()
                .ok_or(Stop::Soft(Why::IsNotUnderstood)),

            Term::Place => Ok(Term::Usual(match &**part {
                "spot" => Usual::Spot,
                "world" => Usual::World,
                "normal" => Usual::Normal,
                "seconds" => Usual::Seconds,
                _ => return soft(Why::Calls(format!("place.{part}"))),
            })),

            Term::Built(_, fields) => fields
                .get(part)
                .cloned()
                .filter(|term| !matches!(term, Term::Unset(_)))
                .ok_or(Stop::Soft(Why::IsNotUnderstood)),

            Term::Surface(worn) => self.field_of(frame, worn, part),

            Term::Wire(_, Ty::Surface) => self.in_lines_of_surface(frame, &base, part),

            Term::Read(id) => self.read_part(frame, id, part),

            Term::Tint(id) => {
                let colour = self.wired(frame, id, "colour", Ty::Float(3));

                match &**part {
                    "rgb" | "xyz" => Ok(colour),
                    "a" | "w" => Ok(self.wired(frame, id, "alpha", Ty::Float(1))),
                    "r" | "x" => self.component(frame, &colour, 0),
                    "g" | "y" => self.component(frame, &colour, 1),
                    "b" | "z" => self.component(frame, &colour, 2),
                    _ => soft(Why::Swizzles),
                }
            }

            Term::Faced(id) => match &**part {
                "x" | "r" => Ok(self.wired(frame, id, "facing", Ty::Float(1))),
                "y" | "g" => Ok(self.wired(frame, id, "edge", Ty::Float(1))),
                _ => soft(Why::Swizzles),
            },

            Term::Cells(id) => match &**part {
                "x" | "r" => Ok(self.wired(frame, id, "middle", Ty::Float(1))),
                "y" | "g" => Ok(self.wired(frame, id, "edge", Ty::Float(1))),
                "z" | "b" => Ok(self.wired(frame, id, "chance", Ty::Float(1))),
                "xyz" | "rgb" => self.materialized(frame, &base),
                _ => soft(Why::Swizzles),
            },

            _ if base.ty() == Ty::Spot => match &**part {
                "at" => {
                    let spot = self.materialized(frame, &base)?;

                    Ok(retyped(spot, Ty::Float(2)))
                }

                _ => soft(Why::Calls(format!("a place on the pictures' {part}"))),
            },

            _ => self.swizzled(frame, &base, part),
        }
    }

    fn swizzled(&mut self, frame: &mut Frame, base: &Term, part: &str) -> Made<Term> {
        let Ty::Float(width) = base.ty() else {
            return soft(Why::Swizzles);
        };

        let lanes: Option<Vec<usize>> = part
            .chars()
            .map(|letter| {
                "xyzw"
                    .find(letter)
                    .or_else(|| "rgba".find(letter))
                    .filter(|lane| *lane < width as usize)
            })
            .collect();
        let Some(lanes) = lanes else {
            return soft(Why::Swizzles);
        };

        if let Term::Is(numbers, _) = base {
            let numbers: Vec<f32> = lanes
                .iter()
                .filter_map(|lane| numbers.get(if width == 1 { 0 } else { *lane }).copied())
                .collect();

            return Ok(Term::Is(numbers, Ty::Float(lanes.len() as u8)));
        }

        match lanes[..] {
            [lane] => self.component(frame, base, lane),

            _ if lanes.len() == width as usize && lanes.iter().copied().eq(0..lanes.len()) => {
                Ok(base.clone())
            }

            _ => soft(Why::Swizzles),
        }
    }

    pub fn field_of(&mut self, frame: &mut Frame, worn: &Worn, field: &str) -> Made<Term> {
        let Some((field, ty)) = surface_field(field) else {
            return soft(Why::Calls(format!("a surface's {field}")));
        };

        let glows = worn.set.get("nits").zip(worn.set.get("glow"));

        if field == "glow"
            && let Some((nits, glow)) = glows
        {
            let (nits, glow) = (nits.clone(), glow.clone());

            return self.combined(frame, "*", (&glow, &nits), &ty);
        }

        if field == "grainAlong" {
            return soft(Why::Calls("a surface's grainAlong".to_owned()));
        }

        if let Some(term) = worn.set.get(field) {
            let term = term.clone();

            return self.coerced(frame, term, &ty);
        }

        match &worn.base {
            Some(base) => {
                let base = Term::Wire(base.clone(), Ty::Surface);

                self.in_lines_of_surface(frame, &base, field)
            }

            None => usual_of_a_field(field).ok_or(Stop::Soft(Why::IsNotUnderstood)),
        }
    }

    fn unary(&mut self, frame: &mut Frame, way: &str, of: &Expr) -> Made<Term> {
        match way {
            "+" => self.say(frame, of),

            "-" => {
                let term = self.term(frame, of)?;
                let ty = term.ty();

                match &term {
                    Term::Is(numbers, _) if matches!(ty, Ty::Float(_) | Ty::Int(_)) => {
                        Ok(Term::Is(numbers.iter().map(|number| -number).collect(), ty))
                    }

                    _ if matches!(ty, Ty::Float(1..=3)) => self.shaped(frame, "opposite", &term),
                    _ => soft(Why::IsOfAKindNoWireCarries(ty.spelt())),
                }
            }

            "!" => soft(Why::Compares),
            _ => soft(Why::Works("counting up in place")),
        }
    }

    pub fn of_width(&self, frame: &Frame, width: u8, terms: &[&Term]) -> Made<&'static str> {
        let is_a_colour = terms.iter().any(|term| match term {
            Term::Wire(wire, _) => frame
                .nodes
                .get(&wire.from)
                .and_then(|node| node.output(wire.gives.as_deref()))
                .is_some_and(|output| output.gives == Carries::Colour),
            _ => false,
        });

        match width {
            1 => Ok("number"),
            2 => Ok("two"),
            3 if is_a_colour => Ok("colour"),
            3 => Ok("three"),
            _ => soft(Why::IsOfAKindNoWireCarries("four numbers".to_owned())),
        }
    }

    pub fn shaped(&mut self, frame: &mut Frame, way: &str, term: &Term) -> Made<Term> {
        let ty = term.ty();
        let Ty::Float(width) = ty else {
            return soft(Why::IsOfAKindNoWireCarries(ty.spelt()));
        };
        let of = self.of_width(frame, width, &[term])?;
        let node = Node::new(Sort::Shaped).saying(WAY, way).saying(OF, of);
        let id = self.made_of_sockets(frame, "shaped", node, &[("a", term)])?;

        Ok(self.first_of(id, ty))
    }

    pub fn reckoned(
        &mut self,
        frame: &mut Frame,
        way: &str,
        (a, b): (&Term, &Term),
        ty: &Ty,
    ) -> Made<Term> {
        let Ty::Float(width) = ty else {
            return soft(Why::IsOfAKindNoWireCarries(ty.spelt()));
        };
        let of = self.of_width(frame, *width, &[a, b])?;
        let node = Node::new(Sort::Reckon).saying(WAY, way).saying(OF, of);
        let id = self.made_of_sockets(frame, "reckon", node, &[("a", a), ("b", b)])?;

        Ok(self.first_of(id, ty.clone()))
    }

    fn folded(way: &str, (a, b): (&[f32], &[f32]), ty: &Ty) -> Option<Term> {
        let width = ty.width()? as usize;
        let at = |numbers: &[f32], lane: usize| {
            numbers
                .get(if numbers.len() == 1 { 0 } else { lane })
                .copied()
        };
        let is_whole = matches!(ty, Ty::Int(_) | Ty::Uint(_));

        let numbers = (0..width)
            .map(|lane| {
                let (a, b) = (at(a, lane)?, at(b, lane)?);

                let number = match way {
                    "+" => a + b,
                    "-" => a - b,
                    "*" => a * b,
                    "/" if b != 0.0 && is_whole => (a / b).trunc(),
                    "/" if b != 0.0 => divided(a, b),
                    "%" if b != 0.0 => a % b,
                    _ => return None,
                };

                number.is_finite().then_some(number)
            })
            .collect::<Option<Vec<f32>>>()?;

        Some(Term::Is(numbers, ty.clone()))
    }

    pub fn combined(
        &mut self,
        frame: &mut Frame,
        way: &str,
        (a, b): (&Term, &Term),
        ty: &Ty,
    ) -> Made<Term> {
        if let (Some(one), Some(other)) = (a.constant(), b.constant()) {
            return Self::folded(way, (one, other), ty)
                .ok_or(Stop::Soft(Why::DividesByWhatMayBeNothing));
        }

        if !matches!(ty, Ty::Float(1..=3)) {
            return soft(Why::IsOfAKindNoWireCarries(ty.spelt()));
        }

        let is_all = |term: &Term, number: f32| {
            term.constant()
                .is_some_and(|numbers| numbers.iter().all(|one| *one == number))
        };

        match way {
            "+" => self.reckoned(frame, "add", (a, b), ty),
            "-" if is_all(a, 1.0) && b.ty() == *ty => self.shaped(frame, "turned over", b),
            "-" if is_all(a, 0.0) && b.ty() == *ty => self.shaped(frame, "opposite", b),
            "-" => self.reckoned(frame, "subtract", (a, b), ty),
            "*" => self.reckoned(frame, "multiply", (a, b), ty),
            "/" if self.sign(frame, b).is_nonzero => self.reckoned(frame, "divide", (a, b), ty),
            "/" => soft(Why::DividesByWhatMayBeNothing),
            "%" => soft(Why::TakesARemainder),
            _ => soft(Why::Compares),
        }
    }

    fn binary(
        &mut self,
        frame: &mut Frame,
        way: &str,
        (left, right): (&Expr, &Expr),
    ) -> Made<Term> {
        if !matches!(way, "+" | "-" | "*" | "/" | "%") {
            return soft(Why::Compares);
        }

        if way == "*" && self.is_the_seconds(frame, left) {
            let rate = self.term(frame, right)?;

            if rate.ty() == Ty::Float(1) {
                let id = self.made_of_sockets(
                    frame,
                    "seconds",
                    Node::new(Sort::Seconds),
                    &[("rate", &rate)],
                )?;

                return Ok(self.first_of(id, Ty::Float(1)));
            }
        }

        let a = self.term(frame, left)?;
        let b = self.term(frame, right)?;

        let ty = widest(&a.ty(), &b.ty())
            .ok_or_else(|| Stop::Soft(Why::IsOfAKindNoWireCarries(a.ty().spelt())))?;

        if matches!(ty, Ty::Int(_) | Ty::Uint(_) | Ty::Bool(_) | Ty::Half(_))
            && (a.constant().is_none() || b.constant().is_none())
        {
            return soft(Why::IsOfAKindNoWireCarries("whole numbers".to_owned()));
        }

        self.combined(frame, way, (&a, &b), &ty)
    }

    fn is_the_seconds(&mut self, frame: &mut Frame, expr: &Expr) -> bool {
        matches!(&expr.is, Of::Member(of, part)
            if &**part == "seconds"
                && matches!(&of.is, Of::Name(name) if &**name == "place" && frame.local(name).is_none()))
    }

    fn choice(
        &mut self,
        frame: &mut Frame,
        when: &Expr,
        (then, otherwise): (&Expr, &Expr),
    ) -> Made<Term> {
        let share = self.term(frame, when)?;

        if share.ty() != Ty::Bool(1) {
            return soft(Why::Compares);
        }

        if let Some(numbers) = share.constant() {
            let taken = if numbers[0] > 0.5 { then } else { otherwise };

            return self.say(frame, taken);
        }

        let mark = self.mark(frame);
        let then = self.term(frame, then)?;
        let otherwise = self.term(frame, otherwise)?;

        if self.has_kept_since(&mark) {
            return soft(Why::ChoosesWhereAWayMayBreak);
        }

        let is_one_and_nothing =
            |a: &Term, b: &Term| a.constant() == Some(&[1.0]) && b.constant() == Some(&[0.0]);

        if is_one_and_nothing(&then, &otherwise) {
            return Ok(retyped(share, Ty::Float(1)));
        }

        let ty = widest(&then.ty(), &otherwise.ty())
            .ok_or_else(|| Stop::Soft(Why::IsOfAKindNoWireCarries(then.ty().spelt())))?;

        self.mixed(frame, (&otherwise, &then), &share, &ty)
    }

    pub fn mixed(
        &mut self,
        frame: &mut Frame,
        (a, b): (&Term, &Term),
        share: &Term,
        ty: &Ty,
    ) -> Made<Term> {
        let Ty::Float(width) = ty else {
            return soft(Why::IsOfAKindNoWireCarries(ty.spelt()));
        };
        let of = self.of_width(frame, *width, &[a, b])?;
        let share = retyped(share.clone(), Ty::Float(1));
        let node = Node::new(Sort::Mix).saying(OF, of);

        let id =
            self.made_of_sockets(frame, "mix", node, &[("a", a), ("b", b), ("share", &share)])?;

        Ok(self.first_of(id, ty.clone()))
    }

    pub fn whole_of(&self, term: &Term) -> Option<u32> {
        let numbers = term.constant()?;

        (numbers.len() == 1 && numbers[0].fract() == 0.0 && (0.0..=1e6).contains(&numbers[0]))
            .then(|| numbers[0] as u32)
    }
}

pub fn retyped(term: Term, ty: Ty) -> Term {
    match term {
        Term::Is(numbers, _) => Term::Is(numbers, ty),
        Term::Wire(wire, _) => Term::Wire(wire, ty),
        other => other,
    }
}

pub fn widest(one: &Ty, other: &Ty) -> Option<Ty> {
    let width = |ty: &Ty| ty.width();
    let (a, b) = (width(one)?, width(other)?);

    if a != b && a != 1 && b != 1 {
        return None;
    }

    let wide = a.max(b);
    let rank = |ty: &Ty| match ty {
        Ty::Float(_) => 4,
        Ty::Half(_) => 5,
        Ty::Uint(_) => 3,
        Ty::Int(_) => 2,
        _ => 1,
    };
    let of = if rank(one) >= rank(other) { one } else { other };

    Some(match of {
        Ty::Float(_) => Ty::Float(wide),
        Ty::Half(_) => Ty::Half(wide),
        Ty::Uint(_) => Ty::Uint(wide),
        Ty::Int(_) => Ty::Int(wide),
        _ => Ty::Bool(wide),
    })
}
