use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

use super::{Amiss, Around, BROUGHT, Field, Pattern, Rules, Tailored};
use crate::error::Error;

pub const ALL_FOUR: &str = r#"laurus = "brought"
version = 1

[[files]]
named = "ambience/*.wav"
mono = true
silence_under = -60.0
loops_over = 0.5

[[files]]
named = "rocks-*.png"
most_across = 2048
turns_green = true
as_numbers = false
packs = false

[[files]]
named = "hero.glb"
scale = 0.5
turned = [0.0, 90.0, -45.0]
leaves_out = ["Helper", "LOD*"]
clips_a_second = 30
"#;

struct Scratch(laurus_fuzz::Scratch);

impl Scratch {
    fn holding(files: &[(&str, &str)]) -> Self {
        let folder = Self(laurus_fuzz::Scratch::named("laurus-tailored"));

        for (file, text) in files {
            let path = folder.0.path(file);

            fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
            fs::write(path, text).expect("a file");
        }

        folder
    }

    fn says_of(&self, file: &str) -> Tailored {
        Tailored::of(&self.0.path(file))
    }
}

fn rules(of: &str) -> String {
    format!("laurus = \"brought\"\nversion = 1\n{of}")
}

fn amiss_in(of: &str) -> BTreeSet<Amiss> {
    Rules::read(&rules(of))
        .expect("rules")
        .amiss()
        .into_iter()
        .collect()
}

#[test]
fn what_is_written_reads_again_as_the_same() {
    let read = Rules::read(ALL_FOUR).expect("rules");
    let again = Rules::read(&read.written()).expect("rules");

    assert_eq!(read, again);
    assert_eq!(read.amiss(), []);
    assert_eq!(
        read.say_of("ambience/wind.wav"),
        Tailored {
            mono: Some(true),
            silence_under: Some(-60.0),
            loops_over: Some(0.5),
            ..Tailored::default()
        }
    );
    assert_eq!(
        read.say_of("rocks-1.png"),
        Tailored {
            most_across: Some(2048),
            turns_green: Some(true),
            as_numbers: Some(false),
            packs: Some(false),
            ..Tailored::default()
        }
    );
    assert_eq!(
        read.say_of("hero.glb"),
        Tailored {
            scale: Some(0.5),
            turned: Some([0.0, 90.0, -45.0]),
            leaves_out: Some(vec![
                Pattern::read("Helper").expect("a pattern"),
                Pattern::read("LOD*").expect("a pattern"),
            ]),
            clips_a_second: Some(30),
            ..Tailored::default()
        }
    );
    assert!(read.say_of("wind.wav").says_nothing());
}

#[test]
fn the_last_rule_of_a_file_that_says_something_holds() {
    let read = Rules::read(&rules(
        "[[files]]\nnamed = \"*\"\nmono = true\nsilence_under = -60\n\
         [[files]]\nnamed = \"wind.wav\"\nmono = false\n",
    ))
    .expect("rules");

    assert_eq!(read.say_of("wind.wav").mono, Some(false));
    assert_eq!(read.say_of("wind.wav").silence_under, Some(-60.0));
    assert_eq!(read.say_of("rain.wav").mono, Some(true));
}

#[test]
fn the_nearest_folder_holds_for_each_thing_it_says_and_the_project_is_where_it_ends() {
    let folder = Scratch::holding(&[
        (
            BROUGHT,
            &rules("[[files]]\nnamed = \"**\"\nloops_over = 9.0\n"),
        ),
        ("game/project.toml", "name = \"a game\"\n"),
        (
            "game/brought.toml",
            &rules("[[files]]\nnamed = \"**/*.wav\"\nmono = true\nsilence_under = -50.0\n"),
        ),
        (
            "game/near/brought.toml",
            &rules("[[files]]\nnamed = \"wind.wav\"\nsilence_under = -70.0\n"),
        ),
    ]);

    assert_eq!(
        folder.says_of("game/near/wind.wav"),
        Tailored {
            mono: Some(true),
            silence_under: Some(-70.0),
            ..Tailored::default()
        }
    );
    assert_eq!(
        folder.says_of("game/near/../near/rain.wav").silence_under,
        Some(-50.0)
    );

    let by: Vec<PathBuf> = Around::default()
        .said_of(&folder.0.path("game/near/wind.wav"))
        .into_iter()
        .map(|by| by.file)
        .collect();

    assert_eq!(
        by,
        ["game/near/brought.toml", "game/brought.toml"].map(|file| folder.0.path(file))
    );
}

