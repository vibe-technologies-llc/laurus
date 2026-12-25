use std::collections::BTreeMap;

use glam::{Vec2, Vec3};

use crate::nodes::{
    Met,
    by_hand::{celled, grained, noise, scattered, smoothstep},
    untold::{
        shelf::Shelf,
        terms::Ty,
        tree::{Does, Expr, Function, Of, Said, Stmt},
    },
};

#[derive(Clone, Debug)]
pub enum Held {
    Numbers { of: Vec<f32>, is_whole: bool },
    Record(BTreeMap<String, Held>),
    Place(Box<Met>),
}

pub type Evaluated<T> = Result<T, String>;

pub fn shared_numbers(name: &str) -> Option<Vec<f32>> {
    match name.trim_matches('"') {
        "team" => Some(vec![0.2, 0.5, 0.9]),
        "rain" => Some(vec![0.4]),
        _ => None,
    }
}

fn float(of: Vec<f32>) -> Held {
    Held::Numbers {
        of,
        is_whole: false,
    }
}

fn one(number: f32) -> Held {
    float(vec![number])
}

fn whole(number: f32) -> Held {
    Held::Numbers {
        of: vec![number],
        is_whole: true,
    }
}

fn three(vector: Vec3) -> Held {
    float(vector.to_array().to_vec())
}

fn two(vector: Vec2) -> Held {
    float(vector.to_array().to_vec())
}

impl Held {
    fn numbers(&self) -> Evaluated<&[f32]> {
        match self {
            Self::Numbers { of, .. } => Ok(of),
            held => Err(format!("{held:?} is no number")),
        }
    }

    fn first(&self) -> Evaluated<f32> {
        Ok(self.numbers()?[0])
    }

    fn vector(&self) -> Evaluated<Vec3> {
        let numbers = self.numbers()?;
        let at = |part: usize| numbers.get(part).copied().unwrap_or(numbers[0]);

        Ok(Vec3::new(at(0), at(1), at(2)))
    }

    fn is_whole(&self) -> bool {
        matches!(self, Self::Numbers { is_whole: true, .. })
    }
}

fn each(held: &[Held], does: impl Fn(&[f32]) -> f32) -> Evaluated<Held> {
    let lanes: Vec<&[f32]> = held.iter().map(Held::numbers).collect::<Result<_, _>>()?;
    let wide = lanes.iter().map(|lane| lane.len()).max().unwrap_or(1);

    Ok(float(
        (0..wide)
            .map(|at| {
                does(
                    &lanes
                        .iter()
                        .map(|lane| lane.get(at).copied().unwrap_or(lane[0]))
                        .collect::<Vec<_>>(),
                )
            })
            .collect(),
    ))
}

fn surface(met: &Met) -> BTreeMap<String, Held> {
    [
        ("colour", three(Vec3::splat(0.5))),
        ("metal", one(0.0)),
        ("roughness", one(0.6)),
        ("reflectance", one(0.04)),
        ("occlusion", one(1.0)),
        ("normal", three(met.normal)),
        ("glow", three(Vec3::ZERO)),
        ("alpha", one(1.0)),
    ]
    .into_iter()
    .map(|(name, held)| (name.to_owned(), held))
    .collect()
}

fn widened(held: Held, ty: &Ty) -> Evaluated<Held> {
    let Held::Numbers { of, .. } = &held else {
        return Ok(held);
    };
    let Some(width) = ty.width() else {
        return Ok(held);
    };
    let is_whole = matches!(ty, Ty::Int(_) | Ty::Uint(_));
    let width = usize::from(width);

    Ok(Held::Numbers {
        of: (0..width)
            .map(|at| {
                let number = of.get(at).copied().unwrap_or(of[0]);

                if is_whole { number.trunc() } else { number }
            })
            .collect(),
        is_whole,
    })
}

struct Frame {
    scopes: Vec<BTreeMap<String, Held>>,
}

impl Frame {
    fn find(&self, name: &str) -> Option<&Held> {
        self.scopes.iter().rev().find_map(|scope| scope.get(name))
    }

