use std::{
    collections::{BTreeMap, VecDeque},
    time::Duration,
};

use bevy_ecs::{
    entity::{Entity, EntityHashMap, EntityHashSet},
    query::With,
    world::World,
};
use laurus_physics::{Boat, Driving, seems_driven};
use laurus_scene::{Id, Packs, Standing, Unpacked};

use crate::{
    driving::{IsDriven, standing},
    net::{
        following::ToldLoose,
        moves::{Garbled, ROOM, flag},
    },
};

const TURNS_A_MINUTE_IN_A_PART: f32 = 8.0;
const PARTS_OF_A_LEVER: f32 = 127.0;
const MOST_KEPT: usize = 32;

const HOLDS_THE_HANDBRAKE: u8 = 1;
const BRAKES: u8 = 1 << 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Driven {
    pub number: u32,
    pub runs: Runs,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Runs {
    gear: i8,
    rpm: u16,
    throttle: i8,
    steered: i8,
    handbrake: bool,
    brakes: bool,
}

impl Runs {
    pub fn of(driving: &Driving) -> Self {
        let lever = |by: f32| (by.clamp(-1.0, 1.0) * PARTS_OF_A_LEVER).round() as i8;

        Self {
            gear: driving.gear.clamp(i8::MIN.into(), i8::MAX.into()) as i8,
            rpm: (driving.rpm.max(0.0) / TURNS_A_MINUTE_IN_A_PART).round() as u16,
            throttle: lever(driving.throttle),
            steered: lever(driving.steered() as f32),
            handbrake: driving.handbrake,
            brakes: driving.brake > 0.0,
        }
    }

    fn driving(self) -> Driving {
        let lever = |by: i8| (f32::from(by) / PARTS_OF_A_LEVER).clamp(-1.0, 1.0);
        let steered = lever(self.steered);

        let mut driving = Driving::resumed(
            self.gear.into(),
            f32::from(self.rpm) * TURNS_A_MINUTE_IN_A_PART,
            steered.into(),
        );

        driving.throttle = lever(self.throttle);
        driving.steer = steered;
        driving.brake = f32::from(u8::from(self.brakes));
        driving.handbrake = self.handbrake;
        driving
    }
}

impl Driven {
    fn packed(&self, into: &mut Vec<u8>) {
        let Runs {
            gear,
            rpm,
            throttle,
            steered,
            handbrake,
            brakes,
        } = self.runs;

        into.pack_count(self.number.into());
        into.push(flag(HOLDS_THE_HANDBRAKE, handbrake) | flag(BRAKES, brakes));
        into.extend_from_slice(&[gear as u8, throttle as u8, steered as u8]);
        into.extend_from_slice(&rpm.to_le_bytes());
    }

    fn unpacked(bytes: &mut Unpacked<'_>) -> Result<Self, Garbled> {
        let number = bytes.small_count()?;
        let flags = bytes.byte()?;

        if flags & !(HOLDS_THE_HANDBRAKE | BRAKES) != 0 {
            return Err(Garbled::Flags(flags));
        }

        Ok(Self {
            number,
            runs: Runs {
                handbrake: flags & HOLDS_THE_HANDBRAKE != 0,
                brakes: flags & BRAKES != 0,
                gear: bytes.byte()? as i8,
                throttle: bytes.byte()? as i8,
                steered: bytes.byte()? as i8,
                rpm: bytes.short()?,
            },
        })
    }
}

pub fn driven_written(at: u32, all: &[Driven]) -> Vec<Vec<u8>> {
    let mut begun = Vec::new();

    begun.pack_count(at.into());

    let mut messages = Vec::new();
    let mut message = begun.clone();

    for one in all {
        let mut packed = Vec::new();

        one.packed(&mut packed);

        if message.len() + packed.len() > ROOM {
            messages.push(std::mem::replace(&mut message, begun.clone()));
        }

        message.extend_from_slice(&packed);
    }

    if message.len() > begun.len() {
        messages.push(message);
    }

    messages
}

pub fn driven_read(bytes: &[u8]) -> Result<(u32, Vec<Driven>), Garbled> {
    if bytes.len() > ROOM {
        return Err(Garbled::TooLong { bytes: bytes.len() });
    }

    let mut bytes = Unpacked(bytes);
    let mut all = Vec::new();

    let at = bytes.small_count()?;

    while !bytes.is_over() {
        all.push(Driven::unpacked(&mut bytes)?);
    }

    Ok((at, all))
}

#[derive(Clone, Copy)]
struct Told {
    runs: Runs,
    strays: bool,
}

#[derive(Default)]
pub struct DrivenToldTo(EntityHashMap<Told>);

#[derive(Default)]
pub struct DrivenToTell {
    pub changing: Vec<Driven>,
    pub settled: Vec<Driven>,
}

pub fn what_is_driven(world: &mut World) -> Vec<(Entity, Runs)> {
    let mut driven = world.query_filtered::<(Entity, &Driving), IsDriven>();

    driven
        .iter(world)
        .map(|(entity, driving)| (entity, Runs::of(driving)))
        .collect()
}

impl DrivenToldTo {
    pub fn tells(
        &mut self,
        driven: &[(Entity, Runs)],
        number_told: impl Fn(Entity) -> Option<u32>,
    ) -> DrivenToTell {
        let mut to_tell = DrivenToTell::default();
        let before = std::mem::take(&mut self.0);

        for (entity, runs) in driven {
            let Some(number) = number_told(*entity) else {
                continue;
            };

            let told = before.get(entity).copied().unwrap_or(Told {
                runs: Runs::default(),
                strays: false,
            });
            let changes = told.runs != *runs;
            let one = Driven {
                number,
                runs: *runs,
            };

            if changes {
                to_tell.changing.push(one);
            } else if told.strays {
                to_tell.settled.push(one);
            }

            self.0.insert(
                *entity,
                Told {
                    runs: *runs,
                    strays: changes,
                },
            );
        }

        to_tell
    }
}

#[derive(Default)]
pub struct Seeming {
    told: BTreeMap<Id, VecDeque<(f64, Runs)>>,
    stood: EntityHashMap<Standing>,
}

impl Seeming {
    pub fn hears(&mut self, at: f64, id: &Id, one: Driven) {
        let told = self.told.entry(id.clone()).or_default();

        if told.back().is_some_and(|(last, _)| *last >= at) {
            return;
        }

        told.push_back((at, one.runs));

        while told.len() > MOST_KEPT {
            told.pop_front();
        }
    }

    fn runs(&mut self, id: &Id, at: f64) -> Runs {
        let Some(told) = self.told.get_mut(id) else {
            return Runs::default();
        };

        while told.get(1).is_some_and(|(next, _)| *next <= at) {
            told.pop_front();
        }

        told.front()
            .filter(|(since, _)| *since <= at)
            .map(|(_, runs)| *runs)
            .unwrap_or_default()
    }

    pub fn is_shown(&mut self, world: &mut World, at: f64, passed: Duration, led: &EntityHashSet) {
        let mut driven = world.query_filtered::<(Entity, &Id), (With<ToldLoose>, IsDriven)>();

        let driven: Vec<(Entity, Id)> = driven
            .iter(world)
            .map(|(entity, id)| (entity, id.clone()))
            .collect();

        self.told
            .retain(|id, _| driven.iter().any(|(_, known)| known == id));
        self.stood
            .retain(|entity, _| driven.iter().any(|(known, _)| known == entity));

        for (entity, id) in driven {
            let is = standing(world, entity);
            let before = self.stood.insert(entity, is).unwrap_or(is);

            if led.contains(&entity) {
                continue;
            }

            let runs = self.runs(&id, at);
            let was = world
                .get::<Driving>(entity)
                .map_or_else(Runs::default, Runs::of);
            let turns_a_screw = world.get::<Boat>(entity).is_some() && runs.rpm > 0;

            if before != is || was != runs || turns_a_screw {
                seems_driven(world, entity, runs.driving(), &before, passed.as_secs_f64());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy_ecs::entity::Entity;
    use laurus_physics::Driving;
    use laurus_scene::Unpacking;

    use super::{Driven, DrivenToldTo, Runs, driven_read, driven_written};
    use crate::net::moves::{Garbled, ROOM};

    fn turning(rpm: f32) -> Runs {
        let mut driving = Driving::resumed(-1, rpm, -0.5);

        driving.throttle = 1.0;
        driving.handbrake = true;

        Runs::of(&driving)
    }

    #[test]
    fn how_others_drive_is_read_back_near_to_what_it_was_in_messages_that_each_pass_whole() {
        let all: Vec<Driven> = (0..400)
            .map(|number| Driven {
                number,
                runs: turning(3000.0 + number as f32),
            })
            .collect();

        let messages = driven_written(5000, &all);
        let read: Vec<Driven> = messages
            .iter()
            .flat_map(|message| {
                let (at, all) = driven_read(message).expect("what was written");

                assert!(message.len() <= ROOM);
                assert_eq!(at, 5000);
                all
            })
            .collect();
        let driving = read[0].runs.driving();

        assert!(messages.len() > 1);
        assert_eq!(read, all);
        assert_eq!((driving.gear, driving.throttle), (-1, 1.0));
        assert!((driving.rpm - 3000.0).abs() < 8.0 && driving.handbrake);
        assert!((driving.steered() + 0.5).abs() < 0.005);
    }

    #[test]
    fn broken_words_of_how_others_drive_are_refused_for_what_is_wrong_with_them() {
        let short = driven_read(&[1, 1, 0, 0]);

        assert_eq!(short, Err(Garbled::Unpacking(Unpacking::Short)));
        assert_eq!(
            driven_read(&[1, 1, 4, 0, 0, 0, 0, 0]),
            Err(Garbled::Flags(4))
        );
        assert_eq!(
            driven_read(&[0; ROOM + 1]),
            Err(Garbled::TooLong { bytes: ROOM + 1 })
        );
    }

    #[test]
    fn what_runs_on_the_same_is_told_once_more_and_then_no_longer() {
        let car = Entity::from_raw_u32(7).expect("an entity");
        let mut told = DrivenToldTo::default();

        let mut tells = |runs: Runs, is_known: bool| {
            let to_tell = told.tells(&[(car, runs)], |_| is_known.then_some(1));

            [to_tell.changing.len(), to_tell.settled.len()]
        };

        assert_eq!(tells(Runs::default(), true), [0, 0]);
        assert_eq!(tells(turning(900.0), true), [1, 0]);
        assert_eq!(tells(turning(1900.0), true), [1, 0]);
        assert_eq!(tells(turning(1900.0), true), [0, 1]);
        assert_eq!(tells(turning(1900.0), true), [0, 0]);
        assert_eq!(tells(turning(1900.0), false), [0, 0]);
        assert_eq!(tells(turning(1900.0), true), [1, 0]);
    }
}
