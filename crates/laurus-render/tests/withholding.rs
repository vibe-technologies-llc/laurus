use laurus_platform::Size;
use laurus_render::shaders::{Frame, restored};
use laurus_vk::{Compute, Format, Graph};

use crate::{Bench, gpu_is_skipped};

const CELLS: Size = Size {
    width: 10,
    height: 10,
};
const RUNGS: u32 = 8;
const PIXELS_OF_A_CELL: u32 = 32;
const MOST_TIMES_WHAT_IS_SHOWN: f32 = 32.0;

#[derive(Clone, Copy)]
struct Summed {
    shown: f32,
    beyond: f32,
    finds: f32,
}

impl Summed {
    const NOTHING: Self = Self {
        shown: 0.0,
        beyond: 0.0,
        finds: 1.0,
    };

    fn bytes(self) -> impl Iterator<Item = u8> {
        let Self {
            shown,
            beyond,
            finds,
        } = self;

        [
            shown,
            shown,
            shown,
            beyond,
            beyond,
            beyond,
            beyond * beyond / finds,
        ]
        .into_iter()
        .flat_map(f32::to_ne_bytes)
    }
}

fn times_what_is_shown(bench: &mut Bench, summed: impl Fn(u32, u32) -> Summed) -> Vec<[f32; 4]> {
    let restoring = Compute::new(&bench.device, &restored::PROGRAM, &restored::COMPUTE_MAIN)
        .expect("a pipeline");
    let frame = Frame {
        size: [CELLS.width, CELLS.height].map(|cells| cells * PIXELS_OF_A_CELL),
        ..Frame::ZEROED
    };
    let summed: Vec<u8> = (0..CELLS.height * RUNGS)
        .flat_map(|down| (0..CELLS.width).map(move |across| (across, down)))
        .flat_map(|(across, down)| summed(across, down).bytes())
        .collect();

    let mut graph = Graph::new();

    let rungs = Size {
        height: CELLS.height * RUNGS,
        ..CELLS
    };
    let blank = graph.picture(rungs, Format::FourFloats);
    let mut pass = graph.compute(&restoring, rungs, &[]);

    pass.is_given(restored::bound::FRAME, &frame.bytes())
        .is_given(restored::bound::WITHHELD, &summed);

    let times = pass.writes(restored::bound::RESTORED, blank);
    let reading = graph.read(times);
    let ran = bench.recorder.run(graph).expect("a graph that ran");

    ran.pixels(reading).to_vec()
}

#[test]
fn what_is_withheld_where_next_to_nothing_is_shown_is_not_given_back_without_end() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();

    let times = times_what_is_shown(&mut bench, |across, down| match (across, down) {
        (2, 5) => Summed {
            beyond: 40.0,
            finds: 200.0,
            ..Summed::NOTHING
        },

        (6, 5) => Summed {
            shown: 1.0,
            ..Summed::NOTHING
        },

        _ => Summed::NOTHING,
    });
    let most = times
        .iter()
        .flat_map(|[red, green, blue, _]| [*red, *green, *blue])
        .fold(0.0, f32::max);

    assert!(times.iter().flatten().all(|one| one.is_finite()));
    assert!(
        (1.0..=MOST_TIMES_WHAT_IS_SHOWN).contains(&most),
        "{most} times"
    );

    bench.heard_nothing();
}

#[test]
fn as_much_is_given_back_as_was_withheld_beside_what_is_shown() {
    if gpu_is_skipped() {
        return;
    }

    let mut bench = Bench::set_up();

    let times = times_what_is_shown(&mut bench, |_, _| Summed {
        shown: 2.0,
        beyond: 6.0,
        finds: 5000.0,
    });

    assert!(
        times
            .iter()
            .all(|[red, _, _, heard]| (red - 4.0).abs() < 0.05 && *heard == 1.0),
        "{:?}",
        times.first()
    );

    bench.heard_nothing();
}
