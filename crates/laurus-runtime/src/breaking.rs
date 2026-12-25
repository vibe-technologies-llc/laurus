pub mod flat;
mod further;
mod given_back;
mod let_go;
mod loosened;
mod strikes;
#[cfg(test)]
pub mod tests;
mod through;
mod waiting;

use std::{
    collections::{BTreeMap, BTreeSet},
    f64::consts::PI,
    ops::Range,
    sync::Arc,
};

use bevy_ecs::{
    change_detection::DetectChangesMut,
    component::Component,
    entity::Entity,
    hierarchy::{ChildOf, Children},
    query::{Or, With, Without},
    world::{EntityWorldMut, World},
};
use glam::{DVec3, Vec3};
use laurus_asset::{Chip, InLevels, MOST_CHIPS};
use laurus_core::Further;
use laurus_physics::{
    Blow, Body, Borne, Breaks, Cuts, Hangs, Load, Moving, Plane, Pressed, Shard, Solid, Weighing,
    gives_way_under, jolted, strikers_of, weighs,
};
use laurus_scene::{
    Clock, EvenAtRest, FlatShape, Id, Known, Model, OutOfPlay, Place, Sprite, Standing, Static,
};

use self::{
    flat::{cut_of, flat_pieces_are_formed},
    further::{BreaksFurther, what_lies_loose_due},
    given_back::GivenBack,
    let_go::{goes_out, hangs_from, holds_water, lets_go, lets_go_of_bodies},
    loosened::{
        Piece, Thrown, comes_loose, held_below, is_reached, joules_of, kept_within, kilograms_near,
        thrown,
    },
    strikes::are_told,
    through::Through,
    waiting::Felt,
};
pub use self::{
    let_go::vessels_drain,
    waiting::{AboutToBreak, STRIKERS, WHO},
};
use crate::{
    game::STEP,
    models::broken::{Cut, Cuttings, looked_through},
    motion::stands_now,
    ragdolls::is_told_from_elsewhere,
    verbs::tells_it_and_all_above,
};

pub const MOST_LOOSE_PIECES: usize = 512;

const MOST_PIECES_BROKEN_IN_A_STEP: usize = MOST_CHIPS;

const SECONDS_A_PIECE_TAKES_TO_GO: f64 = 0.75;
const SECONDS_PIECES_SLIP_PAST_ONE_ANOTHER: f64 = 0.15;
const LEAST_SCALE_OF_A_PIECE: f32 = 0.02;
const MOST_TIMES_ITS_REACH: f64 = 6.0;
const LEAST_BLOW: f64 = 1e-3;
const SHARE_OF_ENERGY_BREAKING_LEAVES: f64 = 0.6;
const BROKE: &str = "broke";
const HULL: &str = "hull";
const PIECE: &str = "piece";
const MOST_OF_ONE_NAME: usize = 64;

#[derive(Clone, Debug, Default, PartialEq, Component)]
pub struct Struck(Vec<Blow>);

struct Due {
    whole: Entity,
    struck_at: Entity,
    number: u32,
    is_a_loose_piece: bool,
    since: u64,
    felt: Option<Felt>,
}

struct TornFrom {
    place: Place,
    middle: Vec3,
}

struct Whole {
    entity: Entity,
    struck_at: Entity,
    torn_from: Option<TornFrom>,
    breaks: Breaks,
    gives_way_over: f64,
    stands: Standing,
    chips: Arc<Vec<Chip>>,
    pieces: Range<usize>,
    middle: DVec3,
    cuts: Cuts,
    plane: Option<Plane>,
}

type WearsWhatBreaks = Or<(With<Model>, With<FlatShape>, With<Sprite>)>;

enum Wears {
    Model(Model),
    Shape(FlatShape),
    Sprite(Sprite),
}

struct Loosened {
    pieces: BTreeSet<u32>,
    metres_reached: f64,
}

struct Drifts {
    is_loose: bool,
    about: DVec3,
    velocity: DVec3,
    spin: DVec3,
}

struct Falls {
    entity: Entity,
    piece: Piece,
}

fn seconds_now(world: &World) -> f64 {
    world.resource::<Clock>().steps as f64 * STEP.as_secs_f64()
}

fn hardest(felt: impl IntoIterator<Item = Felt>) -> Option<Felt> {
    felt.into_iter()
        .max_by(|one, other| one.hardness().total_cmp(&other.hardness()))
}

