use std::{collections::BTreeSet, num::NonZeroU64, sync::Arc, thread, time::Duration};

use laurus_core::{Edge, Edges, Filter, Sampling};
use laurus_platform::Size;
use laurus_vk::{
    BYTES_OF_A_COUNT, BYTES_OF_A_WRITTEN_DRAW, Bend, Bending, Bottom, Bottoms, Clip, Compute,
    Counted, Device, Draw, Error, Format, Graph, Heap, IndicesIn, Kept, Load, Misdeclared, Over,
    Pace, Pass, Pixels, Placed, Raster, Recorder, Records, Sampler, Texture, Then, Traced,
    Triangles,
};

use crate::{
    Bench, gpu_is_skipped,
    shaders::{
        Asked, Chosen, Looked, Placing, Step, Strewing, Strided, Sway, copied, drawn, edged,
        follow, strewn, struck, swayed, textured,
    },
};

const SIZE: Size = Size {
    width: 64,
    height: 48,
};
const HEAP: u64 = 1 << 20;
const BYTES_A_CORNER: u32 = 8;
const AT_A_CORNER: u64 = 8;
const AT_AN_INDEX: u64 = 4;
const A_SQUARE: [[f32; 3]; 4] = [
    [-0.9, -0.9, 0.0],
    [0.9, -0.9, 0.5],
    [-0.9, 0.9, 0.5],
    [0.9, 0.9, 1.0],
];
const ITS_INDICES: [u32; 6] = [0, 1, 2, 2, 1, 3];

struct Mesh {
    corners: Placed,
    indices: Placed,
    indices_in_half_words: Placed,
    bottom: Bottom,
}

fn bytes_of(corners: &[[f32; 3]]) -> Vec<u8> {
    corners
        .iter()
        .flat_map(|[x, y, z]| [*x, *y, *z, 0.0])
        .flat_map(|part| ((part * 32767.0).round() as i16).to_ne_bytes())
        .collect()
}

fn loaded(device: &Device, heap: &Heap) -> Mesh {
    let mut load = Load::new(device);
    let indices: Vec<u8> = ITS_INDICES
        .iter()
        .flat_map(|index| index.to_ne_bytes())
        .collect();

    let in_half_words: Vec<u8> = ITS_INDICES
        .iter()
        .flat_map(|index| (*index as u16).to_ne_bytes())
        .collect();

    let corners = load
        .place(heap, &bytes_of(&A_SQUARE), AT_A_CORNER)
        .expect("room for the corners");
    let indices = load
        .place(heap, &indices, AT_AN_INDEX)
        .expect("room for the indices");
    let indices_in_half_words = load
        .place(heap, &in_half_words, AT_AN_INDEX)
        .expect("room for the indices");

    let bottom = load
        .bottom(&Triangles {
            vertices: &corners,
            bytes_a_vertex: BYTES_A_CORNER,
            indices: &indices,
            first_triangle: 0,
            triangles: 2,
            is_opaque: true,
        })
        .expect("triangles to trace");

    assert!(!corners.has_landed() && !bottom.has_landed());

    load.finish().expect("a load that landed");

    assert!(corners.has_landed() && bottom.has_landed());

    Mesh {
        corners,
        indices,
        indices_in_half_words,
        bottom,
    }
}

fn scaled(scale: f32, by: [f32; 3]) -> [[f32; 4]; 3] {
    [
        [scale, 0.0, 0.0, by[0]],
        [0.0, scale, 0.0, by[1]],
        [0.0, 0.0, scale, by[2]],
    ]
}

fn by_columns(rows: [[f32; 4]; 3]) -> Placing {
    Placing {
        clip_from_object: [0, 1, 2, 3].map(|column| [0, 1, 2].map(|row| rows[row][column])),
    }
}

#[test]
fn what_is_rasterized_is_what_a_ray_through_the_pixel_hits() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();

    let heap = Heap::no_larger_than(&bench.device, HEAP).expect("a heap");
    let mesh = loaded(&bench.device, &heap);
    let raster = Raster::new(
        &bench.device,
        &drawn::PROGRAM,
        [&drawn::VERTEX_MAIN, &drawn::FRAGMENT_MAIN],
        &[Format::TwoUints],
        Some(Format::Depth),
    )
    .expect("a pipeline");
    let strike =
        Compute::new(&bench.device, &struck::PROGRAM, &struck::TRACE_MAIN).expect("a pipeline");
    let placed = [
        scaled(0.5, [0.0, 0.0, 0.1]),
        scaled(0.25, [0.3, 0.1, 0.4]),
        scaled(0.4, [-0.4, -0.3, 0.05]),
    ];
    let placings: Vec<u8> = placed
        .iter()
        .flat_map(|rows| by_columns(*rows).bytes())
        .collect();
    let looked = Looked {
        width: SIZE.width,
        height: SIZE.height,
        corners: u32::try_from(mesh.corners.offset()).expect("a small heap"),
    }
    .bytes();
    let first_index = u32::try_from(mesh.indices.offset() / 4).expect("a small heap");

    for _ in 0..3 {
        let mut graph = Graph::new();

        let blank = graph.picture(SIZE, Format::TwoUints);
        let far = graph.picture(SIZE, Format::Depth);
        let draws = (0..3)
            .map(|number| Draw {
                first_index,
                indices: 6,
                number,
                times: 1,
            })
            .collect();
        let mut pass = graph.raster(&raster, &heap, draws, &looked);

        pass.reads_heap(drawn::bound::HEAP, &heap)
            .is_given(drawn::bound::PLACINGS, &placings);

        let drawn = pass.draws_onto(blank, Over::Nothing);
        let depth = pass.tests_depth_in(far, Over::Nothing);

        let structure = graph.structure(
            (0..)
                .zip(&placed)
                .map(|(number, rows)| Traced {
                    of: &mesh.bottom,
                    rows: *rows,
                    number,
                    mask: 0xff,
                })
                .collect(),
        );
        let blank = graph.picture(SIZE, Format::TwoUints);
        let mut pass = graph.compute(&strike, SIZE, &looked);

        pass.traces(struck::bound::TRACED, structure);

        let struck = pass.writes(struck::bound::HIT, blank);

        let of_the_drawn = graph.read(drawn);
        let of_the_struck = graph.read(struck);
        let of_the_depth = graph.read(depth);
        let ran = bench.recorder.run(graph).expect("a graph that ran");

        let drawn = ran.bytes(of_the_drawn);
        let struck = ran.bytes(of_the_struck);
        let (pixels, _) = drawn.as_chunks::<8>();
        let covered = pixels.iter().filter(|pixel| **pixel != [0; 8]).count();
        let deep = ran
            .bytes(of_the_depth)
            .chunks(4)
            .filter(|depth| *depth != [0; 4])
            .count();
        let apart = pixels
            .iter()
            .zip(struck.as_chunks::<8>().0)
            .filter(|(drawn, struck)| drawn != struck)
            .count();

        assert!(covered > 500 && covered < pixels.len(), "{covered}");
        assert_eq!(deep, covered);
        assert!(apart * 200 < pixels.len(), "{apart} of {}", pixels.len());
        assert!((1..=3).all(|number: u32| {
            pixels
                .iter()
                .any(|pixel| pixel[..4] == number.to_ne_bytes())
        }));
    }

    drop(raster);
    drop(strike);
    drop(mesh);
    drop(heap);
    bench.heard_nothing();
}

