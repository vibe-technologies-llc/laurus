use glam::{Quat, Vec3, Vec4};

use super::Stretch;
use crate::rig::{Between, Keys, Track, Weighing, Within, read_between, within};

const ROWS_OF_A_CURVED_KEY: usize = 3;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Of {
    Places,
    Turns,
    Sizes,
    Weights,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Toward {
    Before,
    After,
}

#[derive(Clone)]
pub(super) struct Run {
    of: Of,
    between: Between,
    seconds: Vec<f32>,
    keys: Vec<Vec4>,
}

fn threes(keys: &[[f32; 3]]) -> Vec<Vec4> {
    keys.iter()
        .map(|key| Vec3::from(*key).extend(0.0))
        .collect()
}

fn slerped(from: Vec4, to: Vec4, share: f32) -> Vec4 {
    let [from, to] = [from, to].map(|turn| Quat::from_vec4(turn.normalize_or(Vec4::W)));

    from.slerp(to, share).into()
}

fn smooth(share: f32) -> f32 {
    share * share * (3.0 - 2.0 * share)
}

fn slope_of_smooth(share: f32) -> f32 {
    6.0 * share * (1.0 - share)
}

fn moments_apart(from: f32, to: f32, apart: f32) -> impl Iterator<Item = f32> {
    let first = (from / apart).floor() as u32 + 1;

    (first..)
        .map(move |step| step as f32 * apart)
        .take_while(move |moment| *moment < to)
        .filter(move |moment| *moment > from)
}

fn in_order(mut moments: Vec<f32>) -> Vec<f32> {
    moments.sort_by(f32::total_cmp);
    moments.dedup_by(|one, other| *one <= *other);
    moments
}

fn thinned_moments(seconds: &[f32], clips_a_second: u32) -> Option<Vec<f32>> {
    if seconds.len() <= 2 {
        return None;
    }

    let step = 1.0 / f64::from(clips_a_second);
    let min_gap = step * (1.0 - 1e-4);

    let already_sparse = seconds
        .windows(2)
        .all(|pair| f64::from(pair[1]) - f64::from(pair[0]) >= min_gap);

    if already_sparse {
        return None;
    }

    let last_key = *seconds.last()?;
    let last = f64::from(last_key);
    let mut kept = vec![seconds[0]];
    let mut index = 1;

    while index + 1 < seconds.len() {
        let prev = f64::from(*kept.last()?);
        let next_target = prev + step;

        if next_target > last - min_gap {
            break;
        }

        let key = f64::from(seconds[index]);

        if key >= next_target - 1e-6 * step {
            kept.push(seconds[index]);
            index += 1;

            continue;
        }

        while index + 1 < seconds.len() && f64::from(seconds[index + 1]) < next_target {
            index += 1;
        }

        if index + 1 < seconds.len() {
            let next_key = f64::from(seconds[index + 1]);

            if next_key - f64::from(seconds[index]) < min_gap {
                let moment = next_target as f32;

                if moment > *kept.last()? && moment < last_key {
                    kept.push(moment);
                } else {
                    break;
                }
            } else if next_key <= last - min_gap {
                kept.push(seconds[index + 1]);
                index += 2;
            } else {
                break;
            }
        }
    }

    if last > f64::from(*kept.last()?) {
        kept.push(last_key);
    }

    Some(kept)
}

impl Run {
    pub fn of(track: &Track) -> Self {
        let (of, keys) = match &track.keys {
            Keys::Places(keys) => (Of::Places, threes(keys)),
            Keys::Sizes(keys) => (Of::Sizes, threes(keys)),
            Keys::Turns(keys) => (Of::Turns, keys.iter().copied().map(Vec4::from).collect()),
        };

        Self {
            of,
            between: track.between,
            seconds: track.seconds.clone(),
            keys,
        }
    }

    pub fn of_weights(weighing: &Weighing) -> Self {
        Self {
            of: Of::Weights,
            between: weighing.between,
            seconds: weighing.seconds.clone(),
            keys: weighing
                .keys
                .iter()
                .map(|weight| Vec3::ZERO.with_x(*weight).extend(0.0))
                .collect(),
        }
    }

    pub fn into_track(self, joint: u32) -> Track {
        let threes = |keys: &[Vec4]| keys.iter().map(|key| key.truncate().to_array()).collect();

        Track {
            joint,
            between: self.between,
            keys: match self.of {
                Of::Turns => Keys::Turns(self.keys.iter().map(Vec4::to_array).collect()),
                Of::Sizes => Keys::Sizes(threes(&self.keys)),
                Of::Places | Of::Weights => Keys::Places(threes(&self.keys)),
            },
            seconds: self.seconds,
        }
    }

    pub fn into_weighing(self, morph: u32) -> Weighing {
        Weighing {
            morph,
            between: self.between,
            seconds: self.seconds,
            keys: self.keys.iter().map(|key| key.x).collect(),
        }
    }

    pub fn is_finite(&self) -> bool {
        self.keys.iter().all(|key| key.is_finite())
    }

    pub fn is_turned(&self) -> bool {
        self.of == Of::Turns
    }

    pub fn holding(&self, held: Vec4) -> Self {
        Self {
            of: self.of,
            between: Between::Straight,
            seconds: vec![0.0],
            keys: vec![held],
        }
    }

    const fn rows_of_a_key(&self) -> usize {
        match self.between {
            Between::Held | Between::Straight => 1,
            Between::Curved => ROWS_OF_A_CURVED_KEY,
        }
    }

    fn rows(&self, key: usize) -> &[Vec4] {
        let rows = self.rows_of_a_key();

        &self.keys[key * rows..][..rows]
    }

    fn is_one_key(&self) -> bool {
        self.seconds.len() == 1
    }

    pub fn at(&self, seconds: f32) -> Vec4 {
        let straight = |from: Vec4, to: Vec4, share: f32| {
            if self.is_turned() {
                slerped(from, to, share)
            } else {
                from + (to - from) * share
            }
        };
        let read = read_between(
            (self.between, &self.seconds),
            &self.keys,
            seconds,
            |key| *key,
            straight,
        );

        read.unwrap_or_default()
    }

    fn slope(&self, seconds: f32, toward: Toward) -> Vec4 {
        let Within {
            before,
            after,
            share,
            apart,
        } = within(&self.seconds, seconds);

        if self.between != Between::Curved {
            return Vec4::ZERO;
        }

        let is_on_a_key = self.seconds[before].total_cmp(&seconds).is_eq();

        if toward == Toward::Before && is_on_a_key {
            return if before == 0 {
                Vec4::ZERO
            } else {
                self.rows(before)[0]
            };
        }

        if apart <= 0.0 {
            return Vec4::ZERO;
        }

        let [_, from, leaving] = self.rows(before) else {
            return Vec4::ZERO;
        };
        let [arriving, to, _] = self.rows(after) else {
            return Vec4::ZERO;
        };
        let squared = share * share;

        (*from - *to) * ((6.0 * squared - 6.0 * share) / apart)
            + *leaving * (3.0 * squared - 4.0 * share + 1.0)
            + *arriving * (3.0 * squared - 2.0 * share)
    }

    fn cut_at(&self, seconds: f32, toward: Toward) -> Vec<Vec4> {
        let value = self.at(seconds);

        match self.between {
            Between::Held | Between::Straight => vec![value],

            Between::Curved => {
                let slope = self.slope(seconds, toward);

                vec![slope, value, slope]
            }
        }
    }

    fn paced(&self, rows: &[Vec4], pace: f32) -> Vec<Vec4> {
        match rows {
            [arriving, key, leaving] if self.between == Between::Curved => {
                vec![*arriving * pace, *key, *leaving * pace]
            }

            rows => rows.to_vec(),
        }
    }

    pub fn stretched(&self, to: Stretch) -> Self {
        let Stretch { begins, ends, pace } = to;
        let lasts = to.lasts();

        if self.is_one_key() {
            return Self {
                seconds: vec![0.0],
                ..self.clone()
            };
        }

        let mut seconds = vec![0.0];
        let mut keys = self.paced(&self.cut_at(begins, Toward::After), pace);

        for (key, at) in self.seconds.iter().enumerate() {
            let moved = (at - begins) / pace;
            let is_after_the_last = seconds.last().is_none_or(|last| moved > *last);

            if *at > begins && *at < ends && moved < lasts && is_after_the_last {
                seconds.push(moved);
                keys.extend(self.paced(self.rows(key), pace));
            }
        }

        if lasts > 0.0 {
            seconds.push(lasts);
            keys.extend(self.paced(&self.cut_at(ends, Toward::Before), pace));
        }

        Self {
            of: self.of,
            between: self.between,
            seconds,
            keys,
        }
    }

    pub fn each(self, key: impl Fn(Vec4) -> Vec4, slope: impl Fn(Vec4) -> Vec4) -> Self {
        let is_curved = self.between == Between::Curved;

        let keys = self
            .keys
            .iter()
            .enumerate()
            .map(|(row, held)| {
                if is_curved && row % ROWS_OF_A_CURVED_KEY != 1 {
                    slope(*held)
                } else {
                    key(*held)
                }
            })
            .collect();

        Self { keys, ..self }
    }

    pub fn led_to(&self, target: Vec4, lasts: f32, over: f32, apart: f32) -> Self {
        let from = lasts - over;
        let lacks = target - self.at(lasts);

        let whole = |led: Vec4| {
            if self.is_turned() {
                led.normalize_or(Vec4::W)
            } else {
                led
            }
        };
        let led = |at: f32| {
            let share = ((at - from) / over).clamp(0.0, 1.0);

            whole(self.at(at) + lacks * smooth(share))
        };

        match self.between {
            Between::Held => {
                let mut held = self.clone();

                held.seconds.retain(|at| *at < lasts);
                held.keys.truncate(held.seconds.len());
                held.seconds.push(lasts);
                held.keys.push(target);
                held
            }

            Between::Straight => {
                let moments = self
                    .seconds
                    .iter()
                    .copied()
                    .filter(|at| *at < lasts)
                    .chain(moments_apart(from, lasts, apart))
                    .chain([from, lasts])
                    .collect();
                let seconds = in_order(moments);

                let keys = seconds
                    .iter()
                    .map(|at| {
                        if *at >= lasts {
                            target
                        } else if *at <= from {
                            self.at(*at)
                        } else {
                            led(*at)
                        }
                    })
                    .collect();

                Self {
                    seconds,
                    keys,
                    ..self.clone()
                }
            }

            Between::Curved => {
                let moments = self
                    .seconds
                    .iter()
                    .copied()
                    .filter(|at| *at < lasts)
                    .chain([from, lasts])
                    .collect();
                let seconds = in_order(moments);

                let mut keys = Vec::with_capacity(seconds.len() * ROWS_OF_A_CURVED_KEY);

                for at in &seconds {
                    let [arriving, leaving] =
                        [Toward::Before, Toward::After].map(|toward| self.slope(*at, toward));
                    let share = ((at - from) / over).clamp(0.0, 1.0);
                    let led = lacks * (slope_of_smooth(share) / over);
                    let value = if *at >= lasts {
                        target
                    } else {
                        self.at(*at) + lacks * smooth(share)
                    };

                    keys.extend([arriving + led, value, leaving + led]);
                }

                Self {
                    seconds,
                    keys,
                    ..self.clone()
                }
            }
        }
    }

    pub fn thinned_to(self, clips_a_second: u32) -> Self {
        let Some(seconds) = thinned_moments(&self.seconds, clips_a_second) else {
            return self;
        };
        let between = match self.between {
            Between::Held => Between::Held,
            Between::Straight | Between::Curved => Between::Straight,
        };
        let keys = seconds
            .iter()
            .map(|at| {
                let value = self.at(*at);

                if self.is_turned() {
                    value.normalize_or(Vec4::W)
                } else {
                    value
                }
            })
            .collect();

        Self {
            of: self.of,
            between,
            seconds,
            keys,
        }
    }

    pub fn with(
        &self,
        layer: &Self,
        (lasts, apart): (f32, f32),
        with: impl Fn(Vec4, Vec4) -> Vec4,
    ) -> Self {
        let mut moments: Vec<f32> = layer.seconds.clone();

        if !self.is_one_key() {
            moments.extend(self.seconds.iter().copied().filter(|at| *at <= lasts));
        }

        if self.between == Between::Held {
            moments.extend(self.seconds.iter().map(|at| at.next_down()));
        }

        if self.between == Between::Curved || !(self.is_one_key() || layer.is_one_key()) {
            moments.extend(moments_apart(0.0, lasts, apart));
        }

        moments.retain(|at| *at >= 0.0);

        let seconds = in_order(moments);
        let keys = seconds
            .iter()
            .map(|at| with(self.at(*at), layer.at(*at)))
            .collect();

        Self {
            of: self.of,
            between: Between::Straight,
            seconds,
            keys,
        }
    }
}
