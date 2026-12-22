pub const LARGEST_DATAGRAM: usize = 1200;
pub const COOKIE_BYTES: usize = 32;
pub const SEAL_BYTES: usize = 16;
pub const PART_BYTES: usize = 1024;
pub const LARGEST_MESSAGE: usize = 256 << 10;
pub const MOST_PARTS: usize = LARGEST_MESSAGE / PART_BYTES;

const HELLO: u8 = 1;
const COOKIE: u8 = 2;
const WELCOME: u8 = 3;
const FINISH: u8 = 4;
const SEALED: u8 = 5;
const OPENING: u8 = 6;
const RELAYED: u8 = 7;

const UNRELIABLE: u8 = 1;
const SEQUENCED: u8 = 2;
const RELIABLE: u8 = 3;
const CLOSE: u8 = 4;

const WITHOUT_A_COOKIE: u8 = 0;
const WITH_A_COOKIE: u8 = 1;

pub const BEFORE_THE_SEALED: usize = 1 + 4 + 8;
pub const BEFORE_THE_PIECES: usize = 8 + 8;
pub const ROOM_FOR_PIECES: usize =
    LARGEST_DATAGRAM - BEFORE_THE_SEALED - SEAL_BYTES - BEFORE_THE_PIECES;
pub const BEFORE_A_RELIABLE_PART: usize = 1 + 8 + 2 + 2 + 2;
pub const BEFORE_A_SEQUENCED_PIECE: usize = 1 + 8 + 2;
pub const BEFORE_AN_UNRELIABLE_PIECE: usize = 1 + 2;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub enum Channel {
    Unreliable,
    Sequenced,
    Reliable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Datagram<'a> {
    Hello {
        calling: u32,
        cookie: Option<[u8; COOKIE_BYTES]>,
        noise: &'a [u8],
    },
    Cookie {
        calling: u32,
        cookie: [u8; COOKIE_BYTES],
    },
    Welcome {
        calling: u32,
        answering: u32,
        noise: &'a [u8],
    },
    Finish {
        answering: u32,
        noise: &'a [u8],
    },
    Sealed {
        to: u32,
        nonce: u64,
        sealed: &'a [u8],
    },
    Opening,
    Relayed {
        token: u64,
        inner: &'a [u8],
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Piece {
    Unreliable(Vec<u8>),
    Sequenced {
        number: u64,
        bytes: Vec<u8>,
    },
    Reliable {
        message: u64,
        part: u16,
        parts: u16,
        bytes: Vec<u8>,
    },
    Close,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Frame {
    pub ack: u64,
    pub acks: u64,
    pub pieces: Vec<Piece>,
}

struct Reader<'a> {
    bytes: &'a [u8],
}

impl<'a> Reader<'a> {
    const fn of(bytes: &'a [u8]) -> Self {
        Self { bytes }
    }

    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let (taken, left) = self.bytes.split_at_checked(count)?;

        self.bytes = left;
        Some(taken)
    }

    fn array<const N: usize>(&mut self) -> Option<[u8; N]> {
        self.take(N)?.try_into().ok()
    }

    fn byte(&mut self) -> Option<u8> {
        Some(self.array::<1>()?[0])
    }

    fn short(&mut self) -> Option<u16> {
        Some(u16::from_le_bytes(self.array()?))
    }

    fn word(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.array()?))
    }

    fn long(&mut self) -> Option<u64> {
        Some(u64::from_le_bytes(self.array()?))
    }

    fn rest(&mut self) -> &'a [u8] {
        let rest = self.bytes;

        self.bytes = &[];
        rest
    }

    fn sized(&mut self) -> Option<Vec<u8>> {
        let length = usize::from(self.short()?);

        Some(self.take(length)?.to_vec())
    }

    const fn is_done(&self) -> bool {
        self.bytes.is_empty()
    }
}

fn sized(into: &mut Vec<u8>, bytes: &[u8]) {
    let length = u16::try_from(bytes.len()).unwrap_or(u16::MAX);

    into.extend(length.to_le_bytes());
    into.extend(&bytes[..usize::from(length)]);
}

