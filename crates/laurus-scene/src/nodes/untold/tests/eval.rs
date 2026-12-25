mod vocabulary;

use std::collections::BTreeMap;

use glam::{Vec2, Vec3};

use crate::nodes::{
    Met, Written,
    untold::{
        shelf::Shelf,
        terms::Ty,
        tree::{Declared, Does, Expr, Function, Of, Said, Stmt, Struct},
    },
};

const SURFACE_FIELDS: [(&str, Option<&str>); 19] = [
    ("colour", None),
    ("metal", None),
    ("roughness", None),
    ("reflectance", None),
    ("occlusion", None),
    ("normal", None),
    ("glow", None),
    ("alpha", None),
    ("letsThrough", None),
    ("sheen", None),
    ("sheenRoughness", Some("sheen")),
    ("seeps", None),
    ("seepsMillimetres", Some("seeps")),
    ("seepsForward", Some("seeps")),
    ("coat", None),
    ("coatRoughness", Some("coat")),
    ("coatNormal", Some("coat")),
    ("grain", None),
    ("grainAlong", Some("grain")),
];

const MOST_ROUNDS: usize = 4096;
const MOST_WITHIN: usize = 64;
const OWN_OPENS: &str = "    struct Own";
const OWN_CLOSES: &str = "    };";

#[derive(Clone, Debug)]
pub enum Held {
    Numbers { of: Vec<f32>, is_whole: bool },
    Record(BTreeMap<String, Held>),
    Place(Box<Met>),
    Picture(String),
    Many(Vec<Held>),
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

fn flag(is_so: bool) -> Held {
    one(f32::from(u8::from(is_so)))
}

fn record<const COUNT: usize>(fields: [(&str, Held); COUNT]) -> Held {
    Held::Record(
        fields
            .into_iter()
            .map(|(name, held)| (name.to_owned(), held))
            .collect(),
    )
}

fn lane_of(letter: char) -> Evaluated<usize> {
    "xyzw"
        .find(letter)
        .or_else(|| "rgba".find(letter))
        .ok_or_else(|| format!("no lane {letter}"))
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

    fn pair(&self) -> Evaluated<Vec2> {
        Ok(self.vector()?.truncate())
    }

    fn field(&self, name: &str) -> Evaluated<&Held> {
        match self {
            Self::Record(fields) => fields.get(name).ok_or_else(|| format!("no {name}")),
            held => Err(format!("{held:?} has no {name}")),
        }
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

enum Flow {
    Falls,
    Breaks,
    Continues,
    Returns(Option<Held>),
}

struct Frame<'a> {
    scopes: Vec<BTreeMap<String, Held>>,
    own: Option<&'a Shelf>,
    within: usize,
}

impl Frame<'_> {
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

pub struct Run {
    shelf: Shelf,
    own: BTreeMap<String, Shelf>,
}

impl Run {
    pub fn of(texts: &[(&str, &str)]) -> Self {
        let mut own = BTreeMap::new();
        let mut lifted = Vec::new();

        for (name, says) in texts {
            lifted.push((*name, lifts_what_is_its_own(says, &mut own)));
        }

        let texts: Vec<(&str, &str)> = lifted
            .iter()
            .map(|(name, says)| (*name, says.as_str()))
            .collect();

        Self {
            shelf: shelf_of(&texts),
            own,
        }
    }

    pub fn evaluator(&self) -> Evaluator<'_> {
        Evaluator {
            shelf: &self.shelf,
            own: &self.own,
        }
    }
}

fn lifts_what_is_its_own(says: &str, own: &mut BTreeMap<String, Shelf>) -> String {
    let mut kept = String::new();
    let mut function = String::new();
    let mut lines = says.lines();

    while let Some(line) = lines.next() {
        if !line.starts_with(' ')
            && let Some((before, _)) = line.split_once('(')
        {
            function = before.rsplit(' ').next().unwrap_or_default().to_owned();
        }

        if line == OWN_OPENS {
            let within: String = lines
                .by_ref()
                .skip(1)
                .take_while(|line| *line != OWN_CLOSES)
                .map(|line| format!("{line}\n").replace("Own.", ""))
                .collect();

            own.insert(function.clone(), shelf_of(&[("own.slang", &within)]));
            continue;
        }

        kept.push_str(&line.replace("Own.", ""));
        kept.push('\n');
    }

    kept
}

fn shelf_of(texts: &[(&str, &str)]) -> Shelf {
    let written: Vec<_> = texts
        .iter()
        .map(|(name, says)| Written { name, says })
        .collect();

    Shelf::read(&written).unwrap_or_else(|why| panic!("{why}: {texts:?}"))
}

pub struct Evaluator<'a> {
    shelf: &'a Shelf,
    own: &'a BTreeMap<String, Shelf>,
}

