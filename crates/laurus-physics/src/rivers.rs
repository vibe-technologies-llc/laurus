use std::{collections::BTreeMap, sync::Arc};

use bevy_ecs::{
    entity::Entity,
    resource::Resource,
    system::{Query, ResMut},
};
use glam::DVec3;
use laurus_core::river::{Course, Way, courses, rapids::Reach};
use laurus_scene::{Id, Point, River};

use crate::{
    fluids::Flow,
    hanging::{Hanging, Whereabouts},
};

struct Laid {
    points: Vec<DVec3>,
    wide: f32,
    deep: f32,
    speed: f64,
    course: Option<Course>,
    reaches: Vec<Arc<Reach>>,
    is_new: bool,
    laid_when: u64,
}

#[derive(Default, Resource)]
pub struct Rivers {
    of: BTreeMap<Entity, Laid>,
    times_laid: u64,
}

impl Laid {
    fn through(points: Vec<DVec3>, river: &River) -> Self {
        Self {
            course: None,
            reaches: Vec::new(),
            points,
            wide: river.wide,
            deep: river.deep,
            speed: f64::from(river.speed),
            is_new: true,
            laid_when: 0,
        }
    }

    fn goes_through(&self, points: &[DVec3], river: &River) -> bool {
        self.points == points
            && [self.wide, self.deep] == [river.wide, river.deep]
            && self.speed == f64::from(river.speed)
    }

    fn way(&self) -> Way<'_> {
        Way {
            points: &self.points,
            wide: f64::from(self.wide),
            deep: f64::from(self.deep),
        }
    }
}

impl Rivers {
    fn are_joined(&mut self) {
        let ways: Vec<Way<'_>> = self.of.values().map(Laid::way).collect();
        let courses = courses(&ways);

        for (laid, course) in self.of.values_mut().zip(courses) {
            if laid.course == course {
                continue;
            }

            self.times_laid += 1;
            laid.laid_when = self.times_laid;
            laid.is_new = true;
            laid.reaches = course
                .iter()
                .flat_map(|course| course.reaches(laid.speed))
                .map(Arc::new)
                .collect();
            laid.course = course;
        }
    }

    pub fn of(&self, river: Entity) -> Option<&Course> {
        self.of.get(&river)?.course.as_ref()
    }

    pub fn laid(&self, river: Entity) -> Option<(&Course, u64)> {
        let laid = self.of.get(&river)?;

        Some((laid.course.as_ref()?, laid.laid_when))
    }

    pub(crate) fn reaches(&self) -> impl Iterator<Item = (Entity, usize, &Arc<Reach>)> {
        self.of.iter().flat_map(|(river, laid)| {
            laid.reaches
                .iter()
                .enumerate()
                .map(|(number, reach)| (*river, number, reach))
        })
    }

    pub(crate) fn flows(&self, gravity: DVec3, seconds: f64) -> impl Iterator<Item = Flow<'_>> {
        self.of.values().filter_map(move |laid| {
            Some(Flow::down(
                laid.course.as_ref()?,
                laid.speed,
                gravity,
                seconds,
                laid.is_new,
            ))
        })
    }
}

pub fn rivers_are_laid(
    mut laid: ResMut<'_, Rivers>,
    whereabouts: Whereabouts<'_, '_>,
    rivers: Query<'_, '_, (Entity, &River)>,
    points: Query<'_, '_, (&Point, Option<&Id>)>,
) {
    let were = laid.of.len();

    laid.of.retain(|entity, _| rivers.contains(*entity));

    let mut changes = laid.of.len() != were;

    for (entity, river) in &rivers {
        let mut ranked: Vec<(i32, Option<&Id>, Entity)> = whereabouts
            .below(entity)
            .iter()
            .filter_map(|child| {
                let (point, id) = points.get(*child).ok()?;

                Some((point.rank, id, *child))
            })
            .collect();

        ranked.sort_unstable();

        let through: Vec<DVec3> = ranked
            .into_iter()
            .map(|(.., point)| whereabouts.standing(point).at)
            .collect();

        match laid.of.get_mut(&entity) {
            Some(laid) if laid.goes_through(&through, river) => laid.is_new = false,

            _ => {
                laid.of.insert(entity, Laid::through(through, river));
                changes = true;
            }
        }
    }

    if changes {
        laid.are_joined();
    }
}
