use laurus_net::Conditions;
use laurus_scene::{Lie, Tile, Tilemap, Tiles, Written};
use laurus_script::{Faults, Said, Script, Scripts, Telling, Told};

use super::{
    middle::{FAIR, FAR_OFF, FOUL},
    played::{Played, begun, entity, floor, id, someone},
};
use crate::{game::Game, net::Net};

const BYTES_OF_A_CELL_TOLD: usize = 100;
const PAINTS: &str = r#"
let trails = false;
let reached = 0;

fn told(what, with_it) {
    if what == "trail" {
        trails = true;
    } else {
        paint_tiles(find("wall"), 0, 0, 2, 1, 5);
    }
}

fn each_frame(seconds) {
    if trails {
        paint_tiles(find("wall"), reached, 1, 1, 1, 5);
        reached += 1;
    }
}
"#;

fn map_of(wide: usize, high: usize, tile: impl Fn(usize, usize) -> usize) -> Tiles {
    let row = |row: usize| {
        (0..wide)
            .map(|column| tile(column, row).to_string())
            .collect::<Vec<_>>()
            .join(" ")
    };

    Tiles::read(&(0..high).map(row).collect::<Vec<_>>().join("\n")).expect("a grid")
}

fn a_level(wide: usize, high: usize) -> Tiles {
    map_of(wide, high, |column, row| (column / 7 + row / 5) % 13)
}

fn no_two_alike(wide: usize, high: usize) -> Tiles {
    map_of(wide, high, |column, row| (column * 131 + row * 37) % 997)
}

fn holding(tiles: &Tiles) -> Game {
    let wall = (
        id("wall"),
        Written::default().with(&Tilemap {
            tiles: tiles.clone().into(),
            ..Tilemap::default()
        }),
    );
    let keeper = (
        id("keeper"),
        Written::default().with(&Script {
            file: "paints.rhai".to_owned(),
            ..Script::default()
        }),
    );

    let mut game = begun(
        [floor(), wall, keeper]
            .into_iter()
            .chain(someone(1, [0.0; 3]))
            .chain(someone(2, [3.0, 0.0, 0.0])),
        "",
    );

    game.world
        .resource_mut::<Scripts>()
        .read("paints.rhai", PAINTS)
        .expect("a script");
    game
}

fn two_beside(tiles: &Tiles, network: Conditions) -> Played {
    Played::by(holding(tiles), holding(tiles), network)
}

fn grid(game: &Game) -> Tiles {
    let wall = entity(game, "wall").expect("known");

    Tiles::of(game.world.get::<Tilemap>(wall).expect("a map")).expect("a grid")
}

fn holds(game: &mut Game, tiles: Tiles) {
    let wall = entity(game, "wall").expect("known");

    game.world.get_mut::<Tilemap>(wall).expect("a map").tiles = tiles.into();
}

fn paints(game: &mut Game, painted: impl FnOnce(&mut Tiles)) {
    let mut tiles = grid(game);

    painted(&mut tiles);
    holds(game, tiles);
}

fn is_told(game: &mut Game, what: &str) {
    let to = entity(game, "keeper").expect("known");

    game.world.resource_mut::<Told>().0.push(Telling {
        to,
        what: what.to_owned(),
        with_it: Said::Nothing,
    });
}

fn are_alike(played: &Played) -> bool {
    grid(&played.guest) == grid(&played.host)
}

fn is_told_it_all(played: &mut Played) {
    let hears =
        (0..60).any(|_| played.until(|one| one.guest.world.resource::<Net>().is_told_the_world()));

    assert!(hears);
}

#[test]
fn a_cell_painted_of_a_map_larger_than_a_message_is_told_in_a_few_bytes() {
    let mut played = two_beside(&a_level(512, 512), FAIR);

    is_told_it_all(&mut played);
    played.frames(60);

    let begun = played.middle.bytes_from_the_host;

    played.frames(60);

    let idle = played.middle.bytes_from_the_host - begun;

    paints(&mut played.host, |tiles| {
        tiles.put([300, 400], Some(70));
    });
    played.frames(60);

    let told = played.middle.bytes_from_the_host - begun - idle;

    assert_eq!(grid(&played.guest).number_at(300, 400), Some(70));
    assert!(are_alike(&played));
    assert!(told < idle + BYTES_OF_A_CELL_TOLD, "{told} {idle}");
}