fn felt_by(
    world: &mut World,
    entity: Entity,
    (struck_over, jolted): (f64, Option<Pressed>),
) -> Option<Felt> {
    let struck = world
        .entity_mut(entity)
        .take::<Struck>()
        .into_iter()
        .flat_map(|Struck(blows)| blows)
        .map(Felt::of_nobody);
    let jolted = jolted.map(|Pressed { blow, joules, .. }| Felt {
        joules,
        is_borne_already: true,
        ..Felt::of_nobody(blow)
    });

    let felt = hardest(struck.chain(jolted)).filter(|felt| felt.hardness() >= struck_over)?;
    let strikers = if felt.is_borne_already {
        strikers_of(world, entity)
    } else {
        Vec::new()
    };

    Some(Felt { strikers, ..felt })
}

fn given_way_under(world: &mut World, entity: Entity, carries_up_to: f32) -> Option<Felt> {
    if carries_up_to <= 0.0 {
        return None;
    }

    let Load { at, impulse } = gives_way_under(world, entity, f64::from(carries_up_to))?;

    Some(Felt {
        joules: 0.0,
        ..Felt::of_nobody(Blow { at, impulse })
    })
}

fn felt_until_now(
    world: &mut World,
    entity: Entity,
    (struck_over, jolted): (f64, Option<Pressed>),
    under_its_load: Option<Felt>,
) -> Option<(u64, Felt)> {
    let now = world.resource::<Clock>().steps;

    let felt = felt_by(world, entity, (struck_over, jolted));
    let waited = world.entity_mut(entity).take::<AboutToBreak>();
    let since = waited.as_ref().map_or(now, |waited| waited.since);
    let waited = waited.map(|waited| waited.felt(&stands_now(world, entity), now));

    Some((
        since,
        hardest(waited.into_iter().chain(felt).chain(under_its_load))?,
    ))
}

pub fn about_to_break(world: &mut World) -> Vec<(Entity, AboutToBreak)> {
    let now = world.resource::<Clock>().steps;

    let mut struck =
        world.query_filtered::<(Entity, &Struck), (Without<AboutToBreak>, EvenAtRest)>();
    let mut waiting = world.query_filtered::<(Entity, &AboutToBreak), EvenAtRest>();

    let struck = struck.iter(world).filter_map(|(entity, Struck(blows))| {
        let felt = hardest(blows.iter().copied().map(Felt::of_nobody))?;

        Some((
            entity,
            AboutToBreak::since(now, &stands_now(world, entity), felt),
        ))
    });

    waiting
        .iter(world)
        .map(|(entity, waiting)| (entity, waiting.clone()))
        .chain(struck)
        .collect()
}

fn middle_of(chips: &[Chip], stands: &Standing) -> DVec3 {
    let (weighed, whole) = chips
        .iter()
        .fold((DVec3::ZERO, 0.0), |(weighed, whole), chip| {
            let cubic_metres = f64::from(chip.cubic_metres);

            (
                weighed + stands.point(chip.middle.into()) * cubic_metres,
                whole + cubic_metres,
            )
        });

    weighed / whole
}

fn standing_shards(world: &World, whole: Entity) -> BTreeMap<u32, Entity> {
    world
        .get::<Children>(whole)
        .into_iter()
        .flatten()
        .filter_map(|child| {
            let shard = world.get::<Shard>(*child)?;

            (shard.loose_since.is_none()).then_some((shard.number, *child))
        })
        .collect()
}

impl Wears {
    fn on(world: &World, entity: Entity) -> Option<Self> {
        let entity = world.entity(entity);

        entity
            .get()
            .cloned()
            .map(Self::Model)
            .or_else(|| entity.get().cloned().map(Self::Shape))
            .or_else(|| entity.get().cloned().map(Self::Sprite))
    }

    fn is_worn_by(&self, piece: &mut EntityWorldMut<'_>) {
        match self {
            Self::Model(model) => piece.insert(model.clone()),
            Self::Shape(shape) => piece.insert(shape.clone()),
            Self::Sprite(sprite) => piece.insert(sprite.clone()),
        };
    }
}

impl Whole {
    fn reach_of(&self, felt: &Felt) -> f64 {
        let times = (felt.hardness() / self.gives_way_over.max(LEAST_BLOW)).cbrt();

        f64::from(self.breaks.reaches) * times.clamp(1.0, MOST_TIMES_ITS_REACH)
    }

