use std::{collections::BTreeMap, ops::Range, sync::Arc};

use bevy_ecs::{
    entity::Entity,
    query::{Has, Without},
    world::World as Entities,
};
use glam::{DVec2, DVec3, Mat3, Vec3};
use laurus_core::{
    Besides, Corner, Grid,
    river::{
        Course, Station, Way, courses,
        rapids::{STATIONS_OF_A_REACH, Whitened},
    },
};
use laurus_physics::Rapids;
use laurus_render::{MeshId, Parcel, ParcelId, Placing, Shape, Stillness, World};
use laurus_scene::{River, Standing, Water};

use crate::{
    cutscenes::points_of,
    error::{Error, Result},
    hidden::OutOfSight,
    meanings::as_meant,
    water::{Filled, dressed},
};

const CORNERS_ACROSS: usize = 9;
const DEEPER_THAN_ANY_TROUGH: f64 = 2.0;

#[derive(Clone, Debug, PartialEq)]
struct Asked {
    river: River,
    points: Vec<DVec3>,
    is_unseen: bool,
}

#[derive(Debug, PartialEq)]
pub struct Ribbon {
    pub reach: usize,
    pub middle: DVec3,
    pub grid: Grid,
    pub corners: Vec<Corner>,
    pub indices: Vec<u32>,
}

struct Stretch {
    reach: usize,
    middle: DVec3,
    mesh: MeshId,
}

struct Made {
    stretches: Vec<Stretch>,
    parcel: ParcelId,
}

struct Laid {
    asked: Asked,
    course: Option<Course>,
    shown: Range<usize>,
    white: White,
    made: Option<Made>,
}

struct Whites(Arc<Whitened>);

type White = Vec<Option<Whites>>;

#[derive(Default)]
pub struct Rivers {
    of: BTreeMap<Entity, Laid>,
}

impl PartialEq for Whites {
    fn eq(&self, Self(other): &Self) -> bool {
        Arc::ptr_eq(&self.0, other)
    }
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

