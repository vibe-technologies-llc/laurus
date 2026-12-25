mod acted;
mod condition;
mod footing;
mod graph;
mod holding;
mod in_step;
mod inertia;
mod landing;
mod lying;
mod matched;
mod midway;
mod parts;
mod posture;
mod shaped;
mod space;
mod steps;
mod swings;

use std::{
    collections::{BTreeMap, BTreeSet},
    iter::successors,
    mem,
    sync::Arc,
    time::Duration,
};

use bevy_ecs::{
    change_detection::{DetectChangesMut, Mut},
    entity::{Entity, EntityHashMap, EntityHashSet},
    hierarchy::{ChildOf, Children},
    query::{Has, Or, With, Without},
    resource::Resource,
    system::{Query, SystemState},
    world::World,
};
use glam::{Affine3A, DVec3, Mat3, Quat, Vec3};
use laurus_asset::{Gone, Pairing, Rig};
use laurus_core::span;
use laurus_physics::{
    Doing, Groundwork, KEPT_FROM_WHAT_IS_MET, Walker, Walking, ground_under, who_walks,
};
use laurus_render::Pose;
use laurus_scene::{Between, Clock, Id, Known, Model, Part, Place, Standing, truly_standing};
use laurus_script::{Allowance, Call, Gives, Refusal, Refuses, Said, Takes, Verb, a_script_wrote};
use rayon::prelude::*;

pub use self::{
    acted::{Acted, Latecomers, LedByAnAct, SetAt, carried, has_acted},
    condition::{Clause, Compared, Condition, Heeded, Values},
    landing::{Lands, LandsAgain, VERBS as VERBS_OF_LANDINGS, landings_are_felt, landings_are_led},
    matched::{Matchings, Reason, strides_are_taken},
    midway::Midway,
    parts::{
        ACROSS, ALONG, COLOUR, FLAG, Foot, Gait, Gaze, Grip, HIGHEST_RANK, HOW_IT_IS_ENTERED,
        Landing, Mark, Morph, Motion, NUMBER, Over, Reach, Repertoire, Space, State, Swing,
        TRIGGER, Value, Way,
    },
    posture::{Matches, Posture},
    shaped::VERBS as VERBS_OF_MORPHS,
    steps::{a_step_opens_ways, ways_were_opened},
    swings::{Hung, Swings, swings_feel_a_step},
};
use self::{
    footing::{Carriage, Footing, Tread, Under, smooth},
    graph::{Below, Walked},
    matched::{ALONE, Paced, Stride, names_in, strides_of_each, turn_to_choose},
    posture::{Bend, Followed, LaidOver, Passing, Trodden},
    space::Laid,
    swings::what_hangs_swings,
};
pub(crate) use self::{
    parts::ALIKE,
    swings::{stands_as_it_falls, what_swings_of},
};
use crate::{
    game::STEP,
    lips::{Jaw, Spoken, what_is_spoken},
    regions::{Afar, from_all_one_looks},
    verbs::tells_it_and_all_above,
};

const METRES_FEET_ARE_SEEN_FROM: f64 = 40.0;
const METRES_FEET_GO_ON_AS_THEIR_CLIP_OVER: f64 = 10.0;
const ONE_STRIDE_ALONE: &[Stride] = &[ALONE];
const EVERY_CLIP: &str = "\0every";
const SECONDS_A_CLIP_PLAYED_OVER_FADES: f32 = 0.2;
const CLIP_PLAYED_OVER: &[(&str, Takes)] = &[("entity", Takes::Entity), ("clip", Takes::Text)];
const CLIP_PLAYED_OVER_A_JOINT: &[(&str, Takes)] = &[
    ("entity", Takes::Entity),
    ("clip", Takes::Text),
    ("joint", Takes::Text),
];

pub const VERBS: &[Verb] = &[
    Verb {
        name: "clips",
        takes: &[("entity", Takes::Entity)],
        gives: Gives::OrNothing(&Gives::List(&Gives::Text)),
        refuses: &[],
        says: "The names of the clips the entity's model carries, or () where its model has none.",
        example: "let clips = clips(find(\"guard\"));\n\nif clips != () {\n    print(clips);\n}",
        does: |world, call| {
            Ok(rig_of(world, call)?.map_or(Said::Nothing, |rig| {
                Said::List(
                    rig.clips
                        .iter()
                        .map(|clip| Said::Text(clip.name.clone()))
                        .collect(),
                )
            }))
        },
    },
    Verb {
        name: "lasts",
        takes: &[("entity", Takes::Entity), ("clip", Takes::Text)],
        gives: Gives::OrNothing(&Gives::Number),
        refuses: &[],
        says: "How many seconds a clip of the entity's model lasts, or () where it has no such clip.",
        example: "let seconds = lasts(find(\"guard\"), \"walk\");",
        does: |world, call| {
            let clip = call.text(1)?;
            let lasts = rig_of(world, call)?
                .and_then(|rig| rig.clip_named(clip).map(|clip| rig.clips[clip].seconds));

            Ok(lasts.map_or(Said::Nothing, |seconds| Said::Number(f64::from(seconds))))
        },
    },
    Verb {
        name: "value",
        takes: &[("entity", Takes::Entity), ("name", Takes::Text)],
        gives: Gives::OrNothing(&Gives::Anything),
        refuses: &[],
        says: "The value of that name below the entity, a number, a flag or a colour, or () where it has none.",
        example: "let speed = value(find(\"guard\"), \"speed\");\n\nif speed != () {\n    print(speed);\n}",
        does: |world, call| {
            let value = value_below(world, call.entity(0)?, call.text(1)?)
                .and_then(|value| world.get::<Value>(value));

            Ok(
                value.map_or(Said::Nothing, |value| match value.is.as_str() {
                    NUMBER => Said::Number(f64::from(value.number)),
                    COLOUR => Said::Vector(DVec3::from(value.colour.map(f64::from))),
                    _ => Said::Flag(value.set),
                }),
            )
        },
    },
    Verb {
        name: "set_value",
        takes: &[
            ("entity", Takes::Entity),
            ("name", Takes::Text),
            ("value", Takes::Anything),
        ],
        gives: Gives::Nothing,
        refuses: &[Refuses::Gone, Refuses::NoSuchValue],
        says: "Sets the value of that name below the entity: a number to a number, a flag to true or false, a colour to three numbers from 0 to 1.",
        example: "try {\n    set_value(find(\"guard\"), \"speed\", 1.5);\n} catch (refused) {\n    print(refused);\n}",
        does: |world, call| {
            let of = found_value(world, call)?;
            let mut value = world.get_mut::<Value>(of).ok_or(Refusal::Gone)?;

            let field = match call.said(2) {
                Said::Flag(set) => {
                    value.set = *set;

                    "set"
                }

                Said::Number(number) if number.is_finite() => {
                    value.number = *number as f32;

                    "number"
                }

                Said::Count(count) => {
                    value.number = *count as f32;

                    "number"
                }

                Said::Vector(colour) if colour.is_finite() => {
                    value.colour = colour.as_vec3().clamp(Vec3::ZERO, Vec3::ONE).to_array();

                    "colour"
                }

                _ => return Err(call.refusal(2, Takes::Number)),
            };

            a_script_wrote(world, of, Value::NAME, &[field]);

            Ok(Said::Nothing)
        },
    },
    Verb {
        name: "trigger",
        takes: &[("entity", Takes::Entity), ("name", Takes::Text)],
        gives: Gives::Nothing,
        refuses: &[Refuses::Gone, Refuses::NoSuchValue],
        says: "Sets the trigger of that name below the entity, until a way of its graph takes it back.",
        example: "try {\n    trigger(find(\"guard\"), \"jump\");\n} catch (refused) {\n    print(refused);\n}",
        does: |world, call| {
            let of = found_value(world, call)?;

            world.get_mut::<Value>(of).ok_or(Refusal::Gone)?.set = true;
            a_script_wrote(world, of, Value::NAME, &["set"]);

            Ok(Said::Nothing)
        },
    },
    Verb {
        name: "play_over",
        takes: CLIP_PLAYED_OVER,
        gives: Gives::Entity,
        refuses: &[Refuses::Gone, Refuses::TooMany],
        says: "Plays a clip over all the entity's model plays, fading in and out, and gives the child that plays it, which leaves once the clip ends.",
        example: "let wave = play_over(find(\"guard\"), \"wave\");",
        does: play_over,
    },
    Verb {
        name: "play_over",
        takes: CLIP_PLAYED_OVER_A_JOINT,
        gives: Gives::Entity,
        refuses: &[Refuses::Gone, Refuses::TooMany],
        says: "Plays a clip over the entity's model from a joint outward, fading in and out, and gives the child that plays it, which leaves once the clip ends.",
        example: "let wave = play_over(find(\"guard\"), \"wave\", \"shoulder\");",
        does: play_over,
    },
];

