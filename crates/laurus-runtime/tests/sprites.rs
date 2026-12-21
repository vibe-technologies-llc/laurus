use std::{
    fs::{self, File},
    path::Path,
};

use laurus_runtime::{Capture, Filming, Game, Lighting, Size, Stage, captured};

use crate::{
    gpu_is_skipped,
    staging::{Scratch, gpu, shown},
};

const WIDE: usize = 128;
const HIGH: usize = 96;
const LOOKED_AT: Size = Size {
    width: WIDE as u32,
    height: HIGH as u32,
};
const METRES_HIGH: f64 = 4.0;
const PIXELS_A_METRE: f64 = HIGH as f64 / METRES_HIGH;
const SIDE: u32 = 16;

const LEANING_SUN: &str = r#"
laurus = "scene"
version = 1

[flat]
high = 4.0

[sky]
sun_height = 45.0
sun_bearing = 180.0

[entities.wall]
place.at = [0.0, 0.0, -1.0]
sprite = { picture = "white.png", wide = 6.0, high = 5.0 }

[entities.half]
sprite = { picture = "half.png" }

[entities.looking]
name = "looking"
place = {}
view = {}
"#;

fn picture_into(path: &Path, texel: impl Fn(u32) -> [u8; 4]) {
    let file = File::create(path).expect("a file");
    let mut encoder = png::Encoder::new(file, SIDE, SIDE);
    let texels = (0..SIDE * SIDE)
        .flat_map(|at| texel(at % SIDE))
        .collect::<Vec<_>>();

    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .and_then(|mut writer| writer.write_image_data(&texels))
        .expect("a picture");
}

fn brightness_over(pixels: &[u8], across: [f64; 2], up: [f64; 2]) -> f64 {
    let column = |metres: f64| (WIDE as f64 * 0.5 + metres * PIXELS_A_METRE) as usize;
    let row = |metres: f64| (HIGH as f64 * 0.5 - metres * PIXELS_A_METRE) as usize;

    let (columns, rows) = (column(across[0])..column(across[1]), row(up[1])..row(up[0]));

    let summed = pixels
        .as_chunks::<3>()
        .0
        .iter()
        .enumerate()
        .filter(|(at, _)| columns.contains(&(at % WIDE)) && rows.contains(&(at / WIDE)))
        .map(|(_, pixel)| pixel.iter().copied().map(f64::from).sum::<f64>())
        .sum::<f64>();

    summed / (columns.len() * rows.len()) as f64
}

#[test]
fn a_sprite_casts_the_shadow_of_what_its_cut_keeps_under_either_lighting() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let into = scratch.path("shown.png");

    picture_into(&scratch.path("white.png"), |_| [230, 230, 230, 255]);
    picture_into(&scratch.path("half.png"), |across| {
        if across < SIDE / 2 {
            [230, 230, 230, 255]
        } else {
            [0, 0, 0, 0]
        }
    });
    fs::write(scratch.path("scene.toml"), LEANING_SUN).expect("a scene");

    let mut stage = Stage::open(
        &gpu,
        &scratch.path("scene.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a scene");

    for lighting in [Lighting::Traced, Lighting::Rasterized] {
        stage.lit_by(Some(lighting));

        let capture = Capture {
            view: Some("looking"),
            size: LOOKED_AT,
            frames: 16,
            filming: Filming::Settled,
            hdr: false,
            upscalers: None,
            accounts: false,
            counts_rays: false,
            peeks_at: None,
            into: &into,
        };

        captured(&gpu, &mut stage, &capture).expect("a capture");

        let (_, pixels) = shown(&into);
        let shadowed = brightness_over(&pixels, [-0.4, -0.1], [-1.4, -0.6]);
        let through_the_cut = brightness_over(&pixels, [0.1, 0.4], [-1.4, -0.6]);
        let beside = brightness_over(&pixels, [1.2, 1.8], [-1.4, -0.6]);

        assert!(
            shadowed < beside * 0.6,
            "{lighting:?}: {shadowed} in the shadow, {beside} beside it"
        );
        assert!(
            through_the_cut > beside * 0.9,
            "{lighting:?}: {through_the_cut} through the cut, {beside} beside it"
        );
    }

    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}
