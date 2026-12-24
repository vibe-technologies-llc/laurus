use std::{
    collections::{BTreeMap, BTreeSet},
    ops::Range,
};

use laurus_core::MOST_PROPERTIES;

use super::{
    COAT, COAT_NORMAL, COAT_ROUGHNESS, Carries, EASED, FILE, Fault, GIVES, GRAIN, GRAIN_TURNED,
    HINT, HOLDS, HOLDS_CHANNELS, HOLDS_COLOUR, HOLDS_DATA, HOLDS_FINISH, HOLDS_RELIEF,
    LETS_THROUGH, Making, NOTHING_GOES_THROUGH, Node, Nodes, OF, OPACITY, READS, SEEPS,
    SEEPS_FORWARD, SEEPS_MILLIMETRES, SHEEN, SHEEN_ROUGHNESS, STOPS, Said, Socket, Sort, TEXT,
    USUAL, Unwired, VALUE, WAY, WHOLLY_THERE, What, Wire,
};
use crate::{id::Id, material::Values, value::Value};

pub const MOST_WORDS_HELD: usize = 128;
pub const MOST_ONE_AFTER_ANOTHER: usize = 96;
const HELD: &str = "_held";

pub fn is_held(property: &str) -> bool {
    property.starts_with(HELD)
}
const LANES: [&str; 3] = ["x", "y", "z"];
const HEIGHT: &str = "height";
const RISES: &str = "Rises";
const WORKS: &str = "Works";
const MEANS_SOMETHING_ELSE: [&str; 186] = [
    "abs",
    "alignof",
    "all",
    "any",
    "as",
    "asfloat",
    "asint",
    "asm",
    "assert",
    "associatedtype",
    "asuint",
    "atan2",
    "attribute",
    "auto",
    "bitfield",
    "bool",
    "break",
    "buffer",
    "case",
    "cast",
    "catch",
    "cbuffer",
    "ceil",
    "celled",
    "center",
    "centroid",
    "char",
    "clamp",
    "class",
    "clip",
    "column",
    "compile",
    "const",
    "constexpr",
    "continue",
    "cos",
    "countof",
    "cross",
    "defer",
    "default",
    "degrees",
    "delegate",
    "discard",
    "distance",
    "divided",
    "do",
    "dot",
    "double",
    "dword",
    "dyn",
    "dynamic",
    "each",
    "else",
    "enum",
    "expand",
    "explicit",
    "export",
    "extension",
    "extern",
    "false",
    "final",
    "fixed",
    "flat",
    "float",
    "floor",
    "for",
    "foreach",
    "forward",
    "fract",
    "frac",
    "friend",
    "func",
    "functype",
    "goto",
    "grained",
    "groupshared",
    "half",
    "highp",
    "if",
    "implementing",
    "import",
    "in",
    "include",
    "inline",
    "inout",
    "instance",
    "int",
    "interface",
    "internal",
    "is",
    "laurus",
    "layered",
    "layout",
    "length",
    "lerp",
    "let",
    "line",
    "lineadj",
    "linear",
    "long",
    "lowp",
    "matrix",
    "max",
    "mediump",
    "min",
    "mod",
    "module",
    "modules",
    "mul",
    "my",
    "namespace",
    "new",
    "noise",
    "none",
    "noinline",
    "nointerpolation",
    "noperspective",
    "normalize",
    "nullptr",
    "operator",
    "optional",
    "out",
    "override",
    "packed",
    "packoffset",
    "param",
    "pass",
    "patch",
    "place",
    "point",
    "pow",
    "powered",
    "precise",
    "precision",
    "private",
    "property",
    "protected",
    "public",
    "radians",
    "ramped",
    "read",
    "ref",
    "reflect",
    "register",
    "remainder",
    "remapped",
    "require",
    "resource",
    "return",
    "rough",
    "round",
    "sample",
    "sampler",
    "saturate",
    "scattered",
    "shader",
    "shared",
    "short",
    "sign",
    "sin",
    "sizeof",
    "smooth",
    "smoothstep",
    "some",
    "sqrt",
    "static",
    "step",
    "string",
    "struct",
    "super",
    "surfaced",
    "switch",
    "template",
    "texture",
    "this",
    "throw",
    "triangle",
    "true",
    "typedef",
    "uint",
    "uniform",
    "vector",
    "void",
    "volatile",
    "where",
    "while",
];
const MORE_THAT_MEAN_SOMETHING_ELSE: [&str; 26] = [
    "alias",
    "byte",
    "completed",
    "cast",
    "domain",
    "exp",
    "globallycoherent",
    "input",
    "invariant",
    "log",
    "maxval",
    "nonuniform",
    "output",
    "pixelfragment",
    "row",
    "snorm",
    "tbuffer",
    "technique",
    "throws",
    "triangleadj",
    "try",
    "typealias",
    "typename",
    "unorm",
    "using",
    "var",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum As {
    Read,
    Worn,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Told {
    pub text: String,
    pub values: Values,
    lines: Vec<(Range<u32>, Id)>,
}

type Fallible<T> = Result<T, Fault>;

struct Scope<'a> {
    nodes: &'a Nodes,
    path: Option<Id>,
    outer: Option<(&'a Scope<'a>, &'a Id)>,
}

struct Line {
    says: String,
    of: Id,
}

#[derive(Default)]
struct Frame {
    lines: Vec<Line>,
    done: BTreeSet<Id>,
}

struct Teller {
    told_as: As,
    functions: Vec<Vec<Line>>,
    has_functions: BTreeSet<Id>,
    under_way: Vec<Id>,
    properties: usize,
    words: usize,
    held: Vec<f64>,
    held_as: BTreeMap<(Id, String), Vec<String>>,
}

struct Property {
    said: Vec<String>,
}

pub(super) fn called(id: &Id) -> String {
    let mut name = String::with_capacity(id.as_str().len());
    let mut letters = id.as_str().chars().peekable();

    while let Some(letter) = letters.next() {
        match (letter, letters.peek()) {
            ('-', Some(next)) if next.is_ascii_lowercase() => {
                name.extend(letters.next().map(|next| next.to_ascii_uppercase()));
            }

            ('-' | '/', _) => name.push('_'),
            _ => name.push(letter),
        }
    }

    let means_something_else = [
        &MEANS_SOMETHING_ELSE[..],
        &MORE_THAT_MEAN_SOMETHING_ELSE[..],
    ]
    .iter()
    .any(|words| words.contains(&name.as_str()))
        || is_a_type_of_slang(&name);

    if means_something_else {
        name.push('_');
    }

    name
}

fn is_a_type_of_slang(name: &str) -> bool {
    ["float", "int", "uint", "bool", "half", "double", "min"]
        .iter()
        .any(|scalar| {
            name.strip_prefix(scalar)
                .is_some_and(|rest| rest.starts_with(|first: char| first.is_ascii_digit()))
        })
}

const fn type_of(carries: Carries) -> &'static str {
    match carries {
        Carries::Two => "float2",
        Carries::Three | Carries::Colour => "float3",
        Carries::Switch => "bool",
        Carries::Picture => "Picture",
        Carries::Spot => "Spot",
        Carries::Sides => "Sides",
        Carries::Surface => "Surface",

        Carries::Number
        | Carries::Births
        | Carries::Motion
        | Carries::Look
        | Carries::Strikes
        | Carries::Particles => "float",
    }
}

fn widened(said: String, from: Carries, into: Carries) -> String {
    match (from, into) {
        (Carries::Number, Carries::Two) => format!("float2({said})"),
        (Carries::Number, Carries::Three | Carries::Colour) => format!("float3({said})"),
        (Carries::Two, Carries::Three) => format!("float3({said}, 0.0)"),
        (Carries::Switch, Carries::Number) => format!("({said} ? 1.0 : 0.0)"),
        (Carries::Spot, Carries::Two) => format!("{said}.at"),
        (Carries::Spot, Carries::Three) => format!("float3({said}.at, 0.0)"),
        _ => said,
    }
}

fn literal(number: f64) -> String {
    format!("{:?}", number as f32)
}

fn quoted(hint: &str) -> String {
    hint.chars()
        .map(|letter| match letter {
            '"' => '\'',
            '\\' => '/',
            letter if letter.is_control() => ' ',
            letter => letter,
        })
        .collect()
}

impl Scope<'_> {
    fn full(&self, id: &Id) -> Id {
        self.path
            .as_ref()
            .and_then(|path| id.within(path))
            .unwrap_or_else(|| id.clone())
    }
}

