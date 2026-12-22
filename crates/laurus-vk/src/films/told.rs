use std::ptr;

use ash::vk::native::{
    StdVideoAV1CDEF, StdVideoAV1ColorConfig, StdVideoAV1ColorConfigFlags, StdVideoAV1FilmGrain,
    StdVideoAV1FilmGrainFlags, StdVideoAV1GlobalMotion, StdVideoAV1LoopFilter,
    StdVideoAV1LoopFilterFlags, StdVideoAV1LoopRestoration, StdVideoAV1Quantization,
    StdVideoAV1QuantizationFlags, StdVideoAV1Segmentation, StdVideoAV1SequenceHeader,
    StdVideoAV1SequenceHeaderFlags, StdVideoAV1TileInfo, StdVideoAV1TileInfoFlags,
    StdVideoDecodeAV1PictureInfo, StdVideoDecodeAV1PictureInfoFlags,
    StdVideoDecodeAV1ReferenceInfo, StdVideoDecodeAV1ReferenceInfoFlags,
};
use laurus_core::av1::{
    Chosen, Deblocked, Grain, Moved, NAMES, Picture, Quantized, Restored, Restoring, Sequence,
    Subsampled, Tiles, Tools, Transforms, Warp,
};

const CHOSEN_BY_THE_PICTURE: u8 = 2;
const BLOCKS_OF_FOUR_IN_A_LARGE_ONE: u16 = 32;
const BLOCKS_OF_FOUR_IN_A_SMALL_ONE: u16 = 16;
const EVERY_BLOCK_CHOOSES_ITS_FILTER: u8 = 4;

const fn chosen(chosen: Chosen) -> u8 {
    match chosen {
        Chosen::Never => 0,
        Chosen::Always => 1,
        Chosen::ByThePicture => CHOSEN_BY_THE_PICTURE,
    }
}

const fn less(value: u32, by: u32) -> u8 {
    value.saturating_sub(by) as u8
}

pub fn sequence<T>(sequence: &Sequence, work: impl FnOnce(&StdVideoAV1SequenceHeader) -> T) -> T {
    let Sequence {
        tools, described, ..
    } = *sequence;
    let is_monochrome = sequence.subsampled == Subsampled::Monochrome;
    let is_halved_across = sequence.subsampled != Subsampled::Neither;
    let is_halved_down = is_halved_across && sequence.subsampled != Subsampled::Across;
    let numbered = sequence.numbered.unwrap_or_default();

    let coloured = StdVideoAV1ColorConfig {
        flags: StdVideoAV1ColorConfigFlags {
            _bitfield_align_1: [],
            _bitfield_1: StdVideoAV1ColorConfigFlags::new_bitfield_1(
                is_monochrome.into(),
                described.is_full_range.into(),
                tools.separate_uv_delta_q.into(),
                1,
                0,
            ),
        },
        BitDepth: sequence.bits as u8,
        subsampling_x: is_halved_across.into(),
        subsampling_y: is_halved_down.into(),
        reserved1: 0,
        color_primaries: described.primaries.into(),
        transfer_characteristics: described.curve.into(),
        matrix_coefficients: described.matrix.into(),
        chroma_sample_position: sequence.chroma_sited.into(),
    };

    work(&StdVideoAV1SequenceHeader {
        flags: StdVideoAV1SequenceHeaderFlags {
            _bitfield_align_1: [],
            _bitfield_1: StdVideoAV1SequenceHeaderFlags::new_bitfield_1(
                sequence.is_still.into(),
                sequence.is_reduced.into(),
                tools.large_blocks.into(),
                tools.filter_intra.into(),
                tools.intra_edge_filter.into(),
                tools.interintra_compound.into(),
                tools.masked_compound.into(),
                tools.warped_motion.into(),
                tools.dual_filter.into(),
                tools.order_hint.into(),
                tools.jnt_comp.into(),
                tools.ref_frame_mvs.into(),
                sequence.numbered.is_some().into(),
                tools.superres.into(),
                tools.cdef.into(),
                tools.restoration.into(),
                tools.film_grain.into(),
                0,
                0,
                0,
            ),
        },
        seq_profile: sequence.profile,
        frame_width_bits_minus_1: less(sequence.bits_of_a_side[0], 1),
        frame_height_bits_minus_1: less(sequence.bits_of_a_side[1], 1),
        max_frame_width_minus_1: sequence.most[0].saturating_sub(1) as u16,
        max_frame_height_minus_1: sequence.most[1].saturating_sub(1) as u16,
        delta_frame_id_length_minus_2: less(numbered.bits_of_a_difference, 2),
        additional_frame_id_length_minus_1: less(
            numbered.bits_of_a_number,
            numbered.bits_of_a_difference + 1,
        ),
        order_hint_bits_minus_1: less(sequence.bits_of_an_order, 1),
        seq_force_integer_mv: chosen(tools.integer_motion),
        seq_force_screen_content_tools: chosen(tools.screen_content),
        reserved1: [0; 5],
        pColorConfig: &raw const coloured,
        pTimingInfo: ptr::null(),
    })
}