impl<'a> Evaluator<'a> {
    fn structure(&self, own: Option<&'a Shelf>, name: &str) -> Option<&'a Struct> {
        own.and_then(|own| own.structure(name))
            .or_else(|| self.shelf.structure(name))
    }

    fn unset(&self, own: Option<&'a Shelf>, of: &str, within: usize) -> Evaluated<Held> {
        if within > MOST_WITHIN {
            return Err(format!("{of} holds itself"));
        }

        let ty = Ty::named(of);

        if ty.width().is_some() {
            return widened(one(0.0), &ty);
        }

        match ty {
            Ty::Surface => Ok(vocabulary::surfaced()),
            Ty::Picture => Ok(Held::Picture(String::new())),

            Ty::Struct(name) => {
                let found = self
                    .structure(own, &name)
                    .ok_or_else(|| format!("no {name}"))?;
                let mut fields = BTreeMap::new();

                for field in &found.fields {
                    fields.insert(
                        field.name.to_string(),
                        self.unset(own, &field.of, within + 1)?,
                    );
                }

                Ok(Held::Record(fields))
            }

            Ty::Properties => {
                let found = self.structure(own, "Properties").ok_or("no Properties")?;
                let mut fields = BTreeMap::new();

                for field in &found.fields {
                    fields.insert(
                        field.name.to_string(),
                        self.unset(own, &field.of, within + 1)?,
                    );
                }

                Ok(Held::Record(fields))
            }

            _ => Err(format!("{of} is not run here")),
        }
    }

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

                    "Picture" => {
                        held = Some(Held::Picture(
                            field
                                .name
                                .chars()
                                .filter(char::is_ascii_alphanumeric)
                                .collect::<String>()
                                .to_lowercase(),
                        ));
                    }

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

    fn function(
        &self,
        own: Option<&'a Shelf>,
        name: &str,
        given: &[Held],
    ) -> Option<(&'a Function, Option<&'a Shelf>)> {
        let found = |shelf: &'a Shelf| {
            let many = shelf
                .functions
                .get(name)?
                .iter()
                .map(|at| shelf.function(*at))
                .filter(|function| function.takes.len() == given.len());
            let fits = |function: &&Function| {
                function.takes.iter().zip(given).all(|(parameter, held)| {
                    match (Ty::named(&parameter.of).width(), held) {
                        (Some(wide), Held::Numbers { of, .. }) => usize::from(wide) == of.len(),
                        _ => true,
                    }
                })
            };

            many.clone().find(fits).or_else(|| many.clone().next())
        };

        own.and_then(|shelf| Some((found(shelf)?, Some(shelf))))
            .or_else(|| Some((found(self.shelf)?, self.own.get(name))))
    }

    fn surface(&self, met: &Met) -> Evaluated<Held> {
        let given = [Held::Place(Box::new(*met)), self.properties()?];
        let (function, own) = self
            .function(None, "surfaceAt", &given)
            .ok_or("no surfaceAt")?;
        let mut frame = Frame {
            scopes: vec![BTreeMap::new()],
            own,
            within: 0,
        };

        for (parameter, held) in function.takes.iter().zip(given) {
            frame.declares(&parameter.name, held);
        }

        match self.body(&mut frame, &function.body)? {
            Flow::Returns(Some(surface)) => Ok(surface),
            _ => Err("surfaceAt gives no surface".to_owned()),
        }
    }

