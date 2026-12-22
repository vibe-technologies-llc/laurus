use glam::{DVec3, Mat3, Vec3};
use laurus_core::{Besides, Coding, Corner, Grid};
use laurus_platform::Size;
use laurus_render::{
    ColoursIn, Covered, Cut, Error, Finish, Ground, Look, Material, Placing, Shape, Sky, Stillness,
    Texels, TextureId, Textured, View,
};

use crate::{
    gpu_is_skipped,
    lighting::{Lit, NO_STOPS, Square, held, matt},
};

const TEXELS: Size = Size {
    width: 8,
    height: 8,
};
const HALF: f32 = 4.0;
const FRAMES: u32 = 32;
const NOON: Sky = Sky {
    toward_the_sun: Vec3::Y,
    lux_above_the_air: 10.0,
    kelvin: 5772.0,
    angle_across_the_sun: 0.0093,
    haze: 1.0,
    ground_reflectance: 0.0,
    above_the_sea: 200.0,
    moon: None,
    stars: None,
    picture: None,
};

fn square(along: Vec3, down: Vec3) -> (Grid, Vec<u8>) {
    let normal = down.cross(along).normalize();
    let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, z)| Corner {
        position: ((along * x + down * z) * HALF).to_array(),
        normal: normal.to_array(),
        tangent: along.extend(1.0).to_array(),
        at: [x * 0.5 + 0.5, z * 0.5 + 0.5],
    });
    let grid = Grid::around(corners.map(|corner| corner.position)).expect("a grid");

    (
        grid,
        corners
            .iter()
            .flat_map(|corner| grid.packed(corner))
            .collect(),
    )
}

fn texels(of: impl Fn(u32, u32) -> [u8; 2]) -> Vec<u8> {
    (0..TEXELS.height)
        .flat_map(|y| (0..TEXELS.width).map(move |x| (x, y)))
        .flat_map(|(x, y)| {
            let [first, second] = of(x, y);

            [first, second, 0, 255]
        })
        .collect()
}

fn nowhere() -> Lit {
    Lit::of(&[Square {
        centre: Vec3::Y * -500.0,
        right: Vec3::X,
        up: Vec3::NEG_Z,
        material: matt(0.0, 0.0),
    }])
}

fn looks(lit: &mut Lit, materials: &[Material]) -> Vec<Look> {
    let mut loader = lit.world.loader();

    let numbered: Vec<_> = materials
        .iter()
        .map(|material| loader.material(material).expect("a material"))
        .collect();

    let parcel = lit
        .world
        .take_in(loader.parcel().expect("a parcel"))
        .expect("what was loaded");

    numbered
        .into_iter()
        .map(|material| lit.world.look(parcel, material).expect("a look"))
        .collect()
}

fn laid(
    lit: &mut Lit,
    (along, down): (Vec3, Vec3),
    lean: [u8; 2],
    share: impl Fn(u32, u32) -> u8,
    covers: &[Covered],
) {
    let mut loader = lit.world.loader();

    let mut texture = |levels: Vec<u8>| -> TextureId {
        loader
            .texture(&Texels {
                coding: Coding::FourBytes,
                size: TEXELS,
                levels: &[levels],
            })
            .expect("a texture")
    };

    let leans = texture(texels(|_, _| lean));
    let shares = [
        texture(texels(|x, y| [share(x, y), 0])),
        texture(texels(|_, _| [0, 0])),
    ];
    let (grid, corners) = square(along, down);

    let material = loader
        .ground(&Ground {
            grid,
            leans,
            shares,
            texels_a_metre: 0.5 / HALF,
            aside: [0.0; 2],
            covers,
        })
        .expect("ground");
    let mesh = loader
        .mesh(&Shape {
            grid,
            corners: &corners,
            indices: &[0, 3, 1, 3, 2, 1],
            material,
            holds: &[],
            besides: Besides::NOTHING,
            morphs: &[],
        })
        .expect("a mesh");

    lit.world
        .take_in(loader.parcel().expect("a parcel"))
        .expect("what was loaded");
    lit.placings.stand(Placing {
        whose: 99,
        mesh,
        turned: Mat3::IDENTITY,
        at: DVec3::ZERO,
        pose: None,
        stillness: Stillness::Moves,
    });
}

