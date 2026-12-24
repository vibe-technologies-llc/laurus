use laurus_color::Volume;
use laurus_core::av1::Described;

const BT709: u8 = 1;
const BT2020: u8 = 9;
const PQ: u8 = 16;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Colours {
    Bt709,
    Hdr10 { mastered: Volume },
}

impl Colours {
    pub const fn described(self) -> Described {
        let (primaries, curve, matrix) = match self {
            Self::Bt709 => (BT709, BT709, BT709),
            Self::Hdr10 { .. } => (BT2020, PQ, BT2020),
        };

        Described {
            primaries,
            curve,
            matrix,
            is_full_range: false,
        }
    }

    pub const fn mastered(self) -> Option<Volume> {
        match self {
            Self::Bt709 => None,
            Self::Hdr10 { mastered } => Some(mastered),
        }
    }
}