    pub fn surface_at(&self, met: &Met) -> Evaluated<[f32; 12]> {
        let surface = self.surface(met)?;
        let of = |name: &str| surface.field(name);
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

    pub fn whole_surface_at(&self, met: &Met) -> Evaluated<Vec<(&'static str, Vec<f32>)>> {
        let surface = self.surface(met)?;
        let mut found = Vec::new();

        for (name, only_with) in SURFACE_FIELDS {
            let is_seen = match only_with {
                Some(with) => surface
                    .field(with)?
                    .numbers()?
                    .iter()
                    .any(|part| *part != 0.0),
                None => true,
            };

            if is_seen {
                found.push((name, surface.field(name)?.numbers()?.to_vec()));
            }
        }

        Ok(found)
    }

    fn runs(
        &self,
        function: &'a Function,
        own: Option<&'a Shelf>,
        given: Vec<Held>,
        within: usize,
    ) -> Evaluated<(Held, Vec<(usize, Held)>)> {
        if within > MOST_WITHIN {
            return Err(format!("{} calls too deep", function.name));
        }

        let mut frame = Frame {
            scopes: vec![BTreeMap::new()],
            own,
            within,
        };

        for (parameter, held) in function.takes.iter().zip(given) {
            let held = widened(held, &Ty::named(&parameter.of))?;

            frame.declares(&parameter.name, held);
        }

        let returned = match self.body(&mut frame, &function.body)? {
            Flow::Returns(Some(returned)) => widened(returned, &Ty::named(&function.gives))?,
            _ if &*function.gives == "void" => one(0.0),
            _ => return Err(format!("{} returns nothing", function.name)),
        };
        let written = function
            .takes
            .iter()
            .enumerate()
            .filter(|(_, parameter)| parameter.is_written)
            .filter_map(|(at, parameter)| Some((at, frame.find(&parameter.name)?.clone())))
            .collect();

        Ok((returned, written))
    }

    fn within(&self, frame: &mut Frame<'a>, body: &[Stmt]) -> Evaluated<Flow> {
        frame.scopes.push(BTreeMap::new());

        let flow = self.body(frame, body);

        frame.scopes.pop();

        flow
    }

    fn body(&self, frame: &mut Frame<'a>, body: &[Stmt]) -> Evaluated<Flow> {
        for stmt in body {
            match self.statement(frame, stmt)? {
                Flow::Falls => {}
                flow => return Ok(flow),
            }
        }

        Ok(Flow::Falls)
    }

    fn declares(&self, frame: &mut Frame<'a>, of: &str, declared: &Declared) -> Evaluated<()> {
        let held = match &declared.begins {
            Some(begins) => widened(self.value(frame, begins)?, &Ty::named(of))?,
            None => self.unset(frame.own, of, 0)?,
        };

        frame.declares(&declared.name, held);

        Ok(())
    }

    fn statement(&self, frame: &mut Frame<'a>, stmt: &Stmt) -> Evaluated<Flow> {
        match &stmt.is {
            Does::Declares { of, each } => {
                for declared in each {
                    self.declares(frame, of, declared)?;
                }
            }

            Does::Assigns { way, into, value } => {
                self.assigns(frame, way, into, value)?;
            }

            Does::Evaluates(expr) => {
                self.value(frame, expr)?;
            }

            Does::Returns(value) => {
                let value = match value {
                    Some(value) => Some(self.value(frame, value)?),
                    None => None,
                };

                return Ok(Flow::Returns(value));
            }

            Does::If {
                when,
                then,
                otherwise,
            } => {
                let taken = if self.value(frame, when)?.first()? != 0.0 {
                    then
                } else {
                    otherwise
                };

                return self.within(frame, taken);
            }

            Does::Block(body) => return self.within(frame, body),

            Does::Loops {
                begins,
                while_,
                steps,
                body,
                checks_after,
            } => {
                frame.scopes.push(BTreeMap::new());

                let flow = self.loops(frame, begins, (while_.as_ref(), *checks_after), steps, body);

                frame.scopes.pop();

                return flow;
            }

            Does::Jumps(jumps) => match &**jumps {
                "break" => return Ok(Flow::Breaks),
                "continue" => return Ok(Flow::Continues),
                other => return Err(format!("{other} is not run here")),
            },

            Does::Unknown => return Err(format!("a statement at {:?} is not read", stmt.span)),
        }

        Ok(Flow::Falls)
    }

    fn loops(
        &self,
        frame: &mut Frame<'a>,
        begins: &[Stmt],
        (while_, checks_after): (Option<&Expr>, bool),
        steps: &[Stmt],
        body: &[Stmt],
    ) -> Evaluated<Flow> {
        for stmt in begins {
            self.statement(frame, stmt)?;
        }

        for round in 0..MOST_ROUNDS {
            if (!checks_after || round > 0)
                && let Some(while_) = while_
                && self.value(frame, while_)?.first()? == 0.0
            {
                return Ok(Flow::Falls);
            }

            match self.within(frame, body)? {
                Flow::Falls | Flow::Continues => {}
                Flow::Breaks => return Ok(Flow::Falls),
                flow @ Flow::Returns(_) => return Ok(flow),
            }

            for stmt in steps {
                self.statement(frame, stmt)?;
            }
        }

        Err("a loop that does not end".to_owned())
    }

    fn assigns(
        &self,
        frame: &mut Frame<'a>,
        way: &str,
        into: &Expr,
        value: &Expr,
    ) -> Evaluated<Held> {
        let value = self.value(frame, value)?;
        let value = if way == "=" {
            value
        } else {
            let current = self.value(frame, into)?;

            self.binary(way.trim_end_matches('='), current, value)?
        };

        self.writes(frame, into, value.clone())?;

        Ok(value)
    }

    fn writes(&self, frame: &mut Frame<'a>, into: &Expr, value: Held) -> Evaluated<()> {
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
                            let lane = lane_of(letter)?;

                            *of.get_mut(lane).ok_or("no such lane")? =
                                given.get(nth).copied().unwrap_or(given[0]);
                        }
                    }