fn seen_from_above(lit: &mut Lit, x: f64) -> f32 {
    let view = held(DVec3::new(x, 10.0, 0.0), Vec3::NEG_Y, Vec3::NEG_Z, NO_STOPS);

    lit.nits(&[], NOON, view, FRAMES).y
}

fn all_of(look: &Look) -> Covered {
    Covered {
        look: *look,
        repeats_after: 1.5,
    }
}

#[test]
fn ground_is_covered_by_what_its_textures_share_out() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = nowhere();

    let looks = looks(&mut lit, &[matt(0.2, 0.0), matt(0.8, 0.0)]);

    laid(
        &mut lit,
        (Vec3::X, Vec3::Z),
        [128, 128],
        |x, _| if x < 4 { 0 } else { 255 },
        &[all_of(&looks[0]), all_of(&looks[1])],
    );

    let [dark, bright] = [-2.0, 2.0].map(|x| seen_from_above(&mut lit, x));

    assert!((bright / dark - 4.0).abs() < 0.1, "{bright} {dark}");

    lit.heard_nothing();
}

#[test]
fn a_wall_of_ground_is_not_covered_from_above() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = nowhere();

    let mut loader = lit.world.loader();

    let striped = loader
        .texture(&Texels {
            coding: Coding::FourBytes,
            size: TEXELS,
            levels: &[(0..64_u32)
                .flat_map(|at| if at / 8 < 4 { [255; 4] } else { [0, 0, 0, 255] })
                .collect()],
        })
        .expect("a texture");
    let material = loader
        .material(&Material {
            colour: Textured {
                factor: [1.0; 4],
                texture: Some(striped),
            },
            ..matt(1.0, 0.0)
        })
        .expect("a material");
    let parcel = lit
        .world
        .take_in(loader.parcel().expect("a parcel"))
        .expect("what was loaded");

    let look = lit.world.look(parcel, material).expect("a look");

    laid(
        &mut lit,
        (Vec3::X, Vec3::NEG_Y),
        [128, 255],
        |_, _| 0,
        &[Covered {
            look,
            repeats_after: 2.0,
        }],
    );

    let pixels = lit.shot(
        &[],
        Sky {
            toward_the_sun: Vec3::new(0.0, 0.5, 1.0).normalize(),
            ..NOON
        },
        View {
            vertical_field: 0.4,
            ..held(DVec3::Z * 10.0, Vec3::NEG_Z, Vec3::Y, NO_STOPS)
        },
        FRAMES,
    );
    let apart = |step: (usize, usize)| -> f32 {
        (0..47)
            .flat_map(|y| (0..47).map(move |x| (x, y)))
            .map(|(x, y)| {
                let [one, other] = [(x, y), (x + step.0, y + step.1)]
                    .map(|(x, y): (usize, usize)| pixels[y * 48 + x][1]);

                (one - other).abs()
            })
            .sum()
    };
    let [beside, below] = [apart((1, 0)), apart((0, 1))];

    assert!(below > beside * 0.5 && below > 10.0, "{below} {beside}");

    lit.heard_nothing();
}

#[test]
fn ground_is_dressed_by_its_covers_alone() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = nowhere();

    let covers = looks(&mut lit, &[matt(0.2, 0.0)]);
    let mut loader = lit.world.loader();

    let blank = loader
        .texture(&Texels {
            coding: Coding::FourBytes,
            size: TEXELS,
            levels: &[texels(|_, _| [128, 128])],
        })
        .expect("a texture");

    loader
        .ground(&Ground {
            grid: square(Vec3::X, Vec3::Z).0,
            leans: blank,
            shares: [blank; 2],
            texels_a_metre: 1.0,
            aside: [0.0; 2],
            covers: &[all_of(&covers[0])],
        })
        .expect("ground");

    let parcel = lit
        .world
        .take_in(loader.parcel().expect("a parcel"))
        .expect("what was loaded");
    let redressed = lit.world.redress(
        parcel,
        &[Material {
            finish: Finish::SpecularAndGloss {
                specular: Vec3::ZERO,
                gloss: 0.0,
                texture: None,
            },
            cut: Cut::Nothing,
            colours_in: ColoursIn::Working,
            ..Material::default()
        }],
    );

    assert!(matches!(redressed, Err(Error::GroundIsNotRedressed)));
}