fn value_below(world: &World, entity: Entity, name: &str) -> Option<Entity> {
    world
        .get::<Children>(entity)?
        .iter()
        .copied()
        .find(|child| {
            world
                .get::<Value>(*child)
                .is_some_and(|value| value.name == name)
        })
}

fn found_value(world: &World, call: &Call<'_>) -> Result<Entity, Refusal> {
    let name = call.text(1)?;

    value_below(world, call.entity(0)?, name).ok_or_else(|| Refusal::NoSuchValue {
        name: name.to_owned(),
    })
}

fn play_over(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    let entity = call.entity(0)?;
    let clip = call.text(1)?.to_owned();
    let joint = if call.count() > 2 {
        call.text(2)?.to_owned()
    } else {
        String::new()
    };

    world.get_entity(entity).map_err(|_| Refusal::Gone)?;
    world.resource_mut::<Allowance>().makes(1)?;

    let over = world
        .spawn((
            Over {
                joint,
                fades_over: SECONDS_A_CLIP_PLAYED_OVER_FADES,
                leaves: true,
                rank: HIGHEST_RANK,
                ..Over::default()
            },
            Motion {
                clip,
                loops: false,
                blends_over: 0.0,
                ..Motion::default()
            },
            ChildOf(entity),
        ))
        .id();

    Ok(Said::Entity(over))
}

#[derive(Clone, Debug, PartialEq)]
pub struct HeldClip {
    pub of: Entity,
    pub clip: Option<String>,
    pub seconds: f32,
    pub alone: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Resource)]
pub struct HeldAt(pub Option<HeldClip>);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Resource)]
pub struct GoesOnAlone {
    pub of: Option<Entity>,
    pub passed: Duration,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Graphed {
    pub state: String,
    pub switching: Option<(Way, f32)>,
    pub point: Option<[f32; 2]>,
    pub matches: Option<Matches>,
    pub values: Vec<Value>,
    pub along: f32,
    pub across: f32,
}

pub fn graphed(world: &World, entity: Entity) -> Option<Graphed> {
    let motion = world.get::<Motion>(entity)?;
    let posture = world.get::<Posture>(entity);
    let values = world
        .get::<Children>(entity)
        .into_iter()
        .flat_map(|children| children.iter())
        .filter_map(|child| world.get::<Value>(*child).cloned())
        .collect();

    Some(Graphed {
        state: posture
            .and_then(Posture::state)
            .map_or_else(|| motion.state.clone(), str::to_owned),
        switching: posture
            .and_then(Posture::switching)
            .map(|(way, share)| (way.clone(), share)),
        point: posture.and_then(Posture::point),
        matches: posture.and_then(Posture::matches),
        values,
        along: motion.along,
        across: motion.across,
    })
}

pub fn triangles_between(samples: &[[f32; 2]]) -> Vec<[usize; 3]> {
    Laid::of(samples, false).triangles().to_vec()
}

#[derive(Clone, Debug, PartialEq)]
struct Moves {
    rig: Arc<Rig>,
    marks: Arc<[Mark]>,
}

#[derive(Clone, Debug, Default, Resource)]
pub struct Rigs(Arc<BTreeMap<String, Moves>>);

impl Rigs {
    pub fn bytes(&self) -> usize {
        self.0.values().map(|moves| moves.rig.bytes()).sum()
    }
}

pub(crate) fn rig_of(world: &World, call: &Call<'_>) -> Result<Option<Arc<Rig>>, Refusal> {
    let entity = call.entity(0)?;

    Ok(world
        .get::<Model>(entity)
        .and_then(|model| world.resource::<Rigs>().of(&model.file)))
}

impl Rigs {
    pub fn is(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    pub fn of(&self, file: &str) -> Option<Arc<Rig>> {
        self.0.get(file).map(|moves| Arc::clone(&moves.rig))
    }

    pub fn marks_of(&self, file: &str) -> &[Mark] {
        self.0.get(file).map_or(&[], |moves| &moves.marks)
    }

    pub fn keep(&mut self, file: &str, rig: &mut Arc<Rig>) {
        match self.0.get(file) {
            Some(held) if *held.rig == **rig => *rig = Arc::clone(&held.rig),
            _ if rig.is_empty() => self.let_go(file),

            held => {
                let marks = held.map_or_else(Arc::default, |held| Arc::clone(&held.marks));

                Arc::make_mut(&mut self.0).insert(
                    file.to_owned(),
                    Moves {
                        rig: Arc::clone(rig),
                        marks,
                    },
                );
            }
        }
    }

    pub fn marks(&mut self, file: &str, marks: &[Mark]) {
        if self.0.contains_key(file)
            && self.marks_of(file) != marks
            && let Some(moves) = Arc::make_mut(&mut self.0).get_mut(file)
        {
            moves.marks = marks.into();
        }
    }

    pub fn let_go(&mut self, file: &str) {
        if self.0.contains_key(file) {
            Arc::make_mut(&mut self.0).remove(file);
        }
    }
}

pub fn at_rest(rig: &Rig) -> Vec<Pose> {
    let stands = rig.stands(&[]);

    (0..rig.skins.len())
        .map(|skin| Pose::of(rig.bends(skin, &stands)))
        .collect()
}

struct Clothes {
    own: Arc<Rig>,
    theirs: Arc<Rig>,
    pairing: Pairing,
    worn: Arc<Rig>,
    taken: BTreeSet<usize>,
}

#[derive(Default, Resource)]
pub struct Worn(BTreeMap<(String, String), Clothes>);

impl Clothes {
    fn between(own: (&str, &Arc<Rig>), theirs: (&str, &Arc<Rig>)) -> Self {
        let pairing = own.1.paired_with(theirs.1);

        for unpaired in &pairing.unpaired {
            tracing::warn!(
                model = own.0,
                clips_of = theirs.0,
                "a joint keeps still in the clips of another model: {unpaired}"
            );
        }

        Self {
            own: Arc::clone(own.1),
            theirs: Arc::clone(theirs.1),
            worn: Arc::new(own.1.to_wear(theirs.1)),
            pairing,
            taken: BTreeSet::new(),
        }
    }