    fn find_mut(&mut self, name: &str) -> Option<&mut Held> {
        self.scopes
            .iter_mut()
            .rev()
            .find_map(|scope| scope.get_mut(name))
    }

    fn declares(&mut self, name: &str, held: Held) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name.to_owned(), held);
        }
    }
}

pub struct Evaluator<'a> {
    pub shelf: &'a Shelf,
}

impl Evaluator<'_> {
    fn properties(&self) -> Evaluated<Held> {
        let mut fields = BTreeMap::new();

        for field in &self
            .shelf
            .structure("Properties")
            .map_or_else(Vec::new, |found| found.fields.clone())
        {
            let mut held = None;

            for attribute in &field.attributes {
                let numbers: Vec<f32> = attribute
                    .says
                    .iter()
                    .filter_map(|said| match said {
                        Said::Number {
                            digits,
                            is_negative,
                        } => digits
                            .trim_end_matches('f')
                            .parse::<f32>()
                            .ok()
                            .map(|number| if *is_negative { -number } else { number }),
                        Said::Words(_) => None,
                    })
                    .collect();

                match &*attribute.name {
                    "Number" | "Switch" => held = Some(one(numbers[0])),
                    "Colour" => held = Some(float(numbers[..3].to_vec())),

                    "Shared" => {
                        held = attribute.says.iter().find_map(|said| match said {
                            Said::Words(words) => shared_numbers(words).map(float),
                            Said::Number { .. } => None,
                        });
                    }

                    _ => {}
                }
            }

            let held = held.ok_or_else(|| format!("{} says no usual value", field.name))?;

            fields.insert(field.name.to_string(), held);
        }

        Ok(Held::Record(fields))
    }

    fn function(&self, name: &str, many: usize) -> Option<&Function> {
        self.shelf
            .functions
            .get(name)?
            .iter()
            .map(|at| self.shelf.function(*at))
            .find(|function| function.takes.len() == many)
    }

    pub fn surface_at(&self, met: &Met) -> Evaluated<[f32; 12]> {
        let function = self.function("surfaceAt", 2).ok_or("no surfaceAt")?;
        let given = vec![Held::Place(Box::new(*met)), self.properties()?];

        let Held::Record(surface) = self.runs(function, given)? else {
            return Err("surfaceAt gives no surface".to_owned());
        };
        let of = |name: &str| surface.get(name).ok_or_else(|| format!("no {name}"));
        let colour = of("colour")?.vector()?;
        let normal = of("normal")?.vector()?;

        Ok([
            colour.x,
            colour.y,
            colour.z,
            of("metal")?.first()?,
            of("roughness")?.first()?,
            of("reflectance")?.first()?,
            of("occlusion")?.first()?,
            normal.x,
            normal.y,
            normal.z,
            of("glow")?.vector()?.element_sum(),
            of("alpha")?.first()?.clamp(0.0, 1.0),
        ])
    }

    fn runs(&self, function: &Function, given: Vec<Held>) -> Evaluated<Held> {
        let mut frame = Frame {
            scopes: vec![BTreeMap::new()],
        };

        for (parameter, held) in function.takes.iter().zip(given) {
            let held = widened(held, &Ty::named(&parameter.of))?;

            frame.declares(&parameter.name, held);
        }

        let returned = self
            .body(&mut frame, &function.body)?
            .ok_or("returns nothing")?;

        widened(returned, &Ty::named(&function.gives))
    }

    fn body(&self, frame: &mut Frame, body: &[Stmt]) -> Evaluated<Option<Held>> {
        for stmt in body {
            match &stmt.is {
                Does::Declares { of, each } => {
                    for declared in each {
                        let ty = Ty::named(of);
                        let held = match &declared.begins {
                            Some(begins) => widened(self.value(frame, begins)?, &ty)?,
                            None => one(0.0),
                        };

                        frame.declares(&declared.name, held);
                    }
                }

                Does::Assigns { way, into, value } => {
                    let value = self.value(frame, value)?;
                    let value = if &**way == "=" {
                        value
                    } else {
                        let current = self.value(frame, into)?;

                        self.binary(way.trim_end_matches('='), current, value)?
                    };

                    self.writes(frame, into, value)?;
                }

                Does::Returns(Some(value)) => return Ok(Some(self.value(frame, value)?)),

                Does::If {
                    when,
                    then,
                    otherwise,
                } => {
                    let taken = if self.value(frame, when)?.first()? > 0.5 {
                        then
                    } else {
                        otherwise
                    };

                    frame.scopes.push(BTreeMap::new());

                    let returned = self.body(frame, taken)?;

                    frame.scopes.pop();

                    if returned.is_some() {
                        return Ok(returned);
                    }
                }

                other => return Err(format!("{other:?} is not run here")),
            }
        }

        Ok(None)
    }

    fn writes(&self, frame: &mut Frame, into: &Expr, value: Held) -> Evaluated<()> {
        match &into.is {
            Of::Name(name) => {
                let current = frame.find_mut(name).ok_or("writes what is not there")?;

                *current = match current {
                    Held::Numbers { of, is_whole } => {
                        let ty = if *is_whole {
                            Ty::Int(of.len() as u8)
                        } else {
                            Ty::Float(of.len() as u8)
                        };

                        widened(value, &ty)?
                    }

                    _ => value,
                };

                Ok(())
            }

            Of::Member(of, part) => {
                let mut base = self.value(frame, of)?;

                match &mut base {
                    Held::Record(fields) => {
                        let value = match fields.get(&**part) {
                            Some(Held::Numbers { of, .. }) => {
                                widened(value, &Ty::Float(of.len() as u8))?
                            }

                            _ => value,
                        };

                        fields.insert(part.to_string(), value);
                    }

                    Held::Numbers { of, .. } => {
                        let given = value.numbers()?;

                        for (nth, letter) in part.chars().enumerate() {
                            let lane = "xyzw".find(letter).or_else(|| "rgba".find(letter));
                            let lane = lane.ok_or("no such lane")?;

                            of[lane] = given.get(nth).copied().unwrap_or(given[0]);
                        }
                    }

                    Held::Place(_) => return Err("a place is not written".to_owned()),
                }

                self.writes(frame, of, base)
            }

            _ => Err("writes into what is not run here".to_owned()),
        }
    }

    fn binary(&self, way: &str, a: Held, b: Held) -> Evaluated<Held> {
        let is_whole = a.is_whole() && b.is_whole();
        let pair = [a, b];

        let held = match way {
            "+" => each(&pair, |of| of[0] + of[1])?,
            "-" => each(&pair, |of| of[0] - of[1])?,
            "*" => each(&pair, |of| of[0] * of[1])?,
            "/" => each(&pair, |of| {
                let found = of[0] / of[1];

                if is_whole { found.trunc() } else { found }
            })?,
            "%" => each(&pair, |of| of[0] % of[1])?,
            "==" => each(&pair, |of| f32::from(u8::from(of[0] == of[1])))?,
            "!=" => each(&pair, |of| f32::from(u8::from(of[0] != of[1])))?,
            "<" => each(&pair, |of| f32::from(u8::from(of[0] < of[1])))?,
            ">" => each(&pair, |of| f32::from(u8::from(of[0] > of[1])))?,
            "<=" => each(&pair, |of| f32::from(u8::from(of[0] <= of[1])))?,
            ">=" => each(&pair, |of| f32::from(u8::from(of[0] >= of[1])))?,
            "&&" => each(&pair, |of| f32::from(u8::from(of[0] > 0.5 && of[1] > 0.5)))?,
            "||" => each(&pair, |of| f32::from(u8::from(of[0] > 0.5 || of[1] > 0.5)))?,
            other => return Err(format!("{other} is not run here")),
        };
        let numbers = held.numbers()?.to_vec();

        Ok(Held::Numbers {
            of: numbers,
            is_whole: is_whole && matches!(way, "+" | "-" | "*" | "/" | "%"),
        })
    }

    fn value(&self, frame: &mut Frame, expr: &Expr) -> Evaluated<Held> {
        match &expr.is {
            Of::Number {
                value, is_whole, ..
            } => Ok(Held::Numbers {
                of: vec![*value as f32],
                is_whole: *is_whole,
            }),

            Of::Flag(flag) => Ok(one(f32::from(u8::from(*flag)))),

            Of::Name(name) => {
                if let Some(held) = frame.find(name) {
                    return Ok(held.clone());
                }

                let at = self
                    .shelf
                    .constants
                    .get(&**name)
                    .ok_or_else(|| format!("{name} is not there"))?;
                let constant = &self.shelf.pages[at.page].tree.constants[at.nth];
                let held = self.value(frame, &constant.value)?;

                widened(held, &Ty::named(&constant.of))
            }

            Of::Member(of, part) => {
                let base = self.value(frame, of)?;

                self.part(&base, part)
            }

            Of::Unary(way, of) => {
                let held = self.value(frame, of)?;

                match &**way {
                    "-" => {
                        let is_whole = held.is_whole();
                        let of = each(&[held], |of| -of[0])?.numbers()?.to_vec();

                        Ok(Held::Numbers { of, is_whole })
                    }

                    "!" => each(&[held], |of| f32::from(u8::from(of[0] <= 0.5))),
                    "+" => Ok(held),
                    other => Err(format!("{other} is not run here")),
                }
            }

            Of::Cast(of, value) => {
                let held = self.value(frame, value)?;

                widened(held, &Ty::named(of))
            }

            Of::Binary(way, left, right) => {
                let left = self.value(frame, left)?;
                let right = self.value(frame, right)?;

                self.binary(way, left, right)
            }

            Of::Choice(when, then, otherwise) => {
                let taken = if self.value(frame, when)?.first()? > 0.5 {
                    then
                } else {
                    otherwise
                };

                self.value(frame, taken)
            }

            Of::Call(called, arguments) => self.call(frame, called, arguments),

            other => Err(format!("{other:?} is not run here")),
        }
    }

    fn part(&self, base: &Held, part: &str) -> Evaluated<Held> {
        match base {
            Held::Record(fields) => fields
                .get(part)
                .cloned()
                .ok_or_else(|| format!("no {part}")),

            Held::Place(met) => Ok(match part {
                "spot" => Held::Record(BTreeMap::from([("at".to_owned(), two(met.spot))])),
                "world" => three(met.world),
                "normal" => three(met.normal),
                "fromTheEye" => three(met.from_the_eye),
                "seconds" => one(met.seconds),
                "thing" => whole(met.thing as f32),
                other => return Err(format!("place.{other} is not run here")),
            }),

            Held::Numbers { of, is_whole } => {
                let mut found = Vec::new();

                for letter in part.chars() {
                    let lane = "xyzw".find(letter).or_else(|| "rgba".find(letter));
                    let lane = lane.ok_or("no such lane")?;

                    found.push(of.get(lane).copied().unwrap_or(of[0]));
                }

                Ok(Held::Numbers {
                    of: found,
                    is_whole: *is_whole,
                })
            }
        }
    }

    fn call(&self, frame: &mut Frame, called: &Expr, arguments: &[Expr]) -> Evaluated<Held> {
        if let Of::Member(of, method) = &called.is {
            let Held::Place(met) = self.value(frame, of)? else {
                return Err(format!("{method} of what is no place"));
            };

            return match (&**method, arguments) {
                ("own", []) => Ok(three(met.own)),
                ("varied", []) => Ok(three(met.own + (met.thing % 97) as f32 * 1.7)),
                ("metresAcross", []) => Ok(one(met.across)),
                ("chance", []) => Ok(one(scattered(Vec3::new(
                    (met.thing % 8191) as f32,
                    7.0,
                    3.0,
                )))),

                ("stepped", [side]) => {
                    let side = self.value(frame, side)?.first()? as usize;

                    Ok(Held::Place(Box::new(met.stepped(side))))
                }

                ("raisedBy", [here, right, down, deep]) => {
                    let mut number = |expr| self.value(frame, expr)?.first();

                    let heights = [number(here)?, number(right)?, number(down)?];

                    Ok(three(met.raised(heights, number(deep)?)))
                }

                ("tint", []) => Ok(float(met.tint.to_vec())),
                (other, _) => Err(format!("place.{other}() is not run here")),
            };
        }

        let Of::Name(name) = &called.is else {
            return Err("what is called is not run here".to_owned());
        };
        let given: Vec<Held> = arguments
            .iter()
            .map(|argument| self.value(frame, argument))
            .collect::<Result<_, _>>()?;

        if let Some(function) = self.function(name, given.len()) {
            return self.runs(function, given);
        }

        let ty = Ty::named(name);

        if ty.width().is_some() {
            let numbers: Vec<f32> = given
                .iter()
                .map(Held::numbers)
                .collect::<Result<Vec<_>, _>>()?
                .concat();

            return widened(float(numbers), &ty);
        }

        let at = |nth: usize| given[nth].first();

        match (&**name, given.len()) {
            ("Surface", 1) => match &given[0] {
                Held::Place(met) => Ok(Held::Record(surface(met))),
                _ => Err("a surface of no place".to_owned()),
            },
            ("abs", 1) => each(&given, |of| of[0].abs()),
            ("saturate", 1) => each(&given, |of| of[0].clamp(0.0, 1.0)),
            ("floor", 1) => each(&given, |of| of[0].floor()),
            ("ceil", 1) => each(&given, |of| of[0].ceil()),
            ("frac", 1) => each(&given, |of| of[0] - of[0].floor()),
            ("sin", 1) => each(&given, |of| of[0].sin()),
            ("cos", 1) => each(&given, |of| of[0].cos()),
            ("sqrt", 1) => each(&given, |of| of[0].sqrt()),
            ("min", 2) => each(&given, |of| of[0].min(of[1])),
            ("max", 2) => each(&given, |of| of[0].max(of[1])),
            ("pow", 2) => each(&given, |of| of[0].powf(of[1])),
            ("step", 2) => each(&given, |of| f32::from(u8::from(of[1] >= of[0]))),
            ("fmod", 2) => each(&given, |of| of[0] % of[1]),
            ("clamp", 3) => each(&given, |of| of[0].max(of[1]).min(of[2])),
            ("lerp", 3) => each(&given, |of| of[0] + (of[1] - of[0]) * of[2]),
            ("smoothstep", 3) => each(&given, |of| smoothstep(of[0], of[1], of[2])),
            ("length", 1) => Ok(one(given[0]
                .numbers()?
                .iter()
                .map(|part| part * part)
                .sum::<f32>()
                .sqrt())),
            ("dot", 2) => Ok(one(given[0]
                .numbers()?
                .iter()
                .zip(given[1].numbers()?)
                .map(|(a, b)| a * b)
                .sum())),
            ("normalize", 1) => Ok(three(given[0].vector()?.normalize_or_zero())),
            ("scattered", 1) => Ok(one(scattered(given[0].vector()?))),
            ("noise", 1) => Ok(one(noise(given[0].vector()?))),
            ("rough", 2) => Ok(one(grained(given[0].vector()?, at(1)? as u32, 0.0))),
            ("grained", 3) => Ok(one(grained(given[0].vector()?, at(1)? as u32, at(2)?))),
            ("celled", 1) => Ok(three(celled(given[0].vector()?))),
            (other, many) => Err(format!("{other} of {many} is not run here")),
        }
    }
}

pub fn shelf_of(texts: &[(&str, &str)]) -> Shelf {
    let written: Vec<_> = texts
        .iter()
        .map(|(name, says)| crate::nodes::Written { name, says })
        .collect();

    Shelf::read(&written).expect("a text that is read")
}
