use std::collections::BTreeMap;

use bevy_ecs::{entity::Entity, query::Without, world::World as Entities};
use glam::{DVec2, DVec3, Mat3, Vec3};
use laurus_core::{Besides, Corner, Grid, river::Course};
use laurus_render::{Fog, MeshId, Parcel, ParcelId, Placing, Shape, Stillness, World};
use laurus_scene::{River, Standing};

use crate::{
    cutscenes::points_of,
    error::{Error, Result},
    regions::Afar,
    water::{Filled, dressed},
};

const STATIONS_OF_A_STRETCH: usize = 64;
const CORNERS_ACROSS: usize = 9;

#[derive(Clone, Debug, PartialEq)]
struct Asked {
    river: River,
    points: Vec<DVec3>,
}

#[derive(Debug, PartialEq)]
pub struct Ribbon {
    pub middle: DVec3,
    pub grid: Grid,
    pub corners: Vec<Corner>,
    pub indices: Vec<u32>,
}

struct Made {
    stretches: Vec<(DVec3, MeshId)>,
    parcel: ParcelId,
}

struct Laid {
    asked: Asked,
    course: Option<Course>,
    made: Option<Made>,
}

#[derive(Default)]
pub struct Rivers {
    of: BTreeMap<Entity, Laid>,
}

fn normals_down(course: &Course) -> Vec<Vec3> {
    let stations = &course.stations;
    let last = stations.len() - 1;

    (0..=last)
        .map(|station| {
            let [before, after] =
                [station.saturating_sub(1), (station + 1).min(last)].map(|at| stations[at].at);

            let goes = after - before;
            let level = DVec2::new(goes.x, goes.z);

            let slope = level * goes.y / level.length_squared().max(f64::EPSILON);

            DVec3::new(-slope.x, 1.0, -slope.y).normalize().as_vec3()
        })
        .collect()
}

pub fn ribbons_down(course: &Course) -> Vec<Ribbon> {
    let normals = normals_down(course);
    let last = course.stations.len() - 1;

    (0..last)
        .step_by(STATIONS_OF_A_STRETCH)
        .map(|first| {
            let stations = first..(first + STATIONS_OF_A_STRETCH).min(last) + 1;
            let middle = course.stations[stations.start]
                .at
                .midpoint(course.stations[stations.end - 1].at);

            let corners: Vec<Corner> = stations
                .clone()
                .flat_map(|station| (0..CORNERS_ACROSS).map(move |across| (station, across)))
                .map(|(station, across)| {
                    let normal = normals[station];
                    let station = &course.stations[station];
                    let share = across as f64 / (CORNERS_ACROSS - 1) as f64;
                    let aside = (share * 2.0 - 1.0) * course.half;
                    let [x, z] = station.aside.as_vec2().to_array();

                    Corner {
                        position: (station.beside(aside) - middle).as_vec3().to_array(),
                        normal: normal.to_array(),
                        tangent: [x, 0.0, z, 1.0],
                        at: [aside as f32, station.gone as f32],
                    }
                })
                .collect();
            let half = corners
                .iter()
                .flat_map(|corner| corner.position)
                .fold(0.0_f32, |most, part| most.max(part.abs()));

            let row = CORNERS_ACROSS as u32;
            let indices = (0..stations.len() as u32 - 1)
                .flat_map(|down| (0..row - 1).map(move |across| down * row + across))
                .flat_map(|corner| {
                    [
                        corner,
                        corner + 1,
                        corner + row,
                        corner + row,
                        corner + 1,
                        corner + row + 1,
                    ]
                })
                .collect();

            Ribbon {
                middle,
                grid: Grid {
                    centre: [0.0; 3],
                    half,
                },
                corners,
                indices,
            }
        })
        .collect()
}

const fn filled(river: &River) -> Filled {
    Filled {
        colour: river.colour,
        clear: river.clear,
        murky: river.murky,
        ripples: river.ripples,
        runs: Some(river.speed),
    }
}

fn stretches(
    course: &Course,
    river: &River,
    world: &World,
) -> laurus_render::Result<(Vec<(DVec3, MeshId)>, Parcel)> {
    let mut loader = world.loader();

    let material = loader.material(&dressed(&filled(river)))?;
    let stretches = ribbons_down(course)
        .into_iter()
        .map(|ribbon| {
            let corners: Vec<u8> = ribbon
                .corners
                .iter()
                .flat_map(|corner| ribbon.grid.packed(corner))
                .collect();

            let mesh = loader.mesh(&Shape {
                grid: ribbon.grid,
                corners: &corners,
                indices: &ribbon.indices,
                material,
                holds: &[],
                morphs: &[],
                besides: Besides::NOTHING,
            })?;

            Ok((ribbon.middle, mesh))
        })
        .collect::<laurus_render::Result<_>>()?;

    Ok((stretches, loader.parcel()?))
}

