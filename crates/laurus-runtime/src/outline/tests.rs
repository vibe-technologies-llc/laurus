use laurus_scene::{Id, Known, Scene};

use super::*;
use crate::{Game, meanings::colours_by_meaning};

const HALL: &str = r#"laurus = "scene"
version = 1

[entities.cart]
outline = { colour = [0.0, 1.0, 0.0], behind = 0.75 }

[entities.wheel]
parent = "cart"

[entities.hub]
parent = "wheel"

[entities.load]
parent = "cart"
outline = { shown = false }

[entities.sack]
parent = "load"

[entities.lamp]
parent = "cart"
outline = { colour = [1.0, 0.0, 0.0], behind = 0.0 }

[entities.wick]
parent = "lamp"

[entities.wall]

[entities.danger]
style = {}
words = { says = "", colour = [0.0, 0.0, 1.0] }

[entities.sign]
outline = { means = "danger" }
"#;

const GREEN: Lined = Lined {
    colour: [0, 255, 0, 255],
    behind: 0.75,
};
const RED: Lined = Lined {
    colour: [255, 0, 0, 255],
    behind: 0.0,
};

fn begun() -> Game {
    let mut game = Game::default();

    let scene = Scene::read(HALL, game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");
    colours_by_meaning(&mut game.world);
    game
}

fn line_of(game: &Game, outlining: &Outlining, name: &str) -> Option<Lined> {
    let entity = game
        .world
        .resource::<Known>()
        .entity(&Id::new(name).expect("an id"))
        .expect("it is known");

    outlining
        .of
        .get(&entity)
        .map(|line| outlining.lines[*line as usize])
}

#[test]
fn an_outline_holds_for_all_that_hangs_from_it_until_a_nearer_one_says_otherwise() {
    let mut game = begun();
    let mut outlining = Outlining::default();

    outlining.follow(&mut game.world, &[]);

    let held = [
        "cart", "wheel", "hub", "load", "sack", "lamp", "wick", "wall",
    ]
    .map(|name| line_of(&game, &outlining, name));

    assert_eq!(
        held,
        [
            Some(GREEN),
            Some(GREEN),
            Some(GREEN),
            None,
            None,
            Some(RED),
            Some(RED),
            None,
        ]
    );
}

#[test]
fn what_is_chosen_wins_over_an_outline_of_its_own() {
    let mut game = begun();
    let mut outlining = Outlining::default();

    let chosen = [(Id::new("wheel").expect("an id"), [1, 2, 3, 4])];
    let editors = Lined {
        colour: [1, 2, 3, 4],
        behind: SHARE_SEEN_BEHIND,
    };

    outlining.follow(&mut game.world, &chosen);

    let held = ["cart", "wheel", "hub", "lamp"].map(|name| line_of(&game, &outlining, name));

    assert_eq!(held, [Some(GREEN), Some(editors), Some(editors), Some(RED)]);
}

#[test]
fn an_outline_takes_the_colour_its_meaning_has() {
    let mut game = begun();
    let mut outlining = Outlining::default();

    outlining.follow(&mut game.world, &[]);

    let sign = line_of(&game, &outlining, "sign").map(|line| line.colour);

    assert_eq!(sign, Some([0, 0, 255, 255]));
}

#[test]
fn a_line_is_two_pixels_wide_at_1080_lines_and_never_under_one() {
    let wide = [1080, 2160, 540, 90].map(wide_at);

    assert_eq!(wide, [2.0, 4.0, 1.0, 1.0]);
}
