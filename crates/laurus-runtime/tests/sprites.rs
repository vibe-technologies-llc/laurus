use std::{
    fs::{self, File},
    path::Path,
    time::Duration,
};

use glam::Vec3;
use laurus_runtime::{Capture, Filming, Game, Lighting, Size, Stage, captured};
use laurus_scene::Id;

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
    sized_picture_into(path, [SIDE, SIDE], |across, _| texel(across));
}

pub fn sized_picture_into(
    path: &Path,
    [wide, high]: [u32; 2],
    texel: impl Fn(u32, u32) -> [u8; 4],
) {
    let file = File::create(path).expect("a file");
    let mut encoder = png::Encoder::new(file, wide, high);
    let texels = (0..wide * high)
        .flat_map(|at| texel(at % wide, at / wide))
        .collect::<Vec<_>>();

    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .and_then(|mut writer| writer.write_image_data(&texels))
        .expect("a picture");
}

pub fn brightness_over(pixels: &[u8], across: [f64; 2], up: [f64; 2]) -> f64 {
    channels_over(pixels, across, up).iter().sum()
}

pub fn channels_over(pixels: &[u8], across: [f64; 2], up: [f64; 2]) -> [f64; 3] {
    let column = |metres: f64| (WIDE as f64 * 0.5 + metres * PIXELS_A_METRE) as usize;
    let row = |metres: f64| (HIGH as f64 * 0.5 - metres * PIXELS_A_METRE) as usize;

    let (columns, rows) = (column(across[0])..column(across[1]), row(up[1])..row(up[0]));

    let count = (columns.len() * rows.len()) as f64;

    pixels
        .as_chunks::<3>()
        .0
        .iter()
        .enumerate()
        .filter(|(at, _)| columns.contains(&(at % WIDE)) && rows.contains(&(at / WIDE)))
        .fold([0.0; 3], |summed, (_, pixel)| {
            [0, 1, 2].map(|channel| summed[channel] + f64::from(pixel[channel]) / count)
        })
}

pub fn capture_of<'a>(into: &'a Path) -> Capture<'a> {
    Capture {
        view: Some("looking"),
        size: LOOKED_AT,
        frames: 16,
        filming: Filming::Settled,
        hdr: false,
        upscalers: None,
        accounts: false,
        counts_rays: false,
        peeks_at: None,
        into,
    }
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

        captured(&gpu, &mut stage, &capture_of(&into)).expect("a capture");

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

const STRIPES: &str = r#"
laurus = "scene"
version = 1

[flat]
high = 4.0

[sky]
sun_height = 45.0
sun_bearing = 180.0

[entities.nearest]
place.at = [0.0, 1.0, 0.0]
sprite = { picture = "stripes.png", wide = 4.0, high = 1.5, nearest = true }

[entities.smooth]
place.at = [0.0, -1.0, 0.0]
sprite = { picture = "stripes.png", wide = 4.0, high = 1.5 }

[entities.unsaid]
place.at = [10.0, 0.0, 0.0]
sprite = { picture = "wide.png" }

[entities.looking]
name = "looking"
place = {}
view = {}
"#;

const STRIPES_ACROSS: u32 = 4;

fn stripe(across: u32) -> [u8; 4] {
    if across.is_multiple_of(2) {
        [40, 40, 40, 255]
    } else {
        [220, 220, 220, 255]
    }
}

fn worst_of_a_stripe(pixels: &[u8], up: [f64; 2]) -> (f64, f64) {
    let over = |from: f64, to: f64| brightness_over(pixels, [from, to], up);
    let left_of = |stripe: u32| -(f64::from(STRIPES_ACROSS) * 0.5) + f64::from(stripe);

    let middles: Vec<f64> = (0..STRIPES_ACROSS)
        .map(|stripe| over(left_of(stripe) + 0.4, left_of(stripe) + 0.6))
        .collect();
    let contrast = (middles[1] - middles[0]).abs();
    let strayed = (0..STRIPES_ACROSS)
        .flat_map(|stripe| {
            let left = left_of(stripe);
            let middle = middles[stripe as usize];

            [over(left + 0.1, left + 0.25), over(left + 0.75, left + 0.9)]
                .map(|edge| (edge - middle).abs())
        })
        .fold(0.0, f64::max);

    (strayed, contrast)
}

