use std::collections::BTreeMap;

use bevy_ecs::resource::Resource;
use laurus_scene::AnyOf;

use super::Sound;

const FIRST_OF_FNV: u64 = 0xcbf2_9ce4_8422_2325;
const TIMES_OF_FNV: u64 = 0x0000_0100_0000_01b3;
const MOST_COUNTED: usize = 1024;
const MOST_ROUNDS: u32 = 1 << 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Draws {
    TheOrderOfARound(u32),
    HowFarItStrays(u32),
}

struct Lot(u64);

#[derive(Clone, Debug, Default, PartialEq, Eq, Resource)]
pub struct Played(BTreeMap<String, u32>);

#[derive(Clone, Debug, PartialEq)]
pub struct Come {
    pub sound: Sound,
    pub turn: u32,
    pub seconds: f64,
}

impl Lot {
    fn of(by: &str, draws: Draws) -> Self {
        let whose = by.bytes().fold(FIRST_OF_FNV, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(TIMES_OF_FNV)
        });
        let which = match draws {
            Draws::TheOrderOfARound(round) => u64::from(round) << 1,
            Draws::HowFarItStrays(turn) => u64::from(turn) << 1 | 1,
        };

        Self(whose ^ which.wrapping_mul(0x2545_f491_4f6c_dd1d))
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);

        let mixed = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);

        mixed ^ (mixed >> 31)
    }

    fn below(&mut self, end: usize) -> usize {
        (self.next() % end.max(1) as u64) as usize
    }

    fn either_way(&mut self) -> f32 {
        ((self.next() >> 11) as f64 / (1_u64 << 52) as f64 - 1.0) as f32
    }
}

fn round_in_order(by: &str, round: u32, many: usize) -> Vec<usize> {
    let mut lot = Lot::of(by, Draws::TheOrderOfARound(round));
    let mut order: Vec<usize> = (0..many).collect();

    for last in (1..many).rev() {
        order.swap(last, lot.below(last + 1));
    }

    order
}

pub fn which_of(by: &str, turn: u32, many: usize) -> usize {
    match many {
        0 | 1 => 0,
        2 => round_in_order(by, 0, 2)[turn as usize % 2],

        _ => {
            let (round, place) = (turn / many as u32, turn as usize % many);
            let mut order = round_in_order(by, round, many);

            let was_last = round
                .checked_sub(1)
                .map(|before| round_in_order(by, before, many)[many - 1]);

            if was_last == Some(order[0]) {
                order.swap(0, 1);
            }

            order[place]
        }
    }
}

impl Sound {
    pub fn files(&self) -> AnyOf {
        AnyOf::read(&self.file)
    }

    pub fn is_told_apart(&self) -> bool {
        self.pitch_strays > 0.0 || self.volume_strays > 0.0 || self.files().is_several()
    }

    pub fn at_turn(&self, turn: u32) -> Self {
        Self {
            turn: if self.is_told_apart() {
                turn
            } else {
                self.turn
            },
            ..self.clone()
        }
    }

    pub(super) fn is_over_for_this_turn(&mut self) {
        if self.is_told_apart() {
            self.turn = self.turn.wrapping_add(1);
        }
    }

    pub(crate) fn as_heard(&self, by: &str, file: &str) -> Self {
        let mut lot = Lot::of(by, Draws::HowFarItStrays(self.turn));

        let [pitch, volume] = [lot.either_way(), lot.either_way()];

        Self {
            file: file.to_owned(),
            loops: self.loops && !self.files().is_several(),
            pitch: self.pitch * (1.0 + self.pitch_strays).powf(pitch),
            decibels: self.decibels + self.volume_strays * volume,
            ..self.clone()
        }
    }

    pub fn come_to(
        &self,
        by: &str,
        seconds: f64,
        lasts: impl Fn(&str) -> Option<f64>,
    ) -> Option<Come> {
        let named = self.files();

        if !named.is_several() {
            return Some(Come {
                sound: self.as_heard(by, &self.file),
                turn: self.turn,
                seconds,
            });
        }

        let there: Vec<(&str, f64)> = named
            .files()
            .filter_map(|file| Some((file, lasts(file).filter(|lasts| *lasts > 0.0)?)))
            .collect();
        let mut come = Self::clone(self);
        let mut seconds = seconds;

        for _ in 0..MOST_ROUNDS {
            let (file, lasts) = there.get(which_of(by, come.turn, there.len()))?;
            let sound = come.as_heard(by, file);

            let whole = lasts / f64::from(sound.pitch);

            if !self.loops || seconds < whole {
                return Some(Come {
                    sound,
                    turn: come.turn,
                    seconds,
                });
            }

            seconds -= whole;
            come.turn = come.turn.wrapping_add(1);
        }

        None
    }
}