#[test]
fn a_rule_holds_for_what_it_means_something_to_alone() {
    let folder = Scratch::holding(&[(
        BROUGHT,
        &rules(
            "[[files]]\nnamed = \"*\"\nmono = true\nmost_across = 64\nturns_green = true\nas_numbers = true\npacks = false\nscale = 2.0\nturned = [0, 90, 0]\nleaves_out = [\"LOD*\"]\nclips_a_second = 30\n",
        ),
    )]);

    assert_eq!(
        folder.says_of("wind.wav").fields().collect::<Vec<_>>(),
        [Field::Mono]
    );
    assert_eq!(
        folder.says_of("rock.PNG").fields().collect::<Vec<_>>(),
        [
            Field::MostAcross,
            Field::TurnsGreen,
            Field::AsNumbers,
            Field::Packs,
        ]
    );

    for model in ["house.glb", "house.GLTF", "scan.obj", "walk.FBX"] {
        assert_eq!(
            folder.says_of(model).fields().collect::<Vec<_>>(),
            [
                Field::Scale,
                Field::Turned,
                Field::LeavesOut,
                Field::ClipsASecond,
            ],
            "{model}"
        );
    }

    for other in [
        "sky.hdr",
        "hero.aseprite",
        "hero.figure",
        "film.webm",
        "none",
    ] {
        assert!(folder.says_of(other).says_nothing(), "{other}");
    }
}

#[test]
fn nonsense_is_told_and_the_rest_still_holds() {
    let said = "files_ = 1\n\
         [[files]]\nmono = true\n\
         [[files]]\nnamed = \"../a.wav\"\nmono = true\n\
         [[files]]\nnamed = \"a.wav\"\nmono = \"yes\"\nsilence_under = 3.0\nloops_over = nan\nmost_across = 0\nturns_green = 1\nas_numbers = \"no\"\npacks = 0\nscale = 0\nturned = [0, 400, 0]\nleaves_out = [\"../bad\"]\nclips_a_second = 0\nlouder = 2\n\
         [[files]]\nnamed = \"b.wav\"\n\
         [[files]]\nnamed = \"a.wav\"\nmono = true\n";

    assert_eq!(
        amiss_in(said),
        BTreeSet::from([
            Amiss::Unknown {
                key: "files_".to_owned()
            },
            Amiss::Unnamed { rule: 1 },
            Amiss::LeadsOut {
                rule: 2,
                named: "../a.wav".to_owned()
            },
            Amiss::UnknownOfARule {
                rule: 3,
                key: "louder".to_owned()
            },
            Amiss::OutOfRange {
                rule: 3,
                field: Field::AsNumbers
            },
            Amiss::OutOfRange {
                rule: 3,
                field: Field::ClipsASecond
            },
            Amiss::OutOfRange {
                rule: 3,
                field: Field::LeavesOut
            },
            Amiss::OutOfRange {
                rule: 3,
                field: Field::LoopsOver
            },
            Amiss::OutOfRange {
                rule: 3,
                field: Field::Mono
            },
            Amiss::OutOfRange {
                rule: 3,
                field: Field::MostAcross
            },
            Amiss::OutOfRange {
                rule: 3,
                field: Field::Packs
            },
            Amiss::OutOfRange {
                rule: 3,
                field: Field::Scale
            },
            Amiss::OutOfRange {
                rule: 3,
                field: Field::SilenceUnder
            },
            Amiss::OutOfRange {
                rule: 3,
                field: Field::Turned
            },
            Amiss::OutOfRange {
                rule: 3,
                field: Field::TurnsGreen
            },
            Amiss::SaysNothing { rule: 4 },
        ])
    );
    assert_eq!(amiss_in("files = 3\n"), BTreeSet::from([Amiss::NotRules]));
    assert_eq!(
        amiss_in(&"[[files]]\nnamed = \"a\"\nmono = true\n".repeat(1025)),
        BTreeSet::from([Amiss::TooManyRules { most: 1024 }])
    );

    let read = Rules::read(&rules(said)).expect("rules");

    assert_eq!(read.say_of("a.wav").mono, Some(true));
    assert_eq!(
        Rules::read(&read.written()).expect("rules").written(),
        read.written()
    );
}

