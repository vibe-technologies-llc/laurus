use std::{fmt::Write as _, slice, time::Duration};

use laurus_platform::Size;
use laurus_render::Aspect;
use laurus_runtime::{
    Game, NetworkConditions, OnShow, OneCooked, Opened, Rehearsal, TestsChosen, Uses, WordTables,
    cooked_ahead, mods_checked_over, planned_export,
};
use laurus_script::{Hook, OF_TOOLS, a_tool_begun, faults_of, files_used_by, hook_written};
use parking_lot::Mutex;
use serde_json::{Map, Value, json};

use super::{
    changing::{self, CHANGE, MOST_CHANGES},
    effects::Look,
    given::{Given, Kind, Takes, schema_of},
    hands::{HAND, Hands, LONGEST_PLAYED, MOST_HANDS, step_of},
    held::{Halt, Held, Open},
    refusal::{Faults, NamedIn, Near, Refusal, Result},
    seeing::{From, LookAt, Other, Play, Shot},
    telling::{self, KINDS, Page},
};
use crate::{
    document::{Errand, is_named_elsewhere},
    files::Kind as FileKind,
    following::Following,
    scripts::tab::text_of,
    setting_down::Leans,
    trash::Trash,
};

const SCENE: &str = "scene";
const CONTAINS: &str = "contains";
const AFTER: &str = "after";
const LIMIT: &str = "limit";
const KIND: &str = "kind";
const PART: &str = "part";
const PARTS: &str = "parts";
const UNDER: &str = "under";
const IDS: &str = "ids";
const WHOLE_TEXTS: &str = "whole_texts";
const CHANGES: &str = "changes";
const VIEW: &str = "view";
const FROM: &str = "from";
const AT: &str = "at";
const ASPECT: &str = "aspect";
const WIDTH: &str = "width";
const HEIGHT: &str = "height";
const LOOKED_AT: &str = "looked_at";
const METRES_DOWN: &str = "metres_down";
const AT_SECONDS: &str = "at_seconds";
const AFTER_SECONDS: &str = "after_seconds";
const SECONDS: &str = "seconds";
const CHANGES_AFTER_SECONDS: &str = "changes_after_seconds";
const SCRIPT: &str = "script";
const HANDS: &str = "hands";
const LOOKS: &str = "looks";
const COSTS: &str = "costs";
const OTHERS: &str = "others";
const NETWORK: &str = "network";
const LOOKING_AT: &str = "looking_at";
const READ: &str = "read";
const FILE: &str = "file";
const TEXT: &str = "text";
const SAVES_FIRST: &str = "saves_first";
const TOPIC: &str = "topic";
const REACHED: &str = "reached";
const NAME: &str = "name";
const ELSEWHERE: &str = "elsewhere";
const RENAMES_THERE: &str = "rename";
const LEANS: &str = "leans_with_the_slope";
const LEAVES_THEM: &str = "leave";

const MOST_ROWS: u32 = 500;
const ROWS: usize = 100;
const MOST_READ_AT_ONCE: usize = 100;
const MOST_DESCRIBED_AT_ONCE: usize = 32;
const NARROWEST: u32 = 64;
const WIDEST: u32 = 1920;
const SIZE: Size = Size {
    width: 960,
    height: 540,
};
const LONGEST_BEFORE_A_PICTURE: f64 = 60.0;
const MOST_LOOKS: usize = 4;
const MOST_OTHERS: usize = 3;
const MOST_BYTES_OF_A_SCRIPT: usize = 1 << 20;
const MOST_COOKED_NAMED: usize = 200;
const TITLE_OF_AN_ANCHOR: &str = "<a id=";

const HOOKS: &str = "hooks";
const VERBS: &str = "verbs";
const HANDLES: &str = "handles";
const TOOLS_OF_ITS_OWN: &str = "tools";
const SECTIONS: [&str; 5] = [HOOKS, VERBS, HANDLES, PARTS, TOOLS_OF_ITS_OWN];

const NAMES_OF_WHAT_IS_SHOWN: [&str; Aspect::ALL.len() + 4] = {
    let mut names = [OnShow::Navigation.name(); Aspect::ALL.len() + 4];
    let mut at = 0;

    while at < Aspect::ALL.len() {
        names[at] = Aspect::ALL[at].name();
        at += 1;
    }

    names[at] = OnShow::Sketches.name();
    names[at + 1] = OnShow::Solids.name();
    names[at + 2] = OnShow::Sounds.name();

    names
};

#[derive(Debug)]
pub struct Answer {
    pub told: Value,
    pub pictures: Vec<Vec<u8>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Reads,
    Adds,
    Overwrites,
}