#[test]
fn a_structure_over_some_of_the_triangles_beside_one_another_is_hit_where_they_are_drawn_alone() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();

    let heap = Heap::no_larger_than(&bench.device, HEAP).expect("a heap");
    let mesh = loaded(&bench.device, &heap);
    let raster = Raster::new(
        &bench.device,
        &drawn::PROGRAM,
        [&drawn::VERTEX_MAIN, &drawn::FRAGMENT_MAIN],
        &[Format::TwoUints],
        None,
    )
    .expect("a pipeline");
    let strike =
        Compute::new(&bench.device, &struck::PROGRAM, &struck::TRACE_MAIN).expect("a pipeline");
    let rows = scaled(0.5, [0.0, 0.0, 0.1]);
    let looked = Looked {
        width: SIZE.width,
        height: SIZE.height,
        corners: u32::try_from(mesh.corners.offset()).expect("a small heap"),
    }
    .bytes();
    let first_index = u32::try_from(mesh.indices.offset() / 4).expect("a small heap");
    let over = |first_triangle, triangles| Triangles {
        vertices: &mesh.corners,
        bytes_a_vertex: BYTES_A_CORNER,
        indices: &mesh.indices,
        first_triangle,
        triangles,
        is_opaque: true,
    };

    for (first_triangle, triangles) in [(0, 0), (0, 3), (1, 2), (2, 1), (u32::MAX, u32::MAX)] {
        assert!(matches!(
            Load::new(&bench.device).bottom(&over(first_triangle, triangles)),
            Err(Error::NoTriangles)
        ));
    }

    let mut seen = Vec::new();

    for (first_triangle, triangles) in [(0, 1), (1, 1), (0, 2)] {
        let mut load = Load::new(&bench.device);

        let bottom = load
            .bottom(&over(first_triangle, triangles))
            .expect("triangles to trace");

        load.finish().expect("a load that landed");

        let mut graph = Graph::new();

        let blank = graph.picture(SIZE, Format::TwoUints);
        let draws = vec![Draw {
            first_index: first_index + first_triangle * 3,
            indices: triangles * 3,
            number: 0,
            times: 1,
        }];
        let mut pass = graph.raster(&raster, &heap, draws, &looked);

        pass.reads_heap(drawn::bound::HEAP, &heap)
            .is_given(drawn::bound::PLACINGS, &by_columns(rows).bytes());

        let drawn = pass.draws_onto(blank, Over::Nothing);

        let structure = graph.structure(vec![Traced {
            of: &bottom,
            rows,
            number: 0,
            mask: 0xff,
        }]);
        let blank = graph.picture(SIZE, Format::TwoUints);
        let mut pass = graph.compute(&strike, SIZE, &looked);

        pass.traces(struck::bound::TRACED, structure);

        let struck = pass.writes(struck::bound::HIT, blank);

        let [of_the_drawn, of_the_struck] = [drawn, struck].map(|picture| graph.read(picture));
        let ran = bench.recorder.run(graph).expect("a graph that ran");

        let Compared { covered, apart, .. } =
            compared(ran.bytes(of_the_drawn), ran.bytes(of_the_struck));

        assert!(apart * 20 < covered, "{apart} of {covered}");

        seen.push(covered);
    }

    assert!(seen[0] > 100 && seen[1] > 100, "{seen:?}");
    assert_eq!(seen[0] + seen[1], seen[2]);

    drop(raster);
    drop(strike);
    drop(mesh);
    drop(heap);
    bench.heard_nothing();
}

const BYTES_STANDING: u64 = 64;
const TWO_AT_MOST: Counted = Counted {
    first: 0,
    most: 2,
    count_at: 1,
    indices: IndicesIn::Words,
};
const ONE_IN_WORDS_AND_ONE_IN_HALF_WORDS: [Counted; 2] = [
    Counted {
        most: 1,
        ..TWO_AT_MOST
    },
    Counted {
        first: 1,
        most: 1,
        indices: IndicesIn::HalfWords,
        ..TWO_AT_MOST
    },
];

