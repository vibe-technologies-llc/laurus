use std::{
    cell::RefCell,
    fs,
    path::{Path, PathBuf},
};

use laurus_fuzz::{Fuzzer, Scratch, Verdict};
use laurus_runtime::{Folders, PrefabFiles};
use laurus_scene::Scene;
use serde_json::{Value, json};

use super::{
    given::Given,
    hands::Hands,
    held::{Halt, Held},
    speaking::{SPOKEN, Speaking},
    tools::{TOOLS, Tool, looks_of},
    wire::{self, Line, Message, next_line, read},
};
use crate::log::Messages;

const LONGEST_LINE: usize = 512;
const NEEDS_A_DEVICE_TIME_OR_THE_DISK: [&str; 6] = [
    "capture",
    "play",
    "cook",
    "save_scene",
    "set_down",
    "show_as_nodes",
];
const YARD: &str = "yard.toml";
const TOOL: &str = "fn tool() { #{ name: \"Raise\", takes: [#{ name: \"by\", kind: \"number\", first: 1.0 }, #{ name: \"what\", kind: \"chosen\" }] } }\nfn runs(given) { for id in given.what { set_parts(id, #{ place: #{ at: read_part(id, \"place\").at + vec(0, given.by, 0) } }); } add(#{ id: free_id(\"mark\") }); }\n";
const STREET: &str = "laurus = \"scene\"\nversion = 1\n\n[sky]\nsun_height = 20.0\n\n[entities.post]\nname = \"Post\"\nplace.at = [1.0, 0.0, 0.0]\n\n[entities.lamp]\nparent = \"post\"\nplace.at = [0.0, 3.0, 0.0]\nlamp.lumens = 900.0\nscript = { file = \"lamp.rhai\", speed = 2.0 }\n";
const WORDS: [&str; 73] = [
    "\"run_tool\"",
    "\"tool\"",
    "\"given\"",
    "\"by\"",
    "\"Raise\"",
    "\"jsonrpc\":\"2.0\"",
    "\"id\"",
    "\"method\"",
    "\"params\"",
    "\"name\"",
    "\"arguments\"",
    "\"_meta\"",
    "\"scene\"",
    "\"yard.toml\"",
    "\"street.toml\"",
    "\"../street.toml\"",
    "\"nowhere.toml\"",
    "\"changes\"",
    "{\"do\":\"add\",\"id\":\"a\"}",
    "{\"do\":\"delete\",\"entities\":[\"post\"]}",
    "{\"do\":\"duplicate\",\"entities\":[\"post\"]}",
    "{\"do\":\"hang\",\"entities\":[\"post\"],\"under\":\"lamp\"}",
    "{\"do\":\"hang\",\"entities\":[\"lamp\"]}",
    "{\"do\":\"hang\",\"entities\":[\"lamp\"],\"after\":\"post\"}",
    "{\"do\":\"rename\",\"entities\":[\"post\"],\"id\":\"pole\"}",
    "{\"do\":\"place\",\"file\":\"yard.toml\",\"id\":\"b\"}",
    "{\"do\":\"place\",\"file\":\"street.toml\"}",
    "{\"do\":\"remove_part\",\"entities\":[\"lamp\"],\"part\":\"lamp\"}",
    "{\"do\":\"set\",\"parts\":{\"fog\":{}}}",
    "{\"do\":\"set\",\"entities\":[\"yard/tree\"],\"parts\":{\"place\":{\"scale\":2}}}",
    "{\"do\":\"take_back\",\"entities\":[\"b\"]}",
    "{\"do\":\"take_back\",\"entities\":[\"yard/tree\"],\"differences\":[\"place.scale\"]}",
    "{\"do\":\"write_in\",\"entities\":[\"yard\"]}",
    "{\"do\":\"part_from_prefab\",\"entities\":[\"yard\"]}",
    "\"differences\"",
    "\"do\"",
    "\"set\"",
    "\"entities\"",
    "\"parts\"",
    "\"part\"",
    "\"under\"",
    "\"file\"",
    "\"place\"",
    "\"lamp\"",
    "\"model\"",
    "\"script\"",
    "\"sky\"",
    "\"at\"",
    "\"bearing\"",
    "\"post\"",
    "\"yard/tree\"",
    "\"\"",
    "\"/\"",
    "\"a\\u0000\"",
    "\"\\ud800\"",
    "\"\u{e9}\"",
    "null",
    "true",
    "1e400",
    "-0.0",
    "1e300",
    "18446744073709551616",
    "[1,2,3]",
    "[[1,2,3]]",
    "[]",
    "{}",
    ",",
    ":",
    "\"text\"",
    "\"topic\"",
    "\"limit\"",
    "\"after\"",
    "\"whole_texts\"",
];

