use laurus_platform::Size;
use laurus_render::shaders::Pattern;
use laurus_vk::{Format, Graph, Recorder};

use crate::{Bench, gpu_is_skipped};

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

fn pictures_alive_at_once(bench: &mut Bench, recorder: &mut Recorder, count: usize, size: Size) {
    let pushed = Pattern { headroom: 1.0 }.bytes();
    let mut graph = Graph::new();

    let filled: Vec<_> = (0..count)
        .map(|_| {
            let picture = graph.picture(size, Format::FourFloats);

            graph.fill(picture, &bench.pattern, &pushed).picture()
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

    let just_opened = bench.device.memory();

    bench.painted(SMALL, 1.0);

    let held = bench.device.memory();
    let mut second = bench.another_recorder();

    pictures_alive_at_once(&mut bench, &mut second, 1, SMALL);

    let held_by_two = bench.device.memory();

    assert!(held.used >= BYTES_OF_A_SMALL_PICTURE, "{held:?}");
    assert!(held.reserved >= held.used);
    assert_eq!(held_by_two.used, 2 * held.used - just_opened.used);

    drop(second);

    assert_eq!(bench.device.memory(), held);

    let Bench {
        recorder,
        pattern,
        shown,
        device,
        instance,
    } = bench;

    drop(recorder);
    drop(pattern);
    drop(shown);

    assert_eq!(device.memory(), just_opened);
    assert_eq!(instance.complaints().heard, 0);
}

#[test]
fn small_things_share_the_blocks_already_reserved() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();

    let just_opened = bench.device.memory();
    let mut recorder = bench.another_recorder();

    pictures_alive_at_once(&mut bench, &mut recorder, 1, SMALL);

    let with_one = bench.device.memory();

    pictures_alive_at_once(&mut bench, &mut recorder, 9, SMALL);

    let with_nine = bench.device.memory();

    assert_eq!(with_nine.reserved, with_one.reserved);
    assert_eq!(
        with_nine.used - just_opened.used,
        9 * (with_one.used - just_opened.used)
    );

    drop(recorder);
    bench.heard_nothing();
}

#[test]
fn what_is_larger_than_a_block_is_given_one_of_its_own() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();

    bench.painted(SMALL, 1.0);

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
fn an_image_no_graph_uses_any_more_is_given_back_once_its_last_frame_has_landed() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();

    let mut recorder = bench.another_recorder();

    pictures_alive_at_once(&mut bench, &mut recorder, 1, SMALL);

    let holding_the_small = bench.device.memory();

    pictures_alive_at_once(&mut bench, &mut recorder, 1, LARGER);

    let holding_the_larger = bench.device.memory();

    pictures_alive_at_once(&mut bench, &mut recorder, 1, SMALL);

    assert!(holding_the_larger.used > holding_the_small.used);
    assert_eq!(bench.device.memory(), holding_the_small);

    drop(recorder);
    bench.heard_nothing();
}
