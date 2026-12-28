use std::{thread::sleep, time::Duration};

use laurus_atspi::Reader;
use laurus_core::{Asks, Is, Read, ReadId, Reading, Slid, Typed};
use laurus_platform::Reader as _;

use crate::{
    hosted::{Person, Told, comes_through, is_the_game_itself},
    killed::{Hosting, nothing_remains, takes_what_it_hosted_with_it},
};

const ITSELF: &str = "read_aloud::a_reader_hears_a_game_and_plays_it";
const BY_LINES: &str = "3";
const A_FRAME: Duration = Duration::from_millis(10);

const A_LIST_THAT_DROPS_DOWN: u64 = 11;
const ONE_OF_A_LIST: u64 = 32;
const A_PAGE: u64 = 37;
const ONE_OF_SEVERAL: u64 = 44;
const A_FRAME_WITH_A_TITLE: u64 = 23;
const A_BUTTON: u64 = 43;
const A_SLIDER: u64 = 51;
const AN_ENTRY: u64 = 79;

const SHADOWS: ReadId = ReadId(1);
const LOUDNESS: ReadId = ReadId(2);
const NAME: ReadId = ReadId(3);
const PAGE: ReadId = ReadId(4);
const COLOUR: ReadId = ReadId(5);
const CANDLE: ReadId = ReadId(6);
const DIM: ReadId = ReadId(7);
const NOTE: ReadId = ReadId(8);
const A_NOTE: &str = "one\ntwo\n";
const LETTER: ReadId = ReadId(9);
const A_LETTER: &str = "the quick brown\nfox";
const WHERE_IT_WAS_WRAPPED: [usize; 2] = [4, 10];

struct Played {
    are_soft: bool,
    loudness: f64,
    stands_on: ReadId,
}

impl Played {
    fn reads(&self) -> Reading {
        let part = |id, is, name: &str, says: &str| Read {
            id,
            is,
            name: name.to_owned(),
            says: says.to_owned(),
            described: String::new(),
            at: [0.0, 0.0],
            size: [100.0, 20.0],
            holds: Vec::new(),
            speaks_up: false,
            is_off: false,
        };
        let loudness = Slid {
            at: self.loudness,
            least: 0.0,
            most: 1.0,
            step: 0.1,
        };
        let typed = |is_of_lines| Typed {
            hint: String::new(),
            chosen: [3, 3],
            is_of_lines,
            is_secret: false,
            rows_begin: Vec::new(),
        };
        let wrapped = Typed {
            rows_begin: WHERE_IT_WAS_WRAPPED.to_vec(),
            ..typed(true)
        };

        Reading {
            title: "A game of ours".to_owned(),
            language: "en".to_owned(),
            runs_left: false,
            size: [800.0, 600.0],
            parts: vec![
                part(
                    SHADOWS,
                    Is::Button,
                    "Shadows",
                    if self.are_soft { "Soft" } else { "Hard" },
                ),
                part(LOUDNESS, Is::Slider(loudness), "Loudness", ""),
                part(NAME, Is::Field(typed(false)), "Name", "Ada"),
                part(PAGE, Is::Tab { is_open: true }, "The lamp", ""),
                part(COLOUR, Is::Opens { is_open: true }, "Its colour", "Candle"),
                part(
                    CANDLE,
                    Is::Option {
                        is_chosen: true,
                        is_in_a_list: true,
                    },
                    "Candle",
                    "",
                ),
                part(
                    DIM,
                    Is::Option {
                        is_chosen: false,
                        is_in_a_list: false,
                    },
                    "Dim",
                    "",
                ),
                part(NOTE, Is::Field(typed(true)), "Note", A_NOTE),
                part(LETTER, Is::Field(wrapped), "Letter", A_LETTER),
            ],
            tops: vec![
                SHADOWS, LOUDNESS, NAME, PAGE, COLOUR, CANDLE, DIM, NOTE, LETTER,
            ],
            stands_on: Some(self.stands_on),
        }
    }