impl Frame {
    fn says(&mut self, of: &Id, says: String) {
        self.lines.push(Line {
            says,
            of: of.clone(),
        });
    }
}

impl Teller {
    fn held_at(&mut self, (of, field): (&Id, &str), numbers: &[f64]) -> Option<Vec<String>> {
        if self.told_as == As::Read {
            return None;
        }

        let known = (of.clone(), field.to_owned());

        if let Some(held) = self.held_as.get(&known) {
            return Some(held.clone());
        }

        let begins = match numbers.len() {
            3 => self.held.len().next_multiple_of(LANES.len()),
            _ => self.held.len(),
        };
        let ends = begins + numbers.len();
        let rows = ends.div_ceil(LANES.len());

        if rows * LANES.len() + self.words > MOST_WORDS_HELD
            || rows + self.properties > MOST_PROPERTIES
        {
            return None;
        }

        self.held.resize(begins, 0.0);
        self.held.extend(numbers);

        let held: Vec<String> = (begins..ends)
            .map(|at| format!("my.{HELD}{}.{}", at / LANES.len(), LANES[at % LANES.len()]))
            .collect();

        self.held_as.insert(known, held.clone());

        Some(held)
    }

    fn number(&mut self, field: (&Id, &str), number: f64) -> String {
        self.held_at(field, &[number])
            .and_then(|held| held.into_iter().next())
            .unwrap_or_else(|| literal(number))
    }

    fn three(&mut self, field: (&Id, &str), three: [f64; 3]) -> String {
        match self.held_at(field, &three) {
            Some(held) => held[0].trim_end_matches(".x").to_owned(),
            None => format!("float3({})", three.map(literal).join(", ")),
        }
    }