fn folders(scratch: &Scratch) -> Folders {
    Folders {
        sources: scratch.path("sources"),
        library: scratch.path("library"),
        settings: scratch.path("settings"),
        saves: scratch.path("saves"),
        upscalers: scratch.path("upscalers"),
        packs: scratch.path("packs"),
    }
}

fn a_project(scratch: &Scratch) -> PathBuf {
    let project = scratch.path("project");
    let write = |name: &str, text: &str| fs::write(project.join(name), text).expect("a file");

    fs::create_dir_all(&project).expect("a folder");
    write(
        "project.toml",
        "laurus = \"project\"\nversion = 1\n\nname = \"Orchard\"\nopens = \"street.toml\"\n",
    );
    write(
        YARD,
        "laurus = \"scene\"\nversion = 1\n\n[entities.tree]\nplace.at = [2.0, 0.0, 0.0]\n",
    );
    write("street.toml", STREET);
    write("lamp.rhai", "let speed = 1.0;\n");
    fs::create_dir_all(project.join("tests")).expect("a folder");
    write("tests/lamp.rhai", "fn holds() { claim(true); }\n");
    fs::create_dir_all(project.join("tools")).expect("a folder");
    write("tools/ring.rhai", TOOL);
    write(
        "sparks.toml",
        "laurus = \"effect\"\nversion = 1\n\n[nodes.sparks]\nis = \"emitter\"\nmotion = \"gone\"\n",
    );
    project
}

fn called(tool: &str, arguments: &Value) -> String {
    json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": {
            "name": tool,
            "arguments": arguments,
            "_meta": {
                "io.modelcontextprotocol/protocolVersion": SPOKEN,
                "io.modelcontextprotocol/clientCapabilities": {},
            },
        },
    })
    .to_string()
}