    fn are_between(&self, own: &Arc<Rig>, theirs: &Arc<Rig>) -> bool {
        Arc::ptr_eq(&self.own, own) && Arc::ptr_eq(&self.theirs, theirs)
    }
}

impl Worn {
    fn clips(
        &mut self,
        own: (&str, &Arc<Rig>),
        theirs: (&str, &Arc<Rig>),
        wanted: impl Iterator<Item = String>,
    ) -> Arc<Rig> {
        let clothes = self
            .0
            .entry((own.0.to_owned(), theirs.0.to_owned()))
            .or_insert_with(|| Clothes::between(own, theirs));

        if !clothes.are_between(own.1, theirs.1) {
            *clothes = Clothes::between(own, theirs);
        }

        for name in wanted {
            if let Some(clip) = theirs.1.clip_named(&name)
                && clothes.taken.insert(clip)
                && let Some(whole) = own.1.worn(theirs.1, &clothes.pairing, clip)
            {
                Arc::make_mut(&mut clothes.worn).clips[clip] = whole;
            }
        }

        Arc::clone(&clothes.worn)
    }
}

type BelowParts<'a> = (
    &'a ChildOf,
    Option<&'a Gait>,
    Option<&'a Space>,
    Option<&'a Repertoire>,
    Option<&'a State>,
    Option<&'a Way>,
    Option<(Entity, &'a Value)>,
    Option<&'a Mark>,
    Option<&'a Landing>,
);
type AnyBelow = Or<(
    With<Gait>,
    With<Space>,
    With<Repertoire>,
    With<State>,
    With<Way>,
    With<Value>,
    With<Mark>,
    With<Landing>,
)>;

fn below_each<'a>(
    parts: impl Iterator<Item = BelowParts<'a>>,
    walked: &EntityHashMap<Walked>,
) -> EntityHashMap<Below<'a>> {
    let mut below = EntityHashMap::<Below<'a>>::default();

    for (above, gait, space, repertoire, state, way, value, mark, landing) in parts {
        let of = below.entry(above.parent()).or_default();

        of.gaits.extend(gait);
        of.spaces.extend(space);
        of.repertoires.extend(repertoire);
        of.states.extend(state);
        of.ways.extend(way);
        of.values.extend(value);
        of.marks.extend(mark);
        of.landings.extend(landing);
    }

    for (entity, of) in &mut below {
        of.gaits.sort_by(|one, other| {
            (&one.of, &one.clip)
                .cmp(&(&other.of, &other.clip))
                .then(one.x.total_cmp(&other.x))
                .then(one.y.total_cmp(&other.y))
        });
        of.spaces.sort_by(|one, other| one.name.cmp(&other.name));
        of.repertoires
            .sort_by(|one, other| one.name.cmp(&other.name));
        of.states
            .sort_by(|one, other| (&one.of, &one.name).cmp(&(&other.of, &other.name)));
        of.ways.sort_by(|one, other| {
            (one.rank, &one.of, &one.from, &one.to, &one.when).cmp(&(
                other.rank,
                &other.of,
                &other.from,
                &other.to,
                &other.when,
            ))
        });
        of.values
            .sort_by(|one, other| one.1.name.cmp(&other.1.name).then(one.0.cmp(&other.0)));
        of.puts_marks_in_order();
        of.walked = walked.get(entity).copied();
    }

    for (entity, walked) in walked {
        below.entry(*entity).or_default().walked = Some(*walked);
    }

    below
}

pub(crate) fn how_it_walks(world: &World, entity: Entity) -> Option<Walked> {
    let walker = who_walks(world, entity)?;
    let walking = world.get::<Walking>(walker).copied().unwrap_or_default();

    let stands = stands_now(world, entity);
    let scale = stands.scale();

    let back = stands.turned.transpose() * (1.0 / scale.max(f32::MIN_POSITIVE));
    let goes = back * walking.goes().as_vec3();
    let doing = walking.does();
    let on = walking.on_a_rope();
    let wall = walking
        .wall()
        .map_or(Vec3::ZERO, |facing| back * facing.as_vec3());

    Some(Walked {
        along: goes.z,
        across: goes.x,
        on_foot: doing == Doing::OnFoot,
        in_the_air: doing == Doing::InTheAir,
        climbing: doing == Doing::Climbing,
        swimming: doing == Doing::Swimming,
        on_the_ground: walking.stands,
        up: on.map_or(goes.y, |on| on.climbs as f32 / scale.max(f32::MIN_POSITIVE)),
        sliding: doing == Doing::Sliding,
        vaulting: doing == Doing::Vaulting,
        hanging: doing == Doing::Hanging,
        pulled_up: walking.is_pulled_up(),
        running_on_a_wall: doing == Doing::RunningOnAWall,
        wall_at_the_left: wall.x < 0.0,
        on_a_rope: on.is_some(),
        crouched: world
            .get::<Walker>(walker)
            .is_some_and(|walker| walker.is_low),
    })
}

fn how_each_walks(world: &mut World) -> EntityHashMap<Walked> {
    let mut moving = world.query_filtered::<Entity, With<Motion>>();

    let moving: Vec<Entity> = moving.iter(world).collect();

    moving
        .into_iter()
        .filter_map(|entity| Some((entity, how_it_walks(world, entity)?)))
        .collect()
}

type Moving<'a> = (
    Entity,
    &'a mut Posture,
    Option<&'a mut Motion>,
    Option<&'a ChildOf>,
    Has<Over>,
);

pub fn a_posture_is_lacking(world: &mut World) -> bool {
    let mut without = world.query_filtered::<&Model, Without<Posture>>();
    let rigs = world.resource::<Rigs>();

    without
        .iter(world)
        .any(|model| rigs.0.contains_key(&model.file))
}

