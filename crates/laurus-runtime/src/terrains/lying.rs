use std::{
    collections::BTreeMap,
    fmt::{self, Debug, Formatter},
    sync::Arc,
};

use bevy_ecs::{entity::Entity, query::Without, world::World as Entities};
use glam::{DVec2, DVec3, Vec2};
use laurus_asset::{
    Bed, Beside, Heights, Lay, MOST_LAID_OVER, Neighbour, Relief, Road, Side, Sides,
};
use laurus_scene::{Ground as Cover, Id, Road as Way, Standing};

use crate::{cutscenes::points_of, meanings::as_meant, regions::Afar};

const SHARE_OF_ONE_BEFORE_THE_NEXT_BEGINS: f64 = 0.271_8;
const QUADS_OFF_AND_STILL_BESIDE: f64 = 0.01;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lies {
    pub aside: Vec2,
    pub roads: Arc<[Road]>,
    pub dressed: Vec<Vec<usize>>,
    pub beside: Sides<Theirs>,
}

#[derive(Clone)]
pub struct Theirs {
    pub whose: Entity,
    pub numbers: [u64; 3],
    pub own: Arc<Heights>,
    pub holes: Option<Arc<Heights>>,
    pub relief: Arc<Relief>,
    pub covers: [Option<usize>; MOST_LAID_OVER],
}

#[derive(Clone, PartialEq)]
struct Laid {
    way: Way,
    points: Vec<DVec3>,
    over: Standing,
    road: Option<Road>,
}

#[derive(Default)]
pub struct Ways {
    laid: BTreeMap<(Entity, Entity), Laid>,
}

pub struct Leads {
    pub whose: Entity,
    id: Option<Id>,
    way: Way,
    points: Vec<DVec3>,
    pub cover: Option<Cover>,
}

pub struct Spread {
    pub across: f32,
    pub samples: Option<[u32; 2]>,
}

impl PartialEq for Theirs {
    fn eq(&self, other: &Self) -> bool {
        self.whose == other.whose && self.numbers == other.numbers && self.covers == other.covers
    }
}

impl Debug for Theirs {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("Theirs")
            .field("whose", &self.whose)
            .field("numbers", &self.numbers)
            .field("covers", &self.covers)
            .finish_non_exhaustive()
    }
}

impl Lies {
    pub fn own(&self, raw: &Arc<Heights>, lay: &Lay) -> Arc<Heights> {
        raw.crossed_by(lay, &self.roads)
            .map_or_else(|| Arc::clone(raw), Arc::new)
    }

    pub fn together(&self, own: &Arc<Heights>) -> Arc<Heights> {
        let others =
            Sides::from_each(|side| self.beside.of(side).map(|theirs| Arc::clone(&theirs.own)));

        own.drawn_together_with(&others)
            .map_or_else(|| Arc::clone(own), Arc::new)
    }

    pub fn holes_together(
        &self,
        over: &Heights,
        holes: Option<&Arc<Heights>>,
    ) -> Option<Arc<Heights>> {
        let others =
            Sides::from_each(|side| self.beside.of(side).map(|theirs| theirs.holes.clone()));

        over.holes_drawn_together(holes, &others)
    }

    pub fn beside(&self) -> Beside {
        Sides::from_each(|side| {
            self.beside.of(side).map(|theirs| Neighbour {
                relief: Arc::clone(&theirs.relief),
                covers: theirs.covers,
            })
        })
    }

    pub fn sheets(&self, over: &Heights, lay: &Lay) -> Vec<Arc<Heights>> {
        self.dressed
            .iter()
            .map(|along| {
                let roads = along.iter().filter_map(|road| self.roads.get(*road));

                Arc::new(over.painted_along(lay, roads))
            })
            .collect()
    }
}

impl Spread {
    fn size(&self) -> DVec2 {
        let across = f64::from(self.across);
        let [wide, deep] = self.samples.unwrap_or([2, 2]).map(|samples| samples - 1);

        DVec2::new(across, across * f64::from(deep) / f64::from(wide))
    }

    pub fn aside_at(&self, standing: &Standing) -> Vec2 {
        let size = self.size();
        let at = standing.place_of(&Standing::default()).at;
        let from_the_origin = DVec2::new(-at[0], -at[2]);

        let number = (from_the_origin / size + SHARE_OF_ONE_BEFORE_THE_NEXT_BEGINS).floor();

        (number * size).as_vec2()
    }