pub struct Tool {
    pub name: &'static str,
    pub title: &'static str,
    pub says: &'static str,
    pub takes: &'static [Takes],
    pub effect: Effect,
    pub does: fn(&mut Held, &Given<'_>, &Halt) -> Result<Answer>,
}

const THE_SCENE: Takes = Takes::needed(
    SCENE,
    Kind::Text,
    "The scene's file, written from the project's folder, such as scenes/yard.toml. Naming one opens it.",
);
const THE_SAVING_FIRST: Takes = Takes::may(
    SAVES_FIRST,
    Kind::Flag,
    "True to save what is changed and not saved before reading, as save_scene does; without it what is saved alone is read.",
);
const THE_CONTAINED: Takes = Takes::may(
    CONTAINS,
    Kind::Text,
    "Only those whose name holds this, whatever its case.",
);
const THE_AFTER: Takes = Takes::may(
    AFTER,
    Kind::Text,
    "Only those after this one: the next_after of the answer before.",
);
const THE_LIMIT: Takes = Takes::may(
    LIMIT,
    Kind::Whole {
        least: 1,
        most: MOST_ROWS,
    },
    "How many at most; 100 when it is not said.",
);

const THE_WIDTH: Takes = Takes::may(
    WIDTH,
    Kind::Whole {
        least: NARROWEST,
        most: WIDEST,
    },
    "How many pixels across; 960 when it is not said.",
);
const THE_HEIGHT: Takes = Takes::may(
    HEIGHT,
    Kind::Whole {
        least: NARROWEST,
        most: WIDEST,
    },
    "How many pixels down; 540 when it is not said.",
);

const OTHER: &[Takes] = &[
    Takes::may(
        NETWORK,
        Kind::Text,
        "How bad its network is: good, poor, far, or delay, jitter, loss, copies and outages as --network takes them.",
    ),
    Takes::may(
        HANDS,
        Kind::Each {
            takes: HAND,
            most: MOST_HANDS,
        },
        "What it does at its controls.",
    ),
    Takes::may(
        LOOKS,
        Kind::Each {
            takes: LOOK,
            most: MOST_LOOKS,
        },
        "Pictures through its eyes.",
    ),
];

const LOOK: &[Takes] = &[
    Takes::needed(
        AT,
        Kind::Number {
            least: 0.0,
            most: LONGEST_PLAYED,
        },
        "Seconds from the beginning.",
    ),
    Takes::may(VIEW, Kind::Text, "A view by name; the game's own eye else."),
    Takes::may(FROM, Kind::Three, "Where to look from, in metres."),
    Takes::may(LOOKING_AT, Kind::Three, "The point to look at, in metres."),
    Takes::may(
        ASPECT,
        Kind::OneOf(&NAMES_OF_WHAT_IS_SHOWN),
        "As capture's aspect.",
    ),
];

pub const TOOLS: [Tool; 21] = [
    Tool {
        name: "read_project",
        title: "Read the project",
        says: "Start here. Says the project's name, the scene it opens, its files by kind, the values its materials share, the tools it has of its own with what each takes, which change_scene runs, and which scenes are open with changes not saved.",
        takes: &[
            Takes::may(KIND, Kind::OneOf(&KINDS), "Only files of this kind."),
            THE_CONTAINED,
            THE_AFTER,
            THE_LIMIT,
        ],
        effect: Effect::Reads,
        does: read_project,
    },
    Tool {
        name: "open_scene",
        title: "Open a scene",
        says: "Opens a scene and says how many entities it has, its views, the parts it has as a whole (sky, clouds, fog, wind, flat, grain) and whether it has changes not saved. Every other tool that takes a scene opens it too.",
        takes: &[THE_SCENE],
        effect: Effect::Reads,
        does: open_scene,
    },
    Tool {
        name: "list_entities",
        title: "List entities",
        says: "Lists a scene's entities by id: each one's name, what it hangs from, the prefab it was made from and the names of its parts. Narrow it with contains, part or under, and page with after.",
        takes: &[
            THE_SCENE,
            THE_CONTAINED,
            Takes::may(PART, Kind::Text, "Only those with this part."),
            Takes::may(
                UNDER,
                Kind::Text,
                "Only what hangs from this entity, however far down.",
            ),
            THE_AFTER,
            THE_LIMIT,
        ],
        effect: Effect::Reads,
        does: list_entities,
    },
    Tool {
        name: "read_entities",
        title: "Read entities",
        says: "Reads entities whole: every part and the fields written in it. A field that is not written is at the value describe_parts says. A place is relative to what the entity hangs from; stands_in_the_scene is where it is in the world. For one from a prefab: differs_from_its_prefab, on the one that places it, lists what is otherwise inside it and what was added; its_prefab_says_instead, on one inside, gives the prefab's value of each thing that differs, null where it says nothing. For an entity with a model that has been brought in: slots, each with its name and, as wears, the file of the material put on it, none where it has its own.",
        takes: &[
            THE_SCENE,
            Takes::needed(
                IDS,
                Kind::Texts {
                    most: MOST_READ_AT_ONCE,
                },
                "The ids of the entities.",
            ),
            Takes::may(
                WHOLE_TEXTS,
                Kind::Flag,
                "Whether long texts, such as the tiles of a tilemap, come whole.",
            ),
        ],
        effect: Effect::Reads,
        does: read_entities,
    },
    Tool {
        name: "describe_parts",
        title: "Describe parts",
        says: "Says what entities can be made of. With no parts named it lists every part and what it is for; with some it says their fields: what each means, what it takes, in which unit, and its value where it is not written. Metres, degrees, y up, and facing -z. material is no part of an entity but a file you write, nodes are what such a file can be made of, effect_nodes are what a file of an effect of particles is made of, story_nodes and cast are the files of a talk that branches and of who speaks in it, and values is a file of what every material may read.",
        takes: &[Takes::may(
            PARTS,
            Kind::Texts {
                most: MOST_DESCRIBED_AT_ONCE,
            },
            "The parts to describe.",
        )],
        effect: Effect::Reads,
        does: describe_parts,
    },
    Tool {
        name: "change_scene",
        title: "Change a scene",
        says: "Makes changes to a scene in the order given, as one deed: one undo takes them all back, and if one is refused none is made. Nothing is written to the file until save_scene. A later change may name what an earlier one added.",
        takes: &[
            THE_SCENE,
            Takes::needed(
                CHANGES,
                Kind::Each {
                    takes: CHANGE,
                    most: MOST_CHANGES,
                },
                "What to change, in order.",
            ),
        ],
        effect: Effect::Overwrites,
        does: change_scene,
    },
    Tool {
        name: "show_as_nodes",
        title: "Show a material's Slang as nodes",
        says: "Reads the .slang a material names and writes the same surface into the material as [nodes], as one deed that undo takes back. What no node says is kept word for word in nodes of code, and the answer says which lines and why. The .slang is left where it is. Nothing is written to the file until save_scene.",
        takes: &[
            THE_SCENE,
            Takes::needed(
                FILE,
                Kind::Text,
                "The material's file, written from the project's folder.",
            ),
        ],
        effect: Effect::Overwrites,
        does: show_as_nodes,
    },
    Tool {
        name: "set_down",
        title: "Set things down",
        says: "Lets entities down onto what lies under them as it is seen, or up where they are sunk into it a little, as one deed that one undo takes back. Better than working out a height yourself. What hangs from one goes with it. Name a stack whole and it stays a stack. Needs a graphics card, but not in a flat scene seen from the side, where they fall down the plane; one seen from above has no down. Says how far each came down, and by name what nothing lies under, which stays where it is.",
        takes: &[
            THE_SCENE,
            Takes::needed(
                IDS,
                Kind::Texts {
                    most: MOST_READ_AT_ONCE,
                },
                "The ids of the entities to set down.",
            ),
            Takes::may(
                LEANS,
                Kind::Flag,
                "Whether each is leaned as what it comes to lie on leans; else it stays turned as it is.",
            ),
        ],
        effect: Effect::Overwrites,
        does: set_down,
    },
    Tool {
        name: "undo",
        title: "Undo",
        says: "Takes back the last deed done to a scene that is open.",
        takes: &[THE_SCENE],
        effect: Effect::Overwrites,
        does: undo,
    },
    Tool {
        name: "redo",
        title: "Redo",
        says: "Does again the last deed that undo took back.",
        takes: &[THE_SCENE],
        effect: Effect::Overwrites,
        does: redo,
    },
    Tool {
        name: "save_scene",
        title: "Save a scene",
        says: "Writes a scene's changes to its file. What another program wrote there since is taken up first, so nobody's work is lost.",
        takes: &[
            THE_SCENE,
            Takes::may(
                ELSEWHERE,
                Kind::OneOf(&[RENAMES_THERE, LEAVES_THEM]),
                "What becomes of other scenes that place this one and still say an id that changed here: rename writes the new id there too, leave keeps them as they are. Without it, a save that some would be left behind by is refused and says which they are.",
            ),
        ],
        effect: Effect::Overwrites,
        does: save_scene,
    },
    Tool {
        name: "capture",
        title: "Capture a picture",
        says: "Draws the scene as it is now, saved or not, and hands back the picture. Needs a graphics card, and the first picture of a scene waits for its models to be cooked. It is of few frames, so it may be grainy where the scene is not: how much of that is left is said with it. Look at what you changed.",
        takes: &[
            THE_SCENE,
            Takes::may(
                VIEW,
                Kind::Text,
                "The view to see it from, by its name; the first one when none is said.",
            ),
            Takes::may(FROM, Kind::Three, "Where to look from instead, in metres."),
            Takes::may(AT, Kind::Three, "The point to look at instead, in metres."),
            Takes::may(
                ASPECT,
                Kind::OneOf(&NAMES_OF_WHAT_IS_SHOWN),
                "One aspect of the picture instead of the whole, or with navigation where walkers sent somewhere can stand, drawn over it.",
            ),
            THE_WIDTH,
            THE_HEIGHT,
            Takes::may(
                AFTER_SECONDS,
                Kind::Number {
                    least: 0.0,
                    most: LONGEST_BEFORE_A_PICTURE,
                },
                "Play the scene for so many seconds first.",
            ),
        ],
        effect: Effect::Reads,
        does: capture,
    },
    Tool {
        name: "show_effect",
        title: "Show an effect",
        says: "Reads an effect's file, which you write as describe_parts says of effect_nodes, and says what is wrong with it and at which node; or, with nothing wrong, its emitters, what it offers, how long it plays, and a picture of it by itself at one moment, over a floor where something strikes. Needs no scene; without a graphics card there is no picture. Look at several moments of what you changed.",
        takes: &[
            Takes::needed(
                FILE,
                Kind::Text,
                "The effect's file, from the project's folder, such as effects/sparks.toml.",
            ),
            Takes::may(
                AT_SECONDS,
                Kind::Number {
                    least: 0.0,
                    most: LONGEST_BEFORE_A_PICTURE,
                },
                "How long it has played in the picture; half of the time it plays when it is not said.",
            ),
            Takes::may(
                LOOKED_AT,
                Kind::Three,
                "What the picture is centred on: metres from the entity that plays it, y up. All of its way is in the picture when neither this nor metres_down is said.",
            ),
            Takes::may(
                METRES_DOWN,
                Kind::Number {
                    least: 0.05,
                    most: 1000.0,
                },
                "How many metres the picture is high there: fewer is nearer.",
            ),
            THE_WIDTH,
            THE_HEIGHT,
        ],
        effect: Effect::Reads,
        does: show_effect,
    },
    Tool {
        name: "play",
        title: "Play a scene",
        says: "Plays the scene as it is now, saved or not, for some seconds with no window, and hands back what was logged when, what scripts printed, which of them failed and where the one played stands and looks. said lists each line of a story or cutscene as it was shown, with the second it began, who says it and the words in the language played. hands does what someone at the controls would, by the names of actions; looks hands back pictures. Nothing of it stays: the scene is as it was after. Without a graphics card models, and the grounds and solids made of them, are not there. what_is_heard() in a script writes the sounds into the log, with no looks asked for, but with no card to follow them it says so instead.",
        takes: &[
            THE_SCENE,
            Takes::needed(
                SECONDS,
                Kind::Number {
                    least: 0.0,
                    most: LONGEST_PLAYED,
                },
                "How many seconds of the game to play.",
            ),
            Takes::may(
                SCRIPT,
                Kind::Text,
                "The text of a script to run beside those of the scene, on an entity of its own, to try something out.",
            ),
            Takes::may(
                READ,
                Kind::Texts {
                    most: MOST_READ_AT_ONCE,
                },
                "Ids of entities to read as they are at the end, with what their scripts keep.",
            ),
            Takes::may(
                CHANGES,
                Kind::Each {
                    takes: CHANGE,
                    most: MOST_CHANGES,
                },
                "Changes the game takes while it plays, said as change_scene takes them: a field that is changed goes to what is playing at once and the rest stays as the game has it. The scene itself is left as it is.",
            ),
            Takes::may(
                CHANGES_AFTER_SECONDS,
                Kind::Number {
                    least: 0.0,
                    most: LONGEST_PLAYED,
                },
                "After how many of the seconds the game takes the changes; half of them when it is not said.",
            ),
            Takes::may(
                HANDS,
                Kind::Each {
                    takes: HAND,
                    most: MOST_HANDS,
                },
                "What is done at the controls, each with one of press, stick, push, release or button. A wrong name is refused with all there are.",
            ),
            Takes::may(
                OTHERS,
                Kind::Each {
                    takes: OTHER,
                    most: MOST_OTHERS,
                },
                "Others who join the game while it plays, each told of under others. Play is then up to 120 seconds over how many play in all.",
            ),
            Takes::may(
                COSTS,
                Kind::Flag,
                "True to be told what the frames cost: how long a frame took (median, 95th, worst), the milliseconds of each system by thread and each pass by the card, what there is and what memory holds. The first 30 frames are left out, while what is loaded comes in. Without a graphics card there are no passes of the card, and steps and scripts are timed. A quick or debug build says it is one.",
            ),
            Takes::may(
                LOOKS,
                Kind::Each {
                    takes: LOOK,
                    most: MOST_LOOKS,
                },
                "Moments to hand back a picture of. Needs a graphics card.",
            ),
            THE_WIDTH,
            THE_HEIGHT,
        ],
        effect: Effect::Reads,
        does: play,
    },
    Tool {
        name: "check_script",
        title: "Check a script",
        says: "Reads a script without running it and says whether it would run, and on which line it is wrong. Say a file or a text.",
        takes: &[
            Takes::may(
                FILE,
                Kind::Text,
                "The script's file, from the project's folder.",
            ),
            Takes::may(TEXT, Kind::Text, "The text of a script."),
        ],
        effect: Effect::Reads,
        does: check_script,
    },
    Tool {
        name: "check_project",
        title: "Check the project",
        says: "Reads every file of the project as it is saved and says what is broken, with its file, line and entity: files, entities, clips and words that are named and not there, and what does not read. Then says what nothing names and what is larger than it need be; a name a script puts together as it runs is not seen, so nothing is proven unused. With a file it says instead who names that one, which is worth asking before it is moved or deleted.",
        takes: &[
            Takes::may(
                FILE,
                Kind::Text,
                "A file or a folder, from the project's folder: who names it, instead of what is wrong.",
            ),
            Takes::may(
                CONTAINS,
                Kind::Text,
                "Only what holds this in the line that says it, whatever its case.",
            ),
            THE_LIMIT,
            THE_SAVING_FIRST,
        ],
        effect: Effect::Overwrites,
        does: check_project,
    },
    Tool {
        name: "run_tests",
        title: "Run the tests",
        says: "Plays the project's own tests, the scripts among its tests, as they and the scenes are saved, with no window and no device, and says which cases hold, which do not, with the file, the line and why, and which were passed over, with the reason. With a name only that file, or the cases called that, are played.",
        takes: &[
            Takes::may(
                NAME,
                Kind::Text,
                "A test's file, its name without the extension, or the name of a case; all are played when none is said.",
            ),
            Takes::may(
                REACHED,
                Kind::Flag,
                "Also says, for each script of the project, which lines no case ran and which files none loaded.",
            ),
            THE_SAVING_FIRST,
        ],
        effect: Effect::Overwrites,
        does: run_tests,
    },
    Tool {
        name: "what_words_lack",
        title: "Say what words lack",
        says: "Reads the project's tables of words as they are saved and gives the report of laurus words --json: which keys, forms and values each language lacks, with the table and the key (findings), which keys nothing asks for (unasked) and which letters no font draws (unlettered). The last two fail nothing. Keys a game's own code asks for are listed in keys_in_code of project.toml. With nothing lacking, findings is empty. left_out says how many of each list the limit left out.",
        takes: &[THE_CONTAINED, THE_LIMIT],
        effect: Effect::Reads,
        does: what_words_lack,
    },
    Tool {
        name: "what_an_export_holds",
        title: "Say what an export would hold",
        says: "Plans an export of the project as it is saved and writes nothing: what would be packed by kind and size, the largest files, what is named and missing, and which voices are not there. Sizes are of the files as they are in the project; what is cooked is smaller or larger in the pack, and each such file is marked.",
        takes: &[THE_CONTAINED, THE_LIMIT],
        effect: Effect::Reads,
        does: what_an_export_holds,
    },
    Tool {
        name: "cook",
        title: "Cook the project",
        says: "Cooks every model and picture the project's scenes name, as they are saved, so the next capture or play need not wait. May take minutes. Says what was made, what failed and what is missing.",
        takes: &[],
        effect: Effect::Adds,
        does: cook,
    },
    Tool {
        name: "scripting_reference",
        title: "Read what scripts can do",
        says: "Says what scripts, which are written in rhai, can use. With no topic it lists the names; hooks, verbs, handles or parts says what each of them does in a line, tools how a tool of the project's own is written, which read_project lists and change_scene runs, and one name says all about it with an example.",
        takes: &[Takes::may(
            TOPIC,
            Kind::Text,
            "hooks, verbs, handles, parts, tools, or one name of any of them.",
        )],
        effect: Effect::Reads,
        does: scripting_reference,
    },
];

impl std::convert::From<Value> for Answer {
    fn from(told: Value) -> Self {
        Self {
            told,
            pictures: Vec::new(),
        }
    }
}

impl Tool {
    pub fn named(name: &str) -> Option<&'static Self> {
        TOOLS.iter().find(|tool| tool.name == name)
    }