fn postures_are_there(world: &mut World, rigs: &Rigs) {
    let mut showing = world.query::<(Entity, &Model, Option<&Posture>)>();
    let mut laid_over = world
        .query_filtered::<(Entity, &ChildOf, Option<&Posture>), (With<Over>, Without<Model>)>();
    let mut no_longer =
        world.query_filtered::<Entity, (With<Posture>, Without<Model>, Without<Over>)>();

    let is_lacking = |file: &str, posture: Option<&Posture>| {
        let rig = rigs.of(file)?;
        let is_there = posture.is_some_and(|posture| posture.is_of(file, &rig));

        (!is_there).then(|| Posture::of(file, &rig))
    };

    let mut lacking: Vec<(Entity, Posture)> = showing
        .iter(world)
        .filter_map(|(entity, model, posture)| Some((entity, is_lacking(&model.file, posture)?)))
        .collect();

    lacking.extend(
        laid_over
            .iter(world)
            .filter_map(|(entity, above, posture)| {
                let model = world.get::<Model>(above.parent())?;

                Some((entity, is_lacking(&model.file, posture)?))
            }),
    );

    let no_longer: Vec<Entity> = no_longer.iter(world).collect();

    for (entity, posture) in lacking {
        world.entity_mut(entity).insert(posture);
    }

    for entity in no_longer {
        world.entity_mut(entity).remove::<Posture>();
    }
}

fn midways_are_taken_up(world: &mut World) {
    let mut waiting = world.query_filtered::<Entity, (With<Midway>, With<Posture>)>();

    let ready: Vec<Entity> = waiting.iter(world).collect();

    for entity in ready {
        let mut there = world.entity_mut(entity);

        if let Some(midway) = there.take::<Midway>()
            && let Some(mut posture) = there.get_mut::<Posture>()
        {
            posture.bypass_change_detection().resumes(midway);
        }
    }
}

fn clips_are_taken_from_others(
    world: &mut World,
    rigs: &Rigs,
    held_alone: Option<Entity>,
) -> EntityHashSet {
    let mut asking = world.query::<(Entity, &Motion, &mut Posture, Option<&ChildOf>, Has<Over>)>();
    let mut named = world.query::<(&ChildOf, Option<&Gait>, Option<&State>, Option<&Repertoire>)>();

    let is_asked = asking
        .iter(world)
        .any(|(_, motion, ..)| !motion.clips_of.is_empty());

    if !is_asked {
        for (.., mut posture, _, _) in asking.iter_mut(world) {
            posture.bypass_change_detection().plays_its_own_clips();
        }

        return EntityHashSet::default();
    }

    let mut names = EntityHashMap::<Vec<String>>::default();

    for (above, gait, state, repertoire) in named.iter(world) {
        let of = names.entry(above.parent()).or_default();

        of.extend(gait.map(|gait| gait.clip.clone()));
        of.extend(state.map(|state| state.plays.clone()));

        if let Some(repertoire) = repertoire {
            let before = of.len();

            of.extend(names_in(&repertoire.clips).map(str::to_owned));

            if of.len() == before {
                of.push(EVERY_CLIP.to_owned());
            }
        }
    }

    let mut wait = EntityHashSet::default();

    world.resource_scope(|world, mut worn: Mut<'_, Worn>| {
        for (entity, motion, mut posture, above, is_over) in asking.iter_mut(world) {
            let posture = posture.bypass_change_detection();

            let plays_its_own = motion.clips_of.is_empty()
                || motion.clips_of == posture.own().0
                || held_alone == Some(entity);

            if plays_its_own {
                posture.plays_its_own_clips();

                continue;
            }

            let Some(theirs) = rigs.of(&motion.clips_of) else {
                wait.insert(entity);

                continue;
            };
            let below = names
                .get(&whose_gaits(entity, above, is_over))
                .into_iter()
                .flatten()
                .cloned();

            let wanted: Vec<String> = below
                .chain([motion.clip.clone(), motion.next.clone()])
                .flat_map(|name| {
                    if name == EVERY_CLIP {
                        theirs.clips.iter().map(|clip| clip.name.clone()).collect()
                    } else {
                        vec![name]
                    }
                })
                .collect();

            let (file, own) = posture.own();

            let clips = worn.clips((file, own), (&motion.clips_of, &theirs), wanted.into_iter());

            posture.plays_clips_of(&clips);
        }
    });

    wait
}

fn wears_what_it_is_asked_for(world: &mut World, entity: Entity, motion: &Motion) {
    let Some(theirs) = world.resource::<Rigs>().of(&motion.clips_of) else {
        return;
    };

    world.resource_scope(|world, mut worn: Mut<'_, Worn>| {
        let Some(mut posture) = world.get_mut::<Posture>(entity) else {
            return;
        };

        let posture = posture.bypass_change_detection();
        let (file, own) = posture.own();

        if motion.clips_of != file {
            let clips = worn.clips(
                (file, own),
                (&motion.clips_of, &theirs),
                [motion.clip.clone()].into_iter(),
            );

            posture.plays_clips_of(&clips);
        }
    });
}

fn repertoires_are_read(world: &mut World, rigs: &Rigs) {
    let mut held = world.query::<(&Repertoire, &ChildOf)>();
    let mut marks = world.query::<(&Mark, &ChildOf)>();
    let mut feet = world.query::<(&Foot, &ChildOf, Option<&Id>)>();
    let mut postures = world.query::<(
        Entity,
        &mut Posture,
        Option<&ChildOf>,
        Has<Over>,
        Option<&Id>,
    )>();
    let mut repertoires = EntityHashMap::<Vec<Repertoire>>::default();

    for (repertoire, above) in held.iter(world) {
        repertoires
            .entry(above.parent())
            .or_default()
            .push(repertoire.clone());
    }

    if repertoires.is_empty() {
        for (_, mut posture, ..) in postures.iter_mut(world) {
            if !posture.known().is_empty() {
                posture.bypass_change_detection().knows(Vec::new());
            }
        }

        return;
    }

    let mut marks_of = EntityHashMap::<Vec<Mark>>::default();
    let mut feet_of = EntityHashMap::<Vec<(Option<Id>, Foot)>>::default();

    for (mark, above) in marks.iter(world) {
        if mark.lasts > 0.0 && repertoires.contains_key(&above.parent()) {
            marks_of
                .entry(above.parent())
                .or_default()
                .push(mark.clone());
        }
    }

    for (entity, posture, ..) in postures.iter(world) {
        if repertoires.contains_key(&entity) {
            let of_its_clips = marks_of_its_clips(rigs, posture, world.get::<Motion>(entity));

            marks_of
                .entry(entity)
                .or_default()
                .extend(of_its_clips.iter().filter(|mark| mark.lasts > 0.0).cloned());
        }
    }

    for (foot, above, id) in feet.iter(world) {
        if repertoires.contains_key(&above.parent()) {
            feet_of
                .entry(above.parent())
                .or_default()
                .push((id.cloned(), foot.clone()));
        }
    }

    for repertoires in repertoires.values_mut() {
        repertoires.sort_by(|one, other| one.name.cmp(&other.name));
    }

    for marks in marks_of.values_mut() {
        marks.sort_by(|one, other| {
            (&one.clip, &one.entered)
                .cmp(&(&other.clip, &other.entered))
                .then(one.seconds.total_cmp(&other.seconds))
                .then(one.lasts.total_cmp(&other.lasts))
        });
    }

    for feet in feet_of.values_mut() {
        feet.sort_by(|(one, one_foot), (other, foot)| {
            one.cmp(other).then_with(|| one_foot.joint.cmp(&foot.joint))
        });
    }

    world.resource_scope(|world, mut matchings: Mut<'_, Matchings>| {
        for (entity, mut posture, above, is_over, id) in postures.iter_mut(world) {
            let posture = posture.bypass_change_detection();
            let whose = whose_gaits(entity, above, is_over);

            let marks: Vec<&Mark> = marks_of.get(&whose).into_iter().flatten().collect();
            let feet: Vec<&Foot> = feet_of
                .get(&whose)
                .into_iter()
                .flatten()
                .map(|(_, foot)| foot)
                .collect();

            let known = repertoires
                .get(&whose)
                .into_iter()
                .flatten()
                .map(|repertoire| {
                    matchings.known(posture.known(), posture.moves(), repertoire, &marks, &feet)
                })
                .collect();

            posture.knows(known);
            posture.chooses_at(turn_to_choose(id));
        }
    });
}

