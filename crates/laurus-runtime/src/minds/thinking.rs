use std::{collections::BTreeMap, f64::consts::TAU, mem};

use bevy_ecs::{
    change_detection::DetectChangesMut,
    entity::Entity,
    hierarchy::{ChildOf, Children},
    query::With,
    resource::Resource,
    world::{Mut, World},
};
use glam::{DVec2, DVec3, Vec3};
use laurus_physics::{Past, Physics, Walker};
use laurus_scene::{Clock, Id, Known, Place, Standing, truly_standing};
use laurus_script::{Dice, Hook, Said, script_keeps_the, scripts_answer_each};

use super::{
    hearing::Noises,
    parts::{
        BY_SOUND, FLEES, FOLLOWS, GOES, Intent, LOOKS, MOST_SECONDS, Mind, ROUNDS, Turn, WANDERS,
    },
    rounds::{self, Round},
    states::{By, Senses, States, Taken},
    watched::Named,
};
use crate::{
    companions::everyone_who_plays,
    motion::{HIGHEST_RANK, Heeded, Motion, NUMBER, Over, Value, Values},
    navigation::{Navigates, feet_of, reaches, turned_toward},
};

const SHARE_OF_A_WALKER_ITS_EYES_ARE_UP: f64 = 0.92;
const SECONDS_A_CLIP_PLAYED_AS_IT_TURNS_FADES: f32 = 0.2;
const PLACES_TRIED_TO_WANDER_TO_IN_A_STEP: usize = 4;
const SHARE_OF_ITS_REACH_A_FLIGHT_IS_SENT_AGAIN_PAST: f64 = 0.25;
const SHARE_NEARER_ANOTHER_HAS_TO_BE_TO_BE_HAD_INSTEAD: f64 = 0.2;

#[derive(Default, Resource)]
pub struct Minds {
    known: BTreeMap<Entity, Last>,
    heeded: Heeded,
}

struct Last {
    state: String,
    took: Option<Taken>,
}

#[derive(Default, Resource)]
pub struct Turned(Vec<(Entity, String)>);

pub(super) struct Sight {
    pub watched: Option<Entity>,
    pub sees: bool,
    pub distance: f64,
    pub is_told_apart: bool,
}

#[derive(Clone, Copy)]
struct Candidate {
    who: Entity,
    toward: DVec3,
    distance: f64,
}

struct Sensed<'a> {
    world: &'a World,
    entity: Entity,
    mind: &'a Mind,
    senses: Senses,
}

fn as_a_number(flag: bool) -> f32 {
    if flag { 1.0 } else { 0.0 }
}

pub(super) fn flat(at: DVec3) -> DVec2 {
    DVec2::new(at.x, at.z)
}

impl Minds {
    pub(super) fn took(&self, entity: Entity) -> Option<&Taken> {
        self.known.get(&entity)?.took.as_ref()
    }
}

pub(super) fn states_of(world: &World, entity: Entity) -> States {
    let below = || world.get::<Children>(entity).into_iter().flatten();

    States::of(
        below()
            .filter_map(|child| world.get::<Intent>(*child).cloned())
            .collect(),
        below()
            .filter_map(|child| world.get::<Turn>(*child).cloned())
            .collect(),
    )
}

impl Sensed<'_> {
    fn value(&self, name: &str) -> Option<f32> {
        let value = self
            .world
            .get::<Children>(self.entity)?
            .iter()
            .find_map(|child| {
                self.world
                    .get::<Value>(*child)
                    .filter(|value| value.name == name)
            })?;

        Some(if value.is == NUMBER {
            value.number
        } else {
            as_a_number(value.set)
        })
    }

    fn kept(&self, name: &str) -> Option<f32> {
        match script_keeps_the(self.world, self.entity, name)? {
            Said::Flag(flag) => Some(as_a_number(flag)),
            Said::Count(count) => Some(count as f32),
            Said::Number(number) => Some(number as f32),
            _ => None,
        }
    }
}

impl Values for Sensed<'_> {
    fn number(&self, name: &str) -> f32 {
        self.mind
            .knows(&self.senses, name)
            .or_else(|| self.value(name))
            .or_else(|| self.kept(name))
            .unwrap_or_default()
    }

    fn is_set(&self, name: &str) -> bool {
        self.number(name) != 0.0
    }
}