    pub fn told(&self) -> Value {
        json!({
            "name": self.name,
            "title": self.title,
            "description": self.says,
            "inputSchema": schema_of(self.takes),
            "annotations": {
                "title": self.title,
                "readOnlyHint": self.effect == Effect::Reads,
                "destructiveHint": self.effect == Effect::Overwrites,
                "idempotentHint": matches!(self.effect, Effect::Reads | Effect::Adds),
                "openWorldHint": false,
            },
        })
    }

    pub fn is_used(
        &self,
        held: &mut Held,
        arguments: &Map<String, Value>,
        halt: &Halt,
    ) -> Result<Answer> {
        held.messages.clear();

        let given = Given::to(self.takes, arguments)?;
        let mut answer = (self.does)(held, &given, halt)?;
        let mut logged = held.messages.among(0..held.messages.count());

        logged.retain(|message| message.by.is_none());

        if !logged.is_empty() {
            answer.told["log"] = telling::messages(&logged);
        }

        Ok(answer)
    }
}

fn page<'a>(given: &Given<'a>) -> Page<'a> {
    Page {
        contains: given.says(CONTAINS),
        after: given.says(AFTER),
        limit: given.whole(LIMIT).map_or(ROWS, |limit| limit as usize),
    }
}

fn with_the_scene(
    held: &mut Held,
    given: &Given<'_>,
    does: impl FnOnce(&mut Held, &mut Open) -> Result<Answer>,
) -> Result<Answer> {
    let mut open = held.takes(given.text(SCENE)?)?;

    let went = does(held, &mut open);

    held.puts_back(open);

    went
}

