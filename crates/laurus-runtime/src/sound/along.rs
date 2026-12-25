use bevy_ecs::{
    entity::{Entity, EntityHashMap},
    hierarchy::{ChildOf, Children},
    resource::Resource,
    world::World,
};
use glam::DVec3;
use laurus_core::Rail;
use laurus_physics::Rivers;
use laurus_scene::{Block, Point, River, Standing};

use super::Sound;
use crate::cutscenes::{closes, points_of};

const POINT: &str = "point";
const BOX: &str = "box";
const CURVE: &str = "curve";
pub const ALONGS: [&str; 3] = [POINT, BOX, CURVE];

const STRETCHES_OF_A_CHUNK: usize = 16;
const NEARLY_AS_NEAR_WITHIN_A_SHARE: f64 = 0.25;
const NEARLY_AS_NEAR_AT_LEAST: f64 = 1.0;
const NEARLY_AS_NEAR_AT_MOST: f64 = 8.0;
const TOO_NEAR_TO_HAVE_A_SIDE: f64 = 1e-6;
const MIXES_A_NUMBER_IN: u64 = 0x0100_0000_01b3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Nearest {
    pub at: DVec3,
    pub spread: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    points: Vec<DVec3>,
    bounds: Vec<[DVec3; 2]>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Boxed {
    middle: DVec3,
    axes: [DVec3; 3],
    half: DVec3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stretched {
    Box(Boxed),
    Curve(Entity),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LaidFrom {
    River(u64),
    Points(u64),
}

#[derive(Debug)]
struct Laid {
    from: LaidFrom,
    line: Option<Line>,
}

#[derive(Debug, Default, Resource)]
pub struct LaidLines {
    of: EntityHashMap<Laid>,
}

fn nearest_on([from, to]: [DVec3; 2], of: DVec3) -> DVec3 {
    let way = to - from;
    let share = (of - from).dot(way) / way.length_squared().max(f64::MIN_POSITIVE);

    from + way * share.clamp(0.0, 1.0)
}

fn away_from_the_bounds([least, most]: [DVec3; 2], of: DVec3) -> f64 {
    of.distance(of.clamp(least, most))
}

impl Line {
    pub fn through(points: impl IntoIterator<Item = DVec3>) -> Option<Self> {
        let points: Vec<DVec3> = points.into_iter().filter(|at| at.is_finite()).collect();
        let first = *points.first()?;

        let stretches = points.len().saturating_sub(1).max(1);
        let bounds = (0..stretches.div_ceil(STRETCHES_OF_A_CHUNK))
            .map(|chunk| {
                let from = chunk * STRETCHES_OF_A_CHUNK;
                let to = (from + STRETCHES_OF_A_CHUNK + 1).min(points.len());

                points[from..to]
                    .iter()
                    .fold([first; 2].map(|_| points[from]), |[least, most], at| {
                        [least.min(*at), most.max(*at)]
                    })
            })
            .collect();

        Some(Self { points, bounds })
    }

    fn stretches_within(&self, chunk: usize) -> impl Iterator<Item = [DVec3; 2]> {
        let from = chunk * STRETCHES_OF_A_CHUNK;
        let to = (from + STRETCHES_OF_A_CHUNK + 1).min(self.points.len());

        let alone = (self.points.len() == 1).then(|| [self.points[0]; 2]);

        self.points[from..to]
            .windows(2)
            .map(|pair| [pair[0], pair[1]])
            .chain(alone)
    }

    fn nearest_of_a_chunk(&self, chunk: usize, of: DVec3, best: &mut (DVec3, f64)) {
        for stretch in self.stretches_within(chunk) {
            let place = nearest_on(stretch, of);
            let away = of.distance(place);

            if away < best.1 {
                *best = (place, away);
            }
        }
    }

    fn nearest_place(&self, of: DVec3) -> (DVec3, f64) {
        let away_from = |chunk: usize| away_from_the_bounds(self.bounds[chunk], of);
        let likeliest = (0..self.bounds.len())
            .min_by(|one, other| away_from(*one).total_cmp(&away_from(*other)))
            .unwrap_or_default();

        let mut best = (self.points[0], of.distance(self.points[0]));

        self.nearest_of_a_chunk(likeliest, of, &mut best);

        for chunk in 0..self.bounds.len() {
            if away_from(chunk) < best.1 {
                self.nearest_of_a_chunk(chunk, of, &mut best);
            }
        }

        best
    }

    pub fn heard_by(&self, ears: DVec3) -> Nearest {
        let (nearest, least) = self.nearest_place(ears);
        let band = (least * NEARLY_AS_NEAR_WITHIN_A_SHARE)
            .clamp(NEARLY_AS_NEAR_AT_LEAST, NEARLY_AS_NEAR_AT_MOST);

        let mut summed = DVec3::ZERO;
        let mut weighed = 0.0;

        for (chunk, bounds) in self.bounds.iter().enumerate() {
            if away_from_the_bounds(*bounds, ears) >= least + band {
                continue;
            }

            for stretch in self.stretches_within(chunk) {
                let apart = nearest_on(stretch, ears) - ears;
                let away = apart.length();

                let within = (1.0 - (away - least) / band).max(0.0);
                let weighs = stretch[0].distance(stretch[1]) * within * within;

                if away > TOO_NEAR_TO_HAVE_A_SIDE {
                    summed += apart / away * weighs;
                }

                weighed += weighs;
            }
        }

        if weighed <= 0.0 {
            return Nearest {
                at: nearest,
                spread: 0.0,
            };
        }

        let mean = summed / weighed;
        let toward = mean
            .try_normalize()
            .unwrap_or_else(|| (nearest - ears).normalize_or_zero());

        Nearest {
            at: ears + toward * least,
            spread: (1.0 - mean.length()).clamp(0.0, 1.0) as f32,
        }
    }
}

impl Boxed {
    fn about(standing: &Standing, size: [f64; 3], stands_on_its_place: bool) -> Option<Self> {
        let columns = [
            standing.turned.x_axis,
            standing.turned.y_axis,
            standing.turned.z_axis,
        ]
        .map(|column| column.as_dvec3());
        let axes = columns.map(DVec3::normalize_or_zero);

        let half = DVec3::from(size).abs() * 0.5 * DVec3::from(columns.map(DVec3::length));
        let lifted = if stands_on_its_place {
            axes[1] * half.y
        } else {
            DVec3::ZERO
        };

        (half.is_finite() && standing.at.is_finite()).then(|| Self {
            middle: standing.at + lifted,
            axes,
            half,
        })
    }

    pub fn heard_by(&self, ears: DVec3) -> Nearest {
        let apart = ears - self.middle;
        let within = DVec3::from(self.axes.map(|axis| apart.dot(axis)));
        let kept = within.clamp(-self.half, self.half);

        let at = if kept == within {
            ears
        } else {
            let [x, y, z] = self.axes;

            self.middle + x * kept.x + y * kept.y + z * kept.z
        };

        Nearest { at, spread: 0.0 }
    }
}

fn lays_a_line(world: &World, of: Entity) -> bool {
    let has_points = || {
        world.get::<Children>(of).is_some_and(|children| {
            children
                .iter()
                .any(|child| world.get::<Point>(*child).is_some())
        })
    };

    closes(world, of).is_some() || has_points()
}

fn whose_line(world: &World, of: Entity) -> Option<Entity> {
    let above = || world.get::<ChildOf>(of).map(ChildOf::parent);

    lays_a_line(world, of)
        .then_some(of)
        .or_else(|| above().filter(|parent| lays_a_line(world, *parent)))
}

fn signed(world: &World, of: Entity) -> u64 {
    let mix = |mixed: u64, number: u64| (mixed ^ number).wrapping_mul(MIXES_A_NUMBER_IN);
    let points = world
        .get::<Children>(of)
        .into_iter()
        .flat_map(|children| children.iter())
        .filter_map(|child| {
            let point = world.get::<Point>(*child)?;
            let at = world.get::<Standing>(*child)?.at;

            Some((point.rank, child.to_bits(), at))
        });
    let closes = u64::from(closes(world, of).unwrap_or(false));

    points.fold(closes, |mixed, (rank, child, at)| {
        let ranked = mix(mix(mixed, u64::from(rank.cast_unsigned())), child);

        at.to_array()
            .into_iter()
            .fold(ranked, |mixed, part| mix(mixed, part.to_bits()))
    })
}

fn laid_from(world: &World, of: Entity) -> LaidFrom {
    let river = world
        .get::<River>(of)
        .and_then(|_| world.get_resource::<Rivers>()?.laid(of));

    river.map_or_else(
        || LaidFrom::Points(signed(world, of)),
        |(_, when)| LaidFrom::River(when),
    )
}

fn line_of(world: &World, of: Entity) -> Option<Line> {
    let river = world
        .get::<River>(of)
        .and_then(|_| world.get_resource::<Rivers>()?.laid(of));

    if let Some((course, _)) = river {
        return Line::through(course.stations.iter().map(|station| station.at));
    }

    let points: Vec<DVec3> = points_of(world, of)
        .into_iter()
        .map(|(_, at)| at)
        .filter(|at| at.is_finite())
        .collect();
    let closes = closes(world, of).unwrap_or(false);

    match points[..] {
        [alone] => Line::through([alone]),
        _ => Line::through(Rail::through(&points, closes).drawn()),
    }
}

pub fn lines_are_laid<'a>(world: &mut World, sounds: impl Iterator<Item = (Entity, &'a Sound)>) {
    let mut sounds = sounds
        .filter(|(_, sound)| !sound.everywhere && sound.along == CURVE)
        .peekable();

    if sounds.peek().is_none() {
        return;
    }

    let mut lines = world.remove_resource::<LaidLines>().unwrap_or_default();

    lines.of.retain(|of, _| world.entities().contains(*of));

    for (of, _) in sounds {
        let Some(whose) = whose_line(world, of) else {
            continue;
        };
        let from = laid_from(world, whose);

        if lines.of.get(&whose).is_none_or(|laid| laid.from != from) {
            let line = line_of(world, whose);

            lines.of.insert(whose, Laid { from, line });
        }
    }

    world.insert_resource(lines);
}

impl Stretched {
    pub fn of(world: &World, of: Entity, sound: &Sound) -> Option<Self> {
        if sound.everywhere {
            return None;
        }

        match sound.along.as_str() {
            CURVE => whose_line(world, of).map(Self::Curve),

            BOX => {
                let standing = world.get::<Standing>(of)?;
                let block = world.get::<Block>(of);
                let size = sound.size.or_else(|| block.map(|block| block.size))?;
                let stands_on_its_place = sound.size.is_none();

                Boxed::about(standing, size, stands_on_its_place).map(Self::Box)
            }

            _ => None,
        }
    }

    pub fn heard_by(&self, world: &World, ears: DVec3) -> Option<Nearest> {
        match self {
            Self::Box(boxed) => Some(boxed.heard_by(ears)),

            Self::Curve(whose) => {
                let laid = world.get_resource::<LaidLines>()?.of.get(whose)?;

                Some(laid.line.as_ref()?.heard_by(ears))
            }
        }
    }
}

#[cfg(test)]
mod tests;
