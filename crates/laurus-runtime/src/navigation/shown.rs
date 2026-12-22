use std::collections::BTreeMap;

use bevy_ecs::{
    entity::Entity,
    query::{Has, Or, With, Without},
    world::World,
};
use glam::{DVec3, Vec2};
use laurus_navigation::{By, Link, Mesh, Seen as SeenFrom};
use laurus_physics::{
    Body, Embodied, Moving, Physics, Walker, Walking, bodies_take_their_places, thickets_stand,
};
use laurus_platform::Size;
use laurus_render::{
    Area, Corner, Gpu, METRES_A_FLAT_EYE_STANDS_BACK, Overlay, Piece, SheetId, Sheets, Shows,
    Standing, View,
};
use laurus_scene::{Between, Place};

use super::{
    agents::Headings,
    tiles::{Navigation, tiles_are_laid},
};
use crate::error::{Error, Result};

const WHITE: SheetId = SheetId(0);
const TO_THE_NEXT_SLICE: f32 = 1.05;
const NEAREST_SHOWN: f32 = 0.1;
const FARTHEST_SHOWN: f32 = 90.0;
const SEEN_THROUGH_WHAT_HIDES_IT: f32 = 0.12;
const RAISED_OFF_THE_GROUND: f64 = 0.03;
const A_WAY_IS_RAISED: f64 = 0.12;
const PIXELS_HIGH_FOR_A_PIXEL_OF_A_LINE: f32 = 900.0;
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
const HIDES_THE_GROUND: f32 = 0.28;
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

#[derive(Clone, Copy)]
struct Seen {
    at: [f32; 2],
    ahead: f32,
}

#[derive(Default)]
struct Slice {
    corners: Vec<([f32; 2], [f32; 4])>,
    indices: Vec<u32>,
}

struct Sight<'a> {
    view: &'a View,
    seen: SeenFrom,
    area: Area,
    pixels_wide: f32,
    slices: BTreeMap<i32, Slice>,
}

pub struct Grounds {
    sheets: Sheets,
    corners: Vec<Corner>,
    indices: Vec<u32>,
    pieces: Vec<Piece>,
    is_shown: bool,
}

const fn colour_of(by: By) -> [f32; 4] {
    match by {
        By::Walk => [0.9, 0.9, 0.9, 1.0],
        By::Door => [0.25, 0.45, 1.0, 1.0],
        By::Climb => [1.0, 0.85, 0.1, 1.0],
        By::Drop => [1.0, 0.2, 0.15, 1.0],
        By::Leap => [1.0, 0.25, 0.85, 1.0],
        By::Vault => [0.3, 0.95, 0.3, 1.0],
    }
}

fn hiding([red, green, blue]: [f32; 3], share: f32) -> [f32; 4] {
    [red * share, green * share, blue * share, share]
}

fn slice_of(ahead: f32) -> i32 {
    (ahead.ln() / TO_THE_NEXT_SLICE.ln()).floor() as i32
}

