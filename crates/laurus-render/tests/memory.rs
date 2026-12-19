use laurus_color::ImageDescription;
use laurus_platform::Size;
use laurus_vk::{Graph, MemoryUse, Recorder};

use crate::{Bench, encoding, gpu_is_skipped};

const SMALL: Size = Size {
    width: 64,
    height: 64,
};
const BYTES_OF_A_SMALL_PICTURE: u64 = 64 * 64 * 16;
const LARGER: Size = Size {
    width: 128,
    height: 128,
};
const LARGER_THAN_A_BLOCK: Size = Size {
    width: 2200,
    height: 2000,
};
const BYTES_OF_THE_LARGEST_PICTURE: u64 = 2200 * 2000 * 16;
const RUNS_THAT_CLEAR_EVERY_FRAME_IN_FLIGHT: usize = 3;

fn pictures_alive_at_once(bench: &mut Bench, recorder: &mut Recorder, count: usize, size: Size) {
    let pushed = encoding(&ImageDescription::UNDESCRIBED);
    let mut graph = Graph::new();

    let filled: Vec<_> = (0..count)
        .map(|_| {
            let picture = graph.picture(size);

            graph.fill(picture, &bench.pipeline, &pushed)
        })
        .collect();

    for picture in filled {
        graph.read(picture);
    }

    assert_eq!(
        recorder.run(graph).expect("a graph that ran").images(),
        count
    );
}

#[test]
fn what_is_dropped_gives_its_memory_back_and_the_blocks_with_it() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();

    assert_eq!(bench.device.memory(), MemoryUse::default());

    bench.drawn(SMALL, &ImageDescription::UNDESCRIBED);

    let held = bench.device.memory();
    let mut second = bench.another_recorder();

    pictures_alive_at_once(&mut bench, &mut second, 1, SMALL);

    let held_by_two = bench.device.memory();

    assert!(held.used >= BYTES_OF_A_SMALL_PICTURE, "{held:?}");
    assert!(held.reserved >= held.used);
    assert_eq!(held_by_two.used, 2 * held.used);

    drop(second);

    assert_eq!(bench.device.memory(), held);

    let Bench {
        recorder,
        pipeline,
        device,
        instance,
    } = bench;

    drop(recorder);
    drop(pipeline);

    assert_eq!(device.memory(), MemoryUse::default());
    assert_eq!(instance.complaints().heard, 0);
}

#[test]
fn small_things_share_the_blocks_already_reserved() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();

    let mut recorder = bench.another_recorder();

    pictures_alive_at_once(&mut bench, &mut recorder, 1, SMALL);

    let with_one = bench.device.memory();

    pictures_alive_at_once(&mut bench, &mut recorder, 9, SMALL);

    let with_nine = bench.device.memory();

    assert_eq!(with_nine.reserved, with_one.reserved);
    assert_eq!(with_nine.used, 9 * with_one.used);

    drop(recorder);
    bench.heard_nothing();
}

#[test]
fn what_is_larger_than_a_block_is_given_one_of_its_own() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();

    bench.drawn(SMALL, &ImageDescription::UNDESCRIBED);

    let before = bench.device.memory();
    let mut recorder = bench.another_recorder();

    pictures_alive_at_once(&mut bench, &mut recorder, 1, LARGER_THAN_A_BLOCK);

    let after = bench.device.memory();

    assert!(
        after.reserved - before.reserved >= BYTES_OF_THE_LARGEST_PICTURE,
        "{before:?} {after:?}"
    );
    assert!(after.used - before.used >= BYTES_OF_THE_LARGEST_PICTURE);

    drop(recorder);

    assert_eq!(bench.device.memory(), before);

    bench.heard_nothing();
}

#[test]
fn an_image_no_graph_uses_any_more_is_retired_and_then_given_back() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();

    let mut recorder = bench.another_recorder();

    pictures_alive_at_once(&mut bench, &mut recorder, 1, SMALL);

    let holding_the_small = bench.device.memory();

    pictures_alive_at_once(&mut bench, &mut recorder, 1, LARGER);

    let just_replaced = bench.device.memory();

    for _ in 0..RUNS_THAT_CLEAR_EVERY_FRAME_IN_FLIGHT {
        pictures_alive_at_once(&mut bench, &mut recorder, 1, LARGER);
    }

    let holding_the_larger = bench.device.memory();

    for _ in 0..=RUNS_THAT_CLEAR_EVERY_FRAME_IN_FLIGHT {
        pictures_alive_at_once(&mut bench, &mut recorder, 1, SMALL);
    }

    assert_eq!(
        just_replaced.used,
        holding_the_small.used + holding_the_larger.used
    );
    assert!(holding_the_larger.used > holding_the_small.used);
    assert_eq!(bench.device.memory(), holding_the_small);

    drop(recorder);
    bench.heard_nothing();
}
