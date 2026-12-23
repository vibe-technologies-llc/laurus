use std::{
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};

use glam::Vec3;
use laurus_core::steps::{Does, MOST_KEPT, MOST_STEPS, Operand, Own, Step, Steps, along};

use super::steps::{Reach, reach, reckons, shapes};
use crate::{
    effect::Given,
    id::Id,
    nodes::{
        Carries, EASED, Fault, Making, Node, Nodes, OF, Said, Socket, Sort, USUAL, Unwired, VALUE,
        WAY, What, Wire,
    },
    value::Value,
};

const MOST_ONE_AFTER_ANOTHER: usize = 48;
const LANES: u32 = 1 << 20;

pub type Fallible<T> = Result<T, Fault>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Settled {
    ForAll,
    AtItsBirth,
    AllAlong,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Thread {
    Held(Vec3),
    Own(Own),
    Step(usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Also {
    Nothing,
    Stops(usize),
    Lane(u32),
}

#[derive(Clone, Copy, Debug)]
struct Raw {
    does: Does,
    from: [Thread; 3],
    also: Also,
    settled: Settled,
    reach: Reach,
}

struct Stops {
    is_eased: bool,
    each: Vec<[f64; 4]>,
}

impl Stops {
    fn each(&self) -> impl Iterator<Item = [f32; 4]> {
        self.each.iter().map(|stop| stop.map(|part| part as f32))
    }
}

pub struct Scope<'a> {
    pub nodes: &'a Nodes,
    pub path: Option<Id>,
    pub outer: Option<(Rc<Self>, &'a Id)>,
}

pub type Stands<'a> = (Rc<Scope<'a>>, &'a Id, &'a Node);

pub struct Woven<'a> {
    given: &'a Given,
    known: BTreeMap<(Id, String), (Thread, Carries)>,
    under_way: BTreeSet<Id>,
    raws: Vec<Raw>,
    stops: Vec<Stops>,
    owns: BTreeMap<Own, Reach>,
}

pub fn fault(at: &Id, what: What) -> Fault {
    Fault {
        at: Some(at.clone()),
        what,
    }
}

fn three(three: [f64; 3]) -> Vec3 {
    Vec3::from_array(three.map(|part| part as f32))
}

fn lane_of(node: &Id) -> u32 {
    let mixed = node
        .as_str()
        .bytes()
        .fold(2_166_136_261_u32, |mixed, byte| {
            (mixed ^ u32::from(byte)).wrapping_mul(16_777_619)
        });

    (mixed ^ (mixed >> 12)) % LANES
}

const fn settled_of(own: Own) -> Settled {
    match own {
        Own::Share | Own::Age | Own::Lasts => Settled::AllAlong,
        _ => Settled::AtItsBirth,
    }
}

impl<'a> Scope<'a> {
    pub fn of(nodes: &'a Nodes, path: Option<Id>) -> Rc<Self> {
        Rc::new(Self {
            nodes,
            path,
            outer: None,
        })
    }

    pub fn full(&self, id: &Id) -> Id {
        self.path
            .as_ref()
            .and_then(|path| id.within(path))
            .unwrap_or_else(|| id.clone())
    }

    pub fn within(self: &Rc<Self>, id: &'a Id, node: &'a Node) -> Rc<Self> {
        Rc::new(Self {
            nodes: &node.within,
            path: Some(self.full(id)),
            outer: Some((Rc::clone(self), id)),
        })
    }

    fn at_the_wire(&self, wire: &Wire) -> Option<(&'a Id, &'a Node)> {
        self.nodes.each.get_key_value(&wire.from)
    }

    pub fn whole(
        self: &Rc<Self>,
        (id, node): (&'a Id, &'a Node),
        name: &str,
    ) -> Fallible<Option<Stands<'a>>> {
        let mut scope = Rc::clone(self);
        let mut at = (id, node);
        let mut name = name.to_owned();

        for _ in 0..MOST_ONE_AFTER_ANOTHER {
            let Some(wire) = at.1.wire(&name) else {
                return Ok(None);
            };

            if let Some(what) = scope.nodes.wrong_wire(at.1, &name, wire) {
                return Err(fault(&scope.full(at.0), what));
            }

            let Some((id, node)) = scope.at_the_wire(wire) else {
                return Ok(None);
            };

            match node.is {
                Sort::Group => {
                    let within = scope.within(id, node);
                    let gives = wire
                        .gives
                        .as_deref()
                        .and_then(Id::new)
                        .and_then(|gives| within.nodes.each.get_key_value(&gives));

                    let Some(gives) = gives else {
                        return Ok(None);
                    };

                    scope = within;
                    at = gives;
                    VALUE.clone_into(&mut name);
                }

                Sort::Takes => {
                    let Some((outer, group)) = scope.outer.clone() else {
                        return Err(fault(&scope.full(id), What::LiesOutsideAGroup));
                    };

                    let Some(group) = outer.nodes.each.get_key_value(group) else {
                        return Ok(None);
                    };

                    scope = outer;
                    at = group;
                    id.as_str().clone_into(&mut name);
                }

                _ => return Ok(Some((scope, id, node))),
            }
        }

        Err(fault(&self.full(id), What::LeadsBackToItself))
    }
}

