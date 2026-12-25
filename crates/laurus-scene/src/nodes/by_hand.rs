use std::{
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};

use glam::{Vec2, Vec3};
use laurus_core::steps::{along, divided};

use super::{
    Carries, EASED, HOLDS, HOLDS_FINISH, HOLDS_RELIEF, Node, Nodes, OF, OPACITY, READS, Said, Sort,
    USUAL, Unwired, VALUE, WAY, Wire,
};
use crate::{
    effect::steps::{reckons, shapes},
    id::Id,
    value::Value,
};

const SHARPLY: f32 = 6.0;
const DEEPEST: usize = 96;

pub type Seen = [f32; 4];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Met {
    pub spot: Vec2,
    pub own: Vec3,
    pub world: Vec3,
    pub normal: Vec3,
    pub from_the_eye: Vec3,
    pub tangent: Vec3,
    pub bitangent: Vec3,
    pub tint: [f32; 4],
    pub seconds: f32,
    pub thing: u32,
    pub across: f32,
    pub steps: [(Vec3, Vec2); 2],
}

pub trait Lent {
    fn read(&self, picture: &Node, at: Vec2) -> Option<Seen>;
    fn shared(&self, name: &str) -> Option<Value>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Untold {
    OnlyTheCardKnows,
    IsWrong,
}

type Fallible<T> = Result<T, Untold>;

#[derive(Clone, Copy, Debug)]
struct Worn {
    colour: Vec3,
    metal: f32,
    roughness: f32,
    reflectance: f32,
    occlusion: f32,
    normal: Vec3,
    glow: Vec3,
    opacity: f32,
}

#[derive(Clone, Debug)]
enum Image {
    Numbers(Rc<Vec<Seen>>),
    Picture(Rc<Node>),
    Surfaces(Rc<Vec<Worn>>),
}

struct Scope<'a> {
    nodes: &'a Nodes,
    path: Option<Id>,
    outer: Option<(&'a Scope<'a>, &'a Id)>,
}

struct Hand<'a> {
    lent: &'a dyn Lent,
    met: Vec<Rc<Vec<Met>>>,
    known: BTreeMap<(usize, Id, String), Image>,
    depth: usize,
}

pub(super) fn scattered(cell: Vec3) -> f32 {
    let at = cell
        .floor()
        .to_array()
        .map(|part| (part as i32).cast_unsigned());
    let mut mixed = at[0]
        .wrapping_mul(0x9e37_79b1)
        .wrapping_add(at[1].wrapping_mul(0x85eb_ca77))
        .wrapping_add(at[2].wrapping_mul(0xc2b2_ae3d));

    mixed = (mixed ^ (mixed >> 15)).wrapping_mul(0x2c1b_3c6d);
    mixed = (mixed ^ (mixed >> 12)).wrapping_mul(0x297a_2d39);
    mixed ^= mixed >> 15;

    (mixed & 0x00ff_ffff) as f32 / 16_777_215.0
}

pub(super) fn lerp(from: f32, to: f32, share: f32) -> f32 {
    from + (to - from) * share
}

pub(super) fn smoothstep(from: f32, to: f32, at: f32) -> f32 {
    let share = ((at - from) / (to - from)).clamp(0.0, 1.0);

    share * share * (3.0 - 2.0 * share)
}

pub(super) fn noise(at: Vec3) -> f32 {
    let first = at.floor();
    let within = at - first;
    let eased = within * within * (Vec3::splat(3.0) - 2.0 * within);
    let corner = |x: f32, y: f32, z: f32| scattered(first + Vec3::new(x, y, z));

    let across = |y: f32, z: f32| lerp(corner(0.0, y, z), corner(1.0, y, z), eased.x);
    let up = |z: f32| lerp(across(0.0, z), across(1.0, z), eased.y);

    lerp(up(0.0), up(1.0), eased.z)
}

