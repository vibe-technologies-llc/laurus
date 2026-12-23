use super::{TWO_PIECES, entity, kept, read, saved, unheard::Served};
use crate::cutscenes::{Cutscene, is_skipped};

const RATES: [u32; 3] = [30, 60, 144];
const FILES: [&str; 3] = ["low.wav", "high.wav", "fight.wav"];

fn led_by_a_cue(cue: &str) -> String {
    format!(
        "{TWO_PIECES}\n[entities.ambush]\ncutscene = {{ plays = true, lasts = 6 }}\n\n\
         [entities.ambush-music]\nparent = \"ambush\"\ncue = {{ of = \"fight\", {cue} }}\n"
    )
}

#[test]
fn a_cue_brings_a_piece_in_on_the_bar_and_it_goes_as_the_cue_is_over() {
    for rate in RATES {
        let mut served = Served::of(&led_by_a_cue("begins = 1.2, lasts = 2"), &FILES, rate);

        served.seconds(1.8);

        assert!(served.music_of("fight").plays && served.music_of("calm").plays);

        served.seconds(1.2);

        let fight = served.music_of("fight");

        assert!((fight.seconds - 1.0).abs() < 0.06, "{rate}: {fight:?}");
        assert!(fight.plays && !served.music_of("calm").plays, "{rate}");

        served.seconds(0.4);

        assert!(!served.music_of("fight").plays, "{rate}");
        assert_eq!(kept(&served.game, "over"), "calm fight ", "{rate}");
    }
}

#[test]
fn a_piece_that_goes_on_past_a_cutscene_skipped_is_as_far_in_as_it_would_be() {
    let mut served = Served::of(&led_by_a_cue("begins = 2, goes_on = true"), &FILES, 60);

    served.seconds(0.5);

    let ambush = entity(&served.game, "ambush");

    is_skipped(&mut served.game.world, ambush);
    served.seconds(2.0);

    let fight = served.music_of("fight");

    assert!(fight.plays);
    assert!((fight.seconds - 0.5).abs() < 0.06, "{fight:?}");
}

#[test]
fn a_piece_the_skipped_part_of_a_cutscene_would_have_ended_is_not_heard() {
    let mut served = Served::of(&led_by_a_cue("begins = 2, lasts = 2"), &FILES, 60);

    served.seconds(0.5);

    let ambush = entity(&served.game, "ambush");

    is_skipped(&mut served.game.world, ambush);
    served.seconds(2.0);

    assert!(served.music_of("calm").plays && !served.music_of("fight").plays);
}

#[test]
fn a_cutscene_sent_elsewhere_sends_the_piece_it_cued_there_too() {
    let mut served = Served::of(&led_by_a_cue("begins = 1"), &FILES, 60);

    served.seconds(3.0);

    let ambush = entity(&served.game, "ambush");

    served
        .game
        .world
        .get_mut::<Cutscene>(ambush)
        .expect("a cutscene")
        .seconds = 4.5;
    served.seconds(0.2);

    let fight = served.music_of("fight");

    assert!((fight.seconds - 3.7).abs() < 0.06, "{fight:?}");
}

#[test]
fn a_save_made_while_a_cued_piece_plays_comes_back_to_where_in_it_it_was() {
    let text = led_by_a_cue("begins = 1.2");
    let mut served = Served::of(&text, &FILES, 60);

    served.seconds(3.0);

    let scene = read(&text, &served.game);
    let section = saved(&mut served.game, &scene);

    let mut back = Served::come_back(&section, scene, &FILES);

    back.seconds(0.5);

    let fight = back.music_of("fight");

    assert!((fight.seconds - 1.5).abs() < 0.06, "{fight:?}");
}
