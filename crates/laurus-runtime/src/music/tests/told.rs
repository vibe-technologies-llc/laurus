use laurus_scene::Clock;

use super::{Hall, TWO_PIECES, entity};
use crate::sound::told::{HeardSound, WhyNot};

fn told(hall: &mut Hall) -> Vec<HeardSound> {
    hall.sounds.is_told_of(true);

    let telling = hall.sounds.telling_mut().expect("it is told");

    telling.begins();
    hall.music.tells(&hall.game.world, telling);
    telling.ends();

    hall.sounds.told().to_vec()
}

fn why_not(hall: &mut Hall, of: &str) -> Option<WhyNot> {
    let of = Some(entity(&hall.game, of));

    told(hall)
        .into_iter()
        .find(|row| row.of == of)
        .expect("it is told of")
        .why_not
}

#[test]
fn a_layer_that_is_heard_and_one_no_variable_has_brought_in_are_told_apart() {
    let mut hall = Hall::of(TWO_PIECES);

    hall.seconds(0.5);

    assert_eq!(why_not(&mut hall, "calm-low"), None);
    assert_eq!(why_not(&mut hall, "calm-high"), Some(WhyNot::NotBroughtIn));
    assert!(told(&mut hall).iter().all(|row| row.stood.is_none()));
}

#[test]
fn a_piece_waiting_for_the_bar_it_comes_in_on_is_told_so() {
    let mut hall = Hall::of(TWO_PIECES);

    hall.seconds(0.5);
    hall.changes("fight", |music| music.plays = true);
    hall.seconds(0.1);

    assert_eq!(why_not(&mut hall, "fight-all"), Some(WhyNot::WaitsToComeIn));
}

#[test]
fn music_of_a_paused_world_is_told_to_rest_with_it() {
    let mut hall = Hall::of(TWO_PIECES);

    hall.changes("calm", |music| music.rests = true);
    hall.seconds(0.5);
    hall.game.world.resource_mut::<Clock>().is_paused = true;
    hall.seconds(0.2);

    assert_eq!(why_not(&mut hall, "calm-low"), Some(WhyNot::WorldPaused));
}