    fn own_value(&mut self, (of, node): (&Id, &Node), socket: &Socket) -> Fallible<String> {
        let usual = match socket.unwired {
            Unwired::Own { usual, .. } => usual,

            Unwired::Spot if socket.takes == Carries::Sides => {
                return Ok("place.ofItsOwn(1.0)".to_owned());
            }

            Unwired::Spot => return Ok("place.spot".to_owned()),

            Unwired::OwnPlace if !node.says.contains_key(&*socket.name) => {
                return Ok("place.own()".to_owned());
            }

            Unwired::Normal if !node.says.contains_key(&*socket.name) => {
                return Ok("place.normal".to_owned());
            }

            Unwired::OwnPlace | Unwired::Normal => [0.0; 3],
            Unwired::PlainSurface => return Ok("Surface(place)".to_owned()),

            Unwired::ItsOwnPicture | Unwired::Plain(_) => {
                return Err(Fault {
                    at: Some(of.clone()),
                    what: What::NothingIsWired {
                        socket: socket.name.to_string(),
                    },
                });
            }
        };

        let said = match node.says.get(&*socket.name) {
            Some(Said::Value(Value::Number(number))) => (vec![*number], Carries::Number),

            Some(Said::Two(two)) => (two.to_vec(), Carries::Two),
            Some(Said::Value(Value::Three(three))) => (three.to_vec(), Carries::Three),

            _ if usual[0] == usual[1] && usual[1] == usual[2] => (vec![usual[0]], Carries::Number),
            _ => (usual.to_vec(), Carries::Three),
        };

        if socket.takes == Carries::Switch {
            return Ok((said.0[0] > 0.5).to_string());
        }

        let (numbers, from) = said;
        let from = if from.joins(socket.takes) {
            from
        } else {
            Carries::Number
        };

        Ok(match from {
            Carries::Two => {
                let across = self.number((of, &format!("{}.across", socket.name)), numbers[0]);
                let down = self.number((of, &format!("{}.down", socket.name)), numbers[1]);

                widened(format!("float2({across}, {down})"), from, socket.takes)
            }

            Carries::Three => self.three((of, &socket.name), [numbers[0], numbers[1], numbers[2]]),
            _ => widened(
                self.number((of, &socket.name), numbers[0]),
                from,
                socket.takes,
            ),
        })
    }

    fn socket(
        &mut self,
        frame: &mut Frame,
        scope: &Scope<'_>,
        (id, node): (&Id, &Node),
        name: &str,
    ) -> Fallible<(String, Carries)> {
        let at = |what| Fault {
            at: Some(scope.full(id)),
            what,
        };
        let socket = node.socket(name).ok_or_else(|| {
            at(What::NoSuchSocket {
                socket: name.to_owned(),
            })
        })?;

        let Some(wire) = node.wire(name) else {
            return Ok((
                self.own_value((&scope.full(id), node), &socket)?,
                socket.takes,
            ));
        };

        if let Some(what) = scope.nodes.wrong_wire(node, name, wire) {
            return Err(at(what));
        }

        let (said, gives) = self.output(frame, scope, wire)?;

        Ok(if gives.joins(socket.takes) {
            (widened(said, gives, socket.takes), socket.takes)
        } else {
            (said, gives)
        })
    }

    fn output(
        &mut self,
        frame: &mut Frame,
        scope: &Scope<'_>,
        wire: &Wire,
    ) -> Fallible<(String, Carries)> {
        let id = &wire.from;
        let full = scope.full(id);
        let at = |what| Fault {
            at: Some(full.clone()),
            what,
        };
        let missing = || {
            at(What::NoSuchOutput {
                socket: VALUE.to_owned(),
                wire: wire.clone(),
            })
        };

        let node = scope.nodes.get(id).ok_or_else(missing)?;
        let output = node.output(wire.gives.as_deref()).ok_or_else(missing)?;

        if self.under_way.contains(&full) {
            return Err(at(What::LeadsBackToItself));
        }

        if self.under_way.len() == MOST_ONE_AFTER_ANOTHER {
            return Err(at(What::GoesOnTooLong {
                most: MOST_ONE_AFTER_ANOTHER,
            }));
        }

        self.under_way.push(full.clone());

        let said = match node.is {
            Sort::Group => {
                let within = Scope {
                    nodes: &node.within,
                    path: Some(full.clone()),
                    outer: Some((scope, id)),
                };

                Id::new(&output.name)
                    .and_then(|inner| Some((node.within.get(&inner)?, inner)))
                    .ok_or_else(missing)
                    .and_then(|(gives, inner)| {
                        self.socket(frame, &within, (&inner, gives), VALUE)
                            .map(|(said, _)| said)
                    })
            }

            Sort::Takes => match scope.outer {
                Some((outer, group)) => outer
                    .nodes
                    .get(group)
                    .ok_or_else(missing)
                    .and_then(|node| self.socket(frame, outer, (group, node), id.as_str()))
                    .map(|(said, _)| said),

                None => Err(at(What::LiesOutsideAGroup)),
            },

            _ => self.given(frame, scope, (id, node), &output.name),
        };

        self.under_way.pop();

        Ok((said?, output.gives))
    }

