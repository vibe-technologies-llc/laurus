use std::collections::BTreeMap;

use egui::Pos2;
use glam::{DVec3, Vec3};
use laurus_scene::{Block, Id, Part, Place, Written};

use super::{
    Cuts, Drawn, Face, Hold, LEAST_METRES, MOST_METRES, TENTHS_OF_A_MILLIMETRE, rounded, step_of,
    tidied,
};
use crate::{
    camera::{Camera, Ray},
    catching::{Boxed, Caught, caught_along},
    document::{Document, Hand},
    graphing::hung_from,
};

pub const STRETCHES: &str = "stretch a block";
pub const CUTS: &str = "cut an opening";
pub const SLIDES: &str = "slide an opening";
const SHARE_THE_MIDDLE_GOES: f64 = 0.5;
const FARTHEST_FROM_THE_EDGE: f64 = 0.8;

#[derive(Clone, Debug)]
pub struct Stretching {
    before: Drawn,
    wall: Option<Drawn>,
    hand: Hand,
    metres: f64,
    deed: &'static str,
    hold: Hold,
    below: BTreeMap<Id, Place>,
    others: Vec<Boxed>,
    pressed: Option<DVec3>,
    written: (Place, Block),
    is_new: bool,
}

fn along_the_wall(place: &Place, axis: usize) -> (usize, f64) {
    let toward = place.turned().as_dmat3() * DVec3::AXES[axis];
    let runs = if toward.x.abs() >= toward.z.abs() {
        0
    } else {
        2
    };

    (runs, toward[runs].signum())
}

fn kept_within(place: &mut Place, block: &Block, wall: &Block) {
    let (runs, _) = along_the_wall(place, 0);
    let scale = f64::from(place.scale);

    let half = (wall.size[runs] - block.size[0] * scale).max(0.0) / 2.0;

    place.at[runs] = place.at[runs].clamp(-half, half);
    place.at[1] = place.at[1].clamp(0.0, (wall.size[1] - block.size[1] * scale).max(0.0));
}

fn room_for(face: Face, before: &Drawn, wall: &Block) -> f64 {
    let place = &before.place;
    let scale = f64::from(place.scale);
    let [wide, high] = [before.block.size[0], before.block.size[1]];

    let room = match (face.axis, face.is_outward) {
        (1, true) => wall.size[1] - place.at[1] - high * scale,
        (1, false) => place.at[1],

        _ => {
            let (runs, sign) = along_the_wall(place, 0);

            wall.size[runs] / 2.0 - place.at[runs] * sign * face.sign() - wide * scale / 2.0
        }
    };

    (room / scale).max(0.0)
}

impl Stretching {
    pub fn begun(
        document: &Document,
        (hand, metres): (Hand, f64),
        before: Drawn,
        hold: Hold,
    ) -> Option<Self> {
        let wall = if before.is_an_opening() {
            Some(super::wall_of(document, &before.id)?)
        } else {
            None
        };
        let entities = &document.scene().entities;
        let below = entities
            .iter()
            .filter(|(_, written)| written.parent.as_ref() == Some(&before.id))
            .filter_map(|(id, written)| Some((id.clone(), written.part::<Place>()?)))
            .collect();

        Some(Self {
            wall,
            hand,
            metres,
            deed: match hold {
                Hold::Face(_) => STRETCHES,
                Hold::Slides => SLIDES,
            },
            hold,
            below,
            others: Vec::new(),
            pressed: None,
            written: (before.place.clone(), before.block.clone()),
            before,
            is_new: false,
        })
    }

    pub fn beside(self, others: Vec<Boxed>) -> Self {
        Self { others, ..self }
    }

    pub fn pressed_at(self, camera: &Camera, at: Pos2) -> Self {
        Self {
            pressed: self.pointed_at(camera.ray(at)),
            ..self
        }
    }

    pub fn cut(
        document: &mut Document,
        (hand, metres): (Hand, f64),
        (cuts, wall): (Cuts, &Drawn),
        (at, facing): (DVec3, Option<Vec3>),
    ) -> Option<Self> {
        let id = document.unused(cuts.like())?;
        let (place, block) = opening_in(
            cuts,
            &wall.block,
            wall.local(at),
            facing.map(|facing| wall.standing.turned.transpose() * facing),
        );

        document.edit(CUTS, Some(hand), |editing| {
            editing.put(&id, hung_from(&wall.id, Block::NAME, &block).with(&place));
        });

        let before = Drawn::of(document, &id)?;

        Some(Self {
            deed: CUTS,
            is_new: true,
            ..Self::begun(document, (hand, metres), before, Hold::Slides)?
        })
    }

    pub const fn id(&self) -> &Id {
        &self.before.id
    }

