const LOW_SEVEN: u8 = 0x7f;
const MORE_FOLLOWS: u8 = 0x80;
const BITS_A_BYTE_CARRIES: u32 = 7;

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Unpacking {
    #[error("it ends before it is whole")]
    Short,
    #[error("a number in it is longer than any there is")]
    TooLong,
    #[error("a number in it is none there is")]
    NotFinite,
    #[error("a text in it is no text")]
    NotText,
    #[error("{bytes} bytes follow what it says")]
    Trailing { bytes: usize },
}

type Result<T> = std::result::Result<T, Unpacking>;

pub struct Unpacked<'a>(pub &'a [u8]);

impl<'a> Unpacked<'a> {
    pub fn is_over(&self) -> bool {
        self.0.is_empty()
    }

    pub fn taken(&mut self, count: usize) -> Result<&'a [u8]> {
        let (taken, rest) = self.0.split_at_checked(count).ok_or(Unpacking::Short)?;

        self.0 = rest;

        Ok(taken)
    }

    pub fn byte(&mut self) -> Result<u8> {
        Ok(self.taken(1)?[0])
    }

    fn so_many<const COUNT: usize>(&mut self) -> Result<[u8; COUNT]> {
        self.taken(COUNT)?.try_into().map_err(|_| Unpacking::Short)
    }

    pub fn count(&mut self) -> Result<u64> {
        let mut count = 0_u64;
        let mut shift = 0;

        loop {
            let byte = self.byte()?;
            let bits = u64::from(byte & LOW_SEVEN);

            if shift >= u64::BITS || (bits << shift) >> shift != bits {
                return Err(Unpacking::TooLong);
            }

            count |= bits << shift;

            if byte & MORE_FOLLOWS == 0 {
                return Ok(count);
            }

            shift += BITS_A_BYTE_CARRIES;
        }
    }

    pub fn small_count(&mut self) -> Result<u32> {
        u32::try_from(self.count()?).map_err(|_| Unpacking::TooLong)
    }

    pub fn whole_number(&mut self) -> Result<i64> {
        let zigzagged = self.count()?;

        Ok((zigzagged >> 1) as i64 ^ -((zigzagged & 1) as i64))
    }

    pub fn short(&mut self) -> Result<u16> {
        self.so_many().map(u16::from_le_bytes)
    }

    pub fn whole(&mut self) -> Result<u32> {
        self.so_many().map(u32::from_le_bytes)
    }

    pub fn long(&mut self) -> Result<u64> {
        self.so_many().map(u64::from_le_bytes)
    }

    pub fn single(&mut self) -> Result<f32> {
        let number = f32::from_le_bytes(self.so_many()?);

        number
            .is_finite()
            .then_some(number)
            .ok_or(Unpacking::NotFinite)
    }

    pub fn double(&mut self) -> Result<f64> {
        let number = f64::from_le_bytes(self.so_many()?);

        number
            .is_finite()
            .then_some(number)
            .ok_or(Unpacking::NotFinite)
    }

    pub fn text(&mut self) -> Result<&'a str> {
        let length = usize::try_from(self.count()?).map_err(|_| Unpacking::TooLong)?;

        str::from_utf8(self.taken(length)?).map_err(|_| Unpacking::NotText)
    }

    pub fn ended(&self) -> Result<()> {
        match self.0.len() {
            0 => Ok(()),
            bytes => Err(Unpacking::Trailing { bytes }),
        }
    }
}

pub trait Packs {
    fn pack_count(&mut self, count: u64);
    fn pack_whole_number(&mut self, number: i64);
    fn pack_text(&mut self, text: &str);
}

impl Packs for Vec<u8> {
    fn pack_count(&mut self, mut count: u64) {
        while count > u64::from(LOW_SEVEN) {
            self.push(count as u8 | MORE_FOLLOWS);
            count >>= BITS_A_BYTE_CARRIES;
        }

        self.push(count as u8);
    }

    fn pack_whole_number(&mut self, number: i64) {
        self.pack_count(((number << 1) ^ (number >> (i64::BITS - 1))) as u64);
    }

    fn pack_text(&mut self, text: &str) {
        self.pack_count(text.len() as u64);
        self.extend_from_slice(text.as_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::{Packs, Unpacked, Unpacking};

    #[test]
    fn numbers_of_every_size_are_unpacked_as_they_were_packed() {
        for number in [0, 1, -1, 63, 64, -65, 1 << 40, i64::MAX, i64::MIN] {
            let mut bytes = Vec::new();

            bytes.pack_whole_number(number);

            assert_eq!(Unpacked(&bytes).whole_number(), Ok(number));
        }

        for count in [0, 127, 128, 16_383, 16_384, u64::MAX] {
            let mut bytes = Vec::new();

            bytes.pack_count(count);

            assert_eq!(Unpacked(&bytes).count(), Ok(count));
        }
    }

    #[test]
    fn a_number_past_the_largest_and_a_text_past_the_end_are_refused() {
        let mut said = Vec::new();

        said.pack_text("lamp");

        assert_eq!(Unpacked(&[0xff; 11]).count(), Err(Unpacking::TooLong));
        assert_eq!(Unpacked(&[0x80]).count(), Err(Unpacking::Short));
        assert_eq!(Unpacked(&said).text(), Ok("lamp"));
        assert_eq!(Unpacked(&said[..3]).text(), Err(Unpacking::Short));
        assert_eq!(
            Unpacked(&f32::NAN.to_le_bytes()).single(),
            Err(Unpacking::NotFinite)
        );
    }
}