fn quantized(quantized: &Quantized) -> StdVideoAV1Quantization {
    let [luma, blue, red] = quantized.matrices.unwrap_or_default();

    StdVideoAV1Quantization {
        flags: StdVideoAV1QuantizationFlags {
            _bitfield_align_1: [],
            _bitfield_1: StdVideoAV1QuantizationFlags::new_bitfield_1(
                quantized.matrices.is_some().into(),
                quantized.red_differs.into(),
                0,
            ),
        },
        base_q_idx: quantized.base,
        DeltaQYDc: quantized.luma_dc,
        DeltaQUDc: quantized.blue[0],
        DeltaQUAc: quantized.blue[1],
        DeltaQVDc: quantized.red[0],
        DeltaQVAc: quantized.red[1],
        qm_y: luma,
        qm_u: blue,
        qm_v: red,
    }
}

fn deblocked(deblocked: &Deblocked) -> StdVideoAV1LoopFilter {
    StdVideoAV1LoopFilter {
        flags: StdVideoAV1LoopFilterFlags {
            _bitfield_align_1: [],
            _bitfield_1: StdVideoAV1LoopFilterFlags::new_bitfield_1(
                deblocked.varies.into(),
                deblocked.updates.into(),
                0,
            ),
        },
        loop_filter_level: deblocked.levels,
        loop_filter_sharpness: deblocked.sharpness,
        update_ref_delta: deblocked.updated_references,
        loop_filter_ref_deltas: deblocked.by_reference,
        update_mode_delta: deblocked.updated_modes,
        loop_filter_mode_deltas: deblocked.by_mode,
    }
}

fn restored(restored: &Restored) -> StdVideoAV1LoopRestoration {
    StdVideoAV1LoopRestoration {
        FrameRestorationType: restored.with.map(|with| match with {
            Restoring::Nothing => 0,
            Restoring::Wiener => 1,
            Restoring::SelfGuided => 2,
            Restoring::Switchable => 3,
        }),
        LoopRestorationSize: restored.sizes_doubled_over_32.map(u16::from),
    }
}

fn moved(moved: &[Moved; NAMES]) -> StdVideoAV1GlobalMotion {
    StdVideoAV1GlobalMotion {
        GmType: moved.map(|moved| match moved.warp {
            Warp::Nothing => 0,
            Warp::Moved => 1,
            Warp::Turned => 2,
            Warp::Sheared => 3,
        }),
        gm_params: moved.map(|moved| moved.by),
    }
}

