use std::sync::Arc;

use glam::{DVec3, Mat3, Vec3};
use laurus_vk::Shared;

use crate::{eye::in_columns, ground::Look, shaders};

pub const MOST_DECALS: usize = 1024;
const FARTHEST_FROM_WHERE_THEY_ARE_SAID_FROM: f64 = 32.0;
const NO_THING: u32 = u32::MAX;
const LEAST_HALF: f32 = 1e-5;
const LEAST_FADED_OVER: f32 = 1e-5;
const LEAST_BETWEEN_COSINES: f32 = 1e-4;
const PIXELS_OF_THE_LEAST_SHOWN: f32 = 1.0;
const BITS_OF_A_LAYER: u32 = 16;
const SPARE_ABOUT_A_BOX: f32 = 1e-3;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FallsOn {
    #[default]
    Everything,
    Scenery {
        and: Option<u32>,
    },
    OneThing(u32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strengths {
    pub colour: f32,
    pub relief: f32,
    pub roughness: f32,
    pub metalness: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leaning {
    pub whole_to: f32,
    pub gone_at: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Decal {
    pub at: DVec3,
    pub turned: Mat3,
    pub half: Vec3,
    pub look: Look,
    pub colour: [f32; 4],
    pub strengths: Strengths,
    pub roughness: f32,
    pub metalness: f32,
    pub leaning: Leaning,
    pub fades_over: f32,
    pub falls_on: FallsOn,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DecalsDrawn {
    pub drawn: u32,
    pub left_out: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct SeenFrom {
    pub eye: DVec3,
    pub radians_of_a_pixel: f32,
}

#[derive(Clone, Debug)]
pub struct Said {
    pub shown: Arc<[Decal]>,
    pub from: DVec3,
    pub twigs: u32,
    pub table: Shared,
    pub tree: Shared,
}

#[derive(Default)]
pub struct Decals {
    said: Option<Said>,
    leaves_some_out: bool,
}

#[derive(Clone, Copy)]
struct Boxed {
    layer: u32,
    least: Vec3,
    most: Vec3,
}

impl Strengths {
    pub const WHOLE: Self = Self {
        colour: 1.0,
        relief: 1.0,
        roughness: 1.0,
        metalness: 1.0,
    };
}

impl Decal {
    fn is_there(&self) -> bool {
        self.at.is_finite()
            && self.turned.is_finite()
            && self.half.is_finite()
            && self.half.min_element() > 0.0
            && self.colour[3] > 0.0
    }

    fn radians_across(&self, eye: DVec3) -> f32 {
        let away = (self.at - eye).length() as f32 - self.half.length();

        2.0 * self.half.truncate().max_element() / away.max(f32::MIN_POSITIVE)
    }

    fn boxed(&self, layer: usize, from: DVec3) -> Boxed {
        let middle = (self.at - from).as_vec3();
        let reach = Vec3::from([0, 1, 2].map(|row| self.turned.row(row).abs().dot(self.half)))
            + Vec3::splat(SPARE_ABOUT_A_BOX);

        Boxed {
            layer: layer as u32,
            least: middle - reach,
            most: middle + reach,
        }
    }

    fn written(&self, from: DVec3) -> shaders::Decal {
        let half = self.half.max(Vec3::splat(LEAST_HALF));
        let within = Mat3::from_diagonal(half.recip()) * self.turned.transpose();
        let at = within * (from - self.at).as_vec3();

        let rows = [0, 1, 2].map(|row| within.row(row).extend(at[row]).to_array());
        let gone = self.leaning.gone_at.cos().max(0.0);

        let (falls_on, thing) = match self.falls_on {
            FallsOn::Everything => (0, NO_THING),
            FallsOn::Scenery { and } => (1, and.unwrap_or(NO_THING)),
            FallsOn::OneThing(thing) => (2, thing),
        };

        shaders::Decal {
            within_from_world: in_columns(&rows),
            colour: self.colour,
            strengths: [
                self.strengths.colour,
                self.strengths.relief,
                self.strengths.roughness,
                self.strengths.metalness,
            ],
            roughness: self.roughness,
            metalness: self.metalness,
            cosine_it_is_whole_at: self
                .leaning
                .whole_to
                .cos()
                .max(gone + LEAST_BETWEEN_COSINES),
            cosine_it_is_gone_at: gone,
            fades_over: self.fades_over.max(LEAST_FADED_OVER),
            material: self.look.0,
            falls_on,
            thing,
        }
    }
}

fn those_shown(decals: &[Decal], seen: &SeenFrom) -> (Vec<Decal>, DecalsDrawn) {
    let least = seen.radians_of_a_pixel * PIXELS_OF_THE_LEAST_SHOWN;
    let mut wide: Vec<(usize, f32)> = decals
        .iter()
        .enumerate()
        .filter(|(_, decal)| decal.is_there())
        .map(|(number, decal)| (number, decal.radians_across(seen.eye)))
        .filter(|(_, radians)| *radians >= least)
        .collect();

    let left_out = wide.len().saturating_sub(MOST_DECALS);

    if left_out > 0 {
        wide.sort_by(|one, other| other.1.total_cmp(&one.1).then(one.0.cmp(&other.0)));
        wide.truncate(MOST_DECALS);
        wide.sort_unstable_by_key(|(number, _)| *number);
    }

    let shown: Vec<Decal> = wide.iter().map(|(number, _)| decals[*number]).collect();
    let told = DecalsDrawn {
        drawn: shown.len() as u32,
        left_out: left_out as u32,
    };

    (shown, told)
}

fn grown(boxes: &mut [Boxed], tree: &mut Vec<shaders::Twig>) {
    let Some(first) = boxes.first().copied() else {
        return;
    };

    let (least, most) = boxes
        .iter()
        .fold((first.least, first.most), |(least, most), one| {
            (least.min(one.least), most.max(one.most))
        });
    let (lowest, uppermost) = boxes
        .iter()
        .fold((u32::MAX, 0), |(lowest, uppermost), one| {
            (lowest.min(one.layer), uppermost.max(one.layer))
        });
    let at = tree.len();

    tree.push(shaders::Twig {
        least: least.to_array(),
        after: 0,
        most: most.to_array(),
        layers: lowest | uppermost << BITS_OF_A_LAYER,
    });

    if boxes.len() > 1 {
        let axis = (most - least).max_position();
        let halves = boxes.len() / 2;

        boxes.select_nth_unstable_by(halves, |one, other| {
            (one.least[axis] + one.most[axis])
                .total_cmp(&(other.least[axis] + other.most[axis]))
                .then(one.layer.cmp(&other.layer))
        });

        let (one, other) = boxes.split_at_mut(halves);

        grown(one, tree);
        grown(other, tree);
    }

    tree[at].after = tree.len() as u32;
}

impl Said {
    fn from(shown: Vec<Decal>, from: DVec3) -> Self {
        let mut boxes: Vec<Boxed> = shown
            .iter()
            .enumerate()
            .map(|(layer, decal)| decal.boxed(layer, from))
            .collect();

        let mut tree = Vec::with_capacity(boxes.len() * 2);

        grown(&mut boxes, &mut tree);

        let mut table: Vec<u8> = shown
            .iter()
            .flat_map(|decal| decal.written(from).bytes())
            .collect();
        let mut twigs: Vec<u8> = tree.iter().flat_map(shaders::Twig::bytes).collect();

        if shown.is_empty() {
            table.extend(shaders::Decal::ZEROED.bytes());
            twigs.extend(shaders::Twig::ZEROED.bytes());
        }

        Self {
            shown: shown.into(),
            from,
            twigs: tree.len() as u32,
            table: Shared::of(&table),
            tree: Shared::of(&twigs),
        }
    }

    fn is_still_so(&self, shown: &[Decal], eye: DVec3) -> bool {
        *self.shown == *shown
            && (shown.is_empty()
                || (self.from - eye).length() < FARTHEST_FROM_WHERE_THEY_ARE_SAID_FROM)
    }
}

impl Decals {
    pub fn said(&mut self, decals: &[Decal], seen: &SeenFrom) -> (Said, DecalsDrawn) {
        let (shown, told) = those_shown(decals, seen);
        let said = match self.said.take() {
            Some(said) if said.is_still_so(&shown, seen.eye) => said,
            _ => Said::from(shown, seen.eye),
        };

        (self.said.insert(said).clone(), told)
    }

    pub fn saw(&mut self, told: DecalsDrawn) {
        let leaves_some_out = told.left_out > 0;

        if leaves_some_out && !self.leaves_some_out {
            tracing::warn!(
                drawn = told.drawn,
                left_out = told.left_out,
                "more decals are about than are drawn in a frame, and those that look smallest are left out"
            );
        }

        self.leaves_some_out = leaves_some_out;
    }
}

#[cfg(test)]
mod tests;
