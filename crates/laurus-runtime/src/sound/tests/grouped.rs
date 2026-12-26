use std::collections::BTreeMap;

use laurus_scene::{Id, Scene, Written};

use super::{
    A_TWENTIETH, EARS, Room, Sound, at,
    treated::{THIN, hums, settles},
};
use crate::{
    films::Video,
    game::Game,
    preferences::Volumes,
    sound::{
        CUTSCENES, EFFECTS, VOICES,
        groups::{GroupLeftOut, MOST_OWN_GROUPS, SoundGroups},
        ways::GivesWay,
    },
};

const RADIO: &str = "radio";
const AMBIENCE: &str = "ambience";
const WEATHER: &str = "weather";
const SILENT_IN_DECIBELS: f32 = -100.0;
const SAID: [(&str, &str); 2] = [(RADIO, VOICES), (WEATHER, AMBIENCE)];
const TWELVE_DECIBELS_DOWN: f32 = 0.251_188_64;

fn said(groups: &[(&str, &str)]) -> BTreeMap<String, String> {
    groups
        .iter()
        .map(|(name, of)| ((*name).to_owned(), (*of).to_owned()))
        .collect()
}

fn a_room_of(groups: &[&str], entities: &str) -> Room {
    let mut written = "laurus = \"scene\"\nversion = 1\n".to_owned();

    for (number, group) in groups.iter().enumerate() {
        written.push_str(&format!(
            "\n[entities.voice-{number}]\nplace.at = [0.0, 0.0, -1.0]\nsound = {{ file = \"bell.wav\", loops = true, group = \"{group}\" }}\n"
        ));
    }

    written.push_str(&format!("\n{entities}"));

    let game = Game::default();
    let mut room = Room::of(&Scene::read(&written, game.registry()).expect("a scene"));

    room.game
        .world
        .insert_resource(SoundGroups::of(&said(&SAID)));
    hums(&mut room);

    room
}

fn samples(room: &mut Room) -> Vec<f32> {
    let mut all = Vec::new();

    for _ in 0..12 {
        let mut heard = vec![0.0; 4800];

        room.game.advance(A_TWENTIETH);
        room.sounds.hear(
            &mut room.game.world,
            Some(&mut room.desk),
            (&EARS, 1.0),
            &[],
            A_TWENTIETH,
        );
        room.mixer.fill(&mut heard);
        all.append(&mut heard);
    }

    all
}

fn heard(groups: &[&str], entities: &str) -> f32 {
    settles(&mut a_room_of(groups, entities))
}

fn treating(groups: &[&str]) -> String {
    groups
        .iter()
        .enumerate()
        .map(|(number, group)| {
            format!("[entities.line-{number}]\ntreats = {{ group = \"{group}\", {THIN} }}\n")
        })
        .collect()
}

#[test]
fn a_project_is_given_the_groups_it_says_and_is_told_each_it_is_not() {
    let groups = SoundGroups::of(&said(&[
        (RADIO, VOICES),
        ("music", VOICES),
        ("all", EFFECTS),
        ("Engine", EFFECTS),
        ("horn", "radio"),
        ("siren", "noises"),
    ]));

    let own: Vec<&str> = groups.own().collect();
    let left_out = groups.left_out();

    assert_eq!(own, [RADIO]);
    assert_eq!(
        left_out,
        [
            GroupLeftOut::NotAName {
                name: "Engine".to_owned()
            },
            GroupLeftOut::NameIsTaken {
                name: "all".to_owned()
            },
            GroupLeftOut::OfNoGroup {
                name: "horn".to_owned(),
                of: RADIO.to_owned()
            },
            GroupLeftOut::NameIsTaken {
                name: "music".to_owned()
            },
            GroupLeftOut::OfNoGroup {
                name: "siren".to_owned(),
                of: "noises".to_owned()
            },
        ]
    );

    let of_a_sound = |group: &str| {
        groups.of_the_five(&Sound {
            group: group.to_owned(),
            ..Sound::default()
        })
    };
    let of_a_film = |group: &str| {
        groups.of_the_five(&Video {
            group: group.to_owned(),
            ..Video::default()
        })
    };

    assert_eq!(of_a_sound(RADIO), VOICES);
    assert_eq!(of_a_sound(AMBIENCE), AMBIENCE);
    assert_eq!(of_a_sound("horn"), EFFECTS);
    assert_eq!(of_a_film(RADIO), VOICES);
    assert_eq!(of_a_film("horn"), CUTSCENES);
    assert!(groups.has(RADIO) && groups.has(VOICES) && !groups.has("horn"));
}

