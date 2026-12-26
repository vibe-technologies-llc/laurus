use std::sync::Arc;

use laurus_runtime::{Act, Cutscene, Lane, Line, Recording, Shot, SoundGroups};
use laurus_scene::{Id, Key, Keyed, Keys, Onward, Part, Place, Point, Standing, Value, View};

use super::{
    Edge, Ends, KeyOfALane, Lays, Recordings, Rings, Sets, Timeline, Track, adds_a_point,
    begins_of, cutscene_of, dolly_of, ends_at, lays, makes_a_cutscene, moves, moves_a_key,
    puts_a_key, removes_a_key, trims, value_at,
};
use crate::{
    document::{Document, Hand},
    graphing::tests::Scratch,
};

const ARRIVES: &str = "laurus = \"scene\"
version = 1

[sky]
sun_height = 30.0

[entities.figure]
name = \"The traveller\"
model.file = \"figure.glb\"
motion.clip = \"stand\"

[entities.lamp]
lamp = { lumens = 800.0 }

[entities.bell]
sound.file = \"bell.ogg\"

[entities.elsewhere]
place.at = [1.0, 0.0, 0.0]

[entities.arrival]
place = { at = [10.0, 0.0, 0.0], bearing = 90.0 }
cutscene = { lasts = 10.0, comes_back_over = 1.0 }

