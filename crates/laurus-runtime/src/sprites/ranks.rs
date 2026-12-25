use super::METRES_A_LAYER;

const METRES_A_RANK: f64 = 1.0 / 4096.0;
const RANKS_IN_A_LAYER: i64 = 40;
const METRES_A_FINE_RANK: f64 = METRES_A_RANK / 2.0;
const FINE_RANKS_IN_A_LAYER: i64 = 81;

const _: () = assert!(RANKS_IN_A_LAYER as f64 * METRES_A_RANK < METRES_A_LAYER);
const _: () = assert!(FINE_RANKS_IN_A_LAYER as f64 * METRES_A_FINE_RANK < METRES_A_LAYER);

#[derive(Clone, Copy, Debug, PartialEq)]
struct Steps {
    many: i64,
    metres: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ranks {
    first: i64,
    steps: Steps,
    come_round: bool,
}

const COARSE: Steps = Steps {
    many: RANKS_IN_A_LAYER,
    metres: METRES_A_RANK,
};
const FINE: Steps = Steps {
    many: FINE_RANKS_IN_A_LAYER,
    metres: METRES_A_FINE_RANK,
};

impl Default for Ranks {
    fn default() -> Self {
        Self {
            first: 0,
            steps: FINE,
            come_round: false,
        }
    }
}

fn union_of(windows: &[[i64; 2]]) -> Option<[i64; 2]> {
    windows
        .iter()
        .copied()
        .reduce(|[from, to], [least, most]| [from.min(least), to.max(most)])
}

impl Ranks {
    fn holds(&self, windows: &[[i64; 2]]) -> bool {
        let Steps { many, .. } = self.steps;

        windows.iter().all(|[from, to]| {
            let begins = from - self.first;
            let long = to - from;

            if self.come_round {
                begins.rem_euclid(many) + long < many
            } else {
                begins >= 0 && begins + long < many
            }
        })
    }

    fn around([from, to]: [i64; 2], steps: Steps) -> Option<Self> {
        let left = steps.many - (to - from + 1);

        (left >= 0).then(|| Self {
            first: from - left / 2,
            steps,
            come_round: false,
        })
    }

    fn coming_round(windows: &[[i64; 2]], steps: Steps) -> Option<Self> {
        windows
            .iter()
            .map(|[from, _]| Self {
                first: *from,
                steps,
                come_round: true,
            })
            .find(|ranks| ranks.holds(windows))
    }

    pub fn seen_in(self, windows: &[[i64; 2]]) -> Self {
        let Some(whole) = union_of(windows) else {
            return self;
        };

        if self.steps == COARSE && self.holds(windows) {
            return self;
        }

        if let Some(coarse) =
            Self::around(whole, COARSE).or_else(|| Self::coming_round(windows, COARSE))
        {
            return coarse;
        }

        if self.steps == FINE && self.holds(windows) {
            return self;
        }

        Self::around(whole, FINE)
            .or_else(|| Self::coming_round(windows, FINE))
            .unwrap_or(Self {
                first: whole[0],
                steps: FINE,
                come_round: true,
            })
    }

    fn steps_to(&self, rank: i64) -> i64 {
        let away = rank - self.first;

        if self.come_round {
            away.rem_euclid(self.steps.many)
        } else {
            away.clamp(0, self.steps.many - 1)
        }
    }

    pub fn nearer_by(&self, rank: i64) -> f64 {
        self.steps_to(rank) as f64 * self.steps.metres
    }

    pub fn nearer_by_among(&self, rank: i64) -> f64 {
        (self.steps_to(rank) as f64 + 0.5) * self.steps.metres
    }
}

#[cfg(test)]
mod tests {
    use laurus_scene::{Lattice, Weave};

    use super::{COARSE, FINE, METRES_A_LAYER, Ranks, Steps};

    const EYE_STANDS_BACK: f64 = 1000.0;
    const NEAR_PLANE: f64 = 0.05;
    const LONGEST_SIDE_OF_A_SQUARE_MAP: i64 = 4096;

    fn as_the_card_keeps_it(z: f64) -> f32 {
        let away = (EYE_STANDS_BACK - z) as f32;

        NEAR_PLANE as f32 / away
    }

    fn windows_of(first: i64, long: i64) -> [[i64; 2]; 1] {
        [[first, first + long - 1]]
    }

    #[test]
    fn a_rank_nearer_the_foot_is_nearer_the_eye_as_the_card_keeps_it_wherever_a_map_is_looked_at() {
        let last = Weave::Isometric.rank([LONGEST_SIDE_OF_A_SQUARE_MAP - 1; 2]);

        for (Steps { many, .. }, among_are_apart) in [(COARSE, true), (FINE, false)] {
            for first in [0, 1, 777, last - many + 1] {
                for layer in [-3, 0, 7] {
                    let ranks = Ranks::default().seen_in(&windows_of(first, many));
                    let from = f64::from(layer) * METRES_A_LAYER;

                    for rank in first..first + many - 1 {
                        let tile = as_the_card_keeps_it(from + ranks.nearer_by(rank));
                        let among = as_the_card_keeps_it(from + ranks.nearer_by_among(rank));
                        let next = as_the_card_keeps_it(from + ranks.nearer_by(rank + 1));

                        assert!(tile < next, "{first} {rank}");
                        assert!(tile <= among && among <= next, "{first} {rank}");
                        assert!(!among_are_apart || (tile < among && among < next));
                    }

                    let top = from + ranks.nearer_by_among(first + many - 1);

                    assert!(
                        as_the_card_keeps_it(top) < as_the_card_keeps_it(from + METRES_A_LAYER)
                    );
                }
            }
        }
    }

    #[test]
    fn ranks_keep_their_depth_while_the_view_goes_a_little_way() {
        let begun = Ranks::default().seen_in(&windows_of(100, 21));

        assert_eq!(begun.seen_in(&windows_of(105, 21)), begun);
        assert_eq!(begun.seen_in(&windows_of(95, 21)), begun);
        assert_ne!(begun.seen_in(&windows_of(140, 21)), begun);
    }

    #[test]
    fn views_far_from_one_another_share_an_order_none_of_them_sees_broken() {
        let windows = [[3, 30], [4000, 4031], [7001, 7020]];
        let ranks = Ranks::default().seen_in(&windows);

        for [from, to] in windows {
            for rank in from..to {
                assert!(
                    ranks.nearer_by(rank) < ranks.nearer_by(rank + 1),
                    "{ranks:?}"
                );
            }
        }
    }

    #[test]
    fn past_as_many_ranks_as_a_layer_holds_the_order_begins_again() {
        let ranks = Ranks::default().seen_in(&windows_of(0, 200));

        assert_eq!(ranks.nearer_by(0), ranks.nearer_by(FINE.many));
        assert!(ranks.nearer_by(FINE.many - 1) > ranks.nearer_by(FINE.many));
        assert!((0..200).all(|rank| ranks.nearer_by_among(rank) < METRES_A_LAYER));
    }

    #[test]
    fn what_stands_past_the_foot_of_the_view_stays_in_front() {
        let ranks = Ranks::default().seen_in(&windows_of(10, 40));

        assert!(ranks.nearer_by(80) >= ranks.nearer_by(49));
        assert_eq!(ranks.nearer_by(-5), 0.0);
        assert_eq!(Lattice::default().ranks_between(-2.5, -0.5), [0, 2]);
    }
}
