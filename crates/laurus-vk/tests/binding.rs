use laurus_platform::Size;
use laurus_vk::{Canvas, Compute, Error, Format, Graph, Misdeclared, Pipeline, Sampler};

use crate::{
    Bench, filled, gpu_is_skipped, grown,
    shaders::{Grid, blurred, count, grow},
};

const SIZE: Size = Size {
    width: 19,
    height: 7,
};
const DARK: [f32; 4] = [0.0, 0.25, 0.5, 1.0];
const BRIGHT: [f32; 4] = [2.0, 4.0, 8.0, 1.0];

#[test]
fn a_shader_that_stores_builds_upon_what_was_drawn_before_it() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();
    let mut graph = Graph::new();

    let drawn = filled(&mut graph, &bench.flat, SIZE, DARK);
    let once = grown(&mut graph, &bench.grow, SIZE, drawn, [1.0, 0.0, 0.0, 0.0]);
    let twice = grown(&mut graph, &bench.grow, SIZE, once, [1.0, 2.0, 0.0, 0.0]);
    let reading = graph.read(twice);
    let ran = bench.recorder.run(graph).expect("a graph that ran");

    let pixels = ran.pixels(reading);

    assert_eq!(pixels.len(), 19 * 7);
    assert!(pixels.iter().all(|pixel| *pixel == [2.0, 2.25, 0.5, 1.0]));
    assert_eq!((ran.passes(), ran.images()), (4, 1));

    bench.heard_nothing();
}

#[test]
fn a_shader_writes_records_from_bytes_it_is_given() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();

    let count =
        Compute::new(&bench.device, &count::PROGRAM, &count::COMPUTE_MAIN).expect("a pipeline");
    let carried: Vec<u8> = (0..SIZE.width)
        .flat_map(|across| (across * across).to_ne_bytes())
        .collect();
    let mut graph = Graph::new();

    let records = graph.records(19 * 8 * 12);
    let mut pass = graph.compute(&count, SIZE, &Grid { width: 19 }.bytes());

    pass.is_given(count::bound::CARRIED, &carried);

    let counted = pass.writes_records(count::bound::COUNTED, records);
    let reading = graph.read_records(counted);
    let ran = bench.recorder.run(graph).expect("a graph that ran");

    let (words, _) = ran.bytes(reading).as_chunks::<4>();
    let words: Vec<u32> = words.iter().copied().map(u32::from_ne_bytes).collect();

    for down in 0..8 {
        for across in 0..19 {
            let at = (down * 19 + across) as usize * 3;

            assert_eq!(words[at..at + 3], [across, down, across * across]);
        }
    }

    drop(count);
    bench.heard_nothing();
}

#[test]
fn records_read_once_they_land_are_there_when_their_frame_comes_round_again() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();

    let count =
        Compute::new(&bench.device, &count::PROGRAM, &count::COMPUTE_MAIN).expect("a pipeline");
    let widths = [8, 16, 24, 32, 40];
    let mut heard = Vec::new();

    for width in widths {
        let over = Size { width, height: 8 };
        let carried: Vec<u8> = (0..width).flat_map(u32::to_ne_bytes).collect();
        let mut graph = Graph::new();

        let records = graph.records(u64::from(width) * 8 * 12);
        let mut pass = graph.compute(&count, over, &Grid { width }.bytes());

        pass.is_given(count::bound::CARRIED, &carried);

        let counted = pass.writes_records(count::bound::COUNTED, records);

        graph.read_records_once_they_land(counted, u64::from(width));
        bench.recorder.run(graph).expect("a graph that ran");
        heard.push(bench.recorder.landed().to_vec());
    }

    assert!(heard[..2].iter().all(Vec::is_empty));

    for (heard, width) in heard[2..].iter().zip(widths) {
        let second_row = width as usize * 12;

        assert_eq!(heard.len(), 1);
        assert_eq!(heard[0].named, u64::from(width));
        assert_eq!(heard[0].bytes().len(), second_row * 8);
        assert_eq!(heard[0].bytes()[second_row..][4..8], 1_u32.to_ne_bytes());
    }

    drop(count);
    bench.heard_nothing();
}

