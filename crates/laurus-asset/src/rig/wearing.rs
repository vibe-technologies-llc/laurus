use glam::{Affine3A, Quat, Vec3};

use super::{Between, Clip, Keys, Pairing, Playing, Rig, Track, pairing::Pair, posing::turn};

const TAKEN_A_SECOND: f32 = 30.0;
const MOST_TAKEN: f32 = 100_000.0;
const THE_SAME: f32 = 1e-5;
const LOWEST: f32 = 1e-3;

struct Worn {
    pair: Pair,
    turns: Vec<[f32; 4]>,
}

fn moments_of(lasts: f32) -> Vec<f32> {
    if lasts <= 0.0 {
        return vec![0.0];
    }

    let taken = (lasts * TAKEN_A_SECOND).ceil().clamp(1.0, MOST_TAKEN);

    (0..=taken as usize)
        .map(|index| lasts * index as f32 / taken)
        .collect()
}

impl Rig {
    #[must_use]
    pub fn to_wear(&self, clips_of: &Self) -> Self {
        Self {
            clips: clips_of
                .clips
                .iter()
                .map(|clip| Clip {
                    name: clip.name.clone(),
                    seconds: clip.seconds,
                    tracks: Vec::new(),
                    weighings: Vec::new(),
                    turnings: Vec::new(),
                })
                .collect(),
            ..self.clone()
        }
    }

    fn top_of(&self, pairing: &Pairing) -> Option<(usize, usize)> {
        let pairs = || {
            pairing
                .pairs
                .iter()
                .enumerate()
                .filter_map(|(joint, pair)| Some((joint, (*pair)?.with)))
        };
        let carries_another =
            |(joint, _): &(usize, usize)| pairs().any(|(other, _)| self.is_above(*joint, other));

        pairs().find(carries_another).or_else(|| pairs().next())
    }

    pub fn worn(&self, clips_of: &Self, pairing: &Pairing, clip_index: usize) -> Option<Clip> {
        let clip = clips_of.clips.get(clip_index)?;

        let own_rest = self.rest();
        let rest = self.hung_together(own_rest.iter().copied());
        let their_rest = clips_of.hung_together(clips_of.rest());
        let top = self.top_of(pairing);

        let of_a_clip = Clip {
            name: clip.name.clone(),
            seconds: clip.seconds,
            tracks: Vec::new(),
            weighings: self.worn_weighings(clips_of, clip),
            turnings: Vec::new(),
        };
        let Some((top, their_top)) = top else {
            return Some(of_a_clip);
        };

        let seconds = moments_of(clip.seconds);

        let as_tall = {
            let [own, theirs] =
                [&rest[top], &their_rest[their_top]].map(|stands| stands.translation.y);

            if own.abs() > LOWEST && theirs.abs() > LOWEST {
                own / theirs
            } else {
                1.0
            }
        };
        let within_what_is_above = self.joints[top]
            .under
            .map_or(Affine3A::IDENTITY, |under| rest[under as usize])
            .inverse();

        let within_what_is_above = if within_what_is_above.is_finite() {
            within_what_is_above
        } else {
            Affine3A::IDENTITY
        };
        let their_way = pairing.faces.inverse();

        let mut turned: Vec<Option<Worn>> = pairing
            .pairs
            .iter()
            .map(|pair| {
                Some(Worn {
                    pair: (*pair)?,
                    turns: Vec::with_capacity(seconds.len()),
                })
            })
            .collect();
        let mut places = Vec::with_capacity(seconds.len());

        for at in &seconds {
            let theirs = clips_of.stands(&[Playing {
                clip: clip_index,
                seconds: *at,
                share: 1.0,
            }]);
            let mut turns: Vec<Quat> = Vec::with_capacity(self.joints.len());

            for (index, joint) in self.joints.iter().enumerate() {
                let above = joint
                    .under
                    .map_or(Quat::IDENTITY, |under| turns[under as usize]);

                let stands = match &mut turned[index] {
                    Some(worn) => {
                        let Pair {
                            with,
                            into_their_pose,
                        } = worn.pair;

                        let moved = turn(&theirs[with]) * turn(&their_rest[with]).inverse();
                        let stands = pairing.faces
                            * moved
                            * their_way
                            * into_their_pose
                            * turn(&rest[index]);
                        let stands = stands.normalize();

                        worn.turns
                            .push((above.inverse() * stands).normalize().to_array());

                        stands
                    }

                    None => above * turn(&own_rest[index]),
                };

                turns.push(stands);
            }

            let went =
                Vec3::from(theirs[their_top].translation - their_rest[their_top].translation);

            places.push(
                (Vec3::from(own_rest[top].translation)
                    + within_what_is_above.transform_vector3(pairing.faces * went) * as_tall)
                    .to_array(),
            );
        }

        let is_moved = |worn: &Worn, joint: usize| {
            let rest = turn(&own_rest[joint]);

            worn.turns
                .iter()
                .any(|turn| 1.0 - Quat::from_array(*turn).dot(rest).abs() > THE_SAME)
        };
        let track = |joint: usize, keys: Keys| Track {
            joint: joint as u32,
            between: Between::Straight,
            seconds: seconds.clone(),
            keys,
        };

        let mut tracks: Vec<Track> = turned
            .into_iter()
            .enumerate()
            .filter_map(|(joint, worn)| {
                let worn = worn.filter(|worn| is_moved(worn, joint))?;

                Some(track(joint, Keys::Turns(worn.turns)))
            })
            .collect();

        tracks.push(track(top, Keys::Places(places)));

        Some(Clip {
            tracks,
            ..of_a_clip
        })
    }
}
