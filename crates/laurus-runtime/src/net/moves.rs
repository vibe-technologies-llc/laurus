use std::f64::consts::PI;

use bevy_ecs::entity::Entity;
use glam::{DVec3, Quat};
use laurus_net::PART_BYTES;
use laurus_physics::{Doing, OnARope, Walking};
use laurus_scene::{Packs, Place, Unpacked, Unpacking};

use crate::net::timeline::{Moment, Timeline};

pub const ROOM: usize = PART_BYTES - 1;
pub const MILLISECONDS_BETWEEN_TELLINGS: u32 = 50;

const PARTS_OF_A_METRE: f64 = 1024.0;
pub const FARTHEST: f64 = 1.0e7;
const LARGEST_SCALE: f32 = 1.0e6;
const FASTEST: f64 = 1.0e4;
const PARTS_OF_A_HALF_TURN: f32 = 32_767.0;
const METRES_A_SECOND_THAT_ARE_A_JUMP: f64 = 150.0;

const TURNS_ABOUT_UP: u8 = 1;
const PITCHES: u8 = 1 << 1;
const ROLLS: u8 = 1 << 2;
const IS_SCALED: u8 = 1 << 3;
const WALKS: u8 = 1 << 4;
const EVERY_FLAG: u8 = TURNS_ABOUT_UP | PITCHES | ROLLS | IS_SCALED | WALKS;
const IS_ON_A_ROPE: u8 = 1 << 6;
const IS_AT_A_WALL: u8 = 1 << 7;
pub const LONGEST_ROPE: f64 = 1.0e6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gone {
    pub does: Doing,
    pub goes: DVec3,
    pub wall: Option<Bearing>,
    pub rope: Option<Roped>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Roped {
    pub number: u32,
    pub metres: f64,
    pub climbs: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bearing(i16);

#[derive(Clone, Debug, PartialEq)]
pub struct Move {
    pub number: u32,
    pub place: Place,
    pub walks: Option<Gone>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Moves {
    pub at: u32,
    pub all: Vec<Move>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Garbled {
    Unpacking(Unpacking),
    Flags(u8),
    TooFar,
    NoSuchDoing(u8),
    TooLong { bytes: usize },
    NoSuchLimbs(usize),
    NoTurn,
    TooManyWheels(usize),
    NoSuchLanguage,
    NoSuchPlayer(u8),
    NotAVoice,
    TooManyFrames,
}

impl From<Unpacking> for Garbled {
    fn from(source: Unpacking) -> Self {
        Self::Unpacking(source)
    }
}

pub const fn flag(which: u8, holds: bool) -> u8 {
    if holds { which } else { 0 }
}

pub const fn doing_told(does: Doing) -> u8 {
    match does {
        Doing::OnFoot => 0,
        Doing::InTheAir => 1,
        Doing::Climbing => 2,
        Doing::Swimming => 3,
        Doing::Sliding => 4,
        Doing::Vaulting => 5,
        Doing::Hanging => 6,
        Doing::RunningOnAWall => 7,
    }
}

pub fn doing_read(told: u8) -> Result<Doing, Garbled> {
    match told {
        0 => Ok(Doing::OnFoot),
        1 => Ok(Doing::InTheAir),
        2 => Ok(Doing::Climbing),
        3 => Ok(Doing::Swimming),
        4 => Ok(Doing::Sliding),
        5 => Ok(Doing::Vaulting),
        6 => Ok(Doing::Hanging),
        7 => Ok(Doing::RunningOnAWall),
        other => Err(Garbled::NoSuchDoing(other)),
    }
}

fn angle_told(degrees: f32) -> i16 {
    let turned = (degrees + 180.0).rem_euclid(360.0) - 180.0;

    (turned / 180.0 * PARTS_OF_A_HALF_TURN).round() as i16
}

fn turn_read(bytes: &mut Unpacked<'_>) -> Result<i16, Garbled> {
    Ok(match bytes.short()? as i16 {
        i16::MIN | i16::MAX => -i16::MAX,
        told => told,
    })
}

fn angle_read(bytes: &mut Unpacked<'_>) -> Result<f32, Garbled> {
    Ok(f32::from(turn_read(bytes)?) * 180.0 / PARTS_OF_A_HALF_TURN)
}

impl Bearing {
    pub fn of(toward: DVec3) -> Option<Self> {
        let is_level = toward.x != 0.0 || toward.z != 0.0;

        is_level.then(|| {
            let told = angle_told(toward.x.atan2(-toward.z).to_degrees() as f32);

            Self(if told == i16::MAX { -i16::MAX } else { told })
        })
    }

    pub fn packed(self, into: &mut Vec<u8>) {
        into.extend_from_slice(&self.0.to_le_bytes());
    }

    pub fn unpacked(bytes: &mut Unpacked<'_>) -> Result<Self, Garbled> {
        turn_read(bytes).map(Self)
    }

    pub fn toward(self) -> DVec3 {
        let turned = f64::from(self.0) * PI / f64::from(PARTS_OF_A_HALF_TURN);

        DVec3::new(turned.sin(), 0.0, -turned.cos())
    }
}

impl Gone {
    pub fn of(walking: &Walking, number_of: impl Fn(Entity) -> Option<u32>) -> Self {
        let rope = walking.on_a_rope().and_then(|on| {
            Some(Roped {
                number: number_of(on.rope)?,
                metres: on.metres.clamp(0.0, LONGEST_ROPE),
                climbs: on.climbs.clamp(-FASTEST, FASTEST),
            })
        });

        Self {
            does: walking.does(),
            goes: walking.goes(),
            wall: walking.wall().and_then(Bearing::of),
            rope,
        }
    }

    pub fn on_a_rope(&self, entity_of: impl Fn(u32) -> Option<Entity>) -> Option<OnARope> {
        let Roped {
            number,
            metres,
            climbs,
        } = self.rope.filter(|_| self.does == Doing::Climbing)?;

        Some(OnARope {
            rope: entity_of(number)?,
            metres,
            climbs,
            into: -self.wall?.toward(),
        })
    }
}

pub fn metres_told(metres: f64, into: &mut Vec<u8>) {
    into.pack_whole_number((metres * PARTS_OF_A_METRE).round() as i64);
}

pub fn metres_read(bytes: &mut Unpacked<'_>, farthest: f64) -> Result<f64, Garbled> {
    let metres = bytes.whole_number()? as f64 / PARTS_OF_A_METRE;

    (metres.abs() <= farthest)
        .then_some(metres)
        .ok_or(Garbled::TooFar)
}

impl Move {
    fn packed(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(24);

        let angles = [
            (TURNS_ABOUT_UP, angle_told(self.place.bearing)),
            (PITCHES, angle_told(self.place.pitch)),
            (ROLLS, angle_told(self.place.roll)),
        ];
        let is_scaled = self.place.scale != 1.0;

        let flags = angles
            .iter()
            .filter(|(_, angle)| *angle != 0)
            .fold(0, |flags, (which, _)| flags | which)
            | flag(IS_SCALED, is_scaled)
            | flag(WALKS, self.walks.is_some());

        bytes.pack_count(self.number.into());
        bytes.push(flags);

        for along in self.place.at {
            metres_told(along, &mut bytes);
        }

        for (_, angle) in angles.iter().filter(|(_, angle)| *angle != 0) {
            bytes.extend_from_slice(&angle.to_le_bytes());
        }

        if is_scaled {
            bytes.extend_from_slice(&self.place.scale.to_le_bytes());
        }

        if let Some(Gone {
            does,
            goes,
            wall,
            rope,
        }) = self.walks
        {
            bytes.push(
                doing_told(does)
                    | flag(IS_AT_A_WALL, wall.is_some())
                    | flag(IS_ON_A_ROPE, rope.is_some()),
            );

            for along in goes.to_array() {
                metres_told(along.clamp(-FASTEST, FASTEST), &mut bytes);
            }

            if let Some(wall) = wall {
                wall.packed(&mut bytes);
            }

            if let Some(Roped {
                number,
                metres,
                climbs,
            }) = rope
            {
                bytes.pack_count(number.into());
                metres_told(metres, &mut bytes);
                metres_told(climbs, &mut bytes);
            }
        }

        bytes
    }

    fn unpacked(bytes: &mut Unpacked<'_>) -> Result<Self, Garbled> {
        let number = bytes.small_count()?;
        let flags = bytes.byte()?;

        if flags & !EVERY_FLAG != 0 {
            return Err(Garbled::Flags(flags));
        }

        let mut place = Place::default();

        for along in &mut place.at {
            *along = metres_read(bytes, FARTHEST)?;
        }

        for (which, angle) in [
            (TURNS_ABOUT_UP, &mut place.bearing),
            (PITCHES, &mut place.pitch),
            (ROLLS, &mut place.roll),
        ] {
            if flags & which != 0 {
                *angle = angle_read(bytes)?;
            }
        }

        if flags & IS_SCALED != 0 {
            place.scale = bytes.single()?;

            if !(f32::MIN_POSITIVE..=LARGEST_SCALE).contains(&place.scale) {
                return Err(Garbled::TooFar);
            }
        }

        let walks = if flags & WALKS == 0 {
            None
        } else {
            let told = bytes.byte()?;
            let does = doing_read(told & !(IS_AT_A_WALL | IS_ON_A_ROPE))?;
            let mut goes = DVec3::ZERO;

            for along in goes.as_mut() {
                *along = metres_read(bytes, FASTEST)?;
            }

            let wall = if told & IS_AT_A_WALL == 0 {
                None
            } else {
                Some(Bearing::unpacked(bytes)?)
            };

            let rope = if told & IS_ON_A_ROPE == 0 {
                None
            } else {
                Some(Roped {
                    number: bytes.small_count()?,
                    metres: metres_read(bytes, LONGEST_ROPE)?.max(0.0),
                    climbs: metres_read(bytes, FASTEST)?,
                })
            };

            Some(Gone {
                does,
                goes,
                wall,
                rope,
            })
        };

        Ok(Self {
            number,
            place,
            walks,
        })
    }
}

impl Moves {
    pub fn written(at: u32, all: &[Move]) -> Vec<Vec<u8>> {
        let mut begun = Vec::new();

        begun.pack_count(at.into());

        let mut messages = Vec::new();
        let mut message = begun.clone();

        for one in all {
            let packed = one.packed();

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

    pub fn read(bytes: &[u8]) -> Result<Self, Garbled> {
        if bytes.len() > ROOM {
            return Err(Garbled::TooLong { bytes: bytes.len() });
        }

        let mut bytes = Unpacked(bytes);
        let mut all = Vec::new();

        let at = bytes.small_count()?;

        while !bytes.is_over() {
            all.push(Move::unpacked(&mut bytes)?);
        }

        Ok(Self { at, all })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sample {
    pub at: f64,
    pub place: Place,
    pub walks: Option<Gone>,
}

pub type Path = Timeline<Sample>;

impl Path {
    pub fn standing(at: f64, place: Place) -> Self {
        let stands = Sample {
            at,
            place,
            walks: None,
        };

        Self::beginning(stands, true)
    }

    pub fn velocity(&self, at: f64) -> DVec3 {
        self.goes_between(at).map_or(DVec3::ZERO, |(from, to)| {
            (DVec3::from(to.place.at) - DVec3::from(from.place.at)) * 1000.0 / (to.at - from.at)
        })
    }
}

fn rope_between([one, other]: [Option<Roped>; 2], share: f64) -> Option<Roped> {
    match (one, other) {
        (Some(from), Some(to)) if from.number == to.number => {
            let within = share.clamp(0.0, 1.0);

            Some(Roped {
                metres: from.metres + (to.metres - from.metres) * within,
                climbs: from.climbs + (to.climbs - from.climbs) * within,
                ..from
            })
        }

        _ if share < 0.5 => one,
        _ => other,
    }
}

impl Moment for Sample {
    fn at(&self) -> f64 {
        self.at
    }

    fn moved_to(self, at: f64) -> Self {
        Self { at, ..self }
    }

    fn jumps_to(&self, to: &Self) -> bool {
        let far = DVec3::from(self.place.at).distance(DVec3::from(to.place.at));

        far * 1000.0 > METRES_A_SECOND_THAT_ARE_A_JUMP * (to.at - self.at)
    }

    fn toward(&self, to: &Self, at: f64) -> Self {
        let share = (at - self.at) / (to.at - self.at);
        let within = share.clamp(0.0, 1.0);
        let [one, other] = [&self.place, &to.place];

        let has_turned =
            [one.bearing, one.pitch, one.roll] != [other.bearing, other.pitch, other.roll];
        let place = Place {
            at: DVec3::from(one.at)
                .lerp(DVec3::from(other.at), share)
                .to_array(),
            scale: one.scale + (other.scale - one.scale) * within as f32,
            ..one.clone()
        };

        let place = if has_turned {
            let turned = Quat::from_mat3(&one.turned())
                .slerp(Quat::from_mat3(&other.turned()), share as f32)
                .normalize();

            place.turned_to(glam::Mat3::from_quat(turned))
        } else {
            place
        };

        let walks = match (self.walks, to.walks) {
            (Some(one), Some(other)) => Some(Gone {
                does: if share < 0.5 { one.does } else { other.does },
                goes: one.goes.lerp(other.goes, within),
                wall: if share < 0.5 { one.wall } else { other.wall },
                rope: rope_between([one.rope, other.rope], share),
            }),

            (one, other) => other.or(one),
        };

        Self { at, place, walks }
    }
}

#[cfg(test)]
mod tests {
    use glam::DVec3;
    use laurus_physics::Doing;
    use laurus_scene::{Place, Unpacking};

    use super::{Bearing, Garbled, Gone, Move, Moves, Path, ROOM, Roped, Sample};

    fn at(x: f64) -> Place {
        Place {
            at: [x, 0.0, 0.0],
            ..Place::default()
        }
    }

    fn sample(milliseconds: f64, x: f64) -> Sample {
        Sample {
            at: milliseconds,
            place: at(x),
            walks: None,
        }
    }

    fn shown(path: &mut Path, milliseconds: f64) -> f64 {
        path.shown(milliseconds).expect("shown").place.at[0]
    }

    #[test]
    fn a_move_is_read_back_within_a_millimetre_and_a_hundredth_of_a_degree() {
        let someone = Move {
            number: 200,
            place: Place {
                at: [1234.5678, -20.25, 0.1],
                bearing: 359.5,
                pitch: -30.0,
                roll: 0.0,
                scale: 1.5,
            },
            walks: Some(Gone {
                does: Doing::Climbing,
                goes: DVec3::new(1.5, -3.0, 0.0),
                wall: Bearing::of(DVec3::new(-1.0, 0.4, 0.0)),
                rope: Some(Roped {
                    number: 300,
                    metres: 2.5,
                    climbs: -0.75,
                }),
            }),
        };
        let thing = Move {
            number: 3,
            place: at(4.0),
            walks: None,
        };

        let messages = Moves::written(70_000, &[someone.clone(), thing.clone()]);
        let read = Moves::read(&messages[0]).expect("what was written");

        assert_eq!(messages.len(), 1);
        assert_eq!((read.at, read.all.len()), (70_000, 2));
        assert_eq!(read.all[1], thing);

        let place = &read.all[0].place;
        let off = DVec3::from(place.at) - DVec3::from(someone.place.at);

        assert!(off.length() < 1e-3);
        assert!((place.bearing + 0.5).abs() < 1e-2 && (place.pitch + 30.0).abs() < 1e-2);
        assert_eq!((place.roll, place.scale), (0.0, 1.5));
        assert_eq!(read.all[0].walks, someone.walks);

        let wall = read.all[0].walks.and_then(|walks| walks.wall);

        assert!(wall.is_some_and(|wall| wall.toward().distance(DVec3::NEG_X) < 1e-3));
    }

    #[test]
    fn what_moves_is_cut_into_messages_that_each_pass_whole() {
        let many: Vec<Move> = (0..500)
            .map(|number| Move {
                number,
                place: at(f64::from(number) * 7.3),
                walks: None,
            })
            .collect();

        let messages = Moves::written(5, &many);
        let read: Vec<u32> = messages
            .iter()
            .flat_map(|message| Moves::read(message).expect("moves").all)
            .map(|one| one.number)
            .collect();

        assert!(messages.len() > 1 && messages.iter().all(|message| message.len() <= ROOM));
        assert_eq!(read, (0..500).collect::<Vec<_>>());
        assert!(Moves::written(5, &[]).is_empty());
    }

    #[test]
    fn broken_moves_are_refused_for_what_is_wrong_with_them() {
        assert_eq!(Moves::read(&[]), Err(Garbled::Unpacking(Unpacking::Short)));
        assert_eq!(Moves::read(&[1, 1, 32]), Err(Garbled::Flags(32)));
        assert_eq!(
            Moves::read(&[1, 1, 16, 0, 0, 0, 9]),
            Err(Garbled::NoSuchDoing(9))
        );
        assert_eq!(
            Moves::read(&[1, 1, 0, 0xff, 0xff, 0xff, 0xff, 0xff, 0x7f, 0, 0]),
            Err(Garbled::TooFar)
        );
        assert_eq!(
            Moves::read(&[0; ROOM + 1]),
            Err(Garbled::TooLong { bytes: ROOM + 1 })
        );
    }

    #[test]
    fn what_moves_is_shown_between_the_moments_told_and_past_one_that_was_lost() {
        let mut path = Path::standing(0.0, at(0.0));

        path.goes_on(sample(1000.0, 1.0), false, 0.0);
        path.goes_on(sample(1050.0, 2.0), false, 0.0);
        path.goes_on(sample(1040.0, 9.0), false, 0.0);
        path.goes_on(sample(1150.0, 4.0), true, 0.0);

        assert_eq!(shown(&mut path, 900.0), 0.0);
        assert_eq!(shown(&mut path, 975.0), 0.5);
        assert_eq!(shown(&mut path, 1025.0), 1.5);
        assert_eq!(shown(&mut path, 1100.0), 3.0);
        assert!(!path.is_over(1100.0));
        assert_eq!(shown(&mut path, 1300.0), 4.0);
        assert!(path.is_over(1300.0));
    }

    #[test]
    fn the_hands_go_along_one_rope_between_the_moments_told_and_never_from_one_to_another() {
        let holds = |number, metres| {
            Some(Roped {
                number,
                metres,
                climbs: 0.0,
            })
        };
        let between = |from, to, share| super::rope_between([from, to], share);

        assert_eq!(between(holds(1, 2.0), holds(1, 3.0), 0.5), holds(1, 2.5));
        assert_eq!(between(holds(1, 2.0), holds(2, 3.0), 0.4), holds(1, 2.0));
        assert_eq!(between(holds(1, 2.0), None, 0.6), None);
    }

    #[test]
    fn what_is_put_far_away_at_once_is_not_shown_on_the_way() {
        let mut path = Path::standing(0.0, at(0.0));

        path.goes_on(sample(50.0, 100.0), true, 0.0);

        assert_eq!(shown(&mut path, 49.0), 0.0);
        assert_eq!(shown(&mut path, 50.0), 100.0);
    }
}
