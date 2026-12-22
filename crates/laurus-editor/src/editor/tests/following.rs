use std::{fs, time::Duration};

use glam::DVec3;
use laurus_platform::Key;
use laurus_runtime::{Game, Stage};
use laurus_scene::Id;

use super::{A_PROJECT, Driven, FRAME, SCENE, id, started_again};
use crate::{
    bench::Ask,
    dialog::{Answer, Dialog, LEAVES_ELSEWHERE, RENAMES_ELSEWHERE},
};

const A_ROOM: &str = "laurus = \"scene\"
version = 1

[entities.first]
from = \"scene.toml\"

[entities.\"first/lamp\"]
lamp = { lumens = 40.0 }
";
const A_SAVE: &str = "laurus = \"save\"
version = 1
scene = \"scene.toml\"
watches = \"lamp\"

[changes]
";

impl Driven {
    fn text(&self, file: &str) -> String {
        fs::read_to_string(self.folder.join(file)).expect("a file")
    }

    fn calls(&mut self, from: &str, to: &str) {
        self.editor.choose(from).expect("it is there");
        self.frame(&[]);
        self.writes_over(from, to);
        self.press(Key::Enter);
    }
}

fn a_room(named: &str) -> Option<Driven> {
    Driven::with(named, |folder| {
        let saves = folder.join("saves/Lifts");

        fs::create_dir_all(&saves).expect("a folder");
        fs::write(folder.join("scene.toml"), SCENE).expect("a scene");
        fs::write(folder.join("project.toml"), A_PROJECT).expect("a project");
        fs::write(folder.join("room.toml"), A_ROOM).expect("a scene");
        fs::write(saves.join("slot-1.toml"), A_SAVE).expect("a save");
    })
}

#[test]
fn a_scene_saved_with_an_id_that_changed_says_who_else_says_it_and_renames_it_there_once_asked() {
    let Some(mut driven) = a_room("followed-elsewhere") else {
        return;
    };

    driven.calls("lamp", "lantern");
    driven.press_with_control(Key::KeyS);
    driven.frame(&[]);

    assert!(driven.text("scene.toml").contains("[entities.lantern]"));
    assert_eq!(driven.text("room.toml"), A_ROOM);
    assert!(
        driven
            .finds("Rename lamp to lantern elsewhere too?")
            .is_some(),
        "{:?}",
        driven.said()
    );
    assert!(driven.finds("room.toml").is_some());
    assert!(
        driven.finds("Saved game slot-1").is_some(),
        "{:?}",
        driven.said()
    );

    driven.click_on(RENAMES_ELSEWHERE);

    assert!(driven.editor.dialog.is_none());
    assert_eq!(
        driven.text("room.toml"),
        A_ROOM.replace("first/lamp", "first/lantern")
    );
    assert!(
        driven
            .text("saves/Lifts/slot-1.toml")
            .contains("watches = \"lantern\"")
    );
    assert!(driven.was_told("Renamed in room.toml, slot-1 too"));

    driven.calls("other", "another");
    driven.press_with_control(Key::KeyS);
    driven.frame(&[]);

    assert!(driven.editor.dialog.is_none());
}

#[test]
fn what_waited_for_the_save_waits_for_the_answer_and_what_is_left_is_not_written() {
    let Some(mut driven) = a_room("left-elsewhere") else {
        return;
    };

    driven.calls("lamp", "lantern");
    driven.editor.answered(Answer::SaveThen(Ask::Leave));
    driven.frame(&[]);

    assert!(!driven.editor.leaves());
    assert!(matches!(
        driven.editor.dialog,
        Some(Dialog::NamedElsewhere { .. })
    ));

    driven.frame(&[]);
    driven.click_on(LEAVES_ELSEWHERE);
    driven.frame(&[]);

    assert!(driven.editor.leaves());
    assert_eq!(driven.text("room.toml"), A_ROOM);
}

#[test]
fn an_id_that_changed_before_the_editor_stopped_is_still_followed_once_the_work_is_taken_up() {
    let Some(mut driven) = a_room("taken-up-elsewhere") else {
        return;
    };

    driven.calls("lamp", "lantern");
    driven.passes = Duration::from_secs(11);
    driven.frame(&[]);
    driven.passes = FRAME;
    started_again(&mut driven);

    let Some(Dialog::Left(left)) = driven.editor.dialog.take() else {
        panic!("nothing is offered");
    };
    let called: [Id; 2] = ["lamp", "lantern"].map(id);

    assert_eq!(left.kept.called, [called]);

    driven.editor.answered(Answer::TakesUp(left.kept));
    driven.frame(&[]);
    driven.press_with_control(Key::KeyS);
    driven.frame(&[]);
    driven.click_on(RENAMES_ELSEWHERE);

    assert!(driven.text("room.toml").contains("first/lantern"));
}

#[test]
fn a_game_saved_before_an_id_changed_goes_on_with_what_it_did_to_the_one_called_so() {
    const WITH_A_HAND: &str = "
[entities.hand]
script.file = \"hand.rhai\"
";
    const A_HAND: &str = "let carried = ();

fn begins() {
    carried = find(\"first/lamp\");
    carried.place.at = vec(7, 0, 0);
}
";

    let Some(mut driven) = a_room("gone-on-elsewhere") else {
        return;
    };
    let room = driven.folder.join("room.toml");
    let folders = driven.editor.bench.folders.clone();
    let slot = id("carried");

    fs::write(&room, format!("{A_ROOM}{WITH_A_HAND}")).expect("a scene");
    fs::write(driven.folder.join("hand.rhai"), A_HAND).expect("a script");

    let mut played =
        Stage::open(&driven.gpu, &room, &folders, Game::default()).expect("the game begins");

    played.advance(FRAME);
    played.advance(FRAME);
    played.save(&slot, None).expect("it is being saved");
    played.wait_for_its_saves().expect("it is saved");

    driven.calls("lamp", "lantern");
    driven.press_with_control(Key::KeyS);
    driven.frame(&[]);
    driven.click_on(RENAMES_ELSEWHERE);

    let save = driven.text("saves/Lifts/carried.toml");
    let mut goes_on =
        Stage::open(&driven.gpu, &room, &folders, Game::default()).expect("the game begins");

    goes_on.load(&slot, Game::default()).expect("it goes on");

    let stands = |word: &str| goes_on.standing_of(&id(word)).map(|stands| stands.at);

    assert_eq!(stands("first/lamp"), None);
    assert_eq!(stands("first/lantern"), Some(DVec3::new(7.0, 0.0, 0.0)));
    assert!(save.contains("first/lantern"), "{save}");
    assert!(!save.contains("lamp\""), "{save}");
}
