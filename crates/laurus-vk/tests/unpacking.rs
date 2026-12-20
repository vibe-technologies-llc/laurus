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

fn any_block_of(mode: usize, partition: usize, dice: &mut u128) -> [u8; 16] {
    *dice = dice
        .wrapping_mul(0x2360_ed05_1fc6_5da4_4385_df64_9fcc_f645)
        .wrapping_add(1);

    let bits = *dice ^ (*dice >> 64);
    let after_the_partition = mode + 1 + PARTITIONS.ilog2() as usize;

    (bits >> after_the_partition << after_the_partition
        | (partition as u128) << (mode + 1)
        | 1 << mode)
        .to_le_bytes()
}

#[test]
fn a_block_of_any_mode_is_unpacked_by_the_gpu_as_the_specification_says() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();

    let unpacks = Compute::new(&bench.device, &unpacked::PROGRAM, &unpacked::COMPUTE_MAIN)
        .expect("a pipeline");
    let across = BLOCKS_ACROSS * 4;
    let size = Size {
        width: across as u32,
        height: across as u32,
    };
    let mut dice = 1;

    let blocks: Vec<_> = (0..BLOCKS_ACROSS * BLOCKS_ACROSS)
        .map(|block| any_block_of(block % MODES, block / MODES % PARTITIONS, &mut dice))
        .collect();
    let mut load = Load::new(&bench.device);

    let texture = load
        .texture(&Pixels {
            format: Format::FourChannelBlocks,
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

    let pixels = ran.pixels(reading);

    for (at, block) in blocks.iter().enumerate() {
        let (left, top) = (at % BLOCKS_ACROSS * 4, at / BLOCKS_ACROSS * 4);

        for (pixel, said) in specified::unpacked(*block).into_iter().enumerate() {
            let shown = pixels[(top + pixel / 4) * across + left + pixel % 4];

            assert_eq!(
                shown.map(|part| (part * 255.0).round() as u8),
                said,
                "mode {}, pixel {pixel} of {block:02x?}",
                at % MODES
            );
        }
    }

    drop(unpacks);
    bench.heard_nothing();
}
