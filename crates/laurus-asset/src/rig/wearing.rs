use std::collections::BTreeMap;

use glam::{Affine3A, Quat, Vec3};

use super::{Between, Clip, Keys, Playing, Rig, Track};

const TAKEN_A_SECOND: f32 = 30.0;
const MOST_TAKEN: f32 = 100_000.0;
const THE_SAME: f32 = 1e-5;
const LOWEST: f32 = 1e-3;

struct Worn {
    from: usize,
    turns: Vec<[f32; 4]>,
}

fn plain(name: &str) -> String {
    name.rsplit(':').next().unwrap_or(name).to_lowercase()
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

fn turn(stands: &Affine3A) -> Quat {
    stands.to_scale_rotation_translation().1.normalize()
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
                })
                .collect(),
            ..self.clone()
        }
    }

    pub fn worn(&self, clips_of: &Self, clip: usize) -> Option<Clip> {
        let named: BTreeMap<String, usize> = clips_of
            .joints
            .iter()
            .enumerate()
            .rev()
            .map(|(index, joint)| (plain(&joint.name), index))
            .collect();
        let worn: Vec<Option<usize>> = self
            .joints
            .iter()
            .map(|joint| named.get(&plain(&joint.name)).copied())
            .collect();

        (clip < clips_of.clips.len()).then(|| self.wears(clips_of, clip, &worn))
    }

    fn wears(&self, clips_of: &Self, clip_index: usize, worn: &[Option<usize>]) -> Clip {
        let clip = &clips_of.clips[clip_index];

        let own_rest = self.rest();
        let rest = self.hung_together(own_rest.iter().copied());
        let their_rest = clips_of.hung_together(clips_of.rest());
        let top = worn
            .iter()
            .enumerate()
            .find_map(|(joint, from)| Some((joint, (*from)?)));

        let of_a_clip = Clip {
            name: clip.name.clone(),
            seconds: clip.seconds,
            tracks: Vec::new(),
        };
        let Some((top, their_top)) = top else {
            return of_a_clip;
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
            .map_or(Quat::IDENTITY, |under| turn(&rest[under as usize]))
            .inverse();

        let mut turned: Vec<Option<Worn>> = worn
            .iter()
            .map(|from| {
                Some(Worn {
                    from: (*from)?,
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
                        let moved =
                            turn(&theirs[worn.from]) * turn(&their_rest[worn.from]).inverse();
                        let stands = (moved * turn(&rest[index])).normalize();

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
                (Vec3::from(own_rest[top].translation) + within_what_is_above * went * as_tall)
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

        Clip {
            tracks,
            ..of_a_clip
        }
    }
}
