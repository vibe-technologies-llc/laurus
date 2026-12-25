use glam::{Vec3, Vec3Swizzles};
use laurus_core::{BYTES_OF_A_CORNER, BYTES_OF_A_HOLD, Hold};

use super::{Follows, Mesh, Model};
use crate::{
    error::Result,
    packed::{Reader, Writer},
    rig::{Rig, Skull, affine_of},
};

const FEWEST_CORNERS_A_HEAD_IS_MEASURED_BY: usize = 16;
const SHARE_OF_THE_CORNERS_WITHIN_ITS_WIDTH: f32 = 0.8;
const SHARE_OF_THE_CORNERS_BELOW_ITS_TOP: f32 = 0.9;

fn is_a_head(name: &str) -> bool {
    let plainly = name.rsplit(':').next().unwrap_or(name);

    plainly.to_ascii_lowercase().contains("head")
}

fn heads(rig: &Rig) -> impl Iterator<Item = usize> {
    let is_below_a_head = |joint: usize| {
        std::iter::successors(rig.joints[joint].under, |above| {
            rig.joints.get(*above as usize).and_then(|of| of.under)
        })
        .take(rig.joints.len())
        .any(|above| {
            rig.joints
                .get(above as usize)
                .is_some_and(|of| is_a_head(&of.name))
        })
    };

    (0..rig.joints.len())
        .filter(move |joint| is_a_head(&rig.joints[*joint].name) && !is_below_a_head(*joint))
}

fn within_a_share(mut of: Vec<f32>, share: f32) -> f32 {
    of.sort_by(f32::total_cmp);

    let at = ((of.len() - 1) as f32 * share).round() as usize;

    of[at]
}

impl Model {
    fn corners_held_by(&self, head: usize, stands: &[glam::Affine3A]) -> Vec<Vec3> {
        let mut corners = Vec::new();

        for placing in &self.placings {
            let Follows::Skin(skin) = placing.follows else {
                continue;
            };
            let Some((skin, mesh)) = self
                .rig
                .skins
                .get(skin as usize)
                .zip(self.meshes.get(placing.mesh as usize))
            else {
                continue;
            };

            let into_the_model: Vec<Option<glam::Affine3A>> = skin
                .joints
                .iter()
                .zip(&skin.into_the_joints)
                .map(|(joint, into)| {
                    (*joint as usize == head).then(|| stands[head] * affine_of(into))
                })
                .collect();

            corners.extend(mesh.corners_held_by(&into_the_model));
        }

        corners
    }

    pub fn measures_its_skulls(&mut self) {
        let stands = self.rig.stands(&[]);

        let skulls: Vec<Skull> = heads(&self.rig)
            .filter_map(|head| {
                let corners = self.corners_held_by(head, &stands);

                if corners.len() < FEWEST_CORNERS_A_HEAD_IS_MEASURED_BY {
                    return None;
                }

                let joint = Vec3::from(stands[head].translation);
                let aside = corners
                    .iter()
                    .map(|corner| (*corner - joint).xz().length())
                    .collect();
                let above = corners.iter().map(|corner| corner.y - joint.y).collect();

                let skull = Skull {
                    joint: head as u32,
                    round: within_a_share(aside, SHARE_OF_THE_CORNERS_WITHIN_ITS_WIDTH),
                    reaches: within_a_share(above, SHARE_OF_THE_CORNERS_BELOW_ITS_TOP).max(0.0),
                };

                skull.is_sound().then_some(skull)
            })
            .collect();

        if skulls != self.rig.skulls {
            std::sync::Arc::make_mut(&mut self.rig).skulls = skulls;
        }
    }
}

impl Mesh {
    fn corners_held_by(&self, into_the_model: &[Option<glam::Affine3A>]) -> Vec<Vec3> {
        let corners = self.corners.as_chunks::<BYTES_OF_A_CORNER>().0;
        let holds = self.holds.as_chunks::<BYTES_OF_A_HOLD>().0;

        corners
            .iter()
            .zip(holds)
            .filter_map(|(corner, hold)| {
                let hold = Hold::unpacked(hold);
                let strongest = (0..hold.joints.len())
                    .max_by(|one, other| hold.shares[*one].total_cmp(&hold.shares[*other]))?;

                let into = into_the_model.get(usize::from(hold.joints[strongest]))?;
                let place = Vec3::from(self.grid.unpacked(corner).position);

                into.map(|into| into.transform_point3(place))
            })
            .collect()
    }
}

impl Skull {
    pub(super) fn is_sound(&self) -> bool {
        self.round.is_finite()
            && self.round > 0.0
            && self.reaches.is_finite()
            && self.reaches >= 0.0
    }

    pub(super) fn is_of(&self, joints: usize) -> bool {
        (self.joint as usize) < joints && self.is_sound()
    }
}

pub fn write_skulls(writer: &mut Writer, skulls: &[Skull]) {
    writer.each(skulls, |writer, skull| {
        writer.number(skull.joint);
        writer.floats(&[skull.round, skull.reaches]);
    });
}

pub fn read_skulls(reader: &mut Reader<'_>) -> Result<Vec<Skull>> {
    reader.each(|reader| {
        Ok(Skull {
            joint: reader.number()?,
            round: reader.float()?,
            reaches: reader.float()?,
        })
    })
}