impl<'a> Woven<'a> {
    pub const fn new(given: &'a Given) -> Self {
        Self {
            given,
            known: BTreeMap::new(),
            under_way: BTreeSet::new(),
            raws: Vec::new(),
            stops: Vec::new(),
            owns: BTreeMap::new(),
        }
    }

    pub fn is_within(&mut self, own: Own, reach: Reach) {
        self.owns.insert(own, reach);
    }

    pub fn settled(&self, thread: Thread) -> Settled {
        match thread {
            Thread::Held(_) => Settled::ForAll,
            Thread::Own(own) => settled_of(own),
            Thread::Step(step) => self.raws[step].settled,
        }
    }

    pub fn reach(&self, thread: Thread) -> Reach {
        match thread {
            Thread::Held(three) => Reach::at(three),
            Thread::Own(own) => self.owns.get(&own).copied().unwrap_or(Reach::A_SHARE),
            Thread::Step(step) => self.raws[step].reach,
        }
    }

    fn step(&mut self, does: Does, from: [Thread; 3], also: Also) -> Thread {
        if let ([Thread::Held(a), Thread::Held(b), Thread::Held(c)], Also::Nothing) = (from, also) {
            return Thread::Held(does.by_hand([a, b, c]));
        }

        if let (Thread::Held(at), Also::Stops(stops)) = (from[0], also) {
            let stops = &self.stops[stops];

            return Thread::Held(along(at.x, stops.is_eased, stops.each()));
        }

        let settled = from
            .iter()
            .map(|thread| self.settled(*thread))
            .chain(matches!(also, Also::Lane(_)).then_some(Settled::AtItsBirth))
            .max()
            .unwrap_or(Settled::ForAll);
        let reach = match also {
            Also::Stops(stops) => Reach::of(
                self.stops[stops]
                    .each
                    .iter()
                    .map(|stop| Vec3::new(stop[1] as f32, stop[2] as f32, stop[3] as f32)),
            ),
            _ => reach(does, from.map(|thread| self.reach(thread))),
        };

        self.raws.push(Raw {
            does,
            from,
            also,
            settled,
            reach,
        });

        Thread::Step(self.raws.len() - 1)
    }

    fn does(&mut self, does: Does, from: &[Thread]) -> Thread {
        let nothing = Thread::Held(Vec3::ZERO);
        let at = |place: usize| from.get(place).copied().unwrap_or(nothing);

        self.step(does, [at(0), at(1), at(2)], Also::Nothing)
    }

    fn runs_along(&mut self, node: &Node, at: Thread) -> Thread {
        let mut each = node.stops();

        if !node.is.has_stops_of_colours() {
            for stop in &mut each {
                stop[2] = stop[1];
                stop[3] = stop[1];
            }
        }

        self.stops.push(Stops {
            is_eased: node.flag(EASED),
            each,
        });

        let nothing = Thread::Held(Vec3::ZERO);

        self.step(
            Does::Along,
            [at, nothing, nothing],
            Also::Stops(self.stops.len() - 1),
        )
    }

    fn widened(&mut self, thread: Thread, from: Carries, into: Carries) -> Thread {
        match (from, into) {
            (Carries::Two, Carries::Three) => self.does(Does::Flat, &[thread]),
            _ => thread,
        }
    }

    fn own_value(&mut self, node: &Node, socket: &Socket) -> Thread {
        let usual = match socket.unwired {
            Unwired::Own { usual, .. } => usual,
            _ => [0.0; 3],
        };
        let (said, from) = match node.says.get(&*socket.name) {
            Some(Said::Value(Value::Number(number))) => {
                (Vec3::splat(*number as f32), Carries::Number)
            }

            Some(Said::Value(Value::Three(said))) => (three(*said), Carries::Three),

            Some(Said::Two([across, down])) => {
                (Vec3::new(*across as f32, *down as f32, 0.0), Carries::Two)
            }

            _ => (three(usual), socket.takes),
        };

        self.widened(Thread::Held(said), from, socket.takes)
    }

