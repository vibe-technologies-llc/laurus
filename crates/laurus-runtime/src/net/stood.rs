use bevy_ecs::{entity::Entity, world::World};
use glam::{DVec3, Vec3};
use laurus_physics::{Body, Driving, Moving, Spinning, Underway, Walker, Walking, underway};
use laurus_scene::{Packs, Place, Unpacked};

use crate::{
    driving::seat_of,
    net::moves::{
        Bearing, FARTHEST, Garbled, Gone, LONGEST_ROPE, ROOM, Roped, doing_read, doing_told, flag,
    },
};

pub const MOST_WHEELS: usize = 32;

const FASTEST: f32 = 1.0e4;
const FASTEST_ENGINE: f32 = 1.0e6;
const LONGEST_SHIFT: f32 = 100.0;
const FARTHEST_A_WHEEL_SINKS: f32 = 1.0e3;
const LARGEST_SCALE: f32 = 1.0e7;

const WALKS: u8 = 1;
const IS_LOW: u8 = 1 << 1;
const SITS: u8 = 1 << 2;
const GOES: u8 = 1 << 3;
const DRIVES: u8 = 1 << 4;
const IS_ON_A_ROPE: u8 = 1 << 5;
const EVERY_FLAG: u8 = WALKS | IS_LOW | SITS | GOES | DRIVES | IS_ON_A_ROPE;

