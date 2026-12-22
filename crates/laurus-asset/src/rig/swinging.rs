use glam::{Quat, Vec3};

use super::{Between, Joint, Keys, Rig, Track, affine_of};

const METRES_THAT_ARE_NO_MOVE: f32 = 1e-4;
const SHARE_THAT_IS_NO_GROWTH: f32 = 1e-4;
const COSINE_THAT_IS_NO_TURN: f32 = 1.0 - 1e-6;

fn leaves_it_at_rest(track: &Track, joint: &Joint) -> bool {
    if track.between == Between::Curved {
        return false;
    }

    let (size, turn, place) = affine_of(&joint.rows).to_scale_rotation_translation();

    match &track.keys {
        Keys::Places(places) => places
            .iter()
            .all(|at| Vec3::from(*at).distance(place) < METRES_THAT_ARE_NO_MOVE),
        Keys::Turns(turns) => turns.iter().all(|turned| {
            Quat::from_array(*turned).normalize().dot(turn).abs() > COSINE_THAT_IS_NO_TURN
        }),
        Keys::Sizes(sizes) => sizes
            .iter()
            .all(|as_large| Vec3::from(*as_large).distance(size) < SHARE_THAT_IS_NO_GROWTH),
    }
}

impl Rig {
    pub fn what_each_swings_with(&self) -> Vec<Option<u32>> {
        let mut is_moved = vec![false; self.joints.len()];

        for track in self.clips.iter().flat_map(|clip| &clip.tracks) {
            let joint = track.joint as usize;

            is_moved[joint] |= !leaves_it_at_rest(track, &self.joints[joint]);
        }

        let mut swings_with: Vec<Option<u32>> = Vec::with_capacity(self.joints.len());

        for (joint, is_moved) in (0..).zip(is_moved) {
            let above = self.joints[joint as usize].under;
            let with_what_is_above = above
                .and_then(|above| swings_with.get(above as usize).copied())
                .flatten();

            swings_with.push(if is_moved {
                Some(joint)
            } else {
                with_what_is_above
            });
        }

        swings_with
    }

    pub fn are_of_a_skeleton(&self) -> Vec<bool> {
        let mut are_in_it = vec![false; self.joints.len()];

        for joint in self.skins.iter().flat_map(|skin| &skin.joints) {
            are_in_it[*joint as usize] = true;
        }

        for joint in 0..are_in_it.len() {
            let hangs_from_one = self.joints[joint]
                .under
                .is_some_and(|above| are_in_it.get(above as usize) == Some(&true));

            are_in_it[joint] |= hangs_from_one;
        }

        are_in_it
    }
}