pub(super) fn found(world: &World, asking: Entity, id: &str) -> Option<Entity> {
    let id = Id::new(id)?;

    world
        .resource::<Known>()
        .found_from(world.get::<Id>(asking), &id)
}

pub(super) fn standing(world: &World, entity: Entity) -> Standing {
    truly_standing(
        entity,
        |entity| world.get::<Place>(entity).cloned(),
        |entity| world.get::<ChildOf>(entity).map(ChildOf::parent),
    )
}

pub(super) fn eyes_of(world: &World, entity: Entity) -> DVec3 {
    let up = world.get::<Walker>(entity).map_or(0.0, |walker| {
        f64::from(walker.height) * SHARE_OF_A_WALKER_ITS_EYES_ARE_UP
    });

    standing(world, entity).at + DVec3::Y * up
}

pub(super) fn is_of(world: &World, met: Entity, watched: Entity) -> bool {
    let above = |from: Entity, sought: Entity| {
        let mut at = Some(from);

        while let Some(one) = at {
            if one == sought {
                return true;
            }

            at = world.get::<ChildOf>(one).map(ChildOf::parent);
        }

        false
    };

    above(met, watched) || above(watched, met)
}

fn is_in_view(ahead: DVec2, toward: DVec2, view: f32) -> bool {
    let (Some(ahead), Some(toward)) = (ahead.try_normalize(), toward.try_normalize()) else {
        return true;
    };

    ahead.dot(toward).clamp(-1.0, 1.0).acos().to_degrees() <= f64::from(view) / 2.0
}

struct Looking<'a> {
    world: &'a World,
    entity: Entity,
    mind: &'a Mind,
    from: DVec3,
    ahead: DVec2,
}

impl<'a> Looking<'a> {
    fn of(world: &'a World, entity: Entity, mind: &'a Mind) -> Self {
        Self {
            world,
            entity,
            mind,
            from: eyes_of(world, entity),
            ahead: flat((standing(world, entity).turned * Vec3::NEG_Z).as_dvec3()),
        }
    }

    fn toward(&self, who: Entity) -> Candidate {
        let toward = eyes_of(self.world, who) - self.from;

        Candidate {
            who,
            toward,
            distance: toward.length(),
        }
    }

    fn sees(&self, candidate: &Candidate) -> bool {
        let Candidate {
            who,
            toward,
            distance,
        } = *candidate;

        distance <= f64::from(self.mind.sight)
            && is_in_view(self.ahead, flat(toward), self.mind.view)
            && self
                .world
                .resource::<Physics>()
                .ray(
                    self.from + toward,
                    -toward.as_vec3(),
                    distance,
                    Past {
                        one: Some(who),
                        others: &[],
                        layers: "",
                    },
                )
                .is_none_or(|met| is_of(self.world, met.entity, self.entity))
    }

    fn chooses(&self, nearest_first: &[Candidate]) -> Option<(Candidate, bool)> {
        let had = nearest_first.iter().find(|candidate| {
            self.world
                .get::<Id>(candidate.who)
                .is_some_and(|id| id.as_str() == self.mind.has)
        });

        let Some(had) = had else {
            let seen = nearest_first.iter().find(|candidate| self.sees(candidate));

            return seen
                .map(|seen| (*seen, true))
                .or_else(|| nearest_first.first().map(|nearest| (*nearest, false)));
        };

        let sees_had = self.sees(had);
        let clearly_nearer =
            had.distance * (1.0 - SHARE_NEARER_ANOTHER_HAS_TO_BE_TO_BE_HAD_INSTEAD);

        let seen_instead = nearest_first
            .iter()
            .filter(|candidate| candidate.who != had.who)
            .filter(|candidate| !sees_had || candidate.distance < clearly_nearer)
            .find(|candidate| self.sees(candidate));

        if let Some(seen) = seen_instead {
            return Some((*seen, true));
        }

        let unseen_instead = nearest_first
            .first()
            .filter(|nearest| !sees_had && nearest.distance < clearly_nearer);

        Some((*unseen_instead.unwrap_or(had), sees_had))
    }
}