    fn given(
        &mut self,
        frame: &mut Frame,
        scope: &Scope<'_>,
        (id, node): (&Id, &Node),
        output: &str,
    ) -> Fallible<String> {
        let full = scope.full(id);
        let name = called(&full);

        let said_of_the_place = match (node.is, output) {
            (Sort::Number | Sort::Colour | Sort::Switch, _) if node.is_offered() => {
                Some(format!("my.{name}"))
            }

            (Sort::Shared, _) => Some(format!("my.{}", self.declared_as(&full, node))),
            (Sort::Picture, "picture") => Some(self.picture(frame, scope, (id, node))?),
            (Sort::Spot, _) if node.number("set") == 0.0 => Some("place.spot".to_owned()),
            (Sort::Place, "own") => Some("place.own()".to_owned()),
            (Sort::Place, "varied") => Some("place.varied()".to_owned()),
            (Sort::Place, "world") => Some("place.world".to_owned()),
            (Sort::Place, "normal") => Some("place.normal".to_owned()),
            (Sort::Place, "own_normal") => Some("place.ownNormal()".to_owned()),
            (Sort::Place, "across") => Some("place.metresAcross()".to_owned()),
            (Sort::Place, _) => Some("place.chance()".to_owned()),
            _ => None,
        };

        if let Some(said) = said_of_the_place {
            return Ok(said);
        }

        if !frame.done.contains(&full) {
            self.tells_what_it_reads(frame, scope, (id, node))?;

            let (carries, says) = self.line(frame, scope, (id, node))?;

            frame.says(&full, format!("    {carries} {name} = {says};"));

            if node.is == Sort::Surface {
                self.tells_what_most_have_none_of(frame, scope, (id, node))?;
            }

            frame.done.insert(full);
        }

        let part = match (node.is, output) {
            (Sort::Picture, "colour") | (Sort::Tint, "colour") => ".rgb",
            (Sort::Picture | Sort::Tint, "alpha") => ".a",
            (Sort::Picture, "roughness" | "red" | VALUE) => ".r",
            (Sort::Picture, "metal" | "green") => ".g",
            (Sort::Picture, "blue") => ".b",
            (Sort::Facing, "facing") | (Sort::Apart, "x") | (Sort::Cells, "middle") => ".x",
            (Sort::Facing, _) | (Sort::Apart, "y") | (Sort::Cells, "edge") => ".y",
            (Sort::Apart, "z") | (Sort::Cells, _) => ".z",

            (Sort::Apart, _) => {
                return Ok(format!("dot({name}, float3(0.2126, 0.7152, 0.0722))"));
            }

            _ => "",
        };

        Ok(format!("{name}{part}"))
    }

    fn tells_what_most_have_none_of(
        &mut self,
        frame: &mut Frame,
        scope: &Scope<'_>,
        (id, node): (&Id, &Node),
    ) -> Fallible<()> {
        let full = scope.full(id);
        let name = called(&full);

        for (socket, field, usual) in [
            (OPACITY, "alpha", WHOLLY_THERE),
            (LETS_THROUGH, "letsThrough", NOTHING_GOES_THROUGH),
        ] {
            let is_as_usual = match node.says.get(socket) {
                None => true,
                Some(Said::Value(Value::Number(number))) => *number == usual,
                Some(_) => false,
            };

            if is_as_usual {
                continue;
            }

            let (said, _) = self.socket(frame, scope, (id, node), socket)?;

            frame.says(&full, format!("    {name}.{field} = {said};"));
        }

        const THE_SHEEN: &[(&str, &str)] = &[(SHEEN, "sheen"), (SHEEN_ROUGHNESS, "sheenRoughness")];
        const WHAT_SEEPS: &[(&str, &str)] = &[
            (SEEPS, "seeps"),
            (SEEPS_MILLIMETRES, "seepsMillimetres"),
            (SEEPS_FORWARD, "seepsForward"),
        ];
        const THE_COAT: &[(&str, &str)] = &[
            (COAT, "coat"),
            (COAT_ROUGHNESS, "coatRoughness"),
            (COAT_NORMAL, "coatNormal"),
        ];
        const THE_GRAIN: &[(&str, &str)] = &[(GRAIN, "grain")];

        for (first, fields) in [
            (SHEEN, THE_SHEEN),
            (SEEPS, WHAT_SEEPS),
            (COAT, THE_COAT),
            (GRAIN, THE_GRAIN),
        ] {
            if !node.gives_any(first) {
                continue;
            }

            for (socket, field) in fields {
                let (said, _) = self.socket(frame, scope, (id, node), socket)?;

                frame.says(&full, format!("    {name}.{field} = {said};"));
            }
        }

        if node.gives_any(GRAIN) {
            let (turned, _) = self.socket(frame, scope, (id, node), GRAIN_TURNED)?;

            frame.says(
                &full,
                format!("    {name}.grainAlong = place.alongTurned({turned});"),
            );
        }

        Ok(())
    }

