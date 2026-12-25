use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, BTreeSet},
    time::Duration,
};

use bevy_ecs::entity::Entity;
use glam::DVec3;
use laurus_navigation::{By, Tile, TileAt};
use laurus_physics::{Solid, Walking};
use laurus_scene::{Id, Lattice, Place, Scene, Tilemap, Tiles, Weave, Written};

use super::{A_SIXTIETH, after_steps, at, entity, has_arrived, saved, until};
use crate::{
    game::Game,
    navigation::{Headings, Navigates, Navigation, feet_of, reaches},
    saves::{changes_in, comes_back_in},
};

const RATES: [u32; 3] = [30, 60, 240];
const DEEP: f64 = 0.4;

const TILES: &str = r#"
laurus = "scene"
version = 1
flat = {}

[entities.ground]
place.at = [0.0, 6.0, 0.0]
tilemap = {
    feels = """
platform 8
ladder 9
slope 0 1 10
""",
    tiles = """
. . . . . . . . . . . . . . . .
. . . . . . . . 9 8 8 8 . . . .
. . . . . . . . 9 . . . . . . .
. . . 3 3 3 3 3 9 . . . . . . .
. . . . . . . . 9 . . . . . . .
. . . . . . . . 9 . . . . 10 1 1
1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1
"""
}
solid.shape = "mesh"
"#;

const ON_THE_WALKWAY: [f64; 3] = [11.0, 5.0, DEEP];
const ON_THE_SHELF: [f64; 3] = [4.0, 3.0, DEEP];
const AT_THE_LEFT: [f64; 3] = [1.0, 0.0, DEEP];
const ON_THE_HILL: [f64; 3] = [15.0, 1.0, DEEP];

const A_MAZE: &str = r#"
laurus = "scene"
version = 1
flat.falls = false

[entities.walls]
place.at = [-8.0, 5.0, 0.0]
tilemap.tiles = """
1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1
1 . . . . . . 1 1 1 . . . . . 1
1 . . . . . . 1 1 1 . . . . . 1
1 . . . . . . 1 1 1 . . . . . 1
1 . . . . . . 1 1 1 . . . . . 1
1 . . . . . . 1 1 1 . . . . . 1
1 . . . . . . . . . . . . . . 1
1 . . . . . . 1 1 1 . . . . . 1
1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1
"""
solid.shape = "mesh"
"#;

fn someone(id: &str, at: [f64; 3], more: &str) -> String {
    format!(
        "\n[entities.{id}]\nplace.at = {at:?}\n\
         walker = {{ height = 1.2, width = 0.5, step = 0.2, passes = \"people\", layer = \"people\" }}\n\
         navigates = {{ speed = 3.0, {more} }}\n"
    )
}

