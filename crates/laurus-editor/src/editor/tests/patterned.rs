use std::fs;

use laurus_platform::Key;
use laurus_scene::{Lamp, Spot};

use super::{Driven, id};
use crate::{files::Kind, timing::fields_to_key};

const SCENE: &str = "laurus = \"scene\"
version = 1

[entities.beam]
place.at = [0.0, 3.0, 0.0]
lamp = { lumens = 900.0, profile = \"narrow.ies\" }
spot = { outer = 30.0, picture = \"bars.png\" }
";
const EVERY_WAY_ALIKE: &str = "TILT=NONE\n1 1 1 2 1 1 2 0 0 0\n1 1 1\n0 180\n0\n5 5\n";

#[test]
fn the_files_of_what_a_lamp_throws_are_set_in_the_inspector_and_may_be_led_by_a_lane() {
    let Some(mut driven) = Driven::with("patterned", |folder| {
        fs::write(folder.join("scene.toml"), SCENE).expect("a scene");

        for named in ["narrow.ies", "wide.ies"] {
            fs::write(folder.join(named), EVERY_WAY_ALIKE).expect("a profile");
        }
    }) else {
        return;
    };

    driven.stage.wait_for_what_is_coming();
    driven.editor.choose("beam").expect("it is there");
    driven.frame(&[]);
    driven.writes_over("narrow.ies", "wide.ies");
    driven.press(Key::Tab);
    driven.writes_over("bars.png", "leaves.png");
    driven.press(Key::Tab);
    driven.frame(&[]);

    let beam = &driven.document().scene().entities[&id("beam")];
    let thrown = [
        beam.part::<Lamp>().expect("a lamp").profile,
        beam.part::<Spot>().expect("a spot").picture,
    ];
    let led = fields_to_key(driven.document(), &beam.parts);
    let profiles: Vec<&str> = driven
        .editor
        .bench
        .files
        .of(Kind::Profile)
        .map(|found| found.file.as_str())
        .collect();

    assert_eq!(thrown, ["wide.ies", "leaves.png"]);
    assert_eq!(profiles, ["narrow.ies", "wide.ies"]);

    for (part, field) in [("lamp", "profile"), ("spot", "picture")] {
        assert!(
            led.iter()
                .any(|(led, fields)| led == part && fields.contains(&field)),
            "{led:?}"
        );
    }
}