pub(super) fn sense(world: &World, entity: Entity, mind: &Mind, named: &Named) -> Sight {
    let watches_all = mind.watches.is_empty() && !mind.watches_all.is_empty();
    let mut considered = if watches_all {
        named.known_as(&mind.watches_all).to_vec()
    } else if mind.watches.is_empty() {
        everyone_who_plays(world)
    } else {
        found(world, entity, &mind.watches).into_iter().collect()
    };

    considered.retain(|who| *who != entity);

    let looking = Looking::of(world, entity, mind);
    let mut nearest_first: Vec<Candidate> = considered
        .into_iter()
        .map(|who| looking.toward(who))
        .collect();

    nearest_first.sort_by(|one, other| one.distance.total_cmp(&other.distance));

    let chosen = looking.chooses(&nearest_first);

    Sight {
        watched: chosen.map(|(chosen, _)| chosen.who),
        sees: chosen.is_some_and(|(_, sees)| sees),
        distance: chosen.map_or(f64::MAX, |(chosen, _)| chosen.distance),
        is_told_apart: watches_all || nearest_first.len() > 1,
    }
}

pub(super) fn aim_of(
    world: &World,
    entity: Entity,
    mind: &Mind,
    intent: &Intent,
    sight: &Sight,
) -> Option<DVec3> {
    if intent.does == ROUNDS {
        return rounds::place_of_the_point(world, entity, mind, intent);
    }

    if !intent.at.is_empty() {
        return found(world, entity, &intent.at).map(|at| feet_of(world, at));
    }

    if let Some(to) = intent.to {
        return Some(DVec3::from(to));
    }

    if intent.by == BY_SOUND {
        return mind.heard_at.map(DVec3::from);
    }

    match sight.watched {
        Some(watched) if sight.sees => Some(feet_of(world, watched)),
        _ => mind.seen_at.map(DVec3::from),
    }
}

pub(super) fn is_done(
    world: &World,
    entity: Entity,
    mind: &Mind,
    intent: &Intent,
    aim: Option<DVec3>,
) -> bool {
    let has_lasted = intent
        .lasts
        .is_some_and(|lasts| mind.seconds >= f64::from(lasts));
    let has_arrived = world
        .get::<Navigates>(entity)
        .is_some_and(|navigates| navigates.arrived && navigates.to.is_some());

    has_lasted
        || match intent.does.as_str() {
            GOES => aim.is_none() || has_arrived,

            FLEES => {
                has_arrived
                    || aim.is_none_or(|threat| {
                        flat(feet_of(world, entity)).distance(flat(threat))
                            > f64::from(intent.reach)
                    })
            }

            ROUNDS => rounds::is_done(world, entity, mind, intent),

            _ => false,
        }
}

pub(super) fn senses_of(
    world: &World,
    entity: Entity,
    sight: &Sight,
    hears: bool,
    done: bool,
    reaches: bool,
) -> Senses {
    let navigates = world.get::<Navigates>(entity);

    Senses {
        sees: sight.sees,
        hears,
        done,
        arrived: navigates.is_some_and(|navigates| navigates.arrived),
        falls_short: navigates.is_some_and(|navigates| navigates.falls_short),
        reaches,
        distance: sight.watched.map(|_| sight.distance),
    }
}

pub(super) fn sends(
    world: &mut World,
    entity: Entity,
    to: Option<DVec3>,
    intent: &Intent,
    again_past: f64,
) {
    if world.get::<Walker>(entity).is_none() {
        return;
    }

    let Some(mut navigates) = world.get_mut::<Navigates>(entity) else {
        world.entity_mut(entity).insert(Navigates {
            to: to.map(|to| to.to_array()),
            speed: intent.speed,
            within: intent.within,
            ..Navigates::default()
        });

        return;
    };

    let mut wanted = navigates.clone();

    match to {
        None if wanted.to.is_some() => {
            wanted.to = None;
            wanted.arrived = false;
            wanted.falls_short = false;
        }

        None => {}

        Some(to) => {
            if wanted
                .to
                .is_none_or(|was| DVec3::from(was).distance(to) > again_past)
            {
                wanted.to = Some(to.to_array());
                wanted.arrived = false;
                wanted.falls_short = false;
            }

            wanted.speed = intent.speed;
            wanted.within = intent.within;
        }
    }

    navigates.set_if_neq(wanted);
}