    fn goes_on(mut self) {
        let mut reader = Reader::open().expect("a reader");
        let mut was_listening = false;

        println!("begun, listened to: {}", reader.is_listening());
        reader.has_the_keyboard(true);

        loop {
            let is_listening = reader.is_listening();

            for asking in reader.take_what_is_asked() {
                self.stands_on = asking.of;

                match asking.what {
                    Asks::ChoosesIt => self.are_soft = !self.are_soft,
                    Asks::SetsItTo(to) => self.loudness = to,
                    _ => {}
                }
            }

            if is_listening != was_listening {
                println!("listened to anew: {is_listening}");
                was_listening = is_listening;
            }

            if is_listening {
                reader.reads(self.reads());
            }

            sleep(A_FRAME);
        }
    }
}

fn reads_the_line_at(person: &Person, told: &Told, letter: u32) -> String {
    let asked = ["iu", &letter.to_string(), BY_LINES];

    person
        .asks_of_the_text(told, "GetStringAtOffset", asked)
        .expect("a line")
}

#[test]
fn a_reader_hears_a_game_and_plays_it() {
    if is_the_game_itself() {
        Played {
            are_soft: true,
            loudness: 0.5,
            stands_on: SHADOWS,
        }
        .goes_on();
    }

    let Some(mut person) = Person::at_a_machine_of_their_own() else {
        return;
    };
    let game = person.starts(ITSELF);

    game.says("begun, listened to: false");
    person.turns_a_reader(true);
    game.says("listened to anew: true");

    let shadows = person.hears_of("Shadows: Soft");
    let window = person.hears_of("A game of ours");
    let loudness = person.hears_of("Loudness");
    let name = person.hears_of("Name");

    assert_eq!(
        [&window, &shadows, &loudness, &name].map(|told| told.role),
        [A_FRAME_WITH_A_TITLE, A_BUTTON, A_SLIDER, AN_ENTRY]
    );
    assert_eq!(person.is_set_to(&loudness), Some(0.5));
    assert_eq!(person.reads_the_text_of(&name).as_deref(), Some("Ada"));

    let note = person.hears_of("Note");
    let of_a_menu =
        ["The lamp", "Its colour: Candle", "Candle", "Dim"].map(|name| person.hears_of(name).role);

    assert_eq!(
        of_a_menu,
        [
            A_PAGE,
            A_LIST_THAT_DROPS_DOWN,
            ONE_OF_A_LIST,
            ONE_OF_SEVERAL
        ]
    );
    assert_eq!(note.role, AN_ENTRY);
    assert_eq!(person.reads_the_text_of(&note).as_deref(), Some(A_NOTE));

    let letter = person.hears_of("Letter");
    let lines_of_the_letter = [0, 6, 12, 17].map(|at| reads_the_line_at(&person, &letter, at));

    assert_eq!(person.reads_the_text_of(&letter).as_deref(), Some(A_LETTER));
    assert_eq!(lines_of_the_letter, ["the ", "quick ", "brown\n", "fox"]);
    assert_eq!(reads_the_line_at(&person, &note, 5), "two\n");

    let heard = person.listens();

    person.chooses(&shadows);
    person.hears_of("Shadows: Hard");

    assert!(comes_through(&heard, &["Announcement", "Shadows: Hard"]));

    person.sets(&loudness, 0.25);
    person.stands_on(&loudness);

    assert!(comes_through(&heard, &["StateChanged", "focused"]));
    assert_eq!(person.is_set_to(&loudness), Some(0.25));

    person.turns_a_reader(false);
    game.says("listened to anew: false");
}

#[test]
fn a_hosted_machine_of_a_reader_is_gone_with_a_test_that_is_killed() {
    takes_what_it_hosted_with_it(
        "read_aloud::a_hosted_machine_of_a_reader_is_gone_with_a_test_that_is_killed",
        || {
            let mut person = Person::at_a_machine_of_their_own()?;

            let heard = person.listens();
            let game = person.starts(ITSELF);
            let scratch = person.scratch.folder().to_path_buf();

            game.says("begun, listened to: false");

            Some(Hosting {
                marked: format!("{}/", scratch.display()),
                left: vec![scratch],
                server: (game, heard, person),
            })
        },
    );
}

#[test]
fn a_hosted_machine_of_a_reader_leaves_nothing_once_it_is_done_with() {
    let Some(person) = Person::at_a_machine_of_their_own() else {
        return;
    };
    let scratch = person.scratch.folder().to_path_buf();
    let marked = format!("{}/", scratch.display());

    drop(person);

    nothing_remains(&marked, &[scratch]);
}
