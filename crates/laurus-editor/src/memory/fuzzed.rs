use std::{collections::BTreeSet, fs};

use laurus_fuzz::{Fuzzer, Scratch, Verdict};
use laurus_runtime::settings::{Page, QUALITY, RATE, SPEED};

use super::{
    FILE, MOST_OPENED, MOST_STOOD, Memory,
    places::{LONGEST_A_PLACE_NAME, MOST_PLACES, MOST_SCENES_WITH_PLACES, PLACE_KEYS},
};
use crate::{
    handles::{DEGREES_OFFERED, METRES_OFFERED, SCALES_OFFERED},
    scripts::marks::MOST_KEPT,
    views::MOST_VIEWS,
};

const REMEMBERED: &str = r#"laurus = "editor"
version = 1
quality = "Balanced"
frames_a_second = 90
sensitivity = 1.25
invert_y = true
scale = "125%"
restore_camera = false
show_metrics = true
preview_volume = 0.5
mute_preview = false
select_key = "Q"
move_key = "W"
turn_key = "E"
scale_key = "R"
shape_key = "A"
opened = ["/somewhere/first.toml", "/somewhere/second.toml"]
unknown = { kept = [1, 2.5, "three"] }

[[stood]]
scene = "/somewhere/first.toml"
at = [1.5, -2.0, 3.0]
toward = [0.0, 0.0, 1.0]

[[stood]]
scene = "/somewhere/second.toml"
at = [100000.0, 0.0, -100000.0]
toward = [0.6, 0.0, 0.8]

[panes]
shares = [0.5, 2.0, 0.5]

[[panes.across]]
tabs = ["parts"]
front = 0

[[panes.across]]
down = ["view", { tabs = ["files", "messages", "costs", "graph"], front = 1 }]
shares = [1.5, 0.5]

[[panes.across]]
tabs = ["entities"]
front = 0
"#;
const REMEMBERED_WITH_WHEN: &str = r#"laurus = "editor"
version = 2

[[opened]]
path = "/somewhere/walk"
at = 1766300000

[[opened]]
path = "/somewhere/first.toml"

[[opened]]
path = "/somewhere/far"
at = -4
"#;
const REMEMBERED_WITH_SCRIPTS_IN_TABS: &str = r#"laurus = "editor"
version = 2

[panes]
shares = [1.5, 0.5]

[[panes.down]]
tabs = ["view", { tabs = ["scripts", "costs", "view"], front = 2 }, "scripts"]
front = 2

[[panes.down]]
tabs = ["files", "messages"]
front = 1
"#;
const REMEMBERED_BY_WORKSPACE: &str = r#"laurus = "editor"
version = 4
workspace = "measure"

[workspaces.build]
tabs = ["view", "files"]
front = 1

[workspaces.animate]
tabs = ["view", { tabs = ["motion", 4] }]

[workspaces.measure]
down = ["view", "costs"]
shares = [1.0, 1.0]

[workspaces.unknown]
front = "no"
"#;
const REMEMBERED_WITH_VIEWS: &str = r#"laurus = "editor"
version = 5

[views.build]
split = "four"
worked_in = 2

[views.animate]
split = "nine"
worked_in = -1

[[stood]]
scene = "/somewhere/first.toml"
at = [1.5, -2.0, 3.0]
toward = [0.0, 0.0, 1.0]
views = [
    { view = 1, at = [0.0, 1.0, 2.0], toward = [0.0, -1.0, 0.0], from = "above", high = 12.5 },
    { view = 9, at = [0.0, 1.0, 2.0], toward = [0.0, -1.0, 0.0] },
    { view = 2, at = [0.0, nan, 2.0], toward = [0.0, 0.0, -1.0], high = inf },
]
"#;
const REMEMBERED_WITH_SNAPS: &str = r#"laurus = "editor"
version = 5

[snaps]
metres = 0.5
degrees = 45.0
scale = 0.05
"#;
const REMEMBERED_WITH_MARKS: &str = r#"laurus = "editor"
version = 5

[[marks]]
path = "/somewhere/scripts/cart.rhai"
line = 4
only_if = "me.id == \"cart\""

[[marks]]
path = "relative.rhai"
line = 4

[[marks]]
path = "/somewhere/scripts/cart.rhai"
line = 0
"#;
const REMEMBERED_WITH_PLACES: &str = r#"laurus = "editor"
version = 7

[[places]]
scene = "/somewhere/first.toml"

[[places.kept]]
name = "door"
key = 1
at = [1.5, -2.0, 3.0]
toward = [0.0, 0.0, 1.0]
metres = 4.5

[[places.kept]]
name = "door"
key = 1
at = [0.0, 1.0, 2.0]
toward = [0.0, -1.0, 0.0]
from = "above"
high = 12.5

[[places.kept]]
name = "roof"
key = 12
at = [0.0, nan, 2.0]
toward = [0.0, 0.0, -1.0]

[[places]]
scene = "relative.toml"
"#;
const MEANT_TO_BE_DROPPED: &str = r#"laurus = "editor"
version = 1
opened = ["relative.toml", 4, "/somewhere/kept.toml"]

[[stood]]
scene = "/somewhere/nan.toml"
at = [nan, 0.0, 0.0]
toward = [0.0, 0.0, 1.0]

[[stood]]
scene = "/somewhere/inf.toml"
at = [0.0, 0.0, 0.0]
toward = [inf, 0.0, 0.0]

[[stood]]
scene = "/somewhere/none.toml"
at = [0.0, 0.0, 0.0]
toward = [0.0, 0.0, 0.0]

