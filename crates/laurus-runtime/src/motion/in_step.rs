const SHORTEST: f32 = 1e-4;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Round {
    begins: f32,
    lengths: Vec<f32>,
    lasts: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Steps {
    pub names: Vec<String>,
    pub rounds: Vec<Round>,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Synced {
    rounds: Vec<Round>,
    weighted: Vec<f32>,
    lasts: f32,
    origin: f32,
}

impl Round {
    fn of(lasts: f32, ordered: &[(&str, f32)]) -> Option<Self> {
        let lengths: Vec<f32> = (0..ordered.len())
            .map(|at| {
                let next = ordered[(at + 1) % ordered.len()].1;

                if ordered.len() == 1 {
                    lasts
                } else {
                    (next - ordered[at].1).rem_euclid(lasts)
                }
            })
            .collect();

        lengths
            .iter()
            .all(|length| *length > SHORTEST)
            .then(|| Self {
                begins: ordered.first().map_or(0.0, |(_, seconds)| *seconds),
                lengths,
                lasts,
            })
    }

    fn within(&self, phase: f32) -> f32 {
        let count = self.lengths.len() as f32;
        let rounds = (phase / count).floor();

        let left = phase - rounds * count;
        let whole = left.floor() as usize;
        let before: f32 = self.lengths[..whole.min(self.lengths.len())].iter().sum();

        let part = self
            .lengths
            .get(whole)
            .map_or(0.0, |length| (left - whole as f32) * length);

        self.begins + rounds * self.lasts + before + part
    }

    fn phase_of(&self, seconds: f32) -> f32 {
        let mut left = (seconds - self.begins).rem_euclid(self.lasts);

        for (at, length) in self.lengths.iter().enumerate() {
            if left < *length {
                return at as f32 + left / length;
            }

            left -= length;
        }

        self.lengths.len() as f32
    }
}

fn is_once_in(name: &str, lasts: f32, marks: &[(&str, f32)]) -> bool {
    marks
        .iter()
        .filter(|(said, seconds)| *said == name && (0.0..lasts).contains(seconds))
        .count()
        == 1
}

pub(super) fn steps_of(clips: &[(f32, Vec<(&str, f32)>)]) -> Option<Steps> {
    let (_, first_marks) = clips.first()?;

    let mut names: Vec<&str> = first_marks
        .iter()
        .map(|(name, _)| *name)
        .filter(|name| {
            clips
                .iter()
                .all(|(lasts, marks)| is_once_in(name, *lasts, marks))
        })
        .collect();

    names.sort_unstable();
    names.dedup();

    let first = *names.first()?;

    let ordered: Vec<Vec<(&str, f32)>> = clips
        .iter()
        .map(|(lasts, marks)| {
            let mut ordered: Vec<(&str, f32)> = marks
                .iter()
                .filter(|(name, seconds)| names.contains(name) && (0.0..*lasts).contains(seconds))
                .copied()
                .collect();

            ordered.sort_by(|one, other| one.1.total_cmp(&other.1));

            let from = ordered
                .iter()
                .position(|(name, _)| *name == first)
                .unwrap_or_default();

            ordered.rotate_left(from);
            ordered
        })
        .collect();

    let order = |ordered: &[(&str, f32)]| -> Vec<String> {
        ordered.iter().map(|(name, _)| (*name).to_owned()).collect()
    };
    let names = order(&ordered[0]);

    if ordered.iter().any(|each| order(each) != names) {
        return None;
    }

    let rounds = clips
        .iter()
        .zip(&ordered)
        .map(|((lasts, _), ordered)| Round::of(*lasts, ordered))
        .collect::<Option<_>>()?;

    Some(Steps { names, rounds })
}

impl Synced {
    pub(super) fn of(steps: &Steps, spread: &[(usize, f32)], origin_round: usize) -> Option<Self> {
        let count = steps.rounds.first()?.lengths.len();
        let weighted: Vec<f32> = (0..count)
            .map(|at| {
                spread
                    .iter()
                    .map(|(sample, share)| steps.rounds[*sample].lengths[at] * share)
                    .sum()
            })
            .collect();
        let lasts: f32 = weighted.iter().sum();

        if lasts <= SHORTEST || weighted.iter().any(|length| *length <= 0.0) {
            return None;
        }

        let rounds: Vec<Round> = spread
            .iter()
            .map(|(sample, _)| steps.rounds[*sample].clone())
            .collect();
        let origin = steps.rounds.get(origin_round)?.phase_of(0.0);

        Some(Self {
            rounds,
            weighted,
            lasts,
            origin,
        })
    }

    pub(super) const fn lasts(&self) -> f32 {
        self.lasts
    }

    fn weighted_until(&self, phase: f32) -> f32 {
        let count = self.weighted.len() as f32;
        let rounds = (phase / count).floor();

        let left = phase - rounds * count;
        let whole = left.floor() as usize;
        let before: f32 = self.weighted[..whole.min(self.weighted.len())].iter().sum();

        let part = self
            .weighted
            .get(whole)
            .map_or(0.0, |length| (left - whole as f32) * length);

        rounds * self.lasts + before + part
    }

    fn phase_at_weighted(&self, seconds: f32) -> f32 {
        let count = self.weighted.len() as f32;
        let rounds = (seconds / self.lasts).floor();
        let mut left = seconds - rounds * self.lasts;

        for (at, length) in self.weighted.iter().enumerate() {
            if left < *length {
                return rounds * count + at as f32 + left / length;
            }

            left -= length;
        }

        (rounds + 1.0) * count
    }

    pub(super) fn phase_at(&self, seconds: f32) -> f32 {
        self.phase_at_weighted(self.weighted_until(self.origin) + seconds)
    }

    pub(super) fn seconds_at(&self, phase: f32) -> f32 {
        (self.weighted_until(phase) - self.weighted_until(self.origin)).rem_euclid(self.lasts)
    }

    pub(super) fn along(&self, at: usize, seconds: f32) -> f32 {
        self.rounds[at].within(self.phase_at(seconds))
    }

    pub(super) fn in_a_clip(&self, at: usize, seconds: f32) -> f32 {
        let round = &self.rounds[at];

        self.along(at, seconds).rem_euclid(round.lasts)
    }

    pub(super) fn seconds_for(&self, at: usize, seconds: f32) -> f32 {
        self.seconds_at(self.rounds[at].phase_of(seconds))
    }
}

pub(super) fn in_step(steps: &Steps, from: (usize, f32), to: usize) -> f32 {
    let phase = steps.rounds[from.0].phase_of(from.1);
    let round = &steps.rounds[to];

    round.within(phase).rem_euclid(round.lasts)
}

#[cfg(test)]
mod tests {
    use super::{Synced, steps_of};

    fn is_near(found: f32, wanted: f32) -> bool {
        (found - wanted).abs() < 1e-4
    }

    #[test]
    fn clips_marked_alike_are_kept_at_one_phase_so_feet_land_together() {
        let walk = (1.0, vec![("left", 0.1), ("right", 0.6), ("sound", 0.3)]);
        let run = (0.5, vec![("right", 0.05), ("left", 0.3)]);

        let steps = steps_of(&[walk, run]).expect("steps alike");
        let synced = Synced::of(&steps, &[(0, 0.5), (1, 0.5)], 0).expect("in step");

        assert_eq!(steps.names, ["left", "right"]);
        assert!(is_near(synced.in_a_clip(0, 0.0), 0.0));

        for frame in 0..200 {
            let seconds = frame as f32 * 0.0137;
            let [walking, running] = [0, 1].map(|at| synced.in_a_clip(at, seconds));

            let walk_phase = steps.rounds[0].phase_of(walking);
            let run_phase = steps.rounds[1].phase_of(running);

            assert!(
                is_near(walk_phase.rem_euclid(2.0), run_phase.rem_euclid(2.0))
                    || is_near((walk_phase - run_phase).abs(), 2.0),
                "{seconds}: {walk_phase} {run_phase}"
            );
        }

        for (walking, landed) in [(0.1, 0.3), (0.6, 0.05)] {
            let seconds = (0..10_000)
                .map(|step| step as f32 * 1e-4)
                .find(|seconds| is_near(synced.in_a_clip(0, *seconds), walking))
                .expect("a moment the walk is there");

            assert!((synced.in_a_clip(1, seconds) - landed).abs() < 1e-3);
        }
    }

    #[test]
    fn a_round_of_clips_in_step_lasts_as_long_as_their_lengths_weigh() {
        let walk = (1.0, vec![("left", 0.1), ("right", 0.6)]);
        let run = (0.5, vec![("left", 0.3), ("right", 0.05)]);

        let steps = steps_of(&[walk, run]).expect("steps alike");
        let synced = Synced::of(&steps, &[(0, 0.25), (1, 0.75)], 0).expect("in step");

        assert!(is_near(synced.lasts(), 0.625));
        assert!(is_near(
            synced.along(0, synced.lasts()) - synced.along(0, 0.0),
            1.0
        ));
        assert!(is_near(
            synced.along(1, 2.0 * synced.lasts()) - synced.along(1, 0.0),
            1.0
        ));
        assert!(is_near(synced.seconds_at(synced.phase_at(0.3)), 0.3));
    }

    #[test]
    fn clips_whose_marks_differ_are_not_kept_in_step_by_them() {
        let walk = (1.0, vec![("left", 0.1), ("right", 0.6)]);
        let limp = (1.0, vec![("left", 0.1), ("left", 0.4), ("right", 0.6)]);
        let unmarked = (1.0, Vec::new());

        assert!(steps_of(&[walk.clone(), limp]).is_some_and(|steps| steps.names == ["right"]));
        assert!(steps_of(&[walk, unmarked]).is_none());
        assert!(steps_of(&[]).is_none());
    }
}