fn grain(grain: &Grain) -> StdVideoAV1FilmGrain {
    StdVideoAV1FilmGrain {
        flags: StdVideoAV1FilmGrainFlags {
            _bitfield_align_1: [],
            _bitfield_1: StdVideoAV1FilmGrainFlags::new_bitfield_1(
                grain.chroma_follows_luma.into(),
                grain.overlaps.into(),
                grain.stays_in_limited_range.into(),
                grain.is_said_anew.into(),
                0,
            ),
        },
        grain_scaling_minus_8: grain.scaling_over_eight,
        ar_coeff_lag: grain.lag,
        ar_coeff_shift_minus_6: grain.weight_shift_over_six,
        grain_scale_shift: grain.scale_shift,
        grain_seed: grain.seed,
        film_grain_params_ref_idx: 0,
        num_y_points: grain.luma.count,
        point_y_value: grain.luma.at,
        point_y_scaling: grain.luma.scaled,
        num_cb_points: grain.blue.count,
        point_cb_value: grain.blue.at,
        point_cb_scaling: grain.blue.scaled,
        num_cr_points: grain.red.count,
        point_cr_value: grain.red.at,
        point_cr_scaling: grain.red.scaled,
        ar_coeffs_y_plus_128: grain.weights_of_luma.map(u8::cast_signed),
        ar_coeffs_cb_plus_128: grain.weights_of_blue.map(u8::cast_signed),
        ar_coeffs_cr_plus_128: grain.weights_of_red.map(u8::cast_signed),
        cb_mult: grain.blue_mingled.by,
        cb_luma_mult: grain.blue_mingled.by_luma,
        cb_offset: grain.blue_mingled.offset,
        cr_mult: grain.red_mingled.by,
        cr_luma_mult: grain.red_mingled.by_luma,
        cr_offset: grain.red_mingled.offset,
    }
}

struct Laid {
    starts: Vec<u16>,
    less_one: Vec<u16>,
}

impl Laid {
    fn of(sides: &[u16], tools: &Tools) -> Self {
        let each = if tools.large_blocks {
            BLOCKS_OF_FOUR_IN_A_LARGE_ONE
        } else {
            BLOCKS_OF_FOUR_IN_A_SMALL_ONE
        };

        let mut starts = vec![0];
        let mut at = 0u16;

        for side in sides {
            at = at.saturating_add(side.saturating_mul(each));
            starts.push(at);
        }

        Self {
            starts,
            less_one: sides.iter().map(|side| side.saturating_sub(1)).collect(),
        }
    }
}

fn tiled(tiles: &Tiles, across: &Laid, down: &Laid) -> StdVideoAV1TileInfo {
    StdVideoAV1TileInfo {
        flags: StdVideoAV1TileInfoFlags {
            _bitfield_align_1: [],
            _bitfield_1: StdVideoAV1TileInfoFlags::new_bitfield_1(0, 0),
        },
        TileCols: tiles.across.len() as u8,
        TileRows: tiles.down.len() as u8,
        context_update_tile_id: tiles.context_from,
        tile_size_bytes_minus_1: tiles.bytes_of_a_size.saturating_sub(1),
        reserved1: [0; 7],
        pMiColStarts: across.starts.as_ptr(),
        pMiRowStarts: down.starts.as_ptr(),
        pWidthInSbsMinus1: across.less_one.as_ptr(),
        pHeightInSbsMinus1: down.less_one.as_ptr(),
    }
}

fn marked(picture: &Picture) -> StdVideoDecodeAV1PictureInfoFlags {
    let restores_chroma = picture.restored.with[1..]
        .iter()
        .any(|with| *with != Restoring::Nothing);

    StdVideoDecodeAV1PictureInfoFlags {
        _bitfield_align_1: [],
        _bitfield_1: StdVideoDecodeAV1PictureInfoFlags::new_bitfield_1(
            picture.resists_errors.into(),
            (!picture.updates_contexts_as_read).into(),
            picture.narrowed.is_some().into(),
            picture.rendered_otherwise.into(),
            picture.screen_content.into(),
            (picture.interpolated == EVERY_BLOCK_CHOOSES_ITS_FILTER).into(),
            picture.integer_motion.into(),
            picture.sized_otherwise.into(),
            picture.tells_when_it_leaves.into(),
            picture.copies_within.into(),
            picture.refers_shortly.into(),
            picture.precise_motion.into(),
            picture.motion_modes_switch.into(),
            picture.motion_from_references.into(),
            (!picture.updates_contexts_at_its_end).into(),
            picture.warps.into(),
            picture.fewer_transforms.into(),
            picture.compounds.into(),
            picture.skips.is_some().into(),
            picture.varied.by_quantizer.is_some().into(),
            picture.varied.by_filter.is_some().into(),
            picture.varied.each_filter.into(),
            picture.segmented.is_enabled.into(),
            picture.segmented.updates_the_map.into(),
            picture.segmented.updates_by_time.into(),
            picture.segmented.updates_the_data.into(),
            picture.restored.is_used().into(),
            restores_chroma.into(),
            picture.grain.is_some().into(),
            0,
        ),
    }
}

