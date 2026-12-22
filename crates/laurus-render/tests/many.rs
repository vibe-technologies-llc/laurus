use std::{iter::repeat_n, time::Duration};

use glam::{DVec3, Mat3, Vec3};
use laurus_color::ImageDescription;
use laurus_core::{Besides, Corner, Grid};
use laurus_platform::Size;
use laurus_render::{
    Effort, Gpu, Loader, MeshId, Placing, Placings, Scene, Shape, Shot, Sky, Stillness, Studio,
    Validation, View,
};

use crate::{
    gpu_is_skipped,
    lighting::{NO_STOPS, held, matt},
};

const PICTURE: Size = Size {
    width: 1920,
    height: 1080,
};
const FRAMES: usize = 60;
const A_SIDE: u32 = 20;
const KINDS: usize = 64;

fn ball(loader: &mut Loader, reflects: f32) -> MeshId {
    let corners: Vec<Corner> = (0..=A_SIDE)
        .flat_map(|down| (0..=A_SIDE).map(move |across| (down, across)))
        .map(|(down, across)| {
            let [height, around] = [down, across].map(|part| part as f32 / A_SIDE as f32);
            let (sine, cosine) = (height * std::f32::consts::PI).sin_cos();
            let (along, aside) = (around * std::f32::consts::TAU).sin_cos();

            let place = [sine * along, cosine, sine * aside];

            Corner {
                position: place,
                normal: place,
                tangent: [1.0, 0.0, 0.0, 1.0],
                at: [around, height],
            }
        })
        .collect();
    let indices: Vec<u32> = (0..A_SIDE)
        .flat_map(|down| (0..A_SIDE).map(move |across| down * (A_SIDE + 1) + across))
        .flat_map(|at| [0, A_SIDE + 1, 1, 1, A_SIDE + 1, A_SIDE + 2].map(|corner| at + corner))
        .collect();
    let grid = Grid::around(corners.iter().map(|corner| corner.position)).expect("a grid");

    let packed: Vec<u8> = corners
        .iter()
        .flat_map(|corner| grid.packed(corner))
        .collect();
    let material = loader.material(&matt(reflects, 0.0)).expect("a material");

    loader
        .mesh(&Shape {
            grid,
            corners: &packed,
            indices: &indices,
            material,
            holds: &[],
            besides: Besides::NOTHING,
            morphs: &[],
        })
        .expect("a mesh")
}

fn spent_among(count: usize) {
    let gpu = Gpu::without_a_window(c"laurus-render tests", Validation::Off)
        .expect("a device that can trace rays");
    let mut loader = Loader::new(&gpu).expect("a loader");

    let balls: Vec<MeshId> = (0..KINDS)
        .map(|kind| ball(&mut loader, 0.2 + 0.6 * kind as f32 / KINDS as f32))
        .collect();
    let world = loader.finish().expect("a world");
    let mut studio = Studio::new(&gpu).expect("a studio");
    let a_side = (count as f64).sqrt().ceil() as usize;

    let placings: Placings = (0..count)
        .map(|number| {
            let [x, z] = [number % a_side, number / a_side].map(|part| part as f64 * 3.0);

            Placing {
                whose: number as u64,
                mesh: balls[number % KINDS],
                turned: Mat3::IDENTITY,
                at: DVec3::new(x, ((number * 7919) % 5) as f64 * 0.6, z),
                pose: None,
                stillness: Stillness::Moves,
            }
        })
        .collect();
    let middle = a_side as f64 * 1.5;

    for high in [2.0, 30.0] {
        let view = View {
            vertical_field: 0.9,
            ..held(
                DVec3::new(middle, high, middle),
                Vec3::new(0.3, -0.1, 1.0).normalize(),
                Vec3::Y,
                NO_STOPS,
            )
        };
        let shots = repeat_n(view, FRAMES).map(|view| Shot {
            scene: Scene {
                placings: &placings,
                sky: Sky::default(),
                ..Scene::default()
            },
            view,
            effort: Effort::LIVE,
            size: PICTURE,
            since_the_last: Duration::from_millis(16),
            reveals: None,
        });

        let spent = studio
            .filmed(&world, shots, &ImageDescription::UNDESCRIBED)
            .expect("frames that ran")
            .spent;

        println!(
            "{count} from {high} m: processor {:?}, sent {}, {:?}",
            spent.processor, spent.sent, spent.culled
        );

        for timed in &spent.timed {
            println!("    {:>12} {:?}", timed.pass, timed.took);
        }
    }
}

#[test]
#[ignore = "it measures and proves nothing"]
fn what_a_frame_costs_among_a_hundred_thousand_and_a_million() {
    if gpu_is_skipped() {
        return;
    }

    for count in [1000, 100_000, 1_000_000] {
        spent_among(count);
    }
}
