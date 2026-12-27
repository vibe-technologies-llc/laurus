use std::collections::{BTreeMap, BTreeSet};

use bevy_ecs::{
    entity::Entity,
    query::{Has, Or, With, Without},
    world::World,
};
use glam::DVec3;
use laurus_navigation::{By, Footing, Link, Mesh, Seen as SeenFrom};
use laurus_physics::{
    Body, Embodied, Moving, Physics, Walker, Walking, bodies_take_their_places, thickets_stand,
};
use laurus_render::{Area, Gpu, Overlay, View};
use laurus_scene::{Between, Place};

use super::{
    agents::{Headings, Navigates},
    footings::Numbers,
    tiles::{Navigation, tiles_are_laid},
};
use crate::{
    error::Result,
    sliced::{Sight, Sliced},
};

const FARTHEST_SHOWN: f32 = 90.0;
const RAISED_OFF_THE_GROUND: f64 = 0.03;
const A_WAY_IS_RAISED: f64 = 0.12;
const TIMES_AS_WIDE_AS_AN_EDGE: f32 = 2.5;
const PARTS_OF_AN_ARC: u32 = 10;
const AN_ARC_RISES: f64 = 0.35;
const THICK_FROM_THE_SIDE: f64 = 0.08;
const AN_ARROW_IS_LONG: f64 = 0.22;
const MOST_STEPS_TO_SETTLE: usize = 512;
const GROUNDS: [[f32; 3]; 4] = [
    [0.05, 0.62, 0.85],
    [0.95, 0.55, 0.1],
    [0.6, 0.35, 0.95],
    [0.35, 0.8, 0.25],
];
const KINDS: [[f32; 3]; 6] = [
    [0.95, 0.8, 0.2],
    [0.85, 0.25, 0.15],
    [0.15, 0.7, 0.2],
    [0.9, 0.35, 0.75],
    [0.55, 0.3, 0.1],
    [0.2, 0.25, 0.9],
];
const HIDES_THE_GROUND: f32 = 0.28;
const HIDES_AS_A_KIND: f32 = 0.5;
const HIDES_AS_AN_EDGE: f32 = 0.75;
const OF_A_WAY: [f32; 4] = [1.0, 1.0, 1.0, 1.0];

type YetToBeABody = (Or<(With<Body>, With<Walker>)>, Without<Embodied>);
type HeldByABody = (
    Entity,
    Option<&'static Between>,
    Has<Moving>,
    Has<Walking>,
    Has<Place>,
);

struct AsFound {
    entity: Entity,
    between: Option<Between>,
    moves: bool,
    walks: bool,
    is_placed: bool,
}

struct Survey<'a> {
    sight: Sight<'a>,
    seen: SeenFrom,
    kinds: BTreeSet<&'a str>,
}

pub struct Grounds {
    drawn: Sliced,
}

const fn colour_of(by: By) -> [f32; 4] {
    match by {
        By::Walk => [0.9, 0.9, 0.9, 1.0],
        By::Door => [0.25, 0.45, 1.0, 1.0],
        By::Climb => [1.0, 0.85, 0.1, 1.0],
        By::Drop => [1.0, 0.2, 0.15, 1.0],
        By::Leap => [1.0, 0.25, 0.85, 1.0],
        By::Vault => [0.3, 0.95, 0.3, 1.0],
        By::Lift => [0.2, 0.9, 0.9, 1.0],
        By::Rope => [1.0, 0.55, 0.1, 1.0],
        By::Passage => [0.6, 0.4, 1.0, 1.0],
    }
}

fn hiding([red, green, blue]: [f32; 3], share: f32) -> [f32; 4] {
    [red * share, green * share, blue * share, share]
}

fn climbed(link: &Link, foot: DVec3, share: f64) -> DVec3 {
    let corner = foot.with_y(link.from.y.max(link.to.y));

    let first = link.from.distance(corner);
    let gone = share * (first + corner.distance(link.to));

    if gone <= first {
        link.from.move_towards(corner, gone)
    } else {
        corner.move_towards(link.to, gone - first)
    }
}