pub(super) fn grained(mut at: Vec3, octaves: u32, mut width: f32) -> f32 {
    let mut found = 0.0;
    let mut share = 0.5;
    let mut all = 0.0;

    for _ in 0..octaves.min(8) {
        found += lerp(noise(at), 0.5, smoothstep(0.35, 1.0, width)) * share;
        all += share;
        at = at * 2.03 + 17.17;
        width *= 2.03;
        share *= 0.5;
    }

    if all > 0.0 { found / all } else { 0.0 }
}

pub(super) fn celled(at: Vec3) -> Vec3 {
    let cell = at.floor();
    let mut own = cell;
    let mut nearest = 8.0_f32;
    let mut next = 8.0_f32;

    for z in -1..=1 {
        for y in -1..=1 {
            for x in -1..=1 {
                let other = cell + Vec3::new(x as f32, y as f32, z as f32);
                let stands = other
                    + Vec3::new(
                        scattered(other),
                        scattered(other + 41.0),
                        scattered(other + 83.0),
                    );
                let far = stands.distance(at);

                next = next.min(far.max(nearest));

                if far < nearest {
                    nearest = far;
                    own = other;
                }
            }
        }
    }

    Vec3::new(nearest, next - nearest, scattered(own + 127.0))
}

pub(super) fn ramped(at: f32, is_eased: bool, stops: &[[f64; 4]]) -> Vec3 {
    let stops = stops.iter().map(|stop| stop.map(|part| part as f32));

    along(at, is_eased, stops)
}

fn reckoned(way: &str, one: f32, other: f32) -> f32 {
    reckons(way).map_or(one, |does| does.of_two(one, other))
}

fn shaped(way: &str, one: f32) -> f32 {
    shapes(way).map_or(one, |does| does.of_one(one))
}

const fn seen(three: Vec3) -> Seen {
    [three.x, three.y, three.z, 0.0]
}

fn alone(seen: Seen, many: usize) -> Seen {
    let mut kept = [0.0; 4];

    kept[..many].copy_from_slice(&seen[..many]);

    kept
}

const fn three([x, y, z, _]: Seen) -> Vec3 {
    Vec3::new(x, y, z)
}

const fn widened(seen: Seen, from: Carries, into: Carries) -> Seen {
    let [x, y, ..] = seen;

    match (from, into) {
        (Carries::Number, Carries::Two | Carries::Three | Carries::Colour) => [x, x, x, 0.0],
        (Carries::Spot | Carries::Two, Carries::Two | Carries::Three) => [x, y, 0.0, 0.0],
        _ => seen,
    }
}

impl Scope<'_> {
    fn full(&self, id: &Id) -> Id {
        self.path
            .as_ref()
            .and_then(|path| id.within(path))
            .unwrap_or_else(|| id.clone())
    }
}

impl Met {
    fn plain(&self) -> Worn {
        Worn {
            colour: Vec3::splat(0.5),
            metal: 0.0,
            roughness: 0.6,
            reflectance: 0.04,
            occlusion: 1.0,
            normal: self.normal,
            glow: Vec3::ZERO,
            opacity: 1.0,
        }
    }

    pub(super) fn stepped(&self, side: usize) -> Self {
        let (by, across) = self.steps[side];

        Self {
            own: self.own + by,
            world: self.world + by,
            from_the_eye: self.from_the_eye + by,
            spot: self.spot + across,
            ..*self
        }
    }

    pub(super) fn raised(&self, [here, right, down]: [f32; 3], metres: f32) -> Vec3 {
        let [(rightward, _), (downward, _)] = self.steps;
        let across = downward.cross(self.normal);
        let along = self.normal.cross(rightward);

        let spread = rightward.dot(across);
        let slope = (across * (right - here) + along * (down - here)) * metres * spread.signum();

        (self.normal * spread.abs() - slope)
            .try_normalize()
            .unwrap_or(self.normal)
    }
}

