use std::{thread::sleep, time::Duration};

use laurus_runtime::Aloud;

use super::{
    Driven,
    hosted::{Person, comes_through, is_the_game_itself},
    id,
};

const THE_EDITOR: &str =
    "editor::tests::read_aloud::a_reader_hears_the_editor_walks_it_and_presses";
const WITH_A_GAME: &str =
    "editor::tests::read_aloud::a_reader_begins_a_game_presses_in_it_and_hears_it_go";
const A_FRAME: Duration = Duration::from_millis(10);
const ASKED_AGAIN_AFTER: Duration = Duration::from_millis(50);
const TIMES_ASKED: usize = 200;

impl Driven {
    fn goes_on_being_read(mut self) {
        let mut aloud = Aloud::open("The editor of ours").expect("a reader");
        let mut said = String::new();

        println!("begun");
        aloud.has_the_keyboard(true);

        loop {
            self.asked_aloud = aloud.is_asked_of_the_tree();

            if let Some(told) = self.frame(&[]).tells {
                aloud.tells_trees(told);
            }

            let now = format!(
                "chosen: {:?}, tool: {:?}, plays: {}, is in the game: {}",
                self.editor.bench.foremost,
                self.editor.bench.tool,
                self.editor.bench.plays,
                self.editor.is_in_the_game
            );

            if now != said {
                println!("{now}");
                said = now;
            }

            sleep(A_FRAME);
        }
    }
}

fn is_told_no_more(person: &Person, name: &str) -> bool {
    (0..TIMES_ASKED).any(|_| {
        sleep(ASKED_AGAIN_AFTER);

        !person.is_told().iter().any(|told| told.name == name)
    })
}

#[test]
fn a_reader_hears_the_editor_walks_it_and_presses() {
    if is_the_game_itself() {
        if let Some(driven) = Driven::new("read-aloud") {
            driven.goes_on_being_read();
        }

        println!("no device");

        return;
    }

    if crate::device::a_device().is_none() {
        return;
    }

    let Some(mut person) = Person::at_a_machine_of_their_own() else {
        return;
    };
    let editor = person.starts(THE_EDITOR);

    editor.says("begun");
    person.turns_a_reader(true);

    let lamp = person.hears_of("lamp, lamp");
    let entities = person.hears_of("Entities of the scene");
    let turn = person.hears_of("Turn");

    person.hears_of("View, nothing selected");
    person.hears_of("Files here");
    person.hears_of("scene.toml, scene");

    let heard = person.listens();

    person.chooses(&lamp);
    editor.says(&format!("chosen: {:?}", Some(id("lamp"))));
    person.hears_of("View, lamp selected, at 0, 1, 0, 6 metres from the eye");

    assert!(comes_through(&heard, &["StateChanged", "focused"]));

    let x = person.hears_of("Position X");
    let id_of_it = person.hears_of("ID");

    assert_eq!(person.is_set_to(&x), Some(0.0));
    assert_eq!(person.reads_the_text_of(&id_of_it).as_deref(), Some("lamp"));

    person.sets(&x, 2.0);
    person.hears_of("View, lamp selected, at 2, 1, 0, 6.32 metres from the eye");

    assert_eq!(person.is_set_to(&x), Some(2.0));

    person.stands_on(&entities);
    person.chooses(&turn);
    editor.says("tool: Turn");
}

#[test]
fn a_reader_begins_a_game_presses_in_it_and_hears_it_go() {
    if is_the_game_itself() {
        if let Some(driven) = Driven::of_a_menu("read-aloud-played") {
            driven.goes_on_being_read();
        }

        println!("no device");

        return;
    }

    if crate::device::a_device().is_none() {
        return;
    }

    let Some(mut person) = Person::at_a_machine_of_their_own() else {
        return;
    };
    let editor = person.starts(WITH_A_GAME);

    editor.says("begun");
    person.turns_a_reader(true);

    for _ in 0..2 {
        person.chooses(&person.hears_of("Play"));
        editor.says("plays: true, is in the game: true");

        let bell = person.hears_of("Ring the bell");
        let settings = person.hears_of("How it is played");
        let heard = person.listens();

        person.stands_on(&settings);

        assert!(comes_through(&heard, &["StateChanged", "focused"]));

        person.chooses(&bell);
        person.hears_of("The bell rang");
        person.chooses(&person.hears_of("Stop"));
        editor.says("plays: false, is in the game: false");

        assert!(is_told_no_more(&person, "The bell rang"));
    }
}