impl Survey<'_> {
    fn adds_a_face(&mut self, points: &[DVec3], colour: [f32; 4]) {
        let stood_up: Vec<DVec3> = points.iter().map(|at| self.seen.stood_up(*at)).collect();

        self.sight.adds_a_face(&stood_up, colour);
    }

    fn adds_a_line(&mut self, ends: [DVec3; 2], times_as_wide: f32, colour: [f32; 4]) {
        let stood_up = ends.map(|at| self.seen.stood_up(at));

        self.sight.adds_a_line(stood_up, times_as_wide, colour);
    }

    fn colours_of(&self, numbers: &Numbers) -> BTreeMap<Footing, [f32; 3]> {
        numbers
            .iter()
            .filter_map(|(kind, number)| {
                let place = self.kinds.iter().position(|known| known == kind)?;

                Some((*number, KINDS[place % KINDS.len()]))
            })
            .collect()
    }

    fn adds_a_mesh(&mut self, mesh: &Mesh, numbers: &Numbers, number: usize) {
        let of_none = GROUNDS[number % GROUNDS.len()];
        let of_kinds = self.colours_of(numbers);
        let raised = DVec3::Y * RAISED_OFF_THE_GROUND * (number + 1) as f64;

        for tile in mesh.tiles() {
            for (outline, footing) in tile.outlines().zip(tile.footings()) {
                let of_a_kind = of_kinds.get(&footing).copied();
                let colour = of_a_kind.unwrap_or(of_none);
                let hides = if of_a_kind.is_some() {
                    HIDES_AS_A_KIND
                } else {
                    HIDES_THE_GROUND
                };

                let thick = |corner: usize| {
                    if self.seen == SeenFrom::FromTheSide && corner >= outline.len() / 2 {
                        DVec3::Y * THICK_FROM_THE_SIDE
                    } else {
                        DVec3::ZERO
                    }
                };
                let points: Vec<DVec3> = outline
                    .iter()
                    .enumerate()
                    .map(|(corner, at)| *at + raised + thick(corner))
                    .collect();

                self.adds_a_face(&points, hiding(colour, hides));

                for (one, other) in points.iter().zip(points.iter().cycle().skip(1)) {
                    self.adds_a_line([*one, *other], 1.0, hiding(colour, HIDES_AS_AN_EDGE));
                }
            }
        }

        for link in mesh.links() {
            self.adds_a_link(link);
        }
    }

    fn adds_a_link(&mut self, link: &Link) {
        let colour = colour_of(link.by);
        let rises = match link.by {
            By::Leap | By::Vault | By::Drop => AN_ARC_RISES + link.over,
            By::Walk | By::Door | By::Climb | By::Lift | By::Rope | By::Passage => 0.0,
        };

        let raised = DVec3::Y * RAISED_OFF_THE_GROUND * 2.0;
        let lower = if link.rises() > 0.0 {
            link.from
        } else {
            link.to
        };
        let foot = link
            .hangs
            .map_or(lower, |hanging| hanging.from.with_y(lower.y));

        let on_it = |part: u32| {
            let share = f64::from(part) / f64::from(PARTS_OF_AN_ARC);
            let along = link.from.lerp(link.to, share);

            let on_it = match link.by {
                By::Climb | By::Rope => climbed(link, foot, share),
                _ => along + DVec3::Y * rises * 4.0 * share * (1.0 - share),
            };

            on_it + raised
        };

        for part in 0..PARTS_OF_AN_ARC {
            self.adds_a_line(
                [on_it(part), on_it(part + 1)],
                TIMES_AS_WIDE_AS_AN_EDGE,
                colour,
            );
        }

        let ends = on_it(PARTS_OF_AN_ARC);
        let back = (on_it(PARTS_OF_AN_ARC - 1) - ends).normalize_or(DVec3::Y) * AN_ARROW_IS_LONG;
        let aside = back.cross(DVec3::Y).normalize_or(DVec3::X) * AN_ARROW_IS_LONG / 2.0;

        for aside in [aside, -aside] {
            self.adds_a_line(
                [ends + back + aside, ends],
                TIMES_AS_WIDE_AS_AN_EDGE,
                colour,
            );
        }
    }

    fn adds_a_way(&mut self, points: &[DVec3]) {
        for pair in points.windows(2) {
            let raised = [pair[0], pair[1]].map(|at| at + DVec3::Y * A_WAY_IS_RAISED);

            self.adds_a_line(raised, TIMES_AS_WIDE_AS_AN_EDGE, OF_A_WAY);
        }
    }
}

