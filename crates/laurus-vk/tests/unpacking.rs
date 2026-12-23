use laurus_platform::Size;
use laurus_vk::{Compute, Format, Graph, Load, Pixels};

use crate::{
    Bench, gpu_is_skipped,
    shaders::{Unpacked, unpacked},
    specified,
};

const BLOCKS_ACROSS: usize = 64;
const MODES: usize = 8;
const PARTITIONS: usize = 64;
const NUMBERS_OF_THE_MODES_OF_LIGHT: [u8; 14] = [0, 1, 2, 3, 6, 7, 10, 11, 14, 15, 18, 22, 26, 30];
const NUMBERS_SAID_IN_TWO_BITS: u8 = 2;

fn any_bits(dice: &mut u128) -> u128 {
    *dice = dice
        .wrapping_mul(0x2360_ed05_1fc6_5da4_4385_df64_9fcc_f645)
        .wrapping_add(1);

    *dice ^ (*dice >> 64)
}

fn any_block_of(mode: usize, partition: usize, dice: &mut u128) -> [u8; 16] {
    let bits = any_bits(dice);
    let after_the_partition = mode + 1 + PARTITIONS.ilog2() as usize;

    (bits >> after_the_partition << after_the_partition
        | (partition as u128) << (mode + 1)
        | 1 << mode)
        .to_le_bytes()
}

fn any_block_of_light(mode: usize, dice: &mut u128) -> [u8; 16] {
    let number = NUMBERS_OF_THE_MODES_OF_LIGHT[mode % NUMBERS_OF_THE_MODES_OF_LIGHT.len()];
    let after_the_number = if number < NUMBERS_SAID_IN_TWO_BITS {
        2
    } else {
        5
    };

    (any_bits(dice) >> after_the_number << after_the_number | u128::from(number)).to_le_bytes()
}

fn unpacked_by_the_gpu(bench: &mut Bench, format: Format, blocks: &[[u8; 16]]) -> Vec<[f32; 4]> {
    let unpacks = Compute::new(&bench.device, &unpacked::PROGRAM, &unpacked::COMPUTE_MAIN)
        .expect("a pipeline");
    let across = BLOCKS_ACROSS * 4;
    let size = Size {
        width: across as u32,
        height: across as u32,
    };
    let mut load = Load::new(&bench.device);

    let texture = load
        .texture(&Pixels {
            format,
            size,
            levels: &[blocks.as_flattened()],
        })
        .expect("a texture");

    load.finish().expect("a load that landed");

    let mut graph = Graph::new();

    let blank = graph.picture(size, Format::FourFloats);
    let texture = Unpacked {
        texture: texture.slot(),
    };
    let mut pass = graph.compute(&unpacks, size, &texture.bytes());

    let shown = pass.writes(unpacked::bound::SHOWN, blank);
    let reading = graph.read(shown);
    let ran = bench.recorder.run(graph).expect("a graph that ran");

    let pixels = ran.pixels(reading).to_vec();

    drop(ran);
    drop(unpacks);

    pixels
}

fn pixel_of(block: usize, pixel: usize) -> usize {
    let (left, top) = (block % BLOCKS_ACROSS * 4, block / BLOCKS_ACROSS * 4);

    (top + pixel / 4) * BLOCKS_ACROSS * 4 + left + pixel % 4
}

#[test]
fn a_block_of_any_mode_is_unpacked_by_the_gpu_as_the_specification_says() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();
    let mut dice = 1;

    let blocks: Vec<_> = (0..BLOCKS_ACROSS * BLOCKS_ACROSS)
        .map(|block| any_block_of(block % MODES, block / MODES % PARTITIONS, &mut dice))
        .collect();
    let pixels = unpacked_by_the_gpu(&mut bench, Format::FourChannelBlocks, &blocks);

    for (at, block) in blocks.iter().enumerate() {
        for (pixel, said) in specified::unpacked(*block).into_iter().enumerate() {
            let shown = pixels[pixel_of(at, pixel)];

            assert_eq!(
                shown.map(|part| (part * 255.0).round() as u8),
                said,
                "mode {}, pixel {pixel} of {block:02x?}",
                at % MODES
            );
        }
    }

    bench.heard_nothing();
}

#[test]
fn a_block_of_light_of_any_mode_is_unpacked_by_the_gpu_as_by_what_its_encoder_is_tried_with() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();
    let mut dice = 1;

    let blocks: Vec<_> = (0..BLOCKS_ACROSS * BLOCKS_ACROSS)
        .map(|block| any_block_of_light(block, &mut dice))
        .collect();
    let pixels = unpacked_by_the_gpu(&mut bench, Format::LightBlocks, &blocks);

    for (at, block) in blocks.iter().enumerate() {
        let mut said = [[0.0; 3]; 16];

        bcdec_rs::bc6h_float(block, said.as_flattened_mut(), 4 * 3, false);

        for (pixel, [red, green, blue]) in said.into_iter().enumerate() {
            assert_eq!(
                pixels[pixel_of(at, pixel)],
                [red, green, blue, 1.0],
                "pixel {pixel} of {block:02x?}"
            );
        }
    }

    bench.heard_nothing();
}
