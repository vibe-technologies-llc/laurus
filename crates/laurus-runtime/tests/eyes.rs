use std::{fs, time::Duration};

use glam::DVec3;
use laurus_runtime::{Block, Capture, Filming, Game, Size, Stage, block_into, captured};
use laurus_scene::{Id, Known, Place};

use crate::{
    gpu_is_skipped,
    staging::{Scratch, gpu, shown},
};

const SIZE: Size = Size {
    width: 324,
    height: 180,
};
const UNITS_A_PIXEL: usize = 6;
const PANEL: usize = 480 / UNITS_A_PIXEL;
const FRAME: usize = 48 / UNITS_A_PIXEL;
const ENOUGH: usize = 60;
const RED: [u8; 3] = [200, 10, 10];
const BLUE: [u8; 3] = [10, 10, 200];

const ROOM: &str = r#"
laurus = "scene"
version = 1

[sky]
sun_height = 45.0

[entities.eyes]
view = {}

[entities.red-wall]
place.at = [0.0, 0.0, -8.0]
model.file = "red.glb"

[entities.blue-wall]
place.at = [100.0, 0.0, -8.0]
model.file = "blue.glb"

[entities.cart]
place.at = [100.0, 0.0, 0.0]

[entities.looker]
parent = "cart"
view = { rank = 1 }

[entities.shown]
panel = {
    stands = "left",
    wide = 480.0,
    high = 480.0,
    within = 48.0,
    colour = [0.0, 1.0, 0.0],
    opacity = 1.0
}
eye.of = "looker"

[entities.lost]
panel = {
    stands = "right",
    wide = 480.0,
    high = 480.0,
    colour = [0.0, 1.0, 0.0],
    opacity = 1.0
}
eye.of = "nowhere"
"#;

type Pixels = Vec<[u8; 3]>;

fn is_of(colour: [u8; 3]) -> impl Fn(&[u8; 3]) -> bool {
    let most = (0..3).max_by_key(|part| colour[*part]).unwrap_or_default();

    move |pixel| (0..3).all(|part| part == most || pixel[most] > pixel[part].saturating_add(40))
}

fn within(pixels: &Pixels, left: usize) -> Pixels {
    let top = (SIZE.height as usize - PANEL) / 2;

    (top + FRAME + 1..top + PANEL - FRAME - 1)
        .flat_map(|row| {
            let first = row * SIZE.width as usize;

            pixels[first + left + FRAME + 1..first + left + PANEL - FRAME - 1].to_vec()
        })
        .collect()
}

#[test]
fn a_panel_shows_what_is_seen_from_something_in_the_scene_wherever_that_goes() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let into = scratch.path("shown.png");

    for (file, colour) in [("red.glb", RED), ("blue.glb", BLUE)] {
        let wall = Block {
            size: [30.0, 30.0, 0.5],
            is_round: false,
            colour,
            top: None,
            glows: 0.0,
        };

        block_into(&scratch.path(file), &wall).expect("a wall");
    }

    fs::write(scratch.path("scene.toml"), ROOM).expect("a scene");

    let mut stage = Stage::open(
        &gpu,
        &scratch.path("scene.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a stage");

    let capture = |stage: &mut Stage| -> Pixels {
        let capture = Capture {
            view: None,
            size: SIZE,
            frames: 4,
            filming: Filming::Settled,
            hdr: false,
            upscalers: None,
            accounts: false,
            counts_rays: false,
            peeks_at: None,
            into: &into,
        };

        captured(&gpu, stage, &capture).expect("a capture");

        shown(&into).1.as_chunks::<3>().0.to_vec()
    };
    let the_looker_is_at = |stage: &mut Stage, at: DVec3| {
        let world = &mut stage.game.world;
        let cart = world
            .resource::<Known>()
            .entity(&Id::new("cart").expect("an id"))
            .expect("a cart");

        world.get_mut::<Place>(cart).expect("a place").at = at.to_array();
        stage.advance(Duration::ZERO);
    };

    let far_away = capture(&mut stage);

    the_looker_is_at(&mut stage, DVec3::ZERO);

    let beside_it = capture(&mut stage);

    let middle = SIZE.width as usize / 2 + SIZE.height as usize / 2 * SIZE.width as usize;
    let the_lost_one = SIZE.width as usize - PANEL;

    assert!(is_of(RED)(&far_away[middle]), "{:?}", far_away[middle]);

    for (pixels, colour) in [(&far_away, BLUE), (&beside_it, RED)] {
        let seen = within(pixels, 0);
        let lost = within(pixels, the_lost_one);

        assert!(seen.len() > ENOUGH);
        assert!(seen.iter().all(is_of(colour)), "{:?}", seen[0]);
        assert!(lost.iter().all(is_of([0, 255, 0])), "{:?}", lost[0]);
    }
}
