use std::{
    env,
    time::{Duration, Instant},
};

use laurus_asset::Wanted;
use laurus_physics::Solid;
use laurus_render::{Gpu, Validation, World};
use laurus_scene::{Id, Known, Place, Scene, Standing, Tilemap, Written};
use laurus_script::{Faults, Script, Scripts};

use crate::{
    game::Game,
    roots::Roots,
    sprites::{Seen, Sprites},
    watch::Watcher,
};

const FILE: &str = "paints.rhai";
const A_SIXTIETH: Duration = Duration::from_nanos(1_000_000_000 / 60);
const MESH: &str = "mesh";
const SIDES: [usize; 2] = [256, 4096];
const FRAMES: usize = 60;
const PAINTS_ONE: &str = r#"
let frame = 0;

fn each_step(seconds) {
    frame += 1;
    paint_tiles(me, 40 + frame % 20, 20 + frame / 20 % 8, 1, 1, frame % 7);
}
"#;
const PAINTS_NOTHING: &str = "fn each_step(seconds) { }";

fn a_country(side: usize) -> String {
    let mut text = String::with_capacity(side * side * 3);

    for row in 0..side {
        for column in 0..side {
            let is_a_cave = (column / 8 * 7 + row / 8 * 13) % 16 == 0;
            let is_sky = row < 24 + (column / 5) % 9;

            text.push_str(match (is_sky || is_a_cave, column % 3) {
                (true, _) => ". ",
                (false, 0) => "1 ",
                (false, 1) => "12 ",
                (false, _) => "3 ",
            });
        }

        text.push('\n');
    }

    text
}

fn told(mut times: Vec<f64>) -> String {
    times.sort_by(f64::total_cmp);

    format!(
        "{:9.3} ms in the middle, {:9.3} at worst",
        times[times.len() / 2],
        times[times.len() - 1]
    )
}

#[test]
#[ignore = "it measures and proves nothing"]
fn what_it_costs_to_paint_a_map_every_frame_and_to_draw_it() {
    let folder = env::temp_dir();
    let roots = Roots::of(&folder.join("scene.toml"), None, &folder);
    let watcher = Watcher::within(roots.clone());
    let gpu = Gpu::without_a_window(c"tilemaps", Validation::Off).expect("a device");

    for (side, is_solid, script) in SIDES.into_iter().flat_map(|side| {
        [
            (side, false, PAINTS_NOTHING),
            (side, false, PAINTS_ONE),
            (side, true, PAINTS_ONE),
        ]
    }) {
        let mut world = World::new(&gpu).expect("a world");
        let mut sprites = Sprites::kept_in(
            folder.join("library"),
            roots.clone(),
            &watcher,
            Wanted::default(),
        );
        let mut game = Game::default();
        let id = Id::new("ground").expect("an id");

        let written = Written::default()
            .with(&Place::default())
            .with(&Tilemap {
                tiles: a_country(side).into(),
                ..Tilemap::default()
            })
            .with(&Script {
                file: FILE.to_owned(),
                ..Script::default()
            });
        let written = if is_solid {
            written.with(&Solid {
                shape: MESH.to_owned(),
                ..Solid::default()
            })
        } else {
            written
        };
        let scene = Scene {
            entities: [(id.clone(), written)].into(),
            ..Scene::default()
        };

        game.world
            .resource_mut::<Scripts>()
            .read(FILE, script)
            .expect("a script");

        let begun = Instant::now();

        game.begin(&scene).expect("a scene");
        game.advance(A_SIXTIETH);

        let began_in = begun.elapsed();

        sprites.sees([Seen {
            middle: glam::DVec2::new(48.0, -24.0),
            half: glam::DVec2::new(16.0, 9.0),
        }]);

        let begun = Instant::now();

        sprites.follow_until_all_is_here(&mut game.world, &mut world);

        let drawn_in = begun.elapsed();
        let ground = game.world.resource::<Known>().entity(&id).expect("a map");

        let mut steps = Vec::new();
        let mut follows = Vec::new();
        let mut shown = Vec::new();
        let mut mesh_before = None;

        for _ in 0..FRAMES {
            let frame = Instant::now();

            game.advance(A_SIXTIETH);
            steps.push(frame.elapsed().as_secs_f64() * 1e3);

            let begun = Instant::now();

            sprites.follow(&mut game.world, &mut world);
            follows.push(begun.elapsed().as_secs_f64() * 1e3);

            let mesh = sprites
                .tilemap_stood(ground, &Standing::default(), 0.0)
                .first()
                .map(|placing| placing.mesh);

            shown.push(mesh != mesh_before);
            mesh_before = mesh;

            std::thread::sleep(A_SIXTIETH.saturating_sub(frame.elapsed()));
        }

        println!(
            "{side} a side, solid {is_solid}, painted {}: begun in {began_in:?}, drawn at first in {drawn_in:?}\n    a step {}\n    drawing it {}\n    shown anew in {} of {FRAMES} frames, faults {:?}",
            script == PAINTS_ONE,
            told(steps),
            told(follows),
            shown.iter().filter(|anew| **anew).count(),
            game.world.resource::<Faults>().0.first(),
        );
    }
}
