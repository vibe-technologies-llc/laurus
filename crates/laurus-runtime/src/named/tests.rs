use laurus_scene::{Kind, Material, Part as _, Parts};

use super::{
    NamedAs, Spelt, files_named_in, names_a_file,
    scripts::{How, InAScript, VERBS_OF_FILES, named_in_a_script},
};
use crate::game::Game;

fn parts(text: &str) -> Parts {
    toml::from_str(text).expect("parts")
}

fn files_in(text: &str) -> Vec<String> {
    files_named_in(&parts(text))
        .map(|named| named.file)
        .collect()
}

fn surely_named(script: &str) -> Vec<String> {
    named_in_a_script(script)
        .into_iter()
        .filter(|named| named.how == How::ToBeThere)
        .map(|named| named.text)
        .collect()
}

#[test]
fn every_field_that_names_a_file_is_one_a_part_has() {
    let game = Game::default();

    for of in super::FIELDS {
        let fields = if of.part == Material::NAME {
            Material::FIELDS
        } else {
            game.registry()
                .part(of.part)
                .unwrap_or_else(|| panic!("{} is a part", of.part))
                .fields
        };

        assert!(
            fields
                .iter()
                .any(|field| field.name == of.field
                    && matches!(field.kind, Kind::Text | Kind::Files)),
            "{}.{}",
            of.part,
            of.field
        );
    }
}

#[test]
fn every_field_that_says_it_holds_a_file_or_a_picture_is_known_to_name_one() {
    const SAY_IT_OTHERWISE: [(&str, &str); 1] = [("panel", "called")];

    let game = Game::default();
    let says_so = |says: &str| {
        let says = says.to_lowercase();

        ["file", "picture"].iter().any(|word| {
            [
                format!("the {word} "),
                format!("the {word}."),
                format!("a {word} "),
                format!("'s {word}"),
                format!("the {word};"),
            ]
            .iter()
            .any(|said| says.contains(said.as_str()))
        })
    };

    let not_known: Vec<String> = game
        .registry()
        .parts()
        .flat_map(|part| part.fields.iter().map(|field| (part.name, field)))
        .filter(|(_, field)| matches!(field.kind, Kind::Text | Kind::Files) && says_so(field.says))
        .filter(|(part, field)| {
            names_a_file(part, field.name).is_none()
                && !SAY_IT_OTHERWISE.contains(&(*part, field.name))
        })
        .map(|(part, field)| format!("{part}.{}", field.name))
        .collect();

    assert!(not_known.is_empty(), "{not_known:?}");
}

#[test]
fn a_field_says_what_it_takes_and_how_its_files_are_spelt() {
    let sound = names_a_file("sound", "file").expect("a field of a file");
    let wears = names_a_file("model", "wears").expect("a field of files");

    assert_eq!(
        (sound.takes, sound.spelt),
        (NamedAs::Sound, Spelt::OneALine)
    );
    assert_eq!(
        (wears.takes, wears.spelt),
        (NamedAs::Material, Spelt::BySlot)
    );
    assert_eq!(names_a_file("model", "variant"), None);

    assert_eq!(sound.files_in("a.ogg\nb.ogg"), ["a.ogg", "b.ogg"]);
    assert_eq!(wears.files_in("oak.toml\nseat: hide.toml").len(), 2);
}

#[test]
fn a_picture_beside_a_save_is_no_file_of_the_game() {
    assert!(files_in("picture.file = 'save:first'").is_empty());
    assert_eq!(files_in("picture.file = 'crest.png'"), ["crest.png"]);
}

#[test]
fn a_lane_names_the_files_in_its_keys_only_where_what_it_sets_takes_one() {
    let sets_a_file =
        "[lane]\nsets = 'picture.file'\nkeys = '''\n0 \"a.png\" hold\n2 \"b.png\" hold\n'''";
    let sets_words = "lane = { sets = 'words.says', keys = '0 \"a.png\" hold' }";

    assert_eq!(files_in(sets_a_file), ["a.png", "b.png"]);
    assert!(files_in(sets_words).is_empty());
}

#[test]
fn a_script_surely_names_what_it_uses_sets_plays_brings_and_goes_to() {
    let script = r#"
use "tools.rhai";

fn starts() {
    me.sound.file = "one.ogg\ntwo.ogg";
    make(#{ model: #{ file: "crate.glb" } });
    play("knock.ogg", me.place.at, 60.0);
    bring("prefabs/lamp.toml", me.place.at);
    make_ready("after.toml");
    go_to("next.toml");
}
"#;

    assert_eq!(
        surely_named(script),
        [
            "tools.rhai",
            "one.ogg",
            "two.ogg",
            "crate.glb",
            "knock.ogg",
            "prefabs/lamp.toml",
            "after.toml",
            "next.toml"
        ]
    );
}

#[test]
fn a_script_does_not_surely_name_what_it_puts_together_compares_or_only_remarks_on() {
    let script = r#"
// go_to("remarked.toml");
/* play("also.ogg", 0, 0) */
fn play(sound) {}

fn starts() {
    play("own.ogg");
    go_to("scenes/" + place + ".toml");
    go_to("far-" + "end.toml");
    me.sound.file = "sounds/" + word + "-low.ogg";
    me.model.file = `models/${word}.glb`;
    if me.sound.file == "one.ogg" {}
    let ending = "-high.ogg";
    me.tells("told.toml");
    print("printed.toml");
    book.play("page.ogg");
}
"#;

    assert!(
        surely_named(script).is_empty(),
        "{:?}",
        surely_named(script)
    );
}

#[test]
fn what_a_script_quotes_is_told_with_its_line_and_what_it_remarks_on_is_not_told() {
    let script = "// \"a.ogg\"\nlet held = [\"b.ogg\",\n\"c.ogg\"];\n";
    let quoted = |text: &str, line| InAScript {
        text: text.to_owned(),
        line,
        how: How::AsAnyText,
    };

    assert_eq!(
        named_in_a_script(script),
        [quoted("b.ogg", 2), quoted("c.ogg", 3)]
    );
}

#[test]
fn every_verb_that_takes_a_file_takes_it_first_as_a_text() {
    use laurus_script::Takes;

    let game = Game::default();

    for named in VERBS_OF_FILES {
        let takes_a_text_first = game
            .scripting()
            .verbs_named(named)
            .any(|verb| matches!(verb.takes.first(), Some((_, Takes::Text))));

        assert!(takes_a_text_first, "{named}");
    }
}
