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
    parts::{BY_SOUND, FLEES, FOLLOWS, GOES, Intent, LOOKS, MOST_SECONDS, Mind, Turn, WANDERS},
};
use crate::{
    motion::{HIGHEST_RANK, Heeded, Motion, NUMBER, Over, Value, Values},
    navigation::{Navigates, feet_of, reaches, turned_toward},
    verbs::player,
};

const SHARE_OF_A_WALKER_ITS_EYES_ARE_UP: f64 = 0.92;
const SECONDS_A_CLIP_PLAYED_AS_IT_TURNS_FADES: f32 = 0.2;
const PLACES_TRIED_TO_WANDER_TO_IN_A_STEP: usize = 4;
const SHARE_OF_ITS_REACH_A_FLIGHT_IS_SENT_AGAIN_PAST: f64 = 0.25;
const NEVER: f32 = f32::MAX;

const SECONDS: &str = "seconds";
const DONE: &str = "done";
const ARRIVED: &str = "arrived";
const FALLS_SHORT: &str = "falls_short";
const SEES: &str = "sees";
const UNSEEN: &str = "unseen";
const DISTANCE: &str = "distance";
const HEARS: &str = "hears";
const UNHEARD: &str = "unheard";

#[derive(Default, Resource)]
pub struct Minds {
    known: BTreeMap<Entity, String>,
    heeded: Heeded,
}

#[derive(Default, Resource)]
pub struct Turned(Vec<(Entity, String)>);

#[derive(Default)]
struct Below {
    intents: Vec<Intent>,
    turns: Vec<Turn>,
}

struct Sight {
    watched: Option<Entity>,
    sees: bool,
    distance: f64,
}

struct Sensed<'a> {
    world: &'a World,
    entity: Entity,
    mind: &'a Mind,
    done: bool,
    sight: &'a Sight,
    hears: bool,
}

fn as_a_number(flag: bool) -> f32 {
    if flag { 1.0 } else { 0.0 }
}

fn flat(at: DVec3) -> DVec2 {
    DVec2::new(at.x, at.z)
}

impl Below {
    fn of(world: &World, entity: Entity) -> Self {
        let mut below = Self::default();

        for child in world.get::<Children>(entity).into_iter().flatten() {
            if let Some(intent) = world.get::<Intent>(*child) {
                below.intents.push(intent.clone());
            }

            if let Some(turn) = world.get::<Turn>(*child) {
                below.turns.push(turn.clone());
            }
        }

        below
            .intents
            .sort_by(|one, other| one.name.cmp(&other.name));
        below.turns.sort_by(|one, other| {
            (one.rank, &one.from, &one.to, &one.when).cmp(&(
                other.rank,
                &other.from,
                &other.to,
                &other.when,
            ))
        });
        below
    }

    fn beginning(&self) -> Option<&Intent> {
        self.intents
            .iter()
            .find(|intent| intent.begins)
            .or_else(|| self.intents.first())
    }

    fn intent(&self, state: &str) -> Option<&Intent> {
        self.intents.iter().find(|intent| intent.name == state)
    }
}

impl Sensed<'_> {
    fn own(&self, name: &str) -> Option<f32> {
        Some(match name {
            SECONDS => self.mind.seconds as f32,
            DONE => as_a_number(self.done),

            ARRIVED => as_a_number(
                self.world
                    .get::<Navigates>(self.entity)
                    .is_some_and(|navigates| navigates.arrived),
            ),

            FALLS_SHORT => as_a_number(
                self.world
                    .get::<Navigates>(self.entity)
                    .is_some_and(|navigates| navigates.falls_short),
            ),

            SEES => as_a_number(self.sight.sees),

            UNSEEN => {
                if self.mind.seen_at.is_some() {
                    self.mind.unseen as f32
                } else {
                    NEVER
                }
            }

            HEARS => as_a_number(self.hears),

            UNHEARD => {
                if self.mind.heard_at.is_some() {
                    self.mind.unheard as f32
                } else {
                    NEVER
                }
            }

            DISTANCE => {
                if self.sight.watched.is_some() {
                    self.sight.distance as f32
                } else {
                    NEVER
                }
            }

            _ if name == self.mind.heard => 1.0,
            _ => return None,
        })
    }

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
        self.own(name)
            .or_else(|| self.value(name))
            .or_else(|| self.kept(name))
            .unwrap_or_default()
    }

    fn is_set(&self, name: &str) -> bool {
        self.number(name) != 0.0
    }
}

