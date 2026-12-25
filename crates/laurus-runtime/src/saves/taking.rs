use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    path::Path,
    sync::Arc,
};

use bevy_ecs::{
    entity::Entity,
    query::{AnyOf, Has, With, Without},
    world::{Mut, World},
};
use laurus_asset::write_whole;
use laurus_input::Player;
use laurus_physics::{
    Body, Driving, Embodied, LiesSoft, Limbs, Midstride, Moving, Physics, SleepsOn, Softened,
    Tracks, Walker, Walking, WentThrough,
};
use laurus_scene::{Changes, Clock, EvenAtRest, Id, Moment, Registry, Remembered, Scene, Unfolded};
use laurus_script::{Dice, Later, Said, Told, Waiting, scripts_keep};
use toml::{Table, Value};

use super::{
    ABOUT_TO_BREAK, ASKED_OF_REGIONS, ASKS, ASLEEP, BRAKE, BROUGHT_BY_MODS, CABLES, CALLED_ANEW,
    CHANGES, CLOTHS, DICE, DRIVING, EASING, ENTITY, FELT, FILMS, GEAR, HANDBRAKE, HAS_BLOWN,
    HAS_STORMED, HOLDS, HOLDS_THE_POINTER, IS_PAUSED, KEEPS_TO_THE_KEYBOARD, KEPT, KEPT_BEFORE,
    LANDINGS, LATER, LIMP, LOOKS_FROM, LOOKS_THROUGH, MIDWAY, MODS, MOST_BYTES_OF_A_SAVE, MOVING,
    NOTHING, PACE, PAD_LIGHTS, PANS, PLAYED, PLAYERS, REGIONS, RPM, SAYS, SCENE, SCRIPTS, SECONDS,
    SHELTERED, SOFTS, STEER, STEERED, STEPS_TAKEN, SWINGS, TABLE, THROTTLE, TIME_PLAYED,
    TRACKS_IN_SNOW, VECTOR, WAITS_GIVEN, WALKING, WATCHES, WEIGHED,
    head::{headed_save, says_written},
    midstride, names_what_has_none, three, time_played, track_written, weighed,
};
use crate::{
    breaking::{AboutToBreak, about_to_break},
    brought::on_their_way_out,
    cables::{Slung, SlungAs, all_that_cross_take_what_is_due},
    cloths::{Blows, Hangs, Lies},
    course::Kept,
    eased_fields::{Eases, FieldsEasing},
    error::{Error, Result},
    felt::{HasFelt, felt_by_scripts},
    films::{Playhead, Video},
    game::{Bound, Seat},
    holdings::{self, Holdings},
    lights::Lights,
    mods::{ModsPlayed, Named},
    motion::{Hung, Lands, LandsAgain, Midway, Over, Posture, Swings},
    panning::{Panned, Pans},
    ragdolls::{Fallen, Lain},
    regions::{Here, Regions, from_where_one_looks},
    shelter::{Sheltered, ShelteredAlong},
    sighting::LookedThrough,
    softs,
    sound::turns::Played,
    verbs::SCRIPTED,
    weather::lightning::Stormed,
};

pub(crate) type Names<'a> = &'a dyn Fn(Entity) -> Option<Id>;

struct GoesOn {
    scripts: Vec<(Entity, BTreeMap<String, Said>)>,
    moving: Vec<(Entity, Moving)>,
    asleep: Vec<Entity>,
    walking: Vec<(Entity, Midstride)>,
    driving: Vec<(Entity, Driving)>,
    midway: Vec<(Entity, Midway)>,
    limp: Vec<(Entity, Lain)>,
    cloths: Vec<(Entity, Lies)>,
    softs: Vec<(Entity, LiesSoft)>,
    cables: Vec<(Entity, SlungAs)>,
    hung: Vec<(Entity, Hung)>,
    landings: Vec<(Entity, LandsAgain)>,
    sheltered: Vec<(Entity, Sheltered)>,
    sheltered_along: Vec<(Entity, ShelteredAlong)>,
    panned: Vec<(Entity, Panned)>,
    films: Vec<(Entity, f64)>,
    about_to_break: Vec<(Entity, AboutToBreak)>,
    weighed: Vec<(Entity, Vec<(Entity, f64)>)>,
    felt: Vec<(Entity, Vec<Entity>, HasFelt)>,
    later: Vec<Waiting>,
    easing: Vec<Eases>,
}