    fn tells_what_it_reads(
        &mut self,
        frame: &mut Frame,
        scope: &Scope<'_>,
        (id, node): (&Id, &Node),
    ) -> Fallible<()> {
        if node.is == Sort::Relief {
            self.rises(scope, (id, node))?;
        }

        for socket in node.sockets() {
            let is_told_apart = node.is == Sort::Relief && socket.name == HEIGHT;

            if !is_told_apart && node.wire(&socket.name).is_some() {
                self.socket(frame, scope, (id, node), &socket.name)?;
            }
        }

        Ok(())
    }

    fn picture(
        &mut self,
        frame: &mut Frame,
        scope: &Scope<'_>,
        (id, node): (&Id, &Node),
    ) -> Fallible<String> {
        if node.wire("from").is_some() {
            return Ok(self.socket(frame, scope, (id, node), "from")?.0);
        }

        Ok(format!("my.{}", self.declared_as(&scope.full(id), node)))
    }

    fn width_at(&mut self, frame: &mut Frame, scope: &Scope<'_>, node: &Node) -> Fallible<String> {
        let Some(wire) = node.wire("where") else {
            return Ok("place.metresAcross()".to_owned());
        };

        if scope
            .nodes
            .get(&wire.from)
            .and_then(|from| from.output(wire.gives.as_deref()))
            .is_some_and(|output| output.gives == Carries::Spot)
        {
            return Ok(format!("{}.width()", self.output(frame, scope, wire)?.0));
        }

        Ok(if goes_by_metres(scope.nodes, wire) {
            "place.metresAcross()".to_owned()
        } else {
            "0.0".to_owned()
        })
    }