#[test]
fn a_sprite_of_pixel_art_shows_each_texel_as_a_flat_square_under_either_lighting() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let into = scratch.path("shown.png");

    sized_picture_into(
        &scratch.path("stripes.png"),
        [STRIPES_ACROSS, 1],
        |across, _| stripe(across),
    );
    sized_picture_into(&scratch.path("wide.png"), [SIDE * 2, SIDE], |_, _| {
        [200, 200, 200, 255]
    });
    fs::write(scratch.path("scene.toml"), STRIPES).expect("a scene");

    let mut stage = Stage::open(
        &gpu,
        &scratch.path("scene.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a scene");

    for lighting in [Lighting::Traced, Lighting::Rasterized] {
        stage.lit_by(Some(lighting));

        captured(&gpu, &mut stage, &capture_of(&into)).expect("a capture");

        let (_, pixels) = shown(&into);
        let (nearest, contrast) = worst_of_a_stripe(&pixels, [0.6, 1.4]);
        let (smooth, smooth_contrast) = worst_of_a_stripe(&pixels, [-1.4, -0.6]);

        assert!(
            contrast > 100.0 && smooth_contrast > 100.0,
            "{lighting:?}: {contrast} and {smooth_contrast} between stripes"
        );
        assert!(
            nearest < contrast * 0.1,
            "{lighting:?}: an edge of a texel read nearest strays {nearest} of {contrast}"
        );
        assert!(
            smooth > smooth_contrast * 0.2,
            "{lighting:?}: an edge of a texel read smooth strays only {smooth} of {smooth_contrast}"
        );
    }

    let reach = stage
        .reach_of(&Id::new("unsaid").expect("an id"))
        .expect("a reach");

    assert_eq!(
        reach.within,
        [Vec3::new(-1.0, -0.5, 0.0), Vec3::new(1.0, 0.5, 0.0)]
    );
    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}

const TILES: &str = r#"
laurus = "scene"
version = 1

[flat]
high = 4.0

[sky]
sun_height = 45.0
sun_bearing = 180.0

[entities.nearest]
place.at = [-2.5, 1.75, 0.0]
tilemap = { tileset = "SET", pixels = 16, metres = 0.03125, nearest = true, tiles = """
ROWS
""" }

[entities.smooth]
place.at = [0.5, 1.75, 0.0]
tilemap = { tileset = "SET", pixels = 16, metres = 0.03125, tiles = """
ROWS
""" }

[entities.looking]
name = "looking"
place = {}
view = {}
"#;

const TILES_A_SIDE: usize = 64;

fn bled_green(pixels: &[u8], across: [f64; 2]) -> f64 {
    let [red, green, blue] = channels_over(pixels, across, [0.0, 1.5]);

    (green - blue) / red.max(1.0)
}

fn block_of_one_colour(colour: [u8; 3]) -> [u8; 16] {
    const MODE: u128 = 1 << 5;
    const OPAQUE: u128 = 0xFFFF << 50;

    let ends = (0..).zip(colour).fold(0, |bits, (channel, part)| {
        let part = u128::from(part >> 1);

        bits | (part | part << 7) << (8 + channel * 14)
    });

    (MODE | OPAQUE | ends).to_le_bytes()
}