pub struct Taken {
    registry: Registry,
    began: Arc<Unfolded>,
    moment: Moment,
    goes_on: GoesOn,
    going: HashSet<Entity>,
    left: BTreeMap<Id, Arc<Table>>,
    here: Vec<Here>,
    holds: holdings::Copied,
    kept: Kept,
    kept_before: Kept,
    besides: Table,
    mods: Option<ModsPlayed>,
}

fn single(key: &str, value: Value) -> Value {
    Value::Table(Table::from_iter([(key.to_owned(), value)]))
}

fn written(said: &Said, names: Names<'_>) -> Value {
    match said {
        Said::Nothing => single(NOTHING, true.into()),
        Said::Flag(flag) => (*flag).into(),
        Said::Count(count) => (*count).into(),
        Said::Number(number) => (*number).into(),
        Said::Text(text) => text.as_str().into(),
        Said::Vector(vector) => single(VECTOR, three(*vector)),
        Said::List(list) => Value::Array(list.iter().map(|said| written(said, names)).collect()),

        Said::Entity(entity) => names(*entity).map_or_else(
            || single(NOTHING, true.into()),
            |id| single(ENTITY, id.as_str().into()),
        ),

        Said::Table(table) => single(TABLE, Value::Table(table_of(table, names))),
    }
}

pub(crate) fn table_of(said: &BTreeMap<String, Said>, names: Names<'_>) -> Table {
    said.iter()
        .map(|(name, said)| (name.clone(), written(said, names)))
        .collect()
}

fn waiting_written(waiting: &Waiting, names: Names<'_>) -> Option<Value> {
    let Waiting {
        when,
        handle,
        every,
        telling,
    } = waiting;

    let mut written = vec![
        (*when).into(),
        names(telling.to)?.as_str().into(),
        telling.what.as_str().into(),
        written(&telling.with_it, names),
    ];

    written.extend(handle.map(Value::from));
    written.extend(handle.and(*every).map(Value::from));

    Some(Value::Array(written))
}