#[test]
fn one_group_past_the_most_a_project_may_have_is_left_out_alone() {
    let many: BTreeMap<String, String> = (0..=MOST_OWN_GROUPS)
        .map(|number| (format!("group_{number:02}"), EFFECTS.to_owned()))
        .collect();

    let groups = SoundGroups::of(&many);

    assert_eq!(groups.own().count(), MOST_OWN_GROUPS);
    assert_eq!(
        groups.left_out(),
        [GroupLeftOut::PastTheMost {
            name: format!("group_{MOST_OWN_GROUPS:02}")
        }]
    );
}

#[test]
fn a_group_of_ones_own_is_treated_beside_a_voice_that_is_not() {
    let a_voice = heard(&[VOICES], "");

    let both = heard(&[VOICES, RADIO], "");
    let one_treated = heard(&[VOICES, RADIO], &treating(&[RADIO]));

    assert!(both - a_voice > 5.0, "{both} {a_voice}");
    assert!(
        (one_treated - a_voice).abs() < 0.1,
        "{one_treated} {a_voice}"
    );
}

#[test]
fn what_one_of_the_five_is_treated_as_reaches_those_of_it_until_one_is_treated_itself() {
    let left_as_it_was = format!(
        "{}[entities.own]\ntreats = {{ group = \"{RADIO}\", share = 0.0 }}\n",
        treating(&[VOICES])
    );

    let radio = heard(&[RADIO], "");
    let by_the_voices = heard(&[RADIO], &treating(&[VOICES]));
    let by_all = heard(&[RADIO], &treating(&["all"]));
    let in_its_own_way = heard(&[RADIO], &left_as_it_was);
    let the_voices_still = heard(&[VOICES], &left_as_it_was);

    assert!(by_the_voices < radio - 40.0, "{by_the_voices} {radio}");
    assert!(by_all < radio - 40.0, "{by_all} {radio}");
    assert!((in_its_own_way - radio).abs() < 0.1, "{in_its_own_way}");
    assert!(the_voices_still < radio - 40.0, "{the_voices_still}");
}

#[test]
fn a_group_of_ones_own_is_turned_by_the_volume_of_the_one_it_is_of() {
    let with_silenced = |group: &str| {
        let mut room = a_room_of(&[RADIO], "");

        room.game.world.resource_mut::<Volumes>().set(group, 0.0);
        settles(&mut room)
    };

    assert!(with_silenced(VOICES) <= SILENT_IN_DECIBELS);
    assert!(with_silenced(EFFECTS) > SILENT_IN_DECIBELS);
}

#[test]
fn a_group_the_project_does_not_name_counts_as_effects() {
    let with_silenced = |group: &str| {
        let mut room = a_room_of(&["engine"], "");

        room.game.world.resource_mut::<Volumes>().set(group, 0.0);
        settles(&mut room)
    };

    let whole = heard(&["engine"], "");
    let treated_as_effects = heard(&["engine"], &treating(&[EFFECTS]));

    assert!(with_silenced(EFFECTS) <= SILENT_IN_DECIBELS);
    assert!(with_silenced(VOICES) > SILENT_IN_DECIBELS);
    assert!(treated_as_effects < whole - 40.0, "{treated_as_effects}");
}