fn seeds() -> Vec<String> {
    let street = "street.toml";
    let changed = json!({ "scene": street, "changes": [
        { "do": "set", "parts": { "sky": { "sun_height": 40 } } },
        { "do": "set", "entities": ["lamp"], "parts": { "lamp": { "lumens": 5 }, "script": { "speed": null, "to": [1, 2, 3] } } },
        { "do": "add", "id": "stone", "name": "Stone", "under": "post", "parts": { "place": { "at": [1, 2, 3] } } },
        { "do": "place", "file": YARD, "id": "yard", "parts": { "place": { "bearing": 90 } } },
        { "do": "set", "entities": ["yard/tree"], "parts": { "place": { "scale": 3 } } },
        { "do": "take_back", "entities": ["yard/tree"], "differences": ["place.scale"] },
        { "do": "set", "entities": ["yard/tree"], "parts": { "place": { "scale": 2 } } },
        { "do": "duplicate", "entities": ["yard", "stone"] },
        { "do": "write_in", "entities": ["yard"] },
        { "do": "part_from_prefab", "entities": ["yard"] },
        { "do": "hang", "entities": ["stone"] },
        { "do": "hang", "entities": ["stone"], "before": "post" },
        { "do": "rename", "entities": ["post"], "id": "pole", "name": "Pole" },
        { "do": "remove_part", "entities": ["lamp"], "part": "lamp" },
        { "do": "delete", "entities": ["stone"] },
    ] });

    [
        ("read_project", json!({ "kind": "scene", "limit": 2 })),
        ("open_scene", json!({ "scene": street })),
        (
            "list_entities",
            json!({ "scene": street, "contains": "p", "under": "post", "part": "lamp", "after": "a" }),
        ),
        (
            "read_entities",
            json!({ "scene": street, "ids": ["lamp"], "whole_texts": true }),
        ),
        ("describe_parts", json!({ "parts": ["lamp", "place", "material"] })),
        ("describe_parts", json!({ "parts": ["effect_nodes"] })),
        (
            "show_effect",
            json!({ "file": "sparks.toml", "at_seconds": 0.5, "width": 64 }),
        ),
        ("change_scene", changed),
        (
            "change_scene",
            json!({ "scene": "street.toml", "changes": [
                { "do": "run_tool", "tool": "Raise", "given": { "by": 2.5 }, "entities": ["post", "lamp"] },
                { "do": "run_tool", "tool": "Raise" },
            ] }),
        ),
        ("check_script", json!({ "text": "fn begins() {}" })),
        ("check_script", json!({ "file": "lamp.rhai" })),
        ("check_project", json!({ "contains": "p", "limit": 5 })),
        ("check_project", json!({ "file": "lamp.rhai" })),
        ("run_tests", json!({ "name": "lamp" })),
        ("what_words_lack", json!({ "limit": 3 })),
        ("what_an_export_holds", json!({ "contains": "lamp" })),
        ("scripting_reference", json!({ "topic": "place" })),
    ]
    .iter()
    .map(|(tool, arguments)| called(tool, arguments))
    .collect()
}

fn is_written_and_read_back_the_same(held: &Held) {
    for open in held.all_open() {
        let document = &open.document;
        let text = document
            .prefabs()
            .copied(document.scene(), &held.registry)
            .expect("a scene that can be written");
        let again = Scene::read(&text, &held.registry).expect("a scene that can be read");

        assert_eq!(again.written(&held.registry), text);
    }
}

fn all_is_undone(held: &mut Held, project: &Path) {
    while held.takes_back_the_last_deed() {}

    for open in held.all_open() {
        let path = project.join(&open.scene);
        let written = PrefabFiles::beside(&path, &held.folders)
            .opened(&path, &held.registry)
            .expect("the scene as it was");

        assert_eq!(*open.document.scene(), written);
    }
}

#[test]
fn a_message_of_any_bytes_is_one_request_on_one_line_or_refused() {
    let seeds = seeds()
        .into_iter()
        .chain([
            "{\"jsonrpc\":\"2.0\",\"method\":\"notifications/cancelled\",\"params\":{\"requestId\":1}}\n\n".to_owned(),
            "{\"jsonrpc\":\"2.0\",\"id\":\"a\",\"method\":\"ping\"}\r\n{\"jsonrpc\":\"2.0\",\"id\":2,\"result\":{}}".to_owned(),
        ]);

    Fuzzer::of_text(
        seeds,
        WORDS
            .map(str::to_owned)
            .into_iter()
            .chain(["\n".to_owned()]),
    )
    .each(|bytes| {
        let mut from = bytes;
        let mut lines = 0;

        while let Some(line) = next_line(&mut from, LONGEST_LINE).expect("bytes in memory") {
            lines += 1;

            let Line::Whole(line) = line else {
                continue;
            };

            assert!(line.len() <= LONGEST_LINE);

            if let Ok(Message::Asks(request)) = read(&line) {
                let answer = wire::answer(&request.id, Value::Null);

                assert_eq!(answer["id"], request.id.written());
                assert!(!answer.to_string().contains('\n'));
            }
        }

        let ends = bytes.iter().filter(|byte| **byte == b'\n').count();
        let is_cut = bytes.last().is_some_and(|last| *last != b'\n');

        assert_eq!(lines, ends + usize::from(is_cut));

        Verdict::Taken
    });
}

