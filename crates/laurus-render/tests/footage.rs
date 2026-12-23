use glam::{DVec3, Mat3, Vec3};
use laurus_color::ImageDescription;
use laurus_core::{Besides, Coding};
use laurus_platform::Size;
use laurus_render::{
    Footage, Gpu, Material, Placing, Projected, Stillness, Studio, Texels, TextureId, Textured,
    Validation,
};

use crate::{
    gpu_is_skipped,
    lighting::{
        Dressing, Lit, NIGHT, NO_STOPS, Square, down_at_the_floor, dressed, floor, matt, near,
    },
};

const HALF_IN_HALVES: u16 = 0x3800;
const QUARTER_IN_HALVES: u16 = 0x3400;
const ONE_IN_HALVES: u16 = 0x3c00;
const HALF_ENCODED_AS_SRGB: f32 = 0.735_356_6;
const NITS: f32 = 20.0;
const SCREEN: Size = Size {
    width: 8,
    height: 8,
};
const WIDE: Size = Size {
    width: 4,
    height: 2,
};

fn of_one_grey(size: Size, grey: u16) -> Vec<u8> {
    let texel = [grey, grey, grey, ONE_IN_HALVES];

    (0..size.width * size.height)
        .flat_map(|_| texel)
        .flat_map(u16::to_ne_bytes)
        .collect()
}

fn glowing_by(texture: TextureId) -> Material {
    Material {
        nits: Textured {
            factor: Vec3::splat(NITS),
            texture: Some(texture),
        },
        ..matt(0.0, 0.0)
    }
}

#[test]
fn footage_fills_the_screen_as_far_as_its_shape_lets_it_and_is_shown_as_any_light() {
    if gpu_is_skipped() {
        return;
    }

    let gpu = Gpu::without_a_window(c"laurus-render tests", Validation::Required)
        .expect("a device that can trace rays")
        .compiling_once_used();
    let mut studio = Studio::new(&gpu).expect("a studio");
    let mut footage = Footage::default();

    let before = studio
        .screens(&footage, SCREEN, &ImageDescription::UNDESCRIBED)
        .expect("a black screen");

    footage.put(
        Projected::of_halves(&gpu, WIDE, &of_one_grey(WIDE, HALF_IN_HALVES)).expect("a still"),
    );

    let shown = studio
        .screens(&footage, SCREEN, &ImageDescription::UNDESCRIBED)
        .expect("a screen");
    let row = |row: u32| &shown[(row * SCREEN.width) as usize..][..SCREEN.width as usize];

    assert!(before.iter().all(|pixel| pixel[..3] == [0.0; 3]));
    assert_eq!(footage.size(), Some(WIDE));

    for bar in [0, 1, 6, 7] {
        assert!(row(bar).iter().all(|pixel| pixel[..3] == [0.0; 3]), "{bar}");
    }

    for within in 2..6 {
        assert!(
            row(within)
                .iter()
                .all(|pixel| (pixel[1] - HALF_ENCODED_AS_SRGB).abs() < 0.01),
            "{within}: {:?}",
            row(within)
        );
    }

    let complaints = gpu.complaints();

    assert_eq!(complaints.heard, 0, "{:?}", complaints.kept);
}

#[test]
fn a_texture_painted_again_glows_as_its_new_texels_say() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::with(|_| Vec::new());

    let mut loader = lit.world.loader();

    let texture = loader
        .texture(&Texels {
            coding: Coding::FourBytes,
            size: Size {
                width: 1,
                height: 1,
            },
            levels: &[vec![255; 4]],
        })
        .expect("a texture");
    let ground = Square {
        material: glowing_by(texture),
        ..floor(0.0)
    };
    let mesh = dressed(
        &mut loader,
        &ground,
        &Dressing {
            laid: |across| across,
            besides: Besides::NOTHING,
        },
    )
    .expect("a floor");
    let parcel = lit
        .world
        .take_in(loader.parcel().expect("a parcel"))
        .expect("taken in");

    lit.placings = [Placing {
        whose: 0,
        mesh,
        turned: Mat3::IDENTITY,
        at: DVec3::ZERO,
        pose: None,
        stillness: Stillness::Moves,
    }]
    .into_iter()
    .collect();

    let white = lit.nits(&[], NIGHT, down_at_the_floor(NO_STOPS), 2);

    for (grey, share) in [(HALF_IN_HALVES, 0.5), (QUARTER_IN_HALVES, 0.25)] {
        let still =
            Projected::of_halves(&lit.gpu, WIDE, &of_one_grey(WIDE, grey)).expect("a still");

        lit.world
            .repaint(parcel, (texture, still), &[glowing_by(texture)])
            .expect("painted again");

        let found = lit.nits(&[], NIGHT, down_at_the_floor(NO_STOPS), 2);

        assert!(near(found, NITS * share, 0.02), "{found} for {share}");
    }

    assert!(near(white, NITS, 0.02), "{white}");

    lit.heard_nothing();
}