fn marks_of_its_clips<'a>(
    rigs: &'a Rigs,
    posture: &Posture,
    motion: Option<&Motion>,
) -> &'a [Mark] {
    let clips_of = motion
        .map(|motion| motion.clips_of.as_str())
        .filter(|file| !file.is_empty());

    rigs.marks_of(clips_of.unwrap_or(posture.own().0))
}

fn whose_gaits(entity: Entity, above: Option<&ChildOf>, is_over: bool) -> Entity {
    above.filter(|_| is_over).map_or(entity, ChildOf::parent)
}

fn what_is_laid_over(world: &mut World) -> EntityHashMap<Vec<LaidOver>> {
    let mut held = world.query::<(Entity, &Over, &Posture, &ChildOf, Option<&Id>)>();

    let mut all: Vec<_> = held.iter(world).collect();

    all.sort_by(|(one_of, one, _, _, one_id), (of, other, _, _, id)| {
        one.rank
            .cmp(&other.rank)
            .then_with(|| one_id.cmp(id))
            .then_with(|| one_of.cmp(of))
    });

    let mut laid = EntityHashMap::<Vec<LaidOver>>::default();

    for (_, over, posture, above, _) in all {
        let joint = posture.rig().joint_named(&over.joint);
        let from = Some(&over.from)
            .filter(|from| !from.is_empty())
            .and_then(|from| posture.moves().clip_named(from));

        if joint.is_some() || over.joint.is_empty() {
            laid.entry(above.parent()).or_default().push(LaidOver {
                playing: posture.playing(),
                joint,
                adds: over.adds,
                from,
                share: over.share * posture.fades_by(over.fades_over),
                nudges: posture.nudges().clone(),
            });
        }
    }

    laid
}

pub(crate) fn stands_now(world: &World, entity: Entity) -> Standing {
    truly_standing(
        entity,
        |entity| world.get::<Place>(entity).cloned(),
        |entity| world.get::<ChildOf>(entity).map(ChildOf::parent),
    )
}

fn what_bends(world: &mut World, passing: Passing) -> EntityHashMap<Vec<Bend>> {
    let mut held = world.query_filtered::<(
        Entity,
        &ChildOf,
        Option<&Id>,
        Option<&Gaze>,
        Option<&Reach>,
        Option<&Foot>,
    ), Or<(With<Gaze>, With<Reach>, With<Foot>)>>();

    let mut all: Vec<_> = held.iter(world).collect();

    all.sort_by(|(one, _, one_id, ..), (other, _, id, ..)| {
        one_id.cmp(id).then_with(|| one.cmp(other))
    });

    let eases_by = |over: f32| match passing {
        Passing::By(passed) if over > 0.0 => 1.0 - (-passed.as_secs_f32() / over).exp(),
        _ => 1.0,
    };
    let mut bends = EntityHashMap::<Vec<Bend>>::default();
    let mut passed_over = Vec::<(Entity, String)>::new();

    for (entity, above, id, gaze, reach, foot) in all {
        let model = above.parent();
        let Some(posture) = world.get::<Posture>(model) else {
            continue;
        };

        let stands = stands_now(world, model);
        let back = stands.turned.inverse();

        let target = |named: &str| {
            let known = world.resource::<Known>();

            let target = if named.is_empty() {
                Some(entity)
            } else {
                Id::new(named).and_then(|named| known.found_from(id, &named))
            };
            let target = stands_now(world, target?);
            let at = back * (target.at - stands.at).as_vec3();

            at.is_finite().then(|| {
                let turned =
                    Quat::from_mat3(&(back * target.turned * (stands.scale() / target.scale())));

                (at, turned.normalize())
            })
        };
        let pointed_at = |named: &str| {
            (!named.is_empty())
                .then(|| target(named))
                .flatten()
                .map(|(at, _)| at)
        };
        let of_this = bends.entry(model).or_default();

        if let Some(foot) = foot
            && let Some(joint) = joint_said(posture.rig(), &foot.joint)
            && let Some(toward) = pointed_at(&foot.toward)
        {
            of_this.push(Bend::Points {
                joint,
                toward,
                share: foot.share,
            });
        }

        if let Some(gaze) = gaze
            && let Some(joint) = posture.rig().joint_named(&gaze.joint)
            && let Some((at, _)) = target(&gaze.at)
        {
            let rig = posture.rig();
            let shares = |name: &&str| {
                rig.joint_named(name)
                    .filter(|shares| !rig.hung_from_among(joint, &[*shares]).is_empty())
            };
            let named: Vec<usize> = names_in(&gaze.along)
                .filter_map(|name| shares(&name))
                .collect();

            passed_over.extend(
                names_in(&gaze.along)
                    .filter(|name| shares(name).is_none())
                    .map(|name| (model, name.to_owned())),
            );
            of_this.push(Bend::Sees {
                by: entity,
                joint,
                along: rig.hung_from_among(joint, &named),
                ahead: DVec3::from(gaze.ahead).as_vec3(),
                at,
                most: gaze.most.to_radians(),
                share: gaze.share,
                eases_by: eases_by(gaze.eases_over),
            });
        }

        if let Some(reach) = reach
            && let Some(joint) = posture.rig().joint_named(&reach.joint)
            && let Some((at, turned)) = target(&reach.at)
        {
            of_this.push(Bend::Reaches {
                joint,
                at,
                turned: reach.turns.then_some(turned),
                share: reach.share,
                toward: pointed_at(&reach.toward),
            });
        }
    }

    for bends in bends.values_mut() {
        bends.sort_by_key(Bend::comes);
    }

    for (model, joint) in passed_over {
        if let Some(mut posture) = world.get_mut::<Posture>(model) {
            posture.bypass_change_detection().passes_over(&joint);
        }
    }

    bends
}

