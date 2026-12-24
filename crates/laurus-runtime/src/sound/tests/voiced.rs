use std::{collections::BTreeSet, time::Duration};

use bevy_ecs::entity::Entity;
use laurus_audio::{Desk, Mixer, RATE as MIXED, desk_and_mixer};
use laurus_scene::{Id, Known, Scene, Written};

use super::{EARS, Sound, at};
use crate::{
    game::Game,
    sound::{IsCutShort, SentTo, Sounds, TurnIsCounted},
    voices::{
        AlsoHeardIn, HeardIn,
        tests::{Folder, a_tone, asked, hertz},
    },
    watch::Watcher,
};

const LOW: f64 = 300.0;
const MIDDLING: f64 = 700.0;
const HIGH: f64 = 1500.0;
const A_SECOND_IN_FRAMES: [f64; 3] = [30.0, 60.0, 144.0];
const NOTHING_IS_HEARD: f32 = 1e-3;

struct Hall {
    game: Game,
    sounds: Sounds,
    desk: Desk,
    mixer: Mixer,
    frames_a_second: f64,
    owed: f64,
    passed: f64,
    _folder: Folder,
}

fn three_languages() -> Folder {
    Folder::holding([
        ("line.wav", a_tone(1.0, LOW)),
        ("line.de.wav", a_tone(1.6, MIDDLING)),
        ("line.fr.wav", a_tone(0.5, HIGH)),
    ])
}

fn says(files: &str) -> Written {
    at([0.0, 0.0, -1.0]).with(&Sound {
        file: files.to_owned(),
        everywhere: true,
        group: "voices".to_owned(),
        ..Sound::default()
    })
}

impl Hall {
    fn with(folder: Folder, line: Written, heard_in: HeardIn, frames_a_second: f64) -> Self {
        let roots = folder.roots();
        let sounds = Sounds::within(roots.clone(), &Watcher::within(roots));

        let (desk, mixer) = desk_and_mixer();
        let mut game = Game::default();

        game.world.insert_resource(heard_in);
        game.begin(&Scene {
            entities: [(Id::new("line").expect("an id"), line)].into(),
            ..Scene::default()
        })
        .expect("a scene");

        let mut hall = Self {
            game,
            sounds,
            desk,
            mixer,
            frames_a_second,
            owed: 0.0,
            passed: 0.0,
            _folder: folder,
        };

        let sound = hall.sound().clone();

        hall.sounds.is_heard_in(heard_in);
        hall.sounds.asks_for_every_file_of(&sound);
        hall.sounds.wait_for_what_is_being_read();

        hall
    }

    fn entity(&self) -> Entity {
        self.game
            .world
            .resource::<Known>()
            .entity(&Id::new("line").expect("an id"))
            .expect("a line")
    }

    fn sound(&mut self) -> &mut Sound {
        let of = self.entity();

        self.game
            .world
            .get_mut::<Sound>(of)
            .expect("a sound")
            .into_inner()
    }

    fn frame(&self) -> Duration {
        Duration::from_secs_f64(1.0 / self.frames_a_second)
    }

    fn passes(&mut self) -> Vec<f32> {
        let frame = self.frame();

        self.game.advance(frame);
        self.sounds.hear(
            &mut self.game.world,
            Some(&mut self.desk),
            (&EARS, 1.0),
            &[],
            frame,
        );
        self.sounds.wait_for_what_is_being_read();
        self.passed += frame.as_secs_f64();
        self.owed += frame.as_secs_f64() * f64::from(MIXED);

        let frames = self.owed.floor();
        let mut samples = vec![0.0; frames as usize * 2];

        self.owed -= frames;
        self.mixer.fill(&mut samples);

        samples.chunks(2).map(|two| two[0]).collect()
    }

    fn goes_on_for(&mut self, seconds: f64) -> Vec<f32> {
        let until = self.passed + seconds;
        let mut heard = Vec::new();

        while self.passed < until - 1e-9 {
            heard.extend(self.passes());
        }

        heard
    }

