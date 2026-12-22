use std::collections::{BTreeMap, BTreeSet, VecDeque};

use bevy_ecs::{
    entity::{Entity, EntityHashMap},
    resource::Resource,
};
use laurus_scene::{Id, LONGEST_CUTSCENE, Packs, Unpacked};

use crate::{
    cutscenes::{Covers, How, IsOver, Rolls, Voices},
    game::pace_within_bounds,
    net::moves::{Garbled, ROOM},
};

const SECONDS_IT_IS_TOLD_ANEW_PAST: f64 = 0.05;
const MOST_ROLLS_IN_A_MESSAGE: usize = 32;
const MOST_KEPT_OF_ONE: usize = 8;

const GOES_ON: u8 = 0;
const ENDED: u8 = 1;
const SKIPPED: u8 = 2;
const STOPPED: u8 = 3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Goes {
    On {
        seconds: f64,
        pace: f32,
        voices: Voices,
    },
    Over(How),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Roll {
    pub number: u32,
    pub roll: u32,
    pub goes: Goes,
}

impl Roll {
    fn packed(&self, into: &mut Vec<u8>) {
        into.pack_count(self.number.into());
        into.pack_count(self.roll.into());

        match self.goes {
            Goes::On {
                seconds,
                pace,
                voices,
            } => {
                into.push(GOES_ON);
                into.extend_from_slice(&seconds.to_le_bytes());
                into.extend_from_slice(&pace.to_le_bytes());
                into.extend_from_slice(&[voices.asked, voices.of]);
            }

            Goes::Over(how) => into.push(match how {
                How::Ended => ENDED,
                How::Skipped => SKIPPED,
                How::Stopped => STOPPED,
            }),
        }
    }

    fn unpacked(bytes: &mut Unpacked<'_>) -> Result<Self, Garbled> {
        let number = bytes.small_count()?;
        let roll = bytes.small_count()?;

        let goes = match bytes.byte()? {
            GOES_ON => {
                let seconds = bytes.double()?;
                let pace = bytes.single()?;
                let voices = Voices {
                    asked: bytes.byte()?,
                    of: bytes.byte()?,
                };

                if !(0.0..=LONGEST_CUTSCENE).contains(&seconds)
                    || pace.to_bits() != pace_within_bounds(pace).to_bits()
                {
                    return Err(Garbled::TooFar);
                }

                Goes::On {
                    seconds,
                    pace,
                    voices,
                }
            }

            ENDED => Goes::Over(How::Ended),
            SKIPPED => Goes::Over(How::Skipped),
            STOPPED => Goes::Over(How::Stopped),
            other => return Err(Garbled::Flags(other)),
        };

        Ok(Self { number, roll, goes })
    }
}

pub fn rolls_written(at: u32, rolls: &[Roll]) -> Vec<u8> {
    let mut bytes = Vec::new();

    bytes.pack_count(at.into());

    for roll in rolls {
        roll.packed(&mut bytes);
    }

    bytes
}

pub fn rolls_read(bytes: &[u8]) -> Result<(u32, Vec<Roll>), Garbled> {
    if bytes.len() > ROOM {
        return Err(Garbled::TooLong { bytes: bytes.len() });
    }

    let mut bytes = Unpacked(bytes);
    let mut rolls = Vec::new();

    let at = bytes.small_count()?;

    while !bytes.is_over() {
        rolls.push(Roll::unpacked(&mut bytes)?);
    }

    Ok((at, rolls))
}

#[derive(Clone, Copy, Debug)]
struct Told {
    at: u32,
    it: Roll,
}

#[derive(Default)]
pub struct RollsToldTo(EntityHashMap<Told>);

fn seconds_after(seconds: f64, pace: f32, milliseconds: f64) -> f64 {
    seconds + milliseconds / 1000.0 * f64::from(pace)
}

impl Told {
    fn still_holds(&self, at: u32, now: &Roll) -> bool {
        let (
            Goes::On {
                seconds,
                pace,
                voices,
            },
            Goes::On {
                seconds: seconds_now,
                pace: pace_now,
                voices: voices_now,
            },
        ) = (self.it.goes, now.goes)
        else {
            return self.it == *now;
        };
        let since = f64::from(at.saturating_sub(self.at));

        let strays = (seconds_after(seconds, pace, since) - seconds_now).abs();

        (self.it.number, self.it.roll) == (now.number, now.roll)
            && pace.to_bits() == pace_now.to_bits()
            && voices == voices_now
            && strays <= SECONDS_IT_IS_TOLD_ANEW_PAST
    }
}

impl RollsToldTo {
    pub fn to_tell(
        &self,
        at: u32,
        rolls: &Rolls,
        number_told: impl Fn(Entity) -> Option<u32>,
    ) -> Vec<(Entity, Roll)> {
        let over = self.0.iter().filter_map(|(entity, told)| {
            let goes_on = rolls
                .going
                .iter()
                .any(|going| going.cutscene == *entity && going.roll == told.it.roll);

            if goes_on || matches!(told.it.goes, Goes::Over(_)) {
                return None;
            }

            let how = rolls
                .over
                .get(entity)
                .filter(|over| over.roll == told.it.roll)
                .map_or(How::Stopped, |IsOver { how, .. }| *how);

            Some((
                *entity,
                Roll {
                    goes: Goes::Over(how),
                    ..told.it
                },
            ))
        });
        let going = rolls.going.iter().filter_map(|going| {
            let now = Roll {
                number: number_told(going.cutscene)?,
                roll: going.roll,
                goes: Goes::On {
                    seconds: going.seconds,
                    pace: rolls.pace,
                    voices: going.voices,
                },
            };
            let is_as_told = self
                .0
                .get(&going.cutscene)
                .is_some_and(|told| told.still_holds(at, &now));

            (!is_as_told).then_some((going.cutscene, now))
        });

        over.chain(going).take(MOST_ROLLS_IN_A_MESSAGE).collect()
    }

    pub fn were_told(&mut self, at: u32, told: Vec<(Entity, Roll)>) {
        for (entity, it) in told {
            self.0.insert(entity, Told { at, it });
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    at: f64,
    seconds: f64,
    pace: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Followed {
    pub roll: u32,
    pub line: Line,
    pub voices: Voices,
    pub over: Option<(f64, How)>,
    pub is_done: bool,
}

#[derive(Default, Resource)]
pub struct ToldRolls {
    pub shown: f64,
    pub is_told_the_world: bool,
    pub all: BTreeMap<Id, VecDeque<Followed>>,
    pub covers: Covers,
    pub let_go: BTreeSet<Id>,
    pub lets_go_of_the_whole: bool,
}

impl Line {
    pub const fn pace(self) -> f32 {
        self.pace
    }

    pub fn seconds_at(self, shown: f64) -> f64 {
        seconds_after(self.seconds, self.pace, shown - self.at)
    }
}

impl ToldRolls {
    pub fn hears(&mut self, at: f64, id: &Id, told: &Roll) {
        let known = self.all.get_mut(id).and_then(|all| all.back_mut());

        match (told.goes, known) {
            (Goes::Over(how), Some(known)) if known.roll == told.roll => {
                known.over = known.over.or(Some((at, how)));
            }

            (Goes::Over(_), _) => {}

            (
                Goes::On {
                    seconds,
                    pace,
                    voices,
                },
                known,
            ) => {
                let line = Line { at, seconds, pace };

                match known {
                    Some(known) if known.roll == told.roll => {
                        known.line = line;
                        known.voices = voices;
                    }

                    Some(known) if known.roll > told.roll => {}

                    _ => {
                        let all = self.all.entry(id.clone()).or_default();

                        all.push_back(Followed {
                            roll: told.roll,
                            line,
                            voices,
                            over: None,
                            is_done: false,
                        });

                        while all.len() > MOST_KEPT_OF_ONE {
                            all.pop_front();
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy_ecs::entity::Entity;
    use laurus_scene::Unpacking;

    use super::{Goes, Roll, RollsToldTo, rolls_read, rolls_written};
    use crate::{
        cutscenes::{Going, How, IsOver, Rolls, Voices},
        net::moves::{Garbled, ROOM},
    };

    fn going(seconds: f64, asked: u8) -> Going {
        Going {
            cutscene: Entity::from_raw_u32(3).expect("an entity"),
            roll: 7,
            seconds,
            voices: Voices { asked, of: 2 },
        }
    }

    fn rolls(going: impl IntoIterator<Item = Going>, pace: f32) -> Rolls {
        Rolls {
            going: going.into_iter().collect(),
            pace,
            ..Rolls::default()
        }
    }

    fn told(to: &mut RollsToldTo, at: u32, rolls: &Rolls) -> Vec<Goes> {
        let told = to.to_tell(at, rolls, |_| Some(1));
        let goes = told.iter().map(|(_, roll)| roll.goes).collect();

        to.were_told(at, told);
        goes
    }

    #[test]
    fn a_cutscene_is_told_as_it_begins_strays_or_is_asked_to_be_skipped_and_as_it_is_over() {
        let mut to = RollsToldTo::default();

        assert_eq!(told(&mut to, 1000, &rolls([going(0.0, 0)], 1.0)).len(), 1);
        assert_eq!(told(&mut to, 3000, &rolls([going(2.04, 0)], 1.0)).len(), 0);
        assert_eq!(told(&mut to, 3000, &rolls([going(2.06, 0)], 1.0)).len(), 1);
        assert_eq!(told(&mut to, 3050, &rolls([going(2.11, 0)], 0.0)).len(), 1);
        assert_eq!(told(&mut to, 9000, &rolls([going(2.11, 0)], 0.0)).len(), 0);
        assert_eq!(told(&mut to, 9000, &rolls([going(2.11, 1)], 0.0)).len(), 1);

        let mut is_over = rolls([], 1.0);

        is_over.over.insert(
            going(0.0, 0).cutscene,
            IsOver {
                roll: 7,
                how: How::Skipped,
            },
        );

        assert_eq!(told(&mut to, 9050, &is_over), [Goes::Over(How::Skipped)]);
        assert_eq!(told(&mut to, 9100, &is_over).len(), 0);
    }

    #[test]
    fn broken_words_of_what_rolls_are_refused_for_what_is_wrong_with_them() {
        let roll = |seconds, pace| Roll {
            number: 1,
            roll: 1,
            goes: Goes::On {
                seconds,
                pace,
                voices: Voices::default(),
            },
        };
        let read = |roll| rolls_read(&rolls_written(5, &[roll]));

        assert_eq!(read(roll(4.5, 1.0)), Ok((5, vec![roll(4.5, 1.0)])));
        assert_eq!(read(roll(-0.5, 1.0)), Err(Garbled::TooFar));
        assert_eq!(read(roll(1.0, -1.0)), Err(Garbled::TooFar));
        assert_eq!(
            read(roll(1.0, f32::NAN)),
            Err(Garbled::Unpacking(Unpacking::NotFinite))
        );
        assert_eq!(rolls_read(&[5, 1, 1, 4]), Err(Garbled::Flags(4)));
        assert_eq!(
            rolls_read(&[0; ROOM + 1]),
            Err(Garbled::TooLong { bytes: ROOM + 1 })
        );
    }
}