impl GoesOn {
    fn of(world: &mut World) -> Self {
        let steps = world.resource::<Clock>().steps as f64;

        all_that_cross_take_what_is_due(world, steps);

        let now = world.resource::<Clock>().since_the_start.as_secs_f64();
        let told = world.resource::<Told>().0.iter().map(|telling| Waiting {
            when: now,
            handle: None,
            every: None,
            telling: telling.clone(),
        });
        let later = told
            .chain(world.resource::<Later>().waiting.iter().cloned())
            .collect();

        let mut moving = world.query_filtered::<(Entity, &Moving), EvenAtRest>();
        let mut bodies = world
            .query_filtered::<(Entity, Option<&Embodied>, Has<SleepsOn>), (With<Body>, EvenAtRest)>(
            );
        let mut walking = world.query_filtered::<(Entity, &Walking), (With<Walker>, EvenAtRest)>();
        let mut driving = world.query_filtered::<(Entity, &Driving), EvenAtRest>();
        let mut postures = world
            .query_filtered::<(Entity, AnyOf<(&Posture, &Midway)>, Option<&Over>), EvenAtRest>();
        let mut limp = world.query_filtered::<(Entity, &Limbs, &Fallen), EvenAtRest>();
        let mut lain = world.query_filtered::<(Entity, &Lain), (Without<Limbs>, EvenAtRest)>();
        let mut cloths = world.query_filtered::<(Entity, AnyOf<(&Hangs, &Lies)>), EvenAtRest>();
        let mut softs =
            world.query_filtered::<(Entity, AnyOf<(&Softened, &LiesSoft)>), EvenAtRest>();
        let mut cables = world.query_filtered::<(Entity, AnyOf<(&Slung, &SlungAs)>), EvenAtRest>();
        let mut hung = world.query_filtered::<(Entity, AnyOf<(&Swings, &Hung)>), EvenAtRest>();
        let mut landings = world
            .query_filtered::<(Entity, AnyOf<(&Lands, &WentThrough, &LandsAgain)>), EvenAtRest>();
        let mut sheltered = world.query_filtered::<(Entity, &Sheltered), EvenAtRest>();
        let mut sheltered_along = world.query_filtered::<(Entity, &ShelteredAlong), EvenAtRest>();
        let mut panned = world.query_filtered::<(Entity, &Panned), (With<Pans>, EvenAtRest)>();
        let mut films = world.query_filtered::<(Entity, &Playhead), (With<Video>, EvenAtRest)>();

        let physics = world.resource::<Physics>();

        Self {
            moving: moving
                .iter(world)
                .filter(|(_, moving)| **moving != Moving::default())
                .map(|(entity, moving)| (entity, *moving))
                .collect(),
            asleep: bodies
                .iter(world)
                .filter(|(_, embodied, sleeps_on)| {
                    *sleeps_on || embodied.is_some_and(|embodied| physics.is_asleep(embodied))
                })
                .map(|(entity, ..)| entity)
                .collect(),
            walking: walking
                .iter(world)
                .filter_map(|(entity, walking)| Some((entity, walking.midstride()?)))
                .collect(),
            driving: driving
                .iter(world)
                .map(|(entity, driving)| (entity, *driving))
                .collect(),
            midway: postures
                .iter(world)
                .filter_map(|(entity, (posture, waits), over)| {
                    let fading_over = over.map_or(0.0, |over| over.fades_over);
                    let midway = waits.cloned().or_else(|| posture?.midway(fading_over))?;

                    Some((entity, midway))
                })
                .collect(),
            limp: limp
                .iter(world)
                .filter(|(_, limbs, _)| limbs.has_stepped())
                .map(|(entity, limbs, fallen)| (entity, fallen.lain(limbs)))
                .chain(
                    lain.iter(world)
                        .map(|(entity, lain)| (entity, lain.clone())),
                )
                .collect(),
            cloths: cloths
                .iter(world)
                .filter_map(|(entity, (hangs, lies))| {
                    let lies = lies.cloned().or_else(|| hangs?.lies())?;

                    Some((entity, lies))
                })
                .collect(),
            softs: softs
                .iter(world)
                .filter_map(|(entity, (softened, lies))| {
                    let lies = lies.cloned().or_else(|| softened?.lies().map(LiesSoft))?;

                    Some((entity, lies))
                })
                .collect(),
            cables: cables
                .iter(world)
                .filter_map(|(entity, (slung, kept))| {
                    let lies = kept.cloned().or_else(|| Some(slung?.lies()))?;

                    Some((entity, lies))
                })
                .collect(),
            hung: hung
                .iter(world)
                .filter_map(|(entity, (swings, hung))| {
                    let hung = hung.cloned().or_else(|| swings?.hung())?;

                    Some((entity, hung))
                })
                .collect(),
            landings: landings
                .iter(world)
                .map(|(entity, (lands, through, again))| {
                    let kept = again.cloned().unwrap_or_else(|| LandsAgain {
                        under: lands.map(Lands::again),
                        stood_free: through.map(|through| through.stood_free),
                    });

                    (entity, kept)
                })
                .collect(),
            sheltered: sheltered
                .iter(world)
                .map(|(entity, sheltered)| (entity, *sheltered))
                .collect(),
            sheltered_along: sheltered_along
                .iter(world)
                .map(|(entity, along)| (entity, along.clone()))
                .collect(),
            panned: panned
                .iter(world)
                .map(|(entity, panned)| (entity, panned.clone()))
                .collect(),
            films: films
                .iter(world)
                .map(|(entity, playhead)| (entity, playhead.stands_at()))
                .filter(|(_, seconds)| *seconds > 0.0)
                .collect(),
            about_to_break: about_to_break(world),
            weighed: weighed::taken(world),
            felt: felt_by_scripts(world),
            scripts: scripts_keep(world),
            later,
            easing: world
                .get_resource::<FieldsEasing>()
                .map(|easing| easing.all().to_vec())
                .unwrap_or_default(),
        }
    }