impl Hand<'_> {
    fn numbers(&self, of: usize, each: impl Fn(&Met) -> Seen) -> Image {
        Image::Numbers(Rc::new(self.met[of].iter().map(each).collect()))
    }

    fn own_value(
        &self,
        of: usize,
        node: &Node,
        (name, takes, unwired): (&str, Carries, Unwired),
    ) -> Fallible<Image> {
        let said = match (node.says.get(name), unwired) {
            (Some(Said::Value(Value::Number(number))), _) => {
                Some(([*number as f32, 0.0, 0.0, 0.0], Carries::Number))
            }

            (Some(Said::Two([across, down])), _) => {
                Some(([*across as f32, *down as f32, 0.0, 0.0], Carries::Two))
            }

            (Some(Said::Value(Value::Three(three))), _) => {
                let [x, y, z] = three.map(|part| part as f32);

                Some(([x, y, z, 0.0], Carries::Three))
            }

            (_, Unwired::Own { usual, .. }) => {
                let [x, y, z] = usual.map(|part| part as f32);

                Some(([x, y, z, 0.0], Carries::Three))
            }

            _ => None,
        };

        if let Some((said, from)) = said {
            let said = widened(said, from, takes);

            return Ok(self.numbers(of, |_| said));
        }

        Ok(match unwired {
            Unwired::Spot if takes == Carries::Sides => self.numbers(of, |_| [1.0, 0.0, 0.0, 0.0]),
            Unwired::Spot => self.numbers(of, |met| [met.spot.x, met.spot.y, 0.0, 0.0]),
            Unwired::OwnPlace => self.numbers(of, |met| seen(met.own)),
            Unwired::Normal => self.numbers(of, |met| seen(met.normal)),

            Unwired::PlainSurface => {
                Image::Surfaces(Rc::new(self.met[of].iter().map(Met::plain).collect()))
            }

            Unwired::ItsOwnPicture | Unwired::Own { .. } | Unwired::Plain(_) => {
                return Err(Untold::IsWrong);
            }
        })
    }

    fn socket(
        &mut self,
        of: usize,
        scope: &Scope<'_>,
        (_, node): (&Id, &Node),
        name: &str,
    ) -> Fallible<(Image, Carries)> {
        let socket = node.socket(name).ok_or(Untold::IsWrong)?;

        let Some(wire) = node.wire(name) else {
            let own = self.own_value(of, node, (name, socket.takes, socket.unwired))?;

            return Ok((own, socket.takes));
        };

        if scope.nodes.wrong_wire(node, name, wire).is_some() {
            return Err(Untold::IsWrong);
        }

        let (image, gives) = self.output(of, scope, wire)?;

        Ok(match image {
            Image::Numbers(numbers) if gives != socket.takes && gives.joins(socket.takes) => (
                Image::Numbers(Rc::new(
                    numbers
                        .iter()
                        .map(|one| widened(*one, gives, socket.takes))
                        .collect(),
                )),
                socket.takes,
            ),

            image => (image, gives),
        })
    }

    fn read(
        &mut self,
        of: usize,
        scope: &Scope<'_>,
        node: (&Id, &Node),
        name: &str,
    ) -> Fallible<Rc<Vec<Seen>>> {
        match self.socket(of, scope, node, name)?.0 {
            Image::Numbers(numbers) => Ok(numbers),
            Image::Picture(_) | Image::Surfaces(_) => Err(Untold::IsWrong),
        }
    }

    fn worn(
        &mut self,
        of: usize,
        scope: &Scope<'_>,
        node: (&Id, &Node),
        name: &str,
    ) -> Fallible<Rc<Vec<Worn>>> {
        match self.socket(of, scope, node, name)?.0 {
            Image::Surfaces(surfaces) => Ok(surfaces),
            Image::Picture(_) | Image::Numbers(_) => Err(Untold::IsWrong),
        }
    }

    fn output(&mut self, of: usize, scope: &Scope<'_>, wire: &Wire) -> Fallible<(Image, Carries)> {
        let node = scope.nodes.get(&wire.from).ok_or(Untold::IsWrong)?;
        let output = node.output(wire.gives.as_deref()).ok_or(Untold::IsWrong)?;
        let key = (of, scope.full(&wire.from), output.name.to_string());

        if let Some(known) = self.known.get(&key) {
            return Ok((known.clone(), output.gives));
        }

        if self.depth == DEEPEST {
            return Err(Untold::IsWrong);
        }

        self.depth += 1;

        let image = self
            .works_out_what_it_reads(of, scope, node)
            .and_then(|()| self.worked(of, scope, (&wire.from, node), &output.name));

        self.depth -= 1;

        let image = image?;

        self.known.insert(key, image.clone());

        Ok((image, output.gives))
    }

    fn works_out_what_it_reads(
        &mut self,
        of: usize,
        scope: &Scope<'_>,
        node: &Node,
    ) -> Fallible<()> {
        if matches!(node.is, Sort::Group | Sort::Code) {
            return Ok(());
        }

        for (_, wire) in node.wires() {
            self.output(of, scope, wire)?;
        }

        Ok(())
    }

    fn picture(
        &mut self,
        of: usize,
        scope: &Scope<'_>,
        (id, node): (&Id, &Node),
    ) -> Fallible<Rc<Node>> {
        if node.wire("from").is_none() {
            return Ok(Rc::new(node.clone()));
        }

        match self.socket(of, scope, (id, node), "from")?.0 {
            Image::Picture(picture) => Ok(picture),
            Image::Numbers(_) | Image::Surfaces(_) => Err(Untold::IsWrong),
        }
    }

    fn pictured(
        &mut self,
        of: usize,
        scope: &Scope<'_>,
        (id, node): (&Id, &Node),
        output: &str,
    ) -> Fallible<Image> {
        let picture = self.picture(of, scope, (id, node))?;

        if output == "picture" {
            return Ok(Image::Picture(picture));
        }

        let (laid, by) = self.socket(of, scope, (id, node), "where")?;
        let Image::Numbers(laid) = laid else {
            return Err(Untold::IsWrong);
        };

        let holds = node.text(HOLDS);
        let nothing_there = if holds == HOLDS_RELIEF {
            [0.5, 0.5, 1.0, 1.0]
        } else {
            [1.0; 4]
        };
        let lent = self.lent;

        let read = |at: Vec2| lent.read(&picture, at).unwrap_or(nothing_there);
        let strength = self.read(of, scope, (id, node), "strength")?;

        let numbers = self.met[of]
            .iter()
            .zip(laid.iter())
            .zip(strength.iter())
            .map(|((met, laid), strength)| {
                if by != Carries::Sides {
                    let read = read(Vec2::new(laid[0], laid[1]));

                    return if holds == HOLDS_RELIEF {
                        let slope = (Vec2::new(read[0], read[1]) * 2.0 - Vec2::ONE) * strength[0];
                        let up = (1.0 - slope.length_squared()).max(0.0).sqrt().max(1e-3);

                        seen(
                            (met.tangent * slope.x + met.bitangent * slope.y + met.normal * up)
                                .normalize_or(met.normal),
                        )
                    } else {
                        read
                    };
                }

                let stands = if laid[1] > 0.5 { met.world } else { met.own } * laid[0];
                let faces = met.normal.abs().powf(SHARPLY);
                let shares = faces / faces.element_sum().max(f32::MIN_POSITIVE);

                let sides = [
                    (Vec2::new(stands.z, stands.y), shares.x),
                    (Vec2::new(stands.x, stands.z), shares.y),
                    (Vec2::new(stands.x, stands.y), shares.z),
                ];

                if holds == HOLDS_RELIEF {
                    let [x, y, z] = sides.map(|(at, share)| {
                        let read = read(at);

                        (Vec2::new(read[0], read[1]) * 2.0 - Vec2::ONE)
                            * Vec2::new(1.0, -1.0)
                            * share
                    });

                    let leans = Vec3::new(y.x + z.x, x.y + z.y, x.x + y.y) * strength[0];

                    return seen(
                        (met.normal + leans - met.normal * leans.dot(met.normal))
                            .normalize_or(met.normal),
                    );
                }

                let mut found = [0.0; 4];

                for (at, share) in sides {
                    for (found, read) in found.iter_mut().zip(read(at)) {
                        *found += read * share;
                    }
                }

                found
            })
            .map(|read| match (output, holds.as_str()) {
                ("alpha", _) => [read[3], 0.0, 0.0, 0.0],
                ("colour" | "normal", _) => read,
                ("roughness", HOLDS_FINISH) => [read[1], 0.0, 0.0, 0.0],
                ("green", _) => [read[1], 0.0, 0.0, 0.0],
                ("metal" | "blue", _) => [read[2], 0.0, 0.0, 0.0],
                _ => [read[0], 0.0, 0.0, 0.0],
            })
            .collect();

        Ok(Image::Numbers(Rc::new(numbers)))
    }

    fn width_at(&mut self, of: usize, scope: &Scope<'_>, node: &Node) -> Vec<f32> {
        let goes_by_metres = node
            .wire("where")
            .is_none_or(|wire| super::told::goes_by_metres(scope.nodes, wire));

        self.met[of]
            .iter()
            .map(|met| if goes_by_metres { met.across } else { 0.0 })
            .collect()
    }

    fn worked(
        &mut self,
        of: usize,
        scope: &Scope<'_>,
        (id, node): (&Id, &Node),
        output: &str,
    ) -> Fallible<Image> {
        macro_rules! read {
            ($socket:expr) => {
                self.read(of, scope, (id, node), $socket)?
            };
        }

        let each = |numbers: Vec<Seen>| Ok(Image::Numbers(Rc::new(numbers)));
        let one = |number: f32| [number, 0.0, 0.0, 0.0];
        let whole = self.met[of].len();

        match node.is {
            Sort::Number => {
                let number = node.number(USUAL) as f32;

                each(vec![one(number); whole])
            }

            Sort::Switch => each(vec![one(f32::from(u8::from(node.flag(USUAL)))); whole]),

            Sort::Colour => match node.setting(USUAL).as_deref() {
                Some(Said::Value(Value::Three(colour))) => {
                    each(vec![
                        seen(Vec3::from_array(colour.map(|part| part as f32)));
                        whole
                    ])
                }

                _ => Err(Untold::IsWrong),
            },

            Sort::Shared => {
                let shared = self.lent.shared(&node.text(READS));

                let shown = match (node.works_on(), shared.ok_or(Untold::IsWrong)?) {
                    (Carries::Number, Value::Number(number)) => one(number as f32),
                    (Carries::Switch, Value::Flag(is_on)) => one(f32::from(u8::from(is_on))),

                    (Carries::Colour, Value::Three(colour)) => {
                        seen(Vec3::from_array(colour.map(|part| part as f32)))
                    }

                    _ => return Err(Untold::IsWrong),
                };

                each(vec![shown; whole])
            }

            Sort::Picture => self.pictured(of, scope, (id, node), output),
            Sort::Spot => Ok(self.numbers(of, |met| [met.spot.x, met.spot.y, 0.0, 0.0])),

            Sort::Tiled => {
                let [spot, across, down, turned, moved] = [
                    read!("where"),
                    read!("across"),
                    read!("down"),
                    read!("turned"),
                    read!("moved"),
                ];

                each(
                    (0..whole)
                        .map(|at| {
                            let (sine, cosine) = turned[at][0].to_radians().sin_cos();
                            let [x, y, ..] = spot[at];

                            [
                                (cosine * x - sine * y) * across[at][0] + moved[at][0],
                                (sine * x + cosine * y) * down[at][0] + moved[at][1],
                                0.0,
                                0.0,
                            ]
                        })
                        .collect(),
                )
            }

            Sort::Sides => {
                let repeats = read!("repeats");
                let is_of_the_world = f32::from(u8::from(node.text(OF) == "world"));

                each(
                    repeats
                        .iter()
                        .map(|repeats| [repeats[0], is_of_the_world, 0.0, 0.0])
                        .collect(),
                )
            }

            Sort::Place => Ok(self.numbers(of, |met| match output {
                "own" => seen(met.own),
                "varied" => seen(met.own + (met.thing % 97) as f32 * 1.7),
                "world" => seen(met.world),
                "normal" | "own_normal" => seen(met.normal),
                "across" => one(met.across),
                _ => one(scattered(Vec3::new((met.thing % 8191) as f32, 7.0, 3.0))),
            })),

            Sort::Facing => {
                let [normal, sharpness] = [read!("normal"), read!("sharpness")];
                let is_the_edge = output == "edge";

                each(
                    self.met[of]
                        .iter()
                        .enumerate()
                        .map(|(at, met)| {
                            let faces = three(normal[at])
                                .dot(met.from_the_eye.normalize_or_zero())
                                .abs()
                                .min(1.0);

                            one(if is_the_edge {
                                (1.0 - faces).powf(sharpness[at][0].max(0.0))
                            } else {
                                faces
                            })
                        })
                        .collect(),
                )
            }

            Sort::Tint => Ok(self.numbers(of, |met| match output {
                "alpha" => one(met.tint[3]),
                _ => met.tint,
            })),

            Sort::Seconds => {
                let rate = read!("rate");

                each(
                    self.met[of]
                        .iter()
                        .zip(rate.iter())
                        .map(|(met, rate)| one(met.seconds * rate[0]))
                        .collect(),
                )
            }

            Sort::Reckon => {
                let [a, b] = [read!("a"), read!("b")];
                let way = node.text(WAY);

                each(
                    a.iter()
                        .zip(b.iter())
                        .map(|(a, b)| std::array::from_fn(|part| reckoned(&way, a[part], b[part])))
                        .collect(),
                )
            }

            Sort::Shaped => {
                let a = read!("a");
                let way = node.text(WAY);

                each(a.iter().map(|a| a.map(|part| shaped(&way, part))).collect())
            }

            Sort::Mix => {
                let [a, b, share] = [read!("a"), read!("b"), read!("share")];

                each(
                    (0..whole)
                        .map(|at| {
                            std::array::from_fn(|part| lerp(a[at][part], b[at][part], share[at][0]))
                        })
                        .collect(),
                )
            }

            Sort::Remap => {
                let value = read!(VALUE);
                let [from, to] = [
                    [read!("from_least"), read!("from_most")],
                    [read!("to_least"), read!("to_most")],
                ];
                let is_held = node.flag("held");

                each(
                    (0..whole)
                        .map(|at| {
                            let share = divided(
                                value[at][0] - from[0][at][0],
                                from[1][at][0] - from[0][at][0],
                            );
                            let share = if is_held {
                                share.clamp(0.0, 1.0)
                            } else {
                                share
                            };

                            one(lerp(to[0][at][0], to[1][at][0], share))
                        })
                        .collect(),
                )
            }

            Sort::Ramp | Sort::Curve => {
                let value = read!(VALUE);
                let stops = node.stops();
                let is_eased = node.flag(EASED);

                each(
                    value
                        .iter()
                        .map(|value| seen(ramped(value[0], is_eased, &stops)))
                        .collect(),
                )
            }

            Sort::Apart => {
                let value = read!(VALUE);

                each(
                    value
                        .iter()
                        .map(|value| {
                            one(match output {
                                "x" => value[0],
                                "y" => value[1],
                                "z" => value[2],
                                _ => three(*value).dot(Vec3::new(0.2126, 0.7152, 0.0722)),
                            })
                        })
                        .collect(),
                )
            }

            Sort::Together => {
                let [x, y, z] = [read!("x"), read!("y"), read!("z")];

                each(
                    (0..whole)
                        .map(|at| [x[at][0], y[at][0], z[at][0], 0.0])
                        .collect(),
                )
            }

            Sort::Noise => {
                let [place, scale] = [read!("where"), read!("scale")];
                let width = self.width_at(of, scope, node);
                let octaves = node.number("detail") as u32;

                each(
                    (0..whole)
                        .map(|at| {
                            let scale = scale[at][0];

                            one(grained(
                                three(place[at]) * scale,
                                octaves,
                                width[at] * scale,
                            ))
                        })
                        .collect(),
                )
            }

            Sort::Cells => {
                let [place, scale] = [read!("where"), read!("scale")];

                each(
                    (0..whole)
                        .map(|at| {
                            let cell = celled(three(place[at]) * scale[at][0]);

                            one(match output {
                                "middle" => cell.x,
                                "edge" => cell.y,
                                _ => cell.z,
                            })
                        })
                        .collect(),
                )
            }

            Sort::Relief => {
                let here = read!("height");
                let deep = read!("deep");
                let mut beside = Vec::new();

                for side in 0..2 {
                    let stepped = self.met[of].iter().map(|met| met.stepped(side)).collect();
                    let there = self.met.len();

                    self.met.push(Rc::new(stepped));

                    let rises = self.read(there, scope, (id, node), "height");

                    self.known.retain(|(met, ..), _| *met != there);
                    self.met.truncate(there);
                    beside.push(rises?);
                }

                each(
                    self.met[of]
                        .iter()
                        .enumerate()
                        .map(|(at, met)| {
                            let heights = [here[at][0], beside[0][at][0], beside[1][at][0]];

                            seen(met.raised(heights, deep[at][0]))
                        })
                        .collect(),
                )
            }

            Sort::Surface => {
                let [colour, metal, roughness, reflectance] = [
                    read!("colour"),
                    read!("metal"),
                    read!("roughness"),
                    read!("reflectance"),
                ];
                let [occlusion, normal, glow, nits, opacity] = [
                    read!("occlusion"),
                    read!("normal"),
                    read!("glow"),
                    read!("nits"),
                    read!(OPACITY),
                ];

                Ok(Image::Surfaces(Rc::new(
                    (0..whole)
                        .map(|at| Worn {
                            colour: three(colour[at]),
                            metal: metal[at][0],
                            roughness: roughness[at][0],
                            reflectance: reflectance[at][0],
                            occlusion: occlusion[at][0],
                            normal: three(normal[at]),
                            glow: three(glow[at]) * nits[at][0],
                            opacity: opacity[at][0].clamp(0.0, 1.0),
                        })
                        .collect(),
                )))
            }

            Sort::Layer => {
                let under = self.worn(of, scope, (id, node), "under")?;
                let over = self.worn(of, scope, (id, node), "over")?;
                let share = read!("share");

                Ok(Image::Surfaces(Rc::new(
                    (0..whole)
                        .map(|at| {
                            let (under, over) = (under[at], over[at]);
                            let part = share[at][0].clamp(0.0, 1.0);

                            Worn {
                                colour: under.colour.lerp(over.colour, part),
                                metal: lerp(under.metal, over.metal, part),
                                roughness: lerp(under.roughness, over.roughness, part),
                                reflectance: lerp(under.reflectance, over.reflectance, part),
                                occlusion: lerp(under.occlusion, over.occlusion, part),
                                normal: under
                                    .normal
                                    .lerp(over.normal, part)
                                    .normalize_or(under.normal),
                                glow: under.glow.lerp(over.glow, part),
                                opacity: lerp(under.opacity, over.opacity, part),
                            }
                        })
                        .collect(),
                )))
            }

            Sort::Group => {
                let inner = Id::new(output).ok_or(Untold::IsWrong)?;
                let gives = node.within.get(&inner).ok_or(Untold::IsWrong)?;
                let within = Scope {
                    nodes: &node.within,
                    path: Some(scope.full(id)),
                    outer: Some((scope, id)),
                };

                self.socket(of, &within, (&inner, gives), VALUE)
                    .map(|(image, _)| image)
            }

            Sort::Takes => {
                let (outer, group) = scope.outer.ok_or(Untold::IsWrong)?;

                let node = outer.nodes.get(group).ok_or(Untold::IsWrong)?;

                self.socket(of, outer, (group, node), id.as_str())
                    .map(|(image, _)| image)
            }

            Sort::Code => Err(Untold::OnlyTheCardKnows),
            _ => Err(Untold::IsWrong),
        }
    }
}

