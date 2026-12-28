mod gauges;
mod measure;
mod mouth;
mod running;
mod streams;

use std::{
    collections::BTreeMap,
    hash::{DefaultHasher, Hash},
    sync::Arc,
};

use bevy_ecs::{
    entity::{Entity, EntityHashMap, EntityHashSet},
    query::With,
    resource::Resource,
    system::{Query, Res, ResMut, SystemParam},
};
use glam::{DVec2, DVec3, Mat3, Vec3};
use laurus_core::{sea::SeaNow, span};
use laurus_scene::{Clock, Id, Kind, Known, River, Standing, Water};
use rapier3d_f64::{
    parry::shape::TypedShape,
    prelude::{Aabb, BoundingVolume, Collider},
};

pub use self::{
    gauges::{Gauge, gauges_crossed, water_over},
    running::Ran,
};
use self::{
    measure::{Columns, Measure},
    mouth::{Mouth, Outline, Strip},
    running::{End, Held, runs_between},
};
use crate::{
    breaking::{Breaks, Shard},
    fluids::Flow,
    form::vector,
    groundwork::Groundwork,
    hanging::{Hanging, Whereabouts},
    physics::{InSolids, Physics, wide},
    rivers::Rivers,
    sounding::{AllSounded, FirstSounded, Lies},
    still::Stood,
    stirs::Stir,
    swells::Swells,
    vehicles::IsABody,
};

const CUBIC_METRES: Kind = Kind::number(0.0, 1e9, "m³");
const METRES: Kind = Kind::number(0.01, 1000.0, "m");
const SHARE: Kind = Kind::number(0.0, 1.0, "");
const METRES_LOOKED_OVER_AND_UNDER: f64 = 30.0;
const RUNS_INTO_A_ROOM_WITHIN: f64 = 0.5;
const A_LITTLE_WIDER: f64 = 1.001;
const METRES_THAT_WAKE_WHAT_FLOATS: f64 = 5e-4;
const LEAF_STANDS_IN_THE_WAY: [f64; 2] = [-0.5, 0.5];
const SHARE_OF_WHAT_IS_TOLD_A_STEP: f64 = 1.0 / 3.0;
const TOLD_WHOLLY_WITHIN: f64 = 1e-6;
const WALL_STANDS_IN_THE_WAY: [f64; 2] = [-0.02, 0.5];

laurus_scene::part! {
    "basin" => Basin says "A room, a lock or a tank that holds an amount of water, which stands as high in it as its walls and floor leave it room." {
        size: [f64; 3] = [4.0, 2.0, 4.0], Kind::Size, "How far the box about its entity goes across each way, in metres; draw it into the walls and the floor, for what stands still in it takes its room from the water.";
        holds: f64 = 0.0, CUBIC_METRES, "How much water is in it, in cubic metres of a thousand litres each; what does not fit runs over and is gone.";
        keeps_out: bool = false, Kind::Flag, "Whether all other water stays out of it, as a sea does of a dry cave below it, so that only its own is in it.";
        colour: [f32; 3] = [0.05, 0.28, 0.26], Kind::Colour, "The colour of the water itself.";
        means: String = String::new(), Kind::Entity, "A style whose colour it takes in place of the one written, by what that colour means: what a person who asked for colours to be parted is shown follows. Nothing keeps the written one.";
        clear: f32 = 4.0, Kind::number(1e-3, 1e5, "m"), "How many metres one sees into it before it is dark.";
        murky: f32 = 0.08, SHARE, "How much of its colour the water takes up, from 0 to 1.";
        ripples: f32 = 0.0, Kind::number(0.0, 10.0, "×"), "How many times as high the wind's waves are on it as on a sea; at 0 no wind reaches it.";
    },
    shown: {
        "" [
            size,
            holds as "Water" in 0.0 .. 1000.0,
            keeps_out as "Own water only",
            ripples as "Waves" in 0.0 .. 3.0,
        ]
        "Colour" [
            colour,
            means as "Colour of",
            clear as "Clarity" in 0.0 .. 50.0,
            murky as "Murkiness",
        ]
    }
}