    fn take_those(&mut self, among: &HashSet<Entity>) -> Self {
        Self {
            scripts: self
                .scripts
                .extract_if(.., |(of, _)| among.contains(of))
                .collect(),
            moving: self
                .moving
                .extract_if(.., |(entity, _)| among.contains(entity))
                .collect(),
            felt: self
                .felt
                .extract_if(.., |(entity, ..)| among.contains(entity))
                .collect(),
            asleep: self
                .asleep
                .extract_if(.., |entity| among.contains(entity))
                .collect(),
            walking: self
                .walking
                .extract_if(.., |(entity, _)| among.contains(entity))
                .collect(),
            driving: self
                .driving
                .extract_if(.., |(entity, _)| among.contains(entity))
                .collect(),
            midway: self
                .midway
                .extract_if(.., |(entity, _)| among.contains(entity))
                .collect(),
            limp: self
                .limp
                .extract_if(.., |(entity, _)| among.contains(entity))
                .collect(),
            cloths: self
                .cloths
                .extract_if(.., |(entity, _)| among.contains(entity))
                .collect(),
            softs: self
                .softs
                .extract_if(.., |(entity, _)| among.contains(entity))
                .collect(),
            cables: self
                .cables
                .extract_if(.., |(entity, _)| among.contains(entity))
                .collect(),
            landings: self
                .landings
                .extract_if(.., |(entity, _)| among.contains(entity))
                .collect(),
            hung: self
                .hung
                .extract_if(.., |(entity, _)| among.contains(entity))
                .collect(),
            sheltered: self
                .sheltered
                .extract_if(.., |(entity, _)| among.contains(entity))
                .collect(),
            sheltered_along: self
                .sheltered_along
                .extract_if(.., |(entity, _)| among.contains(entity))
                .collect(),
            panned: self
                .panned
                .extract_if(.., |(entity, _)| among.contains(entity))
                .collect(),
            films: self
                .films
                .extract_if(.., |(entity, _)| among.contains(entity))
                .collect(),
            about_to_break: self
                .about_to_break
                .extract_if(.., |(entity, _)| among.contains(entity))
                .collect(),
            weighed: self
                .weighed
                .extract_if(.., |(entity, _)| among.contains(entity))
                .collect(),
            later: self
                .later
                .extract_if(.., |waiting| among.contains(&waiting.telling.to))
                .collect(),
            easing: self
                .easing
                .extract_if(.., |eases| among.contains(&eases.of))
                .collect(),
        }
    }