#[test]
fn what_any_message_changes_can_be_written_read_back_and_undone() {
    let scratch = Scratch::made();
    let project = a_project(&scratch);

    let held = Held::over(&project, None, folders(&scratch), Messages::default())
        .expect("a project to work on");
    let project = held.project.folder.clone();
    let speaking = RefCell::new(Speaking::over(held));
    let words = WORDS
        .into_iter()
        .chain(TOOLS.iter().map(|tool| tool.name))
        .map(str::to_owned);

    Fuzzer::of_text(seeds(), words).texts(|text| {
        let speaking = &mut *speaking.borrow_mut();

        let request = match read(text.as_bytes()) {
            Ok(Message::Asks(request)) => request,
            Ok(_) => return Verdict::Taken,
            Err(broken) => return Verdict::refused_for(&broken.misread),
        };
        let needs_more = request
            .params
            .get("name")
            .and_then(Value::as_str)
            .is_some_and(|name| NEEDS_A_DEVICE_TIME_OR_THE_DISK.contains(&name));

        if needs_more {
            return Verdict::REFUSED;
        }

        speaking.held.closes_all();

        let answers = speaking.answers(&request, &Halt::default());

        assert!(!answers.is_empty());

        for answer in &answers {
            assert!(!answer.to_string().contains('\n'));
        }

        is_written_and_read_back_the_same(&speaking.held);
        all_is_undone(&mut speaking.held, &project);

        match &answers[0]["result"]["isError"] {
            Value::Bool(false) => Verdict::Taken,
            _ => Verdict::refused_for(&answers[0].to_string()),
        }
    });
}

const STEPS_PLAYED: u32 = 360;
const WORDS_OF_HANDS: [&str; 24] = [
    "\"hands\"",
    "\"looks\"",
    "\"at\"",
    "\"press\"",
    "\"stick\"",
    "\"push\"",
    "\"release\"",
    "\"button\"",
    "\"by\"",
    "\"for\"",
    "\"view\"",
    "\"from\"",
    "\"looking_at\"",
    "\"aspect\"",
    "\"walk\"",
    "[1,0]",
    "[1e7,-1e7]",
    "0",
    "6",
    "-1",
    "1e300",
    "null",
    "{}",
    ",",
];

#[test]
fn what_any_hands_or_looks_say_makes_a_tape_within_its_bounds_or_is_refused() {
    let seeds = [
        json!({ "scene": "a", "seconds": 6, "hands": [
            { "at": 0, "stick": "walk", "by": [0, 1], "for": 2 },
            { "at": 1.5, "press": "leap", "for": 0.1 },
            { "at": 1.5, "release": "leap" },
            { "at": 2, "push": "look", "by": [90, -10] },
            { "at": 3, "button": "go-on" },
        ] }),
        json!({ "scene": "a", "seconds": 6, "looks": [
            { "at": 0 },
            { "at": 6, "view": "eyes", "from": [1, 2, 3], "looking_at": [0, 0, 0] },
        ] }),
    ]
    .map(|seed| seed.to_string());
    let takes = Tool::named("play").expect("the tool").takes;

    Fuzzer::of_text(seeds, WORDS_OF_HANDS.map(str::to_owned)).texts(|text| {
        let Ok(Value::Object(arguments)) = serde_json::from_str(text) else {
            return Verdict::REFUSED;
        };
        let read = Given::to(takes, &arguments).and_then(|given| {
            let hands = Hands::read(&given.each("hands"), "hands", STEPS_PLAYED)?;
            let looks = looks_of(&given.each("looks"), "looks", STEPS_PLAYED)?;

            Ok((hands, looks))
        });

        match read {
            Ok((hands, looks)) => {
                assert!(hands.tape.moments.keys().all(|step| *step < STEPS_PLAYED));
                assert!(hands.tape.moments.values().all(|moment| {
                    moment
                        .holds
                        .values()
                        .chain(moment.pushes.values())
                        .flatten()
                        .all(|by| by.is_finite())
                }));
                assert!(looks.iter().all(|look| look.step <= STEPS_PLAYED));

                Verdict::Taken
            }

            Err(refusal) => Verdict::refused_for(&refusal.to_string()),
        }
    });
}