laurus_scene::part! {
    "opening" => Opening says "A door, a pipe, a sluice or a gap facing the way its entity does, through which water runs from the higher level to the lower." {
        wide: f32 = 1.0, METRES, "How wide it is, in metres.";
        high: f32 = 2.0, METRES, "How high it is, in metres.";
        open: f32 = 1.0, SHARE, "How much of it is open, from 0 to 1.";
        closed_by: String = String::new(), Kind::Entity, "The door, the sluice or the wall that closes it as far as it stands before it; nothing leaves it open.";
        from: String = String::new(), Kind::Entity, "The basin it opens out of; nothing takes the one it hangs from, or else the one it stands at.";
        to: String = String::new(), Kind::Entity, "The basin, the sheet of water or the river it opens into; nothing takes another basin it stands at, and where there is none the water is gone.";
    },
    shown: {
        "" [
            wide as "Width" in 0.05 .. 10.0,
            high as "Height" in 0.05 .. 10.0,
            open,
            closed_by as "Closed by",
        ]
        "Between" [
            from,
            to,
        ]
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Lying {
    middle: DVec3,
    half: DVec3,
    right: DVec3,
}

#[derive(Clone, Copy, Debug)]
struct Round {
    middle: DVec3,
    radius_squared: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Found {
    AtRest,
    ThisStep,
    Before,
}

#[derive(Clone, Debug)]
pub struct Room {
    lies: Lying,
    measure: Arc<Measure>,
    is_sounded: bool,
    found: Found,
    holds: f64,
    levels: [f64; 2],
    keeps_out: bool,
    ripples: f32,
    streams: Vec<Ran>,
    stirred: Option<[f64; 2]>,
}

#[derive(Default, Resource)]
pub struct Basins {
    sounded: AllSounded<Entity, Lying>,
    rooms: Vec<(Entity, Room)>,
    numbers: EntityHashMap<usize>,
    rounds: Vec<Round>,
    runs: BTreeMap<(Entity, usize), Ran>,
    said_to_lead_nowhere: EntityHashSet,
    are_told_of: bool,
}

struct Opened {
    whose: (Entity, usize),
    mouth: Mouth,
    strips: Vec<Strip>,
    ends: [End; 2],
}

type Rooms<'a> = (Entity, &'a Basin, Option<&'a Id>);

#[derive(SystemParam)]
pub struct Ways<'w, 's> {
    known: Option<Res<'w, Known>>,
    rivers: Res<'w, Rivers>,
    whereabouts: Whereabouts<'w, 's>,
    openings: Query<'w, 's, (Entity, &'static Opening, Option<&'static Id>)>,
    waters: Query<'w, 's, (), With<Water>>,
    are_rivers: Query<'w, 's, (), With<River>>,
    solids: Query<'w, 's, (&'static InSolids, Option<&'static Shard>)>,
    breaking: Query<'w, 's, &'static Breaks>,
}

fn told_in_order<T: Copy>(
    mut all: Vec<(Option<&Id>, Entity, T)>,
) -> impl Iterator<Item = (Entity, T)> {
    all.sort_by(|(one, first, _), (other, second, _)| one.cmp(other).then(first.cmp(second)));

    all.into_iter().map(|(_, entity, of)| (entity, of))
}

fn corners_of(solid: &Collider) -> Vec<DVec3> {
    let pose = *solid.position();
    let placed = |corner| wide(pose * corner);

    match solid.shape().as_typed_shape() {
        TypedShape::ConvexPolyhedron(hull) => hull.points().iter().copied().map(placed).collect(),

        _ => solid
            .shape()
            .compute_local_aabb()
            .vertices()
            .into_iter()
            .map(placed)
            .collect(),
    }
}

fn nears(had: f64, told: f64) -> f64 {
    let lacks = told - had;

    if lacks.abs() < TOLD_WHOLLY_WITHIN {
        told
    } else {
        had + lacks * SHARE_OF_WHAT_IS_TOLD_A_STEP
    }
}

impl Lying {
    fn of(basin: &Basin, standing: &Standing) -> Self {
        let right = standing.toward(Vec3::X).as_dvec3().with_y(0.0);

        Self {
            middle: standing.at,
            half: DVec3::from(basin.size) * f64::from(standing.scale()) * 0.5,
            right: right.normalize_or(DVec3::X),
        }
    }

    fn down(&self) -> DVec3 {
        self.right.cross(DVec3::Y)
    }

    fn bottom(&self) -> f64 {
        self.middle.y - self.half.y
    }

    fn within(&self, at: DVec3) -> DVec3 {
        let from = at - self.middle;

        DVec3::new(from.dot(self.right), from.y, from.dot(self.down()))
    }

    fn is_over_or_under(&self, at: DVec3) -> bool {
        let within = self.within(at).abs();

        within.x <= self.half.x && within.z <= self.half.z
    }

    fn holds(&self, at: DVec3) -> bool {
        self.within(at).abs().cmple(self.half).all()
    }

    fn away_from(&self, at: DVec3) -> f64 {
        (self.within(at).abs() - self.half)
            .max(DVec3::ZERO)
            .length()
    }

    fn round_of_what_is_beside(&self) -> Round {
        let radius = self.half.length() + RUNS_INTO_A_ROOM_WITHIN;

        Round {
            middle: self.middle,
            radius_squared: radius * radius * A_LITTLE_WIDER,
        }
    }

    fn reaches(&self) -> DVec3 {
        let [right, down] = [
            self.right.abs() * self.half.x,
            self.down().abs() * self.half.z,
        ];

        right + down + DVec3::Y * self.half.y
    }

    fn sides(&self) -> [Mouth; 5] {
        let down = self.down();
        let beside = |ahead: DVec3, away: f64, right: DVec3, across: f64| Mouth {
            middle: self.middle + ahead * away,
            right,
            up: DVec3::Y,
            ahead,
            half: DVec2::new(across, self.half.y),
        };

        [
            beside(self.right, self.half.x, down, self.half.z),
            beside(-self.right, self.half.x, down, self.half.z),
            beside(down, self.half.z, self.right, self.half.x),
            beside(-down, self.half.z, self.right, self.half.x),
            Mouth {
                middle: self.middle.with_y(self.bottom()),
                right: self.right,
                up: down,
                ahead: DVec3::NEG_Y,
                half: DVec2::new(self.half.x, self.half.z),
            },
        ]
    }
}

impl Lies for Lying {
    type Sounded = Measure;

    fn bounds(&self) -> [DVec3; 2] {
        let reaches = self.reaches() + DVec3::Y * METRES_LOOKED_OVER_AND_UNDER;

        [self.middle - reaches, self.middle + reaches]
    }

    fn signs(&self, hasher: &mut DefaultHasher) {
        for part in [self.middle, self.half, self.right] {
            part.to_array().map(f64::to_bits).hash(hasher);
        }
    }

    fn sounds(&self, stands: &[Stood]) -> Option<Measure> {
        let _sounds = span("sound a basin");
        let mut columns = Columns::over(self.half * 2.0)?;

        for stands in stands {
            let is_ground = stands.is_ground();

            stands.each_triangle(&mut |corners| {
                columns.meets(
                    corners.map(|corner| self.within(corner) + DVec3::Y * self.half.y),
                    is_ground,
                );
            });
            columns.has_met_one_whole();
        }

        columns.measured()
    }
}

impl Room {
    fn stands_at(&self) -> f64 {
        self.lies.bottom() + self.measure.stands_at(self.holds)
    }

    pub fn standing(&self, share_of_a_step: f32) -> Standing {
        let [before, now] = self.levels;

        let level = before + (now - before) * f64::from(share_of_a_step);
        let [right, down] = [self.lies.right, self.lies.down()].map(DVec3::as_vec3);

        Standing {
            at: self.lies.middle.with_y(level),
            turned: Mat3::from_cols(right, Vec3::Y, down),
        }
    }

    pub fn half(&self) -> DVec3 {
        self.lies.half
    }

    pub const fn level(&self) -> f64 {
        self.levels[1]
    }

    pub fn bottom(&self) -> f64 {
        self.lies.bottom()
    }

    pub fn floor(&self) -> f64 {
        self.lies.bottom() + self.measure.floor()
    }

    pub fn has_room_for(&self) -> f64 {
        self.measure.holds()
    }

    pub fn holds_up_to(&self, level: f64) -> f64 {
        self.measure.holds_below(level - self.lies.bottom())
    }

    pub const fn is_dry(&self) -> bool {
        self.holds <= 0.0
    }

    pub const fn holds(&self) -> f64 {
        self.holds
    }

    pub fn keeps_dry(&self, at: DVec3) -> bool {
        self.keeps_out && self.lies.holds(at)
    }

    pub(crate) fn has_in_it(&self, at: DVec3) -> bool {
        !self.is_dry()
            && at.y >= self.lies.bottom()
            && at.y <= self.level()
            && self.lies.is_over_or_under(at)
    }

    pub(crate) fn runs_at(&self, at: DVec3) -> DVec3 {
        self.streams
            .iter()
            .map(|stream| stream.velocity_at(at))
            .sum()
    }

    pub(crate) fn reaches(&self) -> Aabb {
        let whole = self.goes_about();

        Aabb::new(whole.mins, vector(wide(whole.maxs).with_y(self.level())))
    }

    pub(crate) fn keeps_dry_within(&self, reaches: &Aabb) -> bool {
        self.keeps_out && self.goes_about().intersects(reaches)
    }

    fn goes_about(&self) -> Aabb {
        let half = self.lies.reaches();

        Aabb::new(
            vector(self.lies.middle - half),
            vector(self.lies.middle + half),
        )
    }

    pub(crate) const fn stirred(&self) -> Option<[f64; 2]> {
        self.stirred
    }

    pub(crate) const fn ripples(&self) -> f32 {
        self.ripples
    }

    fn waits(&self) -> bool {
        self.found == Found::ThisStep
    }

    fn stands_now(&mut self, before: Option<f64>) {
        let now = self.stands_at();
        let before = before.unwrap_or(now);

        let quantum = |level: f64| (level / METRES_THAT_WAKE_WHAT_FLOATS).floor();

        self.levels = [before, now];
        self.stirred = (quantum(before) != quantum(now)).then(|| {
            [
                before.min(now) - METRES_THAT_WAKE_WHAT_FLOATS,
                before.max(now) + METRES_THAT_WAKE_WHAT_FLOATS,
            ]
        });
    }
}

impl Basins {
    pub fn of(&self, basin: Entity) -> Option<&Room> {
        self.numbers
            .get(&basin)
            .map(|number| &self.rooms[*number].1)
    }

    pub fn all(&self) -> impl Iterator<Item = (Entity, &Room)> {
        self.rooms.iter().map(|(basin, room)| (*basin, room))
    }

    pub fn runs_through(&self, opening: Entity) -> Option<&Ran> {
        self.runs.get(&(opening, 0))
    }

    pub fn streams(&self) -> impl Iterator<Item = ((Entity, usize), &Ran)> {
        self.runs.iter().map(|(whose, ran)| (*whose, ran))
    }

    pub(crate) fn foam(&self, gravity: f64) -> Vec<Stir> {
        self.runs
            .iter()
            .filter_map(|((whose, _), ran)| ran.foams(*whose, gravity))
            .collect()
    }

    pub const fn are_told_of(&mut self, are_told_of: bool) {
        self.are_told_of = are_told_of;
    }

    pub(crate) fn flows<'a>(
        &'a self,
        gravity: DVec3,
        seconds: f64,
        sea: &'a SeaNow,
    ) -> impl Iterator<Item = Flow<'a>> {
        let rooms = self.rooms.iter().filter(|(_, room)| !room.waits());

        rooms.map(move |(_, room)| {
            let swells = Swells::over_a_basin(room.ripples(), sea);

            Flow::in_a_room(room, gravity, seconds, swells)
        })
    }

    fn take_what_lies<'a>(
        &mut self,
        rooms: impl Iterator<Item = (Entity, (&'a Basin, Lying))>,
        found: impl Fn(Entity, Option<&Room>) -> Found,
    ) {
        let mut before: EntityHashMap<Room> = self.rooms.drain(..).collect();

        self.numbers.clear();
        self.rounds.clear();

        for (entity, (basin, lies)) in rooms {
            let was = before.remove(&entity);
            let sounded = self.sounded.get(&entity);
            let found = found(entity, was.as_ref());
            let is_as_it_was = |room: &&Room| {
                room.lies.half == lies.half && (!room.is_sounded || found == Found::ThisStep)
            };

            let measure = sounded.cloned().unwrap_or_else(|| {
                was.as_ref().filter(is_as_it_was).map_or_else(
                    || Arc::new(Measure::of_a_box(lies.half * 2.0)),
                    |room| Arc::clone(&room.measure),
                )
            });

            let mut room = Room {
                is_sounded: sounded.is_some(),
                found,
                measure,
                holds: was
                    .as_ref()
                    .filter(|_| self.are_told_of)
                    .map_or(basin.holds, |was| nears(was.holds, basin.holds)),
                levels: [0.0; 2],
                keeps_out: basin.keeps_out,
                ripples: basin.ripples,
                streams: Vec::new(),
                stirred: None,
                lies,
            };

            room.stands_now(was.map(|was| was.level()));
            self.numbers.insert(entity, self.rooms.len());
            self.rounds.push(room.lies.round_of_what_is_beside());
            self.rooms.push((entity, room));
        }
    }

    fn beside(&self, (at, toward): (DVec3, DVec3), but: Option<usize>) -> Option<usize> {
        let on_that_side = at + toward * RUNS_INTO_A_ROOM_WITHIN;

        self.rounds
            .iter()
            .enumerate()
            .filter(|(_, round)| round.middle.distance_squared(at) <= round.radius_squared)
            .map(|(number, _)| (number, &self.rooms[number]))
            .filter(|(number, _)| Some(*number) != but)
            .filter(|(_, (_, room))| room.lies.away_from(at) <= RUNS_INTO_A_ROOM_WITHIN)
            .map(|(number, (_, room))| (number, room.lies.away_from(on_that_side)))
            .min_by(|(_, one), (_, other)| one.total_cmp(other))
            .map(|(number, _)| number)
    }

    fn opened(&mut self, ways: &Ways<'_, '_>, physics: &Physics) -> Vec<Opened> {
        let openings = ways
            .openings
            .iter()
            .map(|(entity, opening, id)| (id, entity, (opening, id)))
            .collect();
        let mut opened: Vec<Opened> = Vec::new();

        for (entity, (opening, id)) in told_in_order(openings) {
            let mouth = Mouth::of(
                &ways.whereabouts.standing(entity),
                f64::from(opening.wide),
                f64::from(opening.high),
            );
            let Some(ends) = self.ends_of((entity, opening, id), &mouth, ways) else {
                if self.said_to_lead_nowhere.insert(entity) {
                    tracing::warn!(
                        opening = id.map(Id::as_str),
                        from = opening.from,
                        to = opening.to,
                        "no water runs through an opening that is not between basins, sheets of water and rivers"
                    );
                }

                continue;
            };

            self.said_to_lead_nowhere.remove(&entity);
            opened.push(Opened {
                strips: ways.left_open(physics, (opening, id), &mouth),
                whose: (entity, 0),
                mouth,
                ends,
            });
        }

        opened.extend(self.left_by_vessels(ways, physics));
        opened.retain(|opened| {
            let waits = |end: &End| matches!(end, End::Room(room) if self.rooms[*room].1.waits());

            !opened.strips.is_empty() && !opened.ends.iter().any(waits)
        });
        opened
    }

    fn left_by_vessels(&self, ways: &Ways<'_, '_>, physics: &Physics) -> Vec<Opened> {
        let mut opened = Vec::new();

        for (number, (basin, room)) in self.rooms.iter().enumerate() {
            let Some(vessel) = ways.vessel_of(*basin) else {
                continue;
            };
            let held = ways.still_held(vessel);

            opened.extend(room.lies.sides().into_iter().zip(1..).map(|(mouth, side)| {
                let shut_by = ways.shut_by(physics, (&mouth, WALL_STANDS_IN_THE_WAY), &held);
                let to = self.beside((mouth.middle, mouth.ahead), Some(number));

                Opened {
                    whose: (*basin, side),
                    strips: mouth.strips(&shut_by, 1.0),
                    ends: [End::Room(number), to.map_or(End::Outside, End::Room)],
                    mouth,
                }
            }));
        }

        opened
    }

    fn ends_of(
        &self,
        (entity, opening, id): (Entity, &Opening, Option<&Id>),
        mouth: &Mouth,
        ways: &Ways<'_, '_>,
    ) -> Option<[End; 2]> {
        let number_of = |basin: Entity| self.numbers.get(&basin).copied();
        let named = |name: &str| {
            let entity = ways.named(id, name)?;

            number_of(entity)
                .map(End::Room)
                .or_else(|| ways.endless(entity, mouth))
        };

        let from = if opening.from.is_empty() {
            ways.whereabouts
                .itself_or_above(entity, |above| self.numbers.contains_key(&above))
                .and_then(number_of)
                .or_else(|| self.beside((mouth.middle, -mouth.ahead), None))
                .map(End::Room)
        } else {
            named(&opening.from)
        }?;
        let to = if opening.to.is_empty() {
            let but = match from {
                End::Room(number) => Some(number),
                End::Endless { .. } | End::Outside => None,
            };

            self.beside((mouth.middle, mouth.ahead), but)
                .map_or(End::Outside, End::Room)
        } else {
            named(&opening.to)?
        };

        (from != to && [from, to].iter().any(|end| matches!(end, End::Room(_))))
            .then_some([from, to])
    }

    fn run(&mut self, opened: &[Opened], (gravity, seconds): (f64, f64)) {
        let measures: Vec<Arc<Measure>> = self
            .rooms
            .iter()
            .map(|(_, room)| Arc::clone(&room.measure))
            .collect();
        let mut held: Vec<Held<'_>> = self
            .rooms
            .iter()
            .zip(&measures)
            .map(|((_, room), measure)| Held {
                measure,
                bottom: room.lies.bottom(),
                holds: if room.waits() {
                    room.holds
                } else {
                    room.holds.min(measure.holds())
                },
            })
            .collect();

        self.runs.clear();

        for Opened {
            whose,
            mouth,
            strips,
            ends,
        } in opened
        {
            let Some(mut ran) = runs_between((mouth, strips), *ends, &mut held, (gravity, seconds))
            else {
                continue;
            };

            ran.basins = ends.map(|end| match end {
                End::Room(room) => Some(self.rooms[room].0),
                End::Endless { .. } | End::Outside => None,
            });

            if ran.cubic_metres_a_second < 0.0 {
                ran.basins.reverse();
            }

            for end in ends {
                if let End::Room(number) = end {
                    self.rooms[*number].1.streams.push(ran);
                }
            }

            self.runs.insert(*whose, ran);
        }

        if self.are_told_of {
            return;
        }

        for ((_, room), held) in self.rooms.iter_mut().zip(held) {
            if room.holds != held.holds {
                let [before, _] = room.levels;

                room.holds = held.holds;
                room.stands_now(Some(before));
            }
        }
    }
}

impl Ways<'_, '_> {
    fn named(&self, asking: Option<&Id>, name: &str) -> Option<Entity> {
        self.known.as_ref()?.found_from(asking, &Id::new(name)?)
    }

    fn endless(&self, entity: Entity, mouth: &Mouth) -> Option<End> {
        let level = if self.waters.contains(entity) {
            self.whereabouts.standing(entity).at.y
        } else if self.are_rivers.contains(entity) {
            self.rivers.of(entity)?.height_nearest_to(mouth.middle)?
        } else {
            return None;
        };

        Some(End::Endless { level })
    }

    fn vessel_of(&self, basin: Entity) -> Option<Entity> {
        self.whereabouts.itself_or_above(basin, |above| {
            self.breaking
                .get(above)
                .is_ok_and(|breaks| breaks.is_broken)
        })
    }

    fn still_held(&self, top: Entity) -> Vec<&InSolids> {
        let mut held = Vec::new();

        self.whereabouts.each_below(top, |entity| {
            let found = self.solids.get(entity).ok();
            let is_loose = found
                .and_then(|(_, shard)| shard)
                .is_some_and(|shard| shard.loose_since.is_some());

            held.extend(found.filter(|_| !is_loose).map(|(solids, _)| solids));

            !is_loose
        });
        held
    }

    fn shut_by(
        &self,
        physics: &Physics,
        (mouth, in_the_way): (&Mouth, [f64; 2]),
        held: &[&InSolids],
    ) -> Vec<Outline> {
        held.iter()
            .flat_map(|held| &held.solids)
            .filter_map(|(_, solid)| physics.world.colliders.get(*solid))
            .filter(|solid| !solid.is_sensor())
            .filter_map(|solid| mouth.shut_by(corners_of(solid).into_iter(), in_the_way))
            .collect()
    }

    fn left_open(
        &self,
        physics: &Physics,
        (opening, id): (&Opening, Option<&Id>),
        mouth: &Mouth,
    ) -> Vec<Strip> {
        let held = self
            .named(id, &opening.closed_by)
            .map(|leaf| self.still_held(leaf))
            .unwrap_or_default();

        if opening.open <= 0.0 || held.iter().any(|held| held.waits_for_its_form) {
            return Vec::new();
        }

        mouth.strips(
            &self.shut_by(physics, (mouth, LEAF_STANDS_IN_THE_WAY), &held),
            f64::from(opening.open),
        )
    }
}

pub fn basins_are_sounded(
    mut basins: ResMut<'_, Basins>,
    physics: Res<'_, Physics>,
    clock: Res<'_, Clock>,
    whereabouts: Whereabouts<'_, '_>,
    parts: Query<'_, '_, Rooms<'_>>,
    bodies: Query<'_, '_, (), IsABody>,
) {
    let basins = &mut *basins;

    if parts.is_empty() && basins.rooms.is_empty() {
        return;
    }

    let rooms = lying(&whereabouts, &parts);
    let still: BTreeMap<Entity, Lying> = rooms
        .iter()
        .filter(|(entity, _)| whereabouts.is_carried_by_none_of(*entity, &bodies))
        .map(|(entity, (_, lies))| (*entity, *lies))
        .collect();

    basins
        .sounded
        .follow(&still, &physics, clock.steps, |_| FirstSounded::AtOnce);
    basins.take_what_lies(rooms.into_iter(), |entity, was| {
        let is_new = was.is_none_or(|was| was.found == Found::AtRest);

        if is_new && still.contains_key(&entity) {
            Found::ThisStep
        } else {
            Found::Before
        }
    });
}

pub fn basins_are_sounded_at_rest(
    mut basins: ResMut<'_, Basins>,
    groundwork: Res<'_, Groundwork>,
    whereabouts: Whereabouts<'_, '_>,
    parts: Query<'_, '_, Rooms<'_>>,
    bodies: Query<'_, '_, (), IsABody>,
) {
    let basins = &mut *basins;

    if parts.is_empty() && basins.rooms.is_empty() {
        return;
    }

    let rooms = lying(&whereabouts, &parts);
    let stays = |entity| whereabouts.is_carried_by_none_of(entity, &bodies);

    let still: BTreeMap<Entity, Lying> = rooms
        .iter()
        .filter(|(entity, _)| stays(*entity))
        .map(|(entity, (_, lies))| (*entity, *lies))
        .collect();

    basins.sounded.follow_at_rest(&still, &groundwork, stays);
    basins.take_what_lies(rooms.into_iter(), |_, _| Found::AtRest);

    for (_, room) in &mut basins.rooms {
        room.stands_now(None);
    }
}

fn lying<'a>(
    whereabouts: &Whereabouts<'_, '_>,
    parts: &'a Query<'_, '_, Rooms<'_>>,
) -> Vec<(Entity, (&'a Basin, Lying))> {
    let parts = parts
        .iter()
        .map(|(entity, basin, id)| (id, entity, basin))
        .collect();

    told_in_order(parts)
        .map(|(entity, basin)| {
            let lies = Lying::of(basin, &whereabouts.standing(entity));

            (entity, (basin, lies))
        })
        .collect()
}

pub fn water_runs(
    mut basins: ResMut<'_, Basins>,
    physics: Res<'_, Physics>,
    clock: Res<'_, Clock>,
    ways: Ways<'_, '_>,
    mut parts: Query<'_, '_, &mut Basin>,
) {
    let gravity = wide(physics.world.gravity).length();
    let seconds = clock.passed.as_secs_f64();

    if basins.rooms.is_empty() || gravity <= 0.0 || seconds <= 0.0 {
        return;
    }

    let opened = basins.opened(&ways, &physics);

    basins.run(&opened, (gravity, seconds));

    if basins.are_told_of {
        return;
    }

    for (entity, room) in basins.all() {
        if let Ok(mut basin) = parts.get_mut(entity)
            && basin.holds != room.holds
        {
            basin.holds = room.holds;
        }
    }
}