[[stood]]
scene = "relative.toml"
at = [0.0, 0.0, 0.0]
toward = [0.0, 0.0, 1.0]
"#;
const WORDS: [&str; 68] = [
    "[[places]]",
    "[[places.kept]]",
    "kept",
    "name",
    "key",
    "metres",
    "[snaps]",
    "metres",
    "degrees",
    "0.25",
    "[[marks]]",
    "line",
    "only_if",
    "\"\"",
    "views",
    "[views.build]",
    "split",
    "\"four\"",
    "worked_in",
    "view",
    "from",
    "high",
    "workspace",
    "workspaces",
    "[workspaces.build]",
    "\"animate\"",
    "laurus",
    "version",
    "\"editor\"",
    "quality",
    "frames_a_second",
    "\"display\"",
    "sensitivity",
    "invert_y",
    "scale",
    "\"85%\"",
    "\"150%\"",
    "restore_camera",
    "show_metrics",
    "preview_volume",
    "mute_preview",
    "select_key",
    "move_key",
    "\"Z\"",
    "opened",
    "[[opened]]",
    "path",
    "\"/somewhere/walk\"",
    "18446744073709551615",
    "stood",
    "[[stood]]",
    "scene",
    "at",
    "toward",
    "panes",
    "tabs",
    "across",
    "down",
    "shares",
    "front",
    "\"view\"",
    "\"scripts\"",
    "\"/somewhere/else.toml\"",
    "[0.0, 0.0, 0.0]",
    "[1e308, 1e308, 1e308]",
    "[1.0, nan, 1.0]",
    "[0.0, inf, 1.0]",
    "nan",
];

fn is_sound(memory: &Memory) -> bool {
    let preview = memory.preview();
    let is_unit = |toward: glam::Vec3| (toward.length() - 1.0).abs() < 1e-3;

    memory.opened().len() <= MOST_OPENED
        && memory.opened().iter().all(|visit| visit.path.is_absolute())
        && memory.stood.len() <= MOST_STOOD
        && memory
            .stood
            .iter()
            .all(|stood| stood.scene.is_absolute() && stood.at.is_finite() && is_unit(stood.toward))
        && memory
            .stood
            .iter()
            .flat_map(|stood| &stood.views)
            .all(|eyed| {
                eyed.view < MOST_VIEWS
                    && eyed.at.is_finite()
                    && is_unit(eyed.toward)
                    && eyed.high.is_none_or(|high| high.is_finite() && high > 0.0)
            })
        && memory.places.len() <= MOST_SCENES_WITH_PLACES
        && memory.places.iter().all(|of| {
            let keys: Vec<u8> = of
                .vantages
                .iter()
                .filter_map(|vantage| vantage.key)
                .collect();

            of.scene.is_absolute()
                && !of.vantages.is_empty()
                && of.vantages.len() <= MOST_PLACES
                && keys.iter().all(|key| (1..=PLACE_KEYS).contains(key))
                && keys.len() == keys.iter().collect::<BTreeSet<_>>().len()
                && of.vantages.iter().all(|vantage| {
                    !vantage.name.is_empty()
                        && vantage.name.chars().count() <= LONGEST_A_PLACE_NAME
                        && vantage.stands.at.is_finite()
                        && is_unit(vantage.stands.toward)
                        && vantage.stands.metres.is_finite()
                        && vantage
                            .stands
                            .high
                            .is_none_or(|high| high.is_finite() && high > 0.0)
                })
        })
        && memory.marks().len() <= MOST_KEPT
        && memory
            .marks()
            .iter()
            .all(|(path, mark)| path.is_absolute() && mark.line > 0)
        && [
            preview.quality,
            preview.limit,
            preview.volume,
            preview.sensitivity,
        ]
        .iter()
        .all(|number| number.is_finite())
        && memory.scale() > 0.0
        && METRES_OFFERED.contains(&memory.steps.metres)
        && DEGREES_OFFERED.contains(&memory.steps.degrees)
        && SCALES_OFFERED.contains(&memory.steps.scale)
}

#[test]
fn what_an_editor_remembers_in_any_text_is_read_and_written_as_the_same_or_refused() {
    let scratch = Scratch::made();

    Fuzzer::of_text(
        [
            REMEMBERED,
            REMEMBERED_WITH_WHEN,
            REMEMBERED_WITH_SCRIPTS_IN_TABS,
            REMEMBERED_BY_WORKSPACE,
            REMEMBERED_WITH_VIEWS,
            REMEMBERED_WITH_MARKS,
            REMEMBERED_WITH_SNAPS,
            REMEMBERED_WITH_PLACES,
            MEANT_TO_BE_DROPPED,
        ],
        WORDS,
    )
    .texts(|text| {
        let path = scratch.write(FILE, text.as_bytes());

        let read = Memory::within(scratch.folder());

        if let Ok(memory) = &read {
            assert!(is_sound(memory));
            assert!(memory.tool_keys().iter().enumerate().all(|(at, key)| {
                memory.tool_keys()[at + 1..]
                    .iter()
                    .all(|other| other != key)
            }));

            for setting in Page::ALL.into_iter().flat_map(Page::settings) {
                assert!(setting.value(&memory.besides).is_finite());
            }

            for setting in [QUALITY, RATE, SPEED] {
                assert!(setting.read(&memory.besides).is_none_or(f32::is_finite));
            }

            memory.keep().expect("the memory is written");

            let again = Memory::within(scratch.folder()).expect("what was written is read");

            assert!(is_sound(&again));
            assert_eq!(again.written(), memory.written());
            assert_eq!(again.opened(), memory.opened());
            assert_eq!(again.stood, memory.stood);
            assert_eq!(again.places, memory.places);
            assert_eq!(again.marks(), memory.marks());
            assert_eq!(again.steps, memory.steps);
        }

        fs::remove_file(path).expect("the memory");
        Verdict::of(&read)
    });
}