    pub fn socket(
        &mut self,
        scope: &Rc<Scope<'a>>,
        (id, node): (&'a Id, &'a Node),
        name: &str,
    ) -> Fallible<Thread> {
        let full = scope.full(id);
        let socket = node.socket(name).ok_or_else(|| {
            fault(
                &full,
                What::NoSuchSocket {
                    socket: name.to_owned(),
                },
            )
        })?;

        let Some(wire) = node.wire(name) else {
            return Ok(self.own_value(node, &socket));
        };

        if let Some(what) = scope.nodes.wrong_wire(node, name, wire) {
            return Err(fault(&full, what));
        }

        let (thread, gives) = self.output(scope, wire)?;

        Ok(self.widened(thread, gives, socket.takes))
    }

    pub fn socket_settled(
        &mut self,
        scope: &Rc<Scope<'a>>,
        (id, node): (&'a Id, &'a Node),
        (name, by): (&str, Settled),
    ) -> Fallible<Thread> {
        let thread = self.socket(scope, (id, node), name)?;

        if self.settled(thread) <= by {
            return Ok(thread);
        }

        let socket = name.to_owned();

        Err(fault(
            &scope.full(id),
            if by == Settled::ForAll {
                What::IsTheSameForAll { socket }
            } else {
                What::IsSettledAtItsBirth { socket }
            },
        ))
    }

    pub fn same_for_all(
        &mut self,
        scope: &Rc<Scope<'a>>,
        node: (&'a Id, &'a Node),
        name: &str,
    ) -> Fallible<Vec3> {
        let thread = self.socket_settled(scope, node, (name, Settled::ForAll))?;

        Ok(match thread {
            Thread::Held(three) => three,
            Thread::Own(_) | Thread::Step(_) => Vec3::ZERO,
        })
    }

    pub fn output(&mut self, scope: &Rc<Scope<'a>>, wire: &Wire) -> Fallible<(Thread, Carries)> {
        let around = || Fault {
            at: scope.path.clone(),
            what: What::NoSuchNode {
                socket: VALUE.to_owned(),
                from: wire.from.clone(),
            },
        };
        let (id, node) = scope.at_the_wire(wire).ok_or_else(around)?;

        let output = node.output(wire.gives.as_deref()).ok_or_else(around)?;

        let full = scope.full(id);
        let key = (full.clone(), output.name.to_string());

        if let Some(known) = self.known.get(&key) {
            return Ok(*known);
        }

        if self.under_way.len() == MOST_ONE_AFTER_ANOTHER {
            return Err(fault(
                &full,
                What::GoesOnTooLong {
                    most: MOST_ONE_AFTER_ANOTHER,
                },
            ));
        }

        if !self.under_way.insert(full.clone()) {
            return Err(fault(&full, What::LeadsBackToItself));
        }

        let thread = self.worked(scope, (id, node), &output.name);

        self.under_way.remove(&full);

        let thread = thread?;

        self.known.insert(key, (thread, output.gives));

        Ok((thread, output.gives))
    }

    fn of_a_value(&self, full: &Id, node: &Node) -> Vec3 {
        let given = self.given.get(full.as_str()).filter(|_| node.is_offered());

        match (node.is, given) {
            (Sort::Number, given) => {
                let number = match given {
                    Some(Value::Number(number)) => {
                        let [least, most] = [node.number("least"), node.number("most")];

                        number.max(least).min(most)
                    }

                    _ => node.number(USUAL),
                };

                Vec3::splat(number as f32)
            }

            (Sort::Switch, given) => {
                let is_on = match given {
                    Some(Value::Flag(flag)) => *flag,
                    Some(Value::Number(number)) => *number > 0.5,
                    _ => node.flag(USUAL),
                };

                Vec3::splat(f32::from(u8::from(is_on)))
            }

            (_, Some(Value::Three(colour))) => three(*colour).clamp(Vec3::ZERO, Vec3::ONE),

            _ => match node.setting(USUAL).as_deref() {
                Some(Said::Value(Value::Three(colour))) => three(*colour),
                _ => Vec3::ZERO,
            },
        }
    }

