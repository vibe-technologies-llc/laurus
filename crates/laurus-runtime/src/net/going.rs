use laurus_net::Channel;
use laurus_scene::{Packs, Unpacked, Unpacking};

use super::{TALK, moves::Garbled};

pub const MOST_BYTES_OF_A_NAME: usize = 512;

const KINDS_BITS: u32 = 5;
const KINDS: u8 = (1 << KINDS_BITS) - 1;
const STAYS_TOLD_APART: u32 = 1 << (u8::BITS - KINDS_BITS);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Goes {
    pub stay: u32,
    pub scene: String,
}

impl Goes {
    pub fn written(&self) -> Vec<u8> {
        let mut bytes = Vec::new();

        bytes.pack_count(self.stay.into());
        bytes.pack_text(&self.scene);

        bytes
    }

    pub fn read(bytes: &[u8]) -> Result<Self, Garbled> {
        let mut bytes = Unpacked(bytes);

        let stay = bytes.small_count()?;
        let scene = bytes.text()?;

        bytes.ended()?;

        if scene.len() > MOST_BYTES_OF_A_NAME {
            return Err(Garbled::TooLong { bytes: scene.len() });
        }

        Ok(Self {
            stay,
            scene: scene.to_owned(),
        })
    }
}

pub fn arrived_written(stay: u32) -> Vec<u8> {
    let mut bytes = Vec::new();

    bytes.pack_count(stay.into());

    bytes
}

pub fn arrived_read(bytes: &[u8]) -> Result<u32, Unpacking> {
    let mut bytes = Unpacked(bytes);

    let stay = bytes.small_count()?;

    bytes.ended()?;

    Ok(stay)
}

fn stay_bits(stay: u32) -> u8 {
    (stay % STAYS_TOLD_APART) as u8
}

pub fn kind_told(kind: u8, channel: Channel, stay: u32) -> u8 {
    debug_assert!(kind <= KINDS, "the kind {kind} leaves no room for a stay");

    if channel == Channel::Reliable || kind == TALK {
        kind
    } else {
        kind | (stay_bits(stay) << KINDS_BITS)
    }
}

pub fn kind_heard(byte: u8, channel: Channel, stay: u32) -> Option<u8> {
    if channel == Channel::Reliable {
        return Some(byte);
    }

    let kind = byte & KINDS;
    let is_of_this_stay = kind == TALK || byte >> KINDS_BITS == stay_bits(stay);

    is_of_this_stay.then_some(kind)
}

#[cfg(test)]
mod tests {
    use laurus_net::Channel;

    use super::{Goes, MOST_BYTES_OF_A_NAME, arrived_read, arrived_written, kind_heard, kind_told};
    use crate::net::{MOVES, STEPS, TALK, moves::Garbled};

    #[test]
    fn where_a_host_goes_is_read_as_it_was_written_and_a_name_past_its_bound_is_refused() {
        let goes = Goes {
            stay: 300,
            scene: "cellar.toml".to_owned(),
        };
        let too_long = Goes {
            stay: 1,
            scene: "a".repeat(MOST_BYTES_OF_A_NAME + 1),
        };

        assert_eq!(Goes::read(&goes.written()), Ok(goes.clone()));
        assert_eq!(
            Goes::read(&too_long.written()),
            Err(Garbled::TooLong {
                bytes: MOST_BYTES_OF_A_NAME + 1
            })
        );
        assert!(Goes::read(&goes.written()[..3]).is_err());
        assert!(Goes::read(&[goes.written(), vec![0]].concat()).is_err());
        assert_eq!(arrived_read(&arrived_written(70_000)), Ok(70_000));
        assert!(arrived_read(&[]).is_err());
    }

    #[test]
    fn what_may_come_late_is_of_one_stay_and_what_is_said_aloud_is_of_none() {
        for channel in [Channel::Unreliable, Channel::Sequenced] {
            for stay in [0, 1, 7, 8, 9] {
                let told = kind_told(MOVES, channel, stay);

                assert_eq!(kind_heard(told, channel, stay), Some(MOVES));
                assert_eq!(kind_heard(told, channel, stay + 1), None);
            }

            let said = kind_told(TALK, channel, 3);

            assert_eq!(kind_heard(said, channel, 4), Some(TALK));
        }

        assert_eq!(kind_told(STEPS, Channel::Reliable, 5), STEPS);
        assert_eq!(kind_heard(STEPS, Channel::Reliable, 5), Some(STEPS));
    }
}