#[test]
fn a_file_that_is_no_such_file_is_refused() {
    assert!(matches!(Rules::read("= 3"), Err(Error::NotRules { .. })));
    assert!(matches!(
        Rules::read("laurus = \"scene\"\nversion = 1"),
        Err(Error::NotNamedAsRules)
    ));
    assert!(matches!(
        Rules::read("laurus = \"brought\"\nversion = 0"),
        Err(Error::NotNamedAsRules)
    ));
    assert!(matches!(
        Rules::read("laurus = \"brought\"\nversion = 2"),
        Err(Error::RulesFromTheFuture { held: 2, known: 1 })
    ));
}

#[test]
fn what_one_file_is_told_is_written_as_a_rule_of_its_own_and_taken_away_again() {
    let mut read = Rules::read(ALL_FOUR).expect("rules");

    let as_it_was = read.clone();
    let says = Tailored {
        mono: Some(false),
        ..Tailored::default()
    };

    read.says_from_now_on_of_one("ambience/wind.wav", says.clone());
    read.says_from_now_on_of_one("ambience/wind.wav", says.clone());

    assert_eq!(read.rules.len(), 4);
    assert_eq!(read.says_of_one("ambience/wind.wav"), says);
    assert_eq!(read.say_of("ambience/wind.wav").mono, Some(false));
    assert_eq!(read.say_of("ambience/wind.wav").loops_over, Some(0.5));

    read.says_from_now_on_of_one("ambience/wind.wav", Tailored::default());

    assert_eq!(read, as_it_was);
}

#[test]
fn a_file_without_rules_around_it_is_told_nothing() {
    assert!(Tailored::of(Path::new("/no/such/folder/wind.wav")).says_nothing());
}

#[test]
fn what_is_said_instead_of_a_file_holds_before_it_is_written() {
    let folder = Scratch::holding(&[
        ("project.toml", "name = \"a game\"\n"),
        (BROUGHT, &rules("[[files]]\nnamed = \"**\"\nmono = true\n")),
    ]);
    let says =
        Rules::read(&rules("[[files]]\nnamed = \"wind.wav\"\nmono = false\n")).expect("rules");
    let near = folder.0.path("near").join(BROUGHT);
    let mut around = Around::default();

    around.says_instead(&near, &says);

    let said = around.said_of(&folder.0.path("near/wind.wav"));

    assert_eq!(
        said.iter().map(|by| by.says.mono).collect::<Vec<_>>(),
        [Some(false), Some(true)]
    );
    assert_eq!(said[0].file, near);
}

#[test]
fn what_two_change_in_rules_is_kept_of_both() {
    let of = |text: &str| Rules::read(&rules(text)).expect("rules");
    let before = of("[[files]]\nnamed = \"a.wav\"\nmono = true\nloops_over = 1.0\n");
    let mine = of("[[files]]\nnamed = \"a.wav\"\nmono = true\nloops_over = 2.0\n");
    let theirs = of(
        "[[files]]\nnamed = \"a.wav\"\nmono = false\nloops_over = 1.0\n[[files]]\nnamed = \"b.wav\"\nmono = true\n",
    );

    let both = mine.taking_what_changed(&before, &theirs);

    assert_eq!(
        both.say_of("a.wav"),
        Tailored {
            mono: Some(false),
            loops_over: Some(2.0),
            ..Tailored::default()
        }
    );
    assert_eq!(both.say_of("b.wav").mono, Some(true));
    assert_eq!(before.taking_what_changed(&before, &theirs), theirs);
}

#[test]
fn rules_with_a_number_that_is_none_are_still_the_same_as_themselves() {
    let odd = Rules::read(&rules("odd = nan\n")).expect("rules");

    assert_eq!(odd, odd.clone());
}