#[test]
fn a_picture_is_sampled_by_the_pass_that_reads_it() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();

    let blur = Pipeline::filling(
        &Canvas::of_pictures(&bench.device, Format::FourHalves),
        &blurred::PROGRAM,
        &blurred::VERTEX_MAIN,
        &blurred::FRAGMENT_MAIN,
    )
    .expect("a pipeline");
    let mut graph = Graph::new();

    let sharp = filled(&mut graph, &bench.flat, SIZE, BRIGHT);
    let into = graph.picture(
        Size {
            width: 4,
            height: 2,
        },
        Format::FourHalves,
    );

    let shrunk = graph
        .fill(into, &blur, &[])
        .reads(blurred::bound::SHARP, sharp)
        .samples_with(blurred::bound::SMOOTH, Sampler::SmoothHeldAtTheEdge)
        .picture();
    let reading = graph.read(shrunk);
    let ran = bench.recorder.run(graph).expect("a graph that ran");

    let (halves, _) = ran.bytes(reading).as_chunks::<2>();
    let halves: Vec<u16> = halves.iter().copied().map(u16::from_ne_bytes).collect();

    assert_eq!(halves.len(), 4 * 2 * 4);
    assert!(
        halves
            .chunks(4)
            .all(|pixel| pixel == [0x4000, 0x4400, 0x4800, 0x3c00])
    );

    drop(blur);
    bench.heard_nothing();
}

#[test]
fn a_pass_that_does_not_bind_what_its_program_declares_is_refused() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();

    let mut nothing_given = Graph::new();

    let drawn = filled(&mut nothing_given, &bench.flat, SIZE, DARK);
    let upon = nothing_given
        .compute(&bench.grow, SIZE, &[])
        .writes_upon(grow::bound::GROWN, drawn);

    nothing_given.read(upon);

    let mut another_kind = Graph::new();

    let drawn = filled(&mut another_kind, &bench.flat, SIZE, DARK);
    let blank = another_kind.picture(SIZE, Format::FourFloats);
    let mut pass = another_kind.compute(&bench.grow, SIZE, &[]);

    pass.reads(grow::bound::GROWTH, drawn);

    let upon = pass.writes(grow::bound::GROWN, blank);

    another_kind.read(upon);

    let mut not_there = Graph::new();

    let drawn = filled(&mut not_there, &bench.flat, SIZE, DARK);
    let mut pass = not_there.compute(&bench.grow, SIZE, &[]);

    pass.is_given(grow::bound::GROWTH, &[0; 16])
        .is_given(blurred::bound::SMOOTH, &[0; 16]);

    let upon = pass.writes_upon(grow::bound::GROWN, drawn);

    not_there.read(upon);

    let nothing_given = bench.recorder.run(nothing_given);
    let another_kind = bench.recorder.run(another_kind);
    let not_there = bench.recorder.run(not_there);

    assert!(
        matches!(
            nothing_given,
            Err(Error::NothingBound {
                set: 0,
                binding: 1,
                ..
            })
        ),
        "{nothing_given:?}"
    );
    assert!(
        matches!(
            another_kind,
            Err(Error::BoundAsAnotherKind { set: 0, binding: 1 })
        ),
        "{another_kind:?}"
    );
    assert!(
        matches!(not_there, Err(Error::NotBoundHere { set: 0, binding: 1 })),
        "{not_there:?}"
    );

    bench.heard_nothing();
}

#[test]
fn what_no_pass_drew_cannot_be_built_upon() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();
    let mut graph = Graph::new();

    let blank = graph.picture(SIZE, Format::FourFloats);

    grown(&mut graph, &bench.grow, SIZE, blank, DARK);

    let refused = bench.recorder.run(graph);

    assert!(
        matches!(
            refused,
            Err(Error::Misdeclared {
                why: Misdeclared::ReadBeforeWritten
            })
        ),
        "{refused:?}"
    );

    bench.heard_nothing();
}

#[test]
fn a_picture_larger_than_the_device_draws_is_refused() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();
    let mut graph = Graph::new();
    let endless = Size {
        width: 1 << 20,
        height: 1,
    };

    let drawn = filled(&mut graph, &bench.flat, endless, DARK);

    graph.read(drawn);

    let refused = bench.recorder.run(graph);

    assert!(
        matches!(refused, Err(Error::PictureTooLarge { height: 1, .. })),
        "{refused:?}"
    );

    bench.heard_nothing();
}