fn show_as_nodes(held: &mut Held, given: &Given<'_>, _: &Halt) -> Result<Answer> {
    with_the_scene(held, given, |held, open| {
        Ok(held.shows_as_nodes(open, given.text(FILE)?)?.into())
    })
}

fn read_project(held: &mut Held, given: &Given<'_>, _: &Halt) -> Result<Answer> {
    let kind = given.says(KIND).and_then(telling::kind_of);

    Ok(telling::project(held, &page(given), kind).into())
}

fn open_scene(held: &mut Held, given: &Given<'_>, _: &Halt) -> Result<Answer> {
    with_the_scene(held, given, |held, open| {
        Ok(telling::opened(open, &held.registry).into())
    })
}

fn list_entities(held: &mut Held, given: &Given<'_>, _: &Halt) -> Result<Answer> {
    let under = given.id(UNDER)?;

    with_the_scene(held, given, |held, open| {
        if let Some(under) = &under {
            super::held::entity_in(&open.scene, &open.document, under)?;
        }

        if let Some(part) = given.says(PART) {
            telling::part_named(&held.registry, part)?;
        }

        Ok(telling::list_of_entities(open, &page(given), given.says(PART), under.as_ref()).into())
    })
}

fn read_entities(held: &mut Held, given: &Given<'_>, _: &Halt) -> Result<Answer> {
    let ids = given.ids(IDS)?;

    with_the_scene(held, given, |held, open| {
        let entities = telling::entities(open, &held.folders, &ids, given.flag(WHOLE_TEXTS))?;

        Ok(json!({ "entities": entities }).into())
    })
}