    fn worked(
        &mut self,
        scope: &Rc<Scope<'a>>,
        (id, node): (&'a Id, &'a Node),
        gives: &str,
    ) -> Fallible<Thread> {
        let full = scope.full(id);

        macro_rules! at {
            ($socket:expr) => {
                self.socket(scope, (id, node), $socket)?
            };
        }

        Ok(match node.is {
            Sort::Number | Sort::Colour | Sort::Switch => {
                Thread::Held(self.of_a_value(&full, node))
            }

            Sort::Reckon => {
                let [a, b] = [at!("a"), at!("b")];

                self.does(reckons(&node.text(WAY)).unwrap_or(Does::Add), &[a, b])
            }

            Sort::Shaped => {
                let a = at!("a");

                self.does(shapes(&node.text(WAY)).unwrap_or(Does::TurnedOver), &[a])
            }

            Sort::Mix => {
                let from = [at!("a"), at!("b"), at!("share")];

                self.does(Does::Mix, &from)
            }

            Sort::Remap => {
                let [value, from_least, from_most] =
                    [at!(VALUE), at!("from_least"), at!("from_most")];
                let [to_least, to_most] = [at!("to_least"), at!("to_most")];

                let past = self.does(Does::Subtract, &[value, from_least]);
                let wide = self.does(Does::Subtract, &[from_most, from_least]);

                let share = self.does(Does::Divide, &[past, wide]);
                let share = if node.flag("held") {
                    self.does(Does::Held, &[share])
                } else {
                    share
                };

                self.does(Does::Mix, &[to_least, to_most, share])
            }

            Sort::Ramp | Sort::Curve => {
                let at = at!(VALUE);

                self.runs_along(node, at)
            }

            Sort::LifeColours => self.runs_along(node, Thread::Own(Own::Share)),

            Sort::LifeCurve => {
                let times = at!("times");
                let high = self.runs_along(node, Thread::Own(Own::Share));

                if times == Thread::Held(Vec3::ONE) {
                    high
                } else {
                    self.does(Does::Multiply, &[high, times])
                }
            }

            Sort::Apart => {
                let whole = at!(VALUE);

                self.does(
                    match gives {
                        "x" => Does::First,
                        "y" => Does::Second,
                        "z" => Does::Third,
                        _ => Does::Light,
                    },
                    &[whole],
                )
            }

            Sort::Together => {
                let from = [at!("x"), at!("y"), at!("z")];

                self.does(Does::Together, &from)
            }

            Sort::Chance => {
                let [least, most] = [at!("least"), at!("most")];
                let nothing = Thread::Held(Vec3::ZERO);
                let share = self.step(Does::Chance, [nothing; 3], Also::Lane(lane_of(&full)));

                if [least, most] == [Thread::Held(Vec3::ZERO), Thread::Held(Vec3::ONE)] {
                    share
                } else {
                    self.does(Does::Mix, &[least, most, share])
                }
            }

            Sort::Life => Thread::Own(match gives {
                "age" => Own::Age,
                "lasts" => Own::Lasts,
                _ => Own::Share,
            }),

            Sort::Born => Thread::Own(if gives == "turn" {
                Own::Turn
            } else {
                Own::Place
            }),

            Sort::Handed => Thread::Own(match gives {
                "colour" => Own::HandedColour,
                "size" => Own::HandedSize,
                "opacity" => Own::HandedOpacity,
                "nits" => Own::HandedNits,
                "speed" => Own::HandedSpeed,
                _ => Own::HandedShare,
            }),

            Sort::Group => {
                let within = scope.within(id, node);
                let inner = Id::new(gives)
                    .and_then(|gives| node.within.each.get_key_value(&gives))
                    .filter(|(_, node)| node.is == Sort::Gives)
                    .ok_or_else(|| {
                        fault(
                            &full,
                            What::NoSuchOutput {
                                socket: OF.to_owned(),
                                wire: Wire {
                                    from: id.clone(),
                                    gives: Some(gives.to_owned()),
                                },
                            },
                        )
                    })?;

                self.socket(&within, inner, VALUE)?
            }

            Sort::Takes => {
                let (outer, group) = scope
                    .outer
                    .clone()
                    .ok_or_else(|| fault(&full, What::LiesOutsideAGroup))?;

                let group = outer
                    .nodes
                    .each
                    .get_key_value(group)
                    .ok_or_else(|| fault(&full, What::LiesOutsideAGroup))?;

                self.socket(&outer, group, id.as_str())?
            }

            sort => {
                let making = if sort.is_of(Making::Effect) {
                    Making::Material
                } else {
                    Making::Effect
                };

                return Err(fault(&full, What::IsOfAnother(making)));
            }
        })
    }