fn made(course: &Course, river: &River, world: &mut World) -> Result<Made> {
    let rendering = |source| Error::Render { source };

    let (stretches, parcel) = stretches(course, river, world).map_err(rendering)?;
    let parcel = world.take_in(parcel).map_err(rendering)?;

    Ok(Made { stretches, parcel })
}

impl Laid {
    fn through(asked: Asked, world: &mut World) -> Self {
        let River { wide, deep, .. } = asked.river;

        let course = Course::through(&asked.points, f64::from(wide), f64::from(deep));
        let made = course.as_ref().and_then(|course| {
            made(course, &asked.river, world)
                .inspect_err(|error| {
                    tracing::error!(
                        error = error as &dyn std::error::Error,
                        "a river is left out"
                    );
                })
                .ok()
        });

        Self {
            asked,
            course,
            made,
        }
    }
}

impl Rivers {
    pub fn follow(&mut self, entities: &mut Entities, world: &mut World) {
        let mut rivers = entities.query_filtered::<(Entity, &River), Without<Afar>>();

        let asked: BTreeMap<Entity, Asked> = rivers
            .iter(entities)
            .map(|(entity, river)| {
                let points = points_of(entities, entity)
                    .into_iter()
                    .map(|(_, at)| at)
                    .collect();

                (
                    entity,
                    Asked {
                        river: river.clone(),
                        points,
                    },
                )
            })
            .collect();

        for (_, gone) in self
            .of
            .extract_if(.., |entity, laid| asked.get(entity) != Some(&laid.asked))
        {
            if let Some(made) = gone.made {
                world.let_go(made.parcel);
            }
        }

        for (entity, asked) in asked {
            self.of
                .entry(entity)
                .or_insert_with(|| Laid::through(asked, world));
        }
    }

    pub fn is_empty(&self) -> bool {
        self.of.is_empty()
    }

    pub fn reach_of(&self, entity: Entity, standing: &Standing) -> Option<[Vec3; 2]> {
        let [least, most] = self.of.get(&entity)?.course.as_ref()?.bounds();
        let from_the_river = standing.turned.inverse();

        let corners = [least.x, most.x].into_iter().flat_map(|x| {
            [least.y, most.y]
                .into_iter()
                .flat_map(move |y| [least.z, most.z].map(|z| DVec3::new(x, y, z)))
        });

        Some(corners.fold(
            [Vec3::INFINITY, Vec3::NEG_INFINITY],
            |[least, most], corner| {
                let within = from_the_river * (corner - standing.at).as_vec3();

                [least.min(within), most.max(within)]
            },
        ))
    }

    pub fn stood(&self, entity: Entity) -> impl Iterator<Item = Placing> {
        self.of
            .get(&entity)
            .and_then(|laid| laid.made.as_ref())
            .into_iter()
            .flat_map(|made| &made.stretches)
            .zip(0..)
            .map(move |((at, mesh), stretch)| Placing {
                whose: (u64::from(entity.index_u32()) << 32) | stretch,
                mesh: *mesh,
                turned: Mat3::IDENTITY,
                at: *at,
                pose: None,
                stillness: Stillness::Moves,
            })
    }

    pub fn murk_seen_from(&self, eye: DVec3) -> Option<Fog> {
        self.of.values().find_map(|laid| {
            let course = laid.course.as_ref()?;
            let face = course.at(DVec2::new(eye.x, eye.z))?.height;

            (eye.y < face && eye.y >= face - course.deep)
                .then(|| filled(&laid.asked.river).murk(face))
        })
    }
}

#[cfg(test)]
mod tests {
    use glam::{DVec2, DVec3, Vec3};
    use laurus_core::river::Course;

    use super::ribbons_down;

    const DOWN: [DVec3; 5] = [
        DVec3::new(1000.0, 30.0, 0.0),
        DVec3::new(1050.0, 22.0, 20.0),
        DVec3::new(1110.0, 14.0, -10.0),
        DVec3::new(1160.0, 13.0, 15.0),
        DVec3::new(1230.0, 0.0, 0.0),
    ];
    const APART_AT_MOST: f64 = 0.03;

    #[test]
    fn a_river_is_drawn_as_high_as_what_floats_in_it_feels_it() {
        let course = Course::through(&DOWN, 8.0, 1.5).expect("a river");
        let ribbons = ribbons_down(&course);

        let mut looked_at = 0;
        let mut farthest: f64 = 0.0;

        for ribbon in &ribbons {
            for triangle in ribbon.indices.as_chunks::<3>().0 {
                let [a, b, c] =
                    triangle.map(|corner| Vec3::from(ribbon.corners[corner as usize].position));

                let place = ribbon.middle + ((a + b + c) / 3.0).as_dvec3();
                let felt = course
                    .at(DVec2::new(place.x, place.z))
                    .expect("the ribbon lies within the river");

                assert!((b - a).cross(c - a).y > 0.0, "it faces up");

                farthest = farthest.max((felt.height - place.y).abs());
                looked_at += 1;
            }
        }

        assert!(ribbons.len() > 2 && looked_at > 2000);
        assert!(farthest < APART_AT_MOST, "{farthest}");
    }
}
