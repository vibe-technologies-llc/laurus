mod aimed;
mod fallen;
mod held_out;
mod lain;
mod plan;

use bevy_ecs::{
    component::Component,
    entity::Entity,
    hierarchy::{ChildOf, Children},
    query::{With, Without},
    world::World,
};
use glam::{Affine3A, DVec3, Vec3};
use laurus_asset::Rig;
use laurus_physics::{
    Blow, Doing, Laid, Limbs, Limp, Walker, Walking, ground_under, struck, who_walks,
};
use laurus_scene::{Between, Clock, Kind, Part, Place, Standing, View, truly_standing};
use laurus_script::{Call, Gives, Refusal, Refuses, Said, Takes, Verb, a_script_wrote};

use self::{
    aimed::figure_met,
    fallen::{Made, Seen, made},
    plan::{Planned, all_below, planned},
};
pub use self::{
    aimed::{Aimed, ray, ray_all},
    fallen::Fallen,
    held_out::{reaches_are_measured, widest_limbs_are_forgotten},
    lain::Lain,
};
use crate::{
    breaking::{is_struck as is_struck_to_break, may_break},
    cloths::{Limb, wind_of},
    companions::who_is_played_here,
    game::Asked,
    motion::{
        HIGHEST_RANK, Motion, Over, Posture, Swing, shown_now, stands_as_it_falls, stands_now,
        turned_about_the_upright,
    },
    net::Net,
    person::LEAP,
    shelter::Sheltered,
};

const BY_NAME: &str = "by-name";
const SOCKET: &str = "socket";
const HINGE: &str = "hinge";
const STIFF: &str = "stiff";
const BENDS: [&str; 4] = [BY_NAME, SOCKET, HINGE, STIFF];

const KILOGRAMS_OF_A_FIGURE: f64 = 70.0;
const METRES_THE_GROUND_IS_LOOKED_FOR_UNDER_THE_HIPS: f64 = 3.0;

const METRES: Kind = Kind::number(0.0, 100.0, "m");
const SECONDS: Kind = Kind::number(0.0, 3600.0, "s");
const DEGREES_EITHER_WAY: Kind = Kind::number(0.0, 180.0, "°");
const DEGREES: Kind = Kind::number(-180.0, 180.0, "°");

const A_FIGURE: (&str, Takes) = ("figure", Takes::Entity);

laurus_scene::part! {
    "ragdoll" => Ragdoll says "Lets a figure go limp as bodies joined at its bones when struck or falling, and rise again." {
        is_limp: bool = false, Kind::Flag, "Whether the figure lies limp, which a save keeps.";
        struck_over: f32 = 80.0, Kind::number(0.0, 1e9, "N·s"), "How hard a blow fells it, in newton-seconds.";
        falls_at: f32 = 15.0, Kind::number(0.0, 1e4, "m/s"), "How fast its walker falls before it goes limp, in metres a second.";
        kilograms: Option<f32> = None, Kind::number(1e-2, 1e6, "kg"), "What the whole figure weighs, or a person's weight where none is said.";
        rises_after: Option<f32> = None, SECONDS, "How long it lies still before it rises by itself, or never where none is said.";
        rises_with: String = String::new(), Kind::Text, "The clip it gets up with, or none to blend back to standing.";
        rises_over: f32 = 0.6, Kind::number(0.0, 60.0, "s"), "How long the blend back to standing takes, in seconds.";
    }
}