    fn are_read(&self, gives: &[(Thread, Settled)]) -> Vec<bool> {
        let mut are_read = vec![false; self.raws.len()];
        let mut left: Vec<Thread> = gives.iter().map(|(thread, _)| *thread).collect();

        while let Some(thread) = left.pop() {
            if let Thread::Step(step) = thread
                && !std::mem::replace(&mut are_read[step], true)
            {
                left.extend(self.raws[step].from);
            }
        }

        are_read
    }

    pub fn finished(&self, gives: &[(Thread, Settled)]) -> Option<(Steps, Vec<Operand>)> {
        let are_read = self.are_read(gives);
        let of = |settled: Settled| {
            (0..self.raws.len()).filter({
                let are_read = &are_read;

                move |step| are_read[*step] && self.raws[*step].settled == settled
            })
        };
        let order: Vec<usize> = of(Settled::AtItsBirth)
            .chain(of(Settled::AllAlong))
            .collect();
        let at_its_birth = of(Settled::AtItsBirth).count();

        if order.len() > MOST_STEPS {
            return None;
        }

        let last_read = self.last_read(&order, at_its_birth, gives);
        let mut steps = Steps {
            at_its_birth,
            ..Steps::default()
        };

        let mut kept: BTreeMap<usize, u8> = BTreeMap::new();
        let mut taken = [None::<usize>; MOST_KEPT];

        for (at, step) in order.iter().enumerate() {
            let raw = &self.raws[*step];
            let mut from = raw.from.map(|thread| steps.operand(thread, &kept));

            match raw.also {
                Also::Nothing => {}
                Also::Lane(lane) => from[0] = steps.holds([lane as f32, 0.0, 0.0, 0.0]),
                Also::Stops(stops) => from[1] = steps.holds_stops(&self.stops[stops]),
            }

            for place in &mut taken {
                if place.is_some_and(|until| until <= at) {
                    *place = None;
                }
            }

            let into = taken.iter().position(Option::is_none)?;

            taken[into] = Some(last_read[step]);
            kept.insert(*step, into as u8);
            steps.each.push(Step {
                does: raw.does,
                into: into as u8,
                from,
            });
        }

        let gives = gives
            .iter()
            .map(|(thread, _)| steps.operand(*thread, &kept))
            .collect();

        Some((steps, gives))
    }

    fn last_read(
        &self,
        order: &[usize],
        at_its_birth: usize,
        gives: &[(Thread, Settled)],
    ) -> BTreeMap<usize, usize> {
        let past_all = order.len();
        let mut last_read: BTreeMap<usize, usize> = BTreeMap::new();

        let mut reads = |thread: Thread, at: usize| {
            if let Thread::Step(step) = thread {
                let last = last_read.entry(step).or_insert(at);

                *last = at.max(*last);
            }
        };

        for (at, step) in order.iter().enumerate() {
            for thread in self.raws[*step].from {
                let is_kept_all_along =
                    at >= at_its_birth && self.settled(thread) == Settled::AtItsBirth;

                reads(thread, if is_kept_all_along { past_all } else { at });
            }
        }

        for (thread, settled) in gives {
            reads(
                *thread,
                if *settled == Settled::AllAlong {
                    past_all
                } else {
                    at_its_birth
                },
            );
        }

        last_read
    }
}

trait Holding {
    fn holds(&mut self, held: [f32; 4]) -> Operand;
    fn holds_stops(&mut self, stops: &Stops) -> Operand;
    fn operand(&mut self, thread: Thread, kept: &BTreeMap<usize, u8>) -> Operand;
}

impl Holding for Steps {
    fn holds(&mut self, held: [f32; 4]) -> Operand {
        let is_it = |other: &[f32; 4]| {
            other
                .iter()
                .zip(held)
                .all(|(one, other)| one.to_bits() == other.to_bits())
        };
        let at = self.held.iter().position(is_it).unwrap_or_else(|| {
            self.held.push(held);
            self.held.len() - 1
        });

        Operand::Held(at as u16)
    }

    fn holds_stops(&mut self, stops: &Stops) -> Operand {
        let first = self.held.len();

        self.held.push([
            stops.each.len() as f32,
            f32::from(u8::from(stops.is_eased)),
            0.0,
            0.0,
        ]);
        self.held
            .extend(stops.each.iter().map(|stop| stop.map(|part| part as f32)));

        Operand::Held(first as u16)
    }

    fn operand(&mut self, thread: Thread, kept: &BTreeMap<usize, u8>) -> Operand {
        match thread {
            Thread::Held(three) => self.holds(three.extend(0.0).to_array()),
            Thread::Own(own) => Operand::Own(own),
            Thread::Step(step) => Operand::Kept(kept.get(&step).copied().unwrap_or_default()),
        }
    }
}