fn wanders_to(world: &mut World, entity: Entity, centre: DVec3, reach: f64) -> Option<DVec3> {
    let feet = feet_of(world, entity);

    (0..PLACES_TRIED_TO_WANDER_TO_IN_A_STEP).find_map(|_| {
        let (turned, out) = {
            let mut dice = world.resource_mut::<Dice>();

            (dice.cast() * TAU, reach * dice.cast().sqrt())
        };

        let to = centre + DVec3::new(turned.cos(), 0.0, turned.sin()) * out;

        reaches(world, entity, feet, to).then_some(to)
    })
}

fn flees_to(feet: DVec3, threat: DVec3, ahead: DVec3, intent: &Intent) -> DVec3 {
    let away = flat(feet - threat)
        .try_normalize()
        .unwrap_or_else(|| -flat(ahead).normalize_or(DVec2::Y));
    let out = away * f64::from(intent.reach + intent.within);

    DVec3::new(threat.x + out.x, feet.y, threat.z + out.y)
}

pub(super) fn looks_toward(world: &mut World, entity: Entity, aim: DVec3, seconds: f64) {
    let toward = flat(aim - feet_of(world, entity)).normalize_or_zero();

    if let Some(mut place) = world.get_mut::<Place>(entity) {
        let bearing = turned_toward(place.bearing, toward, seconds);

        if bearing != place.bearing {
            place.bearing = bearing;
        }
    }
}

fn acts(
    world: &mut World,
    entity: Entity,
    mind: &Mind,
    intent: &Intent,
    aim: Option<DVec3>,
    seconds: f64,
) {
    let reach = f64::from(intent.reach);

    match intent.does.as_str() {
        GOES | FOLLOWS => sends(world, entity, aim, intent, f64::from(intent.within)),

        FLEES => {
            let feet = feet_of(world, entity);
            let ahead = (standing(world, entity).turned * Vec3::NEG_Z).as_dvec3();

            let to = aim
                .filter(|threat| flat(feet).distance(flat(*threat)) < reach)
                .map(|threat| flees_to(feet, threat, ahead, intent));

            sends(
                world,
                entity,
                to,
                intent,
                reach * SHARE_OF_ITS_REACH_A_FLIGHT_IS_SENT_AGAIN_PAST,
            );
        }

        WANDERS => {
            let has_somewhere = world
                .get::<Navigates>(entity)
                .is_some_and(|navigates| navigates.to.is_some() && !navigates.arrived);

            if mind.seconds > 0.0 && has_somewhere {
                return;
            }

            let centre = aim.unwrap_or_else(|| feet_of(world, entity));
            let to = wanders_to(world, entity, centre, reach);

            sends(world, entity, to, intent, -1.0);
        }

        LOOKS => {
            sends(world, entity, None, intent, 0.0);

            if let Some(aim) = aim {
                looks_toward(world, entity, aim, seconds);
            }
        }

        ROUNDS => rounds::acts(world, entity, mind, intent, seconds),

        _ => sends(world, entity, None, intent, 0.0),
    }
}

fn plays(world: &mut World, entity: Entity, clip: &str) {
    if clip.is_empty() {
        return;
    }

    world.spawn((
        Over {
            fades_over: SECONDS_A_CLIP_PLAYED_AS_IT_TURNS_FADES,
            leaves: true,
            rank: HIGHEST_RANK,
            ..Over::default()
        },
        Motion {
            clip: clip.to_owned(),
            loops: false,
            blends_over: 0.0,
            ..Motion::default()
        },
        ChildOf(entity),
    ));
}

