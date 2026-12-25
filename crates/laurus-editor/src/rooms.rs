pub mod drawing;
mod settled;
pub mod stretching;
#[cfg(test)]
mod tests;

use std::collections::BTreeSet;

use glam::{DVec2, DVec3, Mat3, Vec3};
use laurus_scene::{Block, BlockSort, Id, Part, Place, Standing};

pub use self::settled::{Unmodeled, model_of_blocks};
use crate::{
    camera::Ray,
    catching::{Boxed, Corners},
    document::Document,
    glyph::Icon,
};

pub const LEAST_METRES: f64 = 0.05;
pub const MOST_METRES: f64 = 1e4;
const TENTHS_OF_A_MILLIMETRE: f64 = 1e4;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lays {
    #[default]
    Box,
    Ramp,
    Stairs,
    Doorway,
    Window,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Climbs {
    Box,
    Ramp,
    Stairs,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cuts {
    Doorway,
    Window,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Does {
    Draws(Climbs),
    Cuts(Cuts),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rooms {
    pub lays: Lays,
    pub level: Option<f64>,
    box_high: f64,
    ramp_high: f64,
    stairs_high: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Face {
    pub axis: usize,
    pub is_outward: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    Face(Face),
    Slides,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Drawn {
    pub id: Id,
    pub block: Block,
    pub place: Place,
    pub standing: Standing,
}

impl Default for Rooms {
    fn default() -> Self {
        Self {
            lays: Lays::default(),
            level: None,
            box_high: 3.0,
            ramp_high: 1.0,
            stairs_high: 3.0,
        }
    }
}

impl Rooms {
    const fn kept(&mut self, climbs: Climbs) -> &mut f64 {
        match climbs {
            Climbs::Box => &mut self.box_high,
            Climbs::Ramp => &mut self.ramp_high,
            Climbs::Stairs => &mut self.stairs_high,
        }
    }

    pub const fn high(mut self, climbs: Climbs) -> f64 {
        *self.kept(climbs)
    }

    pub const fn keeps(&mut self, climbs: Climbs, high: f64) {
        *self.kept(climbs) = high;
    }
}

impl Lays {
    pub const ALL: [Self; 5] = [
        Self::Box,
        Self::Ramp,
        Self::Stairs,
        Self::Doorway,
        Self::Window,
    ];

    pub const fn does(self) -> Does {
        match self {
            Self::Box => Does::Draws(Climbs::Box),
            Self::Ramp => Does::Draws(Climbs::Ramp),
            Self::Stairs => Does::Draws(Climbs::Stairs),
            Self::Doorway => Does::Cuts(Cuts::Doorway),
            Self::Window => Does::Cuts(Cuts::Window),
        }
    }

    pub const fn said(self) -> &'static str {
        match self {
            Self::Box => "Box",
            Self::Ramp => "Ramp",
            Self::Stairs => "Stairs",
            Self::Doorway => "Doorway",
            Self::Window => "Window",
        }
    }

    pub const fn icon(self) -> Icon {
        match self {
            Self::Box => Icon::Block,
            Self::Ramp => Icon::Ramp,
            Self::Stairs => Icon::Stairs,
            Self::Doorway => Icon::Doorway,
            Self::Window => Icon::Window,
        }
    }

    pub const fn hint(self) -> &'static str {
        match self.does() {
            Does::Draws(Climbs::Box) => {
                "Drag its footprint, let go, and click once it is as high as it is to be. A thin one is a wall"
            }

            Does::Draws(Climbs::Ramp | Climbs::Stairs) => {
                "Drag from its foot to where it ends, let go, and click once it is as high as it is to be"
            }

            Does::Cuts(_) => "Press on a wall and drag along it",
        }
    }
}

impl Climbs {
    pub const fn sort(self) -> BlockSort {
        match self {
            Self::Box => BlockSort::Box,
            Self::Ramp => BlockSort::Ramp,
            Self::Stairs => BlockSort::Stairs { steps: 1 },
        }
    }
}

impl Cuts {
    pub const fn like(self) -> &'static str {
        match self {
            Self::Doorway => "doorway",
            Self::Window => "window",
        }
    }
}

impl Face {
    pub const TOP: Self = Self {
        axis: 1,
        is_outward: true,
    };
    pub const FOOT: Self = Self {
        axis: 1,
        is_outward: false,
    };

    pub const fn sign(self) -> f64 {
        if self.is_outward { 1.0 } else { -1.0 }
    }

    pub fn outward(self) -> DVec3 {
        DVec3::AXES[self.axis] * self.sign()
    }
}

pub fn rounded(metres: f64, step: f64) -> f64 {
    let tidied = (metres / step).round() * step;

    (tidied * TENTHS_OF_A_MILLIMETRE).round() / TENTHS_OF_A_MILLIMETRE + 0.0
}

pub const fn step_of(snaps: bool, metres: f64) -> f64 {
    if snaps { metres } else { LEAST_METRES }
}

fn tidied(at: DVec3) -> [f64; 3] {
    at.to_array()
        .map(|side| (side * TENTHS_OF_A_MILLIMETRE).round() / TENTHS_OF_A_MILLIMETRE + 0.0)
}

impl Drawn {
    pub fn of(document: &Document, id: &Id) -> Option<Self> {
        let written = document.scene().entities.get(id)?;

        Some(Self {
            block: written.part::<Block>()?,
            place: written.part::<Place>()?,
            standing: document.standing(id),
            id: id.clone(),
        })
    }

    pub fn is_an_opening(&self) -> bool {
        self.block.sorted() == BlockSort::Doorway
    }

    pub fn is_a_wall(&self) -> bool {
        self.block.sorted() == BlockSort::Box
    }

    pub fn size(&self) -> DVec3 {
        DVec3::from(self.block.size)
    }

    pub fn scale(&self) -> f64 {
        f64::from(self.standing.scale())
    }

    pub fn reach(&self) -> [DVec3; 2] {
        let size = self.size();

        [
            DVec3::new(-size.x / 2.0, 0.0, -size.z / 2.0),
            DVec3::new(size.x / 2.0, size.y, size.z / 2.0),
        ]
    }

    pub fn point(&self, local: DVec3) -> DVec3 {
        self.standing.at + self.standing.turned.as_dmat3() * local
    }

    pub fn local(&self, point: DVec3) -> DVec3 {
        let scale = self.scale();

        self.standing.turned.as_dmat3().transpose() * (point - self.standing.at) / (scale * scale)
    }

    pub fn middle(&self) -> DVec3 {
        self.point(DVec3::Y * self.size().y / 2.0)
    }

    pub fn corners(&self) -> Corners {
        let [least, most] = self.reach();

        std::array::from_fn(|corner| {
            let side = |axis: usize| {
                if corner >> axis & 1 == 0 {
                    least[axis]
                } else {
                    most[axis]
                }
            };

            self.point(DVec3::new(side(0), side(1), side(2)))
        })
    }

    pub fn boxed(&self) -> Boxed {
        Boxed::of(self.corners())
    }

    pub fn toward(&self, face: Face) -> Vec3 {
        self.standing.toward(face.outward().as_vec3())
    }

    pub fn middle_of(&self, face: Face) -> DVec3 {
        let [least, most] = self.reach();

        let mut middle = (least + most) / 2.0;

        middle[face.axis] = if face.is_outward { most } else { least }[face.axis];
        self.point(middle)
    }

    pub fn faces(&self) -> Vec<Face> {
        let axes: &[usize] = if self.is_an_opening() {
            &[0, 1]
        } else {
            &[0, 1, 2]
        };

        axes.iter()
            .flat_map(|&axis| [true, false].map(|is_outward| Face { axis, is_outward }))
            .collect()
    }

    pub fn holds(&self) -> Vec<(Hold, DVec3)> {
        let slides = self.is_an_opening().then(|| (Hold::Slides, self.middle()));

        self.faces()
            .into_iter()
            .map(|face| (Hold::Face(face), self.middle_of(face)))
            .chain(slides)
            .collect()
    }

    pub fn nearest_face(&self, wanted: Vec3) -> Option<Face> {
        self.faces()
            .into_iter()
            .map(|face| (face, self.toward(face).dot(wanted)))
            .max_by(|(_, one), (_, other)| one.total_cmp(other))
            .map(|(face, _)| face)
    }
}

pub fn drawn_in(document: &Document) -> impl Iterator<Item = Drawn> + '_ {
    document
        .scene()
        .entities
        .iter()
        .filter(|(_, written)| written.parts.contains_key(Block::NAME))
        .filter_map(|(id, _)| Drawn::of(document, id))
}

pub fn wall_of(document: &Document, id: &Id) -> Option<Drawn> {
    let drawn = Drawn::of(document, id)?;

    if drawn.is_an_opening() {
        Drawn::of(document, document.parent(id)?).filter(Drawn::is_a_wall)
    } else {
        Some(drawn).filter(Drawn::is_a_wall)
    }
}

pub fn boxes_beside(document: &Document, itself: &BTreeSet<Id>) -> Vec<Boxed> {
    drawn_in(document)
        .filter(|drawn| !drawn.is_an_opening() && !itself.contains(&drawn.id))
        .map(|drawn| drawn.boxed())
        .collect()
}

pub fn highest_under(document: &Document, point: DVec3, below: f64) -> Option<f64> {
    drawn_in(document)
        .filter(|drawn| !drawn.is_an_opening())
        .filter_map(|drawn| {
            let top = drawn.middle_of(Face::TOP).y;
            let local = drawn.local(DVec3::new(point.x, top, point.z));
            let [least, most] = drawn.reach();

            let is_over_it = (least.x..=most.x).contains(&local.x)
                && (least.z..=most.z).contains(&local.z)
                && drawn.toward(Face::TOP).y > 0.99
                && drawn.is_a_wall();

            (is_over_it && top < below).then_some(top)
        })
        .max_by(f64::total_cmp)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ground {
    pub from: DVec3,
    pub bearing: f32,
}

impl Ground {
    pub const fn level(high: f64) -> Self {
        Self {
            from: DVec3::new(0.0, high, 0.0),
            bearing: 0.0,
        }
    }

    pub fn upon(drawn: &Drawn, point: DVec3, facing: Vec3) -> Self {
        const LEVEL_ENOUGH: f32 = 0.7;

        let ahead = drawn.toward(Face {
            axis: 2,
            is_outward: false,
        });
        let corner = drawn.point(drawn.reach()[0]);
        let high = if facing.y > LEVEL_ENOUGH {
            point.y
        } else {
            corner.y
        };

        Self {
            from: corner.with_y(high),
            bearing: ahead.x.atan2(-ahead.z).to_degrees(),
        }
    }

    fn turned(&self) -> Mat3 {
        Mat3::from_rotation_y(-self.bearing.to_radians())
    }

    pub fn point(&self, plan: DVec2) -> DVec3 {
        self.from + self.turned().as_dmat3() * DVec3::new(plan.x, 0.0, plan.y)
    }

    pub fn plan(&self, point: DVec3) -> DVec2 {
        let local = self.turned().as_dmat3().transpose() * (point - self.from);

        DVec2::new(local.x, local.z)
    }

    pub fn under(&self, ray: Ray) -> Option<DVec3> {
        ray.meets_plane(self.from, Vec3::Y)
    }
}