fn blocks_whose_coarser_levels_are_a_neighbours() -> Vec<u8> {
    const BLOCKS_OF_FOUR_CURVED_CHANNELS: u32 = 99;
    const BYTES_OF_THE_HEADER: usize = 148;
    const LEVELS: u32 = 6;

    let (wide, high) = (SIDE * 2, SIDE);
    let mut bytes = b"DDS ".to_vec();

    bytes.resize(BYTES_OF_THE_HEADER, 0);

    for (at, number) in [
        (12, high),
        (16, wide),
        (28, LEVELS),
        (84, u32::from_le_bytes(*b"DX10")),
        (128, BLOCKS_OF_FOUR_CURVED_CHANNELS),
        (132, 3),
        (140, 1),
    ] {
        bytes[at..at + 4].copy_from_slice(&number.to_le_bytes());
    }

    for level in 0..LEVELS {
        let blocks = [wide, high].map(|side| (side >> level).max(1).div_ceil(4));

        for at in 0..blocks[0] * blocks[1] {
            let is_the_first_tile = level == 0 && at % blocks[0] < blocks[0] / 2;

            bytes.extend(block_of_one_colour(if is_the_first_tile {
                [200, 0, 0]
            } else {
                [0, 200, 0]
            }));
        }
    }

    bytes
}

#[test]
fn a_tileset_seen_from_afar_never_bleeds_a_tile_into_its_neighbour_read_nearest_or_smooth() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let into = scratch.path("shown.png");
    let rows = vec![vec!["0"; TILES_A_SIDE].join(" "); TILES_A_SIDE].join("\n");

    sized_picture_into(&scratch.path("tiles.png"), [SIDE * 2, SIDE], |across, _| {
        if across < SIDE {
            [200, 0, 0, 255]
        } else {
            [0, 200, 0, 255]
        }
    });
    fs::write(
        scratch.path("tiles.dds"),
        blocks_whose_coarser_levels_are_a_neighbours(),
    )
    .expect("a set in blocks");

    for set in ["tiles.png", "tiles.dds"] {
        fs::write(
            scratch.path("scene.toml"),
            TILES.replace("ROWS", &rows).replace("SET", set),
        )
        .expect("a scene");

        let mut stage = Stage::open(
            &gpu,
            &scratch.path("scene.toml"),
            &scratch.folders(),
            Game::default(),
        )
        .expect("a scene");

        for lighting in [Lighting::Traced, Lighting::Rasterized] {
            stage.lit_by(Some(lighting));

            captured(&gpu, &mut stage, &capture_of(&into)).expect("a capture");

            let (_, pixels) = shown(&into);
            let nearest = bled_green(&pixels, [-2.3, -0.7]);
            let smooth = bled_green(&pixels, [0.7, 2.3]);

            assert!(
                nearest < 0.02,
                "{set}, {lighting:?}: a tile read nearest from afar took {nearest} of its red in green"
            );
            assert!(
                smooth < 0.02,
                "{set}, {lighting:?}: a tile read smooth from afar took {smooth} of its red in green"
            );
        }
    }

    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}

const TILES_THAT_MOVE: &str = r#"
laurus = "scene"
version = 1

[flat]
high = 4.0

[sky]
sun_height = 45.0
sun_bearing = 180.0

[entities.ground]
place.at = [-2.0, 1.0, 0.0]
tilemap = { tileset = "tiles.png", pixels = 16, nearest = true, cycles = "0-2 4", tiles = """
0 1 3 0
2 3 3 1
""" }

[entities.looking]
name = "looking"
place = {}
view = {}
"#;

