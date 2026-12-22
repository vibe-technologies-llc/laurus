use laurus_scene::Value;

use super::{Driven, id};

const TWO_THAT_WEAR: &str = "laurus = \"scene\"
version = 1

[entities.plain]
style = {}
panel = { high = 60.0, opacity = 1.0 }

[entities.look]
style.rests_on = \"plain\"
panel.wide = 200.0

[entities.first]
wears.style = \"look\"
panel.stands = \"top-left\"

[entities.second]
wears.style = \"look\"
panel = { stands = \"bottom-right\", wide = 300.0 }

[entities.third]
wears.style = \"nowhere\"
panel.stands = \"top\"

[entities.view]
place.at = [0.0, 1.0, 6.0]
view = {}
";

impl Driven {
    fn chooses_the_wearer(&mut self, word: &str) {
        self.editor.bench.choose(&id(word), false);
        self.frame(&[]);
        self.frame(&[]);
    }

    fn says_of_its_panel(&self, word: &str) -> Vec<&str> {
        let panel = &self.document().scene().entities[&id(word)].parts["panel"];

        panel.keys().map(String::as_str).collect()
    }

    fn sizes(&self) -> [[f32; 2]; 2] {
        ["first", "second"].map(|word| {
            let there = self.stage.panel_of(&id(word)).expect("it is laid out");

            there.size
        })
    }
}

#[test]
fn a_field_a_style_gives_is_shown_as_the_styles_and_one_said_here_is_left_to_it_by_a_button() {
    let Some(mut driven) = Driven::with_a_scene("worn-fields", TWO_THAT_WEAR) else {
        return;
    };

    driven.chooses_the_wearer("first");

    let said = driven.said();

    assert!(said.contains(&"wide from look"), "{said:?}");
    assert!(said.contains(&"high from plain"));
    assert!(!said.contains(&"stands from look"));
    assert!(!said.iter().any(|said| said.starts_with("Leave ")));

    driven.click_on("wide from look");

    assert_eq!(driven.editor.bench.foremost, Some(id("look")));

    driven.chooses_the_wearer("second");

    let [[wide, _], [wider, _]] = driven.sizes();

    assert!((wider - wide * 1.5).abs() < 1.0, "{wide} {wider}");

    driven.click_on("Leave wide to look");
    driven.frame(&[]);

    assert_eq!(driven.says_of_its_panel("second"), ["stands"]);
    assert_eq!(driven.sizes()[0], driven.sizes()[1]);
    assert!(driven.said().contains(&"wide from look"));

    driven.chooses_the_wearer("third");
    driven.click_on("Panel");
    driven.settles();

    assert!(
        driven
            .said()
            .contains(&"nowhere, which is not there. It is shown as written.")
    );
}

#[test]
fn a_style_changed_in_the_editor_changes_every_wearer_and_nothing_of_them_is_written() {
    let Some(mut driven) = Driven::with_a_scene("worn-changes", TWO_THAT_WEAR) else {
        return;
    };

    let before = driven.sizes();
    let document = driven.editor.bench.document.as_mut().expect("a document");

    document.set(
        &[id("plain")].into(),
        "panel",
        "high",
        &Value::Number(120.0),
        None,
    );

    for _ in 0..3 {
        driven.frame(&[]);
    }

    for (now, before) in driven.sizes().into_iter().zip(before) {
        assert_eq!(now[0], before[0]);
        assert!((now[1] - before[1] * 2.0).abs() < 1.0, "{now:?} {before:?}");
    }

    let written = driven.document().put_into_text()().expect("it is written");

    assert!(written.contains("\n[entities.first]\npanel = { stands = \"top-left\" }\n"));
    assert!(written.contains("\n[entities.plain]\npanel = { high = 120.0, opacity = 1.0 }\n"));
}