#[test]
fn what_a_pass_strews_about_is_drawn_at_once_and_traced_where_it_was_strewn() {
    if gpu_is_skipped() {
        return;
    }

    const COUNT: u32 = 16;

    let mut bench = Bench::set_up();

    let heap = Heap::no_larger_than(&bench.device, HEAP).expect("a heap");
    let mesh = loaded(&bench.device, &heap);
    let raster = Raster::new(
        &bench.device,
        &drawn::PROGRAM,
        [&drawn::VERTEX_MAIN, &drawn::FRAGMENT_MAIN],
        &[Format::TwoUints],
        Some(Format::Depth),
    )
    .expect("a pipeline");
    let [strew, strike] = [
        (&strewn::PROGRAM, &strewn::STREW_MAIN),
        (&struck::PROGRAM, &struck::TRACE_MAIN),
    ]
    .map(|(program, entry)| Compute::new(&bench.device, program, entry).expect("a pipeline"));
    let address = mesh.bottom.address().expect("it has landed");
    let looked = Looked {
        width: SIZE.width,
        height: SIZE.height,
        corners: u32::try_from(mesh.corners.offset()).expect("a small heap"),
    }
    .bytes();

    let in_words = u32::try_from(mesh.indices.offset() / 4).expect("a small heap");
    let in_half_words =
        u32::try_from(mesh.indices_in_half_words.offset() / 2).expect("a small heap");

    let strewing = |said: u32, each: &[Counted]| Strewing {
        bottom: [address as u32, (address >> 32) as u32],
        count: COUNT,
        first_indices: match each {
            [_, _] => [in_words, in_half_words],
            _ => [in_words; 2],
        },
        said,
    };
    let strewn_in = |graph: &mut Graph<'_>, room: u32| {
        let placings = graph.records(u64::from(COUNT) * size_of::<Placing>() as u64);
        let standing = graph.records(u64::from(room) * BYTES_STANDING);

        let drawn = graph.records(2 * BYTES_OF_A_WRITTEN_DRAW);
        let counts = graph.records(2 * BYTES_OF_A_COUNT);

        (placings, standing, drawn, counts)
    };

    let mut bottoms = Bottoms::new(&bench.device);

    bottoms.hold(&mesh.bottom).expect("a bottom that landed");

    let in_words_alone = &[TWO_AT_MOST][..];
    let in_both = &ONE_IN_WORDS_AND_ONE_IN_HALF_WORDS[..];

    for (said, each, covers) in [
        (None, in_words_alone, COUNT),
        (Some(2), in_words_alone, COUNT),
        (Some(9), in_words_alone, COUNT),
        (Some(1), in_words_alone, 8),
        (Some(1), in_both, COUNT),
    ] {
        let strewing = strewing(said.unwrap_or(0), each);
        let mut graph = Graph::new();

        let (placings, standing, drawn, counts) = strewn_in(&mut graph, COUNT);
        let over = Size {
            width: COUNT,
            height: 1,
        };
        let mut pass = graph.compute(&strew, over, &strewing.bytes());

        let placings = pass.writes_records(strewn::bound::PLACINGS, placings);
        let standing = pass.writes_records(strewn::bound::STANDING, standing);
        let written = pass.writes_records(strewn::bound::DRAWN, drawn);
        let counts = pass.writes_records(strewn::bound::COUNTS, counts);

        let blank = graph.picture(SIZE, Format::TwoUints);
        let far = graph.picture(SIZE, Format::Depth);
        let draws = vec![Draw {
            first_index: in_words,
            indices: 6,
            number: 0,
            times: COUNT,
        }];
        let draws = if said.is_some() { Vec::new() } else { draws };
        let mut pass = graph.raster(&raster, &heap, draws, &looked);

        if said.is_some() {
            pass.draws_as_counted(written, counts, each);
        }

        pass.reads_heap(drawn::bound::HEAP, &heap)
            .reads_records(drawn::bound::PLACINGS, placings);

        let drawn = pass.draws_onto(blank, Over::Nothing);

        pass.tests_depth_in(far, Over::Nothing);

        let structure = graph.structure_of_records(standing, COUNT, vec![&bottoms]);
        let blank = graph.picture(SIZE, Format::TwoUints);
        let mut pass = graph.compute(&strike, SIZE, &looked);

        pass.traces(struck::bound::TRACED, structure);

        let struck = pass.writes(struck::bound::HIT, blank);

        let [of_the_drawn, of_the_struck] = [drawn, struck].map(|picture| graph.read(picture));
        let ran = bench.recorder.run(graph).expect("a graph that ran");

        let Compared { covered, apart, .. } =
            compared(ran.bytes(of_the_drawn), ran.bytes(of_the_struck));
        let numbers: BTreeSet<[u8; 4]> = ran
            .bytes(of_the_drawn)
            .as_chunks::<8>()
            .0
            .iter()
            .filter_map(|pixel| pixel.first_chunk().copied())
            .collect();

        assert_eq!(numbers.len(), covers as usize + 1);

        if covers == COUNT {
            assert!(covered > 1000, "{covered}");
            assert!(apart * 20 < covered, "{apart} of {covered}");
        }
    }

    let mut graph = Graph::new();

    let (_, standing, ..) = strewn_in(&mut graph, COUNT / 2);

    let _ = graph.structure_of_records(standing, COUNT, vec![&bottoms]);

    assert!(matches!(
        bench.recorder.run(graph),
        Err(Error::MoreStandThanWereWritten {
            count: COUNT,
            holds: 8
        })
    ));

    let refused = |bench: &mut Bench, declares: &dyn Fn(&mut Pass<'_, '_>, [Records; 2])| {
        let mut graph = Graph::new();

        let (_, _, drawn, counts) = strewn_in(&mut graph, COUNT);

        declares(
            &mut graph.raster(&raster, &heap, Vec::new(), &looked),
            [drawn, counts],
        );

        bench.recorder.run(graph).expect_err("it is refused")
    };

    assert!(matches!(
        refused(&mut bench, &|pass, [drawn, counts]| {
            pass.draws_as_counted(
                drawn,
                counts,
                &[Counted {
                    first: 1,
                    ..TWO_AT_MOST
                }],
            );
        }),
        Error::MoreIsDrawnThanWasWritten {
            first: 1,
            most: 2,
            holds: 2
        }
    ));
    assert!(matches!(
        refused(&mut bench, &|pass, [drawn, counts]| {
            pass.draws_as_counted(
                drawn,
                counts,
                &[Counted {
                    count_at: 2,
                    ..TWO_AT_MOST
                }],
            );
        }),
        Error::CountedPastTheEnd { at: 2, holds: 2 }
    ));
    assert!(matches!(
        refused(&mut bench, &|pass, [drawn, counts]| {
            pass.draws_as_counted(drawn, counts, &[TWO_AT_MOST]);
        }),
        Error::Misdeclared {
            why: Misdeclared::ReadBeforeWritten
        }
    ));

    drop(raster);
    drop(strew);
    drop(strike);
    drop(mesh);
    drop(heap);
    bench.heard_nothing();
}

struct Compared {
    middle: f32,
    covered: usize,
    apart: usize,
}

fn middle_of(drawn: &[[u8; 8]]) -> f32 {
    let columns: Vec<f32> = (0..SIZE.width)
        .cycle()
        .zip(drawn)
        .filter(|(_, pixel)| **pixel != [0; 8])
        .map(|(column, _)| column as f32)
        .collect();

    columns.iter().sum::<f32>() / columns.len() as f32
}

fn compared(drawn: &[u8], struck: &[u8]) -> Compared {
    let (drawn, _) = drawn.as_chunks::<8>();
    let (struck, _) = struck.as_chunks::<8>();

    Compared {
        middle: middle_of(drawn),
        covered: drawn.iter().filter(|pixel| **pixel != [0; 8]).count(),
        apart: drawn
            .iter()
            .zip(struck)
            .filter(|(drawn, struck)| drawn != struck)
            .count(),
    }
}

