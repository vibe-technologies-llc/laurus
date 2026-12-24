use std::collections::BTreeMap;

use bevy_ecs::{
    entity::{Entity, EntityHashMap},
    world::World,
};
use glam::{DQuat, DVec3};
use laurus_physics::{Laid, Limbs, limbs_lie_as};
use laurus_scene::{Id, Known, Packs, Unpacked};

use crate::{
    net::{
        moves::{Garbled, ROOM, metres_read, metres_told},
        timeline::{Moment, Timeline},
    },
    ragdolls::Ragdoll,
};

pub const MOST_LIMBS: usize = 64;

const FARTHEST: f64 = 1.0e7;
const PARTS_OF_A_METRE: f64 = 1024.0;
const FARTHEST_FROM_THE_HIPS: f64 = 31.0;
const PARTS_OF_A_TURN: f64 = 46_340.0;
const LARGEST_OF_THREE: f64 = 1.0001;
const METRES_THAT_ARE_SEEN: f64 = 2e-3;
const RADIANS_THAT_ARE_SEEN: f64 = 5e-3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lies {
    pub at: DVec3,
    pub turned: DQuat,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LiesLimp {
    pub number: u32,
    pub limbs: Vec<Lies>,
}

fn turn_packed(turned: DQuat, into: &mut Vec<u8>) {
    let four = turned.to_array();
    let largest = (0..4).fold(0, |largest, index| {
        if four[index].abs() > four[largest].abs() {
            index
        } else {
            largest
        }
    });

    let sign = four[largest].signum();

    into.push(largest as u8);

    for index in (0..4).filter(|index| *index != largest) {
        let part = (four[index] * sign * PARTS_OF_A_TURN).round() as i16;

        into.extend_from_slice(&part.to_le_bytes());
    }
}

fn turn_unpacked(bytes: &mut Unpacked<'_>) -> Result<DQuat, Garbled> {
    let largest = bytes.byte()?;
    let mut four = [0.0; 4];
    let mut of_three = 0.0;

    if largest > 3 {
        return Err(Garbled::Flags(largest));
    }

    for index in (0..4).filter(|index| *index != usize::from(largest)) {
        let part = f64::from(bytes.short()? as i16) / PARTS_OF_A_TURN;

        four[index] = part;
        of_three += part * part;
    }

    if of_three > LARGEST_OF_THREE {
        return Err(Garbled::NoTurn);
    }

    four[usize::from(largest)] = (1.0 - of_three).max(0.0).sqrt();

    Ok(DQuat::from_array(four).normalize())
}

impl LiesLimp {
    fn packed(&self) -> Option<Vec<u8>> {
        let hips = self.limbs.first()?.at;
        let is_told = self.limbs.len() <= MOST_LIMBS
            && self
                .limbs
                .iter()
                .all(|limb| (limb.at - hips).abs().max_element() < FARTHEST_FROM_THE_HIPS);

        if !is_told {
            return None;
        }

        let mut bytes = Vec::with_capacity(16 + self.limbs.len() * 13);

        bytes.pack_count(self.number.into());
        bytes.push(self.limbs.len() as u8);

        for along in hips.to_array() {
            metres_told(along, &mut bytes);
        }

        for (index, limb) in self.limbs.iter().enumerate() {
            if index > 0 {
                for along in (limb.at - hips).to_array() {
                    let part = (along * PARTS_OF_A_METRE).round() as i16;

                    bytes.extend_from_slice(&part.to_le_bytes());
                }
            }

            turn_packed(limb.turned, &mut bytes);
        }

        Some(bytes)
    }

    fn unpacked(bytes: &mut Unpacked<'_>) -> Result<Self, Garbled> {
        let number = bytes.small_count()?;
        let count = usize::from(bytes.byte()?);

        if count == 0 || count > MOST_LIMBS {
            return Err(Garbled::NoSuchLimbs(count));
        }

        let mut hips = DVec3::ZERO;
        let mut limbs = Vec::with_capacity(count);

        for along in hips.as_mut() {
            *along = metres_read(bytes, FARTHEST)?;
        }

        for index in 0..count {
            let mut at = hips;

            if index > 0 {
                for along in at.as_mut() {
                    *along += f64::from(bytes.short()? as i16) / PARTS_OF_A_METRE;
                }
            }

            limbs.push(Lies {
                at,
                turned: turn_unpacked(bytes)?,
            });
        }

        Ok(Self { number, limbs })
    }
}

pub fn limbs_written(at: u32, all: &[LiesLimp]) -> Vec<Vec<u8>> {
    let mut begun = Vec::new();

    begun.pack_count(at.into());

    let mut messages = Vec::new();
    let mut message = begun.clone();

    for packed in all.iter().filter_map(LiesLimp::packed) {
        if message.len() + packed.len() > ROOM && message.len() > begun.len() {
            messages.push(std::mem::replace(&mut message, begun.clone()));
        }

        if message.len() + packed.len() <= ROOM {
            message.extend_from_slice(&packed);
        }
    }

    if message.len() > begun.len() {
        messages.push(message);
    }

    messages
}

pub fn limbs_read(bytes: &[u8]) -> Result<(u32, Vec<LiesLimp>), Garbled> {
    if bytes.len() > ROOM {
        return Err(Garbled::TooLong { bytes: bytes.len() });
    }

    let mut bytes = Unpacked(bytes);
    let mut all = Vec::new();

    let at = bytes.small_count()?;

    while !bytes.is_over() {
        all.push(LiesLimp::unpacked(&mut bytes)?);
    }

    Ok((at, all))
}

#[derive(Default)]
pub struct LimbsToldTo(EntityHashMap<ToldLimp>);

struct ToldLimp {
    limbs: Vec<Lies>,
    strays: bool,
}

#[derive(Default)]
pub struct LimbsToTell {
    pub falling: Vec<LiesLimp>,
    pub resting: Vec<LiesLimp>,
}

pub fn who_lies_limp(world: &mut World) -> Vec<(Entity, Vec<Lies>)> {
    let mut limp = world.query::<(Entity, &Limbs)>();

    limp.iter(world)
        .filter(|(_, limbs)| limbs.has_stepped())
        .map(|(entity, limbs)| {
            let limbs = limbs
                .is
                .iter()
                .map(|laid| Lies {
                    at: laid.at,
                    turned: laid.turned,
                })
                .collect();

            (entity, limbs)
        })
        .collect()
}

fn is_seen_to_move(before: &[Lies], now: &[Lies]) -> bool {
    before.len() != now.len()
        || before.iter().zip(now).any(|(before, now)| {
            before.at.distance(now.at) > METRES_THAT_ARE_SEEN
                || before.turned.angle_between(now.turned) > RADIANS_THAT_ARE_SEEN
        })
}

impl LimbsToldTo {
    pub fn tells(
        &mut self,
        limp: &[(Entity, Vec<Lies>)],
        number_told: impl Fn(Entity) -> Option<u32>,
    ) -> LimbsToTell {
        let mut to_tell = LimbsToTell::default();

        self.0
            .retain(|entity, _| limp.iter().any(|(limp, _)| limp == entity));

        for (entity, limbs) in limp {
            let Some(number) = number_told(*entity) else {
                self.0.remove(entity);

                continue;
            };

            let told = self.0.get(entity);
            let moves = told.is_none_or(|told| is_seen_to_move(&told.limbs, limbs));
            let rests = !moves && told.is_some_and(|told| told.strays);
            let one = || LiesLimp {
                number,
                limbs: limbs.clone(),
            };

            if moves {
                to_tell.falling.push(one());
            } else if rests {
                to_tell.resting.push(one());
            } else {
                continue;
            }

            self.0.insert(
                *entity,
                ToldLimp {
                    limbs: limbs.clone(),
                    strays: moves,
                },
            );
        }

        to_tell
    }
}

#[derive(Clone)]
struct Sample {
    at: f64,
    limbs: Vec<Lies>,
}

struct Falls {
    told: Timeline<Sample>,
    is_seen_to: bool,
}

#[derive(Default)]
pub struct Lying(BTreeMap<Id, Falls>);

fn lies_here(world: &World, entity: Entity) -> Option<Vec<Lies>> {
    let limbs = world.get::<Limbs>(entity)?;

    limbs.has_stepped().then(|| {
        limbs
            .is
            .iter()
            .map(|laid| Lies {
                at: laid.at,
                turned: laid.turned,
            })
            .collect()
    })
}

impl Moment for Sample {
    fn at(&self) -> f64 {
        self.at
    }

    fn moved_to(self, at: f64) -> Self {
        Self { at, ..self }
    }

    fn toward(&self, to: &Self, at: f64) -> Self {
        let share = (at - self.at) / (to.at - self.at);

        if to.limbs.len() != self.limbs.len() {
            return self.clone();
        }

        Self {
            at,
            limbs: self
                .limbs
                .iter()
                .zip(&to.limbs)
                .map(|(from, to)| Lies {
                    at: from.at.lerp(to.at, share),
                    turned: from.turned.slerp(to.turned, share).normalize(),
                })
                .collect(),
        }
    }
}

impl Lying {
    pub fn hears(&mut self, at: f64, shown: f64, id: &Id, limbs: Vec<Lies>, rests: bool) {
        let told = Sample { at, limbs };

        match self.0.get_mut(id) {
            Some(falls) => falls.told.goes_on(told, rests, shown),

            None => {
                self.0.insert(
                    id.clone(),
                    Falls {
                        told: Timeline::beginning(told, rests),
                        is_seen_to: false,
                    },
                );
            }
        }
    }

    pub fn is_shown(&mut self, world: &mut World, at: f64) {
        self.0.retain(|id, falls| {
            let Some(entity) = world.resource::<Known>().entity(id) else {
                return false;
            };
            let here = lies_here(world, entity);
            let begins = here.is_some() && !falls.is_seen_to;

            falls.is_seen_to = here.is_some();

            if begins && let Some(limbs) = here {
                falls.told.is_led_there_from(Sample { at, limbs });
            }

            if falls.is_seen_to
                && let Some(Sample { limbs, .. }) = falls.told.shown(at)
            {
                let limbs: Vec<Laid> = limbs
                    .iter()
                    .map(|limb| Laid::still(limb.at, limb.turned))
                    .collect();

                limbs_lie_as(world, entity, &limbs);
            }

            let rises = world
                .get::<Ragdoll>(entity)
                .is_none_or(|ragdoll| !ragdoll.is_limp);

            !(rises && falls.told.has_run_out(at))
        });
    }
}

#[cfg(test)]
mod tests {
    use bevy_ecs::entity::Entity;
    use glam::{DQuat, DVec3};
    use laurus_scene::{Packs, Unpacking};

    use super::{Lies, LiesLimp, LimbsToldTo, MOST_LIMBS, limbs_read, limbs_written};
    use crate::net::moves::{Garbled, ROOM};

    fn fallen(number: u32, limbs: usize) -> LiesLimp {
        LiesLimp {
            number,
            limbs: (0..limbs)
                .map(|index| {
                    let along = index as f64;

                    Lies {
                        at: DVec3::new(1000.0 + along * 0.1, 0.3, -40.0 - along * 0.2),
                        turned: DQuat::from_rotation_y(along) * DQuat::from_rotation_x(-along),
                    }
                })
                .collect(),
        }
    }

    #[test]
    fn how_figures_lie_is_read_back_within_a_millimetre_in_messages_that_each_pass_whole() {
        let all: Vec<LiesLimp> = (1..=6).map(|number| fallen(number, 16)).collect();

        let messages = limbs_written(5000, &all);
        let read: Vec<LiesLimp> = messages
            .iter()
            .flat_map(|message| {
                let (at, all) = limbs_read(message).expect("what was written");

                assert!(message.len() <= ROOM);
                assert_eq!(at, 5000);
                all
            })
            .collect();

        assert!(messages.len() > 1);
        assert_eq!(read.len(), all.len());

        for (read, one) in read.iter().zip(&all) {
            assert_eq!(read.number, one.number);

            for (read, limb) in read.limbs.iter().zip(&one.limbs) {
                assert!(read.at.distance(limb.at) < 2e-3);
                assert!(read.turned.angle_between(limb.turned) < 2e-3);
            }
        }
    }

    #[test]
    fn broken_limbs_are_refused_for_what_is_wrong_with_them() {
        let written = limbs_written(1, &[fallen(1, 2)]).remove(0);
        let with = |at: usize, byte: u8| {
            let mut bytes = written.clone();

            bytes[at] = byte;
            limbs_read(&bytes)
        };
        let short = limbs_read(&written[..written.len() - 1]);
        let mut twisted = Vec::new();

        twisted.pack_count(1);
        twisted.pack_count(1);
        twisted.push(1);
        twisted.extend_from_slice(&[0, 0, 0, 0, 255, 127, 255, 127, 255, 127]);

        assert!(matches!(short, Err(Garbled::Unpacking(Unpacking::Short))));
        assert_eq!(with(2, 0), Err(Garbled::NoSuchLimbs(0)));
        assert_eq!(with(2, 200), Err(Garbled::NoSuchLimbs(200)));
        assert_eq!(limbs_read(&twisted), Err(Garbled::NoTurn));
        assert!(limbs_written(1, &[fallen(1, MOST_LIMBS + 1)]).is_empty());
    }

    #[test]
    fn a_figure_that_lies_still_is_said_to_rest_once_and_then_no_more() {
        let figure = Entity::from_raw_u32(7).expect("an entity");
        let mut told = LimbsToldTo::default();

        let mut tells = |limbs: usize, is_known: bool| {
            let to_tell = told.tells(&[(figure, fallen(1, limbs).limbs)], |_| {
                is_known.then_some(1)
            });

            [to_tell.falling.len(), to_tell.resting.len()]
        };

        assert_eq!(tells(3, false), [0, 0]);
        assert_eq!(tells(3, true), [1, 0]);
        assert_eq!(tells(4, true), [1, 0]);
        assert_eq!(tells(4, true), [0, 1]);
        assert_eq!(tells(4, true), [0, 0]);
        assert_eq!(tells(4, false), [0, 0]);
        assert_eq!(tells(4, true), [1, 0]);
    }
}