    fn written(&self, names: Names<'_>) -> [(&'static str, Value); 20] {
        let scripts: Table = self
            .scripts
            .iter()
            .filter_map(|(of, keeps)| {
                Some((
                    names(*of)?.to_string(),
                    Value::Table(table_of(keeps, names)),
                ))
            })
            .collect();
        let moving: Table = self
            .moving
            .iter()
            .filter_map(|(entity, moving)| {
                let ways = vec![
                    three(moving.velocity.as_dvec3()),
                    three(moving.spin.as_dvec3()),
                ];

                Some((names(*entity)?.to_string(), Value::Array(ways)))
            })
            .collect();
        let asleep: BTreeSet<Id> = self
            .asleep
            .iter()
            .filter_map(|entity| names(*entity))
            .collect();
        let asleep: Vec<Value> = asleep.iter().map(|id| id.as_str().into()).collect();
        let walking: Table = self
            .walking
            .iter()
            .filter_map(|(entity, walking)| {
                Some((
                    names(*entity)?.to_string(),
                    midstride::written(walking, names),
                ))
            })
            .collect();
        let driving: Table = self
            .driving
            .iter()
            .filter_map(|(entity, driving)| {
                let kept = Table::from_iter([
                    (GEAR.to_owned(), i64::from(driving.gear).into()),
                    (RPM.to_owned(), f64::from(driving.rpm).into()),
                    (THROTTLE.to_owned(), f64::from(driving.throttle).into()),
                    (STEER.to_owned(), f64::from(driving.steer).into()),
                    (STEERED.to_owned(), driving.steered().into()),
                    (BRAKE.to_owned(), f64::from(driving.brake).into()),
                    (HANDBRAKE.to_owned(), driving.handbrake.into()),
                ]);

                Some((names(*entity)?.to_string(), Value::Table(kept)))
            })
            .collect();
        let midway: Table = self
            .midway
            .iter()
            .filter_map(|(entity, midway)| Some((names(*entity)?.to_string(), midway.written())))
            .collect();
        let limp: Table = self
            .limp
            .iter()
            .filter_map(|(entity, lain)| Some((names(*entity)?.to_string(), lain.written())))
            .collect();
        let cloths: Table = self
            .cloths
            .iter()
            .filter_map(|(entity, lies)| Some((names(*entity)?.to_string(), lies.written())))
            .collect();
        let softs: Table = self
            .softs
            .iter()
            .filter_map(|(entity, lies)| Some((names(*entity)?.to_string(), softs::written(lies))))
            .collect();
        let cables: Table = self
            .cables
            .iter()
            .filter_map(|(entity, slung)| Some((names(*entity)?.to_string(), slung.written())))
            .collect();
        let hung: Table = self
            .hung
            .iter()
            .filter_map(|(entity, hung)| Some((names(*entity)?.to_string(), hung.written())))
            .collect();
        let landings: Table = self
            .landings
            .iter()
            .filter_map(|(entity, lands)| Some((names(*entity)?.to_string(), lands.written())))
            .collect();
        let along = self
            .sheltered_along
            .iter()
            .filter_map(|(entity, along)| Some((names(*entity)?.to_string(), along.written()?)));
        let sheltered: Table = self
            .sheltered
            .iter()
            .filter_map(|(entity, sheltered)| {
                Some((names(*entity)?.to_string(), sheltered.written()?))
            })
            .chain(along)
            .collect();
        let panned: Table = self
            .panned
            .iter()
            .filter_map(|(entity, panned)| Some((names(*entity)?.to_string(), panned.written())))
            .collect();
        let films: Table = self
            .films
            .iter()
            .filter_map(|(entity, seconds)| Some((names(*entity)?.to_string(), (*seconds).into())))
            .collect();
        let about_to_break: Table = self
            .about_to_break
            .iter()
            .filter_map(|(entity, waits)| Some((names(*entity)?.to_string(), waits.written(names))))
            .collect();
        let weighed: Table = self
            .weighed
            .iter()
            .filter_map(|(entity, pressed)| {
                Some((
                    names(*entity)?.to_string(),
                    weighed::written(pressed, names),
                ))
            })
            .collect();
        let felt: Table = self
            .felt
            .iter()
            .filter_map(|(entity, touched, before)| {
                let touched = touched.iter().filter_map(|other| names(*other));

                Some((
                    names(*entity)?.to_string(),
                    before.clone().beside(touched).written(),
                ))
            })
            .collect();
        let later: Vec<Value> = self
            .later
            .iter()
            .filter_map(|waiting| waiting_written(waiting, names))
            .collect();

        let easing: Vec<Value> = self
            .easing
            .iter()
            .filter_map(|eases| eases.written(names))
            .collect();

        [
            (SCRIPTS, scripts.into()),
            (MOVING, moving.into()),
            (ASLEEP, asleep.into()),
            (WALKING, walking.into()),
            (DRIVING, driving.into()),
            (MIDWAY, midway.into()),
            (LIMP, limp.into()),
            (CLOTHS, cloths.into()),
            (SOFTS, softs.into()),
            (CABLES, cables.into()),
            (SWINGS, hung.into()),
            (LANDINGS, landings.into()),
            (SHELTERED, sheltered.into()),
            (PANS, panned.into()),
            (FILMS, films.into()),
            (ABOUT_TO_BREAK, about_to_break.into()),
            (WEIGHED, weighed.into()),
            (FELT, felt.into()),
            (LATER, later.into()),
            (EASING, easing.into()),
        ]
    }
}

