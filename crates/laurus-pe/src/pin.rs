use std::fmt;

const HEX_DIGITS_OF_A_DIGEST: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Digest([u8; 32]);

impl Digest {
    pub fn of(bytes: &[u8]) -> Self {
        Self(*blake3::hash(bytes).as_bytes())
    }

    pub const fn written(hex: &str) -> Self {
        let hex = hex.as_bytes();

        assert!(hex.len() == HEX_DIGITS_OF_A_DIGEST);

        let mut bytes = [0; 32];
        let mut at = 0;

        while at < bytes.len() {
            bytes[at] = digit(hex[at * 2]) << 4 | digit(hex[at * 2 + 1]);
            at += 1;
        }

        Self(bytes)
    }
}

const fn digit(letter: u8) -> u8 {
    match letter {
        b'0'..=b'9' => letter - b'0',
        b'a'..=b'f' => letter - b'a' + 10,
        _ => panic!(),
    }
}

impl fmt::Display for Digest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|byte| write!(f, "{byte:02x}"))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pin {
    pub name: &'static str,
    pub digest: Digest,
}