    fn loosens(&self, standing: &BTreeSet<u32>, felt: &Felt, holds: bool) -> Loosened {
        let scale = f64::from(self.stands.scale()).max(f64::EPSILON);
        let metres_reached = self.reach_of(felt);
        let at = self
            .stands
            .place_of(&Standing {
                at: felt.blow.at,
                ..self.stands
            })
            .at;

        let at = DVec3::from(at).as_vec3();
        let reach = (metres_reached / scale) as f32;

        let holds = holds && self.breaks.holds_below > 0.0;
        let lies_on_the_ground = self.plane.is_some_and(Plane::is_seen_from_above);

        if holds && lies_on_the_ground {
            return Loosened {
                pieces: standing
                    .iter()
                    .copied()
                    .filter(|number| is_reached(&self.chips, *number, at, reach))
                    .collect(),
                metres_reached,
            };
        }

        let held = if holds {
            held_below(
                self.chips.of_the_whole(),
                (f64::from(self.breaks.holds_below) / scale) as f32,
            )
        } else {
            BTreeSet::new()
        };

        Loosened {
            pieces: comes_loose(&self.chips, (standing, &held), at, reach),
            metres_reached,
        }
    }

    fn piece(&self, number: u32, density: f64) -> Option<Piece> {
        let chip = self.chips.get(number as usize)?;
        let cubic_metres = f64::from(chip.cubic_metres) * f64::from(self.stands.scale()).powi(3);

        Some(Piece {
            at: self.as_deep_as_it_is_felt(self.stands.point(chip.middle.into())),
            kilograms: cubic_metres * density,
            round: (cubic_metres * 0.75 / PI).cbrt(),
        })
    }

    fn cubic_metres(&self) -> f64 {
        let of_the_chips: f64 = self.chips[self.pieces.clone()]
            .iter()
            .map(|chip| f64::from(chip.cubic_metres))
            .sum();

        of_the_chips * f64::from(self.stands.scale()).powi(3)
    }

    fn holds(&self, chip: &Chip) -> Place {
        let Some(TornFrom { place, middle }) = &self.torn_from else {
            return Place {
                at: chip.middle.map(f64::from),
                ..Place::default()
            };
        };
        let within = Standing::default().with(place);

        Place {
            at: within.point(Vec3::from(chip.middle) - *middle).to_array(),
            ..place.clone()
        }
    }

    fn as_deep_as_it_is_felt(&self, at: DVec3) -> DVec3 {
        if self.plane.is_some() {
            at.with_z(self.middle.z)
        } else {
            at
        }
    }

    fn as_it_is_felt(&self, felt: Felt) -> Felt {
        let impulse = if self.plane.is_some() {
            felt.blow.impulse.with_z(0.0)
        } else {
            felt.blow.impulse
        };

        Felt {
            blow: Blow {
                at: self.as_deep_as_it_is_felt(felt.blow.at),
                impulse,
            },
            ..felt
        }
    }
}

impl Drifts {
    fn is_gone_through(
        &self,
        felt: &Felt,
        struck_over: f64,
        pieces: &[Piece],
        reach: f64,
    ) -> Through {
        let weighs = || pieces.iter().map(|piece| piece.kilograms).sum();

        through::Struck {
            blow: &felt.blow,
            joules: felt.joules,
            strikers: &felt.strikers,
            went: self.velocity,
            kilograms: self.is_loose.then(weighs),
            breaks_over: struck_over,
            near: kilograms_near(pieces, felt.blow.at, reach),
        }
        .goes_through()
    }

    fn thrown_by(
        &self,
        (through, joules_handed_on): (&Through, f64),
        pieces: &[Piece],
        metres_reached: f64,
    ) -> Vec<Thrown> {
        let carried: Vec<Thrown> = pieces
            .iter()
            .map(|piece| Thrown {
                velocity: self.velocity + self.spin.cross(piece.at - self.about),
                spin: self.spin,
            })
            .collect();
        let brought = joules_of(pieces, &carried) + through.joules;
        let joules = (brought - joules_handed_on).max(0.0) * SHARE_OF_ENERGY_BREAKING_LEAVES;

        let thrown: Vec<Thrown> = carried
            .into_iter()
            .zip(thrown(pieces, &through.blow, metres_reached))
            .map(|(carried, thrown)| Thrown {
                velocity: carried.velocity + thrown.velocity,
                spin: carried.spin + thrown.spin,
            })
            .collect();
        let together = if self.is_loose {
            let kilograms: f64 = pieces.iter().map(|piece| piece.kilograms).sum();
            let carried: DVec3 = pieces
                .iter()
                .zip(&thrown)
                .map(|(piece, thrown)| thrown.velocity * piece.kilograms)
                .sum();

            carried / kilograms
        } else {
            DVec3::ZERO
        };

        kept_within(joules, pieces, (together, thrown))
    }
}