fn describe_parts(held: &mut Held, given: &Given<'_>, _: &Halt) -> Result<Answer> {
    if given.has(PARTS) {
        telling::parts_described(&held.registry, given.texts(PARTS)).map(Answer::from)
    } else {
        Ok(telling::every_part(&held.registry).into())
    }
}

fn change_scene(held: &mut Held, given: &Given<'_>, halt: &Halt) -> Result<Answer> {
    with_the_scene(held, given, |held, open| {
        let mut told = changing::changes((held, halt), open, &given.each(CHANGES))?;

        told[SCENE] = telling::unsaved(open);

        Ok(told.into())
    })
}

fn set_down(held: &mut Held, given: &Given<'_>, halt: &Halt) -> Result<Answer> {
    let ids = given.ids(IDS)?;
    let leans = if given.flag(LEANS) {
        Leans::WithTheSlope
    } else {
        Leans::AsItStands
    };

    with_the_scene(held, given, |held, open| {
        for id in &ids {
            super::held::entity_in(&open.scene, &open.document, id)?;
        }

        let lowered = held
            .seeing
            .sets_down(open, &held.folders, (&ids, leans), halt)?;

        Ok(telling::lowered(open, &lowered).into())
    })
}

fn settles_the_files_of_undo_and_redo(held: &Held, open: &mut Open) {
    let trash = Trash::beside(&held.folders.upscalers);

    for errand in open.document.take_the_errands() {
        match errand {
            Errand::Unmake(made) => {
                let unmade = made.unmakes(&trash, |file, path| {
                    is_named_elsewhere(
                        &open.document,
                        (&held.project.folder, &held.folders),
                        (file, path),
                    )
                });

                match unmade {
                    Ok(unmade) => {
                        let (level, said) = unmade.said();

                        held.messages.say(level, said);
                    }

                    Err(error) => held.messages.complain(&error),
                }
            }

            Errand::Remake(made) => {
                if let Err(error) = made.remakes() {
                    held.messages.complain(&error);
                }
            }

            _ => {}
        }
    }
}