#[test]
fn who_joins_late_has_the_whole_of_a_map_no_message_holds_once_they_are_told_the_world() {
    let mut host = holding(&no_two_alike(700, 600));
    let guest = holding(&a_level(20, 10));

    paints(&mut host, |tiles| {
        tiles.put([5, 599], None);
    });

    let mut played = Played::by(host, guest, FAR_OFF);

    is_told_it_all(&mut played);

    assert!(are_alike(&played));
}

#[test]
fn a_map_painted_grown_shrunk_and_written_whole_over_a_full_link_that_loses_much_ends_as_the_host_has_it()
 {
    let mut played = two_beside(&a_level(90, 70), FOUL);

    is_told_it_all(&mut played);

    for step in 0..240 {
        match step {
            40 => holds(&mut played.host, no_two_alike(300, 200)),
            90 => holds(&mut played.host, no_two_alike(130, 260)),
            140 => holds(&mut played.host, a_level(65, 64)),
            190 => holds(&mut played.host, no_two_alike(400, 300)),

            _ => paints(&mut played.host, |tiles| {
                let [wide, high] = [tiles.wide(), tiles.high()];

                tiles.put(
                    [step * 17 % wide, step * 29 % high],
                    (!step.is_multiple_of(3)).then_some(7),
                );
            }),
        }

        played.frame();
    }

    assert!(!are_alike(&played));

    played.milliseconds(4000);

    assert!(are_alike(&played));
}

#[test]
fn cells_a_script_of_who_joined_paints_alone_go_back_alone_and_what_the_host_paints_meanwhile_stays()
 {
    for frames in [30, 60, 144] {
        let level = a_level(80, 70);
        let mut played = two_beside(&level, FAR_OFF).at_frames_a_second(frames);

        played.is_seated();
        is_told(&mut played.guest, "alone");
        played.milliseconds(100);
        paints(&mut played.host, |tiles| {
            tiles.put([2, 0], Some(7));
            tiles.put([70, 69], Some(8));
        });
        played.milliseconds(600);

        let guest = grid(&played.guest);

        assert!(played.guest.world.resource::<Faults>().0.is_empty());
        assert_eq!(
            [0, 1, 2].map(|column| guest.number_at(column, 0)),
            [Some(5), Some(5), Some(7)]
        );
        assert_eq!(guest.number_at(70, 69), Some(8));

        played.milliseconds(900);

        assert_eq!(grid(&played.guest).number_at(0, 0), level.number_at(0, 0));
        assert_eq!(grid(&played.guest).number_at(2, 0), Some(7));
        assert!(are_alike(&played), "at {frames}");
    }
}

#[test]
fn a_trail_the_scripts_of_both_paint_never_has_a_gap_where_who_joined_sees_it() {
    for frames in [30, 60, 144] {
        let mut played = two_beside(&a_level(400, 3), FAR_OFF).at_frames_a_second(frames);

        played.is_seated();
        is_told(&mut played.guest, "trail");
        played.milliseconds(60);
        is_told(&mut played.host, "trail");

        let mut reached = 0;

        for _ in 0..frames * 2 {
            played.frame();

            let guest = grid(&played.guest);

            while guest.number_at(reached, 1) == Some(5) {
                reached += 1;
            }

            let is_whole = (0..reached).all(|column| guest.number_at(column, 1) == Some(5));

            assert!(is_whole, "{reached} at {frames}");
        }

        let least = usize::try_from(frames).expect("a few");

        assert!(reached > least, "{reached} at {frames}");
    }
}

#[test]
fn who_joined_sees_the_tiles_of_the_host_turned_and_mirrored_as_the_host_does() {
    let level = a_level(80, 70);
    let mut played = two_beside(&level, FAIR);

    is_told_it_all(&mut played);
    paints(&mut played.host, |tiles| {
        for (column, lie) in Lie::ALL.into_iter().enumerate() {
            tiles.lay([column, 0], Tile::new(9, lie));
        }
    });
    played.frames(60);

    assert!(are_alike(&played));
    assert_eq!(
        grid(&played.guest).at(3, 0),
        Tile::new(9, Lie::AS_IT_IS.turned_left())
    );
}
