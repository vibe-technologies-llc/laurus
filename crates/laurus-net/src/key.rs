use std::{
    fmt,
    fs::{self, File},
    io::Write as _,
    path::Path,
};

use curve25519_dalek::MontgomeryPoint;

use crate::error::{Error, Result};

pub const KEY_BYTES: usize = 32;
const BEING_WRITTEN: &str = "being-written";

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct PublicKey(pub [u8; KEY_BYTES]);

#[derive(Clone, PartialEq, Eq)]
pub struct Key {
    private: [u8; KEY_BYTES],
    public: PublicKey,
}

impl fmt::Debug for Key {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Key")
            .field("public", &self.public)
            .finish_non_exhaustive()
    }
}

impl fmt::Display for PublicKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0
            .iter()
            .try_for_each(|byte| write!(formatter, "{byte:02x}"))
    }
}

impl Key {
    pub fn of(private: [u8; KEY_BYTES]) -> Self {
        Self {
            public: PublicKey(MontgomeryPoint::mul_base_clamped(private).to_bytes()),
            private,
        }
    }

    pub fn new() -> Result<Self> {
        let mut private = [0; KEY_BYTES];

        getrandom::fill(&mut private).map_err(|source| Error::NoChance { source })?;

        Ok(Self::of(private))
    }

    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        Some(Self::of(bytes.try_into().ok()?))
    }

    pub const fn public(&self) -> PublicKey {
        self.public
    }

    pub(crate) const fn private(&self) -> &[u8; KEY_BYTES] {
        &self.private
    }

    pub fn read(path: &Path) -> Result<Self> {
        let bytes = fs::read(path).map_err(|source| Error::ReadKey {
            path: path.to_owned(),
            source,
        })?;

        Self::from_bytes(&bytes).ok_or_else(|| Error::NotAKey {
            path: path.to_owned(),
            length: bytes.len(),
        })
    }

    pub fn write(&self, path: &Path) -> Result<()> {
        let writing = |source| Error::WriteKey {
            path: path.to_owned(),
            source,
        };
        let beside = path.with_extension(BEING_WRITTEN);

        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder).map_err(writing)?;
        }

        let mut file = File::create(&beside).map_err(writing)?;

        file.write_all(&self.private).map_err(writing)?;
        file.sync_all().map_err(writing)?;
        fs::rename(&beside, path).map_err(writing)
    }

    pub fn kept_at(path: &Path) -> Result<Self> {
        if path.exists() {
            return Self::read(path);
        }

        let key = Self::new()?;

        key.write(path)?;
        Ok(key)
    }
}

#[cfg(test)]
mod tests {
    use super::Key;

    #[test]
    fn a_public_key_is_the_one_noise_would_make_of_the_private_one() {
        let builder = snow::Builder::new(crate::PATTERN.parse().expect("a pattern"));
        let made = builder.generate_keypair().expect("a pair");

        let key = Key::from_bytes(&made.private).expect("a key");

        assert_eq!(key.public().0.as_slice(), made.public.as_slice());
    }

    #[test]
    fn what_is_shown_of_a_key_is_never_its_private_half() {
        let key = Key::of([0xab; 32]);

        let shown = format!("{key:?}");

        assert!(!shown.contains("171, 171, 171"), "{shown}");
        assert!(Key::from_bytes(&[1; 31]).is_none());
    }
}