fn section(
    (began, now): (&Scene, &Scene),
    goes_on: &GoesOn,
    names: Names<'_>,
    registry: &Registry,
) -> Table {
    let changes = Changes::between(began, now).written(registry);

    goes_on
        .written(names)
        .into_iter()
        .chain([(CHANGES, changes.into())])
        .map(|(key, value)| (key.to_owned(), value))
        .collect()
}

pub fn section_of(world: &mut World, began: &Scene, among: &[Entity]) -> Table {
    let going = on_their_way_out(world);
    let among: HashSet<Entity> = among
        .iter()
        .copied()
        .filter(|entity| !going.contains(entity))
        .collect();
    let goes_on = GoesOn::of(world).take_those(&among);

    world.resource_scope(|world, registry: Mut<'_, Registry>| {
        let now = Scene::of_those(world, &registry, among.iter().copied());
        let names = |entity| world.get::<Id>(entity).cloned();

        section((began, &now), &goes_on, &names, &registry)
    })
}

fn asked_in(world: &World) -> Table {
    let Some(scripted) = world.resource::<Bound>().0.context(SCRIPTED) else {
        return Table::new();
    };

    scripted
        .actions()
        .filter_map(|action| Some((action.to_owned(), scripted.reads(action)?.as_said())))
        .collect()
}

fn known_to(began: &Unfolded, regions: &Regions, scene: &str) -> Value {
    let mut known = regions.heard().clone();

    known.extend(began.called_anew.clone());
    known.insert(scene.to_owned(), began.scene.called_anew.clone());

    Value::Table(
        known
            .into_iter()
            .map(|(file, called_anew)| (file, called_anew.written()))
            .collect(),
    )
}