                    Held::Place(met) if &**part == "spot" => {
                        met.spot = value.field("at")?.pair()?;
                    }

                    _ => return Err(format!("{part} is not written here")),
                }

                self.writes(frame, of, base)
            }

            Of::Index(of, at) => {
                let at = self.value(frame, at)?.first()? as usize;
                let mut base = self.value(frame, of)?;

                match &mut base {
                    Held::Numbers { of, .. } => {
                        *of.get_mut(at).ok_or("no such lane")? = value.first()?;
                    }

                    Held::Many(each) => *each.get_mut(at).ok_or("beyond its end")? = value,
                    _ => return Err("written where nothing is counted".to_owned()),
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
            "&&" => each(&pair, |of| {
                f32::from(u8::from(of[0] != 0.0 && of[1] != 0.0))
            })?,
            "||" => each(&pair, |of| {
                f32::from(u8::from(of[0] != 0.0 || of[1] != 0.0))
            })?,
            other => return Err(format!("{other} is not run here")),
        };
        let numbers = held.numbers()?.to_vec();

        Ok(Held::Numbers {
            of: numbers,
            is_whole: is_whole && matches!(way, "+" | "-" | "*" | "/" | "%"),
        })
    }

    fn value(&self, frame: &mut Frame<'a>, expr: &Expr) -> Evaluated<Held> {
        match &expr.is {
            Of::Number {
                value, is_whole, ..
            } => Ok(Held::Numbers {
                of: vec![*value as f32],
                is_whole: *is_whole,
            }),

            Of::Flag(is_so) => Ok(flag(*is_so)),

            Of::Name(name) => {
                if let Some(held) = frame.find(name) {
                    return Ok(held.clone());
                }

                let (shelf, at) = frame
                    .own
                    .and_then(|own| Some((own, *own.constants.get(&**name)?)))
                    .or_else(|| Some((self.shelf, *self.shelf.constants.get(&**name)?)))
                    .ok_or_else(|| format!("{name} is not there"))?;

                let constant = &shelf.pages[at.page].tree.constants[at.nth];
                let held = self.value(frame, &constant.value)?;

                widened(held, &Ty::named(&constant.of))
            }

            Of::Member(of, part) => {
                let base = self.value(frame, of)?;

                vocabulary::part(&base, part)
            }

            Of::Index(of, at) => {
                let base = self.value(frame, of)?;
                let at = self.value(frame, at)?.first()? as usize;

                match base {
                    Held::Numbers { of, is_whole } => Ok(Held::Numbers {
                        of: vec![*of.get(at).ok_or("no such lane")?],
                        is_whole,
                    }),
                    Held::Many(each) => each
                        .get(at)
                        .cloned()
                        .ok_or_else(|| "beyond its end".to_owned()),
                    _ => Err("nothing is counted here".to_owned()),
                }
            }

            Of::Many { each, .. } => Ok(Held::Many(
                each.iter()
                    .map(|one| self.value(frame, one))
                    .collect::<Result<_, _>>()?,
            )),

            Of::Unary(way, of) if &**way == "++" || &**way == "--" => {
                let before = self.value(frame, of)?;
                let after = self.binary(&way[..1], before.clone(), whole(1.0))?;

                self.writes(frame, of, after)?;

                if expr.span.from == of.span.from {
                    Ok(before)
                } else {
                    self.value(frame, of)
                }
            }

            Of::Unary(way, of) => {
                let held = self.value(frame, of)?;

                match &**way {
                    "-" => {
                        let is_whole = held.is_whole();
                        let of = each(&[held], |of| -of[0])?.numbers()?.to_vec();

                        Ok(Held::Numbers { of, is_whole })
                    }

                    "!" => each(&[held], |of| f32::from(u8::from(of[0] == 0.0))),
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

                if let (true, Held::Numbers { of, .. }) = (matches!(&**way, "&&" | "||"), &left)
                    && of.len() == 1
                    && (of[0] != 0.0) == (&**way == "||")
                {
                    return Ok(flag(&**way == "||"));
                }

                let right = self.value(frame, right)?;

                self.binary(way, left, right)
            }

            Of::Choice(when, then, otherwise) => {
                let when = self.value(frame, when)?;

                if when.numbers()?.len() > 1 {
                    let then = self.value(frame, then)?;
                    let otherwise = self.value(frame, otherwise)?;

                    return each(&[when, then, otherwise], |of| {
                        if of[0] != 0.0 { of[1] } else { of[2] }
                    });
                }

                let taken = if when.first()? != 0.0 {
                    then
                } else {
                    otherwise
                };

                self.value(frame, taken)
            }

            Of::Assigns(way, into, value) => self.assigns(frame, way, into, value),
            Of::Call(called, arguments) => self.call(frame, called, arguments),
        }
    }

    fn call(&self, frame: &mut Frame<'a>, called: &Expr, arguments: &[Expr]) -> Evaluated<Held> {
        let receiver = match &called.is {
            Of::Member(of, method) => Some((self.value(frame, of)?, method)),
            _ => None,
        };
        let given: Vec<Held> = arguments
            .iter()
            .map(|argument| self.value(frame, argument))
            .collect::<Result<_, _>>()?;

        if let Some((receiver, method)) = receiver {
            return vocabulary::method(&receiver, method, &given);
        }

        let Of::Name(name) = &called.is else {
            return Err("what is called is not run here".to_owned());
        };

        if let Some((function, own)) = self.function(frame.own, name, &given) {
            let (returned, written) = self.runs(function, own, given, frame.within + 1)?;

            for (at, held) in written {
                self.writes(frame, &arguments[at], held)?;
            }

            return Ok(returned);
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

        vocabulary::call(name, &given)
    }
}