fn falls(
    world: &mut World,
    (whole, felt): (&Whole, &Felt),
    metres_reached: f64,
    (drifts, body): (&Drifts, &Body),
    (falling, joules_handed_on): (&[Falls], f64),
) -> Through {
    let now = seconds_now(world);
    let goes_after = f64::from(whole.breaks.goes_after);

    let goes_at = (goes_after > 0.0).then_some(now + goes_after);
    let is_struck_through = !drifts.is_loose && !felt.strikers.is_empty();
    let slips_until = is_struck_through.then_some(now + SECONDS_PIECES_SLIP_PAST_ONE_ANOTHER);
    let pieces: Vec<Piece> = falling.iter().map(|falls| falls.piece).collect();

    let through = drifts.is_gone_through(felt, whole.gives_way_over, &pieces, metres_reached);

    for (falls, thrown) in
        falling
            .iter()
            .zip(drifts.thrown_by((&through, joules_handed_on), &pieces, metres_reached))
    {
        let mut entity = world.entity_mut(falls.entity);

        if let Some(mut shard) = entity.get_mut::<Shard>() {
            shard.loose_since = Some(now);
            shard.goes_at = goes_at;
            shard.slips_until = slips_until;
        }

        entity
            .remove::<(AboutToBreak, Borne, Static, Weighing)>()
            .insert((
                Body {
                    kilograms: Some(falls.piece.kilograms as f32),
                    ..body.clone()
                },
                Moving {
                    velocity: thrown.velocity.as_vec3(),
                    spin: thrown.spin.as_vec3(),
                },
            ));
    }

    tells_it_and_all_above(world, whole.entity, BROKE);

    through
}

fn name_of_a_piece(world: &World, whole: Entity, number: u32) -> Option<Id> {
    let whole = world.get::<Id>(whole)?;
    let known = world.resource::<Known>();

    (1..=MOST_OF_ONE_NAME)
        .map_while(|nth| {
            Id::new(&if nth == 1 {
                format!("{}-{PIECE}-{number}", whole.as_str())
            } else {
                format!("{}-{PIECE}-{number}-{nth}", whole.as_str())
            })
        })
        .find(|id| known.entity(id).is_none())
}

fn hangs_from_the_nearest_piece(
    world: &mut World,
    whole: &Whole,
    children: Vec<Entity>,
    shards: &BTreeMap<u32, Entity>,
) {
    for child in children {
        if world.get::<Body>(child).is_some()
            || world.get::<Place>(child).is_none()
            || holds_water(world, child)
        {
            continue;
        }

        let stands = stands_now(world, child);
        let nearest = shards.iter().min_by(|(one, _), (other, _)| {
            let away = |number: u32| {
                whole
                    .chips
                    .get(number as usize)
                    .map_or(f64::INFINITY, |chip| {
                        whole.stands.point(chip.middle.into()).distance(stands.at)
                    })
            };

            away(**one).total_cmp(&away(**other))
        });
        let Some((_, shard)) = nearest else {
            continue;
        };

        let place = stands_now(world, *shard).place_of(&stands);

        world.entity_mut(child).insert((place, ChildOf(*shard)));
    }
}

fn stays_with_the_whole(world: &mut World, whole: Entity, piece: Entity) {
    let left: Vec<Entity> = world
        .get::<Children>(piece)
        .into_iter()
        .flatten()
        .copied()
        .collect();

    for child in left {
        hangs_from(world, child, whole);
    }
}