impl AsFound {
    fn all_in(world: &mut World) -> Vec<Self> {
        world
            .query_filtered::<HeldByABody, YetToBeABody>()
            .iter(world)
            .map(|(entity, between, moves, walks, is_placed)| Self {
                entity,
                between: between.cloned(),
                moves,
                walks,
                is_placed,
            })
            .collect()
    }

    fn leaves_it_so(self, world: &mut World) {
        let mut body = world.entity_mut(self.entity);

        match self.between {
            Some(between) => {
                body.insert(between);
            }

            None => {
                body.remove::<Between>();
            }
        }

        if !self.moves {
            body.remove::<Moving>();
        }

        if !self.walks {
            body.remove::<Walking>();
        }

        if !self.is_placed {
            body.remove::<Place>();
        }
    }
}

fn placed_while(world: &mut World, looks: impl FnOnce(&mut World)) {
    let as_found = AsFound::all_in(world);
    let ran = world
        .run_system_cached(bodies_take_their_places)
        .and_then(|()| world.run_system_cached(thickets_stand));

    match ran {
        Ok(()) => {
            world.resource_mut::<Physics>().finds_what_was_placed();
            looks(world);
        }

        Err(failed) => {
            tracing::warn!(%failed, "what stands still could not be looked over");
        }
    }

    for body in as_found {
        body.leaves_it_so(world);
    }
}

pub fn what_stands_still_is_placed(world: &mut World) {
    placed_while(world, |_| ());
}

fn surveyed(world: &mut World, seen_from: DVec3) {
    placed_while(world, |world| {
        world
            .resource_mut::<Navigation>()
            .is_looked_at_from(seen_from);

        if let Err(failed) = world.run_system_cached(tiles_are_laid) {
            tracing::warn!(%failed, "what stands still could not be looked over");
        }
    });
}

pub fn a_still_world_is_surveyed(world: &mut World, seen_from: DVec3, until_it_is_whole: bool) {
    let steps = if until_it_is_whole {
        MOST_STEPS_TO_SETTLE
    } else {
        1
    };

    for _ in 0..steps {
        surveyed(world, seen_from);

        if world.resource::<Navigation>().is_whole() {
            break;
        }
    }
}

pub fn what_was_walked_on_is_laid_again(world: &mut World) {
    let mut walkers = world.query_filtered::<(), With<Navigates>>();

    if walkers.iter(world).next().is_none() {
        return;
    }

    for _ in 0..MOST_STEPS_TO_SETTLE {
        placed_while(world, |world| {
            if let Err(failed) = world.run_system_cached(tiles_are_laid) {
                tracing::warn!(%failed, "what was walked on could not be laid again");
            }
        });

        if world.resource::<Navigation>().is_whole() {
            break;
        }
    }
}

impl Grounds {
    pub fn new(gpu: &Gpu) -> Self {
        Self {
            drawn: Sliced::new(gpu),
        }
    }

    pub const fn is_shown(&self) -> bool {
        self.drawn.is_shown()
    }

    pub fn shows(&mut self, is_shown: bool) -> Result<()> {
        self.drawn.shows(is_shown)
    }

    pub fn follow(&mut self, world: &World, world_in: Area, view: &View) {
        if !self.is_shown() {
            return;
        }

        let navigation = world.resource::<Navigation>();

        let mut survey = Survey {
            sight: Sight::of(view, world_in, FARTHEST_SHOWN),
            seen: navigation.seen(),
            kinds: navigation
                .meshes_and_kinds()
                .flat_map(|(_, numbers)| numbers.keys().map(String::as_str))
                .collect(),
        };

        for (number, (mesh, numbers)) in navigation.meshes_and_kinds().enumerate() {
            survey.adds_a_mesh(mesh, numbers, number);
        }

        for points in world.resource::<Headings>().ways() {
            survey.adds_a_way(&points);
        }

        self.drawn.takes(survey.sight);
    }

    pub fn overlay(&self) -> Option<Overlay<'_>> {
        self.drawn.overlay()
    }
}