#[test]
fn a_mesh_that_is_bent_is_traced_where_it_is_drawn_frame_after_frame() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();

    let heap = Heap::no_larger_than(&bench.device, HEAP).expect("a heap");
    let mesh = loaded(&bench.device, &heap);
    let raster = Raster::new(
        &bench.device,
        &drawn::PROGRAM,
        [&drawn::VERTEX_MAIN, &drawn::FRAGMENT_MAIN],
        &[Format::TwoUints],
        Some(Format::Depth),
    )
    .expect("a pipeline");
    let strike =
        Compute::new(&bench.device, &struck::PROGRAM, &struck::TRACE_MAIN).expect("a pipeline");
    let sway =
        Compute::new(&bench.device, &swayed::PROGRAM, &swayed::COMPUTE_MAIN).expect("a pipeline");

    let rooms = [(); 2].map(|()| {
        heap.room(mesh.corners.bytes(), AT_A_CORNER)
            .expect("room to bend into")
    });
    let bending = Bending::new(
        &bench.device,
        &Triangles {
            vertices: &mesh.corners,
            bytes_a_vertex: BYTES_A_CORNER,
            indices: &mesh.indices,
            first_triangle: 0,
            triangles: 2,
            is_opaque: true,
        },
    )
    .expect("a structure to bend");
    let rows = scaled(1.0, [0.0; 3]);
    let placings = by_columns(rows).bytes();
    let word = |placed: &Placed| u32::try_from(placed.offset() / 4).expect("a small heap");
    let mut middles = Vec::new();

    for frame in 0..40_u32 {
        let room = &rooms[frame as usize % 2];
        let by = (frame as f32 * 0.4).sin() * 0.5;
        let looked = Looked {
            width: SIZE.width,
            height: SIZE.height,
            corners: word(room) * 4,
        }
        .bytes();
        let sways = |from: u32, into: u32, by: f32, scale: f32| {
            Sway {
                from,
                into,
                corners: 4,
                by,
                scale,
            }
            .bytes()
            .to_vec()
        };
        let mut graph = Graph::new();

        graph.bend(
            &sway,
            (swayed::bound::HEAP, &heap),
            vec![Bend {
                of: Some(&bending),
                into: room.clone(),
                over: Size {
                    width: 4,
                    height: 1,
                },
                pushed: sways(word(&mesh.corners), word(room), 0.0, 0.5),
                then: vec![Then {
                    over: Size {
                        width: 4,
                        height: 1,
                    },
                    pushed: sways(word(room), word(room), by, 1.0),
                }],
            }],
        );

        let blank = graph.picture(SIZE, Format::TwoUints);
        let far = graph.picture(SIZE, Format::Depth);
        let draws = vec![Draw {
            first_index: word(&mesh.indices),
            indices: 6,
            number: 0,
            times: 1,
        }];
        let mut pass = graph.raster(&raster, &heap, draws, &looked);

        pass.reads_heap(drawn::bound::HEAP, &heap)
            .is_given(drawn::bound::PLACINGS, &placings);

        let drawn = pass.draws_onto(blank, Over::Nothing);

        pass.tests_depth_in(far, Over::Nothing);

        let structure = graph.structure(vec![Traced {
            of: bending.bottom(),
            rows,
            number: 0,
            mask: 0xff,
        }]);
        let blank = graph.picture(SIZE, Format::TwoUints);
        let mut pass = graph.compute(&strike, SIZE, &looked);

        pass.traces(struck::bound::TRACED, structure);

        let struck = pass.writes(struck::bound::HIT, blank);
        let of_the_drawn = graph.read(drawn);
        let of_the_struck = graph.read(struck);
        let ran = bench.recorder.run(graph).expect("a graph that ran");

        let Compared {
            middle,
            covered,
            apart,
        } = compared(ran.bytes(of_the_drawn), ran.bytes(of_the_struck));
        let expected = (by * 0.5 + 0.5) * SIZE.width as f32 - 0.5;

        assert!(covered > 300, "{covered} in frame {frame}");
        assert!(
            apart * 20 < covered,
            "{apart} of {covered} in frame {frame}"
        );
        assert!(
            (middle - expected).abs() < 1.5,
            "{middle} for {expected} in frame {frame}"
        );

        middles.push(middle);
    }

    let most = middles.iter().copied().fold(f32::MIN, f32::max);
    let least = middles.iter().copied().fold(f32::MAX, f32::min);

    assert!(most - least > 25.0, "{least} to {most}");

    drop(raster);
    drop(strike);
    drop(sway);
    drop(bending);
    drop(rooms);
    drop(mesh);
    drop(heap);
    bench.heard_nothing();
}

#[test]
fn a_mesh_is_bent_once_a_graph_and_into_room_enough() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();

    let heap = Heap::no_larger_than(&bench.device, HEAP).expect("a heap");
    let mesh = loaded(&bench.device, &heap);
    let sway =
        Compute::new(&bench.device, &swayed::PROGRAM, &swayed::COMPUTE_MAIN).expect("a pipeline");
    let bending = Bending::new(
        &bench.device,
        &Triangles {
            vertices: &mesh.corners,
            bytes_a_vertex: BYTES_A_CORNER,
            indices: &mesh.indices,
            first_triangle: 0,
            triangles: 2,
            is_opaque: true,
        },
    )
    .expect("a structure to bend");
    let small = heap.room(8, AT_A_CORNER).expect("a little room");

    let large = heap
        .room(mesh.corners.bytes(), AT_A_CORNER)
        .expect("room enough");
    let bent = |into: &Placed| {
        vec![Bend {
            of: Some(&bending),
            into: into.clone(),
            over: Size {
                width: 4,
                height: 1,
            },
            pushed: Sway {
                from: 0,
                into: 0,
                corners: 0,
                by: 0.0,
                scale: 0.5,
            }
            .bytes()
            .to_vec(),
            then: Vec::new(),
        }]
    };
    let mut ran = |times: usize, into: &Placed| {
        let mut graph = Graph::new();

        for _ in 0..times {
            graph.bend(&sway, (swayed::bound::HEAP, &heap), bent(into));
        }

        let structure = graph.structure(vec![Traced {
            of: bending.bottom(),
            rows: scaled(1.0, [0.0; 3]),
            number: 0,
            mask: 0xff,
        }]);
        let blank = graph.picture(SIZE, Format::TwoUints);
        let looked = Looked {
            width: SIZE.width,
            height: SIZE.height,
            corners: 0,
        };
        let strike =
            Compute::new(&bench.device, &struck::PROGRAM, &struck::TRACE_MAIN).expect("a pipeline");
        let looked = looked.bytes();

        let mut pass = graph.compute(&strike, SIZE, &looked);

        pass.traces(struck::bound::TRACED, structure);

        let struck = pass.writes(struck::bound::HIT, blank);

        graph.read(struck);
        bench.recorder.run(graph).err()
    };

    let twice = ran(2, &large);
    let cramped = ran(1, &small);
    let once = ran(1, &large);

    assert!(matches!(twice, Some(Error::BentTwice)), "{twice:?}");
    assert!(
        matches!(cramped, Some(Error::BentIntoTooLittle)),
        "{cramped:?}"
    );
    assert!(once.is_none(), "{once:?}");
}

