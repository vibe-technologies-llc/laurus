use super::{Above, Between, Clip, Playing, Rig, is_timed, read_between, read_how_between};
use crate::{
    error::Result,
    packed::{Reader, Writer},
    rig::read_name,
};

#[derive(Clone, Debug, PartialEq)]
pub struct Morphing {
    pub name: String,
    pub at_rest: f32,
    pub joint: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Weighing {
    pub morph: u32,
    pub between: Between,
    pub seconds: Vec<f32>,
    pub keys: Vec<f32>,
}

fn beside(besides: &[f32], morph: usize) -> f32 {
    besides.get(morph).copied().unwrap_or(0.0)
}

pub fn write_morphing(writer: &mut Writer, morph: &Morphing) {
    writer.bytes(morph.name.as_bytes());
    writer.floats(&[morph.at_rest]);
    writer.number(morph.joint);
}

pub fn read_morphing(reader: &mut Reader<'_>) -> Result<Morphing> {
    Ok(Morphing {
        name: read_name(reader)?,
        at_rest: reader.float()?,
        joint: reader.number()?,
    })
}

pub fn write_weighing(writer: &mut Writer, weighing: &Weighing) {
    writer.number(weighing.morph);
    writer.byte(weighing.between.number());
    writer.each(&weighing.seconds, |writer, key| writer.floats(&[*key]));
    writer.each(&weighing.keys, |writer, key| writer.floats(&[*key]));
}

pub fn read_weighing(reader: &mut Reader<'_>) -> Result<Weighing> {
    Ok(Weighing {
        morph: reader.number()?,
        between: read_how_between(reader)?,
        seconds: reader.each(Reader::float)?,
        keys: reader.each(Reader::float)?,
    })
}

impl Weighing {
    pub(crate) fn is_whole(&self, morphs: usize) -> bool {
        (self.morph as usize) < morphs
            && is_timed(self.between, &self.seconds, self.keys.len())
            && self.keys.iter().all(|key| key.is_finite())
    }

    pub(super) const fn bytes(&self) -> usize {
        size_of_val(self.seconds.as_slice()) + size_of_val(self.keys.as_slice())
    }

    pub(crate) fn thinned(self) -> Self {
        let first = self.keys.first().copied().unwrap_or(0.0);
        let never_changes = match self.between {
            Between::Held | Between::Straight => self.keys.iter().all(|key| *key == first),

            Between::Curved => {
                self.keys
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .all(|[arriving, key, leaving]| {
                        [*arriving, *leaving] == [0.0; 2] && Some(key) == self.keys.get(1)
                    })
            }
        };

        if never_changes && !self.seconds.is_empty() {
            let of_a_curve = self.keys.get(1).copied().unwrap_or(first);

            return Self {
                between: Between::Held,
                seconds: vec![self.seconds[0]],
                keys: vec![match self.between {
                    Between::Held | Between::Straight => first,
                    Between::Curved => of_a_curve,
                }],
                ..self
            };
        }

        if self.between == Between::Curved {
            return self;
        }

        let is_needed = |index: usize| {
            let key = self.keys[index];
            let is_as = |other: Option<&f32>| other.is_none_or(|other| *other == key);
            let before = index
                .checked_sub(1)
                .and_then(|before| self.keys.get(before));

            match self.between {
                Between::Held => before.is_none_or(|before| *before != key),
                _ => index == 0 || !is_as(before) || !is_as(self.keys.get(index + 1)),
            }
        };
        let kept: Vec<usize> = (0..self.keys.len()).filter(|key| is_needed(*key)).collect();

        Self {
            seconds: kept.iter().map(|key| self.seconds[*key]).collect(),
            keys: kept.iter().map(|key| self.keys[*key]).collect(),
            ..self
        }
    }

    pub(super) fn at(&self, seconds: f32) -> Option<f32> {
        read_between(
            (self.between, &self.seconds),
            &self.keys,
            seconds,
            |key| *key,
            |from, to, share| from + (to - from) * share,
        )
    }
}

type OfAClip = fn(&Clip) -> &[Weighing];

struct Blending<'a> {
    rig: &'a Rig,
    of: OfAClip,
    at_rest: Vec<f32>,
}