    fn lasts(&mut self) -> f64 {
        while self.sound().plays {
            assert!(self.passed < 10.0, "it never ends");

            self.passes();
        }

        self.passed
    }

    fn is_heard_in(&mut self, language: Option<&'static str>) {
        self.game.world.insert_resource(asked(language));
    }

    fn others_hear_it_in(&mut self, others: &[Option<&'static str>], nobody_hears_it_here: bool) {
        self.game.world.insert_resource(AlsoHeardIn {
            others: others.iter().copied().collect::<BTreeSet<_>>(),
            nobody_hears_it_here,
        });
    }

    fn within_two_frames(&self, seconds: f64, of: f64) {
        assert!(
            (seconds - of).abs() <= 2.0 / self.frames_a_second + 1e-6,
            "{seconds} for {of} at {}",
            self.frames_a_second
        );
    }
}

fn is_near(heard: f64, meant: f64) -> bool {
    (heard - meant).abs() < meant * 0.1
}

fn is_silent(block: &[f32]) -> bool {
    block.iter().all(|sample| sample.abs() < NOTHING_IS_HEARD)
}

#[test]
fn a_voice_is_heard_in_the_language_asked_for_and_lasts_as_long_as_it_does_there() {
    for frames_a_second in A_SECOND_IN_FRAMES {
        for (language, tone, seconds) in [
            (None, LOW, 1.0),
            (Some("de"), MIDDLING, 1.6),
            (Some("fr"), HIGH, 0.5),
            (Some("ja"), LOW, 1.0),
        ] {
            let mut hall = Hall::with(
                three_languages(),
                says("line.wav"),
                asked(language),
                frames_a_second,
            );

            hall.goes_on_for(0.1);

            let heard = hertz(&hall.goes_on_for(0.2));
            let lasted = hall.lasts();

            assert!(is_near(heard, tone), "{language:?} {heard}");

            hall.within_two_frames(lasted, seconds);
        }
    }
}

#[test]
fn a_language_changed_in_the_middle_goes_on_at_the_same_share_of_the_voice() {
    for frames_a_second in A_SECOND_IN_FRAMES {
        let mut hall = Hall::with(
            three_languages(),
            says("line.wav"),
            asked(None),
            frames_a_second,
        );

        hall.goes_on_for(0.5);
        hall.is_heard_in(Some("de"));
        hall.goes_on_for(0.1);

        let heard = hertz(&hall.goes_on_for(0.2));

        assert!(is_near(heard, MIDDLING), "{heard}");
        assert!(hall.sound().plays);

        let lasted = hall.lasts();

        hall.within_two_frames(lasted, 0.5 + 0.8);
    }
}

#[test]
fn a_language_that_is_there_for_none_of_the_voices_changes_nothing_that_is_heard() {
    let mut hall = Hall::with(three_languages(), says("line.wav"), asked(None), 60.0);

    hall.goes_on_for(0.3);

    let voice = hall.sounds.playing[&hall.entity()].voice;

    hall.is_heard_in(Some("ja"));
    hall.goes_on_for(0.1);

    assert!(voice.is_some());
    assert_eq!(hall.sounds.playing[&hall.entity()].voice, voice);
}

#[test]
fn a_game_with_no_voices_of_a_language_is_heard_to_the_sample_as_it_is_whatever_is_asked_for() {
    let [as_made, asked_in_german] = [None, Some("de")].map(|language| {
        let folder = Folder::holding([("line.wav", a_tone(1.0, LOW))]);
        let mut hall = Hall::with(folder, says("line.wav"), asked(language), 60.0);

        hall.goes_on_for(1.2)
    });

    assert!(!is_silent(&as_made));
    assert_eq!(as_made, asked_in_german);
}

#[test]
fn a_voice_lasts_as_long_as_for_whoever_hears_it_longest() {
    for frames_a_second in A_SECOND_IN_FRAMES {
        let mut hall = Hall::with(
            three_languages(),
            says("line.wav"),
            asked(Some("fr")),
            frames_a_second,
        );

        hall.others_hear_it_in(&[Some("de")], false);
        hall.goes_on_for(0.6);

        assert!(hall.sound().plays);
        assert!(is_silent(&hall.goes_on_for(0.4)));

        let lasted = hall.lasts();

        hall.within_two_frames(lasted, 1.6);
    }
}

#[test]
fn a_game_nobody_is_at_the_screen_of_counts_the_voices_of_those_who_joined() {
    for frames_a_second in A_SECOND_IN_FRAMES {
        for (others, seconds) in [
            (&[Some("fr")][..], 0.5),
            (&[Some("de"), Some("fr")], 1.6),
            (&[], 1.0),
        ] {
            let mut hall = Hall::with(
                three_languages(),
                says("line.wav"),
                asked(None),
                frames_a_second,
            );

            let frame = hall.frame();

            hall.others_hear_it_in(others, true);

            while hall.sound().plays {
                assert!(hall.passed < 10.0, "it never ends");

                hall.game.advance(frame);
                hall.sounds.counts(&mut hall.game.world, frame);
                hall.passed += frame.as_secs_f64();
            }

            let lasted = hall.passed;

            hall.within_two_frames(lasted, seconds);
        }
    }
}

#[test]
fn a_voice_that_is_stopped_where_the_one_named_is_over_rings_on_to_its_own_end() {
    for frames_a_second in A_SECOND_IN_FRAMES {
        let mut hall = Hall::with(
            three_languages(),
            says("line.wav"),
            asked(Some("de")),
            frames_a_second,
        );

        hall.goes_on_for(1.0);
        hall.sound().plays = false;
        hall.passes();

        assert!(!is_silent(&hall.goes_on_for(0.4)));
        assert_eq!(hall.sounds.speaking(&hall.game.world).len(), 1);

        hall.goes_on_for(0.3);

        assert!(is_silent(&hall.goes_on_for(0.2)));
        assert!(hall.sounds.speaking(&hall.game.world).is_empty());
        assert!(!hall.sound().plays);
    }
}

#[test]
fn a_voice_that_is_stopped_before_the_one_named_is_over_is_cut_as_it_is() {
    for (language, seconds) in [(Some("de"), 0.6), (None, 0.6)] {
        let mut hall = Hall::with(three_languages(), says("line.wav"), asked(language), 60.0);

        hall.goes_on_for(seconds);
        hall.sound().plays = false;
        hall.goes_on_for(0.1);

        assert!(is_silent(&hall.goes_on_for(0.2)), "{language:?}");
    }
}

#[test]
fn a_voice_that_rings_on_is_cut_by_what_skips_it_and_begins_anew_when_it_is_played_again() {
    let mut hall = Hall::with(three_languages(), says("line.wav"), asked(Some("de")), 60.0);

    let of = hall.entity();

    hall.goes_on_for(1.0);
    hall.sound().plays = false;
    hall.goes_on_for(0.2);
    hall.sound().plays = true;

    let began = hall.passed;
    let ended = hall.lasts();

    hall.within_two_frames(ended - began, 1.6);

    hall.sound().plays = true;
    hall.goes_on_for(1.0);
    hall.sound().plays = false;
    hall.goes_on_for(0.1);
    hall.game.world.entity_mut(of).insert(IsCutShort);
    hall.goes_on_for(0.1);

    assert!(is_silent(&hall.goes_on_for(0.2)));
    assert!(hall.game.world.get::<IsCutShort>(of).is_none());
}

#[test]
fn a_voice_of_several_that_rings_on_is_over_for_its_turn_once() {
    let folder = Folder::holding([
        ("one.wav", a_tone(0.4, LOW)),
        ("one.de.wav", a_tone(0.8, MIDDLING)),
        ("two.wav", a_tone(0.4, LOW)),
        ("two.de.wav", a_tone(0.8, MIDDLING)),
    ]);

    for is_counted_already in [false, true] {
        let folder = Folder::holding(
            ["one.wav", "one.de.wav", "two.wav", "two.de.wav"]
                .map(|file| (file, std::fs::read(folder.0.join(file)).expect("a file"))),
        );
        let mut hall = Hall::with(folder, says("one.wav\ntwo.wav"), asked(Some("de")), 60.0);

        let of = hall.entity();

        hall.goes_on_for(0.45);
        hall.sound().plays = false;

        if is_counted_already {
            hall.sound().turn = 1;
            hall.game.world.entity_mut(of).insert(TurnIsCounted);
        }

        hall.goes_on_for(0.2);

        assert_eq!(hall.sound().turn, 1);
        assert_eq!(hall.sounds.speaking(&hall.game.world).len(), 1);

        hall.goes_on_for(0.6);

        assert_eq!(hall.sound().turn, 1);
        assert!(hall.sounds.speaking(&hall.game.world).is_empty());
    }
}

#[test]
fn whose_turn_it_is_of_several_files_is_the_same_in_every_language() {
    let of_each = |language| {
        let folder = Folder::holding([
            ("one.wav", a_tone(0.1, LOW)),
            ("one.de.wav", a_tone(0.2, HIGH)),
            ("two.wav", a_tone(0.1, LOW)),
            ("three.wav", a_tone(0.1, LOW)),
            ("three.de.wav", a_tone(0.15, HIGH)),
        ]);
        let mut hall = Hall::with(
            folder,
            says("one.wav\ntwo.wav\nthree.wav"),
            asked(language),
            60.0,
        );

        let of = hall.entity();

        (0..9)
            .map(|_| {
                hall.sound().plays = true;
                hall.passes();

                let file = hall.sounds.playing_of(of).expect("a file");
                let heard = hertz(&hall.passes());

                hall.lasts();

                (file, heard > (LOW + HIGH) / 2.0)
            })
            .collect::<Vec<_>>()
    };

    let made = of_each(None);
    let german = of_each(Some("de"));

    assert!(
        made.iter()
            .zip(&german)
            .all(|((one, _), (other, _))| one == other)
    );
    assert!(made.iter().all(|(_, is_german)| !is_german));
    assert!(
        german
            .iter()
            .all(|(file, is_german)| *is_german == (file != "two.wav"))
    );
}

#[test]
fn a_voice_sent_to_a_moment_past_its_end_in_a_language_is_silent_until_all_have_heard_it() {
    let mut hall = Hall::with(three_languages(), says("line.wav"), asked(Some("fr")), 60.0);

    let of = hall.entity();

    hall.others_hear_it_in(&[Some("de")], false);
    hall.game.world.entity_mut(of).insert(SentTo(0.8));

    assert!(is_silent(&hall.goes_on_for(0.4)));
    assert!(hall.sound().plays);

    let lasted = hall.lasts();

    hall.within_two_frames(lasted, 0.8);
}

#[test]
fn a_voice_written_beside_the_one_that_is_played_is_heard_from_then_on() {
    let folder = Folder::holding([("line.wav", a_tone(1.0, LOW))]);
    let beside = folder.0.join("line.de.wav");

    let mut line = says("line.wav");

    line = line.with(&Sound {
        file: "line.wav".to_owned(),
        everywhere: true,
        loops: true,
        ..Sound::default()
    });

    let mut hall = Hall::with(folder, line, asked(Some("de")), 60.0);

    assert!(is_near(hertz(&hall.goes_on_for(0.3)), LOW));

    std::fs::write(beside, a_tone(1.0, HIGH)).expect("a voice");

    let began = std::time::Instant::now();

    while hall.sounds.heard_in_of("line.wav").is_none() {
        assert!(
            began.elapsed() < Duration::from_secs(10),
            "it is never heard of"
        );

        std::thread::sleep(Duration::from_millis(20));
        hall.sounds.read_again_what_was_written_again();
        hall.passes();
    }

    hall.goes_on_for(0.1);

    assert!(is_near(hertz(&hall.goes_on_for(0.3)), HIGH));
}