fn plain(load: &mut Load, levels: &[&[u8]], size: Size) -> Result<Texture, Error> {
    load.texture(&Pixels {
        format: Format::FourBytes,
        size,
        levels,
    })
}

fn sampled(bench: &mut Bench, pipeline: &Compute, chosen: Chosen) -> [f32; 4] {
    let size = Size {
        width: 8,
        height: 8,
    };
    let mut graph = Graph::new();

    let blank = graph.picture(size, Format::FourFloats);
    let mut pass = graph.compute(pipeline, size, &chosen.bytes());

    pass.samples_with(textured::bound::REPEATED, Sampler::SmoothRepeated);

    let shown = pass.writes(textured::bound::SHOWN, blank);
    let reading = graph.read(shown);
    let pixels = bench
        .recorder
        .run(graph)
        .expect("a graph that ran")
        .pixels(reading);

    assert!(pixels.iter().all(|pixel| *pixel == pixels[0]));

    pixels[0]
}

fn is_sampled_by_its_slot_once_it_is(finished: impl FnOnce(Load) -> Result<(), Error>) {
    let mut bench = Bench::set_up();

    let pipeline = Compute::new(&bench.device, &textured::PROGRAM, &textured::COMPUTE_MAIN)
        .expect("a pipeline");
    let size = Size {
        width: 4,
        height: 2,
    };
    let mut load = Load::new(&bench.device);

    let red = plain(
        &mut load,
        &[
            &[255, 0, 0, 255].repeat(8),
            &[0, 255, 0, 255].repeat(2),
            &[0, 0, 255, 255],
        ],
        size,
    )
    .expect("a texture");
    let other = plain(&mut load, &[&[0, 0, 0, 255].repeat(8)], size).expect("a texture");
    let chosen = |texture: u32, level: f32| Chosen { texture, level };
    let slot = red.slot();

    let before_it_landed = sampled(&mut bench, &pipeline, chosen(slot, 0.0));

    finished(load).expect("a load that landed");

    let first = sampled(&mut bench, &pipeline, chosen(slot, 0.0));
    let second = sampled(&mut bench, &pipeline, chosen(slot, 1.0));
    let third = sampled(&mut bench, &pipeline, chosen(slot, 2.0));
    let of_the_other = sampled(&mut bench, &pipeline, chosen(other.slot(), 0.0));

    drop(red);

    let after_it_was_dropped = sampled(&mut bench, &pipeline, chosen(slot, 0.0));

    assert_ne!(slot, other.slot());
    assert_eq!(before_it_landed, [1.0; 4]);
    assert_eq!(first, [1.0, 0.0, 0.0, 1.0]);
    assert_eq!(second, [0.0, 1.0, 0.0, 1.0]);
    assert_eq!(third, [0.0, 0.0, 1.0, 1.0]);
    assert_eq!(of_the_other, [0.0, 0.0, 0.0, 1.0]);
    assert_eq!(after_it_was_dropped, [1.0; 4]);

    drop(other);
    drop(pipeline);
    bench.heard_nothing();
}

#[test]
fn textures_staged_together_keep_their_order_and_their_padded_levels() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();

    let mut load = Load::new(&bench.device);
    let red = [255, 0, 0, 255];
    let blue = [0, 0, 255, 255];

    let first = Pixels {
        format: Format::FourBytes,
        size: Size {
            width: 3,
            height: 1,
        },
        levels: &[&red.repeat(3), &blue],
    };
    let second = Pixels {
        levels: &[&blue.repeat(3), &red],
        ..first
    };
    let broken = Pixels {
        levels: &[&red.repeat(3), &[]],
        ..first
    };

    assert_eq!(first.staged_bytes(), 32);
    assert!(matches!(
        load.textures(&[first, broken]),
        Err(Error::LevelBytesDiffer { level: 1, .. })
    ));

    let textures = load.textures(&[first, second]).expect("two textures");

    assert_eq!(textures.len(), 2);
    assert!(textures.iter().all(|texture| !texture.has_landed()));

    load.finish().expect("a load that landed");

    let pipeline = Compute::new(&bench.device, &textured::PROGRAM, &textured::COMPUTE_MAIN)
        .expect("a pipeline");
    let mut colour = |index: usize, level| {
        sampled(
            &mut bench,
            &pipeline,
            Chosen {
                texture: textures[index].slot(),
                level,
            },
        )
    };

    assert_eq!(colour(0, 0.0), [1.0, 0.0, 0.0, 1.0]);
    assert_eq!(colour(0, 1.0), [0.0, 0.0, 1.0, 1.0]);
    assert_eq!(colour(1, 0.0), [0.0, 0.0, 1.0, 1.0]);
    assert_eq!(colour(1, 1.0), [1.0, 0.0, 0.0, 1.0]);

    drop(textures);
    drop(pipeline);
    bench.heard_nothing();
}

#[test]
fn a_texture_is_sampled_by_its_slot_and_a_slot_let_go_is_white() {
    if gpu_is_skipped() {
        return;
    }

    is_sampled_by_its_slot_once_it_is(Load::finish);
}

#[test]
fn a_texture_put_up_among_the_frames_is_there_for_the_next_one() {
    if gpu_is_skipped() {
        return;
    }

    is_sampled_by_its_slot_once_it_is(Load::finish_among_the_frames);
}

