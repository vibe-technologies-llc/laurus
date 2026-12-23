pub mod flat;
mod loosened;
#[cfg(test)]
pub mod tests;
mod through;
mod waiting;

use std::{
    collections::{BTreeMap, BTreeSet},
    f64::consts::PI,
    sync::Arc,
};

use bevy_ecs::{
    component::Component,
    entity::Entity,
    hierarchy::{ChildOf, Children},
    query::{Or, With, Without},
    world::{EntityWorldMut, World},
};
use glam::DVec3;
use laurus_asset::{Chip, MOST_CHIPS};
use laurus_physics::{
    Blow, Body, Borne, Breaks, Cuts, Moving, Plane, Pressed, Shard, Solid, jolted, strikers_of,
    weighs,
};
use laurus_scene::{Clock, FlatShape, Id, Known, Model, Place, Sprite, Standing, Static};

pub use self::waiting::{AboutToBreak, STRIKERS, WHO};
use self::{
    flat::{cut_of, flat_pieces_are_formed},
    loosened::{
        Piece, Thrown, comes_loose, held_below, is_reached, joules_of, kept_within, kilograms_near,
        thrown,
    },
    through::Through,
    waiting::Felt,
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

#[derive(Default)]
struct GivenBack(BTreeMap<Entity, Given>);

#[derive(Default)]
struct Given {
    lost: DVec3,
    gets_back: DVec3,
}

struct Due {
    whole: Entity,
    struck_at: Entity,
    since: u64,
    felt: Option<Felt>,
}

struct Whole {
    entity: Entity,
    breaks: Breaks,
    stands: Standing,
    chips: Arc<Vec<Chip>>,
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

fn felt_by(world: &mut World, entity: Entity, struck_over: f64) -> Option<Felt> {
    let struck = world
        .entity_mut(entity)
        .take::<Struck>()
        .into_iter()
        .flat_map(|Struck(blows)| blows)
        .map(Felt::of_nobody);
    let jolted = jolted(world, entity).map(|Pressed { blow, joules }| Felt {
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

fn felt_until_now(world: &mut World, entity: Entity, struck_over: f64) -> Option<(u64, Felt)> {
    let now = world.resource::<Clock>().steps;

    let felt = felt_by(world, entity, struck_over);
    let waited = world.entity_mut(entity).take::<AboutToBreak>();
    let since = waited.as_ref().map_or(now, |waited| waited.since);
    let waited = waited.map(|waited| waited.felt(&stands_now(world, entity), now));

    Some((since, hardest(waited.into_iter().chain(felt))?))
}

pub fn about_to_break(world: &mut World) -> Vec<(Entity, AboutToBreak)> {
    let now = world.resource::<Clock>().steps;

    let mut struck = world.query_filtered::<(Entity, &Struck), Without<AboutToBreak>>();
    let mut waiting = world.query::<(Entity, &AboutToBreak)>();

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
        let times = (felt.hardness() / f64::from(self.breaks.struck_over).max(LEAST_BLOW)).cbrt();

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
                &self.chips,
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
        let of_the_chips: f64 = self
            .chips
            .iter()
            .map(|chip| f64::from(chip.cubic_metres))
            .sum();

        of_the_chips * f64::from(self.stands.scale()).powi(3)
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

    fn thrown_by(&self, through: &Through, pieces: &[Piece], metres_reached: f64) -> Vec<Thrown> {
        let carried: Vec<Thrown> = pieces
            .iter()
            .map(|piece| Thrown {
                velocity: self.velocity + self.spin.cross(piece.at - self.about),
                spin: self.spin,
            })
            .collect();
        let joules =
            (joules_of(pieces, &carried) + through.joules) * SHARE_OF_ENERGY_BREAKING_LEAVES;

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

impl Given {
    fn goes_on_from(&self, velocity: DVec3) -> DVec3 {
        let fastest = velocity.length().max((velocity + self.lost).length());

        (velocity + self.gets_back).clamp_length_max(fastest)
    }
}

impl GivenBack {
    fn is_given(&mut self, felt: &Felt, through: &Through) {
        for striker in &felt.strikers {
            let lost = striker.impulse / striker.kilograms;
            let given = self.0.entry(striker.entity).or_default();

            given.lost += lost;
            given.gets_back += lost * through.given_back;
        }
    }

    fn goes_on(self, world: &mut World) {
        for (striker, given) in self.0 {
            let is_loose = world
                .get::<Body>(striker)
                .is_some_and(|body| !body.is_led());

            if let Some(mut moving) = world.get_mut::<Moving>(striker).filter(|_| is_loose) {
                moving.velocity = given.goes_on_from(moving.velocity.as_dvec3()).as_vec3();
            }
        }
    }
}

fn falls(
    world: &mut World,
    (whole, felt): (&Whole, &Felt),
    metres_reached: f64,
    (drifts, body): (&Drifts, &Body),
    falling: &[Falls],
) -> Through {
    let now = seconds_now(world);
    let goes_after = f64::from(whole.breaks.goes_after);

    let goes_at = (goes_after > 0.0).then_some(now + goes_after);
    let is_struck_through = !drifts.is_loose && !felt.strikers.is_empty();
    let slips_until = is_struck_through.then_some(now + SECONDS_PIECES_SLIP_PAST_ONE_ANOTHER);
    let pieces: Vec<Piece> = falling.iter().map(|falls| falls.piece).collect();
    let struck_over = f64::from(whole.breaks.struck_over);

    let through = drifts.is_gone_through(felt, struck_over, &pieces, metres_reached);

    for (falls, thrown) in falling
        .iter()
        .zip(drifts.thrown_by(&through, &pieces, metres_reached))
    {
        let mut entity = world.entity_mut(falls.entity);

        if let Some(mut shard) = entity.get_mut::<Shard>() {
            shard.loose_since = Some(now);
            shard.goes_at = goes_at;
            shard.slips_until = slips_until;
        }

        entity.remove::<(AboutToBreak, Borne, Static)>().insert((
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
        if world.get::<Body>(child).is_some() || world.get::<Place>(child).is_none() {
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

fn breaks_apart(
    world: &mut World,
    whole: &Whole,
    wears: &Wears,
    felt: &Felt,
    given_back: &mut GivenBack,
) {
    let solid = world.get::<Solid>(whole.entity).cloned();
    let body = world.get::<Body>(whole.entity).cloned();
    let is_static = world.get::<Static>(whole.entity).is_some();
    let is_loose = body.as_ref().is_some_and(|body| !body.is_led());

    let all: BTreeSet<u32> = (0..whole.chips.len() as u32).collect();
    let Loosened {
        pieces,
        metres_reached,
    } = whole.loosens(&all, felt, !is_loose);

    if pieces.is_empty() {
        return;
    }

    let solid = Solid {
        shape: HULL.to_owned(),
        lets_through: false,
        is_climbed: false,
        ..solid.unwrap_or_default()
    };
    let said_to_weigh = body.as_ref().and_then(|body| body.kilograms).map(f64::from);
    let kilograms = said_to_weigh.or_else(|| weighs(world, whole.entity));
    let density = kilograms.map_or(f64::from(solid.density), |kilograms| {
        kilograms / whole.cubic_metres()
    });
    let moving = world
        .get::<Moving>(whole.entity)
        .copied()
        .unwrap_or_default();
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
    let children: Vec<Entity> = world
        .get::<Children>(whole.entity)
        .into_iter()
        .flatten()
        .copied()
        .collect();

    let borne = world
        .get::<Borne>(whole.entity)
        .copied()
        .unwrap_or_default();
    let borne = if felt.is_borne_already {
        borne.before(&felt.blow)
    } else {
        borne
    };

    world
        .entity_mut(whole.entity)
        .remove::<(Model, FlatShape, Sprite, Solid, Body, Moving, Borne)>();

    if let Some(mut breaks) = world.get_mut::<Breaks>(whole.entity)
        && !breaks.is_broken
    {
        breaks.is_broken = true;
    }

    let shards: BTreeMap<u32, Entity> = (0..)
        .zip(&*whole.chips)
        .map(|(number, chip)| {
            let mut shard = world.spawn((
                Standing::default(),
                Place {
                    at: chip.middle.map(f64::from),
                    ..Place::default()
                },
                Shard {
                    number,
                    pieces: whole.cuts.pieces,
                    seed: whole.cuts.seed,
                    through: whole.cuts.through.map(|through| through.written()),
                    inside: whole.breaks.inside,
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
        ..body.unwrap_or_default()
    };

    let through = falls(
        world,
        (whole, felt),
        metres_reached,
        (&drifts, &body),
        &falling,
    );

    given_back.is_given(felt, &through);
    hangs_from_the_nearest_piece(world, whole, children, &shards);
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
        &falling,
    );

    given_back.is_given(felt, &through);
}

impl Due {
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

        let stands = stands_now(world, self.whole);
        let whole = Whole {
            entity: self.whole,
            breaks,
            stands,
            middle: middle_of(&chips, &stands),
            chips,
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

        if self.struck_at == self.whole {
            breaks_apart(world, &whole, &wears, &felt, given_back);
        } else {
            breaks_further(world, &whole, &felt, given_back);
        }
    }
}

fn wholes_due(world: &mut World) -> Vec<Due> {
    let mut whole = world.query_filtered::<(Entity, &Breaks), WearsWhatBreaks>();

    let mut may_break: Vec<(Entity, f64, bool)> = whole
        .iter(world)
        .map(|(entity, breaks)| (entity, f64::from(breaks.struck_over), breaks.is_broken))
        .collect();

    may_break.sort_by_key(|(entity, ..)| *entity);

    may_break
        .into_iter()
        .filter_map(|(entity, struck_over, is_broken_by_hand)| {
            let felt = felt_until_now(world, entity, struck_over);

            if !is_broken_by_hand && felt.is_none() {
                return None;
            }

            let (since, felt) = felt.unzip();

            Some(Due {
                whole: entity,
                struck_at: entity,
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
        let Some(struck_over) = world
            .get::<Breaks>(whole)
            .map(|breaks| f64::from(breaks.struck_over))
        else {
            continue;
        };
        let Some((since, felt)) = felt_until_now(world, shard, struck_over) else {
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

    let mut given_back = GivenBack::default();
    let mut broken = 0;

    for due in in_turn(world, due) {
        let chips = match due.cut(world) {
            Some(Cut::Into(chips)) => chips,
            Some(Cut::NotAtAll) => continue,

            None => {
                due.waits(world);

                continue;
            }
        };
        let holds_together = if due.struck_at == due.whole {
            chips.len()
        } else {
            standing_shards(world, due.whole).len()
        };

        if broken > 0 && broken + holds_together > MOST_PIECES_BROKEN_IN_A_STEP {
            due.waits(world);
        } else {
            broken += holds_together;
            due.breaks(world, chips, &mut given_back);
        }
    }

    given_back.goes_on(world);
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

pub fn is_struck(world: &mut World, entity: Entity, blow: Blow) -> bool {
    let breaks = world.get::<Breaks>(entity).or_else(|| {
        let above = world.get::<ChildOf>(entity)?;

        world.get::<Breaks>(above.parent())
    });
    let Some(struck_over) = breaks.map(|breaks| f64::from(breaks.struck_over)) else {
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
