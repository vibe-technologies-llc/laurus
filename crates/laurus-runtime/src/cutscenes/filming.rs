use bevy_ecs::{entity::Entity, hierarchy::Children, world::World};
use glam::{DVec3, Mat3, Quat, Vec3};
use laurus_core::{OnARail, Rail};
use laurus_render::{Exposure, Flat, View};
use laurus_scene::{
    self as scene, Clock, Curve, Id, Moulding, Point, Profile, River, Road, Row, Standing,
};

use super::{
    Rollings,
    laid::{Laid, named},
    parts::{Cutscene, Dolly, Shot},
};
use crate::{
    cuts::Take,
    lenses::{heeds_its_turning, kept_in_focus},
    panning::as_it_pans_on_the_screen,
    stage::{as_the_world_sees, view_of},
};

const STRAIGHT_UP: f32 = 0.999;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Filmed {
    pub view: View,
    pub take: Take,
}

fn turned_toward(toward: Vec3, up: Vec3) -> Quat {
    let right = toward.cross(up).normalize_or(Vec3::X);

    Quat::from_mat3(&Mat3::from_cols(right, right.cross(toward), -toward)).normalize()
}

fn facing(view: View, toward: DVec3) -> View {
    let Some(toward) = toward.as_vec3().try_normalize() else {
        return view;
    };
    let up = if toward.y.abs() < STRAIGHT_UP {
        Vec3::Y
    } else {
        view.up
    };

    let turned = turned_toward(toward, up);

    View {
        toward,
        up: turned * Vec3::Y,
        ..view
    }
}

pub fn blended(from: View, to: View, share: f32) -> View {
    let between = |from: f32, to: f32| from + (to - from) * share;
    let is_nearer_to = share >= 0.5;

    let turned = turned_toward(from.toward, from.up)
        .slerp(turned_toward(to.toward, to.up), share)
        .normalize();
    let exposure = match (from.exposure, to.exposure) {
        (Exposure::Held { stops: from }, Exposure::Held { stops: to }) => Exposure::Held {
            stops: between(from, to),
        },

        (Exposure::Metered { brighter: from }, Exposure::Metered { brighter: to }) => {
            Exposure::Metered {
                brighter: between(from, to),
            }
        }

        (from, to) => {
            if is_nearer_to {
                to
            } else {
                from
            }
        }
    };
    let white = match (from.white, to.white) {
        (Some(from), Some(to)) => Some(between(from, to)),

        (from, to) => {
            if is_nearer_to {
                to
            } else {
                from
            }
        }
    };

    View {
        position: from.position.lerp(to.position, f64::from(share)),
        toward: turned * Vec3::NEG_Z,
        up: turned * Vec3::Y,
        vertical_field: between(from.vertical_field, to.vertical_field),
        exposure,
        white,
        flat: match (from.flat, to.flat) {
            (Some(from), Some(to)) => Some(Flat {
                high: from.high * (to.high / from.high).powf(share),
            }),
            (from, to) => to.or(from),
        },
        grade: from.grade.between(to.grade, share),
        lens: from.lens.between(to.lens, share),
        shutter: from.shutter.between(to.shutter, share),
    }
}

pub fn points_of(world: &World, dolly: Entity) -> Vec<(Entity, DVec3)> {
    let mut points: Vec<(i32, Option<&Id>, Entity, DVec3)> = world
        .get::<Children>(dolly)
        .into_iter()
        .flat_map(|children| children.iter())
        .filter_map(|child| {
            let point = world.get::<Point>(*child)?;
            let at = world.get::<Standing>(*child)?.at;

            Some((point.rank, world.get::<Id>(*child), *child, at))
        })
        .collect();

    points.sort_by_key(|(rank, id, point, _)| (*rank, *id, *point));

    points
        .into_iter()
        .map(|(.., point, at)| (point, at))
        .collect()
}

pub fn closes(world: &World, goes_along: Entity) -> Option<bool> {
    let dolly = world.get::<Dolly>(goes_along).map(|dolly| dolly.closes);
    let row = world.get::<Row>(goes_along).map(|row| row.closes);
    let profile = world
        .get::<Profile>(goes_along)
        .map(|profile| profile.closes);
    let moulding = world
        .get::<Moulding>(goes_along)
        .map(|moulding| moulding.closes);
    let ways = world.get::<River>(goes_along).map(|_| false);
    let roads = world.get::<Road>(goes_along).map(|_| false);

    [dolly, row, profile, moulding, ways, roads]
        .into_iter()
        .flatten()
        .reduce(|one, other| one || other)
}

