use bevy_ecs::{
    component::Component,
    entity::Entity,
    query::Has,
    system::{Commands, Query, ResMut},
    world::World,
};
use glam::DVec3;
use laurus_physics::{Rope, Touches};
use laurus_scene::Part;
use laurus_script::{Call, Gives, Refusal, Refuses, Said, Takes, Verb, a_script_wrote};

use super::{Cable, held, slung::as_it_hangs_now, spans::links_of};
use crate::motion::stands_now;

const PLACES_A_HANGING_ONE_IS_LOOKED_AT: u32 = 128;

#[derive(Component)]
pub struct HasLetGo;

pub fn parted_ropes_let_go(
    mut commands: Commands<'_, '_>,
    mut touches: ResMut<'_, Touches>,
    mut ropes: Query<'_, '_, (Entity, &Cable, &mut Rope, Has<HasLetGo>)>,
) {
    for (entity, cable, mut rope, has_let_go) in &mut ropes {
        match (cable.parted.is_some(), has_let_go) {
            (true, false) => {
                commands.entity(entity).insert(HasLetGo);

                if !rope.is_broken {
                    rope.is_broken = true;
                    touches.broke.push(entity);
                }
            }

            (false, true) => {
                commands.entity(entity).remove::<HasLetGo>();
            }

            _ => {}
        }
    }
}

fn nearest_on([from, to]: [DVec3; 2], at: DVec3) -> (f64, f64) {
    let goes = to - from;
    let share = ((at - from).dot(goes) / goes.length_squared()).clamp(0.0, 1.0);
    let share = if share.is_finite() { share } else { 0.0 };

    (share, at.distance(from + goes * share))
}

fn nearest_along(world: &mut World, entity: Entity, at: DVec3) -> Option<(f64, f64)> {
    let solved = as_it_hangs_now(world, entity);
    let cable = world.get::<Cable>(entity)?;
    let links = links_of(world, entity, cable, |entity| stands_now(world, entity));

    links
        .iter()
        .flat_map(|link| {
            let way = solved.get(link.link).cloned().unwrap_or_else(|| {
                let hangs = link.hangs();

                (0..=PLACES_A_HANGING_ONE_IS_LOOKED_AT)
                    .map(|place| {
                        let share = f64::from(place) / f64::from(PLACES_A_HANGING_ONE_IS_LOOKED_AT);

                        (share, hangs.at(share))
                    })
                    .collect()
            });

            way.windows(2)
                .map(|two| {
                    let [(begins, from), (ends, to)] = [two[0], two[1]];

                    let (share, away) = nearest_on([from, to], at);

                    let along =
                        link.metres_before + link.metres * (begins + (ends - begins) * share);

                    (along / link.metres_a_unit, away)
                })
                .collect::<Vec<_>>()
        })
        .min_by(|(_, one), (_, other)| one.total_cmp(other))
}

fn part_rope(world: &mut World, call: &Call<'_>, reach: f64) -> Result<Said, Refusal> {
    let entity = call.entity(0)?;
    let at = call.vector(1)?;

    if !at.is_finite() {
        return Err(call.refusal(1, Takes::Vector));
    }

    let found = world.get_entity(entity).map_err(|_| Refusal::Gone)?;
    let cable = found
        .get::<Cable>()
        .ok_or(Refusal::Without { part: Cable::NAME })?;

    if cable.parted.is_some() {
        return Ok(Said::Nothing);
    }

    let Some((along, _)) = nearest_along(world, entity, at).filter(|(_, away)| *away <= reach)
    else {
        return Ok(Said::Nothing);
    };
    let along = along as f32;

    if let Some(mut cable) = world.get_mut::<Cable>(entity) {
        cable.parted = Some(along);
    }

    a_script_wrote(world, entity, Cable::NAME, &["parted"]);

    Ok(Said::Number(f64::from(along)))
}

pub const VERBS: &[Verb] = &[
    Verb {
        name: "part_rope",
        takes: &[("rope", Takes::Entity), ("at", Takes::Vector)],
        gives: Gives::OrNothing(&Gives::Number),
        refuses: &[Refuses::Gone, Refuses::Without],
        says: "Cuts a cable at the point of it nearest to a place, each half hanging by its own end, and gives how many metres along it that is, as its parted says; () where it is cut already or hangs nowhere.",
        example: "try {\n    part_rope(find(\"line\"), vec(0.0, 3.0, 0.0));\n} catch (refused) {\n    print(refused);\n}",
        does: |world, call| part_rope(world, call, f64::INFINITY),
    },
    Verb {
        name: "part_rope",
        takes: &[
            ("rope", Takes::Entity),
            ("at", Takes::Vector),
            ("reach", Takes::Number),
        ],
        gives: Gives::OrNothing(&Gives::Number),
        refuses: &[Refuses::Gone, Refuses::Without],
        says: "The same, only where it comes within so many metres of the place, as a blade or the end of a ray does; () where it does not.",
        example: "let met = ray(stands_at(me), faces(me), 3.0);\n\nif met != () {\n    part_rope(find(\"line\"), met.at, 0.3);\n}",
        does: |world, call| part_rope(world, call, call.number(2)?),
    },
    held::VERB,
];