#[test]
fn a_texture_made_coarser_is_its_smaller_levels_and_takes_less_room() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();

    let pipeline = Compute::new(&bench.device, &textured::PROGRAM, &textured::COMPUTE_MAIN)
        .expect("a pipeline");
    let size = Size {
        width: 1024,
        height: 512,
    };
    let colours = [[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255]];
    let levels: Vec<Vec<u8>> = (0..)
        .zip(colours)
        .map(|(level, colour)| colour.repeat((1024 >> level) * (512 >> level)))
        .collect();
    let levels: Vec<&[u8]> = levels.iter().map(Vec::as_slice).collect();

    let mut load = Load::new(&bench.device);

    let whole = plain(&mut load, &levels, size).expect("a texture");

    assert!(matches!(
        bench.device.coarser(&[(&whole, 1)]),
        Err(Error::NotLoadedYet)
    ));

    load.finish().expect("a load that landed");

    let coarser: Vec<Texture> = bench
        .device
        .coarser(&[(&whole, 1), (&whole, 2)])
        .expect("coarser ones")
        .into_iter()
        .flatten()
        .collect();
    let chosen = |texture: &Texture, level: f32| Chosen {
        texture: texture.slot(),
        level,
    };

    let of_the_first =
        [0.0, 1.0].map(|level| sampled(&mut bench, &pipeline, chosen(&coarser[0], level)));
    let of_the_second = sampled(&mut bench, &pipeline, chosen(&coarser[1], 0.0));
    let of_the_whole = sampled(&mut bench, &pipeline, chosen(&whole, 0.0));

    assert_eq!(of_the_first, [[0.0, 1.0, 0.0, 1.0], [0.0, 0.0, 1.0, 1.0]]);
    assert_eq!(of_the_second, [0.0, 0.0, 1.0, 1.0]);
    assert_eq!(of_the_whole, [1.0, 0.0, 0.0, 1.0]);
    assert_eq!(coarser[0].size().width, 512);
    assert_eq!(coarser[0].levels(), 2);
    assert!(coarser[0].bytes() < whole.bytes() / 3);
    assert!(coarser[1].bytes() < coarser[0].bytes());

    assert!(matches!(
        bench.device.coarser(&[(&whole, 3)]),
        Err(Error::NotATexture { levels: 0, .. })
    ));

    drop((whole, coarser));
    drop(pipeline);
    bench.heard_nothing();
}

const fn texel_past(edge: Edge, at: i32, of: i32) -> i32 {
    match edge {
        Edge::Repeated => at.rem_euclid(of),

        Edge::Held => {
            if at < 0 {
                0
            } else if at < of {
                at
            } else {
                of - 1
            }
        }

        Edge::Mirrored => {
            let within = at.rem_euclid(of * 2);

            if within < of {
                within
            } else {
                of * 2 - 1 - within
            }
        }
    }
}

fn numbered_texture(bench: &Bench, across: i32) -> Texture {
    let numbered: Vec<u8> = (0..across * across)
        .flat_map(|texel| [texel as u8 * 16, 0, 0, 255])
        .collect();
    let mut load = Load::new(&bench.device);

    let texture = plain(
        &mut load,
        &[&numbered],
        Size {
            width: across as u32,
            height: across as u32,
        },
    )
    .expect("a texture");

    load.finish().expect("a load that landed");

    texture
}

fn read_through(bench: &mut Bench, pipeline: &Compute, asked: &Asked) -> Vec<[f32; 4]> {
    let size = Size {
        width: asked.across,
        height: asked.down,
    };
    let mut graph = Graph::new();

    let blank = graph.picture(size, Format::FourFloats);
    let shown = graph
        .compute(pipeline, size, &asked.bytes())
        .writes(edged::bound::SHOWN, blank);
    let reading = graph.read(shown);

    bench
        .recorder
        .run(graph)
        .expect("a graph that ran")
        .pixels(reading)
}

#[test]
fn a_texture_goes_on_past_each_of_its_edges_as_its_sampler_says() {
    const ACROSS: i32 = 4;
    const SEEN: i32 = ACROSS * 5;

    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();

    let pipeline =
        Compute::new(&bench.device, &edged::PROGRAM, &edged::COMPUTE_MAIN).expect("a pipeline");
    let texture = numbered_texture(&bench, ACROSS);

    for sampling in Sampling::all() {
        let asked = Asked {
            texture: texture.slot(),
            edges: u32::from(sampling.number()),
            across: SEEN as u32,
            down: SEEN as u32,
            begins: -2.0,
            each: 1.0 / ACROSS as f32,
        };

        let pixels = read_through(&mut bench, &pipeline, &asked);

        for (at, pixel) in (0..SEEN * SEEN).zip(&pixels) {
            let across = texel_past(sampling.edges.across, at % SEEN - ACROSS * 2, ACROSS);
            let down = texel_past(sampling.edges.down, at / SEEN - ACROSS * 2, ACROSS);

            let wanted = ((down * ACROSS + across) * 16) as f32 / 255.0;

            assert!(
                (pixel[0] - wanted).abs() < 1e-3,
                "{sampling:?} at {at}: {} against {wanted}",
                pixel[0]
            );
        }
    }

    drop((texture, pipeline));
    bench.heard_nothing();
}

#[test]
fn a_texture_read_nearest_shows_each_texel_whole_where_a_smooth_one_blends_its_neighbours() {
    const ACROSS: i32 = 4;
    const READS_A_TEXEL: i32 = 4;
    const SEEN: i32 = ACROSS * READS_A_TEXEL;

    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();

    let pipeline =
        Compute::new(&bench.device, &edged::PROGRAM, &edged::COMPUTE_MAIN).expect("a pipeline");
    let texture = numbered_texture(&bench, ACROSS);
    let read = |filter: Filter| Asked {
        texture: texture.slot(),
        edges: u32::from(
            Sampling {
                edges: Edges::REPEATED,
                filter,
            }
            .number(),
        ),
        across: SEEN as u32,
        down: SEEN as u32,
        begins: 0.0,
        each: 1.0 / SEEN as f32,
    };

    let nearest = read_through(&mut bench, &pipeline, &read(Filter::Nearest));
    let smooth = read_through(&mut bench, &pipeline, &read(Filter::Smooth));

    let whole = |at: i32| {
        let [across, down] = [at % SEEN, at / SEEN].map(|side| side / READS_A_TEXEL);

        ((down * ACROSS + across) * 16) as f32 / 255.0
    };
    let blended = (0..SEEN * SEEN)
        .zip(&smooth)
        .filter(|(at, pixel)| (pixel[0] - whole(*at)).abs() > 1e-2)
        .count();

    for (at, pixel) in (0..SEEN * SEEN).zip(&nearest) {
        assert!(
            (pixel[0] - whole(at)).abs() < 1e-3,
            "at {at}: {} against {}",
            pixel[0],
            whole(at)
        );
    }

    assert!(blended > smooth.len() / 2, "{blended} of {}", smooth.len());

    drop((texture, pipeline));
    bench.heard_nothing();
}

#[test]
fn what_is_no_texture_is_refused() {
    if gpu_is_skipped() {
        return;
    }

    let bench = Bench::set_up();
    let size = Size {
        width: 4,
        height: 2,
    };
    let mut load = Load::new(&bench.device);

    let too_short = plain(&mut load, &[&[0; 31]], size).err();
    let too_many = plain(&mut load, &[[0; 32].as_slice(); 4], size).err();
    let none = plain(&mut load, &[], size).err();

    assert!(
        matches!(
            too_short,
            Some(Error::LevelBytesDiffer {
                level: 0,
                given: 31,
                wanted: 32
            })
        ),
        "{too_short:?}"
    );
    assert!(
        matches!(too_many, Some(Error::NotATexture { levels: 4, .. })),
        "{too_many:?}"
    );
    assert!(
        matches!(none, Some(Error::NotATexture { levels: 0, .. })),
        "{none:?}"
    );

    drop(load);
    bench.heard_nothing();
}