fn with_jaws_opened(
    mut bends: EntityHashMap<Vec<Bend>>,
    spoken: &[Spoken],
) -> EntityHashMap<Vec<Bend>> {
    for spoken in spoken {
        if let Some(Jaw { joint, opens }) = spoken.jaw {
            bends
                .entry(spoken.of)
                .or_default()
                .push(Bend::Opens { joint, by: opens });
        }
    }

    bends
}

pub(crate) fn shown_now(world: &World, entity: Entity) -> Standing {
    shown_at(world, entity, world.resource::<Clock>().share_of_a_step)
}

fn shown_at(world: &World, entity: Entity, share: f32) -> Standing {
    let chain: Vec<Entity> = successors(Some(entity), |entity| {
        world.get::<ChildOf>(*entity).map(ChildOf::parent)
    })
    .collect();

    chain
        .into_iter()
        .rev()
        .fold(Standing::default(), |under, entity| {
            world.get::<Place>(entity).map_or(under, |place| {
                under.with_what_is_shown(place, world.get::<Between>(entity), share)
            })
        })
}

fn ground_as_it_is_shown(
    world: &World,
    whose: Entity,
    from: DVec3,
    farthest: f64,
) -> Option<Under> {
    let met = ground_under(world, whose, from, farthest)?;

    let truly = stands_now(world, met.entity);
    let shown = shown_now(world, met.entity);

    if truly == shown {
        return Some(Under {
            on: met.entity,
            at: met.at,
            facing: met.facing,
        });
    }

    let scale = truly.scale();
    let back = truly.turned.transpose() * (1.0 / (scale * scale));
    let within = back.as_dmat3() * (met.at - truly.at);

    Some(Under {
        on: met.entity,
        at: shown.at + shown.turned.as_dmat3() * within,
        facing: shown.toward(back * met.facing),
    })
}

fn ground_laid_out(world: &World, whose: Entity, from: DVec3, farthest: f64) -> Option<Under> {
    let met = world
        .resource::<Groundwork>()
        .ground_under(world, whose, from, farthest)?;

    Some(Under {
        on: met.entity,
        at: met.at,
        facing: met.facing,
    })
}

fn feet_below(world: &mut World) -> EntityHashMap<Vec<(Entity, Foot)>> {
    let mut held = world.query::<(Entity, &Foot, &ChildOf, Option<&Id>)>();

    let mut all: Vec<_> = held.iter(world).collect();

    all.sort_by(|(one, .., one_id), (other, .., id)| one_id.cmp(id).then_with(|| one.cmp(other)));

    let mut feet = EntityHashMap::<Vec<(Entity, Foot)>>::default();

    for (entity, foot, above, _) in all {
        feet.entry(above.parent())
            .or_default()
            .push((entity, foot.clone()));
    }

    feet
}

fn how_near(world: &World, at: DVec3) -> f32 {
    let nearest = from_all_one_looks(world)
        .map(|from| from.distance(at))
        .min_by(f64::total_cmp);

    nearest.map_or(1.0, |away| {
        let past = away - METRES_FEET_ARE_SEEN_FROM;

        1.0 - smooth((past / METRES_FEET_GO_ON_AS_THEIR_CLIP_OVER) as f32)
    })
}

fn carriage_of(world: &World, entity: Entity, hips: Option<usize>, passed: Duration) -> Carriage {
    let stands = shown_now(world, entity);
    let walker = who_walks(world, entity);

    let level_is_at = walker.map_or(0.0, |walker| {
        shown_now(world, walker).at.y - KEPT_FROM_WHAT_IS_MET - stands.at.y
    });
    let walks_on_foot = |walker: Entity| {
        world
            .get::<Walking>(walker)
            .is_some_and(|walking| walking.stands)
    };
    let is_on_foot = walker.is_none_or(walks_on_foot) && !landing::is_led(world, entity);

    Carriage {
        stands,
        hips,
        level_is_at: level_is_at as f32,
        is_on_foot,
        nearness: how_near(world, stands.at),
        passed: passed.as_secs_f32(),
    }
}

fn stands_still(world: &World, entity: Entity, hips: Option<usize>) -> Carriage {
    let stands = stands_now(world, entity);
    let level_is_at =
        who_walks(world, entity).map_or(0.0, |walker| stands_now(world, walker).at.y - stands.at.y);

    Carriage {
        stands,
        hips,
        level_is_at: level_is_at as f32,
        is_on_foot: true,
        nearness: how_near(world, stands.at),
        passed: 0.0,
    }
}

fn joint_said(rig: &Rig, name: &str) -> Option<usize> {
    (!name.is_empty()).then(|| rig.joint_named(name)).flatten()
}

fn treads_of(rig: &Rig, feet: &[(Entity, Foot)], scale: f32) -> (Vec<Tread>, Option<usize>) {
    let treads: Vec<Tread> = feet
        .iter()
        .filter_map(|(entity, foot)| {
            let joint = joint_said(rig, &foot.joint)?;
            let height = foot
                .height
                .map_or_else(|| rig.height_at_rest(joint), |height| Some(height / scale))?;

            let ball = rig.child_of(joint).unwrap_or(joint);

            Some(Tread {
                by: *entity,
                joint,
                height,
                lifted_by: foot.lifted_by,
                farthest: foot.farthest,
                most: foot.most.to_radians(),
                share: foot.share,
                eases_over: foot.eases_over,
                holds: foot.holds,
                ball,
                ball_height: if ball == joint {
                    height
                } else {
                    rig.height_at_rest(ball)? + height - rig.height_at_rest(joint)?
                },
            })
        })
        .collect();

    let named = feet
        .iter()
        .find_map(|(_, foot)| joint_said(rig, &foot.hips));
    let hips = named.or_else(|| {
        let joints: Vec<usize> = treads.iter().map(|tread| tread.joint).collect();

        rig.what_legs_hang_from(&joints)
    });

    (treads, hips)
}