impl Blending<'_> {
    fn weighs(&self, clip: &Clip, seconds: f32) -> Vec<Option<f32>> {
        let mut weights = vec![None; self.at_rest.len()];

        for weighing in (self.of)(clip) {
            weights[weighing.morph as usize] = weighing.at(seconds);
        }

        weights
    }

    fn weighed(&self, playing: &[Playing]) -> Vec<Option<f32>> {
        let whole: f32 = playing.iter().map(|one| one.share.max(0.0)).sum();
        let most = whole.max(1.0);
        let mut weighed = vec![None; self.at_rest.len()];

        for one in playing.iter().filter(|one| one.share > 0.0) {
            let Some(clip) = self.rig.clips.get(one.clip) else {
                continue;
            };

            for ((weighed, now), at_rest) in weighed
                .iter_mut()
                .zip(self.weighs(clip, one.seconds))
                .zip(&self.at_rest)
            {
                if let Some(now) = now {
                    *weighed =
                        Some(weighed.unwrap_or(*at_rest) + (now - at_rest) * one.share / most);
                }
            }
        }

        weighed
    }

    fn under(
        &self,
        playing: &[Playing],
        besides: &[f32],
        above: &[Above<'_>],
        joint_of: impl Fn(usize) -> Option<u32>,
    ) -> Vec<f32> {
        let mut weights: Vec<f32> = self
            .weighed(playing)
            .into_iter()
            .zip(&self.at_rest)
            .enumerate()
            .map(|(at, (weight, at_rest))| weight.unwrap_or(*at_rest) + beside(besides, at))
            .collect();

        if weights.is_empty() {
            return weights;
        }

        for above in above.iter().filter(|above| above.share > 0.0) {
            let is_in_it = above.below.map(|top| self.rig.branch(top));
            let is_moved = |at: usize| {
                is_in_it.as_ref().is_none_or(|is_in_it| {
                    joint_of(at).is_some_and(|joint| is_in_it[joint as usize])
                })
            };

            self.weighs_over(above, is_moved, &mut weights);
        }

        weights
    }

    fn weighs_over(
        &self,
        above: &Above<'_>,
        is_moved: impl Fn(usize) -> bool,
        weights: &mut [f32],
    ) {
        let share = above.share.clamp(0.0, 1.0);

        if !above.adds {
            for (at, over) in self.weighed(above.playing).into_iter().enumerate() {
                if let Some(over) = over.filter(|_| is_moved(at)) {
                    let over = over + beside(above.weighs_besides, at);

                    weights[at] += (over - weights[at]) * share;
                }
            }

            return;
        }

        for one in above.playing {
            let Some(clip) = self.rig.clips.get(one.clip) else {
                continue;
            };
            let from = above
                .from
                .and_then(|from| self.rig.clips.get(from))
                .unwrap_or(clip);

            let first = self.weighs(from, 0.0);
            let now = self.weighs(clip, one.seconds);

            for (at, (first, now)) in first.into_iter().zip(now).enumerate() {
                if let (Some(first), Some(now), true) = (first, now, is_moved(at)) {
                    let now = now + beside(above.weighs_besides, at);

                    weights[at] += (now - first) * share * one.share;
                }
            }
        }
    }
}

impl Rig {
    pub fn morph_named(&self, name: &str) -> Option<usize> {
        self.morphs.iter().position(|morph| morph.name == name)
    }

    pub fn weights_at_rest(&self) -> Vec<f32> {
        self.morphs.iter().map(|morph| morph.at_rest).collect()
    }

    pub fn weights_in(&self, clip: &Clip, seconds: f32) -> Vec<f32> {
        let mut weights = self.weights_at_rest();

        for weighing in &clip.weighings {
            if let (Some(weight), Some(now)) = (
                weights.get_mut(weighing.morph as usize),
                weighing.at(seconds),
            ) {
                *weight = now;
            }
        }

        weights
    }

    pub fn weights_under(&self, playing: &[Playing], above: &[Above<'_>]) -> Vec<f32> {
        self.weights_nudged(playing, &[], above)
    }

    pub fn weights_nudged(
        &self,
        playing: &[Playing],
        besides: &[f32],
        above: &[Above<'_>],
    ) -> Vec<f32> {
        Blending {
            rig: self,
            of: |clip| &clip.weighings,
            at_rest: self.weights_at_rest(),
        }
        .under(playing, besides, above, |morph| {
            Some(self.morphs[morph].joint)
        })
    }

    pub fn dials_at_rest(&self) -> Vec<f32> {
        self.dials.iter().map(|dial| dial.at_rest).collect()
    }

    pub fn dials_under(&self, playing: &[Playing], above: &[Above<'_>]) -> Vec<f32> {
        let above: Vec<Above<'_>> = above
            .iter()
            .map(|above| Above {
                weighs_besides: &[],
                ..*above
            })
            .collect();

        Blending {
            rig: self,
            of: |clip| &clip.turnings,
            at_rest: self.dials_at_rest(),
        }
        .under(playing, &[], &above, |dial| self.dials[dial].joint)
        .into_iter()
        .zip(&self.dials)
        .map(|(said, dial)| if said.is_finite() { said } else { dial.at_rest })
        .collect()
    }

    pub(super) fn worn_weighings(&self, clips_of: &Self, clip: &Clip) -> Vec<Weighing> {
        clip.weighings
            .iter()
            .flat_map(|weighing| {
                let name = clips_of
                    .morphs
                    .get(weighing.morph as usize)
                    .map(|morph| morph.name.as_str());

                (0..)
                    .zip(&self.morphs)
                    .filter(move |(_, morph)| Some(morph.name.as_str()) == name)
                    .map(|(morph, _)| Weighing {
                        morph,
                        ..weighing.clone()
                    })
            })
            .collect()
    }
}
