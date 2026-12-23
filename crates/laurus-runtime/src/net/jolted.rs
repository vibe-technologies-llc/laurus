use glam::DVec3;
use laurus_scene::{Packs, Unpacked};

use crate::{
    jolts::{FARTHEST_FELT, Jolted, NEAREST_FELT, Reaches},
    net::moves::{FARTHEST, Garbled, ROOM},
};

const EVERYWHERE: u8 = 0;
const FROM_SOMEWHERE: u8 = 1;
const LATEST: u64 = 1000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToldJolt {
    pub milliseconds_ago: u32,
    pub jolted: Jolted,
}

fn is_near_enough_to_tell(reaches: Option<Reaches>) -> bool {
    reaches.is_none_or(|reaches| reaches.from.abs().max_element() <= FARTHEST)
}

impl ToldJolt {
    pub fn of(seconds_ago: f64, jolted: Jolted) -> Option<Self> {
        is_near_enough_to_tell(jolted.reaches).then_some(Self {
            milliseconds_ago: (seconds_ago.max(0.0) * 1000.0).round() as u32,
            jolted,
        })
    }

    fn packed(&self, into: &mut Vec<u8>) {
        into.pack_count(self.milliseconds_ago.into());
        into.extend_from_slice(&(self.jolted.hard as f32).to_le_bytes());

        let Some(Reaches { from, metres }) = self.jolted.reaches else {
            into.push(EVERYWHERE);

            return;
        };

        into.push(FROM_SOMEWHERE);

        for one in from.to_array() {
            into.extend_from_slice(&one.to_le_bytes());
        }

        into.extend_from_slice(&(metres as f32).to_le_bytes());
    }

    fn unpacked(bytes: &mut Unpacked<'_>) -> Result<Self, Garbled> {
        let milliseconds_ago = bytes.small_count()?;
        let hard = f64::from(bytes.single()?);

        let reaches = match bytes.byte()? {
            EVERYWHERE => None,

            FROM_SOMEWHERE => Some(Reaches {
                from: DVec3::new(bytes.double()?, bytes.double()?, bytes.double()?),
                metres: f64::from(bytes.single()?),
            }),

            other => return Err(Garbled::Flags(other)),
        };

        let is_within_reach = reaches.is_none_or(|Reaches { metres, .. }| {
            is_near_enough_to_tell(reaches)
                && (NEAREST_FELT as f32..=FARTHEST_FELT as f32).contains(&(metres as f32))
        });

        if u64::from(milliseconds_ago) > LATEST || !(0.0..=1.0).contains(&hard) || !is_within_reach
        {
            return Err(Garbled::TooFar);
        }

        Ok(Self {
            milliseconds_ago,
            jolted: Jolted { hard, reaches },
        })
    }
}

pub fn jolts_written(at: u32, jolts: &[ToldJolt]) -> Vec<u8> {
    let mut bytes = Vec::new();

    bytes.pack_count(at.into());

    for jolt in jolts {
        jolt.packed(&mut bytes);
    }

    bytes
}

pub fn jolts_read(bytes: &[u8]) -> Result<(u32, Vec<ToldJolt>), Garbled> {
    if bytes.len() > ROOM {
        return Err(Garbled::TooLong { bytes: bytes.len() });
    }

    let mut bytes = Unpacked(bytes);
    let mut jolts = Vec::new();

    let at = bytes.small_count()?;

    while !bytes.is_over() {
        jolts.push(ToldJolt::unpacked(&mut bytes)?);
    }

    Ok((at, jolts))
}

#[cfg(test)]
mod tests {
    use glam::DVec3;
    use laurus_scene::Unpacking;

    use super::{ToldJolt, jolts_read, jolts_written};
    use crate::{
        jolts::{Jolted, Reaches},
        net::moves::{Garbled, ROOM},
    };

    fn told(milliseconds_ago: u32, hard: f64, metres: f64) -> ToldJolt {
        ToldJolt {
            milliseconds_ago,
            jolted: Jolted {
                hard,
                reaches: Some(Reaches {
                    from: DVec3::new(4.0, 0.0, -2.0),
                    metres,
                }),
            },
        }
    }

    #[test]
    fn broken_words_of_jolts_are_refused_for_what_is_wrong_with_them() {
        let read = |jolt| jolts_read(&jolts_written(5, &[jolt]));

        assert_eq!(
            read(told(20, 0.5, 30.0)),
            Ok((5, vec![told(20, 0.5, 30.0)]))
        );

        for jolt in [
            told(1001, 0.5, 30.0),
            told(20, 1.5, 30.0),
            told(20, 0.5, 0.0),
        ] {
            assert_eq!(read(jolt), Err(Garbled::TooFar));
        }

        assert_eq!(
            read(told(20, f64::NAN, 30.0)),
            Err(Garbled::Unpacking(Unpacking::NotFinite))
        );
        assert_eq!(jolts_read(&[5, 1, 0, 0, 0, 0, 7]), Err(Garbled::Flags(7)));
        assert_eq!(
            jolts_read(&[0; ROOM + 1]),
            Err(Garbled::TooLong { bytes: ROOM + 1 })
        );
    }
}
