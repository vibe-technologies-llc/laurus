mod drawn;

use std::{collections::BTreeMap, f64::consts::TAU};

use bevy_ecs::{
    entity::Entity,
    hierarchy::ChildOf,
    resource::Resource,
    world::{Mut, World},
};
use glam::{DVec3, Mat3, Vec3};
use laurus_input::{Context, Reads};
use laurus_platform::Key;
use laurus_scene::{Id, Name, Place, Standing, Tide, truly_standing};
use laurus_script::{Call, Gives, Refusal, Refuses, Said, Takes, Verb};

pub use self::drawn::Sketched;
use crate::{console::OPENS_THE_CONSOLE, game::Game};

pub const MAKING: &str = "making";
pub const SHOWS_SKETCHES: &str = "show-what-scripts-draw";

pub const MOST_LINES: usize = 16_384;
pub const MOST_WORDS: usize = 256;
pub const MOST_WATCHED: usize = 64;
const LONGEST_WORDS: usize = 200;
const MOST_LISTED: usize = 16;
const DEEPEST_LISTED: usize = 3;
const LONGEST_LASTING: f64 = 1e6;
const LARGEST: f64 = 1e6;
const DECIMALS: usize = 3;
const PLAIN: Vec3 = Vec3::new(1.0, 0.62, 0.05);
const PARTS_OF_A_CIRCLE: usize = 24;
const LINES_OF_A_BOX: usize = 12;
const LINES_OF_A_BALL: usize = 3 * PARTS_OF_A_CIRCLE;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum DrawnIn {
    #[default]
    AFrame,
    AStep,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Lasts {
    AFrame,
    AStep,
    Until(f64),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Anchor {
    There(Standing),
    With { entity: Entity, before: Standing },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Form {
    Line([Anchor; 2]),
    Box { at: Anchor, size: DVec3 },
    Ball { at: Anchor, radius: f64 },
    Words { at: Anchor, says: String },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub form: Form,
    pub colour: Vec3,
    lasts: Lasts,
}

#[derive(Clone, Debug, PartialEq)]
struct Watched {
    says: String,
    lasts: Lasts,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Held {
    lines: usize,
    words: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Resource)]
pub struct Sketches {
    is_on: bool,
    drawn_in: DrawnIn,
    marks: Vec<Mark>,
    held: Held,
    watched: BTreeMap<String, Watched>,
    leaves_some_out: Option<Lasts>,
    has_said_so: bool,
}

pub fn while_it_is_made() -> Context {
    Context::default()
        .with(SHOWS_SKETCHES, Reads::button([Key::F7]))
        .with(OPENS_THE_CONSOLE, Reads::button([Key::F8]))
}

impl Lasts {
    fn is_over(self, now: f64) -> bool {
        matches!(self, Self::Until(until) if until <= now)
    }
}

impl Anchor {
    pub fn stands(&self, world: &World) -> Standing {
        match self {
            Self::There(standing) => *standing,

            Self::With { entity, before } => {
                world.get::<Standing>(*entity).copied().unwrap_or(*before)
            }
        }
    }

    const fn stays_there(self) -> Self {
        match self {
            Self::There(before) | Self::With { before, .. } => Self::There(before),
        }
    }
}

fn edges_of_a_box(at: Standing, size: DVec3) -> Vec<[DVec3; 2]> {
    let turned = Mat3::from_cols(
        at.turned.x_axis.normalize_or(Vec3::X),
        at.turned.y_axis.normalize_or(Vec3::Y),
        at.turned.z_axis.normalize_or(Vec3::Z),
    )
    .as_dmat3();
    let corner = |corner: usize| {
        let side = |axis: usize| {
            if corner & axis == 0 { -0.5 } else { 0.5 }
        };

        at.at + turned * (DVec3::new(side(1), side(2), side(4)) * size)
    };

    (0..8)
        .flat_map(|from| [1, 2, 4].map(|axis| (from, from | axis)))
        .filter(|(from, to)| from != to)
        .map(|(from, to)| [corner(from), corner(to)])
        .collect()
}

fn circles_of_a_ball(at: DVec3, radius: f64) -> Vec<[DVec3; 2]> {
    let around = |part: usize| (TAU * part as f64 / PARTS_OF_A_CIRCLE as f64).sin_cos();
    let circles: [fn((f64, f64)) -> DVec3; 3] = [
        |(sine, cosine)| DVec3::new(cosine, sine, 0.0),
        |(sine, cosine)| DVec3::new(cosine, 0.0, sine),
        |(sine, cosine)| DVec3::new(0.0, cosine, sine),
    ];

    circles
        .into_iter()
        .flat_map(|on_it| {
            (0..PARTS_OF_A_CIRCLE)
                .map(move |part| [part, part + 1].map(|part| at + on_it(around(part)) * radius))
        })
        .collect()
}

impl Form {
    pub fn lines(&self, world: &World) -> Vec<[DVec3; 2]> {
        match self {
            Self::Line(ends) => vec![[&ends[0], &ends[1]].map(|end| end.stands(world).at)],
            Self::Box { at, size } => edges_of_a_box(at.stands(world), *size),
            Self::Ball { at, radius } => circles_of_a_ball(at.stands(world).at, *radius),
            Self::Words { .. } => Vec::new(),
        }
    }

    fn stays_there(self) -> Self {
        match self {
            Self::Line(ends) => Self::Line(ends.map(Anchor::stays_there)),
            Self::Box { at, size } => Self::Box {
                at: at.stays_there(),
                size,
            },
            Self::Ball { at, radius } => Self::Ball {
                at: at.stays_there(),
                radius,
            },
            Self::Words { at, says } => Self::Words {
                at: at.stays_there(),
                says,
            },
        }
    }

    const fn holds(&self) -> Held {
        let (lines, words) = match self {
            Self::Line(_) => (1, 0),
            Self::Box { .. } => (LINES_OF_A_BOX, 0),
            Self::Ball { .. } => (LINES_OF_A_BALL, 0),
            Self::Words { .. } => (0, 1),
        };

        Held { lines, words }
    }
}

impl Sketches {
    pub const fn is_on(&self) -> bool {
        self.is_on
    }

    pub fn is_turned(&mut self, on: bool) {
        if self.is_on != on {
            *self = Self {
                is_on: on,
                drawn_in: self.drawn_in,
                ..Self::default()
            };
        }
    }

    pub fn marks(&self) -> &[Mark] {
        &self.marks
    }

    pub fn watched(&self) -> impl Iterator<Item = (&str, &str)> {
        self.watched
            .iter()
            .map(|(name, watched)| (name.as_str(), watched.says.as_str()))
    }

    pub const fn leaves_some_out(&self) -> bool {
        self.leaves_some_out.is_some()
    }

    fn keeps(&mut self, stays: impl Fn(Lasts) -> bool) {
        self.marks.retain(|mark| stays(mark.lasts));
        self.watched.retain(|_, watched| stays(watched.lasts));
        self.leaves_some_out = self.leaves_some_out.filter(|lasts| stays(*lasts));
        self.held =
            self.marks
                .iter()
                .map(|mark| mark.form.holds())
                .fold(Held::default(), |held, more| Held {
                    lines: held.lines + more.lines,
                    words: held.words + more.words,
                });
    }

    fn lasts(&self, seconds: f64, now: f64) -> Lasts {
        if seconds > 0.0 {
            return Lasts::Until(now + seconds.min(LONGEST_LASTING));
        }

        match self.drawn_in {
            DrawnIn::AFrame => Lasts::AFrame,
            DrawnIn::AStep => Lasts::AStep,
        }
    }

    fn leaves_one_out(&mut self, lasts: Lasts) {
        self.leaves_some_out = Some(lasts);

        if !self.has_said_so {
            self.has_said_so = true;
            tracing::warn!(
                most_lines = MOST_LINES,
                most_words = MOST_WORDS,
                most_watched = MOST_WATCHED,
                "scripts draw or watch more than is shown at once, and the rest is left out"
            );
        }
    }

    fn draws(&mut self, mark: Mark) {
        let more = mark.form.holds();
        let held = Held {
            lines: self.held.lines + more.lines,
            words: self.held.words + more.words,
        };

        if held.lines > MOST_LINES || held.words > MOST_WORDS {
            self.leaves_one_out(mark.lasts);

            return;
        }

        self.held = held;
        self.marks.push(mark);
    }

    fn watches(&mut self, name: String, watched: Watched) {
        if self.watched.len() >= MOST_WATCHED && !self.watched.contains_key(&name) {
            self.leaves_one_out(watched.lasts);

            return;
        }

        self.watched.insert(name, watched);
    }
}

fn in_a_sketch_book(world: &mut World, does: impl FnOnce(&mut Sketches)) {
    if let Some(mut sketches) = world.get_resource_mut::<Sketches>()
        && sketches.is_on
    {
        does(&mut sketches);
    }
}

pub fn the_engine_watches(world: &mut World, name: &str, says: impl FnOnce() -> String) {
    in_a_sketch_book(world, |sketches| {
        sketches.watches(
            name.to_owned(),
            Watched {
                says: shortened(&says()),
                lasts: Lasts::AFrame,
            },
        );
    });
}

pub fn a_frame_begins(world: &mut World) {
    let shown = shown_by_now(world);

    in_a_sketch_book(world, |sketches| {
        sketches.drawn_in = DrawnIn::AFrame;
        sketches.keeps(|lasts| lasts != Lasts::AFrame && !lasts.is_over(shown));
    });
}

pub fn a_step_begins(world: &mut World) {
    in_a_sketch_book(world, |sketches| {
        sketches.drawn_in = DrawnIn::AStep;
        sketches.keeps(|lasts| lasts != Lasts::AStep);
    });
}

pub fn a_frame_is_shown(world: &mut World) {
    let shown = shown_by_now(world);

    in_a_sketch_book(world, |sketches| {
        sketches.drawn_in = DrawnIn::AFrame;
        sketches.keeps(|lasts| !lasts.is_over(shown));
    });
}

fn shown_by_now(world: &World) -> f64 {
    let tide = world.resource::<Tide>();

    tide.shown - tide.ahead
}

fn drawn_at(world: &World) -> f64 {
    let tide = world.resource::<Tide>();

    match world.resource::<Sketches>().drawn_in {
        DrawnIn::AFrame => tide.shown - tide.ahead,
        DrawnIn::AStep => tide.stepped - tide.ahead,
    }
}

fn with(world: &World, entity: Entity) -> Result<Anchor, Refusal> {
    if world.get_entity(entity).is_err() {
        return Err(Refusal::Gone);
    }

    let before = truly_standing(
        entity,
        |entity| world.get::<Place>(entity).cloned(),
        |entity| world.get::<ChildOf>(entity).map(ChildOf::parent),
    );

    Ok(Anchor::With { entity, before })
}

fn stands_at(world: &World, call: &Call<'_>, index: usize) -> Result<Anchor, Refusal> {
    if let Said::Entity(entity) = call.said(index) {
        return with(world, *entity);
    }

    let at = call
        .vector(index)
        .ok()
        .filter(|at| at.is_finite())
        .ok_or_else(|| call.refusal(index, Takes::VectorOrEntity))?;

    Ok(Anchor::There(Standing {
        at,
        ..Standing::default()
    }))
}

fn finite(call: &Call<'_>, index: usize) -> Result<f64, Refusal> {
    Some(call.number(index)?)
        .filter(|number| number.is_finite())
        .ok_or_else(|| call.refusal(index, Takes::Number))
}

fn small(number: f64) -> String {
    let mut written = format!("{number:.DECIMALS$}");

    if written.contains('.') {
        written.truncate(written.trim_end_matches('0').trim_end_matches('.').len());
    }

    if written == "-0" {
        written.remove(0);
    }

    written
}

fn many(each: impl Iterator<Item = String>) -> String {
    each.collect::<Vec<_>>().join(", ")
}

pub(crate) fn shortened(says: &str) -> String {
    let mut letters = says.chars();

    let mut shown: String = letters.by_ref().take(LONGEST_WORDS).collect();

    if letters.next().is_some() {
        shown.push('…');
    }

    shown
}

pub(crate) fn written(world: &World, said: &Said, deep: usize) -> String {
    match said {
        Said::Nothing => "()".to_owned(),
        Said::Flag(flag) => flag.to_string(),
        Said::Count(count) => count.to_string(),
        Said::Number(number) => small(*number),
        Said::Text(text) => text.clone(),
        Said::Vector(vector) => many(vector.to_array().into_iter().map(small)),
        Said::Entity(entity) => named(world, *entity),
        Said::List(_) | Said::Table(_) if deep == 0 => "…".to_owned(),

        Said::List(list) => {
            let each = list.iter().take(MOST_LISTED);

            format!(
                "[{}]",
                many(each.map(|said| written(world, said, deep - 1)))
            )
        }

        Said::Table(table) => {
            let each = table.iter().take(MOST_LISTED);

            many(each.map(|(name, said)| format!("{name}: {}", written(world, said, deep - 1))))
        }
    }
}

fn named(world: &World, entity: Entity) -> String {
    let id = world.get::<Id>(entity).map(ToString::to_string);

    id.or_else(|| world.get::<Name>(entity).map(|name| name.0.clone()))
        .unwrap_or_else(|| "()".to_owned())
}

fn is_drawn(
    world: &mut World,
    call: &Call<'_>,
    first_of_its_look: usize,
    form: impl FnOnce(&World) -> Result<Form, Refusal>,
) -> Result<Said, Refusal> {
    if !world
        .get_resource::<Sketches>()
        .is_some_and(Sketches::is_on)
    {
        return Ok(Said::Nothing);
    }

    let (colour, seconds) = if call.count() > first_of_its_look {
        let colour = call.vector(first_of_its_look)?;

        (
            colour.as_vec3().clamp(Vec3::ZERO, Vec3::ONE),
            finite(call, first_of_its_look + 1)?,
        )
    } else {
        (PLAIN, 0.0)
    };

    let form = form(world)?;
    let now = drawn_at(world);

    world.resource_scope(|_, mut sketches: Mut<'_, Sketches>| {
        let lasts = sketches.lasts(seconds, now);
        let form = match lasts {
            Lasts::Until(_) => form.stays_there(),
            Lasts::AFrame | Lasts::AStep => form,
        };

        sketches.draws(Mark {
            form,
            colour,
            lasts,
        });
    });

    Ok(Said::Nothing)
}

fn is_watched(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    if !world
        .get_resource::<Sketches>()
        .is_some_and(Sketches::is_on)
    {
        return Ok(Said::Nothing);
    }

    let name = shortened(call.text(0)?);
    let says = shortened(&written(world, call.said(1), DEEPEST_LISTED));
    let seconds = if call.count() > 2 {
        finite(call, 2)?
    } else {
        0.0
    };
    let now = drawn_at(world);

    world.resource_scope(|_, mut sketches: Mut<'_, Sketches>| {
        let lasts = sketches.lasts(seconds, now);

        sketches.watches(name, Watched { says, lasts });
    });

    Ok(Said::Nothing)
}

fn a_line(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    is_drawn(world, call, 2, |world| {
        Ok(Form::Line([
            stands_at(world, call, 0)?,
            stands_at(world, call, 1)?,
        ]))
    })
}

fn a_box(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    is_drawn(world, call, 2, |world| {
        Ok(Form::Box {
            at: stands_at(world, call, 0)?,
            size: call.vector(1)?.abs().min(DVec3::splat(LARGEST)),
        })
    })
}

fn a_ball(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    is_drawn(world, call, 2, |world| {
        Ok(Form::Ball {
            at: stands_at(world, call, 0)?,
            radius: finite(call, 1)?.clamp(0.0, LARGEST),
        })
    })
}

fn some_words(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    is_drawn(world, call, 2, |world| {
        Ok(Form::Words {
            at: stands_at(world, call, 0)?,
            says: shortened(&written(world, call.said(1), DEEPEST_LISTED)),
        })
    })
}

const ONLY_WHILE_MADE: &[Refuses] = &[Refuses::Gone];

pub const VERBS: &[Verb] = &[
    Verb {
        name: "draw_line",
        takes: &[
            ("from", Takes::VectorOrEntity),
            ("to", Takes::VectorOrEntity),
        ],
        gives: Gives::Nothing,
        refuses: ONLY_WHILE_MADE,
        says: "Draws a line between two places, or from where one entity stands to another, for a frame while the game is made; an exported game draws none.",
        example: "draw_line(me, stands_at(me) + vec(0, 2, 0));",
        does: a_line,
    },
    Verb {
        name: "draw_line",
        takes: &[
            ("from", Takes::VectorOrEntity),
            ("to", Takes::VectorOrEntity),
            ("colour", Takes::Vector),
            ("seconds", Takes::Number),
        ],
        gives: Gives::Nothing,
        refuses: ONLY_WHILE_MADE,
        says: "Draws a line in a colour, whose red, green and blue go from 0 to 1, for so many seconds of the game or, given 0, for a frame.",
        example: "draw_line(vec(0, 1, 0), find(\"door\"), vec(1, 0.1, 0.1), 2.0);",
        does: a_line,
    },
    Verb {
        name: "draw_box",
        takes: &[("at", Takes::VectorOrEntity), ("size", Takes::Vector)],
        gives: Gives::Nothing,
        refuses: ONLY_WHILE_MADE,
        says: "Draws the edges of a box as wide, high and deep as a vector says around a place, or around an entity and turned as it is, for a frame while the game is made.",
        example: "draw_box(me, vec(1, 2, 1));",
        does: a_box,
    },
    Verb {
        name: "draw_box",
        takes: &[
            ("at", Takes::VectorOrEntity),
            ("size", Takes::Vector),
            ("colour", Takes::Vector),
            ("seconds", Takes::Number),
        ],
        gives: Gives::Nothing,
        refuses: ONLY_WHILE_MADE,
        says: "Draws the edges of a box in a colour for so many seconds of the game or, given 0, for a frame.",
        example: "draw_box(vec(0, 1, -4), vec(2, 2, 2), vec(0.1, 0.8, 1), 0);",
        does: a_box,
    },
    Verb {
        name: "draw_ball",
        takes: &[("at", Takes::VectorOrEntity), ("radius", Takes::Number)],
        gives: Gives::Nothing,
        refuses: ONLY_WHILE_MADE,
        says: "Draws a ball as three circles so many metres around a place or an entity, for a frame while the game is made.",
        example: "draw_ball(me, 0.5);",
        does: a_ball,
    },
    Verb {
        name: "draw_ball",
        takes: &[
            ("at", Takes::VectorOrEntity),
            ("radius", Takes::Number),
            ("colour", Takes::Vector),
            ("seconds", Takes::Number),
        ],
        gives: Gives::Nothing,
        refuses: ONLY_WHILE_MADE,
        says: "Draws a ball in a colour for so many seconds of the game or, given 0, for a frame.",
        example: "draw_ball(find(\"door\"), 3.0, vec(0.3, 1, 0.3), 0.5);",
        does: a_ball,
    },
    Verb {
        name: "draw_words",
        takes: &[("at", Takes::VectorOrEntity), ("says", Takes::Anything)],
        gives: Gives::Nothing,
        refuses: ONLY_WHILE_MADE,
        says: "Writes anything, words or a value, at a place or an entity, for a frame while the game is made.",
        example: "draw_words(me, `at ${stands_at(me).x}`);",
        does: some_words,
    },
    Verb {
        name: "draw_words",
        takes: &[
            ("at", Takes::VectorOrEntity),
            ("says", Takes::Anything),
            ("colour", Takes::Vector),
            ("seconds", Takes::Number),
        ],
        gives: Gives::Nothing,
        refuses: ONLY_WHILE_MADE,
        says: "Writes anything at a place or an entity in a colour, for so many seconds of the game or, given 0, for a frame.",
        example: "draw_words(vec(0, 2, -3), \"it broke here\", vec(1, 0.2, 0.2), 5.0);",
        does: some_words,
    },
    Verb {
        name: "watch",
        takes: &[("name", Takes::Text), ("value", Takes::Anything)],
        gives: Gives::Nothing,
        refuses: &[],
        says: "Shows a value by a name in a corner of the screen for a frame while the game is made; said every frame it is always as it is now.",
        example: "watch(\"height\", stands_at(me).y);",
        does: is_watched,
    },
    Verb {
        name: "watch",
        takes: &[
            ("name", Takes::Text),
            ("value", Takes::Anything),
            ("seconds", Takes::Number),
        ],
        gives: Gives::Nothing,
        refuses: &[],
        says: "Shows a value by a name in a corner of the screen for so many seconds of the game, as what happens only once would otherwise be gone too soon.",
        example: "watch(\"last heard\", \"open\", 3.0);",
        does: is_watched,
    },
];

impl Game {
    pub fn are_sketches_shown(&self) -> bool {
        self.world.resource::<Sketches>().is_on()
    }

    pub fn shows_sketches(&mut self, shows: bool) {
        self.world.resource_mut::<Sketches>().is_turned(shows);
    }
}

#[cfg(test)]
mod tests;