fn breaks_apart(
    world: &mut World,
    whole: &Whole,
    wears: &Wears,
    felt: Felt,
    given_back: &mut GivenBack,
) {
    let struck_at = whole.struck_at;
    let solid = world.get::<Solid>(struck_at).cloned();
    let body = world.get::<Body>(struck_at).cloned();
    let is_static = world.get::<Static>(struck_at).is_some();
    let is_loose = body.as_ref().is_some_and(|body| !body.is_led());

    let all: BTreeSet<u32> = whole.pieces.clone().map(|number| number as u32).collect();
    let Loosened {
        pieces,
        metres_reached,
    } = whole.loosens(&all, &felt, !is_loose);

    if pieces.is_empty() {
        return;
    }

    let solid = solid.unwrap_or_default();
    let said_to_weigh = body.as_ref().and_then(|body| body.kilograms).map(f64::from);
    let kilograms = said_to_weigh.or_else(|| weighs(world, struck_at));
    let density = kilograms.map_or(f64::from(solid.density), |kilograms| {
        kilograms / whole.cubic_metres()
    });
    let is_told_by_its_weight = said_to_weigh.is_some() && whole.torn_from.is_none();

    let made_of = if is_told_by_its_weight {
        density as f32
    } else {
        solid.density
    };
    let solid = Solid {
        shape: HULL.to_owned(),
        lets_through: false,
        is_climbed: false,
        density: made_of,
        ..solid
    };
    let moving = world.get::<Moving>(struck_at).copied().unwrap_or_default();
    let of_the_blow = if is_loose && felt.is_borne_already {
        felt.blow.impulse / (density * whole.cubic_metres())
    } else {
        DVec3::ZERO
    };

    let drifts = Drifts {
        is_loose,
        about: whole.middle,
        velocity: moving.velocity.as_dvec3() - of_the_blow,
        spin: moving.spin.as_dvec3(),
    };
    let (felt, joules_handed_on) = if whole.torn_from.is_some() {
        given_back.has_had_its_share(struck_at, felt, density * whole.cubic_metres())
    } else {
        (felt, 0.0)
    };
    let children: Vec<Entity> = world
        .get::<Children>(struck_at)
        .into_iter()
        .flatten()
        .copied()
        .collect();

    let borne = world.get::<Borne>(struck_at).copied().unwrap_or_default();
    let borne = if felt.is_borne_already {
        borne.before(&felt.blow)
    } else {
        borne
    };

    world.entity_mut(struck_at).remove::<(
        Model,
        FlatShape,
        Sprite,
        Solid,
        Body,
        Moving,
        Borne,
        Weighing,
    )>();

    if let Some(mut breaks) = world.get_mut::<Breaks>(whole.entity)
        && !breaks.is_broken
    {
        breaks.is_broken = true;
    }

    let shards: BTreeMap<u32, Entity> = all
        .iter()
        .zip(&whole.chips[whole.pieces.clone()])
        .map(|(number, chip)| {
            let number = *number;
            let mut shard = world.spawn((
                Standing::default(),
                whole.holds(chip),
                Shard {
                    number,
                    pieces: whole.cuts.pieces,
                    seed: whole.cuts.seed,
                    through: whole.cuts.through.map(|through| through.written()),
                    inside: whole.breaks.inside,
                    further: whole.cuts.further.map_or(0, Further::times),
                    further_into: whole
                        .cuts
                        .further
                        .map_or_else(|| Shard::default().further_into, Further::pieces),
                    ..Shard::default()
                },
                solid.clone(),
                ChildOf(whole.entity),
            ));

            wears.is_worn_by(&mut shard);

            if is_static {
                shard.insert(Static::default());
            }

            shard.insert(borne);

            let shard = shard.id();

            if let Some(id) = name_of_a_piece(world, whole.entity, number) {
                world.entity_mut(shard).insert(id);
            }

            (number, shard)
        })
        .collect();

    if !matches!(wears, Wears::Model(_)) {
        flat_pieces_are_formed(world);
    }

    let falling: Vec<Falls> = pieces
        .iter()
        .filter_map(|number| {
            Some(Falls {
                entity: *shards.get(number)?,
                piece: whole.piece(*number, density)?,
            })
        })
        .collect();
    let body = Body {
        moves: Body::default().moves,
        heavy_at: None,
        hard_to_turn: Body::default().hard_to_turn,
        ..body.unwrap_or_default()
    };

    let through = falls(
        world,
        (whole, &felt),
        metres_reached,
        (&drifts, &body),
        (&falling, joules_handed_on),
    );

    given_back.is_given(&felt, &through);
    hangs_from_the_nearest_piece(world, whole, children, &shards);

    if whole.torn_from.is_some() {
        stays_with_the_whole(world, whole.entity, struck_at);
        world.entity_mut(struck_at).despawn();

        return;
    }

    if whole.breaks.hangs() == Hangs::GoesOut {
        goes_out(world, whole.entity);
    }

    lets_go_of_what_hangs(world, whole, &falling);
}

fn lets_go_of_what_hangs(world: &mut World, whole: &Whole, falling: &[Falls]) {
    for falls in falling {
        lets_go(world, whole.entity, falls.entity, whole.breaks.hangs());
    }
}