#[test]
fn a_heap_gives_back_what_was_dropped_and_says_when_it_is_full() {
    if gpu_is_skipped() {
        return;
    }

    let bench = Bench::set_up();
    let heap = Heap::no_larger_than(&bench.device, 4096).expect("a heap");
    let mut load = Load::new(&bench.device);

    let first = load.place(&heap, &[1; 4096], 4).expect("room");
    let full = load.place(&heap, &[1; 4], 4).err();

    load.finish().expect("a load that landed");
    drop(first);

    assert!(
        matches!(full, Some(Error::HeapFull { wanted: 4, free: 0 })),
        "{full:?}"
    );
    assert_eq!(heap.free_bytes(), 4096);

    drop(heap);
    bench.heard_nothing();
}

#[test]
fn a_heap_holds_memory_under_what_is_placed_in_it_and_gives_it_back() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();

    let heap = Heap::new(&bench.device).expect("a heap");
    let copy =
        Compute::new(&bench.device, &copied::PROGRAM, &copied::COMPUTE_MAIN).expect("a pipeline");
    let texels = SIZE.width * SIZE.height;

    assert!(heap.bytes() > 1 << 30, "{}", heap.bytes());
    assert_eq!(heap.held_bytes(), 0);

    for round in 1..5_u8 {
        let filled = vec![round; 40 << 20];
        let mut load = Load::new(&bench.device);

        let placed = [(); 3].map(|()| load.place(&heap, &filled, 4).expect("room"));

        load.finish().expect("a load that landed");

        let held = heap.held_bytes();

        assert!((120 << 20..=160 << 20).contains(&held), "{held} held");

        for one in &placed {
            let strided = Strided {
                first: u32::try_from(one.offset() / 4).expect("a word of the heap"),
                apart: u32::try_from(one.bytes() / 4).expect("a word of the heap") / texels,
                width: SIZE.width,
            }
            .bytes();
            let mut graph = Graph::new();

            let blank = graph.picture(SIZE, Format::FourFloats);
            let mut pass = graph.compute(&copy, SIZE, &strided);

            pass.reads_heap(copied::bound::HEAP, &heap);

            let into = pass.writes(copied::bound::INTO, blank);
            let reading = graph.read(into);
            let ran = bench.recorder.run(graph).expect("a graph that ran");

            assert!(
                ran.pixels(reading)
                    .iter()
                    .all(|found| *found == [f32::from(round), f32::from(round), 0.0, 1.0])
            );
        }

        drop(placed);
        bench.device.wait_until_idle().expect("an idle device");

        let kept = heap.held_bytes();

        assert!(kept <= 32 << 20, "{kept} kept");
        assert_eq!(heap.free_bytes(), heap.bytes());
    }

    drop(heap);
    bench.heard_nothing();
}

#[test]
fn what_has_not_landed_is_not_traced_and_indices_are_held_to_their_heap() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();

    let heap = Heap::no_larger_than(&bench.device, HEAP).expect("a heap");
    let mut recorder = Recorder::new(&bench.device).expect("a recorder");
    let strike =
        Compute::new(&bench.device, &struck::PROGRAM, &struck::TRACE_MAIN).expect("a pipeline");
    let raster = Raster::new(
        &bench.device,
        &drawn::PROGRAM,
        [&drawn::VERTEX_MAIN, &drawn::FRAGMENT_MAIN],
        &[Format::TwoUints],
        None,
    )
    .expect("a pipeline");
    let mut load = Load::new(&bench.device);

    let corners = load
        .place(&heap, &bytes_of(&A_SQUARE), AT_A_CORNER)
        .expect("room");
    let indices = load.place(&heap, &[0; 12], AT_AN_INDEX).expect("room");

    let bottom = load
        .bottom(&Triangles {
            vertices: &corners,
            bytes_a_vertex: BYTES_A_CORNER,
            indices: &indices,
            first_triangle: 0,
            triangles: 1,
            is_opaque: true,
        })
        .expect("triangles");
    let mut graph = Graph::new();

    let structure = graph.structure(vec![Traced {
        of: &bottom,
        rows: scaled(1.0, [0.0; 3]),
        number: 0,
        mask: 0xff,
    }]);
    let blank = graph.picture(SIZE, Format::TwoUints);
    let mut pass = graph.compute(&strike, SIZE, &[0; 12]);

    pass.traces(struck::bound::TRACED, structure);

    let hit = pass.writes(struck::bound::HIT, blank);

    graph.read(hit);

    let not_landed = recorder.run(graph);
    let mut graph = Graph::new();

    let blank = graph.picture(SIZE, Format::TwoUints);
    let draws = vec![Draw {
        first_index: u32::try_from(HEAP / 4 - 3).expect("a small heap"),
        indices: 6,
        number: 0,
        times: 1,
    }];
    let mut pass = graph.raster(&raster, &heap, draws, &[0; 12]);

    pass.reads_heap(drawn::bound::HEAP, &heap)
        .is_given(drawn::bound::PLACINGS, &[0; 48]);

    let drawn = pass.draws_onto(blank, Over::Nothing);

    graph.read(drawn);

    let past_the_end = bench.recorder.run(graph);

    assert!(
        matches!(not_landed, Err(Error::NotLoadedYet)),
        "{not_landed:?}"
    );
    assert!(
        matches!(
            past_the_end,
            Err(Error::IndicesPastTheEnd { indices: 6, .. })
        ),
        "{past_the_end:?}"
    );

    drop((
        recorder, strike, raster, load, bottom, corners, indices, heap,
    ));
    bench.heard_nothing();
}