fn undo(held: &mut Held, given: &Given<'_>, _: &Halt) -> Result<Answer> {
    with_the_scene(held, given, |held, open| {
        let undone =
            open.document
                .can_undo()
                .map(str::to_owned)
                .ok_or_else(|| Refusal::NothingToUndo {
                    scene: open.scene.clone(),
                })?;

        open.document.undo();
        settles_the_files_of_undo_and_redo(held, open);

        Ok(json!({ "undone": undone, SCENE: telling::unsaved(open) }).into())
    })
}

fn redo(held: &mut Held, given: &Given<'_>, _: &Halt) -> Result<Answer> {
    with_the_scene(held, given, |held, open| {
        let redone =
            open.document
                .can_redo()
                .map(str::to_owned)
                .ok_or_else(|| Refusal::NothingToRedo {
                    scene: open.scene.clone(),
                })?;

        open.document.redo();
        settles_the_files_of_undo_and_redo(held, open);

        Ok(json!({ "done_again": redone, SCENE: telling::unsaved(open) }).into())
    })
}

fn named_elsewhere(held: &Held, open: &Open) -> (Following, Result<()>) {
    let following = Following::of(&open.document, Some(&held.project), &held.folders);
    let scenes = &following.follows;
    let refused = if scenes.is_empty() {
        Ok(())
    } else {
        Err(Refusal::NamedElsewhere {
            files: NamedIn(scenes.iter().map(|one| one.named.clone()).collect()),
        })
    };

    (following, refused)
}

fn saves_what_is_unsaved(held: &mut Held) -> Result<Vec<String>> {
    let scenes: Vec<String> = held.unsaved().into_iter().map(str::to_owned).collect();

    for scene in &scenes {
        let open = held.takes(scene)?;
        let (_, refused) = named_elsewhere(held, &open);

        held.puts_back(open);
        refused?;
    }

    let saved = held.unsaved_files();

    for scene in &scenes {
        let mut open = held.takes(scene)?;

        let done = open.document.save();

        held.puts_back(open);
        done?;
    }

    Ok(saved)
}

fn says_what_is_unsaved(held: &Held, told: &mut Value) {
    told["scenes_not_saved"] = held.unsaved().into();

    let files = held.unsaved_files();

    if !files.is_empty() {
        told["unsaved"] = json!({
            "files": files,
            "says": "These have changes that are not saved, so what was read is as they are on disk; say saves_first to save them first.",
        });
    }
}

fn save_scene(held: &mut Held, given: &Given<'_>, _: &Halt) -> Result<Answer> {
    with_the_scene(held, given, |held, open| {
        let elsewhere = given.says(ELSEWHERE);
        let (following, refused) = named_elsewhere(held, open);
        let scenes = &following.follows;

        if elsewhere.is_none() {
            refused?;
        }

        let was_unsaved = open.document.is_unsaved();

        if was_unsaved {
            open.document.save()?;
        }

        let mut renamed_in = Vec::new();
        let mut still_named_in: Vec<Value> = following
            .left
            .iter()
            .map(|left| json!({ "in": left.named, "why": left.why }))
            .collect();

        for scene in scenes {
            if elsewhere != Some(RENAMES_THERE) {
                still_named_in.push(json!({ "in": scene.named, "why": "it was asked to be left" }));

                continue;
            }

            match scene.is_written() {
                Ok(()) => renamed_in.push(scene.named.as_str()),

                Err(error) => {
                    still_named_in.push(json!({ "in": scene.named, "why": error.to_string() }));
                }
            }
        }

        let mut told = json!({ "written": was_unsaved, SCENE: telling::unsaved(open) });

        if !renamed_in.is_empty() {
            told["renamed_in"] = renamed_in.into();
        }

        if !still_named_in.is_empty() {
            told["ids_before_still_named_in"] = still_named_in.into();
        }

        Ok(told.into())
    })
}

fn size_asked_for(given: &Given<'_>) -> Size {
    Size {
        width: given.whole(WIDTH).unwrap_or(SIZE.width),
        height: given.whole(HEIGHT).unwrap_or(SIZE.height),
    }
}

fn show_effect(held: &mut Held, given: &Given<'_>, halt: &Halt) -> Result<Answer> {
    let look = Look {
        at_seconds: given.number(AT_SECONDS),
        toward: given.three(LOOKED_AT),
        metres_down: given.number(METRES_DOWN),
        size: size_asked_for(given),
    };

    held.shows_an_effect(given.text(FILE)?, &look, halt)
}

fn capture(held: &mut Held, given: &Given<'_>, halt: &Halt) -> Result<Answer> {
    let shot = Shot {
        from: From {
            view: given.says(VIEW),
            from: given.three(FROM),
            at: given.three(AT),
        },
        size: size_asked_for(given),
        shows: given.says(ASPECT).and_then(OnShow::named),
        after: Duration::from_secs_f64(given.number(AFTER_SECONDS).unwrap_or(0.0)),
    };

    with_the_scene(held, given, |held, open| {
        let picture = held.seeing.captures(open, &held.folders, &shot, halt)?;

        Ok(Answer {
            told: picture.told,
            pictures: vec![picture.png],
        })
    })
}

fn is_a_script(text: &str) -> Result<()> {
    if text.len() > MOST_BYTES_OF_A_SCRIPT {
        return Err(Refusal::ScriptTooLong {
            most: MOST_BYTES_OF_A_SCRIPT,
        });
    }

    Ok(())
}