pub fn seen_by_hand(
    nodes: &Nodes,
    (path, wire): (&[Id], &Wire),
    met: Vec<Met>,
    lent: &dyn Lent,
) -> Result<(Vec<Seen>, Carries), Untold> {
    fn within<T>(
        scope: &Scope<'_>,
        path: &[Id],
        does: &mut dyn FnMut(&Scope<'_>) -> Fallible<T>,
    ) -> Fallible<T> {
        let Some((id, deeper)) = path.split_first() else {
            return does(scope);
        };
        let node = scope.nodes.get(id).ok_or(Untold::IsWrong)?;

        within(
            &Scope {
                nodes: &node.within,
                path: Some(scope.full(id)),
                outer: Some((scope, id)),
            },
            deeper,
            does,
        )
    }

    let mut hand = Hand {
        lent,
        met: vec![Rc::new(met)],
        known: BTreeMap::new(),
        depth: 0,
    };
    let scope = Scope {
        nodes,
        path: None,
        outer: None,
    };

    let (image, gives) = within(&scope, path, &mut |scope| hand.output(0, scope, wire))?;

    let seen = match image {
        Image::Numbers(numbers) => numbers
            .iter()
            .map(|seen| gives.numbers().map_or(*seen, |many| alone(*seen, many)))
            .collect(),

        Image::Surfaces(surfaces) => surfaces
            .iter()
            .zip(hand.met[0].iter())
            .map(|(worn, met)| {
                let faces = worn
                    .normal
                    .dot(-met.from_the_eye.normalize_or_zero())
                    .max(0.0);
                let lit = worn.colour * worn.occlusion * lerp(0.25, 1.0, faces);

                seen((lit + worn.glow / (Vec3::ONE + worn.glow)) * worn.opacity)
            })
            .collect(),

        Image::Picture(picture) => hand.met[0]
            .iter()
            .map(|met| lent.read(&picture, met.spot).unwrap_or([1.0; 4]))
            .collect(),
    };

    Ok((seen, gives))
}

#[cfg(test)]
pub(super) fn worn_by_hand(
    nodes: &Nodes,
    wire: &Wire,
    met: Vec<Met>,
    lent: &dyn Lent,
) -> Result<Vec<[f32; 12]>, Untold> {
    let mut hand = Hand {
        lent,
        met: vec![Rc::new(met)],
        known: BTreeMap::new(),
        depth: 0,
    };
    let scope = Scope {
        nodes,
        path: None,
        outer: None,
    };

    match hand.output(0, &scope, wire)?.0 {
        Image::Surfaces(surfaces) => Ok(surfaces
            .iter()
            .map(|worn| {
                let [red, green, blue] = worn.colour.to_array();
                let [x, y, z] = worn.normal.to_array();

                [
                    red,
                    green,
                    blue,
                    worn.metal,
                    worn.roughness,
                    worn.reflectance,
                    worn.occlusion,
                    x,
                    y,
                    z,
                    worn.glow.element_sum(),
                    worn.opacity,
                ]
            })
            .collect()),
        Image::Numbers(_) | Image::Picture(_) => Err(Untold::IsWrong),
    }
}

impl Nodes {
    pub fn goes_by_the_shape(&self, wire: &Wire) -> bool {
        let mut left = vec![wire];
        let mut looked_at = BTreeSet::new();

        while let Some(wire) = left.pop() {
            let Some(node) = self
                .get(&wire.from)
                .filter(|_| looked_at.insert(&wire.from))
            else {
                continue;
            };

            let faces = matches!(
                node.is,
                Sort::Facing | Sort::Relief | Sort::Surface | Sort::Layer | Sort::Sides
            ) || node.is == Sort::Place
                || node.is == Sort::Picture && node.text(HOLDS) == HOLDS_RELIEF;

            if faces {
                return true;
            }

            left.extend(node.wires().map(|(_, wire)| wire));
        }

        false
    }
}