[entities.wide]
parent = \"arrival\"
view = {}
shot = { along = \"sweep\" }

[entities.near]
parent = \"arrival\"
view = {}
shot = { begins = 4.0, eases_over = 1.0 }

[entities.walks]
parent = \"arrival\"
act = { of = \"figure\", clip = \"walk\" }

[entities.stops]
parent = \"arrival\"
act = { begins = 6.0, of = \"figure\", clip = \"stand\" }

[entities.rings]
parent = \"arrival\"
cue = { begins = 2.0, of = \"bell\" }

[entities.says]
parent = \"arrival\"
line = { begins = 1.0, lasts = 3.0, says = \"There it is.\" }

[entities.answers]
parent = \"arrival\"
line = { begins = 3.0, lasts = 2.0, says = \"Where?\" }

[entities.glows]
parent = \"arrival\"
lane = { of = \"lamp\", sets = \"lamp.lumens\", keys = \"0 100\\n5 900 in\\n8 200\" }

[entities.sweep]
parent = \"arrival\"
dolly = {}

[entities.sweep-1]
parent = \"sweep\"
place.at = [0.0, 1.0, 0.0]
point.rank = 1

[entities.sweep-2]
parent = \"sweep\"
place.at = [4.0, 1.0, 0.0]
point.rank = 2
";

fn id(text: &str) -> Id {
    Id::new(text).expect("an id")
}

fn arrival(document: &Document) -> Timeline {
    Timeline::of(document, &id("arrival"), &Recordings::new()).expect("a cutscene")
}

fn part<T: Part>(document: &Document, of: &str) -> T {
    document.scene().entities[&id(of)]
        .part::<T>()
        .expect("a part")
}

fn undoes_and_redoes(document: &mut Document, named: &str, does: impl FnOnce(&mut Document)) {
    let before = document.scene().clone();

    does(document);

    let after = document.scene().clone();

    assert_ne!(before, after, "{named} changes nothing");
    assert_eq!(document.can_undo(), Some(named));

    document.undo();

    assert_eq!(document.scene(), &before, "{named} is not undone");

    document.redo();

    assert_eq!(document.scene(), &after, "{named} is not done again");
}

#[test]
fn what_lies_on_a_cutscene_is_a_row_each_in_the_order_it_is_looked_for() {
    let scratch = Scratch::new("timing-rows");
    let document = scratch.opened(ARRIVES);
    let timeline = arrival(&document);

    let rows: Vec<(&Track, &str, usize)> = timeline
        .rows
        .iter()
        .map(|row| (&row.track, row.named.as_str(), row.bars.len()))
        .collect();

    assert_eq!(
        rows,
        [
            (&Track::Shots, "Shots", 2),
            (&Track::Lines, "Lines", 2),
            (&Track::Acts("figure".to_owned()), "The traveller", 2),
            (&Track::Cues("bell".to_owned()), "bell", 1),
            (&Track::Lane(id("glows")), "lamp lamp.lumens", 0),
        ]
    );

    let wide = timeline.bar(&id("wide")).expect("a shot");
    let near = timeline.bar(&id("near")).expect("a shot");
    let answers = timeline.bar(&id("answers")).expect("a line");

    assert_eq!([wide.from, wide.to], [0.0, 4.0]);
    assert_eq!(wide.ends, Ends::WithTheNext(id("near")));
    assert_eq!([near.from, near.to], [4.0, 10.0]);
    assert!(!near.has_an_end_to_trim());
    assert_eq!(answers.depth, 1);
    assert_eq!(timeline.rows[1].deep(), 2);
    assert_eq!(timeline.keys_of(&id("glows")).map(Keys::count), Some(3));
}

#[test]
fn the_cutscene_and_the_dolly_of_what_lies_below_them_are_found() {
    let scratch = Scratch::new("timing-found");
    let document = scratch.opened(ARRIVES);

    assert_eq!(cutscene_of(&document, &id("sweep-2")), Some(id("arrival")));
    assert_eq!(cutscene_of(&document, &id("figure")), None);
    assert_eq!(dolly_of(&document, &id("sweep-2")), Some(id("sweep")));
    assert_eq!(dolly_of(&document, &id("wide")), Some(id("sweep")));
    assert_eq!(dolly_of(&document, &id("near")), None);
}

#[test]
fn a_moment_near_an_edge_is_drawn_to_it_and_never_to_what_is_moved() {
    let scratch = Scratch::new("timing-snaps");
    let document = scratch.opened(ARRIVES);
    let timeline = arrival(&document);
    let near = |at, but: &str| timeline.edge_near(at, 0.2, Some(7.3), |of, _| of.as_str() == but);

    assert_eq!(near(4.1, ""), Some(4.0));
    assert_eq!(near(5.9, "stops"), None);
    assert_eq!(near(4.9, "answers"), Some(5.0));
    assert_eq!(near(4.9, "glows"), Some(5.0));
    assert_eq!(near(7.2, ""), Some(7.3));
    assert_eq!(near(9.95, ""), Some(10.0));
    assert_eq!(near(9.0, ""), None);
}

#[test]
fn every_deed_of_a_timeline_is_undone_and_done_again() {
    let scratch = Scratch::new("timing-deeds");
    let mut document = scratch.opened(ARRIVES);
    let lane = id("glows");

    undoes_and_redoes(&mut document, super::MAKES_A_CUTSCENE, |document| {
        makes_a_cutscene(document).expect("a cutscene");
    });

    for (named, what) in [
        (
            super::ADDS_A_SHOT,
            Lays::Shot(Standing::default(), View::default()),
        ),
        (
            super::ADDS_AN_ACT,
            Lays::Act {
                of: id("figure"),
                clip: "walk".to_owned(),
            },
        ),
        (super::ADDS_A_CUE, Lays::Cue { of: id("bell") }),
        (super::ADDS_A_LINE, Lays::Line),
        (super::ADDS_A_PROMPT, Lays::Prompt),
        (
            super::ADDS_A_LANE,
            Lays::Lane {
                of: None,
                sets: Sets {
                    part: "sky".to_owned(),
                    field: "sun_height".to_owned(),
                },
            },
        ),
        (
            super::ADDS_A_DOLLY,
            Lays::Dolly(vec![Standing::default(), Standing::default()]),
        ),
    ] {
        undoes_and_redoes(&mut document, named, |document| {
            let timeline = arrival(document);

            lays(document, &timeline, &what, 2.5).expect("it is laid");
        });
    }

    undoes_and_redoes(&mut document, super::ADDS_A_POINT, |document| {
        adds_a_point(document, &id("sweep"), None, &Standing::default()).expect("a point");
    });
    undoes_and_redoes(&mut document, super::MOVES_ON_THE_TIMELINE, |document| {
        let stood = begins_of(document, &[id("says"), id("near")]);

        moves(document, &stood, 1.0, Hand(1));
        moves(document, &stood, 2.0, Hand(1));
    });
    undoes_and_redoes(&mut document, super::TRIMS, |document| {
        let bar = arrival(document).bar(&id("says")).cloned().expect("a line");

        trims(document, &bar, Edge::Ends, 8.0, Hand(2));
    });
    undoes_and_redoes(&mut document, super::SETS_THE_END, |document| {
        ends_at(document, &id("arrival"), 12.0, Hand(3));
    });
    undoes_and_redoes(&mut document, super::SETS_A_KEY, |document| {
        let keys = arrival(document).keys_of(&lane).cloned().expect("keys");
        let key = Key {
            at: 6.0,
            is: Keyed::Number(1.0),
            goes: Onward::Holds,
        };

        assert!(puts_a_key(document, &lane, &keys, key, None));
    });
    undoes_and_redoes(&mut document, super::MOVES_A_KEY, |document| {
        let keys = arrival(document).keys_of(&lane).cloned().expect("keys");

        moves_a_key(document, &lane, &keys, 0, 1.5, Hand(4)).expect("it is moved");
    });
    undoes_and_redoes(&mut document, super::REMOVES_A_KEY, |document| {
        assert!(removes_a_key(document, &KeyOfALane::new(&lane, 6.0)));
    });
}

#[test]
fn what_is_moved_together_stays_as_far_apart_and_never_begins_before_the_cutscene() {
    let scratch = Scratch::new("timing-together");
    let mut document = scratch.opened(ARRIVES);

    let stood = begins_of(&document, &[id("says"), id("answers"), id("sweep")]);

    assert_eq!(stood.len(), 2);

    moves(&mut document, &stood, -5.0, Hand(1));

    assert_eq!(part::<Line>(&document, "says").begins, 0.0);
    assert_eq!(part::<Line>(&document, "answers").begins, 2.0);
}

#[test]
fn an_end_is_trimmed_by_what_it_ends_with() {
    let scratch = Scratch::new("timing-trims");
    let mut document = scratch.opened(ARRIVES);

    let timeline = arrival(&document);
    let bar = |of: &str| timeline.bar(&id(of)).expect("a bar");

    trims(&mut document, bar("says"), Edge::Begins, 2.0, Hand(1));

    assert_eq!(part::<Line>(&document, "says").begins, 2.0);
    assert_eq!(part::<Line>(&document, "says").lasts, 2.0);

    trims(&mut document, bar("says"), Edge::Begins, 9.0, Hand(2));

    assert!(part::<Line>(&document, "says").lasts > 0.0);

    trims(&mut document, bar("wide"), Edge::Ends, 5.5, Hand(3));

    assert_eq!(part::<Shot>(&document, "near").begins, 5.5);

    trims(&mut document, bar("rings"), Edge::Ends, 3.25, Hand(4));

    assert_eq!(
        part::<laurus_runtime::Cue>(&document, "rings").lasts,
        Some(1.25)
    );

    let before = document.scene().clone();

    trims(&mut document, bar("stops"), Edge::Ends, 8.0, Hand(5));

    assert_eq!(document.scene(), &before);

    ends_at(&mut document, &id("arrival"), -3.0, Hand(6));

    assert!(part::<Cutscene>(&document, "arrival").lasts > 0.0);
}

#[test]
fn a_key_is_not_moved_onto_another_and_a_gesture_begins_from_the_keys_it_found() {
    let scratch = Scratch::new("timing-keys");
    let mut document = scratch.opened(ARRIVES);
    let lane = id("glows");

    let keys = arrival(&document).keys_of(&lane).cloned().expect("keys");

    assert_eq!(
        moves_a_key(&mut document, &lane, &keys, 0, 5.0, Hand(1)),
        None
    );
    assert_eq!(
        moves_a_key(&mut document, &lane, &keys, 0, 6.0, Hand(1)),
        Some(6.0)
    );
    assert_eq!(
        part::<Lane>(&document, "glows").keys,
        "5 900 in\n6 100\n8 200\n"
    );
    assert_eq!(
        moves_a_key(&mut document, &lane, &keys, 0, 1.0, Hand(1)),
        Some(1.0)
    );
    assert_eq!(
        part::<Lane>(&document, "glows").keys,
        "1 100\n5 900 in\n8 200\n"
    );
}

#[test]
fn a_lane_begins_with_what_the_scene_says_and_a_key_set_on_it_with_what_it_is_then() {
    let scratch = Scratch::new("timing-values");
    let mut document = scratch.opened(ARRIVES);

    let timeline = arrival(&document);

    let made = lays(
        &mut document,
        &timeline,
        &Lays::Lane {
            of: Some(id("lamp")),
            sets: Sets {
                part: "lamp".to_owned(),
                field: "lumens".to_owned(),
            },
        },
        3.0,
    )
    .expect("a lane");
    let keys = timeline.keys_of(&id("glows")).expect("keys");

    assert_eq!(part::<Lane>(&document, made.as_str()).keys, "3 800\n");
    assert_eq!(
        value_at(&document, &id("glows"), keys, 2.5).map(|is| is.value()),
        Some(Value::Number(500.0))
    );
    assert_eq!(
        value_at(&document, &made, &Keys::default(), 0.0).map(|is| is.value()),
        Some(Value::Number(800.0))
    );
}

#[test]
fn a_shot_and_a_point_stand_where_they_are_added_whatever_they_hang_from() {
    let scratch = Scratch::new("timing-stands");
    let mut document = scratch.opened(ARRIVES);

    let timeline = arrival(&document);
    let stands = Standing::default().with(&Place {
        at: [3.0, 2.0, 1.0],
        bearing: 30.0,
        ..Place::default()
    });

    let shot = lays(
        &mut document,
        &timeline,
        &Lays::Shot(stands, View::default()),
        1.0,
    )
    .expect("a shot");
    let point =
        adds_a_point(&mut document, &id("sweep"), Some(&id("sweep-1")), &stands).expect("a point");

    for added in [&shot, &point] {
        let away = document.standing(added).at.distance(stands.at);

        assert!(away < 2e-3, "{added} stands {away} m off");
    }

    assert_eq!(part::<Point>(&document, point.as_str()).rank, 2);
    assert_eq!(part::<Point>(&document, "sweep-2").rank, 3);
    assert_eq!(part::<Act>(&document, "stops").begins, 6.0);
}

#[test]
fn a_cue_is_as_long_as_what_it_plays_unless_it_says_when_it_ends() {
    let recordings: Recordings = [("bell.ogg", 3.0), ("long.ogg", 30.0), ("film.webm", 4.0)]
        .map(|(file, lasts)| {
            let recording = Recording {
                lasts,
                lasts_as_named: lasts,
                envelope: None,
            };

            (file.to_owned(), Arc::new(recording))
        })
        .into();
    let ends = |of: &str, cue: &str| {
        let scratch = Scratch::new("timing-cued");
        let document = scratch.opened(&format!(
            "laurus = \"scene\"
version = 1

[entities.bell]
{of}

[entities.arrival]
cutscene = {{ lasts = 10.0 }}

[entities.rings]
parent = \"arrival\"
cue = {{ begins = 2.0, of = \"bell\"{cue} }}
"
        ));
        let timeline = Timeline::of(&document, &id("arrival"), &recordings).expect("a cutscene");
        let bar = timeline.bar(&id("rings")).expect("a cue");

        (bar.to, bar.ends.clone())
    };

    let with_it = |to: f64| (to, Ends::WithWhatItPlays);
    let with_all = (10.0, Ends::WithTheCutscene);

    assert_eq!(ends("sound.file = \"bell.ogg\"", ""), with_it(5.0));
    assert_eq!(
        ends("sound = { file = \"bell.ogg\", pitch = 2.0 }", ""),
        with_it(3.5)
    );
    assert_eq!(ends("video.file = \"film.webm\"", ""), with_it(6.0));
    assert_eq!(
        ends("sound.file = \"bell.ogg\"", ", lasts = 4.0"),
        (6.0, Ends::ByItself)
    );
    assert_eq!(ends("sound.file = \"long.ogg\"", ""), with_all);
    assert_eq!(
        ends("sound.file = \"long.ogg\"", ", goes_on = true"),
        with_it(32.0)
    );
    assert_eq!(
        ends("sound = { file = \"bell.ogg\", loops = true }", ""),
        with_all
    );
    assert_eq!(ends("sound.file = \"unread.ogg\"", ""), with_all);

    let of_two = "sound.file = \"bell.ogg\\nlong.ogg\"";
    let (first, _) = ends(of_two, ", goes_on = true");

    assert!([5.0, 32.0].contains(&first), "{first}");
    assert_eq!(
        ends(
            "sound = { file = \"bell.ogg\\nlong.ogg\", turn = 1 }",
            ", goes_on = true"
        ),
        with_it(first)
    );
    assert_eq!(
        ends(
            "sound = { file = \"bell.ogg\\nlong.ogg\", loops = true }",
            ""
        ),
        with_all
    );
}

#[test]
fn a_line_of_a_group_of_ones_own_that_is_of_voices_is_a_voice_on_the_timeline_and_no_other_is() {
    let recordings: Recordings = [("first.ogg", 3.0), ("second.ogg", 3.0)]
        .map(|(file, lasts)| {
            let recording = Recording {
                lasts,
                lasts_as_named: lasts,
                envelope: None,
            };

            (file.to_owned(), Arc::new(recording))
        })
        .into();
    let runs_into = |group: &str| {
        let scratch = Scratch::new("timing-grouped");
        let mut document = scratch.opened(&format!(
            "laurus = \"scene\"
version = 1

[entities.one]
name = \"One\"
model.file = \"figure.glb\"

[entities.first]
parent = \"one\"
sound = {{ file = \"first.ogg\", group = \"{group}\" }}

[entities.second]
parent = \"one\"
sound = {{ file = \"second.ogg\", group = \"{group}\" }}

[entities.arrival]
cutscene = {{ lasts = 20.0 }}

[entities.begins]
parent = \"arrival\"
cue = {{ begins = 1.0, of = \"first\" }}

[entities.follows]
name = \"The answer\"
parent = \"arrival\"
cue = {{ begins = 2.0, of = \"second\" }}
"
        ));
        let said = [("handset", "voices"), ("motor", "effects")]
            .map(|(name, of)| (name.to_owned(), of.to_owned()));

        document.knows_the_sound_groups(SoundGroups::of(&said.into_iter().collect()));

        let timeline = Timeline::of(&document, &id("arrival"), &recordings).expect("a cutscene");
        let bar = timeline.bar(&id("begins")).expect("a cue");

        bar.rings.as_ref().and_then(|rings| rings.runs_into.clone())
    };

    assert_eq!(runs_into("handset").as_deref(), Some("The answer"));
    assert_eq!(runs_into("motor"), None);
}

#[test]
fn a_line_longer_in_the_language_spoken_is_marked_past_its_cue_and_into_the_next_of_its_speaker() {
    let recordings: Recordings = [("first.ogg", 2.0, 4.5), ("second.ogg", 2.0, 2.0)]
        .map(|(file, lasts_as_named, lasts)| {
            let recording = Recording {
                lasts,
                lasts_as_named,
                envelope: None,
            };

            (file.to_owned(), Arc::new(recording))
        })
        .into();
    let marked = |second_said_by: &str, cue: &str| {
        let scratch = Scratch::new("timing-rung");
        let document = scratch.opened(&format!(
            "laurus = \"scene\"
version = 1

[entities.one]
name = \"One\"

[entities.other]
name = \"Other\"

[entities.first]
sound = {{ file = \"first.ogg\", group = \"voices\", said_by = \"one\" }}

[entities.second]
sound = {{ file = \"second.ogg\", group = \"voices\", said_by = \"{second_said_by}\" }}

[entities.arrival]
cutscene = {{ lasts = 20.0 }}

[entities.begins]
parent = \"arrival\"
cue = {{ begins = 1.0, of = \"first\"{cue} }}

[entities.follows]
name = \"The answer\"
parent = \"arrival\"
cue = {{ begins = 4.0, of = \"second\" }}
"
        ));
        let timeline = Timeline::of(&document, &id("arrival"), &recordings).expect("a cutscene");
        let bar = timeline.bar(&id("begins")).expect("a cue");

        assert!(timeline.bar(&id("follows")).expect("a cue").rings.is_none());

        (bar.to, bar.rings.clone())
    };

    let rung = |past, until, runs_into: Option<&str>| {
        Some(Rings {
            past,
            until,
            runs_into: runs_into.map(str::to_owned),
        })
    };

    assert_eq!(marked("one", ""), (3.0, rung(2.5, 5.5, Some("The answer"))));
    assert_eq!(marked("other", ""), (3.0, rung(2.5, 5.5, None)));
    assert_eq!(marked("one", ", lasts = 1.0"), (2.0, None));
}
