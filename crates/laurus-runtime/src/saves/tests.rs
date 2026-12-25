mod at_rest;
mod before;
mod eased;
mod said;
mod waiting;

use super::*;

#[test]
fn a_picture_of_a_save_is_named_by_its_slot_and_never_climbs_out_of_the_folder() {
    let folder = Path::new("saves/a game");
    let slot = Id::new("slot-1").expect("an id");

    assert_eq!(
        picture_meant(folder, &picture_named(&slot)),
        Some(folder.join("slot-1.png"))
    );

    for climbs in [
        "save:",
        "save:..",
        "save:../slot-1",
        "save:/etc/slot-1",
        "save:other/slot-1",
        "save:slot-1.png",
        "slot-1",
        "pictures/slot-1.png",
    ] {
        assert_eq!(picture_meant(folder, climbs), None, "{climbs}");
    }

    assert_eq!(picture_meant(Path::new(""), &picture_named(&slot)), None);
}

#[test]
fn a_saved_pace_no_clock_could_go_at_comes_back_within_what_one_can() {
    let comes_back_at = |pace: &str| {
        let text = format!(
            "laurus = \"save\"\nversion = 1\nscene = \"a.toml\"\npace = {pace}\n\n[changes]\n"
        );
        let mut world = World::new();

        world.init_resource::<Clock>();

        Saved::understood(&text, &Registry::default())
            .expect("a save")
            .sets_the_clock(&mut world);

        world.resource::<Clock>().pace
    };

    let paces = ["0.25", "1e300", "-4.0", "nan"].map(comes_back_at);

    assert_eq!(paces, [0.25, 100.0, 0.0, 1.0]);
}

#[test]
fn a_save_from_before_there_were_several_players_comes_back_to_one_and_none_to_more_than_may_be() {
    let comes_back_with = |players: &str| {
        let text =
            format!("laurus = \"save\"\nversion = 1\nscene = \"a.toml\"\n{players}\n\n[changes]\n");
        let mut world = World::new();

        world.init_resource::<Bound>();

        Saved::understood(&text, &Registry::default())
            .expect("a save")
            .asks_again(&mut world);

        world.resource::<Bound>().0.most_players().number()
    };

    let most = [
        "",
        "players = 4",
        "players = 9",
        "players = -3",
        "players = 4.5",
    ]
    .map(comes_back_with);

    assert_eq!(most, [1, 4, 1, 1, 1]);
}

#[test]
fn a_save_from_before_the_first_could_keep_to_the_keyboard_comes_back_to_one_who_does_not() {
    let keeps_after = |said: &str| {
        let text = format!(
            "laurus = \"save\"\nversion = 1\nscene = \"a.toml\"\nplayers = 2\n{said}\n\n[changes]\n"
        );
        let mut world = World::new();

        world.init_resource::<Bound>();

        Saved::understood(&text, &Registry::default())
            .expect("a save")
            .asks_again(&mut world);

        world
            .resource::<Bound>()
            .0
            .is_first_asked_to_keep_to_the_keyboard()
    };

    let kept = [
        "",
        "first_keeps_to_the_keyboard = true",
        "first_keeps_to_the_keyboard = 3",
    ]
    .map(keeps_after);

    assert_eq!(kept, [false, true, false]);
}