fn feet_tread(
    world: &mut World,
    over: &EntityHashMap<Vec<LaidOver>>,
    passed: Option<Duration>,
) -> EntityHashMap<Trodden> {
    let feet = feet_below(world);

    if feet.is_empty() {
        return EntityHashMap::default();
    }

    let mut standing = world.query_filtered::<(Entity, &Posture), (With<Model>, Without<Afar>)>();

    let clips: Vec<(Entity, Vec<Affine3A>)> = standing
        .iter(world)
        .filter(|(entity, posture)| feet.contains_key(entity) && !posture.is_limp())
        .collect::<Vec<_>>()
        .into_par_iter()
        .map_init(
            || span("pose feet"),
            |_, (entity, posture)| {
                let over = over.get(&entity).map_or(&[][..], Vec::as_slice);

                (entity, posture.as_the_clips_have_it(over))
            },
        )
        .collect();

    clips
        .into_iter()
        .filter_map(|(entity, clip)| {
            let scale = stands_now(world, entity).scale();

            let Some(passed) = passed else {
                let posture = world.get::<Posture>(entity)?;
                let (treads, hips) = treads_of(posture.rig(), &feet[&entity], scale);

                let treading = Footing::default().steps(
                    &stands_still(world, entity, hips),
                    &treads,
                    &clip,
                    |from, farthest| ground_laid_out(world, entity, from, farthest),
                    |_| None,
                );

                return Some((entity, Trodden { clip, treading }));
            };

            let mut posture = world.get_mut::<Posture>(entity)?;

            let mut footing = mem::take(&mut posture.bypass_change_detection().footing);
            let (treads, hips) = treads_of(posture.rig(), &feet[&entity], scale);

            let treading = footing.steps(
                &carriage_of(world, entity, hips, passed),
                &treads,
                &clip,
                |from, farthest| ground_as_it_is_shown(world, entity, from, farthest),
                |on| world.get_entity(on).is_ok().then(|| shown_now(world, on)),
            );

            world
                .get_mut::<Posture>(entity)?
                .bypass_change_detection()
                .footing = footing;

            Some((entity, Trodden { clip, treading }))
        })
        .collect()
}

pub(crate) fn turned_about_the_upright(place: &Place, by: f32) -> Place {
    if place.pitch == 0.0 && place.roll == 0.0 {
        Place {
            bearing: (place.bearing - by.to_degrees() + 180.0).rem_euclid(360.0) - 180.0,
            ..place.clone()
        }
    } else {
        place
            .clone()
            .turned_to(place.turned() * Mat3::from_rotation_y(by))
    }
}

fn gone_along(place: &Place, along: Vec3) -> Place {
    let by = (place.turned() * along * place.scale).as_dvec3();

    Place {
        at: (DVec3::from(place.at) + by).to_array(),
        ..place.clone()
    }
}

fn is_turned(world: &mut World, entity: Entity, by: f32) {
    if by == 0.0 {
        return;
    }

    if let Some(mut place) = world.get_mut::<Place>(entity) {
        *place = turned_about_the_upright(&place, by);
    }

    if world.get::<Walker>(entity).is_some()
        && let Some(mut between) = world.get_mut::<Between>(entity)
    {
        between.before = turned_about_the_upright(&between.before, by);
    }
}

fn is_carried(world: &mut World, model: Entity, went: Gone, passed: Duration) {
    let entity = landing::who_is_carried(world, model);

    if entity == model {
        landing::lets_its_walker_stand(world, model);
    } else {
        world.entity_mut(model).insert(landing::CarriesItsWalker);
    }

    if world.get::<Walker>(entity).is_some() {
        if passed.is_zero() {
            return;
        }

        let along = went.along.with_y(0.0);
        let by_the_frame = stands_now(world, model).turned * along / passed.as_secs_f32();
        let rests = world.get::<Posture>(model).is_some_and(Posture::rests);

        let wanted = match (landing::walks_by_the_step(world, model), rests) {
            (true, true) => Some(Vec3::ZERO),
            (true, false) => None,
            (false, _) => Some(by_the_frame),
        };

        if let Some(wanted) = wanted
            && let Some(mut walking) = world.get_mut::<Walking>(entity)
        {
            walking.wanted = wanted;
        }
    } else if went.along != Vec3::ZERO
        && let Some(mut place) = world.get_mut::<Place>(entity)
    {
        *place = gone_along(&place, went.along);
    }

    is_turned(world, entity, went.turned);
}

fn move_on(world: &mut World, passed: Option<Duration>) {
    let rigs = world.resource::<Rigs>().clone();

    if rigs.0.is_empty() {
        return;
    }

    postures_are_there(world, &rigs);
    midways_are_taken_up(world);

    let held = world.resource::<HeldAt>().0.clone();
    let held_alone = held.as_ref().filter(|held| passed.is_none() && held.alone);
    let is_held_alone = |entity: Entity| held_alone.is_some_and(|held| held.of == entity);
    let wait = clips_are_taken_from_others(world, &rigs, held_alone.map(|held| held.of));

    repertoires_are_read(world, &rigs);

    for entity in &wait {
        if let Some(mut posture) = world.get_mut::<Posture>(*entity) {
            posture.bypass_change_detection().is_let_be();
        }
    }

    let strides = strides_of_each(world);
    let share = world.resource::<Clock>().share_of_a_step;
    let shown_at = world.resource::<Clock>().steps as f64 + f64::from(share);
    let mut lying = world.query::<(Entity, &Posture)>();

    let limp: EntityHashSet = lying
        .iter(world)
        .filter(|(_, posture)| posture.is_limp())
        .map(|(entity, _)| entity)
        .collect();
    let walked = how_each_walks(world);
    let alone = *world.resource::<GoesOnAlone>();
    let late = acted::how_late_each_is(world);
    let mut state = SystemState::<(
        Query<'_, '_, BelowParts<'_>, AnyBelow>,
        Query<'_, '_, Moving<'_>>,
    )>::new(world);

    let followed = state.get_mut(world).map_or_else(
        |_| Vec::new(),
        |(parts, mut moving)| {
            let below = below_each(parts.iter(), &walked);
            let nothing = Below::default();

            moving
                .iter_mut()
                .collect::<Vec<_>>()
                .into_par_iter()
                .filter(|(entity, ..)| !wait.contains(entity))
                .map_init(
                    || span("pose bodies"),
                    |_, (entity, mut posture, motion, above, is_over)| {
                        if let Some(held) = held_alone.filter(|held| held.of == entity) {
                            posture
                                .bypass_change_detection()
                                .shows_alone(held.clip.as_deref(), held.seconds);

                            return (entity, false, Followed::default());
                        }

                        let passing = passed.map_or_else(
                            || {
                                if alone.of == Some(entity) {
                                    return Passing::By(alone.passed);
                                }

                                Passing::Still {
                                    at: held
                                        .as_ref()
                                        .filter(|held| held.of == entity)
                                        .map(|held| (held.clip.as_deref(), held.seconds)),
                                }
                            },
                            |passed| Passing::By(late.get(&entity).copied().unwrap_or(passed)),
                        );
                        let whose = whose_gaits(entity, above, is_over);

                        let paced = match passing {
                            Passing::By(on_its_own)
                                if passed.is_none() || late.contains_key(&entity) =>
                            {
                                Paced {
                                    strides: ONE_STRIDE_ALONE,
                                    stride_before: None,
                                    each: on_its_own.as_secs_f32(),
                                    ahead: 0.0,
                                    shown_at: None,
                                }
                            }

                            _ => Paced {
                                strides: strides
                                    .get(&whose)
                                    .and_then(|strides| strides.get(posture.strides_gone()..))
                                    .unwrap_or_default(),
                                stride_before: None,
                                each: STEP.as_secs_f32(),
                                ahead: STEP.as_secs_f32() * share,
                                shown_at: Some(shown_at),
                            },
                        };

                        if limp.contains(&whose) {
                            posture.bypass_change_detection().is_let_be();

                            return (entity, false, Followed::default());
                        }

                        let of_its_clips = marks_of_its_clips(&rigs, &posture, motion.as_deref());
                        let below = below
                            .get(&whose)
                            .unwrap_or(&nothing)
                            .with_marks(of_its_clips);
                        let carries = motion
                            .as_ref()
                            .is_some_and(|motion| !is_over && !motion.carries.is_empty());

                        let followed = posture
                            .bypass_change_detection()
                            .follows(motion, passing, &below, paced);

                        if passed.is_some() {
                            posture.bypass_change_detection().is_followed_at(shown_at);
                        }

                        (entity, carries, followed)
                    },
                )
                .collect::<Vec<(Entity, bool, Followed)>>()
        },
    );

    for (_, _, followed) in &followed {
        for fired in &followed.fired {
            if let Some(mut value) = world.get_mut::<Value>(*fired) {
                value.set = false;
            }
        }
    }

    let went = followed
        .into_iter()
        .filter(|(entity, carries, _)| {
            *carries
                && world.get::<LedByAnAct>(*entity).is_none()
                && !landing::has_gone_already(world, *entity, shown_at)
        })
        .map(|(entity, _, followed)| (entity, followed.went))
        .collect::<Vec<_>>();

    if let Some(passed) = passed {
        for (entity, went) in went {
            is_carried(world, entity, went, passed);
        }
    }

    let mut over = what_is_laid_over(world);
    let passing = passed.map_or(Passing::Still { at: None }, Passing::By);
    let mut trodden = feet_tread(world, &over, passed);
    let spoken = what_is_spoken(world, passed);

    let bends = with_jaws_opened(what_bends(world, passing), &spoken);
    let mut set = shaped::what_is_set_of_each(world, &spoken);
    let mut standing = world.query_filtered::<(Entity, &mut Posture), With<Model>>();

    standing
        .iter_mut(world)
        .map(|(entity, posture)| {
            if is_held_alone(entity) {
                return (entity, posture, Vec::new(), None, Vec::new());
            }

            let over = over.remove(&entity).unwrap_or_default();

            let set = set.remove(&entity).unwrap_or_default();

            (entity, posture, over, trodden.remove(&entity), set)
        })
        .collect::<Vec<_>>()
        .into_par_iter()
        .for_each_init(
            || span("stand bodies"),
            |_, (entity, mut posture, over, trodden, set)| {
                let bends = bends
                    .get(&entity)
                    .filter(|_| !is_held_alone(entity))
                    .map_or(&[][..], Vec::as_slice);

                if let Some(passed) = passed {
                    posture
                        .bypass_change_detection()
                        .rises_on(passed.as_secs_f32());
                }

                let is_shaped = posture.bypass_change_detection().weighs(&over, set);

                if posture
                    .bypass_change_detection()
                    .stands(over, trodden, bends)
                    || is_shaped
                {
                    posture.set_changed();
                }
            },
        );

    what_hangs_swings(world, passed.is_some(), held_alone.map(|held| held.of));
    what_is_gripped_follows(world);
    what_was_played_over_leaves(world);
}