    fn line(
        &mut self,
        frame: &mut Frame,
        scope: &Scope<'_>,
        (id, node): (&Id, &Node),
    ) -> Fallible<(&'static str, String)> {
        let full = scope.full(id);
        let name = called(&full);
        let of = type_of(node.works_on());

        macro_rules! at {
            ($socket:expr) => {
                self.socket(frame, scope, (id, node), $socket)?.0
            };
        }

        Ok(match node.is {
            Sort::Number => ("float", self.number((&full, USUAL), node.number(USUAL))),
            Sort::Switch => ("bool", node.flag(USUAL).to_string()),
            Sort::Shared => (of, format!("my.{}", self.declared_as(&full, node))),

            Sort::Colour => {
                let colour = match node.setting(USUAL).as_deref() {
                    Some(Said::Value(Value::Three(colour))) => *colour,
                    _ => [0.5; 3],
                };

                ("float3", self.three((&full, USUAL), colour))
            }

            Sort::Picture => {
                let picture = self.picture(frame, scope, (id, node))?;
                let (spot, laid) = self.socket(frame, scope, (id, node), "where")?;
                let is_from_sides = laid == Carries::Sides;

                if node.text(HOLDS) == HOLDS_RELIEF {
                    let strength = at!("strength");

                    if is_from_sides {
                        (
                            "float3",
                            format!("{spot}.leaned(place, {picture}, {strength})"),
                        )
                    } else {
                        (
                            "float3",
                            format!("place.leaned({picture}.reliefAt({spot}), {strength})"),
                        )
                    }
                } else if is_from_sides {
                    ("float4", format!("{spot}.read({picture})"))
                } else {
                    ("float4", format!("{picture}.at({spot})"))
                }
            }

            Sort::Spot => ("Spot", format!("place.set({})", node.number("set"))),

            Sort::Tiled => {
                let spot = at!("where");
                let turned = at!("turned");
                let [across, down] = [at!("across"), at!("down")];
                let moved = at!("moved");

                (
                    "Spot",
                    format!(
                        "{spot}.turned(radians({turned})).scaled(float2({across}, {down})).moved({moved})"
                    ),
                )
            }

            Sort::Sides => {
                let repeats = at!("repeats");
                let of = if node.text(OF) == "world" {
                    "ofTheWorld"
                } else {
                    "ofItsOwn"
                };

                ("Sides", format!("place.{of}({repeats})"))
            }

            Sort::Facing => (
                "float2",
                format!("place.facedBy({}, {})", at!("normal"), at!("sharpness")),
            ),
            Sort::Tint => ("float4", "place.tint()".to_owned()),
            Sort::Seconds => ("float", format!("place.seconds * {}", at!("rate"))),

            Sort::Reckon => {
                let [a, b] = [at!("a"), at!("b")];

                (
                    of,
                    match node.text(WAY).as_str() {
                        "add" => format!("{a} + {b}"),
                        "subtract" => format!("{a} - {b}"),
                        "multiply" => format!("{a} * {b}"),
                        "divide" => format!("divided({a}, {b})"),
                        "power" => format!("powered({a}, {b})"),
                        "least" => format!("min({a}, {b})"),
                        "greatest" => format!("max({a}, {b})"),
                        _ => format!("remainder({a}, {b})"),
                    },
                )
            }

            Sort::Shaped => {
                let a = at!("a");

                (
                    of,
                    match node.text(WAY).as_str() {
                        "turned over" => format!("1.0 - {a}"),
                        "held" => format!("saturate({a})"),
                        "eased" => format!("smoothstep({of}(0.0), {of}(1.0), {a})"),
                        "size" => format!("abs({a})"),
                        "opposite" => format!("0.0 - {a}"),
                        "whole" => format!("floor({a})"),
                        "fraction" => format!("frac({a})"),
                        "sine" => format!("sin({a})"),
                        "cosine" => format!("cos({a})"),
                        _ => format!("sqrt(max({a}, {of}(0.0)))"),
                    },
                )
            }

            Sort::Mix => {
                let of = type_of(node.works_on());

                (
                    of,
                    format!("lerp({}, {}, {})", at!("a"), at!("b"), at!("share")),
                )
            }

            Sort::Remap => (
                "float",
                format!(
                    "remapped({}, float2({}, {}), float2({}, {}), {})",
                    at!(VALUE),
                    at!("from_least"),
                    at!("from_most"),
                    at!("to_least"),
                    at!("to_most"),
                    node.flag("held")
                ),
            ),

            Sort::Ramp | Sort::Curve => {
                let along = at!(VALUE);
                let is_a_ramp = node.is == Sort::Ramp;
                let stops: Vec<String> = node
                    .stops()
                    .into_iter()
                    .enumerate()
                    .map(|(stop, [at, one, other, third])| {
                        let at = self.number((&full, &format!("{STOPS}{stop}.at")), at);
                        let field = format!("{STOPS}{stop}");

                        if is_a_ramp {
                            let colour = self.three((&full, &field), [one, other, third]);

                            format!("float4({at}, {colour})")
                        } else {
                            let high = self.number((&full, &field), one);

                            format!("float4({at}, {high}, 0.0, 0.0)")
                        }
                    })
                    .collect();
                let ramped = format!(
                    "ramped({along}, {}, float4[{}]({}))",
                    node.flag(EASED),
                    stops.len(),
                    stops.join(", ")
                );

                if is_a_ramp {
                    ("float3", ramped)
                } else {
                    ("float", format!("{ramped}.x"))
                }
            }

            Sort::Apart => ("float3", at!(VALUE)),

            Sort::Together => (
                "float3",
                format!("float3({}, {}, {})", at!("x"), at!("y"), at!("z")),
            ),

            Sort::Noise => {
                let place = at!("where");
                let width = self.width_at(frame, scope, node)?;
                let scale = at!("scale");

                (
                    "float",
                    format!(
                        "grained({place} * {scale}, {}, {width} * {scale})",
                        node.number("detail")
                    ),
                )
            }

            Sort::Cells => (
                "float3",
                format!("celled({} * {})", at!("where"), at!("scale")),
            ),

            Sort::Relief => {
                let deep = at!("deep");
                let rises = |place: &str| format!("{name}{RISES}({place}, my)");

                (
                    "float3",
                    format!(
                        "place.raisedBy({}, {}, {}, {deep})",
                        rises("place"),
                        rises("place.stepped(0)"),
                        rises("place.stepped(1)")
                    ),
                )
            }

            Sort::Surface => (
                "Surface",
                format!(
                    "surfaced({}, {}, {}, {}, {}, {}, {} * {})",
                    at!("colour"),
                    at!("metal"),
                    at!("roughness"),
                    at!("reflectance"),
                    at!("occlusion"),
                    at!("normal"),
                    at!("glow"),
                    at!("nits")
                ),
            ),

            Sort::Layer => (
                "Surface",
                format!(
                    "layered({}, {}, {})",
                    at!("under"),
                    at!("over"),
                    at!("share")
                ),
            ),

            Sort::Code => {
                let mut given = vec!["place".to_owned()];

                for (socket, _) in node.taken() {
                    given.push(at!(&socket));
                }

                let gives = type_of(Carries::named(&node.text(GIVES)).unwrap_or(Carries::Number));

                self.works(&full, node, gives);

                (gives, format!("{name}{WORKS}({})", given.join(", ")))
            }

            Sort::Place | Sort::End | Sort::Group | Sort::Takes | Sort::Gives => {
                ("float", "0.0".to_owned())
            }

            _ => {
                return Err(Fault {
                    at: Some(full),
                    what: What::IsOfAnother(Making::Effect),
                });
            }
        })
    }

    fn rises(&mut self, scope: &Scope<'_>, (id, node): (&Id, &Node)) -> Fallible<()> {
        let full = scope.full(id);

        if !self.has_functions.insert(full.clone()) {
            return Ok(());
        }

        let mut frame = Frame::default();

        let (height, _) = self.socket(&mut frame, scope, (id, node), HEIGHT)?;
        let line = |says: String| Line {
            says,
            of: full.clone(),
        };

        let mut function = vec![
            line(format!(
                "float {}{RISES}(Place place, Properties my)",
                called(&full)
            )),
            line("{".to_owned()),
        ];

        function.append(&mut frame.lines);
        function.push(line(format!("    return {height};")));
        function.push(line("}".to_owned()));
        self.functions.push(function);

        Ok(())
    }