#[test]
fn respelling_a_rule_in_place_keeps_its_order_fields_and_unknown_keys() {
    let mut read = Rules::read(&rules(
        "[[files]]\nnamed = \"*.wav\"\nmono = true\n\
         [[files]]\nnamed = \"a/hum.wav\"\nmono = false\nsilence_under = -70.0\nextra = \"kept\"\n\
         [[files]]\nnamed = \"other.wav\"\nloops_over = 1.0\n",
    ))
    .expect("rules");

    assert!(read.names_anew("a/hum.wav", "b/wind.wav", false));
    assert!(!read.names_anew("a/hum.wav", "b/wind.wav", false));

    let names: Vec<Option<&str>> = read
        .rules
        .iter()
        .map(|rule| rule.named.as_ref().map(Pattern::as_str))
        .collect();

    assert_eq!(
        names,
        [Some("*.wav"), Some("b/wind.wav"), Some("other.wav")]
    );
    assert_eq!(
        read.says_of_one("b/wind.wav"),
        Tailored {
            mono: Some(false),
            silence_under: Some(-70.0),
            ..Tailored::default()
        }
    );
    assert!(read.written().contains("extra = \"kept\""));
}

#[test]
fn handing_over_takes_rules_out_and_appends_them_in_order_while_starred_rules_stay() {
    let mut source = Rules::read(&rules(
        "[[files]]\nnamed = \"*.wav\"\nmono = true\n\
         [[files]]\nnamed = \"hum.wav\"\nsilence_under = -60.0\nkept = 1\n\
         [[files]]\nnamed = \"hum.wav\"\nsilence_under = -70.0\n",
    ))
    .expect("rules");
    let mut dest = Rules::read(&rules(
        "[[files]]\nnamed = \"*.wav\"\nmono = false\nsilence_under = -40.0\n",
    ))
    .expect("rules");

    assert!(source.hands_over("hum.wav", "hum.wav", false, &mut dest));
    assert!(!source.hands_over("*.wav", "wind.wav", false, &mut dest));

    let source_names: Vec<Option<&str>> = source
        .rules
        .iter()
        .map(|rule| rule.named.as_ref().map(Pattern::as_str))
        .collect();
    let dest_names: Vec<Option<&str>> = dest
        .rules
        .iter()
        .map(|rule| rule.named.as_ref().map(Pattern::as_str))
        .collect();

    assert_eq!(source_names, [Some("*.wav")]);
    assert_eq!(
        dest_names,
        [Some("*.wav"), Some("hum.wav"), Some("hum.wav")]
    );
    assert_eq!(dest.say_of("hum.wav").silence_under, Some(-70.0));
    assert_eq!(dest.say_of("hum.wav").mono, Some(false));
    assert!(dest.written().contains("kept = 1"));
}

#[test]
fn folder_rules_are_respelled_and_handed_over_without_touching_starred_or_sibling_rules() {
    let mut source = Rules::read(&rules(
        "[[files]]\nnamed = \"sub/hum.wav\"\nmono = true\n\
         [[files]]\nnamed = \"sub/deep/rock.png\"\nmost_across = 512\n\
         [[files]]\nnamed = \"sub/*.wav\"\nloops_over = 1.0\n\
         [[files]]\nnamed = \"sub2/hum.wav\"\nmono = false\n",
    ))
    .expect("rules");

    let mut respelled = source.clone();

    assert!(respelled.names_anew("sub", "other/sub", true));

    let respelled_names: Vec<Option<&str>> = respelled
        .rules
        .iter()
        .map(|rule| rule.named.as_ref().map(Pattern::as_str))
        .collect();

    assert_eq!(
        respelled_names,
        [
            Some("other/sub/hum.wav"),
            Some("other/sub/deep/rock.png"),
            Some("sub/*.wav"),
            Some("sub2/hum.wav"),
        ]
    );

    let mut dest = Rules::default();

    assert!(source.hands_over("sub", "sub", true, &mut dest));
    assert!(!source.touches("sub", true));
    assert!(dest.touches("sub", true));

    let source_names: Vec<Option<&str>> = source
        .rules
        .iter()
        .map(|rule| rule.named.as_ref().map(Pattern::as_str))
        .collect();
    let dest_names: Vec<Option<&str>> = dest
        .rules
        .iter()
        .map(|rule| rule.named.as_ref().map(Pattern::as_str))
        .collect();

    assert_eq!(source_names, [Some("sub/*.wav"), Some("sub2/hum.wav")]);
    assert_eq!(dest_names, [Some("sub/hum.wav"), Some("sub/deep/rock.png")]);
}