    (shown.start / STATIONS_OF_A_REACH..last.div_ceil(STATIONS_OF_A_REACH))
        .map(|reach| {
            let first = reach * STATIONS_OF_A_REACH;
            let stations = first.max(shown.start)..(first + STATIONS_OF_A_REACH).min(last) + 1;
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

                    let aside = station.aside_at(share * 2.0 - 1.0);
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
            let faces_up = |triangle: &[u32; 3]| {
                let [a, b, c] =
                    triangle.map(|corner| Vec3::from(corners[corner as usize].position));

                (b - a).cross(c - a).y > 0.0
            };

            let indices = (0..stations.len() as u32 - 1)
                .flat_map(|down| (0..row - 1).map(move |across| down * row + across))
                .flat_map(|corner| {
                    [
                        [corner, corner + 1, corner + row],
                        [corner + row, corner + 1, corner + row + 1],
                    ]
                })
                .filter(faces_up)
                .flatten()
                .collect();

            Ribbon {
                reach,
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

pub const fn filled(river: &River) -> Filled {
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
    (river, white): (&River, &White),
    world: &World,
) -> laurus_render::Result<(Vec<Stretch>, Parcel)> {
    let mut loader = world.loader();

    let dressed = dressed(&filled(river));
    let plain = loader.material(&dressed)?;

    let stretches = ribbons_down(course, shown)
        .into_iter()
        .map(|ribbon| {
            let corners: Vec<u8> = ribbon
                .corners
                .iter()
                .flat_map(|corner| ribbon.grid.packed(corner))
                .collect();

            let material = match white.get(ribbon.reach) {
                Some(Some(Whites(whitened))) => loader.water_running_white(&dressed, whitened)?,
                _ => plain,
            };
            let mesh = loader.mesh(&Shape {
                grid: ribbon.grid,
                corners: &corners,
                indices: &ribbon.indices,
                material,
                holds: &[],
                morphs: &[],
                besides: Besides::NOTHING,
            })?;

            Ok(Stretch {
                reach: ribbon.reach,
                middle: ribbon.middle,
                mesh,
            })
        })
        .collect::<laurus_render::Result<_>>()?;

    Ok((stretches, loader.parcel()?))
}

fn made(
    (course, shown): (&Course, &Range<usize>),
    (river, white): (&River, &White),
    world: &mut World,
) -> Result<Made> {
    let rendering = |source| Error::Render { source };

    let (stretches, parcel) =
        stretches((course, shown), (river, white), world).map_err(rendering)?;
    let parcel = world.take_in(parcel).map_err(rendering)?;

    Ok(Made { stretches, parcel })
}

pub fn rivers_shown(entities: &mut Entities) -> Vec<(Entity, River, bool)> {
    let mut rivers = entities.query::<(Entity, &River, Has<OutOfSight>)>();

    rivers
        .iter(entities)
        .map(|(entity, river, is_unseen)| {
            let river = as_meant(entities, entity, river).into_owned();

            (entity, river, is_unseen)
        })
        .collect()
}

impl Asked {
    fn differs_in_colour_alone(&self, other: &Self) -> bool {
        let coloured_alike = Self {
            river: River {
                colour: other.river.colour,
                means: other.river.means.clone(),
                ..self.river.clone()
            },
            ..self.clone()
        };

        self != other && coloured_alike == *other
    }
}

impl Laid {
    fn is_coloured_anew(&mut self, asked: &Asked, world: &mut World) {
        self.asked = asked.clone();
        self.shown = 0..0;

        if let Some(made) = self.made.take() {
            world.let_go(made.parcel);
        }
    }

    const fn asked(asked: Asked) -> Self {
        Self {
            course: None,
            asked,
            shown: 0..0,
            white: White::new(),
            made: None,
        }
    }

    fn way(&self) -> Way<'_> {
        let River { wide, deep, .. } = self.asked.river;

        Way {
            points: &self.asked.points,
            wide: f64::from(wide),
            deep: f64::from(deep),
        }
    }

    fn runs(&mut self, course: Option<Course>, world: &mut World) {
        if self.course == course {
            return;
        }

        self.course = course;
        self.shown = 0..0;

        if let Some(made) = self.made.take() {
            world.let_go(made.parcel);
        }
    }

    fn white_by(&self, river: Entity, rapids: &Rapids) -> White {
        let stations = self
            .course
            .as_ref()
            .map_or(0, |course| course.stations.len());

        (0..stations.div_ceil(STATIONS_OF_A_REACH))
            .map(|reach| rapids.of(river, reach).cloned().map(Whites))
            .collect()
    }

    fn shows(&mut self, waters: &[(&Water, &Standing)], white: White, world: &mut World) {
        let Some(course) = self.course.as_ref().filter(|_| !self.asked.is_unseen) else {
            return;
        };
        let shown = shown_of(course, waters);

        if self.shown == shown && self.white == white {
            return;
        }

        if let Some(made) = self.made.take() {
            world.let_go(made.parcel);
        }

        self.made = made((course, &shown), (&self.asked.river, &white), world)
            .inspect_err(|error| {
                tracing::error!(
                    error = error as &dyn std::error::Error,
                    "a river is left out"
                );
            })
            .ok();
        self.shown = shown;
        self.white = white;
    }
}

impl Rivers {
    fn are_joined(&mut self, world: &mut World) {
        let ways: Vec<Way<'_>> = self.of.values().map(Laid::way).collect();
        let courses = courses(&ways);

        for (laid, course) in self.of.values_mut().zip(courses) {
            laid.runs(course, world);
        }
    }

    pub fn follow(&mut self, entities: &mut Entities, world: &mut World) {
        let asked: BTreeMap<Entity, Asked> = rivers_shown(entities)
            .into_iter()
            .map(|(entity, river, is_unseen)| {
                let points = points_of(entities, entity)
                    .into_iter()
                    .map(|(_, at)| at)
                    .collect();

                (
                    entity,
                    Asked {
                        river,
                        points,
                        is_unseen,
                    },
                )
            })
            .collect();

        for (entity, asked) in &asked {
            if let Some(laid) = self.of.get_mut(entity)
                && laid.asked.differs_in_colour_alone(asked)
            {
                laid.is_coloured_anew(asked, world);
            }
        }

        let mut changes = false;

        for (_, gone) in self
            .of
            .extract_if(.., |entity, laid| asked.get(entity) != Some(&laid.asked))
        {
            changes = true;

            if let Some(made) = gone.made {
                world.let_go(made.parcel);
            }
        }

        for (entity, asked) in asked {
            self.of.entry(entity).or_insert_with(|| {
                changes = true;
                Laid::asked(asked)
            });
        }

        if changes {
            self.are_joined(world);
        }

        let mut waters = entities.query_filtered::<(&Water, &Standing), Without<OutOfSight>>();

        let waters: Vec<(&Water, &Standing)> = waters.iter(entities).collect();

        let rapids = entities.resource::<Rapids>();

        for (entity, laid) in &mut self.of {
            let white = laid.white_by(*entity, rapids);

            laid.shows(&waters, white, world);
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
            .map(move |stretch| Placing {
                whose: (u64::from(entity.index_u32()) << 32) | stretch.reach as u64,
                mesh: stretch.mesh,
                turned: Mat3::IDENTITY,
                at: stretch.middle,
                pose: None,
                stillness: Stillness::Moves,
            })
    }
}

#[cfg(test)]
mod tests {
    use glam::{DVec2, DVec3, Vec3};
    use laurus_core::river::Course;
    use laurus_scene::{River, Standing, Water};

    use super::{Asked, DEEPER_THAN_ANY_TROUGH, ribbons_down, shown_of};

    const DOWN: [DVec3; 5] = [
        DVec3::new(1000.0, 30.0, 0.0),
        DVec3::new(1050.0, 22.0, 20.0),
        DVec3::new(1110.0, 14.0, -10.0),
        DVec3::new(1160.0, 13.0, 15.0),
        DVec3::new(1230.0, 0.0, 0.0),
    ];
    const APART_AT_MOST: f64 = 0.03;
    const BENDS_SHARPLY: [DVec3; 6] = [
        DVec3::new(0.0, 9.0, 0.0),
        DVec3::new(40.0, 8.0, 0.0),
        DVec3::new(48.0, 7.8, 3.0),
        DVec3::new(48.0, 7.6, 7.0),
        DVec3::new(40.0, 7.4, 10.0),
        DVec3::new(0.0, 6.4, 16.0),
    ];
    const APART_AT_MOST_IN_A_SHARP_BEND: f64 = 0.06;

    #[test]
    fn a_river_whose_colour_alone_differs_is_not_laid_anew() {
        let written = Asked {
            river: River::default(),
            points: DOWN.to_vec(),
            is_unseen: false,
        };
        let coloured = |river: River| Asked {
            river,
            ..written.clone()
        };

        let tinted = coloured(River {
            colour: [1.0, 0.0, 0.0],
            means: "danger".to_owned(),
            ..River::default()
        });
        let widened = coloured(River {
            wide: 9.0,
            colour: [1.0, 0.0, 0.0],
            ..River::default()
        });

        assert!(written.differs_in_colour_alone(&tinted));
        assert!(!written.differs_in_colour_alone(&widened));
        assert!(!written.differs_in_colour_alone(&written));
    }

    #[test]
    fn a_river_is_drawn_as_high_as_what_floats_in_it_feels_it() {
        let course = Course::through(&DOWN, 8.0, 1.5).expect("a river");
        let bends = Course::through(&BENDS_SHARPLY, 14.0, 1.5).expect("a river");

        is_drawn_as_it_is_felt(&course, APART_AT_MOST);
        is_drawn_as_it_is_felt(&bends, APART_AT_MOST_IN_A_SHARP_BEND);
    }

    fn is_drawn_as_it_is_felt(course: &Course, apart_at_most: f64) {
        let ribbons = ribbons_down(course, &(0..course.stations.len()));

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

        assert!(ribbons.len() > 1 && looked_at > 1000);
        assert!(farthest < apart_at_most, "{farthest}");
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