fn cut(points: &[(DVec3, f32)], at: f32, keeps_beyond: bool) -> Vec<(DVec3, f32)> {
    let is_kept = |ahead: f32| (ahead >= at) == keeps_beyond;

    points
        .iter()
        .zip(points.iter().cycle().skip(1))
        .flat_map(|((one, one_ahead), (other, other_ahead))| {
            let crosses = is_kept(*one_ahead) != is_kept(*other_ahead);
            let share = (at - one_ahead) / (other_ahead - one_ahead);

            [
                is_kept(*one_ahead).then_some((*one, *one_ahead)),
                crosses.then(|| (one.lerp(*other, f64::from(share)), at)),
            ]
        })
        .flatten()
        .collect()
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

impl Sight<'_> {
    fn ahead(&self, at: DVec3) -> f32 {
        self.view.aside(at).metres_ahead
    }

    fn sees(&self, at: DVec3) -> Option<Seen> {
        let seen = self.view.on_screen(at, self.area.size)?;
        let [left, top] = self.area.at.map(|side| side as f32);

        Some(Seen {
            at: [seen.at[0] + left, seen.at[1] + top],
            ahead: seen.metres_ahead,
        })
    }

    fn is_off_the_picture(&self, seen: &[Seen]) -> bool {
        let Size { width, height } = self.area.size;
        let least = self.area.at.map(|side| side as f32);

        let most = [least[0] + width as f32, least[1] + height as f32];

        [0, 1].into_iter().any(|axis| {
            seen.iter().all(|seen| seen.at[axis] < least[axis])
                || seen.iter().all(|seen| seen.at[axis] > most[axis])
        })
    }

    fn slices_of(&self, points: &[DVec3]) -> Vec<(i32, Vec<Seen>)> {
        let stands_back = self
            .view
            .flat
            .map_or(0.0, |_| METRES_A_FLAT_EYE_STANDS_BACK as f32);

        let ahead: Vec<(DVec3, f32)> = points
            .iter()
            .map(|at| self.seen.stood_up(*at))
            .map(|at| (at, self.ahead(at)))
            .collect();
        let before = cut(&ahead, NEAREST_SHOWN, true);
        let near = cut(&before, FARTHEST_SHOWN + stands_back, false);

        let [least, most] = [
            near.iter()
                .map(|(_, ahead)| *ahead)
                .fold(f32::INFINITY, f32::min),
            near.iter().map(|(_, ahead)| *ahead).fold(0.0, f32::max),
        ];

        if near.is_empty() || !least.is_finite() {
            return Vec::new();
        }

        (slice_of(least)..=slice_of(most))
            .filter_map(|slice| {
                let [from, to] = [slice, slice + 1].map(|slice| TO_THE_NEXT_SLICE.powi(slice));

                let part = cut(&cut(&near, from, true), to, false);
                let seen: Vec<Seen> = part.iter().filter_map(|(at, _)| self.sees(*at)).collect();

                (!seen.is_empty() && !self.is_off_the_picture(&seen)).then_some((slice, seen))
            })
            .collect()
    }

    fn adds_a_face(&mut self, points: &[DVec3], colour: [f32; 4]) {
        for (slice, seen) in self.slices_of(points) {
            self.fills(
                slice,
                &seen.iter().map(|seen| seen.at).collect::<Vec<_>>(),
                colour,
            );
        }
    }

    fn fills(&mut self, slice: i32, points: &[[f32; 2]], colour: [f32; 4]) {
        let slice = self.slices.entry(slice).or_default();
        let first = slice.corners.len() as u32;

        slice.corners.extend(points.iter().map(|at| (*at, colour)));
        slice.indices.extend(
            (2..points.len() as u32).flat_map(|corner| [first, first + corner - 1, first + corner]),
        );
    }

    fn adds_a_line(&mut self, [from, to]: [DVec3; 2], times_as_wide: f32, colour: [f32; 4]) {
        let half = self.pixels_wide * times_as_wide / 2.0;

        for (slice, seen) in self.slices_of(&[from, to]) {
            let farthest = seen
                .iter()
                .max_by(|one, other| one.ahead.total_cmp(&other.ahead))
                .copied();
            let nearest = seen
                .iter()
                .min_by(|one, other| one.ahead.total_cmp(&other.ahead))
                .copied();

            let ends = match (nearest, farthest) {
                (Some(near), Some(far)) if near.at != far.at => [near.at, far.at],
                _ => [seen[0].at, seen[seen.len() - 1].at],
            };

            let [one, other] = ends.map(Vec2::from);

            let along = (other - one).normalize_or(Vec2::X) * half;
            let aside = along.perp();

            self.fills(
                slice,
                &[
                    (one - along - aside).to_array(),
                    (other + along - aside).to_array(),
                    (other + along + aside).to_array(),
                    (one - along + aside).to_array(),
                ],
                colour,
            );
        }
    }

    fn adds_a_mesh(&mut self, mesh: &Mesh, number: usize) {
        let colour = GROUNDS[number % GROUNDS.len()];
        let raised = DVec3::Y * RAISED_OFF_THE_GROUND * (number + 1) as f64;

        for tile in mesh.tiles() {
            for outline in tile.outlines() {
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

                self.adds_a_face(&points, hiding(colour, HIDES_THE_GROUND));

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
            By::Walk | By::Door | By::Climb => 0.0,
        };

        let raised = DVec3::Y * RAISED_OFF_THE_GROUND * 2.0;
        let foot = if link.rises() > 0.0 {
            link.from
        } else {
            link.to
        };

        let on_it = |part: u32| {
            let share = f64::from(part) / f64::from(PARTS_OF_AN_ARC);
            let along = link.from.lerp(link.to, share);

            let on_it = match link.by {
                By::Climb => climbed(link, foot, share),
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

impl Grounds {
    pub fn new(gpu: &Gpu) -> Self {
        Self {
            sheets: Sheets::new(gpu),
            corners: Vec::new(),
            indices: Vec::new(),
            pieces: Vec::new(),
            is_shown: false,
        }
    }

    pub const fn is_shown(&self) -> bool {
        self.is_shown
    }

    pub fn shows(&mut self, is_shown: bool) -> Result<()> {
        if is_shown && !self.is_shown {
            let one = Size {
                width: 1,
                height: 1,
            };

            self.sheets
                .put(WHITE, one, &[[u8::MAX; 4]])
                .map_err(|source| Error::Render { source })?;
        }

        self.is_shown = is_shown;

        Ok(())
    }

    pub fn follow(&mut self, world: &World, world_in: Area, view: &View) {
        self.corners.clear();
        self.indices.clear();
        self.pieces.clear();

        if !self.is_shown {
            return;
        }

        let mut sight = Sight {
            view,
            seen: world.resource::<Navigation>().seen(),
            area: world_in,
            pixels_wide: (world_in.size.height as f32 / PIXELS_HIGH_FOR_A_PIXEL_OF_A_LINE).max(1.0),
            slices: BTreeMap::new(),
        };

        for (number, mesh) in world.resource::<Navigation>().meshes().enumerate() {
            sight.adds_a_mesh(mesh, number);
        }

        for points in world.resource::<Headings>().ways() {
            sight.adds_a_way(&points);
        }

        for (slice, drawn) in sight.slices.into_iter().rev() {
            let first_corner = self.corners.len() as u32;

            self.pieces.push(Piece {
                first_index: self.indices.len() as u32,
                indices: drawn.indices.len() as u32,
                shows: Shows::Sheet(WHITE),
                within: world_in,
                stands: Some(Standing {
                    ahead: TO_THE_NEXT_SLICE.powi(slice - 1),
                    left_behind: SEEN_THROUGH_WHAT_HIDES_IT,
                }),
            });
            self.corners
                .extend(drawn.corners.into_iter().map(|(at, colour)| Corner {
                    at,
                    within: [0.5; 2],
                    colour,
                }));
            self.indices
                .extend(drawn.indices.into_iter().map(|index| first_corner + index));
        }
    }

    pub fn overlay(&self) -> Option<Overlay<'_>> {
        self.is_shown.then_some(Overlay {
            corners: &self.corners,
            indices: &self.indices,
            pieces: &self.pieces,
            sheets: &self.sheets,
        })
    }
}