impl Played {
    pub fn takes_a_turn(&mut self, files: &str) -> u32 {
        if !self.0.contains_key(files) && self.0.len() == MOST_COUNTED {
            return 0;
        }

        let next = self.0.entry(files.to_owned()).or_default();
        let turn = *next;

        *next = turn.wrapping_add(1);

        turn
    }

    pub fn counted(&self) -> impl Iterator<Item = (&str, u32)> {
        self.0.iter().map(|(files, turns)| (files.as_str(), *turns))
    }

    pub fn of(counted: impl IntoIterator<Item = (String, u32)>) -> Self {
        Self(counted.into_iter().take(MOST_COUNTED).collect())
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{Played, Sound, which_of};

    #[test]
    fn none_is_taken_twice_running_and_each_comes_up_once_a_round() {
        for many in 2..9 {
            for by in ["guard/steps", "door", "a.ogg\nb.ogg"] {
                let taken: Vec<usize> = (0..many as u32 * 60)
                    .map(|turn| which_of(by, turn, many))
                    .collect();

                assert!(taken.windows(2).all(|two| two[0] != two[1]), "{by} {many}");
                assert!(
                    taken
                        .chunks(many)
                        .all(|round| { round.iter().collect::<BTreeSet<_>>().len() == many })
                );
            }
        }

        assert_eq!(which_of("door", 7, 1), 0);
    }

    #[test]
    fn two_that_name_the_same_files_take_them_in_orders_of_their_own() {
        let order = |by: &str| {
            (0..40)
                .map(|turn| which_of(by, turn, 5))
                .collect::<Vec<_>>()
        };

        assert_eq!(order("guard-1"), order("guard-1"));
        assert_ne!(order("guard-1"), order("guard-2"));
        assert_ne!(order("guard-1")[..5], order("guard-1")[5..10]);
    }

    #[test]
    fn a_sound_strays_within_what_is_said_and_not_at_all_unless_it_is() {
        let still = Sound {
            file: "a.ogg".to_owned(),
            pitch: 1.5,
            decibels: -3.0,
            loops: true,
            turn: 9,
            ..Sound::default()
        };
        let strays = Sound {
            pitch_strays: 0.25,
            volume_strays: 4.0,
            ..still.clone()
        };
        let heard: Vec<Sound> = (0..200)
            .map(|turn| {
                Sound {
                    turn,
                    ..strays.clone()
                }
                .as_heard("step", "a.ogg")
            })
            .collect();
        let within = |of: fn(&Sound) -> f32| {
            heard
                .iter()
                .map(of)
                .fold([f32::MAX, f32::MIN], |[least, most], one| {
                    [least.min(one), most.max(one)]
                })
        };
        let [lowest, highest] = within(|sound| sound.pitch);
        let [quietest, loudest] = within(|sound| sound.decibels);

        assert_eq!(still.as_heard("step", "a.ogg"), still);
        assert!(!still.is_told_apart() && strays.is_told_apart());
        assert!((1.2..1.23).contains(&lowest) && (1.84..=1.875).contains(&highest));
        assert!((-7.0..-6.8).contains(&quietest) && (0.8..=1.0).contains(&loudest));
    }

    #[test]
    fn a_moment_of_several_that_go_round_is_in_the_one_whose_turn_it_is() {
        let steps = Sound {
            file: "a.ogg\nmissing.ogg\nb.ogg".to_owned(),
            loops: true,
            pitch: 2.0,
            turn: 4,
            ..Sound::default()
        };
        let lasts = |file: &str| match file {
            "a.ogg" => Some(2.0),
            "b.ogg" => Some(6.0),
            _ => None,
        };

        let at = |seconds: f64| steps.come_to("steps", seconds, lasts).expect("a moment");
        let [first, next] = [at(0.0), at(3.999)];
        let after_a_round = at(4.5);

        assert_eq!(first.turn, 4);
        assert_eq!(next.turn, 5);
        assert_ne!(first.sound.file, next.sound.file);
        assert!(!first.sound.loops);
        assert_eq!(after_a_round.turn, 6);
        assert_eq!(after_a_round.sound.file, first.sound.file);
        assert!((after_a_round.seconds - 0.5).abs() < 1e-9);
        assert!(steps.come_to("steps", 0.0, |_| None).is_none());
    }

    #[test]
    fn each_set_of_files_that_is_played_has_a_count_of_its_own() {
        let mut played = Played::default();

        let turns: Vec<u32> = ["a\nb", "c", "a\nb", "a\nb", "c"]
            .map(|files| played.takes_a_turn(files))
            .into();
        let mut again = Played::of(
            played
                .counted()
                .map(|(files, turns)| (files.to_owned(), turns)),
        );

        assert_eq!(turns, [0, 0, 1, 2, 1]);
        assert_eq!(again.takes_a_turn("a\nb"), 3);
    }
}