fn besides(world: &World, scene: &str) -> Table {
    let clock = world.resource::<Clock>();
    let seat = world.resource::<Seat>();
    let watches = seat.watches.and_then(|eyes| world.get::<Id>(eyes));
    let looks_through = world
        .resource::<LookedThrough>()
        .which(world)
        .and_then(|eyes| world.get::<Id>(eyes));
    let most = world.resource::<Bound>().0.most_players();
    let keeps = world
        .resource::<Bound>()
        .0
        .is_first_asked_to_keep_to_the_keyboard()
        .then(|| (KEEPS_TO_THE_KEYBOARD, true.into()));
    let lights = world
        .resource::<Lights>()
        .written()
        .map(|lights| (PAD_LIGHTS, lights.into()));
    let has_blown = world.resource::<Blows>().has_blown();
    let tracks = world.resource::<Tracks>();
    let trodden = (tracks.all().len() > 0).then(|| {
        let all: Vec<Value> = tracks.all().map(track_written).collect();

        (TRACKS_IN_SNOW, all.into())
    });
    let stormed = world.resource::<Stormed>();
    let has_stormed = stormed.all().any(|(_, a_minute)| a_minute > 0.0).then(|| {
        let all: Vec<Value> = stormed
            .all()
            .map(|(chance, a_minute)| {
                vec![
                    Value::from(chance.cast_signed()),
                    f64::from(a_minute).into(),
                ]
                .into()
            })
            .collect();

        (HAS_STORMED, all.into())
    });
    let played: Table = world
        .resource::<Played>()
        .counted()
        .map(|(files, turns)| (files.to_owned(), i64::from(turns).into()))
        .collect();
    let played = (!played.is_empty()).then(|| (PLAYED, played.into()));
    let several = (most > Player::FIRST).then(|| (PLAYERS, most.number().into()));

    [
        (SCENE, scene.into()),
        (SECONDS, clock.since_the_start.as_secs_f64().into()),
        (TIME_PLAYED, time_played(world).as_secs_f64().into()),
        (STEPS_TAKEN, clock.steps.cast_signed().into()),
        (PACE, f64::from(clock.pace).into()),
        (IS_PAUSED, clock.is_paused.into()),
        (DICE, world.resource::<Dice>().0.cast_signed().into()),
        (WAITS_GIVEN, world.resource::<Later>().given.into()),
        (HOLDS_THE_POINTER, seat.holds_the_pointer.into()),
        (ASKS, asked_in(world).into()),
    ]
    .into_iter()
    .chain(watches.map(|eyes| (WATCHES, eyes.as_str().into())))
    .chain(looks_through.map(|eyes| (LOOKS_THROUGH, eyes.as_str().into())))
    .chain(from_where_one_looks(world).map(|from| (LOOKS_FROM, three(from))))
    .chain(has_blown.map(|blown| (HAS_BLOWN, three(blown))))
    .chain(several)
    .chain(keeps)
    .chain(lights)
    .chain(trodden)
    .chain(has_stormed)
    .chain(played)
    .map(|(key, value)| (key.to_owned(), value))
    .collect()
}

pub fn taken(
    world: &mut World,
    regions: &mut Regions,
    scene: &str,
    began: &Arc<Unfolded>,
    kept_before: &Kept,
) -> Taken {
    regions.settle(world);
    names_what_has_none(world, regions);

    let registry = world.resource::<Registry>().clone();
    let mut besides = besides(world, scene);

    besides.insert(CALLED_ANEW.to_owned(), known_to(began, regions, scene));

    let asked: Table = regions
        .wishes()
        .iter()
        .map(|(id, wish)| (id.to_string(), wish.word().into()))
        .collect();

    if !asked.is_empty() {
        besides.insert(ASKED_OF_REGIONS.to_owned(), asked.into());
    }

    Taken {
        moment: Moment::of(world, &registry),
        registry,
        began: Arc::clone(began),
        goes_on: GoesOn::of(world),
        going: on_their_way_out(world),
        left: regions.left(),
        here: regions.here(world),
        holds: world.resource::<Holdings>().copied(world),
        kept: world.resource::<Kept>().clone(),
        kept_before: kept_before.clone(),
        mods: world.get_resource::<ModsPlayed>().cloned(),
        besides,
    }
}

impl Here {
    fn section(
        self,
        remembered: &mut Remembered,
        goes_on: &mut GoesOn,
        registry: &Registry,
    ) -> Table {
        let among: HashSet<Entity> = self.contents.into_iter().collect();
        let mut began = Arc::unwrap_or_clone(self.flat);

        began.entities.remove(&self.id);

        let now = remembered.take_those(&among);

        section(
            (&began, &now),
            &goes_on.take_those(&among),
            &|entity| remembered.id(entity),
            registry,
        )
    }
}

fn sections_in(regions: &Table) -> impl Iterator<Item = &Table> {
    regions.iter().filter_map(|(_, section)| section.as_table())
}