#[test]
fn tiles_that_move_turn_by_the_clock_alike_at_any_frame_rate_beside_those_that_keep_still() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let into = scratch.path("shown.png");

    sized_picture_into(&scratch.path("tiles.png"), [SIDE * 4, SIDE], |across, _| {
        [
            [200, 0, 0, 255],
            [0, 200, 0, 255],
            [0, 0, 200, 255],
            [120, 120, 120, 255],
        ][(across / SIDE) as usize]
    });
    fs::write(scratch.path("scene.toml"), TILES_THAT_MOVE).expect("a scene");

    for frames_a_second in [30, 60, 240] {
        let mut stage = Stage::open(
            &gpu,
            &scratch.path("scene.toml"),
            &scratch.folders(),
            Game::default(),
        )
        .expect("a scene");

        let mut frames = 0;

        for turned in 0..4_u32 {
            let frames_by_then = frames_a_second * (2 + 5 * turned) / 20;

            for _ in frames..frames_by_then {
                stage.advance(Duration::from_secs(1) / frames_a_second);
            }

            frames = frames_by_then;

            captured(&gpu, &mut stage, &capture_of(&into)).expect("a capture");

            let (_, pixels) = shown(&into);
            let leads = |left: f64, bottom: f64| {
                let parts = channels_over(
                    &pixels,
                    [left + 0.2, left + 0.8],
                    [bottom + 0.2, bottom + 0.8],
                );

                (0..3).max_by(|one, other| parts[*one].total_cmp(&parts[*other]))
            };
            let still = channels_over(&pixels, [-0.8, 0.8], [-0.8, -0.2]);

            for (left, bottom, own) in [
                (-2.0, 0.0, 0),
                (-1.0, 0.0, 1),
                (1.0, 0.0, 0),
                (-2.0, -1.0, 2),
                (1.0, -1.0, 1),
            ] {
                assert_eq!(
                    leads(left, bottom),
                    Some((own + turned as usize) % 3),
                    "{frames_a_second} a second, turned {turned}, {left} {bottom}"
                );
            }

            assert!((still[0] - still[1]).abs() < 12.0, "{still:?}");
        }
    }

    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}

const SHEET: &str = r#"
laurus = "scene"
version = 1

[flat]
high = 4.0

[sky]
sun_height = 45.0
sun_bearing = 180.0

[entities.wall]
place.at = [0.0, 0.0, -1.0]
sprite = { picture = "black.png", wide = 8.0, high = 6.0 }

[entities.nearest]
place.at = [-1.5, 1.0, 0.0]
sprite = { picture = "sheet.png", wide = 1.5, high = 1.5, nearest = true, columns = 4, frame = 1 }

[entities.smooth]
place.at = [1.5, 1.0, 0.0]
sprite = { picture = "sheet.png", wide = 1.5, high = 1.5, columns = 4, frame = 1 }

[entities.alone]
place.at = [1.5, -1.0, 0.0]
sprite = { picture = "green.png", wide = 1.5, high = 1.5 }

FAR

[entities.looking]
name = "looking"
place = {}
view = {}
"#;

const FRAMES_OF_THE_SHEET: u32 = 4;
const GREEN: [u8; 4] = [0, 220, 0, 255];
const RED: [u8; 4] = [220, 0, 0, 255];
const FAR_ACROSS: usize = 48;
const METRES_OF_ONE_FAR: f64 = 0.03125;

fn far_off() -> String {
    (0..FAR_ACROSS * FAR_ACROSS)
        .map(|at| {
            let [across, down] = [at % FAR_ACROSS, at / FAR_ACROSS].map(|side| side as f64);

            format!(
                "[entities.far-{at}]\nplace.at = [{}, {}, 0.0]\nsprite = {{ picture = \"sheet.png\", wide = {METRES_OF_ONE_FAR}, high = {METRES_OF_ONE_FAR}, nearest = {}, columns = 4, frame = 1 }}\n",
                -2.25 + (across + 0.5) * METRES_OF_ONE_FAR,
                -1.75 + (down + 0.5) * METRES_OF_ONE_FAR,
                at.is_multiple_of(2),
            )
        })
        .collect()
}

fn red_in_green(pixels: &[u8], across: [f64; 2], up: [f64; 2]) -> (f64, f64) {
    let [red, green, _] = channels_over(pixels, across, up);

    (red / green.max(1.0), green)
}

