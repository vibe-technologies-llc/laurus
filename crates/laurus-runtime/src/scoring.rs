use laurus_render::{Effort, Spent};

pub const FRAMES_THE_TRUTH_SETTLES_OVER: u32 = 4096;
const PAIRS_SCORED: u32 = 4;
const SHARE_OF_THE_MEAN_TAKEN_FOR_DARK: f32 = 0.01;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Score {
    pub frame: u32,
    pub error: f32,
    pub bias: f32,
    pub flicker: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Scored {
    pub scores: Vec<Score>,
    pub spent: Spent,
}

impl Scored {
    pub fn mean(&self) -> Option<Score> {
        let count = self.scores.len() as f32;
        let last = self.scores.last()?;

        let summed = self.scores.iter().fold((0.0, 0.0, 0.0), |sum, score| {
            (
                sum.0 + score.error,
                sum.1 + score.bias,
                sum.2 + score.flicker,
            )
        });

        Some(Score {
            frame: last.frame,
            error: summed.0 / count,
            bias: summed.1 / count,
            flicker: summed.2 / count,
        })
    }
}

pub const fn truth_of(played: Effort) -> Effort {
    Effort {
        bounces: played.bounces,
        brightest: f32::INFINITY,
        lit: played.lit,
        ..Effort::REFERENCE
    }
}

pub fn frames_scored(frames: u32) -> Vec<u32> {
    let mut scored: Vec<u32> = (1..=PAIRS_SCORED)
        .map(|pair| frames * pair / PAIRS_SCORED)
        .filter(|end| *end >= 2)
        .map(|end| end - 1)
        .collect();

    scored.dedup();

    scored
}

pub fn is_kept(frame: u32, scored: &[u32]) -> bool {
    scored
        .iter()
        .any(|one| *one == frame || one.checked_sub(1) == Some(frame))
}

fn mean_of(picture: &[[f32; 4]]) -> f32 {
    let summed: f64 = picture
        .iter()
        .flat_map(|pixel| &pixel[..3])
        .map(|part| f64::from(*part))
        .sum();

    (summed / (picture.len() * 3).max(1) as f64) as f32
}

pub fn error_against(found: &[[f32; 4]], truth: &[[f32; 4]]) -> f32 {
    let dark = (SHARE_OF_THE_MEAN_TAKEN_FOR_DARK * mean_of(truth)).max(f32::MIN_POSITIVE);
    let summed: f64 = found
        .iter()
        .zip(truth)
        .flat_map(|(found, truth)| (0..3).map(move |part| (found[part], truth[part])))
        .map(|(found, truth)| {
            let apart = found - truth;

            f64::from(apart * apart / (truth * truth + dark * dark))
        })
        .sum();

    (summed / (truth.len() * 3).max(1) as f64) as f32
}

pub fn bias_against(found: &[[f32; 4]], truth: &[[f32; 4]]) -> f32 {
    mean_of(found) / mean_of(truth).max(f32::MIN_POSITIVE) - 1.0
}

pub fn flicker_against(
    (found_before, found): (&[[f32; 4]], &[[f32; 4]]),
    (truth_before, truth): (&[[f32; 4]], &[[f32; 4]]),
) -> f32 {
    let summed: f64 = found_before
        .iter()
        .zip(found)
        .zip(truth_before.iter().zip(truth))
        .flat_map(|((found_before, found), (truth_before, truth))| {
            (0..3).map(move |part| {
                (found[part] - found_before[part]) - (truth[part] - truth_before[part])
            })
        })
        .map(|apart| f64::from(apart.abs()))
        .sum();
    let mean = (summed / (truth.len() * 3).max(1) as f64) as f32;

    mean / mean_of(truth).max(f32::MIN_POSITIVE)
}

#[cfg(test)]
mod tests {
    use laurus_render::Effort;

    use super::{
        Score, Scored, bias_against, error_against, flicker_against, frames_scored, is_kept,
        truth_of,
    };

    fn picture(pixels: &[f32]) -> Vec<[f32; 4]> {
        pixels
            .iter()
            .map(|grey| [*grey, *grey, *grey, 1.0])
            .collect()
    }

    #[test]
    fn a_picture_that_is_the_truth_scores_nothing_against_it() {
        let truth = picture(&[0.1, 0.4, 2.0, 0.0]);

        assert_eq!(error_against(&truth, &truth), 0.0);
        assert_eq!(bias_against(&truth, &truth), 0.0);
        assert_eq!(flicker_against((&truth, &truth), (&truth, &truth)), 0.0);
    }

    #[test]
    fn the_error_is_relative_so_a_dark_pixel_wrong_counts_as_a_bright_one_wrong() {
        let truth = picture(&[0.1, 1.0]);

        let dark_wrong = error_against(&picture(&[0.2, 1.0]), &truth);
        let bright_wrong = error_against(&picture(&[0.1, 2.0]), &truth);

        assert!((dark_wrong - bright_wrong).abs() < 0.01 * bright_wrong);
        assert!(error_against(&picture(&[0.1, 1.0]), &picture(&[0.0, 1.0])).is_finite());
    }

    #[test]
    fn a_picture_too_dark_by_a_tenth_is_biased_by_a_tenth() {
        let truth = picture(&[0.2, 1.0, 3.0]);
        let darker = picture(&[0.18, 0.9, 2.7]);

        assert!((bias_against(&darker, &truth) + 0.1).abs() < 1e-5);
    }

    #[test]
    fn flicker_is_the_change_between_frames_the_truth_does_not_make() {
        let still = picture(&[0.5, 0.5]);
        let sparked = picture(&[1.5, 0.5]);
        let moved_before = picture(&[0.2, 0.8]);
        let moved = picture(&[0.8, 0.2]);

        assert_eq!(
            flicker_against((&moved_before, &moved), (&moved_before, &moved)),
            0.0
        );
        assert!((flicker_against((&still, &sparked), (&still, &still)) - 1.0).abs() < 1e-6);
        assert!(flicker_against((&still, &still), (&moved_before, &moved)) > 0.0);
    }

    #[test]
    fn four_pairs_of_frames_are_scored_spread_over_the_walk() {
        let scored = frames_scored(64);

        assert_eq!(scored, [15, 31, 47, 63]);
        assert_eq!(frames_scored(2), [1]);
        assert!(frames_scored(1).is_empty());
        assert!(is_kept(14, &scored) && is_kept(15, &scored));
        assert!(!is_kept(16, &scored));
    }

    #[test]
    fn the_truth_is_traced_as_deep_as_what_is_played_and_nothing_a_path_brings_is_held_down() {
        let truth = truth_of(Effort::LIVE);

        assert_eq!(truth.bounces, Effort::LIVE.bounces);
        assert!(truth.brightest.is_infinite());
        assert_eq!(truth.candidates, Effort::REFERENCE.candidates);
        assert!(!truth.reconstructed);
    }

    #[test]
    fn the_mean_of_the_scores_is_of_each_measure_apart() {
        let scored = Scored {
            scores: vec![
                Score {
                    frame: 15,
                    error: 0.2,
                    bias: -0.1,
                    flicker: 0.04,
                },
                Score {
                    frame: 31,
                    error: 0.4,
                    bias: 0.1,
                    flicker: 0.02,
                },
            ],
            ..Scored::default()
        };

        let mean = scored.mean().expect("a mean");

        assert!((mean.error - 0.3).abs() < 1e-6);
        assert!(mean.bias.abs() < 1e-6);
        assert!((mean.flicker - 0.03).abs() < 1e-6);
        assert_eq!(mean.frame, 31);
    }
}