fn begun(scene: &str) -> Game {
    let mut game = Game::default();

    let scene = Scene::read(scene, game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");
    game
}

fn sends(game: &mut Game, id: &str, to: [f64; 3]) {
    let entity = entity(game, id);

    game.world
        .get_mut::<Navigates>(entity)
        .expect("it navigates")
        .to = Some(to);
}

fn crosses_by(game: &Game, id: &str) -> Option<By> {
    game.world
        .resource::<Headings>()
        .crosses_by(entity(game, id))
}

fn comes_to(game: &mut Game, id: &str, to: [f64; 3], seconds: usize) -> Vec<By> {
    let crossed = RefCell::new(Vec::new());

    sends(game, id, to);
    game.advance(A_SIXTIETH);

    let is_there = until(game, seconds, |game| {
        let mut crossed = crossed.borrow_mut();

        if let Some(by) = crosses_by(game, id)
            && crossed.last() != Some(&by)
        {
            crossed.push(by);
        }

        has_arrived(game, id)
    });
    let ends = at(game, id);
    let crossed = crossed.into_inner();

    assert!(is_there, "{id} is at {ends}: {crossed:?}");
    assert!(ends.distance(DVec3::from(to)) < 0.4, "{ends} {to:?}");

    crossed
}

#[test]
fn a_walker_in_a_plane_finds_its_way_up_a_ladder_and_drops_through_a_walkway_and_off_a_shelf() {
    let mut game = begun(&format!(
        "{TILES}{}",
        someone("guard", AT_THE_LEFT, "drops = 6.0")
    ));

    let up = comes_to(&mut game, "guard", ON_THE_WALKWAY, 20);
    let down = comes_to(&mut game, "guard", ON_THE_HILL, 20);
    let to_the_shelf = comes_to(&mut game, "guard", ON_THE_SHELF, 20);
    let off_it = comes_to(&mut game, "guard", AT_THE_LEFT, 20);

    assert_eq!(up, [By::Climb]);
    assert_eq!(down, [By::Drop]);
    assert_eq!(to_the_shelf, [By::Climb]);
    assert_eq!(off_it, [By::Drop]);
    assert_eq!(
        game.world
            .get::<Place>(entity(&game, "guard"))
            .expect("placed")
            .bearing,
        0.0
    );
}

#[test]
fn a_walker_in_a_plane_who_neither_climbs_nor_leaps_stays_on_the_ground_and_one_who_leaps_goes_up_through()
 {
    let more = "climbs = false, leaps = 9.0, drops = 6.0";
    let mut game = begun(&format!(
        "{TILES}{}{}",
        someone("walks", AT_THE_LEFT, "climbs = false"),
        someone("leaps", [3.0, 0.0, DEEP], more)
    ));

    until(&mut game, 1, |_| false);

    let reached = |game: &Game, id: &str, to: [f64; 3]| {
        let entity: Entity = entity(game, id);

        reaches(
            &game.world,
            entity,
            feet_of(&game.world, entity),
            DVec3::from(to),
        )
    };

    assert!(reached(&game, "walks", ON_THE_HILL));
    assert!(!reached(&game, "walks", ON_THE_SHELF));
    assert!(!reached(&game, "walks", ON_THE_WALKWAY));

    let up = comes_to(&mut game, "leaps", ON_THE_SHELF, 20);

    assert_eq!(up, [By::Leap]);
}

#[test]
fn a_way_in_a_plane_ends_alike_at_every_rate_of_frames() {
    for (from, to) in [
        (AT_THE_LEFT, ON_THE_WALKWAY),
        (ON_THE_WALKWAY, ON_THE_HILL),
        (ON_THE_SHELF, AT_THE_LEFT),
    ] {
        let ends = RATES.map(|rate| {
            let mut game = begun(&format!(
                "{TILES}{}",
                someone("guard", from, &format!("drops = 6.0, to = {to:?}"))
            ));

            after_steps(&mut game, 12 * 60, |_| {
                Duration::from_nanos(u64::from(1_000_000_000 / rate + 1))
            });

            let ends = at(&game, "guard");

            assert!(ends.distance(DVec3::from(to)) < 0.4, "{ends} {to:?}");

            ends
        });

        assert_eq!(ends[0], ends[1]);
        assert_eq!(ends[1], ends[2]);
    }
}

#[test]
fn a_save_made_on_a_ladder_in_a_plane_goes_on_up_once_loaded() {
    let scene = format!("{TILES}{}", someone("guard", AT_THE_LEFT, ""));
    let mut game = begun(&scene);

    sends(&mut game, "guard", ON_THE_WALKWAY);

    let is_halfway = until(&mut game, 20, |game| at(game, "guard").y > 2.0);
    let read = Scene::read(&scene, game.registry()).expect("a scene");
    let section = saved(&mut game, &read);

    let mut back = Game::default();

    let changed = changes_in(&section, back.registry())
        .and_then(|changes| changes.made_to(read.clone()))
        .expect("a scene");

    back.fill(&changed).expect("it is filled");
    comes_back_in(&mut back.world, &section);
    back.comes_to_life();

    assert!(is_halfway);
    assert!(until(&mut back, 20, |game| has_arrived(game, "guard")));
    assert!(at(&back, "guard").distance(DVec3::from(ON_THE_WALKWAY)) < 0.4);
}

#[test]
fn walkers_in_a_plane_seen_from_above_go_round_its_walls_and_one_another() {
    let mut game = begun(&format!(
        "{A_MAZE}{}{}",
        someone("one", [-6.0, 3.0, DEEP], "to = [6.0, 3.0, 0.4]"),
        someone("other", [6.0, 2.0, DEEP], "to = [-6.0, 2.0, 0.4]")
    ));
    let lowest = Cell::new(f64::INFINITY);

    let are_there = until(&mut game, 30, |game| {
        lowest.set(lowest.get().min(at(game, "one").y));

        has_arrived(game, "one") && has_arrived(game, "other")
    });

    assert!(are_there, "{} {}", at(&game, "one"), at(&game, "other"));
    assert!((-2.0..-1.0).contains(&lowest.get()), "{lowest:?}");
    assert!(at(&game, "one").distance(DVec3::new(6.0, 3.0, DEEP)) < 0.4);
    assert!(
        game.world
            .get::<Walking>(entity(&game, "one"))
            .is_some_and(|walking| walking.wanted.z == 0.0)
    );
}

const LONG: usize = 96;

fn a_country(falls: bool) -> Tiles {
    let rows: Vec<String> = (0..LONG)
        .map(|row| {
            (0..LONG)
                .map(|column| {
                    let is_a_shelf = row % 6 == 2 && column % 11 < 5;
                    let is_a_ladder = column % 23 == 9 && row > 60;

                    match (falls, row) {
                        (true, 90..) => "1 ",
                        (true, 60..) if is_a_ladder => "9 ",
                        (true, 60..) if is_a_shelf => "8 ",
                        (true, _) => ". ",
                        (false, _) if row % 7 == 3 && column % 9 != 4 => "1 ",
                        (false, _) => ". ",
                    }
                })
                .collect()
        })
        .collect();

    Tiles::read(&rows.join("\n")).expect("a grid")
}

fn with_a_guard(falls: bool, tiles: &Tiles) -> Game {
    begun(&format!(
        "laurus = \"scene\"\nversion = 1\nflat.falls = {falls}\n\n[entities.ground]\n\
         place.at = [0.0, 90.0, 0.0]\nsolid.shape = \"mesh\"\n\
         tilemap = {{ feels = \"platform 8\\nladder 9\\nslope 0 1 10\", tiles = \"\"\"\n{}\n\"\"\" }}\n{}",
        tiles.written(),
        someone(
            "guard",
            [48.5, if falls { 0.0 } else { 42.5 }, DEEP],
            "drops = 6.0"
        )
    ))
}

fn is_laid(game: &mut Game) {
    for _ in 0..60 {
        game.advance(A_SIXTIETH);
    }

    assert!(until(game, 20, |game| game
        .world
        .resource::<Navigation>()
        .is_whole()));
}

fn laid(game: &Game) -> BTreeMap<TileAt, (u64, Tile)> {
    game.world
        .resource::<Navigation>()
        .meshes()
        .flat_map(|mesh| {
            mesh.tiles().map(|tile| {
                (
                    tile.at(),
                    (mesh.laid_as(tile.at()).expect("it is laid"), tile.clone()),
                )
            })
        })
        .collect()
}

#[test]
fn a_map_painted_is_laid_as_one_made_so_and_only_the_tiles_beside_what_changed_are_laid_anew() {
    for falls in [true, false] {
        let mut tiles = a_country(falls);

        let mut game = with_a_guard(falls, &tiles);

        is_laid(&mut game);

        let was = laid(&game);
        let ground = entity(&game, "ground");

        for (column, row, tile) in [
            (5, 88, Some(1)),
            (6, 89, Some(10)),
            (4, 89, None),
            (7, 86, Some(8)),
            (8, 87, Some(3)),
        ] {
            tiles.put([column, row], tile);
        }

        game.world.get_mut::<Tilemap>(ground).expect("a map").tiles = tiles.clone().into();
        is_laid(&mut game);

        let now = laid(&game);
        let mut afresh = with_a_guard(falls, &tiles);

        is_laid(&mut afresh);

        let afresh = laid(&afresh);
        let anew: BTreeSet<TileAt> = now
            .iter()
            .filter(|(at, (laid_as, _))| was.get(at).is_none_or(|(was, _)| was != laid_as))
            .map(|(at, _)| *at)
            .collect();

        assert!(was.len() >= 5, "{}", was.len());
        assert!((1..=2).contains(&anew.len()), "{anew:?}");
        assert!(anew.iter().any(|at| now[at].1 != was[at].1));
        assert_eq!(
            now.keys().collect::<Vec<_>>(),
            afresh.keys().collect::<Vec<_>>()
        );

        for (at, (_, tile)) in &now {
            assert!(*tile == afresh[at].1, "{falls} {at}");
        }
    }
}

#[test]
fn walkers_go_round_the_walls_of_every_grid() {
    let walls = |grid: Weave| Tilemap {
        grid: grid.name().to_owned(),
        tiles: Tiles::read(
            &(0..14)
                .map(|row| {
                    (0..14)
                        .map(|column| if column == 7 && row < 11 { "1 " } else { ". " })
                        .collect::<String>()
                })
                .collect::<Vec<_>>()
                .join("\n"),
        )
        .expect("a grid")
        .into(),
        ..Tilemap::default()
    };

    for grid in Weave::ALL {
        let tilemap = walls(grid);
        let lattice = Lattice::of(&tilemap);
        let place = |cell: [i64; 2]| {
            let at = lattice.middle(cell);

            [at.x, at.y, 0.0]
        };

        let mut scene = Scene::read(
            &format!(
                "laurus = \"scene\"\nversion = 1\nflat.falls = false\n{}",
                someone("guard", place([4, 4]), "")
            ),
            Game::default().registry(),
        )
        .expect("a scene");

        scene.entities.insert(
            Id::new("walls").expect("an id"),
            Written::default().with(&tilemap).with(&Solid {
                shape: "mesh".to_owned(),
                ..Solid::default()
            }),
        );

        let mut game = Game::default();
        let to = place([10, 4]);

        game.begin(&scene).expect("it begins");
        sends(&mut game, "guard", to);
        game.advance(A_SIXTIETH);

        let is_in_a_wall = Cell::new(false);
        let is_there = until(&mut game, 30, |game| {
            let [column, row] = lattice.cell_at(at(game, "guard").truncate());

            is_in_a_wall.set(is_in_a_wall.get() || (column == 7 && (0..11).contains(&row)));
            has_arrived(game, "guard")
        });

        assert!(is_there, "{grid:?} {}", at(&game, "guard"));
        assert!(
            at(&game, "guard").distance(DVec3::from(to)) < 0.5,
            "{grid:?}"
        );
        assert!(!is_in_a_wall.get(), "{grid:?}");
    }
}