fn thinks(
    world: &mut World,
    minds: &mut Minds,
    (noises, named): (&Noises, &Named),
    entity: Entity,
    seconds: f64,
) {
    let Some(mut mind) = world.get::<Mind>(entity).cloned() else {
        return;
    };
    let states = states_of(world, entity);

    let last = minds.known.get(&entity);
    let mut took = last.and_then(|last| last.took.clone());

    let turned_elsewhere = last
        .filter(|last| last.state != mind.state)
        .map(|last| Taken {
            from: last.state.clone(),
            to: mind.state.clone(),
            by: By::AnotherHand,
        });

    let mut entered = if mind.state.is_empty() {
        took = None;
        states.beginning().map(|intent| intent.name.clone())
    } else if turned_elsewhere.is_some() {
        took = turned_elsewhere;

        Some(mind.state.clone())
    } else {
        mind.seconds = (mind.seconds + seconds).min(MOST_SECONDS);

        None
    };

    let sight = sense(world, entity, &mind, named);

    mind.has = sight
        .watched
        .filter(|_| sight.is_told_apart)
        .and_then(|watched| world.get::<Id>(watched))
        .map(Id::to_string)
        .unwrap_or_default();

    if let (true, Some(watched)) = (sight.sees, sight.watched) {
        mind.seen_at = Some(feet_of(world, watched).to_array());
        mind.unseen = 0.0;
    } else if mind.seen_at.is_some() {
        mind.unseen = (mind.unseen + seconds).min(MOST_SECONDS);
    }

    let heard = noises.heard_by(world, entity, mind.hearing);

    if let Some(at) = heard {
        mind.heard_at = Some(at.to_array());
        mind.unheard = 0.0;
    } else if mind.heard_at.is_some() {
        mind.unheard = (mind.unheard + seconds).min(MOST_SECONDS);
    }

    if entered.is_none() {
        let intent = states.intent(&mind.state);
        let reaches =
            intent.is_some_and(|intent| Round::waits(world, entity, &mut mind, intent, seconds));
        let done = intent.is_some_and(|intent| {
            let aim = aim_of(world, entity, &mind, intent, &sight);

            is_done(world, entity, &mind, intent, aim)
        });

        let sensed = Sensed {
            world: &*world,
            entity,
            mind: &mind,
            senses: senses_of(world, entity, &sight, heard.is_some(), done, reaches),
        };

        let turned = states.takes(&mind.state, done, |when| {
            minds
                .heeded
                .of(when)
                .is_some_and(|condition| condition.holds(&sensed))
        });

        if let Some(turned) = turned {
            mind.leaves_its_rounds();
            entered = Some(turned.to.clone());
            took = Some(turned);
        }

        mind.heard.clear();
    }

    if let Some(state) = &entered {
        mind.state.clone_from(state);
        mind.seconds = 0.0;
        world
            .resource_mut::<Turned>()
            .0
            .push((entity, state.clone()));
    }

    minds.known.insert(
        entity,
        Last {
            state: mind.state.clone(),
            took,
        },
    );

    let intent = states.intent(&mind.state).cloned();

    if let Some(intent) = &intent {
        rounds::goes_on(world, entity, &mut mind, intent, seconds);
    }

    let aim = intent
        .as_ref()
        .and_then(|intent| aim_of(world, entity, &mind, intent, &sight));

    if let Some(mut held) = world.get_mut::<Mind>(entity) {
        held.set_if_neq(mind.clone());
    }

    let Some(intent) = intent else {
        return;
    };

    if entered.is_some() {
        plays(world, entity, &intent.plays);
    }

    acts(world, entity, &mind, &intent, aim, seconds);
}

pub fn minds_think(world: &mut World) {
    let mut minded: Vec<Entity> = world
        .query_filtered::<Entity, With<Mind>>()
        .iter(world)
        .collect();

    if minded.is_empty() && world.resource::<Minds>().known.is_empty() {
        return;
    }

    let seconds = f64::from(world.resource::<Clock>().seconds());
    let is_anyone_listening = minded.iter().any(|entity| {
        world
            .get::<Mind>(*entity)
            .is_some_and(|mind| mind.hearing > 0.0)
    });
    let noises = if is_anyone_listening {
        Noises::of(world)
    } else {
        Noises::default()
    };

    let named = Named::sought(
        world,
        minded.iter().filter_map(|entity| {
            world
                .get::<Mind>(*entity)
                .map(|mind| mind.watches_all.as_str())
        }),
    );

    minded.sort_unstable();
    world.resource_scope(|world, mut minds: Mut<'_, Minds>| {
        minds
            .known
            .retain(|entity, _| minded.binary_search(entity).is_ok());

        for entity in minded {
            thinks(world, &mut minds, (&noises, &named), entity, seconds);
        }
    });
}

pub fn minds_are_heard(world: &mut World) {
    let turned = mem::take(&mut world.resource_mut::<Turned>().0);

    if turned.is_empty() {
        return;
    }

    let each = turned
        .into_iter()
        .map(|(entity, state)| (entity, vec![Said::Text(state)]))
        .collect();

    scripts_answer_each(world, Hook::TurnsTo, each);
}