fn breaks_further(world: &mut World, whole: &Whole, felt: &Felt, given_back: &mut GivenBack) {
    let shards = standing_shards(world, whole.entity);
    let standing: BTreeSet<u32> = shards.keys().copied().collect();
    let Loosened {
        pieces,
        metres_reached,
    } = whole.loosens(&standing, felt, true);

    let falling: Vec<Falls> = pieces
        .iter()
        .filter_map(|number| {
            let entity = *shards.get(number)?;
            let density = f64::from(world.get::<Solid>(entity)?.density);

            Some(Falls {
                entity,
                piece: whole.piece(*number, density)?,
            })
        })
        .collect();

    if falling.is_empty() {
        return;
    }

    let stands_still = Drifts {
        is_loose: false,
        about: whole.stands.at,
        velocity: DVec3::ZERO,
        spin: DVec3::ZERO,
    };

    let through = falls(
        world,
        (whole, felt),
        metres_reached,
        (&stands_still, &Body::default()),
        (&falling, 0.0),
    );

    given_back.is_given(felt, &through);
    lets_go_of_what_hangs(world, whole, &falling);
}

impl Due {
    fn is_taken_apart(&self) -> bool {
        self.struck_at == self.whole || self.is_a_loose_piece
    }

    fn struck_from(&self) -> Entity {
        if self.is_a_loose_piece {
            self.struck_at
        } else {
            self.whole
        }
    }

    fn torn_from(&self, world: &World, chips: &[Chip]) -> Option<TornFrom> {
        let chip = chips
            .get(self.number as usize)
            .filter(|_| self.is_a_loose_piece)?;

        Some(TornFrom {
            place: world.get::<Place>(self.struck_at)?.clone(),
            middle: chip.middle.into(),
        })
    }

    fn pieces(&self, chips: &[Chip]) -> Range<usize> {
        if self.is_a_loose_piece {
            chips.pieces_of(self.number as usize)
        } else {
            0..chips.of_the_whole().len()
        }
    }

    fn holds_together(&self, world: &World, chips: &[Chip]) -> usize {
        if self.is_taken_apart() {
            self.pieces(chips).len()
        } else {
            standing_shards(world, self.whole).len()
        }
    }

    fn waits(self, world: &mut World) {
        let stands = stands_now(world, self.struck_at);

        if let Some(felt) = self.felt {
            world
                .entity_mut(self.struck_at)
                .insert(AboutToBreak::since(self.since, &stands, felt));
        }
    }

    fn cut(&self, world: &mut World) -> Option<Cut> {
        let Some(model) = world.get::<Model>(self.struck_at) else {
            return cut_of(world, self.struck_at);
        };

        world
            .resource::<Cuttings>()
            .of(model.dress(), self.cuts(world)?)
            .cloned()
    }

    fn cuts(&self, world: &World) -> Option<Cuts> {
        if let Some(shard) = world.get::<Shard>(self.struck_at) {
            return Some(shard.cuts());
        }

        let breaks = world.get::<Breaks>(self.whole)?;

        Some(breaks.cuts(looked_through(world, self.whole)))
    }

    fn breaks(self, world: &mut World, chips: Arc<Vec<Chip>>, given_back: &mut GivenBack) {
        let (Some(breaks), Some(wears), Some(cuts)) = (
            world.get::<Breaks>(self.whole).cloned(),
            Wears::on(world, self.struck_at),
            self.cuts(world),
        ) else {
            return;
        };

        let torn_from = self.torn_from(world, &chips);
        let stands = stands_now(world, self.struck_from());

        let stands = torn_from.as_ref().map_or(stands, |torn| Standing {
            at: stands.point(-torn.middle),
            ..stands
        });
        let pieces = self.pieces(&chips);
        let is_taken_apart = self.is_taken_apart();
        let gives_way_over = f64::from(if self.is_a_loose_piece {
            breaks.further_over
        } else {
            breaks.struck_over
        });

        let whole = Whole {
            entity: self.whole,
            struck_at: self.struck_at,
            torn_from,
            breaks,
            gives_way_over,
            stands,
            middle: middle_of(&chips[pieces.clone()], &stands),
            chips,
            pieces,
            cuts,
            plane: Plane::of_the_world(world),
        };
        let felt = whole.as_it_is_felt(self.felt.unwrap_or_else(|| Felt {
            joules: 0.0,
            ..Felt::of_nobody(Blow {
                at: whole.middle,
                impulse: DVec3::ZERO,
            })
        }));

        if is_taken_apart {
            breaks_apart(world, &whole, &wears, felt, given_back);
        } else {
            breaks_further(world, &whole, &felt, given_back);
        }
    }
}