pub(super) fn looks_of<'a>(
    given: &[Given<'a>],
    named: &str,
    steps: u32,
) -> Result<Vec<LookAt<'a>>> {
    given
        .iter()
        .enumerate()
        .map(|(index, given)| {
            let step = given.number(AT).map_or(0, step_of);

            if step > steps {
                return Err(Refusal::AfterThePlay {
                    argument: format!("{named}[{index}].{AT}"),
                });
            }

            Ok(LookAt {
                step,
                from: From {
                    view: given.says(VIEW),
                    from: given.three(FROM),
                    at: given.three(LOOKING_AT),
                },
                shows: given.says(ASPECT).and_then(OnShow::named),
            })
        })
        .collect()
}

fn others_of<'a>(given: &Given<'a>, lasts: f64, steps: u32) -> Result<Vec<Other<'a>>> {
    let others = given.each(OTHERS);
    let most = LONGEST_PLAYED / (others.len() + 1) as f64;

    if !others.is_empty() && lasts > most {
        return Err(Refusal::TooLongWithOthers {
            others: others.len(),
            most,
        });
    }

    others
        .iter()
        .enumerate()
        .map(|(index, other)| {
            let named = |field: &str| format!("{OTHERS}[{index}].{field}");
            let network = other
                .says(NETWORK)
                .map_or(Ok(NetworkConditions::NONE), NetworkConditions::said)
                .map_err(|source| Refusal::NoSuchNetwork {
                    argument: named(NETWORK),
                    source,
                })?;

            Ok(Other {
                network,
                hands: Hands::read(&other.each(HANDS), &named(HANDS), steps)?,
                looks: looks_of(&other.each(LOOKS), &named(LOOKS), steps)?,
            })
        })
        .collect()
}

fn play(held: &mut Held, given: &Given<'_>, halt: &Halt) -> Result<Answer> {
    let script = given.says(SCRIPT);

    if let Some(text) = script {
        is_a_script(text)?;

        let faults = faults_of(text);

        if !faults.is_empty() {
            return Err(Refusal::ScriptAtFault {
                faults: Faults(faults),
            });
        }
    }

    let reads = if given.has(READ) {
        given.ids(READ)?
    } else {
        Default::default()
    };
    let lasts = given.number(SECONDS).unwrap_or(0.0);
    let after = given.number(CHANGES_AFTER_SECONDS).unwrap_or(lasts * 0.5);
    let steps = step_of(lasts);
    let hands = Hands::read(&given.each(HANDS), HANDS, steps)?;
    let looks = looks_of(&given.each(LOOKS), LOOKS, steps)?;

    let others = others_of(given, lasts, steps)?;
    let looked: usize = others.iter().map(|other| other.looks.len()).sum();
    let size = size_asked_for(given);

    if looks.len() + looked > MOST_LOOKS {
        return Err(Refusal::TooManyLooks { most: MOST_LOOKS });
    }

    let messages = held.messages.clone();

    with_the_scene(held, given, |held, open| {
        let tried = given
            .has(CHANGES)
            .then(|| changing::tried((held, halt), open, &given.each(CHANGES)))
            .transpose()?;
        let play = Play {
            lasts: Duration::from_secs_f64(lasts),
            script,
            reads: &reads,
            changes: tried
                .as_ref()
                .map(|tried| (tried, Duration::from_secs_f64(after))),
            hands: &hands,
            looks: &looks,
            size,
            costs: given.flag(COSTS),
            messages: &messages,
            others: &others,
        };
        let played = held
            .seeing
            .plays(open, (&held.folders, &held.registry), &play, halt)?;

        Ok(Answer {
            told: played.told,
            pictures: played.pictures,
        })
    })
}

fn check_script(held: &mut Held, given: &Given<'_>, _: &Halt) -> Result<Answer> {
    let text = match (given.says(FILE), given.says(TEXT)) {
        (Some(file), None) => text_of(&held.ground().file(file, FileKind::Script)?.1)?,
        (None, Some(text)) => text.to_owned(),
        _ => return Err(Refusal::NothingToCheck),
    };

    is_a_script(&text)?;

    let faults: Vec<Value> = faults_of(&text)
        .iter()
        .map(|fault| {
            json!({
                "line": fault.at.line,
                "column": fault.at.column,
                "says": fault.wrong.to_string(),
            })
        })
        .collect();

    Ok(json!({
        "would_run": faults.is_empty(),
        "faults": faults,
        "uses": files_used_by(&text),
    })
    .into())
}

fn check_project(held: &mut Held, given: &Given<'_>, _: &Halt) -> Result<Answer> {
    let asked_of = given
        .says(FILE)
        .map(|file| held.ground().inside(file))
        .transpose()?;
    let saved = given
        .flag(SAVES_FIRST)
        .then(|| saves_what_is_unsaved(held))
        .transpose()?;
    let uses = Uses::of(&held.project.folder, &held.folders)?;

    let mut told = match asked_of {
        Some((file, _)) => telling::who_names(&uses, &file, &page(given)),

        None => {
            let mut told = telling::found_by(&uses, &page(given));

            if let Some(game) = &held.modded {
                told["over_the_game"] = checked_over_the_game(held, game)?;
            }

            told
        }
    };

    says_what_is_unsaved(held, &mut told);
    says_what_was_saved(&mut told, saved);

    Ok(told.into())
}

fn checked_over_the_game(held: &Held, game: &Opened) -> Result<Value> {
    let folder = slice::from_ref(&held.project.folder);
    let document = mods_checked_over(folder, game, &held.registry).document()?;

    serde_json::from_str(document.text()).map_err(|source| Refusal::ReportUnreadable { source })
}

fn says_what_was_saved(told: &mut Value, saved: Option<Vec<String>>) {
    if let Some(saved) = saved.filter(|saved| !saved.is_empty()) {
        told["saved_first"] = saved.into();
    }
}