impl<'a> Datagram<'a> {
    pub fn read(bytes: &'a [u8]) -> Option<Self> {
        if bytes.len() > LARGEST_DATAGRAM {
            return None;
        }

        let mut reader = Reader::of(bytes);

        let read = match reader.byte()? {
            HELLO => {
                let calling = reader.word()?;
                let cookie = match reader.byte()? {
                    WITHOUT_A_COOKIE => None,
                    WITH_A_COOKIE => Some(reader.array()?),
                    _ => return None,
                };

                Self::Hello {
                    calling,
                    cookie,
                    noise: reader.rest(),
                }
            }

            COOKIE => Self::Cookie {
                calling: reader.word()?,
                cookie: reader.array()?,
            },

            WELCOME => Self::Welcome {
                calling: reader.word()?,
                answering: reader.word()?,
                noise: reader.rest(),
            },

            FINISH => Self::Finish {
                answering: reader.word()?,
                noise: reader.rest(),
            },

            SEALED => Self::Sealed {
                to: reader.word()?,
                nonce: reader.long()?,
                sealed: reader.rest(),
            },

            OPENING => {
                reader.rest();
                Self::Opening
            }

            RELAYED => Self::Relayed {
                token: reader.long()?,
                inner: reader.rest(),
            },

            _ => return None,
        };

        reader.is_done().then_some(read)
    }

    pub fn written(&self) -> Vec<u8> {
        let mut written = Vec::with_capacity(LARGEST_DATAGRAM);

        match self {
            Self::Hello {
                calling,
                cookie,
                noise,
            } => {
                written.push(HELLO);
                written.extend(calling.to_le_bytes());

                match cookie {
                    Some(cookie) => {
                        written.push(WITH_A_COOKIE);
                        written.extend(cookie);
                    }

                    None => written.push(WITHOUT_A_COOKIE),
                }

                written.extend(*noise);
            }

            Self::Cookie { calling, cookie } => {
                written.push(COOKIE);
                written.extend(calling.to_le_bytes());
                written.extend(cookie);
            }

            Self::Welcome {
                calling,
                answering,
                noise,
            } => {
                written.push(WELCOME);
                written.extend(calling.to_le_bytes());
                written.extend(answering.to_le_bytes());
                written.extend(*noise);
            }

            Self::Finish { answering, noise } => {
                written.push(FINISH);
                written.extend(answering.to_le_bytes());
                written.extend(*noise);
            }

            Self::Sealed { to, nonce, sealed } => {
                written.push(SEALED);
                written.extend(to.to_le_bytes());
                written.extend(nonce.to_le_bytes());
                written.extend(*sealed);
            }

            Self::Opening => written.push(OPENING),

            Self::Relayed { token, inner } => {
                written.push(RELAYED);
                written.extend(token.to_le_bytes());
                written.extend(*inner);
            }
        }

        written
    }
}

impl Piece {
    pub const fn room(&self) -> usize {
        match self {
            Self::Unreliable(bytes) => BEFORE_AN_UNRELIABLE_PIECE + bytes.len(),
            Self::Sequenced { bytes, .. } => BEFORE_A_SEQUENCED_PIECE + bytes.len(),
            Self::Reliable { bytes, .. } => BEFORE_A_RELIABLE_PART + bytes.len(),
            Self::Close => 1,
        }
    }

    pub const fn length(&self) -> usize {
        match self {
            Self::Unreliable(bytes)
            | Self::Sequenced { bytes, .. }
            | Self::Reliable { bytes, .. } => bytes.len(),
            Self::Close => 0,
        }
    }

    fn read(reader: &mut Reader<'_>) -> Option<Self> {
        Some(match reader.byte()? {
            UNRELIABLE => Self::Unreliable(reader.sized()?),
            SEQUENCED => Self::Sequenced {
                number: reader.long()?,
                bytes: reader.sized()?,
            },

            RELIABLE => {
                let message = reader.long()?;
                let part = reader.short()?;
                let parts = reader.short()?;
                let bytes = reader.sized()?;

                let is_whole = parts != 0
                    && part < parts
                    && usize::from(parts) <= MOST_PARTS
                    && bytes.len() <= PART_BYTES;

                if !is_whole {
                    return None;
                }

                Self::Reliable {
                    message,
                    part,
                    parts,
                    bytes,
                }
            }

            CLOSE => Self::Close,
            _ => return None,
        })
    }

