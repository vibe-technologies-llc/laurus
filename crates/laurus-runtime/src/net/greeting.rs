use std::fmt;

use laurus_scene::{Registry, Unpacked, Wire};

pub const PROTOCOL: u32 = 11;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Greeting {
    protocol: u32,
    parts: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unlike {
    Protocol { theirs: u32, ours: u32 },
    Parts,
    Garbled,
}

impl fmt::Display for Unlike {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Protocol { theirs, ours } if theirs > ours => write!(
                formatter,
                "they play a newer release, which speaks version {theirs} where {ours} is spoken here"
            ),

            Self::Protocol { theirs, ours } => write!(
                formatter,
                "they play an older release, which speaks version {theirs} where {ours} is spoken here"
            ),

            Self::Parts => {
                formatter.write_str("their game knows other parts than this one, so it is another")
            }

            Self::Garbled => formatter.write_str("they greet in no way that is known here"),
        }
    }
}

impl Greeting {
    pub fn of(registry: &Registry) -> Self {
        Self {
            protocol: PROTOCOL,
            parts: Wire::of(registry).digest(),
        }
    }

    pub fn written(self) -> Vec<u8> {
        [
            self.protocol.to_le_bytes().as_slice(),
            self.parts.to_le_bytes().as_slice(),
        ]
        .concat()
    }

    pub fn unlike(self, theirs: &[u8]) -> Option<Unlike> {
        let mut theirs = Unpacked(theirs);

        let Ok(protocol) = theirs.whole() else {
            return Some(Unlike::Garbled);
        };

        if protocol != self.protocol {
            return Some(Unlike::Protocol {
                theirs: protocol,
                ours: self.protocol,
            });
        }

        match theirs.long() {
            Ok(parts) => (parts != self.parts).then_some(Unlike::Parts),
            Err(_) => Some(Unlike::Garbled),
        }
    }
}

#[cfg(test)]
mod tests {
    use laurus_scene::Registry;

    use super::{Greeting, PROTOCOL, Unlike};
    use crate::game::Game;

    #[test]
    fn one_of_another_release_or_of_other_parts_is_told_apart_by_what_they_greet_with() {
        let ours = Greeting::of(Game::default().registry());
        let newer = [
            (PROTOCOL + 1).to_le_bytes().as_slice(),
            b"what only that release knows",
        ]
        .concat();
        let other = Greeting::of(&Registry::default()).written();

        let unlike = ours.unlike(&newer);

        assert_eq!(ours.unlike(&ours.written()), None);
        assert_eq!(
            unlike,
            Some(Unlike::Protocol {
                theirs: PROTOCOL + 1,
                ours: PROTOCOL
            })
        );
        assert!(unlike.is_some_and(|unlike| unlike.to_string().contains("newer release")));
        assert_eq!(ours.unlike(&other), Some(Unlike::Parts));
        assert_eq!(ours.unlike(&[1]), Some(Unlike::Garbled));
        assert_eq!(ours.unlike(&other[..6]), Some(Unlike::Garbled));
    }
}