fn what_words_lack(held: &mut Held, given: &Given<'_>, _: &Halt) -> Result<Answer> {
    let tables = WordTables::there(&held.project.folder)?;
    let found = tables.looked_through()?;

    let document = tables.document_of(&found)?;
    let told: Value = serde_json::from_str(document.text())
        .map_err(|source| Refusal::ReportUnreadable { source })?;
    let mut told = telling::words_lacking(told, &page(given));

    says_what_is_unsaved(held, &mut told);

    Ok(told.into())
}

fn what_an_export_holds(held: &mut Held, given: &Given<'_>, _: &Halt) -> Result<Answer> {
    if held.modded.is_some() {
        return Err(Refusal::AModIsPacked);
    }

    let planned = planned_export(&held.project.folder, &held.folders)?;
    let mut told = telling::planned(&planned, &page(given));

    says_what_is_unsaved(held, &mut told);

    Ok(told.into())
}

fn run_tests(held: &mut Held, given: &Given<'_>, halt: &Halt) -> Result<Answer> {
    let chosen = given
        .says(NAME)
        .map_or(TestsChosen::All, |name| TestsChosen::Named(name.to_owned()));

    let saved = given
        .flag(SAVES_FIRST)
        .then(|| saves_what_is_unsaved(held))
        .transpose()?;
    let mut rehearsal = Rehearsal::of(held.project.clone(), &held.folders, || Ok(Game::default()))?;

    if given.flag(REACHED) {
        rehearsal = rehearsal.counting_what_is_reached();
    }

    let rehearsed = rehearsal.plays_chosen(&chosen, halt.stops(), |_| {})?;

    halt.goes_on()?;

    let mut told = telling::rehearsed(&rehearsed);

    if let Some(reached) = rehearsal.reached() {
        told["reached"] = reached.as_json();
    }

    says_what_is_unsaved(held, &mut told);
    says_what_was_saved(&mut told, saved);

    Ok(told.into())
}

fn cook(held: &mut Held, _: &Given<'_>, _: &Halt) -> Result<Answer> {
    let failed = Mutex::new(Vec::new());
    let made = Mutex::new(Vec::new());

    let ahead = cooked_ahead(&held.project.folder, &held.folders, |one| {
        let (into, told) = match one {
            OneCooked::Made { file, bytes, took } => (
                &made,
                json!({ "file": file, "bytes": bytes, "seconds": took.as_secs_f64() }),
            ),
            OneCooked::Failed { file, error } => (
                &failed,
                json!({ "file": file, "says": telling::said(error) }),
            ),
        };
        let mut into = into.lock();

        if into.len() < MOST_COOKED_NAMED {
            into.push(told);
        }
    })?;

    Ok(json!({
        "made": made.into_inner(),
        "how_many_were_made": ahead.made,
        "how_many_were_there_before": ahead.there_before,
        "failed": failed.into_inner(),
        "missing": ahead.missing,
        "bytes_of_all": ahead.bytes,
        "seconds": ahead.took.as_secs_f64(),
    })
    .into())
}

fn scripting_reference(held: &mut Held, given: &Given<'_>, _: &Halt) -> Result<Answer> {
    let scripting = &held.scripting;
    let hooks = || scripting.hooks.iter().map(|hook| hook.name());
    let handles = || scripting.handles.iter().map(|handle| handle.name);
    let parts = || scripting.parts.iter().map(|part| part.name);
    let of_tools = || scripting.of_tools.iter().map(|verb| verb.name);

    let Some(topic) = given.says(TOPIC) else {
        return Ok(json!({
            HOOKS: Vec::from_iter(hooks()),
            VERBS: scripting.verb_names(),
            HANDLES: Vec::from_iter(handles()),
            PARTS: Vec::from_iter(parts()),
            TOOLS_OF_ITS_OWN: Vec::from_iter(of_tools()),
        })
        .into());
    };

    let mut said = String::new();

    if topic == TOOLS_OF_ITS_OWN {
        writeln!(said, "{OF_TOOLS}\n\n{}", a_tool_begun("Ring")).ok();
    }

    let lines: Vec<(String, &str)> = match topic {
        HOOKS => scripting
            .hooks
            .iter()
            .map(|hook: &Hook| (hook_written(*hook).join("\n"), hook.says()))
            .collect(),
        VERBS => scripting
            .verbs
            .iter()
            .map(|verb| (verb.signature().to_string(), verb.says))
            .collect(),
        HANDLES => scripting
            .handles
            .iter()
            .map(|handle| (handle.name.to_owned(), handle.says))
            .collect(),
        PARTS => scripting
            .parts
            .iter()
            .map(|part| (part.name.to_owned(), part.says))
            .collect(),
        TOOLS_OF_ITS_OWN => scripting
            .of_tools
            .iter()
            .map(|verb| (verb.signature().to_string(), verb.says))
            .collect(),
        _ => Vec::new(),
    };

    if !lines.is_empty() {
        for (written, says) in lines {
            writeln!(said, "{written}: {says}").ok();
        }

        return Ok(json!({ "topic": topic, "says": said }).into());
    }

    let named: String = scripting
        .reference_of(topic)
        .ok_or_else(|| Refusal::NoSuchTopic {
            name: topic.to_owned(),
            near: Near::to(
                topic,
                SECTIONS
                    .into_iter()
                    .chain(hooks())
                    .chain(scripting.verb_names())
                    .chain(handles())
                    .chain(parts())
                    .chain(of_tools()),
            ),
        })?
        .lines()
        .filter(|line| !line.starts_with(TITLE_OF_AN_ANCHOR))
        .fold(String::new(), |text, line| text + line + "\n");

    Ok(json!({ "topic": topic, "says": named.trim() }).into())
}
