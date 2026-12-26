use std::fs;

use laurus_fuzz::{Fuzzer, Scratch, Verdict};

use super::{Uses, tests::folders_with};
use crate::speech::tables::WordTables;

const NAMING: &str = r#"laurus = "scene"
version = 1

[entities.first]
model.file = "text.gltf"
model.wears = "seat: text.toml"
script.file = "text.rhai"
sound.file = "text.ogg"
sprite.picture = "text.png"
words.key = "mill.title"

[entities.second]
from = "text.toml"

[entities."second/wheel"]
gaze.at = "first"
"#;
const SCENE: &str = r#"laurus = "scene"
version = 1

[sky]
picture = "noon.hdr"

[entities.wheel]
model.file = "text.gltf"
model.wears = '''
text.toml
rim: gone.toml
'''
motion.clip = "walk"

[entities.door]
from = "naming.toml"
gaze.at = "wheel"

[entities.lane]
lane = { sets = "picture.file", keys = "0 \"a.png\"" }
"#;
const MATERIAL: &str = r#"laurus = "material"
version = 1
after = "text.toml"
code = "text.slang"
colour_picture = "text.png"
"#;
const WORDS_OF_A_TABLE: &str = r#"laurus = "words"
version = 1

[mill]
title = "The mill"
"#;
const SCRIPT: &str = r#"use "text.rhai";

fn starts() {
    play("a.ogg", me.place.at, 60.0);
    go_to("naming.toml");
    me.model.file = "text.gltf";
    let rows = table_of("text.toml");
}
"#;
const MODEL: &str = r#"{"asset":{"version":"2.0"},"images":[{"uri":"text.png"},{"uri":"../a.png"}],"animations":[{"name":"walk","channels":[],"samplers":[]}]}"#;
const SURFACE: &str = "import laurus;\n#include \"text.slang\"\n";

const A_TABLE: &str = r#"model.file = "text.gltf"
next = "text.toml"
hum = "a.ogg"
"#;
const A_MADE_CLIP: &str = r#"laurus = "clip"
version = 1
from = { clip = "walk" }
travels = "hips"

[joints.tail]
turn = "0 0 0 0"
"#;

const RULES: &str = r#"laurus = "brought"
version = 1

[[files]]
named = "*.ogg"
mono = true
silence_under = -60.0

[[files]]
named = "**/text.png"
most_across = 8
loops_over = 90
"#;

const WRITTEN_WORDS: &str = r#"laurus = "scene"
version = 1

[entities.title]
panel = {}
words.says = "The mill"

[entities.lever]
words = { says = "Pull {choose}", size = 30.0 }
"#;

const NAMES: [&str; 10] = [
    "brought.toml",
    "text.clips/nods.toml",
    "text.toml",
    "text.rhai",
    "text.slang",
    "text.gltf",
    "text.ogg",
    "text.png",
    "words/en.toml",
    "pack.toml",
];
const WORDS: [&str; 35] = [
    "[[files]]",
    "named",
    "most_across",
    "turns_green",
    "as_numbers",
    "packs",
    "scale",
    "turned",
    "leaves_out",
    "clips_a_second",
    "\"**\"",
    "laurus",
    "version",
    "\"scene\"",
    "\"material\"",
    "\"words\"",
    "\"effect\"",
    "entities",
    "[entities.a]",
    "[entities.\"door/first\"]",
    "from",
    "\"naming.toml\"",
    "\"text.toml\"",
    "'''",
    "\"\"\"",
    "\n",
    "\\n",
    "//",
    "import",
    "play(",
    "file",
    "wears",
    "{}",
    "[]",
    "1",
];

#[test]
fn a_folder_of_files_of_any_text_is_checked_and_told_the_same_each_time() {
    let scratch = Scratch::made();
    let folder = scratch.path("made");

    fs::create_dir_all(folder.join("words")).expect("a folder");
    fs::create_dir_all(folder.join("text.clips")).expect("a folder");
    fs::write(folder.join("naming.toml"), NAMING).expect("a scene");

    let seeds = [
        SCENE,
        MATERIAL,
        WORDS_OF_A_TABLE,
        SCRIPT,
        MODEL,
        SURFACE,
        NAMING,
        A_TABLE,
        A_MADE_CLIP,
        RULES,
        WRITTEN_WORDS,
    ];

    Fuzzer::of_text(seeds, WORDS).texts(|text| {
        for name in NAMES {
            fs::write(folder.join(name), text).expect("a file");
        }

        let told = || {
            let uses = Uses::of(&folder, &folders_with(scratch.folder())).expect("what uses what");

            for found in &uses.found {
                let lines = if found.at.file == "naming.toml" {
                    NAMING.lines().count()
                } else {
                    text.split('\n').count()
                };

                assert!(
                    found.at.line.is_none_or(|line| (1..=lines).contains(&line)),
                    "{found}"
                );
                assert!(!found.to_string().contains(char::is_control), "{found:?}");
            }

            uses.found
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
        };

        assert_eq!(told(), told());

        if let Ok(tables) = WordTables::of(&folder) {
            tables.looked_through().ok();
        }

        if WordTables::gathered(&folder, &folder).is_ok() {
            let again = WordTables::gathered(&folder, &folder).expect("what was written is read");

            assert!(again.moved.is_empty(), "{:?}", again.moved);
        }

        Verdict::Taken
    });
}
