use std::fs;

use laurus_fuzz::{Fuzzer, Verdict};
use laurus_scene::{Id, Scene};

use super::tests::{STREET, TOWN, Village, id};
use crate::document::called_anew;

const WORDS: [&str; 26] = [
    "laurus",
    "version",
    "\"scene\"",
    "scene",
    "from",
    "gone",
    "parent",
    "entities",
    "entities.first",
    "entities.\"first/lamp\"",
    "entities.\"first/lantern\"",
    "\"street/first/lamp\"",
    "\"street.toml\"",
    "\"hut.toml\"",
    "\"town.toml\"",
    "\"lamp\"",
    "\"lantern\"",
    "\"first/lamp\"",
    "gaze.at",
    "script",
    "entity",
    "[]",
    "{}",
    "1",
    "true",
    "nan",
];

#[test]
fn an_id_followed_into_any_scene_leaves_it_as_it_was_but_for_it_or_untouched() {
    let village = Village::of("fuzzed", &[("street.toml", STREET), ("town.toml", TOWN)]);
    let street = village.folder.join("street.toml");
    let [from, to] = ["lamp", "lantern"].map(id);

    let mut document = village.hut();

    document.calls(&from, &to);

    let anew = |before: &Scene, id: &Id| {
        let deepest_first = before.entities.iter().rev();
        let huts = deepest_first.filter(|(_, written)| {
            written
                .from
                .as_ref()
                .is_some_and(|file| file.ends_with("hut.toml"))
        });

        huts.fold(id.clone(), |id, (outer, _)| {
            let [from, to] = [&from, &to].map(|id| id.within(outer).expect("an id"));

            called_anew(&id, [&from, &to]).unwrap_or(id)
        })
    };

    let hut = fs::read_to_string(village.folder.join("hut.toml")).expect("the hut");

    Fuzzer::of_text([STREET], WORDS).texts(|text| {
        fs::write(&street, text).expect("a scene");

        let before = village.looked_into("street.toml");
        let following = village.following(&document);
        let of_the_street = following
            .follows
            .iter()
            .find(|follows| follows.named == "street.toml");

        if let Some(follows) = of_the_street {
            saves_the_hut(&village, &hut);
            follows.is_written().expect("it is written");

            let after = village.looked_into("street.toml").expect("a scene still");
            let before = before.as_ref().expect("what is followed was read");

            assert_eq!(
                after.entities.len(),
                before.entities.len(),
                "{}",
                follows.becomes
            );

            for id in before.entities.keys() {
                assert!(after.entities.contains_key(&anew(before, id)), "{id}");
            }

            fs::write(village.folder.join("hut.toml"), &hut).expect("the hut as it was");
        }

        if following.left.is_empty() {
            Verdict::Taken
        } else {
            Verdict::refused_for(&following.left)
        }
    });
}

fn saves_the_hut(village: &Village, hut: &str) {
    let renamed = hut
        .replace("[entities.lamp]", "[entities.lantern]")
        .replace("gaze.at = \"lamp\"", "gaze.at = \"lantern\"");

    fs::write(village.folder.join("hut.toml"), renamed).expect("the hut, renamed");
}