    fn write(&self, into: &mut Vec<u8>) {
        match self {
            Self::Unreliable(bytes) => {
                into.push(UNRELIABLE);
                sized(into, bytes);
            }

            Self::Sequenced { number, bytes } => {
                into.push(SEQUENCED);
                into.extend(number.to_le_bytes());
                sized(into, bytes);
            }

            Self::Reliable {
                message,
                part,
                parts,
                bytes,
            } => {
                into.push(RELIABLE);
                into.extend(message.to_le_bytes());
                into.extend(part.to_le_bytes());
                into.extend(parts.to_le_bytes());
                sized(into, bytes);
            }

            Self::Close => into.push(CLOSE),
        }
    }
}

impl Frame {
    pub fn read(bytes: &[u8]) -> Option<Self> {
        if bytes.len() > LARGEST_DATAGRAM {
            return None;
        }

        let mut reader = Reader::of(bytes);

        let ack = reader.long()?;
        let acks = reader.long()?;
        let mut pieces = Vec::new();

        while !reader.is_done() {
            pieces.push(Piece::read(&mut reader)?);
        }

        Some(Self { ack, acks, pieces })
    }

    pub fn written(&self) -> Vec<u8> {
        let mut written = Vec::with_capacity(LARGEST_DATAGRAM);

        written.extend(self.ack.to_le_bytes());
        written.extend(self.acks.to_le_bytes());

        for piece in &self.pieces {
            piece.write(&mut written);
        }

        written
    }
}

#[cfg(test)]
mod tests {
    use super::{COOKIE_BYTES, Datagram, Frame, MOST_PARTS, PART_BYTES, Piece};

    #[test]
    fn every_kind_of_datagram_is_read_as_it_was_written() {
        let noise = [7_u8; 48];
        let all = [
            Datagram::Hello {
                calling: 9,
                cookie: None,
                noise: &noise,
            },
            Datagram::Hello {
                calling: 9,
                cookie: Some([3; COOKIE_BYTES]),
                noise: &noise,
            },
            Datagram::Cookie {
                calling: 9,
                cookie: [4; COOKIE_BYTES],
            },
            Datagram::Welcome {
                calling: 9,
                answering: 11,
                noise: &noise,
            },
            Datagram::Finish {
                answering: 11,
                noise: &noise,
            },
            Datagram::Sealed {
                to: 11,
                nonce: 1 << 40,
                sealed: &noise,
            },
            Datagram::Opening,
            Datagram::Relayed {
                token: 77,
                inner: &noise,
            },
        ];

        for datagram in all {
            let written = datagram.written();

            assert_eq!(Datagram::read(&written), Some(datagram));
        }
    }

    #[test]
    fn a_frame_is_read_as_it_was_written_and_one_that_lies_about_its_parts_is_not() {
        let frame = Frame {
            ack: 5,
            acks: 0b1011,
            pieces: vec![
                Piece::Unreliable(vec![1, 2, 3]),
                Piece::Sequenced {
                    number: 4,
                    bytes: vec![9; 40],
                },
                Piece::Reliable {
                    message: 2,
                    part: 1,
                    parts: 3,
                    bytes: vec![8; PART_BYTES],
                },
                Piece::Close,
            ],
        };
        let lying = Frame {
            pieces: vec![Piece::Reliable {
                message: 2,
                part: 3,
                parts: 3,
                bytes: Vec::new(),
            }],
            ..Frame::default()
        };
        let too_many = Frame {
            pieces: vec![Piece::Reliable {
                message: 2,
                part: 0,
                parts: u16::try_from(MOST_PARTS + 1).unwrap_or(u16::MAX),
                bytes: Vec::new(),
            }],
            ..Frame::default()
        };

        assert_eq!(Frame::read(&frame.written()), Some(frame));
        assert_eq!(Frame::read(&lying.written()), None);
        assert_eq!(Frame::read(&too_many.written()), None);
        assert_eq!(Frame::read(&[1, 2, 3]), None);
    }
}