    fn works(&mut self, full: &Id, node: &Node, gives: &str) {
        if !self.has_functions.insert(full.clone()) {
            return;
        }

        let line = |says: String| Line {
            says,
            of: full.clone(),
        };
        let taken: String = node
            .taken()
            .iter()
            .filter_map(|(name, carries)| {
                Some(format!(
                    ", {} {}",
                    type_of(*carries),
                    called(&Id::new(name)?)
                ))
            })
            .collect();

        let mut function = vec![
            line(format!(
                "{gives} {}{WORKS}(Place place{taken})",
                called(full)
            )),
            line("{".to_owned()),
        ];

        function.extend(node.text(TEXT).lines().map(|text| {
            line(if text.trim().is_empty() {
                String::new()
            } else {
                format!("    {text}")
            })
        }));
        function.push(line("}".to_owned()));
        self.functions.push(function);
    }

    fn declared_as(&self, full: &Id, node: &Node) -> String {
        let name = called(full);

        if self.told_as == As::Worn && !node.is_offered() {
            format!("{HELD}_{name}")
        } else {
            name
        }
    }

    fn declares_as_shared(&mut self, full: &Id, node: &Node) -> Property {
        let of = node.works_on();

        self.words += of.numbers().unwrap_or(1);
        self.properties += 1;

        Property {
            said: vec![
                format!("    [Shared(\"{}\")]", node.text(READS)),
                format!("    {} {};", type_of(of), self.declared_as(full, node)),
            ],
        }
    }

    fn declares(&mut self, full: &Id, node: &Node, told: &mut Told) -> Option<Property> {
        if node.is == Sort::Shared {
            return Some(self.declares_as_shared(full, node));
        }

        let is_a_value = node.is_offered() && node.is != Sort::Picture;
        let is_a_picture = node.is == Sort::Picture && node.wire("from").is_none();

        if !is_a_value && !is_a_picture {
            return None;
        }

        let name = self.declared_as(full, node);
        let is_worn = self.told_as == As::Worn;
        let hint = quoted(&node.text(HINT));

        let (words, saying, of, value) = match node.is {
            Sort::Number => {
                let [least, most] = [node.number("least"), node.number("most")];

                let usual = node.number(USUAL).clamp(least.min(most), most.max(least));

                (
                    1,
                    format!(
                        "Number({}, {}, {})",
                        literal(if is_worn { least } else { usual }),
                        literal(least),
                        literal(most)
                    ),
                    "float",
                    Value::Number(usual),
                )
            }

            Sort::Colour => {
                let colour = match node.setting(USUAL).as_deref() {
                    Some(Said::Value(Value::Three(colour))) => *colour,
                    _ => [0.5; 3],
                };
                let usual = if is_worn { [0.0; 3] } else { colour };

                (
                    3,
                    format!("Colour({})", usual.map(literal).join(", ")),
                    "float3",
                    Value::Three(colour),
                )
            }

            Sort::Switch => {
                let is_on = node.flag(USUAL);

                (
                    1,
                    format!("Switch({})", u8::from(is_on && !is_worn)),
                    "bool",
                    Value::Flag(is_on),
                )
            }

            _ => (
                2,
                format!(
                    "Picture(\"{}\")",
                    match node.text(HOLDS).as_str() {
                        HOLDS_COLOUR => HOLDS_COLOUR,
                        HOLDS_RELIEF => HOLDS_RELIEF,
                        HOLDS_FINISH => HOLDS_FINISH,
                        HOLDS_CHANNELS => HOLDS_CHANNELS,
                        _ => HOLDS_DATA,
                    }
                ),
                "Picture",
                Value::Text(node.text(FILE)),
            ),
        };

        self.words += words;
        self.properties += 1;

        if (is_worn || is_a_picture) && value != Value::Text(String::new()) {
            told.values.insert(name.clone(), value);
        }

        Some(Property {
            said: [
                Some(format!("    [{saying}]")),
                (!hint.is_empty()).then(|| format!("    [Hint(\"{hint}\")]")),
                Some(format!("    {of} {name};")),
            ]
            .into_iter()
            .flatten()
            .collect(),
        })
    }

    fn declares_all(
        &mut self,
        (nodes, around): (&Nodes, Option<&Id>),
        told: &mut Told,
        properties: &mut Vec<Vec<Line>>,
    ) -> Fallible<()> {
        for (id, node) in &nodes.each {
            let full = around
                .and_then(|around| id.within(around))
                .unwrap_or_else(|| id.clone());

            if let Some(Property { said }) = self.declares(&full, node, told) {
                properties.push(
                    said.into_iter()
                        .map(|says| Line {
                            says,
                            of: full.clone(),
                        })
                        .collect(),
                );
            }

            if self.properties > MOST_PROPERTIES || self.words > MOST_WORDS_HELD {
                return Err(Fault {
                    at: Some(full),
                    what: What::OffersTooMuch {
                        most: MOST_PROPERTIES,
                    },
                });
            }

            if node.is == Sort::Number && node.number("least") >= node.number("most") {
                return Err(Fault {
                    at: Some(full),
                    what: What::RangeIsNone,
                });
            }

            if node.is == Sort::Shared && node.text(READS).is_empty() {
                return Err(Fault {
                    at: Some(full),
                    what: What::ReadsNoValue,
                });
            }

            self.declares_all((&node.within, Some(&full)), told, properties)?;
        }

        Ok(())
    }
}

