use std::iter::successors;

use glam::{Affine3A, Mat3A, Quat, Vec3A};

use super::{Between, Clip, Keys, Pairing, Playing, Rig, Track, pairing::Pair, posing::turn};

const TAKEN_A_SECOND: f32 = 30.0;
const MOST_TAKEN: f32 = 100_000.0;
const THE_SAME: f32 = 1e-5;
const LOWEST: f32 = 1e-3;

struct Worn {
    pair: Pair,
    turns: Vec<[f32; 4]>,
}

struct OfTheTrunk {
    joint: usize,
    with: usize,
    moves_by: Vec<usize>,
    places: Vec<[f32; 3]>,
}

fn into(within: Mat3A) -> Mat3A {
    let into = within.inverse();

    if into.is_finite() {
        into
    } else {
        Mat3A::IDENTITY
    }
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
                    swappings: Vec::new(),
                })
                .collect(),
            ..self.clone()
        }
    }

    fn trunk(&self, clips_of: &Self, pairing: &Pairing) -> Vec<OfTheTrunk> {
        let pairs: Vec<(usize, usize)> = pairing
            .pairs
            .iter()
            .enumerate()
            .filter_map(|(joint, pair)| Some((joint, (*pair)?.with)))
            .collect();
        let below = |top: usize| {
            pairs
                .iter()
                .filter(move |(joint, _)| self.is_above(top, *joint))
        };

        let top = pairs
            .iter()
            .find(|(joint, _)| below(*joint).next().is_some())
            .or_else(|| pairs.first())
            .copied();

        let holds_most_below = |(top, their_top): &(usize, usize)| {
            let all = below(*top).count();

            below(*top)
                .find(|(joint, with)| {
                    clips_of.is_above(*their_top, *with) && (below(*joint).count() + 1) * 2 > all
                })
                .copied()
        };

        let trunk: Vec<(usize, usize)> = successors(top, holds_most_below).collect();

        trunk
            .iter()
            .enumerate()
            .map(|(nth, (joint, with))| {
                let above = nth.checked_sub(1).map(|above| trunk[above].1);

                OfTheTrunk {
                    joint: *joint,
                    with: *with,
                    moves_by: successors(Some(*with), |joint| clips_of.above(*joint))
                        .take_while(|joint| above.is_some_and(|above| *joint != above))
                        .collect(),
                    places: Vec::new(),
                }
            })
            .collect()
    }

    fn went_of_itself(&self, joint: usize, stands: &[Affine3A], rest: &[Affine3A]) -> Vec3A {
        let above = self
            .above(joint)
            .map_or(Affine3A::IDENTITY, |above| stands[above]);
        let at_rest = above.transform_point3a(rest[joint].translation);

        stands[joint].translation - at_rest
    }

    pub fn worn(&self, clips_of: &Self, pairing: &Pairing, clip_index: usize) -> Option<Clip> {
        let clip = clips_of.clips.get(clip_index)?;

        let own_rest = self.rest();
        let rest = self.hung_together(own_rest.iter().copied());
        let their_own_rest = clips_of.rest();
        let their_rest = clips_of.hung_together(their_own_rest.iter().copied());
        let mut trunk = self.trunk(clips_of, pairing);

        let of_a_clip = Clip {
            name: clip.name.clone(),
            seconds: clip.seconds,
            tracks: Vec::new(),
            weighings: self.worn_weighings(clips_of, clip),
            turnings: Vec::new(),
            swappings: self.worn_swappings(clips_of, clip),
        };

        if trunk.is_empty() {
            return Some(of_a_clip);
        }

        let seconds = moments_of(clip.seconds);

        let as_tall = trunk
            .iter()
            .map(|of| [rest[of.joint], their_rest[of.with]].map(|stands| stands.translation.y))
            .find(|heights| heights.iter().all(|height| height.abs() > LOWEST))
            .map_or(1.0, |[own, theirs]| own / theirs);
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

            for of in &mut trunk {
                let went = if of.moves_by.is_empty() {
                    theirs[of.with].translation - their_rest[of.with].translation
                } else {
                    of.moves_by
                        .iter()
                        .map(|joint| clips_of.went_of_itself(*joint, &theirs, &their_own_rest))
                        .sum()
                };
                let above = self.above(of.joint).map_or(Mat3A::IDENTITY, |above| {
                    let turned = turns[above] * turn(&rest[above]).inverse();

                    Mat3A::from_quat(turned) * rest[above].matrix3
                });

                let at =
                    own_rest[of.joint].translation + into(above) * (pairing.faces * went) * as_tall;

                of.places.push(at.to_array());
            }
        }

        let is_moved = |worn: &Worn, joint: usize| {
            let rest = turn(&own_rest[joint]);

            worn.turns
                .iter()
                .any(|turn| 1.0 - Quat::from_array(*turn).dot(rest).abs() > THE_SAME)
        };
        let is_carried = |of: &OfTheTrunk| {
            let rest = own_rest[of.joint].translation;
            let least = THE_SAME * rest.length().max(1.0);

            of.moves_by.is_empty()
                || of
                    .places
                    .iter()
                    .any(|at| Vec3A::from_array(*at).distance(rest) > least)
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

        tracks.extend(
            trunk
                .into_iter()
                .filter(is_carried)
                .map(|of| track(of.joint, Keys::Places(of.places))),
        );

        Some(Clip {
            tracks,
            ..of_a_clip
        })
    }
}