#[test]
fn a_picture_that_stays_is_drawn_upon_where_it_lies_and_loses_only_what_is_wiped() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();

    let heap = Heap::no_larger_than(&bench.device, HEAP).expect("a heap");
    let mesh = loaded(&bench.device, &heap);
    let raster = Raster::new(
        &bench.device,
        &drawn::PROGRAM,
        [&drawn::VERTEX_MAIN, &drawn::FRAGMENT_MAIN],
        &[Format::TwoUints],
        Some(Format::Depth),
    )
    .expect("a pipeline");
    let placings = by_columns(scaled(1.0, [0.0, 0.0, 0.1])).bytes();
    let looked = Looked {
        width: SIZE.width,
        height: SIZE.height,
        corners: u32::try_from(mesh.corners.offset()).expect("a small heap"),
    }
    .bytes();
    let a_draw = Draw {
        first_index: u32::try_from(mesh.indices.offset() / 4).expect("a small heap"),
        indices: 6,
        number: 0,
        times: 1,
    };
    let left_half = Clip {
        at: [0, 0],
        size: Size {
            width: SIZE.width / 2,
            ..SIZE
        },
    };
    let past_the_edge = Clip {
        at: [SIZE.width, 0],
        size: SIZE,
    };
    let depth_kept = Kept::new();
    let light_kept = Kept::new();
    let mut deep = Vec::new();

    for (draws, wiped) in [
        (vec![a_draw], Vec::new()),
        (Vec::new(), Vec::new()),
        (Vec::new(), vec![left_half, past_the_edge]),
        (vec![a_draw], Vec::new()),
    ] {
        let mut graph = Graph::new();

        let staying = graph.picture_staying_in(&depth_kept, SIZE, Format::Depth);
        let blank = graph.picture(SIZE, Format::TwoUints);
        let far = graph.picture(SIZE, Format::Depth);
        let mut pass = graph.raster(&raster, &heap, draws, &looked);

        pass.reads_heap(drawn::bound::HEAP, &heap)
            .is_given(drawn::bound::PLACINGS, &placings)
            .wipes_the_depth_within(wiped);

        pass.draws_onto(blank, Over::Nothing);

        if let Some(staying) = staying {
            pass.tests_depth_in(staying, Over::WhatIsThere);
        } else {
            let depth = pass.tests_depth_in(far, Over::Nothing);

            graph.keep_picture(depth, &depth_kept);
        }

        bench.recorder.run(graph).expect("a graph that ran");

        let mut graph = Graph::new();

        let left = graph
            .picture_left_in(&depth_kept, SIZE, Format::Depth)
            .expect("what stayed");
        let reading = graph.read(left);

        deep.push(
            bench
                .recorder
                .run(graph)
                .expect("a graph that ran")
                .bytes(reading)
                .to_vec(),
        );
    }

    let depth_at = |bytes: &[u8], across: u32| {
        let at = ((SIZE.height / 2 * SIZE.width + across) * 4) as usize;

        bytes[at..at + 4] != [0; 4]
    };
    let across = [SIZE.width / 4, SIZE.width * 3 / 4];

    assert_eq!(across.map(|across| depth_at(&deep[0], across)), [true; 2]);
    assert_eq!(deep[1], deep[0]);
    assert_eq!(
        across.map(|across| depth_at(&deep[2], across)),
        [false, true]
    );
    assert_eq!(deep[3], deep[0]);
    assert!(depth_kept.holds_a_picture_of(SIZE, Format::Depth));

    let follow =
        Compute::new(&bench.device, &follow::PROGRAM, &follow::COMPUTE_MAIN).expect("a pipeline");
    let mut graph = Graph::new();

    let blank = graph.picture(SIZE, Format::FourFloats);
    let light = graph.fill(blank, &bench.flat, &[0; 16]).picture();

    graph.keep_picture(light, &light_kept);
    bench.recorder.run(graph).expect("a graph that ran");

    let mut graph = Graph::new();

    let staying = graph
        .picture_staying_in(&light_kept, SIZE, Format::FourFloats)
        .expect("what was kept");
    let before = crate::filled(&mut graph, &bench.flat, SIZE, [0.0; 4]);

    let mut pass = graph.compute(&follow, SIZE, &Step { by: [1.0; 4] }.bytes());

    pass.reads(follow::bound::BEFORE, before);
    pass.writes(follow::bound::AFTER, staying);

    let stored_into = bench.recorder.run(graph);

    assert!(
        matches!(stored_into, Err(Error::StaysForOtherUses)),
        "{stored_into:?}"
    );

    drop((depth_kept, light_kept));
    drop((follow, raster));
    drop((mesh, heap));
    bench.heard_nothing();
}

fn many_squares(load: &mut Load, heap: &Heap, count: u32) -> Vec<(Placed, Placed, Bottom)> {
    let indices: Vec<u8> = ITS_INDICES
        .iter()
        .flat_map(|index| index.to_ne_bytes())
        .collect();

    (0..count)
        .map(|_| {
            let corners = load
                .place(heap, &bytes_of(&A_SQUARE), AT_A_CORNER)
                .expect("room for the corners");
            let indices = load
                .place(heap, &indices, AT_AN_INDEX)
                .expect("room for the indices");

            let bottom = load
                .bottom(&Triangles {
                    vertices: &corners,
                    bytes_a_vertex: BYTES_A_CORNER,
                    indices: &indices,
                    first_triangle: 0,
                    triangles: 2,
                    is_opaque: true,
                })
                .expect("triangles to trace");

            (corners, indices, bottom)
        })
        .collect()
}

fn no_frame_has_more_built_than_it_has_room_for(bench: &Bench) {
    const SQUARES: u32 = 12;
    const TRIANGLES_A_TURN: u64 = 6;

    let heap = Heap::no_larger_than(&bench.device, HEAP).expect("a heap");
    let pace = Arc::new(Pace::of(
        NonZeroU64::new(TRIANGLES_A_TURN).expect("more than nothing"),
    ));
    let mut load = Load::new(&bench.device).builds_at_the_pace_of(&pace);

    let squares = many_squares(&mut load, &heap, SQUARES);

    pace.turns();

    let builds = thread::spawn(move || load.finish());

    while !builds.is_finished() {
        thread::sleep(Duration::from_millis(1));
        pace.turns();
    }

    builds
        .join()
        .expect("a thread that ends")
        .expect("a load that landed");

    let built = pace.built();

    assert!(squares.iter().all(|(_, _, bottom)| bottom.has_landed()));
    assert_eq!(built.triangles, 2 * 2 * u64::from(SQUARES));
    assert_eq!(built.most_in_a_turn, TRIANGLES_A_TURN);

    bench.heard_nothing();
}

#[test]
fn structures_are_built_and_compacted_within_what_a_frame_has_for_them() {
    if gpu_is_skipped() {
        return;
    }

    no_frame_has_more_built_than_it_has_room_for(&Bench::set_up());
}

#[test]
fn where_there_is_no_second_queue_structures_are_built_on_the_one_there_is() {
    if gpu_is_skipped() {
        return;
    }

    let bench = Bench::with_one_queue();

    assert!(!bench.device.has_a_queue_for_loads());

    no_frame_has_more_built_than_it_has_room_for(&bench);
}