#[test]
fn a_sprite_shows_its_frame_of_a_sheet_and_none_of_its_neighbours_under_either_lighting() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let into = scratch.path("shown.png");

    sized_picture_into(
        &scratch.path("sheet.png"),
        [SIDE * FRAMES_OF_THE_SHEET, SIDE],
        |across, _| {
            if across / SIDE == 1 { GREEN } else { RED }
        },
    );
    picture_into(&scratch.path("black.png"), |_| [0, 0, 0, 255]);
    picture_into(&scratch.path("green.png"), |_| GREEN);
    fs::write(scratch.path("scene.toml"), SHEET.replace("FAR", &far_off())).expect("a scene");

    let mut stage = Stage::open(
        &gpu,
        &scratch.path("scene.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a scene");

    for lighting in [Lighting::Traced, Lighting::Rasterized] {
        stage.lit_by(Some(lighting));

        captured(&gpu, &mut stage, &capture_of(&into)).expect("a capture");

        let (_, pixels) = shown(&into);
        let (alone, _) = red_in_green(&pixels, [1.0, 2.0], [-1.5, -0.5]);
        let edges_of = |left: f64| [[left, left + 0.1], [left + 1.4, left + 1.5]];
        let shown = [
            ("nearest", edges_of(-2.25), [0.4, 1.6]),
            ("smooth", edges_of(0.75), [0.4, 1.6]),
            ("far", [[-2.1, -1.5], [-1.5, -0.9]], [-1.6, -0.4]),
        ];

        for (which, edges, up) in shown {
            for across in edges {
                let (red, green) = red_in_green(&pixels, across, up);

                assert!(
                    green > 30.0,
                    "{lighting:?}: {which} shows only {green} of green"
                );
                assert!(
                    red - alone < 0.02,
                    "{lighting:?}: {which} took {} of its green in red from the frames beside it",
                    red - alone
                );
            }
        }
    }

    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}

const IN_FOG: &str = r#"
laurus = "scene"
version = 1

[flat]
high = 4.0

[sky]
sun_height = 45.0
sun_bearing = 180.0

[fog]
visibility = 12.0
level = 2.0
thins_over = 1.0

[entities.near]
place.at = [-1.0, 0.0, 0.0]
sprite = { picture = "red.png", wide = 1.0, high = 3.0 }

[entities.far]
place.at = [1.0, 0.0, -60.0]
sprite = { picture = "red.png", wide = 1.0, high = 3.0 }

[entities.looking]
name = "looking"
place = {}
view = {}
"#;

const FOG: &str = "[fog]
visibility = 12.0
level = 2.0
thins_over = 1.0
";
const CLOUDS: &str = "[clouds]
covers = 1.0
level = -200.0
thick = 400.0
visibility = 12.0
";

fn how_red(pixels: &[u8], across: [f64; 2]) -> f64 {
    let [red, green, _] = channels_over(pixels, across, [-1.0, 1.0]);

    (red - green) / red.max(1.0)
}

#[test]
fn fog_and_clouds_in_a_flat_scene_begin_at_its_plane_and_not_at_its_far_eye() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let into = scratch.path("shown.png");

    picture_into(&scratch.path("red.png"), |_| RED);

    for (which, scene) in [
        ("fog", IN_FOG.to_owned()),
        ("clouds", IN_FOG.replace(FOG, CLOUDS)),
    ] {
        fs::write(scratch.path("scene.toml"), scene).expect("a scene");

        let mut stage = Stage::open(
            &gpu,
            &scratch.path("scene.toml"),
            &scratch.folders(),
            Game::default(),
        )
        .expect("a scene");

        for lighting in [Lighting::Traced, Lighting::Rasterized] {
            stage.lit_by(Some(lighting));

            captured(&gpu, &mut stage, &capture_of(&into)).expect("a capture");

            let (_, pixels) = shown(&into);
            let near = how_red(&pixels, [-1.3, -0.7]);
            let far = how_red(&pixels, [0.7, 1.3]);

            assert!(
                near > 0.6,
                "{lighting:?}: what stands in the plane keeps only {near} of its red in {which}"
            );
            assert!(
                far < near * 0.5,
                "{lighting:?}: what stands far behind it keeps {far} of its red in {which}"
            );
        }
    }

    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}
