use std::sync::Arc;

use laurus_core::av1::{Frame, Grain, Held, Kind, Picture, Points, Sequence, Subsampled, Tiles};
use laurus_platform::Size;
use laurus_vk::{
    Compute, Device, Error, FilmDecoder, Graph, Instance, Misdescribed, Undecoded, Validation,
};

use crate::{
    Bench, gpu_is_skipped,
    shaders::{Grid, count},
};

const SIDE: u32 = 64;
const BYTES: [u8; 16] = [0; 16];

fn sequence() -> Sequence {
    Sequence {
        most: [SIDE; 2],
        bits_of_a_side: [6; 2],
        bits: 8,
        subsampled: Subsampled::Both,
        ..Sequence::default()
    }
}

fn picture() -> Picture {
    Picture {
        kind: Kind::Key,
        size: [SIDE; 2],
        is_shown: true,
        refreshes: 0xff,
        tiles: Tiles {
            across: vec![1],
            down: vec![1],
            context_from: 0,
            bytes_of_a_size: 1,
        },
        ..Picture::default()
    }
}

fn refused(decoder: &mut FilmDecoder, picture: Picture, tiles: &[(u32, u32)]) -> Misdescribed {
    let decoded = decoder.decode(&Frame {
        picture: &Arc::new(picture),
        before: &Held::default(),
        bytes: &BYTES,
        header_at: 0,
        tiles,
    });

    match decoded.err() {
        Some(Error::FilmMisdescribed { why }) => why,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_picture_that_does_not_hold_together_is_refused_before_the_driver_hears_of_it() {
    if gpu_is_skipped() {
        return;
    }

    let instance =
        Instance::new(c"laurus-vk tests", Validation::RequiredOfShadersToo).expect("an instance");
    let device = Device::open(&instance).expect("a device that can trace rays");

    let mut decoder = match FilmDecoder::new(&device, &sequence()) {
        Ok(decoder) => decoder,
        Err(Error::FilmNotDecodedHere { .. }) => return,
        Err(error) => panic!("{error}"),
    };

    let too_large = Picture {
        size: [SIDE * 2, SIDE],
        ..picture()
    };
    let uncovered = Picture {
        tiles: Tiles {
            across: vec![2],
            ..picture().tiles
        },
        ..picture()
    };
    let refers_to_nothing = Picture {
        kind: Kind::Inter,
        ..picture()
    };
    let grained = Picture {
        grain: Some(Grain {
            luma: Points {
                count: u8::MAX,
                ..Points::default()
            },
            ..Grain::default()
        }),
        ..picture()
    };
    let in_no_mode = Picture {
        interpolated: u8::MAX,
        ..picture()
    };

    let whole = [(4, 8)];

    assert!(matches!(
        refused(&mut decoder, too_large, &whole),
        Misdescribed::Sized { .. }
    ));
    assert_eq!(
        refused(&mut decoder, uncovered, &whole),
        Misdescribed::Tiled
    );
    assert_eq!(refused(&mut decoder, picture(), &[]), Misdescribed::Tiled);
    assert_eq!(
        refused(&mut decoder, picture(), &[(4, 0)]),
        Misdescribed::Bytes
    );
    assert_eq!(
        refused(&mut decoder, picture(), &[(u32::MAX, u32::MAX)]),
        Misdescribed::Bytes
    );
    assert_eq!(
        refused(&mut decoder, refers_to_nothing, &whole),
        Misdescribed::Referring { name: 0 }
    );
    assert_eq!(
        refused(&mut decoder, grained, &whole),
        Misdescribed::Grained
    );
    assert_eq!(
        refused(&mut decoder, in_no_mode, &whole),
        Misdescribed::Moded
    );

    let complaints = instance.complaints();

    assert_eq!(complaints.heard, 0, "{:?}", complaints.kept);
}

#[test]
fn a_film_of_another_depth_or_with_all_its_colour_is_not_decoded_here() {
    if gpu_is_skipped() {
        return;
    }

    let instance =
        Instance::new(c"laurus-vk tests", Validation::RequiredOfShadersToo).expect("an instance");
    let device = Device::open(&instance).expect("a device that can trace rays");

    let with_all_its_colour = Sequence {
        profile: 1,
        subsampled: Subsampled::Neither,
        ..sequence()
    };
    let deep = Sequence {
        profile: 2,
        bits: 12,
        ..sequence()
    };
    let huge = Sequence {
        most: [65_536; 2],
        bits_of_a_side: [16; 2],
        ..sequence()
    };

    for sequence in [with_all_its_colour, deep, huge] {
        assert!(matches!(
            FilmDecoder::new(&device, &sequence).err(),
            Some(Error::FilmNotDecodedHere {
                why: Undecoded::Device
                    | Undecoded::Depth { .. }
                    | Undecoded::Subsampling
                    | Undecoded::Kind
                    | Undecoded::Size { .. }
            })
        ));
    }

    let complaints = instance.complaints();

    assert_eq!(complaints.heard, 0, "{:?}", complaints.kept);
}

#[test]
fn what_a_session_stands_on_is_never_shared_with_what_the_host_writes() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();

    let _decoder = FilmDecoder::new(&bench.device, &sequence()).ok();
    let count =
        Compute::new(&bench.device, &count::PROGRAM, &count::COMPUTE_MAIN).expect("a pipeline");
    let across = Size {
        width: 8,
        height: 1,
    };
    let mut graph = Graph::new();

    let records = graph.records(8 * 12);
    let mut pass = graph.compute(&count, across, &Grid { width: 8 }.bytes());

    pass.is_given(count::bound::CARRIED, &[7; 8 * 4]);

    let counted = pass.writes_records(count::bound::COUNTED, records);
    let reading = graph.read_records(counted);
    let ran = bench.recorder.run(graph).expect("a graph that ran");

    assert_eq!(ran.bytes(reading)[8..12], [7; 4]);

    drop(count);
    bench.heard_nothing();
}