    pub fn side_of(&self, standing: &Standing, other: &Standing) -> Option<Side> {
        let [wide, _] = self.samples?;

        let off = f64::from(self.across) / f64::from(wide - 1) * QUADS_OFF_AND_STILL_BESIDE;
        let at = standing.place_of(other).at;
        let steps = (DVec2::new(at[0], at[2]) / self.size()).round();

        let is_level = at[1].abs() < off;
        let is_beside = (DVec2::new(at[0], at[2]) - steps * self.size())
            .abs()
            .max_element()
            < off;
        let is_next_to_it = steps != DVec2::ZERO && steps.abs().max_element() <= 1.0;
        let is_turned_alike = standing.turned.abs_diff_eq(other.turned, 1e-6);

        (is_level && is_beside && is_next_to_it && is_turned_alike)
            .then(|| Side::of([steps.x as i32, steps.y as i32]))
    }

    fn is_under(&self, road: &Road) -> bool {
        let half = self.size() * 0.5;
        let half = if self.samples.is_some() {
            half
        } else {
            DVec2::new(half.x, f64::INFINITY)
        };
        let [least, most] = road.bounds();

        least.cmple(half).all() && most.cmpge(-half).all()
    }
}

pub fn alike(mine: &[Cover], theirs: &[Cover]) -> [Option<usize>; MOST_LAID_OVER] {
    let wherever_painted = |cover: &Cover| Cover {
        painted: String::new(),
        means: String::new(),
        kind: String::new(),
        friction: None,
        bounce: None,
        sounds_like: None,
        ..cover.clone()
    };
    let theirs: Vec<Cover> = theirs
        .iter()
        .skip(1)
        .take(MOST_LAID_OVER)
        .map(wherever_painted)
        .collect();

    let mut found = [None; MOST_LAID_OVER];

    for (cover, found) in mine.iter().skip(1).zip(&mut found) {
        let cover = wherever_painted(cover);

        *found = theirs.iter().position(|other| *other == cover);
    }

    found
}

pub fn all_that_lead(entities: &mut Entities) -> Vec<Leads> {
    let mut ways = entities.query_filtered::<(Entity, &Way), Without<Afar>>();

    let found: Vec<(Entity, Way)> = ways
        .iter(entities)
        .map(|(entity, way)| (entity, way.clone()))
        .collect();

    let mut leads: Vec<Leads> = found
        .into_iter()
        .map(|(whose, way)| Leads {
            whose,
            id: entities.get::<Id>(whose).cloned(),
            way,
            points: points_of(entities, whose)
                .into_iter()
                .map(|(_, at)| at)
                .collect(),
            cover: entities
                .get::<Cover>(whose)
                .map(|cover| as_meant(entities, whose, cover).into_owned()),
        })
        .collect();

    leads.sort_by(|one, other| one.id.cmp(&other.id));

    leads
}

fn road_over(way: &Way, points: &[DVec3], over: &Standing) -> Option<Road> {
    let scale = f64::from(over.scale()).max(f64::MIN_POSITIVE);
    let within = |metres: f32| f64::from(metres) / scale;

    let points: Vec<DVec3> = points
        .iter()
        .map(|at| {
            let point = Standing {
                at: *at,
                ..Standing::default()
            };

            DVec3::from(over.place_of(&point).at)
        })
        .collect();

    Road::through(
        &points,
        Bed {
            wide: within(way.wide),
            shoulders: within(way.shoulders),
            sinks: within(way.sinks),
            clears: within(way.clears),
        },
    )
}

impl Ways {
    pub fn over<'a>(
        &mut self,
        (terrain, standing, spread): (Entity, &Standing, &Spread),
        leads: &'a [Leads],
    ) -> Vec<(Road, &'a Leads)> {
        leads
            .iter()
            .filter_map(|leads| {
                let laid = self.laid.get(&(terrain, leads.whose));

                let road = match laid {
                    Some(laid)
                        if laid.way == leads.way
                            && laid.over == *standing
                            && laid.points == leads.points =>
                    {
                        laid.road.clone()
                    }

                    _ => {
                        let road = road_over(&leads.way, &leads.points, standing);

                        self.laid.insert(
                            (terrain, leads.whose),
                            Laid {
                                way: leads.way.clone(),
                                points: leads.points.clone(),
                                over: *standing,
                                road: road.clone(),
                            },
                        );

                        road
                    }
                };

                road.filter(|road| spread.is_under(road))
                    .map(|road| (road, leads))
            })
            .collect()
    }

    pub fn forget_all_but(&mut self, stands: impl Fn(Entity) -> bool) {
        self.laid
            .retain(|(terrain, road), _| stands(*terrain) && stands(*road));
    }
}