    pub const fn hold(&self) -> Hold {
        self.hold
    }

    fn pointed_at(&self, ray: Ray) -> Option<DVec3> {
        match self.hold {
            Hold::Face(face) => {
                let (at, toward) = (self.before.middle_of(face), self.before.toward(face));

                Some(at + toward.as_dvec3() * ray.nearest_along(at, toward)?)
            }

            Hold::Slides => {
                let through = self.before.toward(Face {
                    axis: 2,
                    is_outward: true,
                });

                ray.meets_plane(self.before.middle(), through)
            }
        }
    }

    pub fn goes(
        &mut self,
        document: &mut Document,
        (camera, to): (&Camera, Pos2),
        snaps: bool,
        within_points: f32,
    ) -> Option<DVec3> {
        let to = self.pointed_at(camera.ray(to))?;
        let from = *self.pressed.get_or_insert(to);

        if from == to {
            return None;
        }

        let by = to - from;
        let reach = f64::from(camera.metres_a_point_at(to) * within_points);

        let caught = self.goes_by(by, snaps, reach);

        self.writes(document);

        caught
    }

    pub fn goes_by_steps(&mut self, document: &mut Document, by: DVec3) {
        self.goes_by(by, true, 0.0);
        self.writes(document);
    }

    fn goes_by(&mut self, by: DVec3, snaps: bool, reach: f64) -> Option<DVec3> {
        match self.hold {
            Hold::Face(face) => {
                let toward = self.before.toward(face);
                let metres = by.dot(toward.as_dvec3());
                let caught = (!snaps)
                    .then(|| self.catches(face, metres, reach))
                    .flatten();
                let metres = caught.map_or(metres, |(_, metres)| metres);

                self.written = self.stretched(face, metres / self.before.scale(), {
                    if caught.is_some() {
                        None
                    } else {
                        Some(step_of(snaps, self.metres))
                    }
                });

                caught.map(|(caught, _)| caught.at)
            }

            Hold::Slides => {
                self.written = self.slid(by, step_of(snaps, self.metres));

                None
            }
        }
    }

    fn catches(&self, face: Face, metres: f64, reach: f64) -> Option<(Caught, f64)> {
        let toward = self.before.toward(face);
        let by = toward.as_dvec3() * metres;
        let at = self.before.middle_of(face) + by;
        let mut corners = self.before.corners();

        for (corner, stood) in corners.iter_mut().enumerate() {
            if (corner >> face.axis & 1 == 1) == face.is_outward {
                *stood += by;
            }
        }

        let caught = caught_along((at, toward), &Boxed::of(corners), &self.others, reach)?;

        Some((caught, metres + caught.by.dot(toward.as_dvec3())))
    }

    fn stretched(&self, face: Face, by: f64, step: Option<f64>) -> (Place, Block) {
        let room = self.wall.as_ref().map_or(MOST_METRES, |wall| {
            room_for(face, &self.before, &wall.block)
        });
        let was = self.before.block.size[face.axis];
        let wanted = was + by;

        let becomes = step
            .map_or(wanted, |step| rounded(wanted, step))
            .clamp(LEAST_METRES, (was + room).clamp(LEAST_METRES, MOST_METRES));

        let mut block = self.before.block.clone();
        let mut place = self.before.place.clone();

        block.size[face.axis] = becomes;
        block.size = tidied(DVec3::from(block.size));

        let grown = block.size[face.axis] - was;
        let gone = match (face.axis, face.is_outward) {
            (1, true) => 0.0,
            (1, false) => 1.0,
            _ => SHARE_THE_MIDDLE_GOES,
        };

        let shift = face.outward() * grown * gone * f64::from(place.scale);

        place.at = tidied(DVec3::from(place.at) + place.turned().as_dmat3() * shift);

        (place, block)
    }

    fn slid(&self, by: DVec3, step: f64) -> (Place, Block) {
        let mut place = self.before.place.clone();
        let block = self.before.block.clone();

        let Some(wall) = &self.wall else {
            return (place, block);
        };
        let (runs, _) = along_the_wall(&place, 0);
        let scale = wall.scale();

        let by = wall.standing.turned.as_dmat3().transpose() * by / (scale * scale);
        let half = wall.block.size[runs] / 2.0;
        let is_a_window = place.at[1] > 0.0;

        place.at[runs] = rounded(place.at[runs] + by[runs] + half, step) - half;

        if is_a_window {
            place.at[1] = rounded(place.at[1] + by.y, step).max(LEAST_METRES);
        }

        kept_within(&mut place, &block, &wall.block);
        place.at = tidied(DVec3::from(place.at));

        (place, block)
    }

