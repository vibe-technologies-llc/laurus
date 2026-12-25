mod costs;

use std::time::Duration;

use laurus_scene::{Id, Known, Place, Scene, Tilemap, Written};
use laurus_script::{Faults, Script, Scripts};

use crate::game::Game;

const FILE: &str = "digs.rhai";
const A_SIXTIETH: Duration = Duration::from_nanos(1_000_000_000 / 60);
const DIGS_AND_BUILDS: &str = r#"
fn begins() {
    paint_tiles(me, 0, 1, 4, 2, "grass");
    paint_tiles(me, 1, 1, 1, 1, ());
    paint_tiles(me, 3, 0, 9, 1, 30);

    let cell = cell_at(me, vec(12.5, 18.5, 0));

    me.tilemap.layer = tile_at(me, cell.column, cell.row);

    if tile_at(me, 1, 1) == () && tile_at(me, -1, 7) == () {
        me.tilemap.nits = 5.0;
    }
}
"#;

fn painted_by(script: &str) -> (Tilemap, Vec<String>) {
    painted_on(
        &Tilemap {
            tiles: ". . . .\n. . . .\n. . . .\n".into(),
            kinds: "grass edges 0 4\n".to_owned(),
            ..Tilemap::default()
        },
        script,
    )
}

fn painted_on(tilemap: &Tilemap, script: &str) -> (Tilemap, Vec<String>) {
    let mut game = Game::default();
    let id = Id::new("ground").expect("an id");

    let scene = Scene {
        entities: [(
            id.clone(),
            Written::default()
                .with(&Place {
                    at: [10.0, 20.0, 0.0],
                    ..Place::default()
                })
                .with(tilemap)
                .with(&Script {
                    file: FILE.to_owned(),
                    ..Script::default()
                }),
        )]
        .into(),
        ..Scene::default()
    };

    game.world
        .resource_mut::<Scripts>()
        .read(FILE, script)
        .expect("a script");
    game.begin(&scene).expect("a scene");
    game.advance(A_SIXTIETH);

    let ground = game
        .world
        .resource::<Known>()
        .entity(&id)
        .expect("a tilemap");
    let faults = &game.world.resource::<Faults>().0;

    (
        game.world
            .get::<Tilemap>(ground)
            .expect("a tilemap")
            .clone(),
        faults.iter().map(|fault| format!("{fault:?}")).collect(),
    )
}

#[test]
fn a_script_paints_kinds_and_tiles_clears_them_and_reads_what_lies_in_a_cell() {
    let (ground, faults) = painted_by(DIGS_AND_BUILDS);

    assert!(faults.is_empty(), "{faults:?}");
    assert_eq!(ground.tiles.text(), ". . . 30\n0 . 1 3\n9 14 10 11\n");
    assert_eq!(ground.nits, 5.0);
    assert_eq!(ground.layer, 1);
}

#[test]
fn a_script_that_paints_a_kind_there_is_not_is_told_so_and_nothing_changes() {
    let (ground, faults) = painted_by("fn begins() { paint_tiles(me, 0, 0, 2, 2, \"water\"); }");

    assert_eq!(ground.tiles.text(), ". . . .\n. . . .\n. . . .\n");
    assert!(
        faults.iter().any(|fault| fault.contains("water")),
        "{faults:?}"
    );
}

const TURNS_AND_COPIES: &str = r#"
fn begins() {
    paint_tiles(me, 0, 0, 1, 1, "3mr");
    paint_tiles(me, 1, 0, 1, 1, tile_laid(me, 0, 0));
    paint_tiles(me, 2, 0, 1, 1, "3rm");
    paint_tiles(me, 3, 0, 1, 1, 7);

    if tile_at(me, 0, 0) == 3 && tile_laid(me, 3, 0) == "7" && tile_laid(me, 0, 1) == () {
        me.tilemap.nits = 5.0;
    }
}
"#;

#[test]
fn a_script_lays_tiles_turned_and_reads_how_they_lie() {
    let (ground, faults) = painted_by(TURNS_AND_COPIES);

    assert!(faults.is_empty(), "{faults:?}");
    assert_eq!(ground.tiles.text(), "3mr 3mr 3ml 7\n. . . .\n. . . .\n");
    assert_eq!(ground.nits, 5.0);
}

#[test]
fn a_script_that_lays_what_is_no_tile_is_told_so_and_nothing_changes() {
    let (ground, faults) = painted_by("fn begins() { paint_tiles(me, 0, 0, 2, 2, \"3x\"); }");

    assert_eq!(ground.tiles.text(), ". . . .\n. . . .\n. . . .\n");
    assert!(
        faults.iter().any(|fault| fault.contains("3x")),
        "{faults:?}"
    );
}

const GOES_THERE_AND_BACK: &str = r#"
fn begins() {
    let agree = 0;

    for column in 0..4 {
        for row in 0..3 {
            let cell = cell_at(me, place_of_cell(me, column, row));

            if cell.column == column && cell.row == row {
                agree += 1;
            }
        }
    }

    me.tilemap.layer = agree;
    paint_tiles(me, 1, 1, 2, 1, "grass");
}
"#;

#[test]
fn a_script_finds_a_cell_by_its_middle_on_any_grid_and_paints_kinds_by_the_neighbours_of_that_grid()
{
    let painted = [
        ("square", "grass edges 0 4", ". . . .\n. 13 15 .\n. . . .\n"),
        (
            "isometric",
            "grass edges 0 4",
            ". . . .\n. 13 15 .\n. . . .\n",
        ),
        (
            "hexagons",
            "grass counted-sides 0",
            ". . . .\n. 2 16 .\n. . . .\n",
        ),
        (
            "hexagons-flat",
            "grass counted-sides 0",
            ". . . .\n. 2 16 .\n. . . .\n",
        ),
    ];

    for (grid, kinds, expected) in painted {
        let (ground, faults) = painted_on(
            &Tilemap {
                tiles: ". . . .\n. . . .\n. . . .\n".into(),
                kinds: kinds.to_owned(),
                grid: grid.to_owned(),
                metres: 0.7,
                ..Tilemap::default()
            },
            GOES_THERE_AND_BACK,
        );

        assert!(faults.is_empty(), "{faults:?}");
        assert_eq!(ground.layer, 12, "{grid}");
        assert_eq!(ground.tiles.text(), expected, "{grid}");
    }
}
