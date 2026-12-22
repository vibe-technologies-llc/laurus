use std::sync::Arc;

pub const SLOTS: usize = 8;
pub const REFERENCES: usize = 7;
pub const NAMES: usize = REFERENCES + 1;
pub const SEGMENTS: usize = 8;
pub const FEATURES_OF_A_SEGMENT: usize = 8;
pub const PLANES: usize = 3;
pub const MOST_TILES_A_SIDE: usize = 64;
pub const MOST_POINTS_OF_LUMA_GRAIN: usize = 14;
pub const MOST_POINTS_OF_CHROMA_GRAIN: usize = 10;
pub const MOST_WEIGHTS_OF_LUMA_GRAIN: usize = 24;
pub const MOST_WEIGHTS_OF_CHROMA_GRAIN: usize = 25;
pub const REFERS_TO_NONE: u8 = 7;
pub const LEAST_NARROWED_BY: u32 = 9;
pub const NARROWED_OUT_OF: u32 = 8;
pub const LEAST_NARROWED_TO: u32 = 16;

const PIXELS_OF_A_LARGE_BLOCK: u32 = 128;
const PIXELS_OF_A_SMALL_BLOCK: u32 = 64;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Subsampled {
    #[default]
    Both,
    Across,
    Neither,
    Monochrome,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Described {
    pub primaries: u8,
    pub curve: u8,
    pub matrix: u8,
    pub is_full_range: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Chosen {
    #[default]
    Never,
    Always,
    ByThePicture,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tools {
    pub large_blocks: bool,
    pub filter_intra: bool,
    pub intra_edge_filter: bool,
    pub interintra_compound: bool,
    pub masked_compound: bool,
    pub warped_motion: bool,
    pub dual_filter: bool,
    pub order_hint: bool,
    pub jnt_comp: bool,
    pub ref_frame_mvs: bool,
    pub superres: bool,
    pub cdef: bool,
    pub restoration: bool,
    pub film_grain: bool,
    pub separate_uv_delta_q: bool,
    pub screen_content: Chosen,
    pub integer_motion: Chosen,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sequence {
    pub profile: u32,
    pub is_still: bool,
    pub is_reduced: bool,
    pub most: [u32; 2],
    pub bits_of_a_side: [u32; 2],
    pub bits: u32,
    pub subsampled: Subsampled,
    pub described: Described,
    pub chroma_sited: u8,
    pub bits_of_an_order: u32,
    pub numbered: Option<Numbered>,
    pub tools: Tools,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Numbered {
    pub bits_of_a_difference: u32,
    pub bits_of_a_number: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Key,
    Inter,
    IntraOnly,
    Switch,
}

impl Kind {
    pub const fn is_intra(self) -> bool {
        matches!(self, Self::Key | Self::IntraOnly)
    }

    pub const fn numbered(self) -> u8 {
        match self {
            Self::Key => 0,
            Self::Inter => 1,
            Self::IntraOnly => 2,
            Self::Switch => 3,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Quantized {
    pub base: u8,
    pub luma_dc: i8,
    pub blue: [i8; 2],
    pub red: [i8; 2],
    pub red_differs: bool,
    pub matrices: Option<[u8; PLANES]>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Segmented {
    pub is_enabled: bool,
    pub updates_the_map: bool,
    pub updates_by_time: bool,
    pub updates_the_data: bool,
    pub enabled: [u8; SEGMENTS],
    pub data: [[i16; FEATURES_OF_A_SEGMENT]; SEGMENTS],
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Varied {
    pub by_quantizer: Option<u8>,
    pub by_filter: Option<u8>,
    pub each_filter: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Deblocked {
    pub levels: [u8; 4],
    pub sharpness: u8,
    pub varies: bool,
    pub updates: bool,
    pub updated_references: u8,
    pub updated_modes: u8,
    pub by_reference: [i8; NAMES],
    pub by_mode: [i8; 2],
}

impl Default for Deblocked {
    fn default() -> Self {
        Self {
            levels: [0; 4],
            sharpness: 0,
            varies: false,
            updates: false,
            updated_references: 0,
            updated_modes: 0,
            by_reference: [1, 0, 0, 0, -1, 0, -1, -1],
            by_mode: [0; 2],
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Directed {
    pub damping_over_three: u8,
    pub bits: u8,
    pub luma: [[u8; 2]; 8],
    pub chroma: [[u8; 2]; 8],
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Restoring {
    #[default]
    Nothing,
    Wiener,
    SelfGuided,
    Switchable,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Restored {
    pub with: [Restoring; PLANES],
    pub sizes_doubled_over_32: [u8; PLANES],
}

impl Restored {
    pub fn is_used(&self) -> bool {
        self.with.iter().any(|with| *with != Restoring::Nothing)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Transforms {
    #[default]
    Smallest,
    Largest,
    Chosen,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Warp {
    #[default]
    Nothing,
    Moved,
    Turned,
    Sheared,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moved {
    pub warp: Warp,
    pub by: [i32; 6],
}

impl Default for Moved {
    fn default() -> Self {
        Self {
            warp: Warp::Nothing,
            by: [0, 0, 1 << 16, 0, 0, 1 << 16],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Points<const MOST: usize> {
    pub count: u8,
    pub at: [u8; MOST],
    pub scaled: [u8; MOST],
}

impl<const MOST: usize> Default for Points<MOST> {
    fn default() -> Self {
        Self {
            count: 0,
            at: [0; MOST],
            scaled: [0; MOST],
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mingled {
    pub by: u8,
    pub by_luma: u8,
    pub offset: u16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Grain {
    pub seed: u16,
    pub is_said_anew: bool,
    pub luma: Points<MOST_POINTS_OF_LUMA_GRAIN>,
    pub blue: Points<MOST_POINTS_OF_CHROMA_GRAIN>,
    pub red: Points<MOST_POINTS_OF_CHROMA_GRAIN>,
    pub chroma_follows_luma: bool,
    pub scaling_over_eight: u8,
    pub lag: u8,
    pub weights_of_luma: [u8; MOST_WEIGHTS_OF_LUMA_GRAIN],
    pub weights_of_blue: [u8; MOST_WEIGHTS_OF_CHROMA_GRAIN],
    pub weights_of_red: [u8; MOST_WEIGHTS_OF_CHROMA_GRAIN],
    pub weight_shift_over_six: u8,
    pub scale_shift: u8,
    pub blue_mingled: Mingled,
    pub red_mingled: Mingled,
    pub overlaps: bool,
    pub stays_in_limited_range: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tiles {
    pub across: Vec<u16>,
    pub down: Vec<u16>,
    pub context_from: u16,
    pub bytes_of_a_size: u8,
}

impl Tiles {
    pub const fn count(&self) -> usize {
        self.across.len() * self.down.len()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Picture {
    pub kind: Kind,
    pub size: [u32; 2],
    pub narrowed: Option<u8>,
    pub is_shown: bool,
    pub can_be_shown_later: bool,
    pub resists_errors: bool,
    pub number: u32,
    pub expected: [u32; REFERENCES],
    pub order: u8,
    pub orders: [u8; NAMES],
    pub lies_ahead: u8,
    pub primary: u8,
    pub refreshes: u8,
    pub refers_to: [u8; REFERENCES],
    pub updates_contexts_as_read: bool,
    pub updates_contexts_at_its_end: bool,
    pub sized_otherwise: bool,
    pub rendered_otherwise: bool,
    pub refers_shortly: bool,
    pub tells_when_it_leaves: bool,
    pub screen_content: bool,
    pub integer_motion: bool,
    pub copies_within: bool,
    pub precise_motion: bool,
    pub interpolated: u8,
    pub motion_modes_switch: bool,
    pub motion_from_references: bool,
    pub warps: bool,
    pub fewer_transforms: bool,
    pub compounds: bool,
    pub skips: Option<[u8; 2]>,
    pub quantized: Quantized,
    pub segmented: Segmented,
    pub varied: Varied,
    pub deblocked: Deblocked,
    pub directed: Directed,
    pub restored: Restored,
    pub transforms: Transforms,
    pub moved: [Moved; NAMES],
    pub grain: Option<Grain>,
    pub tiles: Tiles,
}

pub type Held = [Option<Arc<Picture>>; SLOTS];

#[derive(Clone, Debug)]
pub struct Frame<'a> {
    pub picture: &'a Arc<Picture>,
    pub before: &'a Held,
    pub bytes: &'a [u8],
    pub header_at: u32,
    pub tiles: &'a [(u32, u32)],
}

impl Picture {
    pub fn width_coded(&self) -> u32 {
        self.narrowed.map_or(self.size[0], |by| {
            narrowed_by(self.size[0], u32::from(by) + LEAST_NARROWED_BY)
        })
    }

    pub fn blocks(&self, tools: &Tools) -> [u32; 2] {
        let side = if tools.large_blocks {
            PIXELS_OF_A_LARGE_BLOCK
        } else {
            PIXELS_OF_A_SMALL_BLOCK
        };

        [
            self.width_coded().div_ceil(side),
            self.size[1].div_ceil(side),
        ]
    }
}

pub fn narrowed_by(width: u32, by: u32) -> u32 {
    let by = u64::from(by.max(1));
    let widened = u64::from(width) * u64::from(NARROWED_OUT_OF) + by / 2;

    ((widened / by) as u32).max(width.min(LEAST_NARROWED_TO))
}

#[cfg(test)]
mod tests {
    use super::{Picture, Tools, narrowed_by};

    #[test]
    fn a_picture_is_coded_as_narrow_as_it_says_and_cut_into_blocks_of_that() {
        let picture = Picture {
            size: [1920, 1080],
            narrowed: Some(7),
            ..Picture::default()
        };
        let large = Tools {
            large_blocks: true,
            ..Tools::default()
        };

        assert_eq!(narrowed_by(1920, 16), 960);
        assert_eq!(narrowed_by(1921, 9), 1708);
        assert_eq!(narrowed_by(20, 16), 16);
        assert_eq!(picture.width_coded(), 960);
        assert_eq!(picture.blocks(&Tools::default()), [15, 17]);
        assert_eq!(picture.blocks(&large), [8, 9]);
    }
}