    fn writes(&self, document: &mut Document) {
        let (place, block) = &self.written;
        let id = &self.before.id;

        let is_so_already = Drawn::of(document, id)
            .is_some_and(|drawn| drawn.place == *place && drawn.block == *block);

        if is_so_already {
            return;
        }

        let before = &self.before.place;
        let turned = before.turned().as_dmat3();
        let moved = DVec3::from(place.at) - DVec3::from(before.at);

        let shift = turned.transpose() * moved / f64::from(before.scale);

        document.edit(self.deed, Some(self.hand), |editing| {
            if let Some(written) = editing.entity(id) {
                written.put(place);
                written.put(block);
            }

            for (child, stood) in &self.below {
                let stands = Place {
                    at: tidied(DVec3::from(stood.at) - shift),
                    ..*stood
                };

                if let Some(written) = editing
                    .entity(child)
                    .filter(|written| written.part::<Place>().as_ref() != Some(&stands))
                {
                    Written::put(written, &stands);
                }
            }
        });
    }

    fn is_as_before(&self) -> bool {
        let (place, block) = &self.written;

        *place == self.before.place && *block == self.before.block
    }

    pub fn gives_up(self, document: &mut Document) {
        if self.is_new || !self.is_as_before() {
            document.takes_back(self.hand);
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wanted {
    pub size: Option<[f64; 2]>,
    pub runs: Option<usize>,
    pub along: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, thiserror::Error)]
pub enum Unfitting {
    #[error("an opening is at least {LEAST_METRES} m wide and high")]
    Small,
    #[error("that side is {most} m wide, so an opening in it is no wider")]
    Wider { most: f64 },
    #[error("the box is {most} m high, so an opening in it is no higher")]
    Higher { most: f64 },
    #[error("an opening that wide stands no more than {most} m from the middle of that side")]
    Farther { most: f64 },
}

pub fn opening_as_wanted(
    cuts: Cuts,
    wall: &Block,
    wanted: Wanted,
) -> Result<(Place, Block), Unfitting> {
    let facing = wanted
        .runs
        .map(|runs| if runs == 0 { Vec3::Z } else { Vec3::X });
    let (mut place, mut block) = opening_in(cuts, wall, DVec3::ZERO, facing);
    let (runs, _) = along_the_wall(&place, 0);

    if let Some([wide, high]) = wanted.size {
        if wide < LEAST_METRES || high < LEAST_METRES {
            return Err(Unfitting::Small);
        }

        if wide > wall.size[runs] {
            return Err(Unfitting::Wider {
                most: wall.size[runs],
            });
        }

        if high > wall.size[1] {
            return Err(Unfitting::Higher { most: wall.size[1] });
        }

        block.size = tidied(DVec3::new(wide, high, block.size[2]));
    }

    if let Some(along) = wanted.along {
        let most = (wall.size[runs] - block.size[0]).max(0.0) / 2.0;

        if along.abs() > most + 1.0 / TENTHS_OF_A_MILLIMETRE {
            return Err(Unfitting::Farther { most });
        }

        place.at[runs] = along;
    }

    kept_within(&mut place, &block, wall);
    place.at = tidied(DVec3::from(place.at));

    Ok((place, block))
}

fn opening_in(cuts: Cuts, wall: &Block, at: DVec3, facing: Option<Vec3>) -> (Place, Block) {
    let runs = match facing.map(Vec3::abs) {
        Some(facing) if facing.y < facing.x.max(facing.z) => {
            if facing.x > facing.z {
                2
            } else {
                0
            }
        }

        _ if wall.size[0] >= wall.size[2] => 0,
        _ => 2,
    };
    let ([wide, high], sill) = match cuts {
        Cuts::Doorway => ([1.0, 2.1], 0.0),
        Cuts::Window => ([1.2, 1.2], 0.9),
    };
    let fits = |wanted: f64, within: f64| {
        rounded(wanted.min(within * FARTHEST_FROM_THE_EDGE), LEAST_METRES).max(LEAST_METRES)
    };

    let block = Block {
        sort: laurus_scene::BlockSort::Doorway.name().to_owned(),
        size: [
            fits(wide, wall.size[runs]),
            fits(high, wall.size[1]),
            wall.size[2 - runs],
        ],
        ..Block::default()
    };

    let half = wall.size[runs] / 2.0;
    let mut place = Place {
        bearing: if runs == 0 { 0.0 } else { 90.0 },
        ..Place::default()
    };

    place.at[runs] = rounded(at[runs] + half, LEAST_METRES) - half;
    place.at[1] = sill;
    kept_within(&mut place, &block, wall);
    place.at = tidied(DVec3::from(place.at));

    (place, block)
}