pub fn picture<T>(
    picture: &Picture,
    tools: &Tools,
    work: impl FnOnce(&StdVideoDecodeAV1PictureInfo) -> T,
) -> T {
    let across = Laid::of(&picture.tiles.across, tools);
    let down = Laid::of(&picture.tiles.down, tools);

    let tiled = tiled(&picture.tiles, &across, &down);
    let quantized = quantized(&picture.quantized);
    let segmented = StdVideoAV1Segmentation {
        FeatureEnabled: picture.segmented.enabled,
        FeatureData: picture.segmented.data,
    };
    let deblocked = deblocked(&picture.deblocked);
    let directed = StdVideoAV1CDEF {
        cdef_damping_minus_3: picture.directed.damping_over_three,
        cdef_bits: picture.directed.bits,
        cdef_y_pri_strength: picture.directed.luma.map(|[first, _]| first),
        cdef_y_sec_strength: picture.directed.luma.map(|[_, second]| second),
        cdef_uv_pri_strength: picture.directed.chroma.map(|[first, _]| first),
        cdef_uv_sec_strength: picture.directed.chroma.map(|[_, second]| second),
    };
    let restored = restored(&picture.restored);
    let moved = moved(&picture.moved);
    let grained = picture.grain.as_ref().map(grain);

    let mut expected = [0; NAMES];

    expected[1..].copy_from_slice(&picture.expected);

    work(&StdVideoDecodeAV1PictureInfo {
        flags: marked(picture),
        frame_type: picture.kind.numbered().into(),
        current_frame_id: picture.number,
        OrderHint: picture.order,
        primary_ref_frame: picture.primary,
        refresh_frame_flags: picture.refreshes,
        reserved1: 0,
        interpolation_filter: picture.interpolated.into(),
        TxMode: match picture.transforms {
            Transforms::Smallest => 0,
            Transforms::Largest => 1,
            Transforms::Chosen => 2,
        },
        delta_q_res: picture.varied.by_quantizer.unwrap_or(0),
        delta_lf_res: picture.varied.by_filter.unwrap_or(0),
        SkipModeFrame: picture.skips.unwrap_or_default(),
        coded_denom: picture.narrowed.unwrap_or(0),
        reserved2: [0; 3],
        OrderHints: picture.orders,
        expectedFrameId: expected,
        pTileInfo: &raw const tiled,
        pQuantization: &raw const quantized,
        pSegmentation: &raw const segmented,
        pLoopFilter: &raw const deblocked,
        pCDEF: &raw const directed,
        pLoopRestoration: &raw const restored,
        pGlobalMotion: &raw const moved,
        pFilmGrain: grained.as_ref().map_or(ptr::null(), ptr::from_ref),
    })
}

pub fn reference(picture: &Picture) -> StdVideoDecodeAV1ReferenceInfo {
    StdVideoDecodeAV1ReferenceInfo {
        flags: StdVideoDecodeAV1ReferenceInfoFlags {
            _bitfield_align_1: [],
            _bitfield_1: StdVideoDecodeAV1ReferenceInfoFlags::new_bitfield_1(
                (!picture.updates_contexts_at_its_end).into(),
                picture.segmented.is_enabled.into(),
                0,
            ),
        },
        frame_type: picture.kind.numbered(),
        RefFrameSignBias: picture.lies_ahead,
        OrderHint: picture.order,
        SavedOrderHints: picture.orders,
    }
}
