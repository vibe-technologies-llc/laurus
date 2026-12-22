use std::{thread::sleep, time::Duration};

use laurus_runtime::Aloud;

use super::{
    Driven,
    hosted::{Person, comes_through, is_the_game_itself},
    id,
};

const ITSELF: &str = "editor::tests::read_aloud::a_reader_hears_the_editor_walks_it_and_presses";
const A_FRAME: Duration = Duration::from_millis(10);

impl Driven {
    fn goes_on_being_read(mut self) {
        let mut aloud = Aloud::open("The editor of ours").expect("a reader");
        let mut said = String::new();

        println!("begun");
        aloud.has_the_keyboard(true);

        loop {
            self.asked_aloud = aloud.is_asked_of_the_tree();

            if let Some(told) = self.frame(&[]).tells {
                aloud.tells_a_tree(told);
            }

            let now = format!(
                "chosen: {:?}, tool: {:?}",
                self.editor.bench.foremost, self.editor.bench.tool
            );

            if now != said {
                println!("{now}");
                said = now;
            }

            sleep(A_FRAME);
        }
    }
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
    let editor = person.starts(ITSELF);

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