fn found(world: &World, asking: Entity, id: &str) -> Option<Entity> {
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

fn sense(world: &World, entity: Entity, mind: &Mind) -> Sight {
    let watched = if mind.watches.is_empty() {
        player(world)
    } else {
        found(world, entity, &mind.watches)
    };
    let Some(watched) = watched.filter(|watched| *watched != entity) else {
        return Sight {
            watched: None,
            sees: false,
            distance: f64::MAX,
        };
    };

    let from = eyes_of(world, entity);
    let toward = eyes_of(world, watched) - from;
    let distance = toward.length();
    let ahead = (standing(world, entity).turned * Vec3::NEG_Z).as_dvec3();

    let sees = distance <= f64::from(mind.sight)
        && is_in_view(flat(ahead), flat(toward), mind.view)
        && world
            .resource::<Physics>()
            .ray(
                from + toward,
                -toward.as_vec3(),
                distance,
                Past {
                    one: Some(watched),
                    layers: "",
                },
            )
            .is_none_or(|met| is_of(world, met.entity, entity));

    Sight {
        watched: Some(watched),
        sees,
        distance,
    }
}

fn aim_of(
    world: &World,
    entity: Entity,
    mind: &Mind,
    intent: &Intent,
    sight: &Sight,
) -> Option<DVec3> {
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

fn is_done(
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

            _ => false,
        }
}

fn sends(world: &mut World, entity: Entity, to: Option<DVec3>, intent: &Intent, again_past: f64) {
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

fn looks_toward(world: &mut World, entity: Entity, aim: DVec3, seconds: f64) {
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

fn turned_by(
    minds: &mut Minds,
    sensed: &Sensed<'_>,
    below: &Below,
    intent: Option<&Intent>,
) -> Option<String> {
    let state = sensed.mind.state.as_str();

    let heeded = below
        .turns
        .iter()
        .filter(|turn| turn.to != state && below.intent(&turn.to).is_some())
        .filter(|turn| turn.from.is_empty() || turn.from == state)
        .find(|turn| {
            minds
                .heeded
                .of(&turn.when)
                .is_some_and(|condition| condition.holds(sensed))
        });

    heeded.map(|turn| turn.to.clone()).or_else(|| {
        intent
            .filter(|intent| {
                sensed.done && intent.then != state && below.intent(&intent.then).is_some()
            })
            .map(|intent| intent.then.clone())
    })
}

fn thinks(world: &mut World, minds: &mut Minds, noises: &Noises, entity: Entity, seconds: f64) {
    let Some(mut mind) = world.get::<Mind>(entity).cloned() else {
        return;
    };
    let below = Below::of(world, entity);

    let mut entered = if mind.state.is_empty() {
        below.beginning().map(|intent| intent.name.clone())
    } else if minds
        .known
        .get(&entity)
        .is_some_and(|known| *known != mind.state)
    {
        Some(mind.state.clone())
    } else {
        mind.seconds = (mind.seconds + seconds).min(MOST_SECONDS);

        None
    };

    let sight = sense(world, entity, &mind);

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
        let intent = below.intent(&mind.state);
        let done = intent.is_some_and(|intent| {
            let aim = aim_of(world, entity, &mind, intent, &sight);

            is_done(world, entity, &mind, intent, aim)
        });
        let sensed = Sensed {
            world: &*world,
            entity,
            mind: &mind,
            done,
            sight: &sight,
            hears: heard.is_some(),
        };

        entered = turned_by(minds, &sensed, &below, intent);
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

    minds.known.insert(entity, mind.state.clone());

    let intent = below.intent(&mind.state).cloned();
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
        Noises::none()
    };

    minded.sort_unstable();
    world.resource_scope(|world, mut minds: Mut<'_, Minds>| {
        minds
            .known
            .retain(|entity, _| minded.binary_search(entity).is_ok());

        for entity in minded {
            thinks(world, &mut minds, &noises, entity, seconds);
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