#[test]
fn what_is_said_of_a_group_the_project_does_not_name_is_said_of_nothing() {
    let whole = heard(&[EFFECTS], "");
    let treated = heard(&[EFFECTS], &treating(&["engine"]));

    let to_it = left_of_a_hum(AMBIENCE, (AMBIENCE, "engine"), "engine");
    let of_it = left_of_a_hum(EFFECTS, ("engine", VOICES), VOICES);

    assert!((treated - whole).abs() < 0.1, "{treated} {whole}");
    assert!((to_it - 1.0).abs() < 1e-5, "{to_it}");
    assert!((of_it - 1.0).abs() < 1e-5, "{of_it}");
}

#[test]
fn a_sound_of_a_group_of_ones_own_is_heard_to_the_sample_as_one_of_the_group_it_is_of() {
    let treated =
        format!("[entities.line]\ntreats = {{ group = \"{VOICES}\", rings = -40.0, {THIN} }}\n");

    let of_the_five = samples(&mut a_room_of(&[VOICES, AMBIENCE], &treated));
    let of_ones_own = samples(&mut a_room_of(&[RADIO, WEATHER], &treated));
    let as_it_was = samples(&mut a_room_of(&[VOICES, AMBIENCE], ""));

    assert_eq!(of_ones_own, of_the_five);
    assert_ne!(as_it_was, of_the_five);
}

fn left_of_a_hum(hum: &str, (sinks, to): (&str, &str), heard_in: &str) -> f32 {
    let humming = at([0.0; 3]).with(&Sound {
        file: "hum.wav".to_owned(),
        loops: true,
        everywhere: true,
        group: hum.to_owned(),
        ..Sound::default()
    });
    let voice = at([0.0, 0.0, -1.0]).with(&Sound {
        file: "hush.wav".to_owned(),
        plays: false,
        loops: true,
        group: heard_in.to_owned(),
        ..Sound::default()
    });
    let way = Written::default().with(&GivesWay {
        group: sinks.to_owned(),
        to: to.to_owned(),
        by: 12.0,
        over: 0.2,
        comes_back_over: 0.5,
    });

    let mut room = Room::with([("hum", humming), ("voice", voice), ("way", way)]);
    let voice = Id::new("voice").expect("an id");

    room.game
        .world
        .insert_resource(SoundGroups::of(&said(&SAID)));
    room.sounds
        .lends("hum.wav", &super::ways::a_clip(1.0, 0.25));
    room.sounds
        .lends("hush.wav", &super::ways::a_clip(2.0, 0.0));

    for _ in 0..20 {
        room.passes(true);
    }

    let whole = room.passes(true);

    room.sound(voice.as_str()).plays = true;

    for _ in 0..20 {
        room.passes(true);
    }

    room.passes(true) / whole
}

#[test]
fn a_way_of_one_of_the_five_reaches_those_of_it_and_one_of_ones_own_it_alone() {
    let is_sunk = |share: f32| (share / TWELVE_DECIBELS_DOWN - 1.0).abs() < 0.01;
    let is_whole = |share: f32| (share - 1.0).abs() < 1e-5;

    assert!(is_sunk(left_of_a_hum(WEATHER, (AMBIENCE, VOICES), RADIO)));
    assert!(is_sunk(left_of_a_hum(WEATHER, (WEATHER, RADIO), RADIO)));
    assert!(is_whole(left_of_a_hum(AMBIENCE, (WEATHER, VOICES), RADIO)));
    assert!(is_whole(left_of_a_hum(WEATHER, (WEATHER, RADIO), VOICES)));
}

#[test]
fn a_field_of_a_group_takes_the_name_a_group_may_have_and_no_other() {
    let game = Game::default();
    let is_read = |part: &str| {
        let written = format!("laurus = \"scene\"\nversion = 1\n\n[entities.one]\n{part}\n");

        Scene::read(&written, game.registry()).is_ok()
    };

    assert!(is_read("sound = { group = \"radio\" }"));
    assert!(is_read("treats = { group = \"all\" }"));
    assert!(is_read(
        "gives_way = { group = \"radio\", to = \"horn_2\" }"
    ));
    assert!(!is_read("sound = { group = \"all\" }"));
    assert!(!is_read("sound = { group = \"Radio\" }"));
    assert!(!is_read("video = { group = \"two words\" }"));
    assert!(!is_read("gives_way = { to = \"\" }"));
}