pub fn rail_of(world: &World, dolly: Entity) -> Option<Rail> {
    let closes = closes(world, dolly)?;
    let points: Vec<DVec3> = points_of(world, dolly)
        .into_iter()
        .map(|(_, at)| at)
        .collect();

    Some(Rail::through(&points, closes))
}

fn led(world: &World, shot: Entity, said: &Shot, share: f64) -> Option<OnARail> {
    let curve = Curve::named(&said.eases).unwrap_or_default();
    let along = said.leaves_at + (said.comes_to - said.leaves_at) * curve.at(share);

    rail_of(world, named(world, shot, &said.along)?)?.at(along)
}

fn seen_in(world: &World, (shot, said): &(Entity, Shot), ends: f64, seconds: f64) -> Option<View> {
    let stands = |entity: Entity| world.get::<Standing>(entity).copied();

    let eye = if said.from.is_empty() {
        *shot
    } else {
        named(world, *shot, &said.from)?
    };
    let view = world.get::<scene::View>(eye).cloned().unwrap_or_default();
    let lasts = (ends - said.begins).max(f64::MIN_POSITIVE);

    let on_a_rail = led(world, *shot, said, (seconds - said.begins) / lasts);
    let stood = view_of(&view, &stands(eye).unwrap_or_default());

    let mut seen = if on_a_rail.is_some() {
        stood
    } else {
        as_it_pans_on_the_screen(world, eye, stood)
    };

    if let Some(on) = on_a_rail {
        seen.position = on.at;

        if said.faces_along {
            let leads = if said.comes_to < said.leaves_at {
                -on.leads
            } else {
                on.leads
            };

            seen = facing(seen, leads);
        }
    }

    if let Some(sees) = named(world, *shot, &said.sees).and_then(stands) {
        seen = facing(seen, sees.at - seen.position);
    }

    let seen = kept_in_focus(world, eye, heeds_its_turning(seen));

    Some(as_the_world_sees(world, seen))
}

pub fn filmed_at(
    world: &World,
    cutscene: Entity,
    seconds: f64,
    otherwise: Option<View>,
) -> Option<Filmed> {
    let said = world.get::<Cutscene>(cutscene)?;
    let shots = Laid::on(world, cutscene).shots;

    let mut seen = otherwise;
    let mut is_filmed = false;
    let mut cut_to = None;

    for (index, shot) in shots.iter().enumerate() {
        let (_, said_of_it) = shot;

        if said_of_it.begins > seconds {
            break;
        }

        let ends = shots
            .get(index + 1)
            .map_or(said.lasts, |(_, next)| next.begins);
        let Some(view) = seen_in(world, shot, ends, seconds) else {
            continue;
        };
        let eased = seconds - said_of_it.begins;

        is_filmed = true;
        cut_to = if said_of_it.eases_over > 0.0 {
            cut_to
        } else {
            Some(shot.0)
        };
        seen = Some(match seen {
            Some(before) if eased < said_of_it.eases_over => blended(
                before,
                view,
                Curve::InOut.at(eased / said_of_it.eases_over) as f32,
            ),
            _ => view,
        });
    }

    let left = said.lasts - seconds;
    let seen = seen.filter(|_| is_filmed)?;
    let coming_back_to = otherwise.filter(|_| left < said.comes_back_over);

    Some(Filmed {
        view: coming_back_to.map_or(seen, |eye| {
            let share = 1.0 - left / said.comes_back_over;

            blended(seen, eye, Curve::InOut.at(share) as f32)
        }),
        take: Take {
            cutscene,
            cut_to,
            is_coming_back: coming_back_to.is_some(),
        },
    })
}

pub fn shown_at(world: &World, cutscene: Entity) -> f64 {
    let share = f64::from(world.resource::<Clock>().share_of_a_step);
    let rolling = world
        .get_resource::<Rollings>()
        .and_then(|rollings| rollings.each.get(&cutscene));

    rolling.map_or_else(
        || {
            world
                .get::<Cutscene>(cutscene)
                .map_or(0.0, |cutscene| cutscene.seconds)
        },
        |rolling| rolling.before + (rolling.seconds - rolling.before) * share,
    )
}

pub fn filmed(world: &World, otherwise: Option<View>) -> Option<Filmed> {
    world
        .get_resource::<Rollings>()?
        .playing
        .iter()
        .find_map(|cutscene| filmed_at(world, *cutscene, shown_at(world, *cutscene), otherwise))
}