fn brought_by<'a>(mods: &ModsPlayed, sections: impl Iterator<Item = &'a Table>) -> Table {
    let is_spoken_of: BTreeSet<&str> = sections
        .filter_map(|section| section.get(CHANGES)?.get("entities")?.as_table())
        .flat_map(Table::keys)
        .flat_map(|id| id.split('/'))
        .collect();

    mods.all()
        .iter()
        .filter_map(|one| {
            let files: Table = one
                .brought
                .iter()
                .filter_map(|(file, ids)| {
                    let ids: Vec<Value> = ids
                        .iter()
                        .filter(|id| is_spoken_of.contains(id.as_str()))
                        .map(|id| id.as_str().into())
                        .collect();

                    (!ids.is_empty()).then(|| (file.clone(), ids.into()))
                })
                .collect();

            (!files.is_empty()).then(|| (one.named.name.clone(), files.into()))
        })
        .collect()
}

impl Taken {
    pub fn saying(mut self, says: Option<&BTreeMap<String, Said>>) -> Self {
        if let Some(says) = says {
            self.besides.insert(SAYS.to_owned(), says_written(says));
        }

        self
    }

    fn table(self) -> Result<Table> {
        let Self {
            registry,
            began,
            moment,
            mut goes_on,
            going,
            left,
            here,
            holds,
            kept,
            kept_before,
            besides,
            mods,
        } = self;

        let holds = holds.written()?;
        let began = began.scene.clone().plainly(&registry);
        let mut remembered = moment.remembered();

        remembered.take_those(&going);
        goes_on.take_those(&going);

        let mut regions: Table = left
            .into_iter()
            .map(|(id, left)| (id.to_string(), Arc::unwrap_or_clone(left).into()))
            .collect();

        for here in here {
            let id = here.id.to_string();

            regions.insert(
                id,
                here.section(&mut remembered, &mut goes_on, &registry)
                    .into(),
            );
        }

        let now = remembered.take_the_rest();
        let names: Names<'_> = &|entity| remembered.id(entity);

        let mut table = section((&began, &now), &goes_on, names, &registry);

        if let Some(mods) = &mods {
            let brought = brought_by(mods, [&table].into_iter().chain(sections_in(&regions)));

            table.insert(
                MODS.to_owned(),
                Value::Array(mods.named().map(Named::written).collect()),
            );

            if !brought.is_empty() {
                table.insert(BROUGHT_BY_MODS.to_owned(), brought.into());
            }
        }

        table.extend(besides);
        table.extend(
            [
                (KEPT, table_of(&kept.0, names)),
                (KEPT_BEFORE, table_of(&kept_before.0, names)),
                (HOLDS, holds),
                (REGIONS, regions),
            ]
            .map(|(key, table)| (key.to_owned(), table.into())),
        );

        Ok(table)
    }

    pub fn text(self) -> Result<String> {
        self.table().map(|mut table| headed_save(&mut table))
    }

    pub fn written_to(self, path: &Path) -> Result<()> {
        let text = self.text()?;
        let bytes = text.len() as u64;

        if bytes > MOST_BYTES_OF_A_SAVE {
            return Err(Error::SaveTooLarge {
                path: path.to_owned(),
                bytes,
            });
        }

        write_whole(path, &[text.as_bytes()]).map_err(|source| Error::Asset { source })
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use laurus_scene::{Clock, Scene};
    use laurus_script::{Script, Scripts};
    use toml::Value;

    use super::{PACE, besides};
    use crate::game::Game;

    #[test]
    fn a_world_saved_while_it_is_slowed_comes_back_at_its_usual_pace() {
        let mut game = Game::default();

        game.world
            .resource_mut::<Scripts>()
            .read("a.rhai", "fn begins() { slow_down(0.25, 9.0, 0.0); }")
            .expect("a script");
        game.world.spawn(Script {
            file: "a.rhai".to_owned(),
            ..Script::default()
        });
        game.begin(&Scene::default()).expect("it begins");
        game.advance(Duration::from_millis(100));

        let clock = *game.world.resource::<Clock>();
        let saved = besides(&game.world, "a.toml");

        assert!((clock.goes_at() - 0.25).abs() < 1e-6);
        assert_eq!(saved[PACE], Value::Float(1.0));
    }
}
