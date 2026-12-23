const PIXELS_ACROSS_A_BLOCK: u32 = 4;
const BYTES_OF_A_BLOCK: u64 = 16;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub enum Coding {
    FourBytes,
    FourCurvedBytes,
    TwoChannelBlocks,
    FourChannelBlocks,
    FourCurvedChannelBlocks,
    SharedExponent,
    LightBlocks,
}

impl Coding {
    pub const ALL: [Self; 7] = [
        Self::FourBytes,
        Self::FourCurvedBytes,
        Self::TwoChannelBlocks,
        Self::FourChannelBlocks,
        Self::FourCurvedChannelBlocks,
        Self::SharedExponent,
        Self::LightBlocks,
    ];

    pub const fn is_in_blocks(self) -> bool {
        matches!(
            self,
            Self::TwoChannelBlocks
                | Self::FourChannelBlocks
                | Self::FourCurvedChannelBlocks
                | Self::LightBlocks
        )
    }

    pub const fn bytes_of(self, width: u32, height: u32) -> u64 {
        if self.is_in_blocks() {
            width.div_ceil(PIXELS_ACROSS_A_BLOCK) as u64
                * height.div_ceil(PIXELS_ACROSS_A_BLOCK) as u64
                * BYTES_OF_A_BLOCK
        } else {
            width as u64 * height as u64 * 4
        }
    }

    pub const fn most_levels(width: u32, height: u32) -> u32 {
        let longest = if width > height { width } else { height };

        u32::BITS - longest.leading_zeros()
    }

    pub const fn level_of(width: u32, height: u32, level: u32) -> (u32, u32) {
        const fn halved(length: u32, level: u32) -> u32 {
            match length.checked_shr(level) {
                None | Some(0) => 1,
                Some(halved) => halved,
            }
        }

        (halved(width, level), halved(height, level))
    }
}

#[cfg(test)]
mod tests {
    use super::Coding;

    #[test]
    fn a_level_smaller_than_a_block_still_takes_one() {
        assert_eq!(Coding::FourChannelBlocks.bytes_of(1, 1), 16);
        assert_eq!(Coding::FourChannelBlocks.bytes_of(5, 4), 32);
        assert_eq!(Coding::FourCurvedBytes.bytes_of(5, 4), 80);
        assert_eq!(Coding::SharedExponent.bytes_of(5, 4), 80);
        assert_eq!(Coding::LightBlocks.bytes_of(5, 4), 32);
    }

    #[test]
    fn levels_halve_down_to_one_texel_and_stay_there() {
        assert_eq!(Coding::most_levels(4096, 16), 13);
        assert_eq!(Coding::level_of(4096, 16, 12), (1, 1));
        assert_eq!(Coding::level_of(4096, 16, 3), (512, 2));
        assert_eq!(Coding::level_of(4096, 16, 90), (1, 1));
    }
}
