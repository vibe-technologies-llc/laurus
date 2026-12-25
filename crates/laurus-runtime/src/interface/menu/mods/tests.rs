use laurus_scene::Met;

use super::{Line, and_more, differs, names_of, what_is_amiss, why_left_out};
use crate::{
    mods::{LeftOut, Named, Note, OthersThan, tests::Played},
    speech::engine::in_english,
};

const SAYS_MORE: &str = "… and 4 more";

fn named(name: &str) -> Named {
    Named::said(name, "1.0").expect("a name")
}

#[test]
fn every_reason_a_mod_is_left_out_has_words_of_its_own() {
    let speech = in_english();
    let release = |text: &str| laurus_scene::Release::read(text);
    let for_releases = |lowest: Option<&str>, highest: Option<&str>| LeftOut::ForOtherReleases {
        lowest: lowest.and_then(release),
        highest: highest.and_then(release),
    };

    let said: Vec<String> = [
        LeftOut::Unreadable,
        LeftOut::ForAnotherGame {
            game: "Run".to_owned(),
        },
        for_releases(Some("1.2"), None),
        for_releases(None, Some("2")),
        for_releases(Some("1.2"), Some("2")),
        LeftOut::TurnedOnAs {
            release: "0.9".to_owned(),
        },
        LeftOut::Lacks {
            needs: "Fire kit".to_owned(),
        },
        LeftOut::CannotBeWith {
            other: "Dark".to_owned(),
        },
        LeftOut::KeptTheGameFromOpening,
    ]
    .iter()
    .map(|left_out| why_left_out(left_out, speech))
    .collect();

    assert_eq!(
        said,
        [
            "It cannot be read.",
            "It is for Run.",
            "It is for release 1.2 of the game and later ones.",
            "It is for the game up to release 2.",
            "It is for releases 1.2 to 2 of the game.",
            "It was turned on as release 0.9 and is another now. Turn it on again to play it.",
            "It needs Fire kit, which is not played.",
            "It cannot be played together with Dark.",
            "It is left out until something is changed here.",
        ]
    );
}

#[test]
fn what_is_amiss_with_a_mod_names_the_file_the_place_and_the_other() {
    let speech = in_english();
    let met = |met: Met| Note::Met {
        file: "first.toml".to_owned(),
        met,
    };
    let at = || "entities.lamp".to_owned();

    for (note, says) in [
        (
            met(Met::ByBoth {
                at: at(),
                earlier: "Bright".to_owned(),
            }),
            "entities.lamp in first.toml is changed by Bright too.",
        ),
        (
            met(Met::NotThere {
                at: at(),
                taken_by: Some("Dark".to_owned()),
            }),
            "entities.lamp in first.toml was taken away by Dark.",
        ),
        (
            met(Met::NotThere {
                at: at(),
                taken_by: None,
            }),
            "entities.lamp in first.toml is not in this game.",
        ),
        (
            Note::AlsoBroughtBy {
                file: "a.toml".to_owned(),
                other: "Bright".to_owned(),
            },
            "a.toml replaces the one of Bright.",
        ),
        (
            Note::BringsCodeForTheCard,
            "The code it brings for the graphics card is not used.",
        ),
    ] {
        assert_eq!(what_is_amiss(&note, speech), says);
    }
}

#[test]
fn what_a_save_was_made_with_is_said_by_what_is_missing_and_what_is_new() {
    let speech = in_english();
    let many: Vec<Named> = (0..20).map(|at| named(&format!("Mod {at}"))).collect();
    let others = |missing: &[Named], new: &[Named]| OthersThan {
        missing: missing.to_vec(),
        new: new.to_vec(),
    };

    assert_eq!(
        differs(&others(&[named("Camp")], &[named("Dark")]), speech),
        [
            (
                "This was saved with mods that are not played now:".to_owned(),
                vec!["Camp 1.0".to_owned()]
            ),
            (
                "This was saved without these mods, which are played now:".to_owned(),
                vec!["Dark 1.0".to_owned()]
            ),
        ]
    );
    assert_eq!(differs(&others(&[named("Camp")], &[]), speech).len(), 1);
    assert_eq!(and_more(4, speech), SAYS_MORE);
    assert_eq!(names_of(&many, speech).len(), 17);
    assert_eq!(names_of(&many, speech)[16], SAYS_MORE);
}

#[test]
fn a_line_of_a_mod_says_all_there_is_to_say_of_it() {
    let speech = in_english();
    let game = Played::with_mods();

    game.adds("Camp", "", &[("glow.slang", "code")]);
    game.adds("Songs", "needs = [\"Fire kit\"]\n", &[]);
    game.turns_on_all();

    let played = game.begins_well();
    let lines = super::lines(&game.mods(), &played, speech);

    assert_eq!(
        lines,
        [
            Line {
                title: "Camp 1.0".to_owned(),
                by: Some("By Someone".to_owned()),
                is_on: true,
                amiss: vec!["The code it brings for the graphics card is not used.".to_owned()],
            },
            Line {
                title: "Songs 1.0".to_owned(),
                by: Some("By Someone".to_owned()),
                is_on: true,
                amiss: vec!["It needs Fire kit, which is not played.".to_owned()],
            },
        ]
    );
}