fn wholes_due(world: &mut World) -> Vec<Due> {
    let mut whole = world.query_filtered::<(Entity, &Breaks), WearsWhatBreaks>();

    let mut may_break: Vec<(Entity, f64, f32, bool)> = whole
        .iter(world)
        .map(|(entity, breaks)| {
            (
                entity,
                f64::from(breaks.struck_over),
                breaks.carries_up_to,
                breaks.is_broken,
            )
        })
        .collect();

    may_break.sort_by_key(|(entity, ..)| *entity);

    may_break
        .into_iter()
        .filter_map(|(entity, struck_over, carries_up_to, is_broken_by_hand)| {
            let jolted = jolted(world, entity);
            let under_its_load = (!is_broken_by_hand && world.get::<Solid>(entity).is_some())
                .then(|| given_way_under(world, entity, carries_up_to))
                .flatten();

            let felt = felt_until_now(world, entity, (struck_over, jolted), under_its_load);

            if !is_broken_by_hand && felt.is_none() {
                return None;
            }

            let (since, felt) = felt.unzip();

            Some(Due {
                whole: entity,
                struck_at: entity,
                number: 0,
                is_a_loose_piece: false,
                since: since.unwrap_or_default(),
                felt,
            })
        })
        .collect()
}

fn what_still_stands_due(world: &mut World) -> Vec<Due> {
    let mut standing = world
        .query_filtered::<(Entity, &Shard, &ChildOf), (WearsWhatBreaks, With<Solid>, Without<Body>)>();

    let mut standing: Vec<(Entity, Entity)> = standing
        .iter(world)
        .filter(|(_, shard, _)| shard.loose_since.is_none())
        .map(|(entity, _, above)| (above.parent(), entity))
        .collect();

    standing.sort_unstable();

    let mut due: BTreeMap<Entity, (Entity, u64, Felt)> = BTreeMap::new();

    for (whole, shard) in standing {
        let Some((struck_over, carries_up_to)) = world
            .get::<Breaks>(whole)
            .map(|breaks| (f64::from(breaks.struck_over), breaks.carries_up_to))
        else {
            continue;
        };
        let jolted = jolted(world, shard);
        let under_its_load = given_way_under(world, shard, carries_up_to);

        let Some((since, felt)) =
            felt_until_now(world, shard, (struck_over, jolted), under_its_load)
        else {
            continue;
        };

        let before = due.remove(&whole);
        let since = before
            .as_ref()
            .map_or(since, |(_, before, _)| since.min(*before));
        let (struck_at, felt) = before
            .map(|(shard, _, felt)| (shard, felt))
            .filter(|(_, before)| before.hardness() >= felt.hardness())
            .unwrap_or((shard, felt));

        due.insert(whole, (struck_at, since, felt));
    }

    due.into_iter()
        .map(|(whole, (struck_at, since, felt))| Due {
            whole,
            struck_at,
            number: 0,
            is_a_loose_piece: false,
            since,
            felt: Some(felt),
        })
        .collect()
}

fn in_turn(world: &World, mut due: Vec<Due>) -> Vec<Due> {
    due.sort_by_cached_key(|due| {
        let holds_nothing_up = due
            .felt
            .as_ref()
            .is_none_or(|felt| felt.strikers.is_empty());

        (
            due.since,
            holds_nothing_up,
            world.get::<Id>(due.whole).cloned(),
            due.whole,
            due.number,
        )
    });
    due
}

pub fn things_break(world: &mut World) {
    if is_told_from_elsewhere(world) {
        return;
    }

    let mut due = what_still_stands_due(world);

    due.append(&mut wholes_due(world));

    let (mut of_the_loose, strikes) = what_lies_loose_due(world);

    due.append(&mut of_the_loose);

    let mut given_back = GivenBack::default();
    let mut broken = 0;

    for mut due in in_turn(world, due) {
        given_back.forgets_who_broke(&mut due);

        let chips = match due.cut(world) {
            Some(Cut::Into(chips)) => chips,
            Some(Cut::NotAtAll) => continue,

            None => {
                due.waits(world);

                continue;
            }
        };
        let holds_together = due.holds_together(world, &chips);

        if holds_together == 0 {
            continue;
        }

        if broken > 0 && broken + holds_together > MOST_PIECES_BROKEN_IN_A_STEP {
            due.waits(world);
        } else {
            broken += holds_together;
            given_back.broke(due.struck_at, due.is_a_loose_piece);
            due.breaks(world, chips, &mut given_back);
        }
    }

    given_back.waits_without_who_broke(world);
    given_back.goes_on(world);
    are_told(world, strikes);
}