pub(super) fn goes_by_metres(nodes: &Nodes, wire: &Wire) -> bool {
    let mut left = vec![wire];
    let mut seen = BTreeSet::new();

    while let Some(wire) = left.pop() {
        let Some(node) = nodes.get(&wire.from).filter(|_| seen.insert(&wire.from)) else {
            continue;
        };

        match node.is {
            Sort::Place => return true,

            Sort::Reckon if ["add", "subtract"].contains(&node.text(WAY).as_str()) => {
                left.extend(node.wires().map(|(_, wire)| wire));
            }

            _ => {}
        }
    }

    false
}

fn is_put_together(
    properties: Vec<Vec<Line>>,
    functions: Vec<Vec<Line>>,
    main: Vec<Line>,
    told: &mut Told,
) {
    let mut line = 0_u32;

    let mut puts = |says: &str, of: Option<&Id>, told: &mut Told| {
        line += 1;
        told.text.push_str(says);
        told.text.push('\n');

        let Some(of) = of else {
            return;
        };

        match told.lines.last_mut() {
            Some((lines, last)) if last == of && lines.end == line => lines.end = line + 1,
            _ => told.lines.push((line..line + 1, of.clone())),
        }
    };

    for says in ["import laurus;", "", "struct Properties", "{"] {
        puts(says, None, told);
    }

    for (at, property) in properties.iter().enumerate() {
        if at > 0 {
            puts("", None, told);
        }

        for line in property {
            puts(&line.says, Some(&line.of), told);
        }
    }

    for says in ["};", ""] {
        puts(says, None, told);
    }

    for function in &functions {
        for line in function {
            puts(&line.says, Some(&line.of), told);
        }

        puts("", None, told);
    }

    for says in ["Surface surfaceAt(Place place, Properties my)", "{"] {
        puts(says, None, told);
    }

    for (at, line) in main.iter().enumerate() {
        if at > 0 && at + 1 == main.len() {
            puts("", None, told);
        }

        puts(&line.says, Some(&line.of), told);
    }

    puts("}", None, told);
}

impl Told {
    pub fn node_at(&self, line: u32) -> Option<&Id> {
        self.lines
            .iter()
            .find(|(lines, _)| lines.contains(&line))
            .map(|(_, of)| of)
    }
}

impl Nodes {
    pub fn offered_as(&self, property: &str) -> Option<Vec<Id>> {
        fn within(nodes: &Nodes, around: Option<&Id>, property: &str) -> Option<Vec<Id>> {
            nodes.each.iter().find_map(|(id, node)| {
                let full = around
                    .and_then(|around| id.within(around))
                    .unwrap_or_else(|| id.clone());

                if node.is_offered() && called(&full) == property {
                    return Some(vec![id.clone()]);
                }

                let mut path = within(&node.within, Some(&full), property)?;

                path.insert(0, id.clone());

                Some(path)
            })
        }

        within(self, None, property)
    }

    pub fn told(&self, told_as: As) -> Result<Told, Fault> {
        let mut told = Told::default();
        let mut properties = Vec::new();
        let mut teller = Teller {
            told_as,
            functions: Vec::new(),
            has_functions: BTreeSet::new(),
            under_way: Vec::new(),
            properties: 0,
            words: 0,
            held: Vec::new(),
            held_as: BTreeMap::new(),
        };

        teller.declares_all((self, None), &mut told, &mut properties)?;

        let end = self.end().ok_or(Fault {
            at: None,
            what: What::HasNoEnd,
        })?;
        let node = self.get(end).ok_or(Fault {
            at: None,
            what: What::HasNoEnd,
        })?;
        let scope = Scope {
            nodes: self,
            path: None,
            outer: None,
        };

        let mut frame = Frame::default();

        let (surface, _) = teller.socket(&mut frame, &scope, (end, node), "surface")?;

        frame.says(end, format!("    return {surface};"));

        let held: BTreeMap<String, Value> = teller
            .held
            .chunks(LANES.len())
            .enumerate()
            .map(|(at, lanes)| {
                let lane = |at: usize| lanes.get(at).copied().unwrap_or_default();

                (
                    format!("{HELD}{at}"),
                    Value::Three([lane(0), lane(1), lane(2)]),
                )
            })
            .collect();

        properties.extend((0..held.len()).map(|at| {
            vec![
                Line {
                    says: "    [Colour(0.0, 0.0, 0.0)]".to_owned(),
                    of: end.clone(),
                },
                Line {
                    says: format!("    float3 {HELD}{at};"),
                    of: end.clone(),
                },
            ]
        }));
        told.values.extend(held);
        is_put_together(properties, teller.functions, frame.lines, &mut told);

        Ok(told)
    }
}
