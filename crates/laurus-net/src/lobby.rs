use std::{
    fmt,
    net::{Ipv4Addr, Ipv6Addr, SocketAddr},
};

use crate::{
    endpoint::Meeting,
    key::{KEY_BYTES, PublicKey},
};

pub const CODE_LETTERS: usize = 6;
const ALPHABET: &[u8; 32] = b"23456789ABCDEFGHJKLMNPQRSTUVWXYZ";

const HOST: u8 = 1;
const JOIN: u8 = 2;
const HOSTED: u8 = 1;
const MEET: u8 = 2;
const NO_SUCH_LOBBY: u8 = 3;
const FOUR: u8 = 4;
const SIX: u8 = 6;
const CALLS: u8 = 1;
const OPENS: u8 = 0;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct Code([u8; CODE_LETTERS]);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    Host,
    Join(Code),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Told {
    Hosted(Code),
    Meet {
        address: SocketAddr,
        token: u64,
        calls: bool,
        key: PublicKey,
    },
    NoSuchLobby(Code),
}

impl Code {
    pub fn of_chance(chance: u64) -> Self {
        let mut letters = [0; CODE_LETTERS];

        for (at, letter) in letters.iter_mut().enumerate() {
            *letter = ALPHABET[(chance >> (5 * at)) as usize % ALPHABET.len()];
        }

        Self(letters)
    }

    pub fn read(text: &str) -> Option<Self> {
        let letters: [u8; CODE_LETTERS] = text.trim().as_bytes().try_into().ok()?;
        let letters = letters.map(|letter| letter.to_ascii_uppercase());

        letters
            .iter()
            .all(|letter| ALPHABET.contains(letter))
            .then_some(Self(letters))
    }
}

impl fmt::Display for Code {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0
            .iter()
            .try_for_each(|letter| write!(formatter, "{}", char::from(*letter)))
    }
}

fn address_written(into: &mut Vec<u8>, address: &SocketAddr) {
    match address {
        SocketAddr::V4(v4) => {
            into.push(FOUR);
            into.extend(v4.ip().octets());
        }

        SocketAddr::V6(v6) => {
            into.push(SIX);
            into.extend(v6.ip().octets());
        }
    }

    into.extend(address.port().to_le_bytes());
}

fn split<const N: usize>(bytes: &mut &[u8]) -> Option<[u8; N]> {
    let (taken, left) = bytes.split_first_chunk::<N>()?;

    *bytes = left;
    Some(*taken)
}

fn address_read(bytes: &mut &[u8]) -> Option<SocketAddr> {
    let ip = match split::<1>(bytes)?[0] {
        FOUR => Ipv4Addr::from(split::<4>(bytes)?).into(),
        SIX => Ipv6Addr::from(split::<16>(bytes)?).into(),
        _ => return None,
    };
    let port = u16::from_le_bytes(split(bytes)?);

    Some(SocketAddr::new(ip, port))
}

fn code_read(bytes: &mut &[u8]) -> Option<Code> {
    let letters = split::<CODE_LETTERS>(bytes)?;

    letters
        .iter()
        .all(|letter| ALPHABET.contains(letter))
        .then_some(Code(letters))
}

impl Asked {
    pub fn written(&self) -> Vec<u8> {
        match self {
            Self::Host => vec![HOST],
            Self::Join(code) => [&[JOIN][..], &code.0].concat(),
        }
    }

    pub fn read(mut bytes: &[u8]) -> Option<Self> {
        let asked = match split::<1>(&mut bytes)?[0] {
            HOST => Self::Host,
            JOIN => Self::Join(code_read(&mut bytes)?),
            _ => return None,
        };

        bytes.is_empty().then_some(asked)
    }
}

impl Told {
    pub fn written(&self) -> Vec<u8> {
        let mut written = Vec::new();

        match self {
            Self::Hosted(code) => {
                written.push(HOSTED);
                written.extend(code.0);
            }

            Self::Meet {
                address,
                token,
                calls,
                key,
            } => {
                written.push(MEET);
                address_written(&mut written, address);
                written.extend(token.to_le_bytes());
                written.push(if *calls { CALLS } else { OPENS });
                written.extend(key.0);
            }

            Self::NoSuchLobby(code) => {
                written.push(NO_SUCH_LOBBY);
                written.extend(code.0);
            }
        }

        written
    }

    pub fn read(mut bytes: &[u8]) -> Option<Self> {
        let told = match split::<1>(&mut bytes)?[0] {
            HOSTED => Self::Hosted(code_read(&mut bytes)?),
            MEET => Self::Meet {
                address: address_read(&mut bytes)?,
                token: u64::from_le_bytes(split(&mut bytes)?),
                calls: match split::<1>(&mut bytes)?[0] {
                    CALLS => true,
                    OPENS => false,
                    _ => return None,
                },
                key: PublicKey(split::<KEY_BYTES>(&mut bytes)?),
            },
            NO_SUCH_LOBBY => Self::NoSuchLobby(code_read(&mut bytes)?),
            _ => return None,
        };

        bytes.is_empty().then_some(told)
    }

    pub const fn meeting(&self, relay: SocketAddr) -> Option<Meeting> {
        match *self {
            Self::Meet {
                address,
                token,
                calls,
                key,
            } => Some(Meeting {
                address,
                relay,
                token,
                calls,
                expects: Some(key),
            }),
            Self::Hosted(_) | Self::NoSuchLobby(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::net::SocketAddr;

    use super::{Asked, Code, Told};
    use crate::key::PublicKey;

    #[test]
    fn what_is_asked_of_and_told_by_a_rendezvous_is_read_as_it_was_written() {
        let code = Code::of_chance(0x1234_5678_9abc);
        let four: SocketAddr = "203.0.113.7:4000".parse().expect("an address");
        let six: SocketAddr = "[2001:db8::1]:4001".parse().expect("an address");

        let asked = [Asked::Host, Asked::Join(code)];
        let told = [
            Told::Hosted(code),
            Told::NoSuchLobby(code),
            Told::Meet {
                address: four,
                token: 9,
                calls: true,
                key: PublicKey([3; 32]),
            },
            Told::Meet {
                address: six,
                token: u64::MAX,
                calls: false,
                key: PublicKey([4; 32]),
            },
        ];

        for asked in asked {
            assert_eq!(Asked::read(&asked.written()), Some(asked));
        }

        for told in told {
            assert_eq!(Told::read(&told.written()), Some(told));
        }
    }

    #[test]
    fn a_code_is_read_whatever_its_case_and_never_with_letters_that_look_alike() {
        let code = Code::of_chance(77);

        let lower = code.to_string().to_lowercase();

        assert_eq!(Code::read(&lower), Some(code));
        assert_eq!(Code::read("ABCDE0"), None);
        assert_eq!(Code::read("ABCDEI"), None);
        assert_eq!(Code::read("ABCDE"), None);
        assert_eq!(Asked::read(&[2, b'A', b'B', b'C', b'D', b'E', b'1']), None);
    }
}
