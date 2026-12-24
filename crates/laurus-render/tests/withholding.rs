use std::iter::repeat_n;

use glam::{DVec3, Quat, Vec3};
use laurus_platform::Size;
use laurus_render::{
    Cone, Effort, Exposure, Finish, Lamp, Material, Sky, View,
    shaders::{Frame, restored},
};
use laurus_vk::{Compute, Format, Graph};

use crate::{
    Bench, gpu_is_skipped,
    lighting::{Chamber, Lit, NIGHT, Square, floor, held, matt},
};

const CELLS: Size = Size {
    width: 10,
    height: 10,
};
const RUNGS: u32 = 8;
const PIXELS_OF_A_CELL: u32 = 32;
const MOST_TIMES_WHAT_IS_SHOWN: f32 = 32.0;
const SWAYED_IN: Size = Size {
    width: 480,
    height: 272,
};
const PIXELS_OF_A_BLOCK: usize = 16;
const METRES_SWAYED: f64 = 0.1;
const TURNED_A_FRAME: f64 = 0.21;
const WITH_NOTHING_HELD: Effort = Effort {
    bounces: Effort::LIVE.bounces,
    brightest: f32::INFINITY,
    ..Effort::REFERENCE
};
const ROUGHNESS_OF_THE_BOXES: f32 = 0.34;
const HEIGHT_OF_A_LOW_SUN: f32 = 16.0;
const BOXES: [(Vec3, f32); 5] = [
    (Vec3::new(-1.41, 0.5, -1.92), 1.42),
    (Vec3::new(-1.38, 0.5, -0.93), 0.89),
    (Vec3::new(0.23, 0.5, -0.55), 2.15),
    (Vec3::new(-1.38, 0.5, 1.16), 5.04),
    (Vec3::new(1.08, 0.5, -0.06), 1.27),
];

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

fn swayed(view: View, frames: u32) -> impl Iterator<Item = View> {
    let aside = view.toward.cross(view.up).normalize().as_dvec3() * METRES_SWAYED;

    (0..frames).rev().map(move |left| View {
        position: view.position + aside * (f64::from(left) * TURNED_A_FRAME).sin(),
        ..view
    })
}

fn mean_of_each_block(light: &[[f32; 4]]) -> Vec<f32> {
    let width = SWAYED_IN.width as usize;
    let across = width / PIXELS_OF_A_BLOCK;
    let mut blocks = vec![0.0; across * (SWAYED_IN.height as usize / PIXELS_OF_A_BLOCK)];

    for (index, pixel) in light.iter().enumerate() {
        let block = index / width / PIXELS_OF_A_BLOCK * across + index % width / PIXELS_OF_A_BLOCK;

        blocks[block] += pixel[1] / (PIXELS_OF_A_BLOCK * PIXELS_OF_A_BLOCK) as f32;
    }

    blocks
}

fn most_times_the_truth(found: &[[f32; 4]], truth: &[[f32; 4]]) -> f32 {
    mean_of_each_block(found)
        .iter()
        .zip(&mean_of_each_block(truth))
        .map(|(found, truth)| found / truth)
        .fold(0.0, f32::max)
}

fn dull_metal() -> Material {
    Material {
        finish: Finish::SpecularAndGloss {
            specular: Vec3::splat(0.85),
            gloss: 1.0 - ROUGHNESS_OF_THE_BOXES,
            texture: None,
        },
        ..matt(0.0, 0.0)
    }
}

fn boxes_of_dull_metal() -> impl Iterator<Item = Square> {
    let sides = Chamber {
        half: 0.5,
        material: dull_metal(),
    }
    .squares();

    BOXES.into_iter().flat_map(move |(at, turned)| {
        let turned = Quat::from_rotation_y(turned);

        sides.map(|side| Square {
            centre: at + turned * side.centre,
            right: turned * side.right,
            up: turned * side.up,
            ..side
        })
    })
}

#[test]
fn no_bright_patch_spreads_near_dull_metal_under_a_low_sun_as_one_sways() {
    if gpu_is_skipped() {
        return;
    }

    let ground = floor(0.3);
    let mut lit = Lit::of(&boxes_of_dull_metal().chain([ground]).collect::<Vec<_>>());

    lit.size = SWAYED_IN;

    let height = HEIGHT_OF_A_LOW_SUN.to_radians();
    let evening = Sky {
        toward_the_sun: Vec3::new(height.cos(), height.sin(), 0.0),
        ..Sky::default()
    };
    let eye = Vec3::new(-4.95, 1.03, -1.37);
    let view = View {
        vertical_field: 0.9,
        ..held(
            eye.as_dvec3(),
            (Vec3::Y * 0.4 - eye).normalize(),
            Vec3::Y,
            Exposure::Metered { brighter: 0.0 },
        )
    };

    let truth = lit.filmed(&[], evening, WITH_NOTHING_HELD, repeat_n(view, 512));

    for frames in [250, 400] {
        let played = lit.filmed(&[], evening, Effort::LIVE, swayed(view, frames));
        let most = most_times_the_truth(&played, &truth);

        assert!(most < 1.3, "{most} times the truth after {frames} frames");
    }

    lit.heard_nothing();
}

#[test]
fn one_rare_find_lights_nothing_about_it_as_one_sways() {
    if gpu_is_skipped() {
        return;
    }

    let walls = Chamber {
        half: 2.0,
        material: matt(0.6, 0.005),
    };
    let speck_on_the_ceiling = [Lamp {
        at: DVec3::new(0.0, 1.9885, 0.9),
        toward: Vec3::Y,
        candela: Vec3::splat(10.0),
        radius: 0.0005,
        cone: Some(Cone {
            inner: 0.45,
            outer: 0.5,
        }),
        pattern: None,
    }];
    let view = View {
        vertical_field: 1.0,
        ..held(
            DVec3::new(0.0, -0.6, 1.8),
            Vec3::new(0.0, -0.1, -1.0),
            Vec3::Y,
            Exposure::Metered { brighter: 0.0 },
        )
    };

    let mut lit = Lit::of(&walls.squares());

    lit.size = SWAYED_IN;

    let truth = lit.filmed(
        &speck_on_the_ceiling,
        NIGHT,
        WITH_NOTHING_HELD,
        repeat_n(view, 2048),
    );

    for frames in [200, 237, 274] {
        let played = lit.filmed(
            &speck_on_the_ceiling,
            NIGHT,
            Effort::LIVE,
            swayed(view, frames),
        );
        let most = most_times_the_truth(&played, &truth);

        assert!(most < 1.5, "{most} times the truth after {frames} frames");
    }

    lit.heard_nothing();
}
