use std::{collections::BTreeMap, ops::Range};

use bevy_ecs::{entity::Entity, query::Without, world::World as Entities};
use glam::{DVec2, DVec3, Mat3, Vec3};
use laurus_core::{
    Besides, Corner, Grid,
    river::{Course, Station},
};
use laurus_render::{Fog, MeshId, Parcel, ParcelId, Placing, Shape, Stillness, World};
use laurus_scene::{River, Standing, Water};

use crate::{
    cutscenes::points_of,
    error::{Error, Result},
    regions::Afar,
    water::{Filled, dressed},
};

const STATIONS_OF_A_STRETCH: usize = 64;
const CORNERS_ACROSS: usize = 9;
const DEEPER_THAN_ANY_TROUGH: f64 = 2.0;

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
    shown: Range<usize>,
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

fn lies_under(station: &Station, (water, standing): (&Water, &Standing)) -> bool {
    let level = station.at.with_y(standing.at.y);
    let within = standing.turned.inverse() * (level - standing.at).as_vec3();

    station.at.y < standing.at.y - DEEPER_THAN_ANY_TROUGH
        && within.x.abs() * 2.0 < water.wide
        && within.z.abs() * 2.0 < water.long
}

fn shown_of(course: &Course, waters: &[(&Water, &Standing)]) -> Range<usize> {
    let is_open = |station: &Station| !waters.iter().any(|water| lies_under(station, *water));

    let first = course.stations.iter().position(is_open);
    let last = course.stations.iter().rposition(is_open);

    first.zip(last).map_or(0..0, |(first, last)| {
        first.saturating_sub(1)..(last + 2).min(course.stations.len())
    })
}

pub fn ribbons_down(course: &Course, shown: &Range<usize>) -> Vec<Ribbon> {
    let normals = normals_down(course);
    let last = shown.end.saturating_sub(1);

    (shown.start..last)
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
    (course, shown): (&Course, &Range<usize>),
    river: &River,
    world: &World,
) -> laurus_render::Result<(Vec<(DVec3, MeshId)>, Parcel)> {
    let mut loader = world.loader();

    let material = loader.material(&dressed(&filled(river)))?;
    let stretches = ribbons_down(course, shown)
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

fn made(
    (course, shown): (&Course, &Range<usize>),
    river: &River,
    world: &mut World,
) -> Result<Made> {
    let rendering = |source| Error::Render { source };

    let (stretches, parcel) = stretches((course, shown), river, world).map_err(rendering)?;
    let parcel = world.take_in(parcel).map_err(rendering)?;

    Ok(Made { stretches, parcel })
}

impl Laid {
    fn through(asked: Asked) -> Self {
        let River { wide, deep, .. } = asked.river;

        Self {
            course: Course::through(&asked.points, f64::from(wide), f64::from(deep)),
            asked,
            shown: 0..0,
            made: None,
        }
    }

    fn shows(&mut self, waters: &[(&Water, &Standing)], world: &mut World) {
        let Some(course) = &self.course else {
            return;
        };
        let shown = shown_of(course, waters);

        if self.shown == shown {
            return;
        }

        if let Some(made) = self.made.take() {
            world.let_go(made.parcel);
        }

        self.made = made((course, &shown), &self.asked.river, world)
            .inspect_err(|error| {
                tracing::error!(
                    error = error as &dyn std::error::Error,
                    "a river is left out"
                );
            })
            .ok();
        self.shown = shown;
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
                .or_insert_with(|| Laid::through(asked));
        }

        let mut waters = entities.query_filtered::<(&Water, &Standing), Without<Afar>>();

        let waters: Vec<(&Water, &Standing)> = waters.iter(entities).collect();

        for laid in self.of.values_mut() {
            laid.shows(&waters, world);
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
    use laurus_scene::{Standing, Water};

    use super::{DEEPER_THAN_ANY_TROUGH, ribbons_down, shown_of};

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
        let ribbons = ribbons_down(&course, &(0..course.stations.len()));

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

    #[test]
    fn a_river_is_drawn_on_under_the_water_it_runs_into_until_no_trough_can_bare_it() {
        const LEVEL: f64 = 5.0;

        let course = Course::through(&DOWN, 8.0, 1.5).expect("a river");
        let water = Water::default();
        let [there, elsewhere] = [1200.0, 5000.0].map(|x| Standing {
            at: DVec3::new(x, LEVEL, 0.0),
            ..Standing::default()
        });

        let shown = shown_of(&course, &[(&water, &there)]);
        let ends = course.stations[shown.end - 1].at.y;

        assert_eq!(shown.start, 0);
        assert!(
            (LEVEL - DEEPER_THAN_ANY_TROUGH - 0.6..LEVEL - DEEPER_THAN_ANY_TROUGH).contains(&ends),
            "{ends}"
        );
        assert_eq!(
            shown_of(&course, &[(&water, &elsewhere)]),
            0..course.stations.len()
        );
    }
}