fn what_was_played_over_leaves(world: &mut World) {
    let mut played = world.query::<(Entity, &Over, &Motion)>();

    let ended: Vec<Entity> = played
        .iter(world)
        .filter(|(_, over, motion)| over.leaves && !motion.plays)
        .map(|(entity, ..)| entity)
        .collect();

    for entity in ended {
        world.entity_mut(entity).despawn();
    }
}

fn marks_are_told(world: &mut World) {
    let mut marks = world.query::<(Entity, &Mark, &ChildOf)>();

    let mut come_by: Vec<(usize, f32, Entity, String)> = marks
        .iter(world)
        .filter_map(|(entity, mark, above)| {
            let posture = world.get::<Posture>(above.parent())?;

            if mark.tells.is_empty() {
                return None;
            }

            Some(
                posture
                    .passages
                    .iter()
                    .enumerate()
                    .filter(|(_, passage)| {
                        (mark.clip.is_empty() || mark.clip == passage.clip)
                            && passage.comes_by(mark.seconds)
                    })
                    .map(move |(at, _)| (at, mark.seconds, entity, mark.tells.clone())),
            )
        })
        .flatten()
        .collect();

    let rigs = world.resource::<Rigs>().clone();
    let mut playing = world.query::<(Entity, &Posture, Option<&Motion>)>();

    for (entity, posture, motion) in playing.iter(world) {
        for mark in marks_of_its_clips(&rigs, posture, motion) {
            let passed =
                posture.passages.iter().enumerate().filter(|(_, passage)| {
                    mark.clip == passage.clip && passage.comes_by(mark.seconds)
                });

            if !mark.tells.is_empty() {
                come_by
                    .extend(passed.map(|(at, _)| (at, mark.seconds, entity, mark.tells.clone())));
            }
        }
    }

    come_by.sort_by(|(at_one, one, of_one, _), (at_other, other, of_other, _)| {
        at_one
            .cmp(at_other)
            .then_with(|| one.total_cmp(other))
            .then_with(|| of_one.cmp(of_other))
    });

    for (_, _, mark, tells) in come_by {
        tells_it_and_all_above(world, mark, &tells);
    }
}

fn what_is_gripped_follows(world: &mut World) {
    let mut gripping = world.query::<(Entity, &Grip, &ChildOf, Option<&Place>)>();

    let moved: Vec<(Entity, Place)> = gripping
        .iter(world)
        .filter_map(|(entity, grip, above, place)| {
            let posture = world.get::<Posture>(above.parent())?;
            let stands = place_at(posture.joint_named(&grip.joint)?);

            (place != Some(&stands)).then_some((entity, stands))
        })
        .collect();

    for (entity, stands) in moved {
        world.entity_mut(entity).insert(stands);
    }
}

pub(crate) fn goes_with_a_joint(world: &World, entity: Entity) -> bool {
    let joint = world
        .get::<Grip>(entity)
        .zip(world.get::<ChildOf>(entity))
        .and_then(|(grip, above)| {
            world
                .get::<Posture>(above.parent())?
                .joint_named(&grip.joint)
        });

    joint.is_some()
}

pub(crate) fn place_at(stands: &Affine3A) -> Place {
    let (size, turned, at) = stands.to_scale_rotation_translation();
    let scale = size.abs().element_sum() / 3.0;

    Place {
        at: at.as_dvec3().to_array(),
        scale: if scale.is_finite() && scale > 0.0 {
            scale
        } else {
            1.0
        },
        ..Place::default()
    }
    .turned_to(Mat3::from_quat(turned))
}

pub fn motions_go_on(world: &mut World) {
    let passed = world.resource::<Clock>().passed;

    move_on(world, Some(passed));
    marks_are_told(world);
}

pub fn motions_hold_still(world: &mut World) {
    move_on(world, None);
}

#[cfg(test)]
pub(crate) mod tests;