#[derive(Clone, Debug, PartialEq)]
pub struct Stood {
    pub number: u32,
    pub place: Place,
    pub walks: Option<Gone>,
    pub is_low: bool,
    pub sits_in: Option<u32>,
    pub goes: Option<Goes>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Goes {
    pub velocity: Vec3,
    pub spin: Vec3,
    pub drives: Option<Rolls>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Rolls {
    pub gear: i8,
    pub rpm: f32,
    pub shifts_for: f32,
    pub steered: f32,
    pub wheels: Vec<[f32; 2]>,
}

fn within(bytes: &mut Unpacked<'_>, most: f32) -> Result<f32, Garbled> {
    let single = bytes.single()?;

    if single.abs() > most {
        Err(Garbled::TooFar)
    } else {
        Ok(single)
    }
}

fn three_within(bytes: &mut Unpacked<'_>, most: f32) -> Result<Vec3, Garbled> {
    let mut three = Vec3::ZERO;

    for along in three.as_mut() {
        *along = within(bytes, most)?;
    }

    Ok(three)
}

fn held_read(bytes: &mut Unpacked<'_>) -> Result<(Bearing, Roped), Garbled> {
    let wall = Bearing::unpacked(bytes)?;
    let number = bytes.small_count()?;
    let metres = bytes.double()?;

    if !(0.0..=LONGEST_ROPE).contains(&metres) {
        return Err(Garbled::TooFar);
    }

    let rope = Roped {
        number,
        metres,
        climbs: within(bytes, FASTEST)?.into(),
    };

    Ok((wall, rope))
}

fn singles_packed(singles: impl IntoIterator<Item = f32>, into: &mut Vec<u8>) {
    for single in singles {
        into.extend_from_slice(&single.to_le_bytes());
    }
}

fn held(single: f32, most: f32) -> f32 {
    if single.is_finite() {
        single.clamp(-most, most)
    } else {
        0.0
    }
}

impl Rolls {
    fn of(underway: &Underway) -> Self {
        let Underway {
            driving, wheels, ..
        } = underway;

        Self {
            gear: i8::try_from(driving.gear).unwrap_or(i8::MAX),
            rpm: held(driving.rpm, FASTEST_ENGINE),
            shifts_for: held(driving.shifts_for() as f32, LONGEST_SHIFT),
            steered: held(driving.steered() as f32, 1.0),
            wheels: wheels
                .iter()
                .take(MOST_WHEELS)
                .map(|Spinning { spins, sunk }| {
                    [
                        held(*spins as f32, FASTEST),
                        held(*sunk as f32, FARTHEST_A_WHEEL_SINKS),
                    ]
                })
                .collect(),
        }
    }

    fn packed(&self, into: &mut Vec<u8>) {
        into.push(self.gear as u8);
        singles_packed([self.rpm, self.shifts_for, self.steered], into);
        into.push(self.wheels.len() as u8);
        singles_packed(self.wheels.iter().flatten().copied(), into);
    }

    fn unpacked(bytes: &mut Unpacked<'_>) -> Result<Self, Garbled> {
        let gear = bytes.byte()? as i8;
        let rpm = within(bytes, FASTEST_ENGINE)?;
        let shifts_for = within(bytes, LONGEST_SHIFT)?;
        let steered = within(bytes, 1.0)?;
        let count = usize::from(bytes.byte()?);

        if count > MOST_WHEELS {
            return Err(Garbled::TooManyWheels(count));
        }

        let wheels = (0..count)
            .map(|_| {
                Ok([
                    within(bytes, FASTEST)?,
                    within(bytes, FARTHEST_A_WHEEL_SINKS)?,
                ])
            })
            .collect::<Result<_, Garbled>>()?;

        Ok(Self {
            gear,
            rpm,
            shifts_for,
            steered,
            wheels,
        })
    }
}

fn goes_loose(world: &World, entity: Entity) -> bool {
    world
        .get::<Body>(entity)
        .is_some_and(|body| !body.is_led() && world.get::<Walker>(entity).is_none())
}

impl Goes {
    fn of(world: &World, entity: Entity) -> Option<Self> {
        let underway = underway(world, entity).filter(|_| goes_loose(world, entity))?;
        let Moving { velocity, spin } = underway.moving;
        let is_driven = laurus_physics::is_driven(world, entity);

        Some(Self {
            velocity: velocity.to_array().map(|along| held(along, FASTEST)).into(),
            spin: spin.to_array().map(|along| held(along, FASTEST)).into(),
            drives: is_driven.then(|| Rolls::of(&underway)),
        })
    }
}

impl Stood {
    pub fn of(
        world: &World,
        entity: Entity,
        number_of: impl Fn(Entity) -> Option<u32>,
    ) -> Option<Self> {
        Some(Self {
            number: number_of(entity)?,
            place: world.get::<Place>(entity)?.clone(),
            walks: world.get::<Walking>(entity).map(|walking| {
                let gone = Gone::of(walking, &number_of);

                Gone {
                    wall: gone.wall.filter(|_| gone.rope.is_some()),
                    ..gone
                }
            }),
            is_low: world
                .get::<Walker>(entity)
                .is_some_and(|walker| walker.is_low),
            sits_in: seat_of(world, entity).and_then(&number_of),
            goes: Goes::of(world, entity),
        })
    }

    pub fn underway(&self) -> Option<Underway> {
        let goes = self.goes.as_ref()?;
        let rolls = goes.drives.as_ref();

        Some(Underway {
            place: self.place.clone(),
            moving: Moving {
                velocity: goes.velocity,
                spin: goes.spin,
            },
            driving: rolls.map_or_else(Driving::default, |rolls| {
                Driving::resumed(rolls.gear.into(), rolls.rpm, rolls.steered.into())
                    .shifting_for(rolls.shifts_for.into())
            }),
            wheels: rolls.map_or_else(Vec::new, |rolls| {
                rolls
                    .wheels
                    .iter()
                    .map(|[spins, sunk]| Spinning {
                        spins: f64::from(*spins),
                        sunk: f64::from(*sunk),
                    })
                    .collect()
            }),
        })
    }

    fn packed(&self, into: &mut Vec<u8>) {
        let rolls = self.goes.as_ref().and_then(|goes| goes.drives.as_ref());
        let held = self.walks.and_then(|walks| walks.wall.zip(walks.rope));

        into.pack_count(self.number.into());
        into.push(
            flag(WALKS, self.walks.is_some())
                | flag(IS_LOW, self.is_low)
                | flag(SITS, self.sits_in.is_some())
                | flag(GOES, self.goes.is_some())
                | flag(DRIVES, rolls.is_some())
                | flag(IS_ON_A_ROPE, held.is_some()),
        );

        for along in self.place.at {
            into.extend_from_slice(&along.to_le_bytes());
        }

        let Place {
            bearing,
            pitch,
            roll,
            scale,
            ..
        } = self.place;

        singles_packed([bearing, pitch, roll, scale], into);

        if let Some(Gone { does, goes, .. }) = self.walks {
            into.push(doing_told(does));
            singles_packed(goes.as_vec3().to_array(), into);
        }

        if let Some((wall, rope)) = held {
            wall.packed(into);
            into.pack_count(rope.number.into());
            into.extend_from_slice(&rope.metres.to_le_bytes());
            singles_packed([rope.climbs as f32], into);
        }

        if let Some(seat) = self.sits_in {
            into.pack_count(seat.into());
        }

        if let Some(goes) = &self.goes {
            singles_packed(goes.velocity.to_array(), into);
            singles_packed(goes.spin.to_array(), into);
        }

        if let Some(rolls) = rolls {
            rolls.packed(into);
        }
    }

    fn unpacked(bytes: &mut Unpacked<'_>) -> Result<Self, Garbled> {
        let number = bytes.small_count()?;
        let flags = bytes.byte()?;

        if flags & !EVERY_FLAG != 0
            || flags & (GOES | DRIVES) == DRIVES
            || flags & (WALKS | IS_ON_A_ROPE) == IS_ON_A_ROPE
        {
            return Err(Garbled::Flags(flags));
        }

        let mut place = Place::default();

        for along in &mut place.at {
            *along = bytes.double()?;

            if along.abs() > FARTHEST {
                return Err(Garbled::TooFar);
            }
        }

        for part in [
            &mut place.bearing,
            &mut place.pitch,
            &mut place.roll,
            &mut place.scale,
        ] {
            *part = bytes.single()?;
        }

        if !(f32::MIN_POSITIVE..=LARGEST_SCALE).contains(&place.scale) {
            return Err(Garbled::TooFar);
        }

        let walks = if flags & WALKS == 0 {
            None
        } else {
            let does = doing_read(bytes.byte()?)?;
            let goes = DVec3::from(three_within(bytes, FASTEST)?);
            let held = if flags & IS_ON_A_ROPE == 0 {
                None
            } else {
                Some(held_read(bytes)?)
            };

            Some(Gone {
                does,
                goes,
                wall: held.map(|(wall, _)| wall),
                rope: held.map(|(_, rope)| rope),
            })
        };
        let sits_in = if flags & SITS == 0 {
            None
        } else {
            Some(bytes.small_count()?)
        };
        let goes = if flags & GOES == 0 {
            None
        } else {
            Some(Goes {
                velocity: three_within(bytes, FASTEST)?,
                spin: three_within(bytes, FASTEST)?,
                drives: if flags & DRIVES == 0 {
                    None
                } else {
                    Some(Rolls::unpacked(bytes)?)
                },
            })
        };

        Ok(Self {
            number,
            place,
            walks,
            is_low: flags & IS_LOW != 0,
            sits_in,
            goes,
        })
    }
}

pub fn stood_written(after: u32, all: &[Stood], room: usize) -> Vec<u8> {
    let mut bytes = Vec::new();

    bytes.pack_count(after.into());

    for one in all {
        let before = bytes.len();

        one.packed(&mut bytes);

        if bytes.len() > room {
            bytes.truncate(before);

            break;
        }
    }

    bytes
}

pub fn stood_read(bytes: &[u8]) -> Result<(u32, Vec<Stood>), Garbled> {
    if bytes.len() > ROOM {
        return Err(Garbled::TooLong { bytes: bytes.len() });
    }

    let mut bytes = Unpacked(bytes);
    let mut all = Vec::new();

    let after = bytes.small_count()?;

    while !bytes.is_over() {
        all.push(Stood::unpacked(&mut bytes)?);
    }

    Ok((after, all))
}