laurus_scene::part! {
    "bone" => Bone says "Says how one joint of the ragdoll above it bends, where the defaults are wrong." {
        joint: String = String::new(), Kind::Text, "The joint of the rig it speaks of.";
        bends: String = BY_NAME.to_owned(), Kind::OneOf(&BENDS), "How the joint bends, or by its name, or stiff to have no limb of it.";
        length: Option<f32> = None, METRES, "How long its limb is, in metres, or as far as the next joint.";
        width: Option<f32> = None, METRES, "How wide its limb is, in metres.";
        leans: Option<f32> = None, DEGREES_EITHER_WAY, "How far a socket leans either way, in degrees.";
        twists: Option<f32> = None, DEGREES_EITHER_WAY, "How far it twists about its own length either way, in degrees.";
        least: Option<f32> = None, DEGREES, "The least a hinge bends, in degrees.";
        most: Option<f32> = None, DEGREES, "The most a hinge bends, in degrees.";
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Glimpse {
    model: Standing,
    stands: Vec<Affine3A>,
    seconds: f32,
}

#[derive(Clone, Debug, Default, PartialEq, Component)]
pub struct Glimpses {
    was: Option<Glimpse>,
    is: Option<Glimpse>,
}

#[derive(Clone, Debug, Default, PartialEq, Component)]
pub struct Blows(Vec<Blow>);

fn bones_below(world: &World, figure: Entity) -> Vec<Bone> {
    let mut bones: Vec<Bone> = world
        .get::<Children>(figure)
        .into_iter()
        .flatten()
        .filter_map(|child| world.get::<Bone>(*child).cloned())
        .collect();

    bones.sort_by(|one, other| one.joint.cmp(&other.joint));
    bones
}

fn hung_below(world: &World, figure: Entity) -> Vec<String> {
    world
        .get::<Children>(figure)
        .into_iter()
        .flatten()
        .filter_map(|child| world.get::<Swing>(*child))
        .map(|swing| swing.joint.clone())
        .collect()
}

fn planned_of(world: &World, figure: Entity, rig: &Rig) -> Vec<Planned> {
    let hung = hung_below(world, figure);
    let named: Vec<&str> = hung.iter().map(String::as_str).collect();

    planned(rig, &bones_below(world, figure), &all_below(rig, &named))
}

pub fn limbs_of(world: &World, figure: Entity) -> Vec<Limb> {
    let Some(posture) = world.get::<Posture>(figure) else {
        return Vec::new();
    };

    planned_of(world, figure, posture.rig())
        .into_iter()
        .map(|planned| Limb {
            joint: planned.joint,
            reaches: planned.reaches,
            round: planned.round,
        })
        .collect()
}

fn eyes_below(world: &World, entity: Entity) -> Option<Entity> {
    let mut to_see = vec![entity];

    while let Some(entity) = to_see.pop() {
        for child in world.get::<Children>(entity).into_iter().flatten() {
            if world.get::<View>(*child).is_some() {
                return Some(*child);
            }

            to_see.push(*child);
        }
    }

    None
}

fn is_put(world: &mut World, entity: Entity, place: Place) {
    if let Some(mut between) = world.get_mut::<Between>(entity) {
        between.before = place.clone();
    }

    if let Some(mut was) = world.get_mut::<Place>(entity) {
        *was = place;
    }
}

fn under(world: &World, entity: Entity) -> Standing {
    world
        .get::<ChildOf>(entity)
        .map_or_else(Standing::default, |above| {
            truly_standing(
                above.parent(),
                |entity| world.get::<Place>(entity).cloned(),
                |entity| world.get::<ChildOf>(entity).map(ChildOf::parent),
            )
        })
}

pub fn figures_are_glimpsed(world: &mut World) {
    let seconds = world.resource::<Clock>().passed.as_secs_f32();
    let mut figures = world.query_filtered::<(Entity, &Posture), (With<Ragdoll>, Without<Limbs>)>();

    let seen: Vec<(Entity, Glimpse)> = figures
        .iter(world)
        .filter(|(_, posture)| !posture.stood().is_empty())
        .map(|(entity, posture)| {
            (
                entity,
                Glimpse {
                    model: shown_now(world, entity),
                    stands: posture.stood().to_vec(),
                    seconds,
                },
            )
        })
        .collect();

    for (entity, glimpse) in seen {
        let mut figure = world.entity_mut(entity);

        let mut glimpses = figure.entry::<Glimpses>().or_default();

        let mut glimpses = glimpses.get_mut();

        if seconds > 0.0 || glimpses.is.is_none() {
            glimpses.was = glimpses.is.replace(glimpse);
        }
    }
}

pub fn limp_figures_are_posed(world: &mut World) {
    let share = f64::from(world.resource::<Clock>().share_of_a_step);
    let mut figures = world.query::<(Entity, &Limbs, &Fallen)>();

    let posed: Vec<(Entity, Vec<Affine3A>)> = figures
        .iter(world)
        .filter(|(_, limbs, _)| limbs.has_stepped())
        .filter_map(|(entity, limbs, fallen)| {
            let bodies: Vec<Laid> = limbs
                .was
                .iter()
                .zip(&limbs.is)
                .map(|(was, is)| was.between(is, share))
                .collect();

            Some((entity, fallen.posed(&bodies, &shown_now(world, entity))?))
        })
        .collect();

    for (entity, stands) in posed {
        if let Some(mut posture) = world.get_mut::<Posture>(entity) {
            posture.lies_as(stands);
        }
    }
}

fn is_struck(world: &World, figure: Entity, walker: Option<Entity>) -> Option<Blow> {
    [Some(figure), walker]
        .into_iter()
        .flatten()
        .filter_map(|entity| struck(world, entity))
        .max_by(|one, other| one.impulse.length().total_cmp(&other.impulse.length()))
}

fn falls(world: &World, walker: Option<Entity>, falls_at: f32) -> bool {
    walker
        .and_then(|walker| world.get::<Walking>(walker))
        .is_some_and(|walking| {
            walking.does() == Doing::InTheAir && walking.goes().y < -f64::from(falls_at)
        })
}

fn goes_limp(world: &mut World, figure: Entity) -> bool {
    let Some(ragdoll) = world.get::<Ragdoll>(figure).cloned() else {
        return false;
    };
    let Some(posture) = world.get::<Posture>(figure) else {
        return false;
    };

    if posture.stood().is_empty() {
        return false;
    }

    let walker = who_walks(world, figure);
    let carrier = walker.unwrap_or(figure);
    let plan = planned_of(world, figure, posture.rig());
    let kilograms = ragdoll.kilograms.map_or_else(
        || {
            walker
                .and_then(|walker| world.get::<Walker>(walker))
                .map_or(KILOGRAMS_OF_A_FIGURE, |walker| f64::from(walker.kilograms))
        },
        f64::from,
    );

    let glimpses = world.get::<Glimpses>(figure);
    let now = glimpses.and_then(|glimpses| glimpses.is.as_ref());
    let before = glimpses.and_then(|glimpses| glimpses.was.as_ref());
    let seen = now.map_or_else(
        || Seen {
            model: stands_now(world, figure),
            stands: posture.stood(),
        },
        |glimpse| Seen {
            model: glimpse.model,
            stands: &glimpse.stands,
        },
    );
    let hangs = stands_as_it_falls(world, figure);
    let earlier = now.zip(before).map(|(now, before)| {
        (
            Seen {
                model: before.model,
                stands: &before.stands,
            },
            now.seconds,
        )
    });

    let Some(Made {
        mut limbs,
        mut fallen,
    }) = made(
        posture.rig(),
        &plan,
        seen,
        hangs.as_deref().unwrap_or(seen.stands),
        earlier,
        kilograms,
        carrier,
    )
    else {
        return false;
    };

    if let Some(lain) = world.get::<Lain>(figure)
        && lain.limbs.len() == limbs.len()
    {
        fallen.still_for = lain.still_for;

        for (limb, laid) in limbs.iter_mut().zip(&lain.limbs) {
            limb.starts = *laid;
        }
    }

    let (layer, passes) = walker
        .and_then(|walker| world.get::<Walker>(walker))
        .map(|walker| (walker.layer.clone(), walker.passes.clone()))
        .unwrap_or_default();
    let blows = world
        .entity_mut(figure)
        .take::<Blows>()
        .map(|Blows(blows)| blows)
        .unwrap_or_default();

    let mut limbs = Limbs::of(limbs);

    limbs.blows = blows;
    limbs.layer = layer;
    limbs.passes = passes;

    world
        .entity_mut(figure)
        .remove::<(Glimpses, Lain)>()
        .insert((limbs, fallen));

    if walker.is_some() {
        world.entity_mut(carrier).insert(Limp);
    }

    if world.get::<Between>(carrier).is_none()
        && let Some(place) = world.get::<Place>(carrier).cloned()
    {
        world.entity_mut(carrier).insert(Between { before: place });
    }

    true
}

pub fn is_told_from_elsewhere(world: &World) -> bool {
    world
        .get_resource::<Net>()
        .is_some_and(Net::is_told_the_world)
}

pub fn figures_go_limp(world: &mut World) {
    let is_told = is_told_from_elsewhere(world);
    let mut figures = world.query_filtered::<(Entity, &Ragdoll), Without<Limbs>>();

    let standing: Vec<(Entity, Ragdoll)> = figures
        .iter(world)
        .map(|(entity, ragdoll)| (entity, ragdoll.clone()))
        .collect();

    for (figure, ragdoll) in standing {
        if !ragdoll.is_limp {
            if is_told {
                continue;
            }

            let walker = who_walks(world, figure);
            let blow = is_struck(world, figure, walker)
                .filter(|blow| blow.impulse.length() >= f64::from(ragdoll.struck_over));

            if blow.is_none() && !falls(world, walker, ragdoll.falls_at) {
                continue;
            }

            if let Some(blow) = blow {
                world
                    .entity_mut(figure)
                    .entry::<Blows>()
                    .or_default()
                    .get_mut()
                    .0
                    .push(blow);
            }

            if let Some(mut ragdoll) = world.get_mut::<Ragdoll>(figure) {
                ragdoll.is_limp = true;
            }
        }

        goes_limp(world, figure);
    }
}

pub fn wind_blows_on_limbs(world: &mut World) {
    let air = wind_of(world);
    let mut figures = world.query::<(&mut Limbs, Option<&Sheltered>)>();

    for (mut limbs, sheltered) in figures.iter_mut(world) {
        let share_once_it_is_known = sheltered
            .and_then(Sheltered::share_of_the_wind)
            .unwrap_or_default();

        limbs.air = air * share_once_it_is_known;
    }
}

fn faces_as_it_lies(world: &mut World, figure: Entity) {
    let hips = world
        .get::<Limbs>(figure)
        .and_then(|limbs| limbs.is.first().copied());

    if let Some(hips) = hips
        && let Some(mut fallen) = world.get_mut::<Fallen>(figure)
    {
        fallen.facing = fallen.faces(&hips).or(fallen.facing);
    }
}

fn carrier_follows(world: &mut World, figure: Entity) {
    let Some(fallen) = world.get::<Fallen>(figure).cloned() else {
        return;
    };
    let Some(hips) = world
        .get::<Limbs>(figure)
        .and_then(|limbs| limbs.is.first().copied())
    else {
        return;
    };

    let scale = f64::from(stands_now(world, figure).scale());
    let ground = ground_under(
        world,
        figure,
        hips.at,
        METRES_THE_GROUND_IS_LOOKED_FOR_UNDER_THE_HIPS * scale,
    )
    .map_or(hips.at.y - fallen.hips_stand_at, |met| met.at.y);
    let carrier = fallen.carrier;
    let feet = DVec3::new(hips.at.x, ground, hips.at.z);

    if let Some(place) = world.get::<Place>(carrier).cloned() {
        let under = under(world, carrier);
        let stands = under.with(&place);

        let moved = Place {
            at: under
                .place_of(&Standing {
                    at: feet,
                    turned: stands.turned,
                })
                .at,
            ..place.clone()
        };

        if moved != place {
            world.entity_mut(carrier).insert(moved);
        }
    }
}

fn turned_to_face(world: &mut World, fallen: &Fallen, figure: Entity) {
    let Some(facing) = fallen.facing else {
        return;
    };

    let ahead = stands_now(world, figure)
        .toward(Vec3::Z)
        .as_dvec3()
        .with_y(0.0);
    let Some(ahead) = ahead.try_normalize() else {
        return;
    };
    let by = ahead.cross(facing).y.atan2(ahead.dot(facing)) as f32;

    if let Some(place) = world.get::<Place>(fallen.carrier).cloned() {
        is_put(world, fallen.carrier, turned_about_the_upright(&place, by));
    }

    if let Some(eyes) = eyes_below(world, fallen.carrier)
        && let Some(place) = world.get::<Place>(eyes).cloned()
    {
        is_put(world, eyes, turned_about_the_upright(&place, -by));
    }
}

fn plays_its_rising(world: &mut World, figure: Entity, ragdoll: &Ragdoll) {
    let has_it = world.get::<Posture>(figure).is_some_and(|posture| {
        !ragdoll.rises_with.is_empty() && posture.rig().clip_named(&ragdoll.rises_with).is_some()
    });

    if has_it {
        world.spawn((
            Over {
                fades_over: ragdoll.rises_over,
                leaves: true,
                rank: HIGHEST_RANK,
                ..Over::default()
            },
            Motion {
                clip: ragdoll.rises_with.clone(),
                loops: false,
                blends_over: 0.0,
                ..Motion::default()
            },
            ChildOf(figure),
        ));
    }
}

fn rises(world: &mut World, figure: Entity) {
    let Some(fallen) = world.get::<Fallen>(figure).cloned() else {
        world.entity_mut(figure).remove::<(Limbs, Sheltered)>();

        return;
    };
    let lay = world
        .get::<Limbs>(figure)
        .map(|limbs| limbs.is.clone())
        .unwrap_or_default();
    let ragdoll = world.get::<Ragdoll>(figure).cloned().unwrap_or_default();

    turned_to_face(world, &fallen, figure);

    let model = stands_now(world, figure);

    if let Some(lies) = fallen.posed(&lay, &model)
        && let Some(mut posture) = world.get_mut::<Posture>(figure)
    {
        posture.lies_as(lies);
        posture.rises_over(ragdoll.rises_over);
    }

    world
        .entity_mut(figure)
        .remove::<(Limbs, Fallen, Glimpses, Blows, Sheltered)>();

    if let Ok(mut carrier) = world.get_entity_mut(fallen.carrier) {
        carrier.remove::<Limp>();
    }

    if let Some(mut ragdoll) = world.get_mut::<Ragdoll>(figure)
        && ragdoll.is_limp
    {
        ragdoll.is_limp = false;
    }

    plays_its_rising(world, figure, &ragdoll);
}

pub fn limp_figures_lie_and_rise(world: &mut World) {
    let is_told = is_told_from_elsewhere(world);
    let seconds = world.resource::<Clock>().passed.as_secs_f32();
    let mut figures = world.query::<(Entity, &Limbs, Option<&Fallen>, Option<&Ragdoll>)>();

    let lying: Vec<(Entity, bool, Option<Ragdoll>)> = figures
        .iter(world)
        .map(|(entity, limbs, fallen, ragdoll)| {
            let lay_still = fallen.is_some_and(|fallen| fallen.still_for > 0.0);
            let lies_still = limbs.lie_still() || (lay_still && limbs.still_lie_still());

            (entity, lies_still, ragdoll.cloned())
        })
        .collect();

    for (figure, lies_still, ragdoll) in lying {
        let Some(ragdoll) = ragdoll else {
            rises(world, figure);

            continue;
        };

        if !world.get::<Limbs>(figure).is_some_and(Limbs::has_stepped) {
            continue;
        }

        if !is_told {
            carrier_follows(world, figure);
        }

        faces_as_it_lies(world, figure);

        let still_for = world.get_mut::<Fallen>(figure).map_or(0.0, |mut fallen| {
            fallen.still_for = if lies_still {
                fallen.still_for + seconds
            } else {
                0.0
            };

            fallen.still_for
        });

        let has_lain_long_enough =
            !is_told && ragdoll.rises_after.is_some_and(|after| still_for >= after);

        if !ragdoll.is_limp || has_lain_long_enough {
            rises(world, figure);
        }
    }
}

fn figure_of(world: &World, person: Entity) -> Option<Entity> {
    if world.get::<Fallen>(person).is_some() {
        return Some(person);
    }

    let mut to_see = vec![person];

    while let Some(entity) = to_see.pop() {
        for child in world.get::<Children>(entity).into_iter().flatten() {
            if world.get::<Fallen>(*child).is_some() {
                return Some(*child);
            }

            to_see.push(*child);
        }
    }

    None
}

pub fn who_is_played_rises(world: &mut World) {
    if is_told_from_elsewhere(world) {
        return;
    }

    for (player, person) in who_is_played_here(world) {
        if world.resource::<Asked>().0.of(player).pressed(LEAP) {
            a_person_rises(world, person);
        }
    }
}

pub fn a_person_rises(world: &mut World, person: Entity) {
    if let Some(figure) = figure_of(world, person)
        && world.get::<Limbs>(figure).is_some_and(Limbs::lie_still)
        && let Some(mut ragdoll) = world.get_mut::<Ragdoll>(figure)
    {
        ragdoll.is_limp = false;
    }
}

fn a_figure(world: &World, call: &Call<'_>) -> Result<Entity, Refusal> {
    let figure = call.entity(0)?;
    let found = world.get_entity(figure).map_err(|_| Refusal::Gone)?;

    if found.get::<Ragdoll>().is_none() {
        return Err(Refusal::Without {
            part: Ragdoll::NAME,
        });
    }

    Ok(figure)
}

fn is_limp(world: &World, figure: Entity) -> bool {
    world.get::<Limbs>(figure).is_some()
        || world
            .get::<Ragdoll>(figure)
            .is_some_and(|ragdoll| ragdoll.is_limp)
}

fn limp_or_not(world: &mut World, call: &Call<'_>, limp: bool) -> Result<Said, Refusal> {
    let figure = a_figure(world, call)?;
    let was = is_limp(world, figure);

    if let Some(mut ragdoll) = world.get_mut::<Ragdoll>(figure)
        && ragdoll.is_limp != limp
    {
        ragdoll.is_limp = limp;
    }

    a_script_wrote(world, figure, Ragdoll::NAME, &["is_limp"]);

    Ok(Said::Flag(was != limp))
}

fn strike(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    let struck = call.entity(0)?;
    let blow = Blow {
        at: call.vector(1)?,
        impulse: call.vector(2)?,
    };

    if !blow.at.is_finite() {
        return Err(call.refusal(1, Takes::Vector));
    }

    if !blow.impulse.is_finite() {
        return Err(call.refusal(2, Takes::Vector));
    }

    if may_break(world, struck) {
        return Ok(Said::Flag(is_struck_to_break(world, struck, blow)));
    }

    let figure = figure_met(world, struck).map_or_else(|| a_figure(world, call), Ok)?;

    if let Some(mut limbs) = world.get_mut::<Limbs>(figure) {
        limbs.blows.push(blow);

        return Ok(Said::Flag(true));
    }

    let struck_over = world
        .get::<Ragdoll>(figure)
        .map_or(f32::INFINITY, |ragdoll| ragdoll.struck_over);

    if blow.impulse.length() >= f64::from(struck_over) || is_limp(world, figure) {
        world
            .entity_mut(figure)
            .entry::<Blows>()
            .or_default()
            .get_mut()
            .0
            .push(blow);

        if let Some(mut ragdoll) = world.get_mut::<Ragdoll>(figure) {
            ragdoll.is_limp = true;
        }

        a_script_wrote(world, figure, Ragdoll::NAME, &["is_limp"]);
    }

    Ok(Said::Flag(is_limp(world, figure)))
}

pub const VERBS: &[Verb] = &[
    Verb {
        name: "go_limp",
        takes: &[A_FIGURE],
        gives: Gives::Flag,
        refuses: &[Refuses::Gone, Refuses::Without],
        says: "Hands a figure with a ragdoll to the physics as bodies joined at its bones, from the pose and the speed it had; false where it already lay limp.",
        example: "try {\n    go_limp(find(\"guard\"));\n} catch (refused) {\n    print(refused);\n}",
        does: |world, call| limp_or_not(world, call, true),
    },
    Verb {
        name: "rise",
        takes: &[A_FIGURE],
        gives: Gives::Flag,
        refuses: &[Refuses::Gone, Refuses::Without],
        says: "Takes a limp figure back into its motion where its hips lie, blending from how it lay or playing the clip its ragdoll rises with; false where it was not limp.",
        example: "try {\n    rise(find(\"guard\"));\n} catch (refused) {\n    print(refused);\n}",
        does: |world, call| limp_or_not(world, call, false),
    },
    Verb {
        name: "is_limp",
        takes: &[A_FIGURE],
        gives: Gives::Flag,
        refuses: &[Refuses::Gone, Refuses::Without],
        says: "Whether a figure lies limp, its bones held by the physics.",
        example: "try {\n    let down = is_limp(find(\"guard\"));\n} catch (refused) {\n    print(refused);\n}",
        does: |world, call| Ok(Said::Flag(is_limp(world, a_figure(world, call)?))),
    },
    Verb {
        name: "strike",
        takes: &[
            ("struck", Takes::Entity),
            ("at", Takes::Vector),
            ("impulse", Takes::Vector),
        ],
        gives: Gives::Flag,
        refuses: &[Refuses::Gone, Refuses::Without],
        says: "Strikes a figure, or the walker it is worn by, at a point with an impulse in newton-seconds, which a limp one takes in the limb nearest and a standing one only if it is as hard as its ragdoll's struck_over, giving whether it lies limp; or strikes what breaks, or a piece of it still standing, giving whether it is hard enough to break it in the step to come.",
        example: "try {\n    strike(find(\"guard\"), vec(0.0, 1.4, 0.0), vec(0.0, 0.0, -120.0));\n} catch (refused) {\n    print(refused);\n}",
        does: strike,
    },
];

#[cfg(test)]
pub mod tests;