fn keeps_to_the_most_there_may_be(world: &mut World, now: f64) {
    let mut loose = world.query_filtered::<(Entity, &Shard, Option<&ChildOf>), With<Body>>();

    let mut loose: Vec<(f64, Option<Id>, u32, Entity)> = loose
        .iter(world)
        .filter_map(|(entity, shard, whole)| {
            let whole = whole.and_then(|whole| world.get::<Id>(whole.parent()));

            Some((shard.loose_since?, whole.cloned(), shard.number, entity))
        })
        .collect();

    let Some(too_many) = loose
        .len()
        .checked_sub(MOST_LOOSE_PIECES)
        .filter(|too_many| *too_many > 0)
    else {
        return;
    };

    loose.sort_by(
        |(one, one_of, one_number, first), (other, other_of, number, second)| {
            one.total_cmp(other)
                .then_with(|| one_of.cmp(other_of))
                .then_with(|| one_number.cmp(number))
                .then_with(|| first.cmp(second))
        },
    );

    for (.., entity) in &loose[..too_many] {
        if let Some(mut shard) = world.get_mut::<Shard>(*entity) {
            shard.goes_at = Some(shard.goes_at.map_or(now, |goes_at| goes_at.min(now)));
        }
    }
}

pub fn what_breaks_at_rest_waits_longer(world: &mut World) {
    let mut waiting = world.query_filtered::<&mut AboutToBreak, With<OutOfPlay>>();
    let mut loose = world.query_filtered::<&mut Shard, With<OutOfPlay>>();

    for mut waiting in waiting.iter_mut(world) {
        waiting.since += 1;
    }

    for mut shard in loose.iter_mut(world) {
        let shard = shard.bypass_change_detection();

        for stamped in [&mut shard.loose_since, &mut shard.goes_at] {
            *stamped = stamped.map(|at| at + STEP.as_secs_f64());
        }
    }
}

pub fn pieces_go(world: &mut World) {
    if is_told_from_elsewhere(world) {
        return;
    }

    let now = seconds_now(world);

    keeps_to_the_most_there_may_be(world, now);

    let mut shards = world.query::<(Entity, &Shard)>();

    let going: Vec<(Entity, f64)> = shards
        .iter(world)
        .filter_map(|(entity, shard)| Some((entity, now - shard.goes_at?)))
        .filter(|(_, since)| *since >= 0.0)
        .collect();

    for (entity, since) in going {
        if world.get::<Body>(entity).is_some() {
            lets_go_of_bodies(world, entity);
        }

        if since >= SECONDS_A_PIECE_TAKES_TO_GO {
            world.entity_mut(entity).despawn();

            continue;
        }

        let mut entity = world.entity_mut(entity);

        if entity.contains::<Body>() {
            entity.remove::<(Body, Solid, Moving)>();
        }

        if let Some(mut place) = entity.get_mut::<Place>() {
            place.scale =
                (1.0 - (since / SECONDS_A_PIECE_TAKES_TO_GO) as f32).max(LEAST_SCALE_OF_A_PIECE);
        }
    }
}

pub fn may_break(world: &World, entity: Entity) -> bool {
    world.get::<Breaks>(entity).is_some() || world.get::<Shard>(entity).is_some()
}

fn gives_way_over(world: &World, entity: Entity) -> Option<f64> {
    if let Some(breaks) = world.get::<Breaks>(entity) {
        return Some(f64::from(breaks.struck_over));
    }

    let above = world.get::<ChildOf>(entity)?;
    let breaks = world.get::<Breaks>(above.parent())?;
    let breaks_further = world
        .get::<Shard>(entity)
        .is_some_and(|shard| shard.loose_since.is_some() && shard.further > 0);

    if !breaks_further {
        return Some(f64::from(breaks.struck_over));
    }

    world
        .get::<BreaksFurther>(entity)
        .is_none_or(|further| further.0)
        .then(|| f64::from(breaks.further_over))
}

pub fn is_struck(world: &mut World, entity: Entity, blow: Blow) -> bool {
    let Some(struck_over) = gives_way_over(world, entity) else {
        return false;
    };

    let is_hard_enough = blow.impulse.length() >= struck_over;

    if is_hard_enough {
        world
            .entity_mut(entity)
            .entry::<Struck>()
            .or_default()
            .get_mut()
            .0
            .push(blow);
    }

    is_hard_enough
}
