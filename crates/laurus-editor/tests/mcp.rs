use std::{
    collections::BTreeSet,
    env,
    f64::consts::SQRT_2,
    ffi::OsStr,
    fs,
    io::{BufRead, BufReader, Write},
    os::unix::fs::{PermissionsExt as _, symlink},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc::{Receiver, channel},
    thread,
    time::{Duration, Instant},
};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use glam::DVec3;
use laurus_asset::Plain;
use laurus_fuzz::Scratch as FuzzScratch;
use laurus_runtime::{Folders, GameToMod, WordTables, exported, hills_into};
use laurus_scene::{Id, Lamp, MaterialFile, Model, Place, Registry, Scene};
use serde_json::{Value, json};

const PROGRAM: &str = env!("CARGO_BIN_EXE_laurus-editor");
const ANSWERED_WITHIN: Duration = Duration::from_secs(180);
const REVISION: &str = "io.modelcontextprotocol/protocolVersion";
const WHAT_IT_CAN: &str = "io.modelcontextprotocol/clientCapabilities";
const SPOKEN: &str = "2026-07-28";
const NAME_OF_THE_PERSON: &str = "somebody-private";
const OAK: &str = "materials/oak.toml";
pub const STREET: &str = "scenes/street.toml";
const STREET_AT_FIRST: &str = "laurus = \"scene\"
version = 1

[entities.post]
place.at = [1.0, 0.0, 0.0]

[entities.lamp]
parent = \"post\"
place.at = [0.0, 3.0, 0.0]
lamp.lumens = 900.0
script.file = \"scripts/lamp.rhai\"

[entities.ball]
place.at = [0.0, 4.0, 0.0]
solid.shape = \"ball\"
body = {}

[entities.eyes]
place = { at = [0.0, 1.0, 5.0] }
view = {}
";
const YARD: &str = "laurus = \"scene\"
version = 1

[entities.tree]
place.at = [2.0, 0.0, 0.0]
";
const TIDY: f64 = 2e-3;
const SHELVES: &str = "scenes/shelves.toml";
const WITH_THINGS_IN_THE_AIR: &str = "laurus = \"scene\"
version = 1

[entities.ground]
model.file = \"models/ground.glb\"

[entities.table]
place.at = [0.0, 0.0, 0.0]
model.file = \"models/box.glb\"

[entities.cup]
name = \"The cup\"
place = { at = [0.1, 2.6, 0.1], scale = 0.25 }
model.file = \"models/box.glb\"

[entities.book]
place = { at = [0.0, 4.0, 0.0], scale = 0.5 }
model.file = \"models/box.glb\"

[entities.ramp]
place = { at = [6.0, 0.5, 0.0], roll = 20.0, scale = 3.0 }
model.file = \"models/box.glb\"

[entities.sled]
place = { at = [6.0, 6.0, 0.0], scale = 0.5 }
model.file = \"models/box.glb\"

[entities.kite]
name = \"The kite\"
place.at = [90.0, 5.0, 0.0]
model.file = \"models/box.glb\"

[entities.rules]
script.file = \"scripts/lamp.rhai\"

[entities.valley]
place.at = [5000.0, -20.0, 0.0]
region.reach = 60.0

[entities.meadow]
parent = \"valley\"
model.file = \"models/ground.glb\"

[entities.crate]
parent = \"valley\"
place.at = [3.0, 200.0, 2.0]
model.file = \"models/box.glb\"
";
const LAMP: &str = "let turns = 0;

fn begins() {
    print(\"the lamp is lit\");
}

fn each_frame(seconds) {
    turns += 1;

    if turns == 30 {
        nobody_knows_this();
    }
}
";

pub struct Scratch(PathBuf, FuzzScratch);

pub struct Client {
    program: Child,
    says: Option<ChildStdin>,
    hears: Receiver<String>,
    asked: u64,
    speaks_the_latest: bool,
}

fn where_drivers_keep_what_they_compiled() -> Option<PathBuf> {
    env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| Some(PathBuf::from(env::var_os("HOME")?).join(".cache")))
}

impl Scratch {
    pub fn made() -> Self {
        let inner = FuzzScratch::under(Path::new(env!("CARGO_TARGET_TMPDIR")), "mcp");
        let folder = inner.path(NAME_OF_THE_PERSON);

        let scratch = Self(folder, inner);

        for (file, text) in [
            (
                "project.toml",
                "laurus = \"project\"\nversion = 1\n\nname = \"Street\"\nopens = \"scenes/street.toml\"\n",
            ),
            (STREET, STREET_AT_FIRST),
            ("scenes/yard.toml", YARD),
            ("scripts/lamp.rhai", LAMP),
        ] {
            let path = scratch.project().join(file);

            fs::create_dir_all(path.parent().expect("a folder")).expect("a scratch folder");
            fs::write(path, text).expect("a scratch file");
        }

        scratch
    }

    pub fn project(&self) -> PathBuf {
        self.1.path(NAME_OF_THE_PERSON).join("orchard")
    }

    pub fn client(&self) -> Client {
        self.client_in(&[self.project().as_os_str()], &[])
    }

    fn folders(&self) -> Folders {
        Folders {
            sources: self.0.join("sources"),
            library: self.0.join("library"),
            settings: self.0.join("settings"),
            saves: self.0.join("saves"),
            upscalers: self.0.join("data"),
            packs: self.0.join("packs"),
        }
    }

    fn exports_a_game_that_takes_mods(&self) -> PathBuf {
        let program = self.0.join("program");
        let game = self.0.join("game");

        fs::write(
            self.project().join("project.toml"),
            "laurus = \"project\"\nversion = 1\nname = \"Street\"\nopens = \"scenes/street.toml\"\nrelease = \"1.0\"\ntakes_mods = true\n",
        )
        .expect("a project");
        fs::write(&program, "#!/bin/sh\n").expect("a program");
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755))
            .expect("a program that runs");
        exported(&self.project(), &game, &self.folders(), &program).expect("an export");

        game
    }

    pub fn client_without_a_card(&self) -> Client {
        self.client_in(
            &[self.project().as_os_str()],
            &[
                ("VK_DRIVER_FILES", "/dev/null"),
                ("VK_ICD_FILENAMES", "/dev/null"),
            ],
        )
    }

    fn client_in(&self, asked: &[&OsStr], surroundings: &[(&str, &str)]) -> Client {
        let mut program = Command::new(PROGRAM)
            .arg("--mcp")
            .args(asked)
            .current_dir(&self.0)
            .env("HOME", &self.0)
            .env("XDG_DATA_HOME", self.0.join("data"))
            .env("XDG_CONFIG_HOME", self.0.join("config"))
            .envs(where_drivers_keep_what_they_compiled().map(|kept| ("XDG_CACHE_HOME", kept)))
            .env_remove("LAURUS_LOG")
            .envs(surroundings.iter().copied())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("the editor");

        let says = program.stdin.take();
        let from = program.stdout.take().expect("its output");
        let (tell, hears) = channel();

        thread::spawn(move || {
            for line in BufReader::new(from).lines().map_while(Result::ok) {
                if tell.send(line).is_err() {
                    return;
                }
            }
        });

        Client {
            program,
            says,
            hears,
            asked: 0,
            speaks_the_latest: true,
        }
    }

    fn read(&self, file: &str) -> String {
        fs::read_to_string(self.project().join(file)).expect("a file of the project")
    }

    fn scene(&self) -> Scene {
        let registry = Registry::default();
        let text = fs::read_to_string(self.project().join(STREET)).expect("the scene");

        Scene::read(&text, &registry).expect("a scene")
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        self.program.kill().ok();
        self.program.wait().ok();
    }
}

impl Client {
    fn says(&mut self, line: &[u8]) {
        let says = self.says.as_mut().expect("its input is open");

        says.write_all(line).expect("its input");
        says.write_all(b"\n").expect("its input");
        says.flush().expect("its input");
    }

    fn hears(&self) -> Value {
        let line = self
            .hears
            .recv_timeout(ANSWERED_WITHIN)
            .expect("an answer in time");

        assert!(!line.contains(NAME_OF_THE_PERSON), "{line}");

        let message: Value = serde_json::from_str(&line).expect("one message on a line");

        assert_eq!(message["jsonrpc"], "2.0");

        message
    }

    fn asks(&mut self, method: &str, mut params: Value) -> u64 {
        self.asked += 1;

        if self.speaks_the_latest {
            params["_meta"] = json!({ REVISION: SPOKEN, WHAT_IT_CAN: {} });
        }

        let asked =
            json!({ "jsonrpc": "2.0", "id": self.asked, "method": method, "params": params });

        self.says(asked.to_string().as_bytes());
        self.asked
    }

    fn answer(&mut self, method: &str, params: Value) -> Value {
        let id = self.asks(method, params);
        let answer = self.hears();

        assert_eq!(answer["id"], id, "{answer}");

        answer
    }

    fn result(&mut self, method: &str, params: Value) -> Value {
        let answer = self.answer(method, params);

        assert_eq!(answer["result"]["resultType"], "complete", "{answer}");

        answer["result"].clone()
    }

    pub fn calls(&mut self, tool: &str, arguments: Value) -> Value {
        self.result(
            "tools/call",
            json!({ "name": tool, "arguments": arguments }),
        )
    }

    pub fn does(&mut self, tool: &str, arguments: Value) -> Value {
        let result = self.calls(tool, arguments);

        assert_eq!(result["isError"], false, "{result}");

        let told = result["structuredContent"].clone();
        let text = result["content"]
            .as_array()
            .and_then(|content| content.last()?["text"].as_str())
            .expect("the same as text");

        assert_eq!(
            serde_json::from_str::<Value>(text).expect("JSON"),
            told,
            "{text}"
        );

        told
    }

    pub fn is_refused(&mut self, tool: &str, arguments: Value) -> String {
        let result = self.calls(tool, arguments);

        assert_eq!(result["isError"], true, "{result}");

        result["content"][0]["text"]
            .as_str()
            .expect("why")
            .to_owned()
    }

    pub fn ends_well(mut self) {
        let began = Instant::now();

        drop(self.says.take());

        while began.elapsed() < ANSWERED_WITHIN {
            if let Some(ended) = self.program.try_wait().expect("the editor") {
                assert!(ended.success(), "{ended}");

                return;
            }

            thread::sleep(Duration::from_millis(5));
        }

        panic!("it goes on though nobody can ask anything");
    }
}

const RAISE: &str = r#"fn tool() {
    #{ name: "Raise", says: "Raises what is chosen.", takes: [
        #{ name: "by", kind: "number", says: "Metres", first: 1.0, least: 0, most: 10 },
        #{ name: "what", kind: "chosen" },
    ] }
}

fn runs(given) {
    if given.by == 3.0 { throw "not three"; }

    for id in given.what {
        set_parts(id, #{ place: #{ at: read_part(id, "place").at + vec(0, given.by, 0) } });
    }

    add(#{ id: free_id("mark") });
    print(`${given.what.len()} raised`);
}
"#;

const CAREFUL: &str = r#"fn tool() {
    #{ name: "Careful", takes: [#{ name: "lumens", kind: "whole", first: 40 }] }
}

fn runs(given) {
    warns("the lamp is dim");
    set_parts("lamp", #{ lamp: #{ lumens: given.lumens } });
    if given.lumens == 99 { delete("nobody"); }
}
"#;

fn id(text: &str) -> Id {
    Id::new(text).expect("an id")
}

fn three_changes() -> Value {
    json!({ "scene": STREET, "changes": [
        { "do": "set", "entities": ["post"], "parts": { "place": { "at": [5, 0, 0] } } },
        { "do": "set", "entities": ["lamp"], "parts": { "lamp": { "lumens": 40 } } },
        { "do": "place", "file": "scenes/yard.toml", "id": "yard", "under": "post" },
    ] })
}

#[test]
fn a_client_of_the_latest_revision_asks_at_once_and_one_of_an_older_shakes_hands_first() {
    let scratch = Scratch::made();
    let mut client = scratch.client();

    let discovered = client.result("server/discover", json!({}));
    let listed = client.result("tools/list", json!({}));
    let unknown = client.answer("resources/list", json!({}));

    assert_eq!(discovered["supportedVersions"], json!([SPOKEN]));
    assert_eq!(
        discovered["_meta"]["io.modelcontextprotocol/serverInfo"]["name"],
        "laurus"
    );
    assert_eq!(listed["cacheScope"], "public");
    assert_eq!(unknown["error"]["code"], -32_601);

    for tool in listed["tools"].as_array().expect("tools") {
        assert_eq!(tool["inputSchema"]["type"], "object", "{tool}");
        assert!(tool["annotations"]["readOnlyHint"].is_boolean(), "{tool}");
    }

    client.says(
        json!({ "jsonrpc": "2.0", "id": "later", "method": "tools/list", "params": { "_meta": {
            REVISION: "2031-01-01", WHAT_IT_CAN: {},
        } } })
        .to_string()
        .as_bytes(),
    );

    let later = client.hears();

    assert_eq!(later["error"]["code"], -32_022);
    assert_eq!(later["error"]["data"]["supported"], json!([SPOKEN]));

    client.ends_well();

    let mut older = scratch.client();

    older.speaks_the_latest = false;

    let too_soon = older.answer("tools/list", json!({}));
    let shaken = older.result(
        "initialize",
        json!({ "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "a", "version": "1" } }),
    );

    older.says(b"{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}");

    let ping = older.answer("ping", json!({}));
    let project = older.does("read_project", json!({}));

    assert_eq!(too_soon["error"]["code"], -32_602);
    assert_eq!(shaken["protocolVersion"], "2025-06-18");
    assert_eq!(shaken["serverInfo"]["name"], "laurus");
    assert!(ping["result"].is_object());
    assert_eq!(project["opens"], STREET);

    older.ends_well();
}

#[test]
fn a_change_of_three_entities_is_undone_by_one_undo_and_one_that_is_refused_changes_none() {
    let scratch = Scratch::made();
    let mut client = scratch.client();
    let everything = json!({ "scene": STREET, "ids": ["post", "lamp"] });

    let before = client.does("read_entities", everything.clone());
    let changed = client.does("change_scene", three_changes());
    let after = client.does("read_entities", everything.clone());

    assert_eq!(changed["scene"]["is_unsaved"], true);
    assert_eq!(
        after["entities"][1]["parts"]["place"]["at"],
        json!([5, 0, 0])
    );
    assert_eq!(
        after["entities"][0]["stands_in_the_scene"]["at"],
        json!([5, 3, 0])
    );

    let refused = client.is_refused(
        "change_scene",
        json!({ "scene": STREET, "changes": [
            { "do": "delete", "entities": ["post"] },
            { "do": "set", "entities": ["bal"], "parts": { "place": { "at": [0, 0, 0] } } },
        ] }),
    );

    assert!(refused.contains("change 2 of 2"), "{refused}");
    assert!(refused.contains("near it: ball"), "{refused}");
    assert_eq!(client.does("read_entities", everything.clone()), after);

    let undone = client.does("undo", json!({ "scene": STREET }));

    assert_eq!(undone["scene"]["is_unsaved"], false);
    assert_eq!(undone["scene"]["undo_would_undo"], Value::Null);
    assert_eq!(client.does("read_entities", everything.clone()), before);

    client.does("redo", json!({ "scene": STREET }));

    assert_eq!(client.does("read_entities", everything), after);

    client.ends_well();
}

#[test]
fn an_entity_is_hung_right_before_or_after_another_and_what_cannot_be_is_refused() {
    let scratch = Scratch::made();
    let mut client = scratch.client();
    let hang = |given: Value| {
        let mut change = json!({ "do": "hang" });

        change
            .as_object_mut()
            .expect("a change")
            .extend(given.as_object().expect("arguments").clone());

        json!({ "scene": STREET, "changes": [change] })
    };

    client.does(
        "change_scene",
        hang(json!({ "entities": ["post"], "before": "ball" })),
    );
    client.does(
        "change_scene",
        hang(json!({ "entities": ["eyes"], "after": "lamp", "under": "post" })),
    );

    for (given, why) in [
        (
            json!({ "entities": ["eyes"], "before": "lamp", "after": "ball" }),
            "not both taken",
        ),
        (
            json!({ "entities": ["ball"], "before": "ball" }),
            "beside itself",
        ),
        (
            json!({ "entities": ["ball"], "before": "lamp", "under": "eyes" }),
            "does not hang from",
        ),
        (
            json!({ "entities": ["post"], "after": "lamp" }),
            "hang from itself",
        ),
        (
            json!({ "entities": ["post"], "after": "bal" }),
            "near it: ball",
        ),
    ] {
        let refused = client.is_refused("change_scene", hang(given));

        assert!(refused.contains(why), "{refused}");
    }

    client.does("save_scene", json!({ "scene": STREET }));

    let scene = scratch.scene();
    let hung = |under: Option<&Id>| {
        scene
            .siblings(under)
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
    };

    assert_eq!(hung(None), ["post", "ball"]);
    assert_eq!(hung(Some(&id("post"))), ["lamp", "eyes"]);

    client.ends_well();
}

#[test]
fn a_save_after_an_id_changed_says_first_which_scenes_still_say_it_and_renames_or_leaves_it_there()
{
    const TOWN: &str = "laurus = \"scene\"
version = 1

[entities.street]
from = \"street.toml\"

[entities.\"street/lamp\"]
lamp.lumens = 40.0
";

    let scratch = Scratch::made();
    let town = scratch.project().join("scenes/town.toml");

    fs::write(&town, TOWN).expect("a town");

    let mut client = scratch.client();
    let renames = |client: &mut Client, id: &str, anew: &str| {
        client.does(
            "change_scene",
            json!({
                "scene": STREET,
                "changes": [{ "do": "rename", "entities": [id], "id": anew }],
            }),
        );
    };

    renames(&mut client, "lamp", "lantern");

    let refused = client.is_refused("save_scene", json!({ "scene": STREET }));

    assert!(refused.contains("scenes/town.toml"), "{refused}");
    assert_eq!(scratch.read(STREET), STREET_AT_FIRST);

    let left = client.does(
        "save_scene",
        json!({ "scene": STREET, "elsewhere": "leave" }),
    );

    assert_eq!(
        left["ids_before_still_named_in"][0]["in"],
        "scenes/town.toml"
    );
    assert_eq!(scratch.read("scenes/town.toml"), TOWN);

    renames(&mut client, "lantern", "lamp");
    client.does("save_scene", json!({ "scene": STREET }));
    renames(&mut client, "lamp", "torch");

    let renamed = client.does(
        "save_scene",
        json!({ "scene": STREET, "elsewhere": "rename" }),
    );

    assert_eq!(renamed["renamed_in"], json!(["scenes/town.toml"]));

    let town: Scene =
        Scene::read(&scratch.read("scenes/town.toml"), &Registry::default()).expect("the town");

    assert_eq!(
        town.entities[&id("street/torch")]
            .part::<Lamp>()
            .expect("a lamp")
            .lumens,
        40.0
    );

    client.ends_well();
}

#[test]
fn what_differs_from_a_prefab_is_told_taken_back_written_in_and_parted_from() {
    const YARD_FILE: &str = "scenes/yard.toml";

    let scratch = Scratch::made();
    let mut client = scratch.client();
    let changes = |changes: Value| json!({ "scene": STREET, "changes": changes });
    let read = |client: &mut Client, ids: &[&str]| {
        client.does("read_entities", json!({ "scene": STREET, "ids": ids }))["entities"].clone()
    };
    let turns = |id: &str| json!({ "do": "set", "entities": [id], "parts": { "place": { "bearing": 30 } } });

    client.does(
        "change_scene",
        changes(json!([
            { "do": "place", "file": YARD_FILE, "id": "yard" },
            { "do": "place", "file": YARD_FILE, "id": "court" },
        ])),
    );

    let inside = "yard/tree";
    let elsewhere = "court/tree";

    client.does(
        "change_scene",
        changes(json!([
            turns(inside),
            { "do": "rename", "entities": [inside], "name": "Turned" },
            { "do": "add", "id": "bench", "under": "yard" },
        ])),
    );

    let told = read(&mut client, &["yard", inside, "bench", "court"]);
    let of = |id: &str| {
        let all = told.as_array().expect("entities");

        all.iter().find(|one| one["id"] == id).expect("it is there")
    };

    assert_eq!(
        of("yard")["differs_from_its_prefab"],
        json!({ "entities": { inside: ["name", "place.bearing"] }, "added": ["bench"] })
    );
    assert!(of(inside)["its_prefab_says_instead"]["place.bearing"].is_null());
    assert_eq!(of("bench")["added_to"], "yard");
    assert!(of("court").get("differs_from_its_prefab").is_none());

    client.does(
        "change_scene",
        changes(json!([
            { "do": "take_back", "entities": [inside], "differences": ["name"] },
        ])),
    );

    let refused = client.is_refused(
        "change_scene",
        changes(json!([
            { "do": "take_back", "entities": [inside], "differences": ["name"] },
        ])),
    );

    assert!(refused.contains("what differs: place.bearing"), "{refused}");

    client.does(
        "change_scene",
        changes(json!([{ "do": "write_in", "entities": ["yard"] }])),
    );

    let told = read(&mut client, &[elsewhere]);

    assert_eq!(told[0]["parts"]["place"]["bearing"], 30);
    assert!(!scratch.read(YARD_FILE).contains("bearing = 30"));

    client.does(
        "change_scene",
        changes(json!([{ "do": "part_from_prefab", "entities": ["yard"] }])),
    );
    client.does("save_scene", json!({ "scene": STREET }));

    let scene = scratch.scene();

    assert!(scratch.read(YARD_FILE).contains("30"));
    assert!(scratch.read(YARD_FILE).contains("bench"));
    assert_eq!(scene.entities[&id("yard")].from, None);
    assert!(scene.entities.contains_key(&id("yard-bench")));
    assert!(scene.entities[&id("court")].from.is_some());

    let refused = client.is_refused(
        "change_scene",
        changes(json!([{ "do": "write_in", "entities": ["court"] }])),
    );

    assert!(refused.contains("as its prefab says"), "{refused}");

    client.ends_well();
}

#[test]
fn what_is_added_or_placed_stands_right_before_or_after_the_sibling_named() {
    let scratch = Scratch::made();
    let mut client = scratch.client();
    let changes = |changes: Value| json!({ "scene": STREET, "changes": changes });

    client.does(
        "change_scene",
        changes(json!([
            { "do": "add", "id": "able", "parts": { "panel": { "rank": 3 } } },
            { "do": "add", "id": "baker", "after": "able", "parts": { "panel": { "rank": 9 } } },
            { "do": "add", "id": "zinnia", "before": "ball" },
            { "do": "place", "file": "scenes/yard.toml", "id": "yard", "after": "ball" },
            { "do": "add", "id": "chain", "after": "lamp", "under": "post" },
        ])),
    );

    for (change, why) in [
        (
            json!({ "do": "add", "id": "new", "before": "lamp", "after": "ball" }),
            "not both taken",
        ),
        (
            json!({ "do": "add", "id": "new", "before": "lamp", "under": "ball" }),
            "does not hang from",
        ),
        (
            json!({ "do": "place", "file": "scenes/yard.toml", "after": "bal" }),
            "near it: ball",
        ),
    ] {
        let refused = client.is_refused("change_scene", changes(json!([change])));

        assert!(refused.contains(why), "{refused}");
    }

    client.does("save_scene", json!({ "scene": STREET }));

    let scene = scratch.scene();
    let hung = |under: Option<&Id>| {
        scene
            .siblings(under)
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
    };

    assert_eq!(
        hung(None),
        ["able", "baker", "zinnia", "ball", "yard", "eyes", "post"]
    );
    assert_eq!(hung(Some(&id("post"))), ["lamp", "chain"]);
    assert_eq!(
        scene.entities[&id("baker")].parts["panel"]["rank"].as_float(),
        Some(3.0)
    );

    client.ends_well();
}

#[test]
fn what_is_saved_is_read_by_others_and_what_others_wrote_is_kept() {
    let scratch = Scratch::made();
    let mut client = scratch.client();
    let path = scratch.project().join(STREET);

    client.does("change_scene", three_changes());

    assert_eq!(
        fs::read_to_string(&path).expect("the scene"),
        STREET_AT_FIRST,
        "nothing is written before it is saved"
    );

    let by_another = STREET_AT_FIRST.replace("[0.0, 4.0, 0.0]", "[0.0, 9.0, 0.0]");

    fs::write(&path, by_another).expect("another program writes");

    let saved = client.does("save_scene", json!({ "scene": STREET }));
    let scene = scratch.scene();

    let place = |of: &str| scene.entities[&id(of)].part::<Place>().expect("a place").at;

    assert_eq!(saved["written"], true);
    assert_eq!(place("post"), [5.0, 0.0, 0.0]);
    assert_eq!(place("ball"), [0.0, 9.0, 0.0]);
    assert_eq!(
        scene.entities[&id("lamp")]
            .part::<Lamp>()
            .expect("a lamp")
            .lumens,
        40.0
    );
    assert_eq!(
        scene.entities[&id("yard")].from.as_deref(),
        Some("scenes/yard.toml")
    );

    client.ends_well();
}

#[test]
fn a_path_out_of_the_project_is_refused_and_nothing_tells_where_it_lies() {
    let scratch = Scratch::made();
    let mut client = scratch.client();
    let elsewhere = scratch.0.join("elsewhere.toml");

    fs::write(&elsewhere, STREET_AT_FIRST).expect("a scene elsewhere");
    symlink(&elsewhere, scratch.project().join("linked.toml")).expect("a link");
    symlink(&scratch.0, scratch.project().join("above")).expect("a link");

    for scene in [
        "../elsewhere.toml",
        "scenes/../../elsewhere.toml",
        "/etc/passwd",
        "linked.toml",
        "above/elsewhere.toml",
        "",
    ] {
        let refused = client.is_refused("open_scene", json!({ "scene": scene }));

        assert!(refused.contains("out of the project"), "{scene}: {refused}");
    }

    let placed = client.is_refused(
        "change_scene",
        json!({ "scene": STREET, "changes": [{ "do": "place", "file": "above/elsewhere.toml" }] }),
    );
    let script = client.is_refused("check_script", json!({ "file": "../lamp.rhai" }));
    let itself = client.is_refused(
        "change_scene",
        json!({ "scene": STREET, "changes": [{ "do": "place", "file": STREET }] }),
    );
    let missing = client.is_refused("open_scene", json!({ "scene": "scenes/stret.toml" }));

    fs::write(
        scratch.project().join("scenes/yard.toml"),
        "nothing of a scene",
    )
    .expect("a file");

    let broken = client.is_refused("open_scene", json!({ "scene": "scenes/yard.toml" }));

    assert!(placed.contains("out of the project"), "{placed}");
    assert!(script.contains("out of the project"), "{script}");
    assert!(itself.contains("would hold itself"), "{itself}");
    assert!(missing.contains("near it: scenes/street.toml"), "{missing}");
    assert!(broken.contains("yard.toml"), "{broken}");

    client.ends_well();
}

#[test]
fn a_message_that_is_huge_broken_or_deep_is_refused_and_the_next_is_answered() {
    let scratch = Scratch::made();
    let mut client = scratch.client();

    let huge = vec![b'a'; 5 << 20];
    let deep = [b"[".repeat(200_000), b"]".repeat(200_000)].concat();

    for (line, code) in [
        (huge.as_slice(), -32_600),
        (deep.as_slice(), -32_700),
        (b"{\"jsonrpc\": \"2.0\", ", -32_700),
        (b"\xff\xfe\x00", -32_700),
        (b"[]", -32_600),
        (
            b"{\"jsonrpc\":\"2.0\",\"id\":null,\"method\":\"tools/list\"}",
            -32_600,
        ),
    ] {
        client.says(line);

        let refused = client.hears();

        assert_eq!(refused["error"]["code"], code, "{refused}");
        assert!(refused.get("id").is_none(), "{refused}");
    }

    client.says(b"");
    client.says(b"{\"jsonrpc\":\"2.0\",\"method\":\"notifications/anything\"}");

    let project = client.does("read_project", json!({ "kind": "scene" }));

    assert_eq!(project["found"], 2);

    client.ends_well();
}

#[test]
fn requests_are_answered_in_order_and_one_called_off_is_not_answered() {
    let scratch = Scratch::made();
    let mut client = scratch.client();

    let plays = client.asks(
        "tools/call",
        json!({ "name": "play", "arguments": { "scene": STREET, "seconds": 120 } }),
    );
    let called_off = client.asks("tools/list", json!({}));
    let next = client.asks("server/discover", json!({}));

    for id in [plays, called_off] {
        client.says(
            json!({ "jsonrpc": "2.0", "method": "notifications/cancelled", "params": { "requestId": id } })
                .to_string()
                .as_bytes(),
        );
    }

    let answer = client.hears();

    assert_eq!(answer["id"], next, "{answer}");

    let first = client.asks("tools/list", json!({}));
    let second = client.asks("server/discover", json!({}));

    assert_eq!(client.hears()["id"], first);
    assert_eq!(client.hears()["id"], second);

    client.ends_well();
}

#[test]
fn what_a_play_cost_is_told_when_asked_and_a_slow_script_is_named_by_its_system() {
    let scratch = Scratch::made();
    let mut client = scratch.client_without_a_card();
    let slow = "fn each_step(seconds) { let sum = 0; for at in 0..20000 { sum += at; } }";

    let asked = client.does(
        "play",
        json!({ "scene": STREET, "seconds": 1, "script": slow, "costs": true }),
    );
    let unasked = client.does("play", json!({ "scene": STREET, "seconds": 1 }));

    let costs = &asked["costs"];
    let costliest = &costs["milliseconds_by_thread"]["named"][0];

    assert!(unasked["costs"].is_null(), "{unasked}");
    assert_eq!(costs["frames_counted"], 30, "{costs}");
    assert_eq!(costs["frames_left_out"], 30, "{costs}");
    assert_eq!(costliest["name"], "scripts_each_step", "{costs}");
    assert!(
        costliest["median"].as_f64().is_some_and(|took| took > 0.0),
        "{costs}"
    );
    assert!(costs["no_card"].is_string(), "{costs}");
    assert!(costs["milliseconds_by_pass"].is_null(), "{costs}");
    assert!(
        costs["there_is"]["entities"]
            .as_u64()
            .is_some_and(|all| all > 0),
        "{costs}"
    );

    let script = &costs["scripts"]["named"][0];

    assert_eq!(script["hook"], "each_step", "{costs}");
    assert_eq!(script["frames"], 30, "{costs}");
    assert!(
        script["most_operations"]
            .as_u64()
            .is_some_and(|operations| operations > 20_000),
        "{costs}"
    );
    assert!(
        script["median"].as_f64().is_some_and(|took| took > 0.0),
        "{costs}"
    );

    client.ends_well();
}

#[test]
fn a_capture_shows_the_sounds_of_a_played_game_and_a_script_there_is_told_of_them() {
    if env::var("LAURUS_GPU").as_deref() == Ok("skip") {
        return;
    }

    let scratch = Scratch::made();
    let mut client = scratch.client();

    client.does(
        "change_scene",
        json!({ "scene": STREET, "changes": [
            { "do": "add", "id": "hums", "parts": {
                "place": { "at": [0, 1, 0] },
                "sound": {},
            } },
        ] }),
    );

    let mut captured = |mut shot: Value| {
        shot["scene"] = json!(STREET);
        shot["width"] = json!(96);
        shot["height"] = json!(64);
        shot["after_seconds"] = json!(0.1);

        let result = client.calls("capture", shot);

        assert_eq!(result["isError"], false, "{result}");

        (
            picture_of(&result),
            result["structuredContent"]["played_seconds"].clone(),
        )
    };

    let (plain, _) = captured(json!({}));
    let (shown, lasted) = captured(json!({ "aspect": "sounds" }));
    let played = client.does(
        "play",
        json!({
            "scene": STREET,
            "seconds": 1,
            "looks": [{ "at": 1, "aspect": "sounds" }],
            "script": "fn begins() { what_is_heard(); }",
        }),
    );

    assert_ne!(plain, shown);
    assert_eq!(lasted, 0.5);
    assert!(played["log"].to_string().contains("hums"), "{played}");

    let asked = json!({
        "scene": STREET,
        "seconds": 1,
        "script": "fn begins() { what_is_heard(); }",
    });
    let unlooked = client.does("play", asked.clone());

    assert!(unlooked["log"].to_string().contains("hums"), "{unlooked}");
    assert!(
        unlooked["what_is_heard_not_answered"].is_null(),
        "{unlooked}"
    );

    client.does("save_scene", json!({ "scene": STREET }));
    client.ends_well();

    let mut unheard = scratch.client_without_a_card();

    let told = unheard.does("play", asked);

    assert!(
        told["what_is_heard_not_answered"]
            .as_str()
            .is_some_and(|why| why.contains("no graphics card")),
        "{told}"
    );

    unheard.ends_well();
}

#[test]
fn what_is_played_hands_back_its_log_its_faults_and_what_became_of_an_entity() {
    let scratch = Scratch::made();
    let mut client = scratch.client();

    let played = client.does(
        "play",
        json!({
            "scene": STREET,
            "seconds": 1,
            "read": ["ball", "lamp"],
            "script": "fn begins() { print(\"tried out\"); let post = find(\"post\"); post.place.at = vec(7, 0, 0); }",
        }),
    );
    let still = client.does("read_entities", json!({ "scene": STREET, "ids": ["ball"] }));
    let wrong = client.is_refused(
        "play",
        json!({ "scene": STREET, "seconds": 1, "script": "fn begins( {" }),
    );

    let log = played["log"].to_string();
    let fell = played["entities_after"][0]["parts"]["place"]["at"][1]
        .as_f64()
        .expect("a height");

    assert_eq!(played["ended"], "after the seconds asked for");
    assert!(log.contains("the lamp is lit"), "{log}");
    assert!(log.contains("tried out"), "{log}");
    assert_eq!(played["script_faults"][0]["entity"], "lamp", "{played}");
    assert!(
        played["script_faults"][0]["says"]
            .as_str()
            .is_some_and(|says| says.contains("nobody_knows_this")),
        "{played}"
    );
    assert!(fell < 1.0, "{fell}");
    assert_eq!(played["entities_after"][1]["script_keeps"]["turns"], 30);
    assert_eq!(
        still["entities"][0]["parts"]["place"]["at"],
        json!([0, 4, 0])
    );
    assert!(wrong.contains("1:"), "{wrong}");

    client.ends_well();
}

#[test]
fn what_a_story_and_a_cutscene_say_is_told_in_the_answer_of_a_play() {
    let scratch = Scratch::made();

    for (file, text) in [
        (
            "talk/people.toml",
            "laurus = \"cast\"\nversion = 1\n[people.watchman]\nname = \"Watchman\"\n",
        ),
        (
            "talk/halt.toml",
            "laurus = \"story\"\nversion = 1\ncast = \"talk/people.toml\"\nbegins = \"greets\"\n\n\
             [nodes.greets]\nis = \"talk\"\nx = 0.0\ny = 0.0\nlines = [\n    \
             { who = \"watchman\", says = \"Halt.\", seconds = 0.5, goes_on = true },\n    \
             { says = \"The gate is shut.\", seconds = 5.0, goes_on = true },\n]\n",
        ),
        (
            "scenes/talk.toml",
            "laurus = \"scene\"\nversion = 1\n\n\
             [entities.talk]\nstory = { file = \"talk/halt.toml\", plays = true }\n\n\
             [entities.film]\ncutscene = { plays = true, lasts = 3.0 }\n\n\
             [entities.words]\nparent = \"film\"\n\
             line = { begins = 1.0, lasts = 0.5, says = \"Night fell.\" }\n",
        ),
    ] {
        let path = scratch.project().join(file);

        fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
        fs::write(path, text).expect("a file");
    }

    let mut client = scratch.client();

    let played = client.does("play", json!({ "scene": "scenes/talk.toml", "seconds": 2 }));
    let silent = client.does("play", json!({ "scene": STREET, "seconds": 1 }));

    let said = played["said"].as_array().expect("lines");
    let told: Vec<_> = said
        .iter()
        .map(|line| (line["who"].as_str(), line["says"].as_str()))
        .collect();
    let at: Vec<f64> = said.iter().filter_map(|line| line["at"].as_f64()).collect();

    assert_eq!(
        told,
        [
            (Some("Watchman"), Some("Halt.")),
            (None, Some("The gate is shut.")),
            (None, Some("Night fell.")),
        ],
        "{played}"
    );
    assert!(at[0] < 0.1, "{at:?}");
    assert!((0.4..0.7).contains(&at[1]), "{at:?}");
    assert!((0.9..1.2).contains(&at[2]), "{at:?}");
    assert!(silent["said"].is_null(), "{silent}");

    client.ends_well();
}

#[test]
fn a_game_that_is_played_takes_changes_by_the_field_and_the_scene_is_left_as_it_was() {
    let scratch = Scratch::made();
    let mut client = scratch.client();

    let played = client.does(
        "play",
        json!({
            "scene": STREET,
            "seconds": 0.5,
            "read": ["ball", "lantern", "post"],
            "changes_after_seconds": 0.4,
            "changes": [
                { "do": "set", "entities": ["ball"], "parts": { "lamp": { "lumens": 5 } } },
                { "do": "set", "entities": ["lamp"], "parts": { "lamp": { "lumens": 70 } } },
                { "do": "rename", "entities": ["lamp"], "id": "lantern" },
                { "do": "delete", "entities": ["eyes"] },
            ],
        }),
    );
    let still = client.does(
        "read_entities",
        json!({ "scene": STREET, "ids": ["ball", "lamp", "eyes"] }),
    );
    let undo = client.is_refused("undo", json!({ "scene": STREET }));
    let wrong = client.is_refused(
        "play",
        json!({ "scene": STREET, "seconds": 1, "changes": [{ "do": "delete", "entities": ["nobody"] }] }),
    );

    let [ball, lantern] = [0, 1].map(|at| &played["entities_after"][at]);
    let fell = ball["parts"]["place"]["at"][1].as_f64().expect("a height");

    assert_eq!(played["took_the_changes"], true, "{played}");
    assert_eq!(played["entities_each_made_or_renamed"][2][0], "lantern");
    assert!((2.0..3.5).contains(&fell), "it fell all the while: {fell}");
    assert_eq!(ball["parts"]["lamp"]["lumens"], 5);
    assert_eq!(lantern["parts"]["lamp"]["lumens"], 70);
    assert!(
        lantern["script_keeps"]["turns"].as_u64() > Some(28),
        "its script went on: {lantern}"
    );
    assert_eq!(still["entities"].as_array().map(Vec::len), Some(3));
    assert_eq!(still["entities"][0]["parts"]["lamp"], Value::Null);
    assert!(
        undo.contains("nothing") || undo.contains("Nothing"),
        "{undo}"
    );
    assert!(wrong.contains("nobody"), "{wrong}");

    client.ends_well();
}

fn size_of_a_png(png: &[u8]) -> [usize; 2] {
    let picture = laurus_asset::decoded(png).expect("a picture");

    [picture.width as usize, picture.height as usize]
}

#[test]
fn a_captured_picture_is_of_the_size_asked_for_and_shows_what_was_not_saved() {
    if env::var("LAURUS_GPU").as_deref() == Ok("skip") {
        return;
    }

    let scratch = Scratch::made();
    let mut client = scratch.client();
    let shot = json!({ "scene": STREET, "width": 96, "height": 64 });

    let captured = |client: &mut Client| {
        let result = client.calls("capture", shot.clone());

        picture_of(&result)
    };

    let before = captured(&mut client);

    client.does(
        "change_scene",
        json!({ "scene": STREET, "changes": [{ "do": "set", "parts": { "sky": { "sun_height": 60 } } }] }),
    );

    let after = captured(&mut client);

    assert_eq!(size_of_a_png(&before), [96, 64]);
    assert_eq!(size_of_a_png(&after), [96, 64]);
    assert_ne!(before, after);
    assert!(
        !Path::new(&scratch.project())
            .join("scenes/street.png")
            .exists()
    );

    client.does(
        "change_scene",
        json!({ "scene": STREET, "changes": [
            { "do": "place", "file": "scenes/yard.toml", "id": "yard" },
            { "do": "set", "entities": ["post"], "parts": { "motion": {} } },
        ] }),
    );

    let played = client.does(
        "play",
        json!({ "scene": STREET, "seconds": 0.1, "read": ["yard/tree"] }),
    );

    assert_eq!(played["models_and_grounds_were_brought"], true);
    assert_eq!(
        played["entities_after"][0]["stands_in_the_scene"]["at"],
        json!([2, 0, 0])
    );

    let nowhere = client.is_refused("capture", json!({ "scene": STREET, "view": "eye" }));

    assert!(nowhere.contains("near it: eyes"), "{nowhere}");

    client.ends_well();
}

#[test]
fn a_capture_shows_where_walkers_can_stand_over_a_scene_edited_and_one_that_plays_and_not_after() {
    if env::var("LAURUS_GPU").as_deref() == Ok("skip") {
        return;
    }

    let scratch = Scratch::made();
    let mut client = scratch.client();

    client.does(
        "change_scene",
        json!({ "scene": STREET, "changes": [
            { "do": "add", "id": "floor", "parts": {
                "place": { "at": [0, -0.5, 0] },
                "solid": { "size": [12, 1, 12] },
            } },
            { "do": "add", "id": "guard", "parts": {
                "place": { "at": [3, 0, 0] },
                "walker": {},
                "navigates": {},
            } },
        ] }),
    );

    let mut captured = |mut shot: Value| {
        shot["scene"] = json!(STREET);
        shot["width"] = json!(96);
        shot["height"] = json!(64);

        let result = client.calls("capture", shot);

        assert_eq!(result["isError"], false, "{result}");

        let png = result["content"][0]["data"].as_str().expect("its data");
        let png = STANDARD.decode(png).expect("base64");
        let picture = laurus_asset::decoded(&png).expect("a picture");

        (picture.pixels, result["structuredContent"].clone())
    };

    let (plain, told_plain) = captured(json!({}));
    let (still, told_still) = captured(json!({ "aspect": "navigation" }));
    let (again, _) = captured(json!({}));
    let (played, told_played) = captured(json!({ "aspect": "navigation", "after_seconds": 0.1 }));

    let apart = |shown: &[[u8; 4]]| {
        shown
            .iter()
            .zip(&plain)
            .filter(|(one, other)| (0..3).any(|part| one[part].abs_diff(other[part]) > 12))
            .count()
    };

    assert!(apart(&still) > 200, "{}", apart(&still));
    assert!(apart(&played) > 200, "{}", apart(&played));
    assert_eq!(apart(&again), 0);
    assert_eq!(told_plain["frames"], 64);
    assert!(
        told_plain["grain_left_in_steps_of_255"].is_f64(),
        "{told_plain}"
    );
    assert_eq!(told_still["aspect"], "navigation");
    assert_eq!(told_still["played_seconds"], 0.0);
    assert_eq!(told_played["played_seconds"], 2.5);

    client.ends_well();
}

#[test]
fn a_material_written_as_it_is_described_is_among_the_files_and_worn() {
    let scratch = Scratch::made();
    let mut client = scratch.client();

    let listed = client.does("describe_parts", json!({}));
    let described = client.does("describe_parts", json!({ "parts": ["material"] }));
    let begins = described["parts"][0]["the_file_begins"]
        .as_str()
        .expect("how the file begins");
    let fields = described["parts"][0]["fields"].as_array().expect("fields");

    assert!(
        listed["parts"]
            .as_array()
            .expect("parts")
            .iter()
            .any(|part| part["part"] == "material")
    );
    assert!(
        fields
            .iter()
            .any(|field| field["field"] == "roughness" && field["unsaid_it_is"] == 1)
    );

    let oak = format!("{begins}\nroughness = 0.25\n");
    let path = scratch.project().join(OAK);

    assert!(MaterialFile::read(&oak).is_ok_and(|oak| oak.has_said("roughness")));

    fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
    fs::write(path, oak).expect("a material");

    let found = client.does("read_project", json!({ "kind": "material" }));

    client.does(
        "change_scene",
        json!({
            "scene": STREET,
            "changes": [{ "do": "set", "entities": ["post"], "parts": { "model": { "file": "models/post.glb", "wears": OAK } } }],
        }),
    );
    client.does("save_scene", json!({ "scene": STREET }));

    let scene = scratch.scene();
    let model = scene.entities[&id("post")]
        .part::<Model>()
        .expect("a model");

    assert!(found.to_string().contains(OAK), "{found}");
    assert_eq!(model.wears, OAK);

    client.ends_well();
}

#[test]
fn a_material_is_made_of_nodes_by_its_file_and_what_is_wrong_with_one_is_told_at_its_node() {
    const STONE: &str = "materials/stone.toml";

    if env::var("LAURUS_GPU").as_deref() == Ok("skip") {
        return;
    }

    let scratch = Scratch::made();
    let mut client = scratch.client();

    let described = client.does("describe_parts", json!({ "parts": ["nodes"] }));
    let nodes = &described["parts"][0];
    let example = nodes["an_example"].as_str().expect("an example");
    let is_a_sort = |name: &str| {
        let mut sorts = nodes["sorts"].as_array().expect("sorts").iter();

        sorts.any(|sort| sort["is"] == name)
    };

    assert!(is_a_sort("cells") && is_a_sort("layer"));

    let path = scratch.project().join(STONE);
    let models = scratch.project().join("models");

    fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
    fs::create_dir_all(&models).expect("a folder");
    fs::write(models.join("box.glb"), Plain::Box.as_glb()).expect("a model");
    fs::write(&path, example).expect("a material");

    client.does(
        "change_scene",
        json!({
            "scene": STREET,
            "changes": [{ "do": "set", "entities": ["post"], "parts": { "model": { "file": "models/box.glb", "wears": STONE } } }],
        }),
    );

    let shot = json!({ "scene": STREET, "width": 64, "height": 64 });
    let is_told_wrong = |told: &Value| told["log"].to_string().contains(STONE);

    let right = client.does("capture", shot.clone());

    assert!(!is_told_wrong(&right), "{}", right["log"]);

    let wrong = example.replace("surface = \"look\"", "surface = \"lock\"");

    fs::write(&path, wrong).expect("a material");

    let began = Instant::now();
    let told = loop {
        let told = client.does("capture", shot.clone());

        if is_told_wrong(&told) {
            break told;
        }

        assert!(began.elapsed() < ANSWERED_WITHIN, "{told}");
    };

    assert!(told["log"].to_string().contains("lock"), "{}", told["log"]);

    client.ends_well();
}

#[test]
fn the_slots_of_a_model_that_is_brought_in_are_told_with_what_each_wears() {
    if env::var("LAURUS_GPU").as_deref() == Ok("skip") {
        return;
    }

    let scratch = Scratch::made();
    let models = scratch.project().join("models");

    fs::create_dir_all(&models).expect("a folder");
    fs::write(models.join("box.glb"), Plain::Box.as_glb()).expect("a model");

    let mut client = scratch.client();

    client.does(
        "change_scene",
        json!({ "scene": STREET, "changes": [
            { "do": "set", "entities": ["post"], "parts": { "model": { "file": "models/box.glb" } } },
        ] }),
    );

    let reads = json!({ "scene": STREET, "ids": ["post"] });
    let before = client.does("read_entities", reads.clone());
    let captured = client.calls(
        "capture",
        json!({ "scene": STREET, "width": 64, "height": 64 }),
    );
    let plain = client.does("read_entities", reads.clone());

    let name = plain["entities"][0]["slots"][0]["name"]
        .as_str()
        .expect("a slot")
        .to_owned();
    let mut wearing = |wears: String| {
        client.does(
            "change_scene",
            json!({ "scene": STREET, "changes": [
                { "do": "set", "entities": ["post"], "parts": { "model": { "wears": wears } } },
            ] }),
        );

        client.does("read_entities", reads.clone())["entities"][0]["slots"].clone()
    };

    let dressed = wearing(format!("{name}: materials/red.toml"));
    let outside = wearing(format!("{name}: /somewhere/else.toml"));

    assert_eq!(captured["isError"], false, "{captured}");
    assert!(before["entities"][0]["slots"].is_null(), "{before}");

    let own = json!({ "name": "material 2" });

    assert_eq!(name, "plain");
    assert_eq!(
        plain["entities"][0]["slots"],
        json!([{ "name": name }, own])
    );
    assert_eq!(
        dressed,
        json!([{ "name": name, "wears": "materials/red.toml" }, own])
    );
    assert_eq!(outside, json!([{ "name": name }, own]));

    client.ends_well();
}

#[test]
fn a_project_is_checked_as_it_is_saved_and_who_names_a_file_is_told_without_where_it_lies() {
    const BROKEN: &str = "laurus = \"scene\"
version = 1

[entities.post]
script.file = \"scripts/lamp.rhai\"
model.file = \"models/gone.glb\"
gaze.at = \"nobody\"
";

    let scratch = Scratch::made();
    let mut client = scratch.client();

    let whole = client.does("check_project", json!({}));

    assert_eq!(whole["how_many_are_broken"], 0, "{whole}");

    fs::write(scratch.project().join("scenes/broken.toml"), BROKEN).expect("a scene");
    client.does("change_scene", three_changes());

    let checked = client.does("check_project", json!({ "limit": 2 }));
    let sought = client.does("check_project", json!({ "contains": "NOBODY" }));
    let named = client.does("check_project", json!({ "file": "scripts/lamp.rhai" }));
    let outside = client.is_refused("check_project", json!({ "file": "../lamp.rhai" }));

    assert_eq!(checked["how_many_are_broken"], 2);
    assert_eq!(
        checked["found"],
        json!([
            {
                "file": "scenes/broken.toml",
                "line": 6,
                "entity": "post",
                "says": "models/gone.glb is named and is not there",
                "is_broken": true,
            },
            {
                "file": "scenes/broken.toml",
                "line": 7,
                "entity": "post",
                "says": "gaze.at names nobody, and no entity is called that",
                "is_broken": true,
            },
        ])
    );
    assert_eq!(checked["scenes_not_saved"], json!([STREET]));
    assert_eq!(sought["found"].as_array().map(Vec::len), Some(1));
    assert!(
        named["named_by"]
            .as_array()
            .expect("who names it")
            .contains(&json!({ "file": "scenes/broken.toml", "line": 5, "entity": "post" })),
        "{named}"
    );
    assert!(outside.contains("out of the project"), "{outside}");

    client.ends_well();
}

fn picture_of(result: &Value) -> Vec<u8> {
    let picture = &result["content"][0];

    assert_eq!(result["isError"], false, "{result}");
    assert_eq!(picture["type"], "image", "{result}");
    assert_eq!(picture["mimeType"], "image/png");

    STANDARD
        .decode(picture["data"].as_str().expect("its data"))
        .expect("base64")
}

#[test]
fn an_effect_is_written_as_described_checked_at_its_nodes_and_told_by_what_it_offers() {
    const SHELL: &str = "effects/shell.toml";

    let scratch = Scratch::made();
    let mut client = scratch.client_without_a_card();

    let every = client.does("describe_parts", json!({}));
    let described = client.does("describe_parts", json!({ "parts": ["effect_nodes"] }));
    let nodes = &described["parts"][0];
    let example = nodes["an_example"].as_str().expect("an example");
    let sorts = nodes["sorts"].to_string();

    assert!(every["parts"].to_string().contains("effect_nodes"));
    assert!(sorts.contains("\"emitter\"") && sorts.contains("\"let-go\""));
    assert!(!sorts.contains("\"layer\""));

    let path = scratch.project().join(SHELL);
    let shown = json!({ "file": SHELL, "width": 64, "height": 64 });

    assert!(
        client
            .is_refused("show_effect", shown.clone())
            .contains(SHELL)
    );

    fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
    fs::write(&path, example.replace("of = \"shell\"", "of = \"shelf\"")).expect("an effect");

    let wrong = client.does("show_effect", shown.clone());

    assert_eq!(wrong["is_right"], false);
    assert_eq!(wrong["faults"][0]["node"], "as-it-ends", "{wrong}");
    assert!(
        wrong["faults"][0]["says"].to_string().contains("shelf"),
        "{wrong}"
    );

    fs::write(&path, example).expect("an effect");

    let right = client.does("show_effect", shown);

    assert_eq!(right["is_right"], true, "{right}");
    assert_eq!(right["emitters"].as_array().map(Vec::len), Some(2));
    assert_eq!(
        right["emitters"][1]["lets_go"]["when"],
        "at the end of each of shell"
    );
    assert_eq!(right["offers"][0]["name"], "how-fast");
    assert_eq!(right["offers"][0]["most"], json!(30.0));
    assert_eq!(right["ends_by_itself"], true);

    fs::write(&path, "laurus = \"effect\"\nversion = ").expect("an effect");

    let unread = client.is_refused("show_effect", json!({ "file": SHELL }));
    let outside = client.is_refused("show_effect", json!({ "file": "../shell.toml" }));

    assert!(unread.contains(SHELL), "{unread}");
    assert!(outside.contains("../shell.toml"), "{outside}");

    client.ends_well();
}

#[test]
fn an_effect_is_drawn_by_itself_at_a_moment_and_then_plays_in_a_scene() {
    const SHELL: &str = "effects/shell.toml";

    if env::var("LAURUS_GPU").as_deref() == Ok("skip") {
        return;
    }

    let scratch = Scratch::made();
    let path = scratch.project().join(SHELL);
    let mut client = scratch.client();

    let described = client.does("describe_parts", json!({ "parts": ["effect_nodes"] }));
    let example = described["parts"][0]["an_example"]
        .as_str()
        .expect("an example");

    fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
    fs::write(&path, example).expect("an effect");

    let at = |client: &mut Client, seconds: f64| {
        let shown = json!({ "file": SHELL, "at_seconds": seconds, "looked_at": [0, 3.5, 0], "metres_down": 8, "width": 160, "height": 96 });
        let result = client.calls("show_effect", shown);

        let told = &result["structuredContent"];

        assert_eq!(told["at_seconds"], json!(seconds), "{result}");
        assert_eq!(told["metres_down"], json!(8.0));

        picture_of(&result)
    };

    let climbing = at(&mut client, 1.0);
    let burst = at(&mut client, 1.75);

    assert_eq!(size_of_a_png(&climbing), [160, 96]);
    assert_eq!(size_of_a_png(&burst), [160, 96]);
    assert!(lit_in(&burst) > lit_in(&climbing) * 4);

    client.does(
        "change_scene",
        json!({ "scene": STREET, "changes": [
            { "do": "set", "entities": ["post"], "parts": { "effect": { "file": SHELL } } },
            { "do": "add", "id": "slower", "under": "post", "parts": { "value": { "name": "how-fast", "is": "number", "number": 8 } } },
        ] }),
    );

    let played = client.does(
        "capture",
        json!({ "scene": STREET, "after_seconds": 0.5, "width": 64, "height": 64 }),
    );

    assert!(
        !played["log"].to_string().contains(SHELL),
        "{}",
        played["log"]
    );

    client.ends_well();
}

fn lit_in(png: &[u8]) -> usize {
    const BRIGHT: u8 = 128;

    let picture = laurus_asset::decoded(png).expect("a picture");

    picture
        .pixels
        .iter()
        .filter(|pixel| pixel[..3].iter().any(|&light| light > BRIGHT))
        .count()
}

#[test]
fn values_a_project_shares_are_written_as_described_and_told_with_the_project() {
    let scratch = Scratch::made();
    let project = scratch.project().join("project.toml");
    let mut client = scratch.client();

    let described = client.does("describe_parts", json!({ "parts": ["values"] }));
    let example = described["parts"][0]["an_example"]
        .as_str()
        .expect("an example");
    let before = client.does("read_project", json!({}));

    let listed = fs::read_to_string(&project).expect("a project").replacen(
        "name = ",
        "values = \"values.toml\"\nname = ",
        1,
    );

    fs::write(scratch.project().join("values.toml"), example).expect("values");
    fs::write(&project, listed).expect("a project");

    let after = client.does("read_project", json!({ "kind": "values" }));

    assert_eq!(before["shares"], json!({}));
    assert_eq!(after["shares"]["rain"]["most"], json!(1.0));
    assert_eq!(after["shares"]["is-night"]["lights"], json!(false));
    assert_eq!(
        after["files"],
        json!([{ "file": "values.toml", "kind": "values" }])
    );

    client.ends_well();
}

#[test]
fn a_tool_of_the_project_is_told_with_what_it_takes_and_runs_within_one_deed_of_a_larger_change() {
    let scratch = Scratch::made();
    let tools = scratch.project().join("tools");
    let mut client = scratch.client();

    let before = client.does("read_project", json!({}));

    fs::create_dir_all(&tools).expect("a folder");
    fs::write(tools.join("raise.rhai"), RAISE).expect("a tool");
    fs::write(tools.join("torn.rhai"), "fn tool() {").expect("a tool");

    let told = client.does("read_project", json!({}));
    let reference = client.does("scripting_reference", json!({ "topic": "tools" }));
    let everything = json!({ "scene": STREET, "ids": ["post", "lamp"] });
    let as_it_was = client.does("read_entities", everything.clone());

    assert_eq!(before.get("tools"), None);
    assert_eq!(
        told["tools"][0],
        json!({
            "name": "Raise",
            "says": "Raises what is chosen.",
            "file": "tools/raise.rhai",
            "takes": [
                { "name": "by", "says": "Metres", "takes": "a number from 0 to 10", "unsaid_it_is": 1 },
                { "name": "what", "says": "", "takes": "the entities change_scene is given beside the tool", "unsaid_it_is": null },
            ],
        })
    );
    assert_eq!(told["tools"][1]["file"], "tools/torn.rhai");
    assert!(
        told["tools"][1]["cannot_be_run"]
            .as_str()
            .is_some_and(|says| says.contains("tools/torn.rhai:1"))
    );
    assert!(
        reference["says"]
            .as_str()
            .is_some_and(|says| says.contains("fn runs(given)") && says.contains("set_parts("))
    );

    let run = |given: Value, more: Value| {
        json!({ "scene": STREET, "changes": [
            { "do": "set", "entities": ["lamp"], "parts": { "lamp": { "lumens": 40 } } },
            { "do": "run_tool", "tool": "raise", "given": given, "entities": ["post"] },
            more,
        ] })
    };
    let renames = json!({ "do": "rename", "entities": ["mark"], "id": "over-the-post" });

    let done = client.does("change_scene", run(json!({ "by": 2.5 }), renames.clone()));

    assert_eq!(
        done["entities_each_made_or_renamed"],
        json!([[], ["mark"], ["over-the-post"]])
    );
    assert_eq!(done["log"][0], "info: Raise: 1 raised");

    let raised = client.does("read_entities", everything.clone());

    assert_eq!(
        raised["entities"][1]["parts"]["place"]["at"][1],
        json!(2.5),
        "{raised}"
    );

    client.does("undo", json!({ "scene": STREET }));

    assert_eq!(client.does("read_entities", everything.clone()), as_it_was);

    for (given, more, because) in [
        (
            json!({ "by": 11 }),
            renames.clone(),
            "by takes a number from 0 to 10",
        ),
        (
            json!({ "what": ["post"] }),
            renames.clone(),
            "given by choosing",
        ),
        (json!({ "by": 3 }), renames, "tools/raise.rhai:9"),
        (
            json!({}),
            json!({ "do": "delete", "entities": ["nobody"] }),
            "change 3 of 3",
        ),
        (
            json!({}),
            json!({ "do": "run_tool", "tool": "Rise" }),
            "near it: Raise",
        ),
    ] {
        let refused = client.is_refused("change_scene", run(given, more));

        assert!(refused.contains(because), "{refused}");
        assert_eq!(client.does("read_entities", everything.clone()), as_it_was);
    }

    let alone = client.does(
        "change_scene",
        json!({ "scene": STREET, "changes": [{ "do": "run_tool", "tool": "Raise" }] }),
    );

    assert_eq!(alone["scene"]["undo_would_undo"], "Raise");

    client.ends_well();
}

#[test]
fn an_agent_hears_what_a_tool_warns_beside_a_change_and_beside_a_refusal() {
    let scratch = Scratch::made();
    let tools = scratch.project().join("tools");

    fs::create_dir_all(&tools).expect("a folder");
    fs::write(tools.join("careful.rhai"), CAREFUL).expect("a tool");

    let mut client = scratch.client();
    let runs = |lumens: u32| {
        json!({ "scene": STREET, "changes": [
            { "do": "run_tool", "tool": "Careful", "given": { "lumens": lumens } },
        ] })
    };

    let done = client.does("change_scene", runs(40));
    let idle = client.does("change_scene", runs(40));
    let refused = client.is_refused("change_scene", runs(99));
    let asked_amiss = client.is_refused("change_scene", json!({ "scene": STREET, "tool": 1 }));

    for answer in [&done, &idle] {
        assert_eq!(
            answer["log"][0], "warn: Careful: the lamp is dim",
            "{answer}"
        );
    }

    assert!(refused.contains("no entity nobody"), "{refused}");
    assert!(
        refused.contains("warn: Careful: the lamp is dim"),
        "{refused}"
    );
    assert!(!asked_amiss.contains("the lamp is dim"), "{asked_amiss}");

    client.ends_well();
}

fn a_project_with_things_in_the_air() -> Scratch {
    let scratch = Scratch::made();
    let models = scratch.project().join("models");

    fs::create_dir_all(&models).expect("a folder");

    for plain in [Plain::Ground, Plain::Box] {
        fs::write(models.join(format!("{}.glb", plain.name())), plain.as_glb()).expect("a model");
    }

    fs::write(scratch.project().join(SHELVES), WITH_THINGS_IN_THE_AIR).expect("a scene");
    scratch
}

fn place_of(client: &mut Client, entity: &str) -> Value {
    let read = client.does(
        "read_entities",
        json!({ "scene": SHELVES, "ids": [entity] }),
    );
    let read = &read["entities"][0];

    match &read["stands_in_the_scene"] {
        Value::Null => read["parts"]["place"].clone(),
        stands => stands.clone(),
    }
}

fn stands(client: &mut Client, entity: &str) -> DVec3 {
    let place = place_of(client, entity);

    DVec3::from_array([0, 1, 2].map(|axis| place["at"][axis].as_f64().expect("a place")))
}

fn ids_told(told: &Value) -> Vec<&str> {
    told.as_array()
        .expect("a list")
        .iter()
        .map(|one| one["id"].as_str().expect("an id"))
        .collect()
}

#[test]
fn an_agent_sets_things_down_one_upon_another_and_is_told_by_name_what_nothing_lies_under() {
    if env::var("LAURUS_GPU").as_deref() == Ok("skip") {
        return;
    }

    let scratch = a_project_with_things_in_the_air();
    let mut client = scratch.client();

    let kite = stands(&mut client, "kite");
    let named = json!({ "scene": SHELVES, "ids": ["book", "cup", "kite", "rules"] });

    let told = client.does("set_down", named.clone());

    let cup = stands(&mut client, "cup");
    let book = stands(&mut client, "book");

    assert!(cup.distance(DVec3::new(0.1, 0.625, 0.1)) < TIDY, "{cup}");
    assert!(book.distance(DVec3::new(0.0, 1.0, 0.0)) < TIDY, "{book}");
    assert_eq!(stands(&mut client, "kite"), kite);
    assert_eq!(ids_told(&told["set_down"]), ["book", "cup"]);
    assert_eq!(told["set_down"][1]["name"], "The cup");
    assert!(
        (told["set_down"][1]["came_down_by"]
            .as_f64()
            .expect("metres")
            - 1.975)
            .abs()
            < TIDY
    );
    assert_eq!(
        told["nothing_lies_under"],
        json!([{ "id": "kite", "name": "The kite" }])
    );
    assert_eq!(ids_told(&told["cannot_be_set_down"]), ["rules"]);
    assert_eq!(told["scene"]["undo_would_undo"], "set down");

    let again = client.does("set_down", named);

    assert_eq!(again["set_down"][0]["came_down_by"], 0.0);
    assert!(stands(&mut client, "book").distance(book) < TIDY);

    client.does("undo", json!({ "scene": SHELVES }));

    let opened = client.does("open_scene", json!({ "scene": SHELVES }));

    assert_eq!(opened["undo_would_undo"], Value::Null);
    assert_eq!(stands(&mut client, "book").y, 4.0);
    assert_eq!(stands(&mut client, "cup").y, 2.6);

    client.ends_well();
}

#[test]
fn an_agent_sets_a_thing_down_turned_as_it_is_or_leaned_with_the_slope() {
    if env::var("LAURUS_GPU").as_deref() == Ok("skip") {
        return;
    }

    let scratch = a_project_with_things_in_the_air();
    let mut client = scratch.client();

    let ramp = stands(&mut client, "ramp");
    let slope = DVec3::new(-20f64.to_radians().sin(), 20f64.to_radians().cos(), 0.0);
    let roll = |client: &mut Client| place_of(client, "sled")["roll"].as_f64().unwrap_or(0.0);

    client.does("set_down", json!({ "scene": SHELVES, "ids": ["sled"] }));

    let upright = stands(&mut client, "sled");

    assert_eq!(roll(&mut client), 0.0);
    assert!((upright - ramp).dot(slope) > 1.75 + TIDY, "{upright}");

    client.does("undo", json!({ "scene": SHELVES }));
    client.does(
        "set_down",
        json!({ "scene": SHELVES, "ids": ["sled"], "leans_with_the_slope": true }),
    );

    let leaned = stands(&mut client, "sled");

    assert!((roll(&mut client) - 20.0).abs() < 0.05);
    assert!(((leaned - ramp).dot(slope) - 1.75).abs() < TIDY, "{leaned}");

    client.ends_well();
}

#[test]
fn what_stands_high_over_a_region_far_from_all_else_is_set_down_on_what_is_brought_in_there() {
    if env::var("LAURUS_GPU").as_deref() == Ok("skip") {
        return;
    }

    let scratch = a_project_with_things_in_the_air();
    let mut client = scratch.client();

    let told = client.does(
        "set_down",
        json!({ "scene": SHELVES, "ids": ["cup", "crate"] }),
    );

    let cup = stands(&mut client, "cup");
    let landed = stands(&mut client, "crate");

    assert_eq!(told["nothing_lies_under"], json!([]));
    assert!((cup.y - 0.625).abs() < TIDY, "{cup}");
    assert!(
        landed.distance(DVec3::new(5003.0, -19.25, 2.0)) < TIDY,
        "{landed}"
    );

    client.does("undo", json!({ "scene": SHELVES }));

    assert_eq!(stands(&mut client, "crate").y, 180.0);
    assert_eq!(stands(&mut client, "cup").y, 2.6);

    client.ends_well();
}

#[test]
fn what_falls_far_onto_hills_lies_where_it_would_had_it_been_let_down_from_close_by() {
    const HILLS: &str = "scenes/hills.toml";
    const OVER_HILLS: &str = "laurus = \"scene\"
version = 1

[entities.hills]
terrain = { heights = \"models/hills.png\", across = 256.0, rises = 60.0 }

[entities.post]
place = { at = [31.0, 900.0, 17.0], scale = 0.25 }
model.file = \"models/box.glb\"
";

    if env::var("LAURUS_GPU").as_deref() == Ok("skip") {
        return;
    }

    let scratch = a_project_with_things_in_the_air();

    fs::write(scratch.project().join(HILLS), OVER_HILLS).expect("a scene");
    hills_into(&scratch.project().join("models/hills.png"), 1025, 7).expect("hills");

    let mut client = scratch.client();

    let mut came_down = || {
        client.does("set_down", json!({ "scene": HILLS, "ids": ["post"] }))["set_down"][0]["came_down_by"]
            .as_f64()
            .expect("metres")
    };

    let fell = came_down();
    let fell_again = came_down();

    assert!(fell > 200.0, "{fell}");
    assert!(fell_again.abs() < TIDY, "{fell_again}");

    client.ends_well();
}

#[test]
fn what_is_not_there_and_a_flat_scene_seen_from_above_are_refused_before_anything_is_set_down() {
    let scratch = a_project_with_things_in_the_air();
    let mut client = scratch.client();

    let unknown = client.is_refused(
        "set_down",
        json!({ "scene": SHELVES, "ids": ["cup", "cap"] }),
    );

    client.does(
        "change_scene",
        json!({ "scene": SHELVES, "changes": [{ "do": "set", "parts": { "flat": { "falls": false } } }] }),
    );

    let flat = client.is_refused("set_down", json!({ "scene": SHELVES, "ids": ["cup"] }));

    assert!(unknown.contains("no entity cap; near it: cup"), "{unknown}");
    assert!(
        flat.contains("seen from above, which has no down"),
        "{flat}"
    );
    assert_eq!(stands(&mut client, "cup").y, 2.6);

    client.ends_well();
}

const LEDGES: &str = "scenes/ledges.toml";
const SEEN_FROM_THE_SIDE: &str = "laurus = \"scene\"
version = 1

[flat]
high = 12.0

[entities.floor]
place.at = [0.0, -1.0, 0.0]
shape = { wide = 40.0, high = 2.0 }
solid.shape = \"mesh\"

[entities.ledge]
place.at = [-8.0, 3.0, 0.0]
shape = { wide = 4.0, high = 0.5 }
solid = { shape = \"mesh\", is_a_platform = true }

[entities.ramp]
place.at = [8.0, 0.0, 0.0]
shape = { form = \"polygon\", points = \"0 0, 4 0, 4 4\" }
solid.shape = \"mesh\"

[entities.crate]
place.at = [0.0, 5.0, 0.0]
solid = {}

[entities.lid]
place.at = [0.0, 8.0, 0.0]
solid = {}

[entities.sign]
place.at = [3.0, 6.0, 0.0]
shape = { wide = 1.0, high = 2.0 }

[entities.over]
place.at = [-7.0, 6.0, 0.0]
solid = {}

[entities.beneath]
place.at = [-9.0, 1.5, 0.0]
solid = {}

[entities.sled]
place.at = [11.0, 7.0, 0.0]
solid = {}

[entities.kite]
name = \"The kite\"
place.at = [60.0, 5.0, 0.0]
solid = {}
";

fn a_project_with_ledges() -> Scratch {
    let scratch = Scratch::made();

    fs::write(scratch.project().join(LEDGES), SEEN_FROM_THE_SIDE).expect("a scene");
    scratch
}

fn stands_on_the_ledges(client: &mut Client, entity: &str) -> (DVec3, f64) {
    let read = client.does("read_entities", json!({ "scene": LEDGES, "ids": [entity] }));
    let place = &read["entities"][0]["parts"]["place"];
    let at = DVec3::from_array([0, 1, 2].map(|axis| place["at"][axis].as_f64().expect("a place")));

    (at, place["roll"].as_f64().unwrap_or(0.0))
}

#[test]
fn an_agent_sets_things_down_a_flat_scene_seen_from_the_side_without_a_card() {
    let scratch = a_project_with_ledges();
    let mut client = scratch.client_without_a_card();

    let told = client.does(
        "set_down",
        json!({ "scene": LEDGES, "ids": ["crate", "lid", "sign", "over", "beneath", "kite"] }),
    );

    let mut height = |entity| stands_on_the_ledges(&mut client, entity).0.y;

    let heights = ["crate", "lid", "sign", "over", "beneath", "kite"].map(&mut height);
    let wanted = [0.5, 1.5, 1.0, 3.75, 0.5, 5.0];

    assert!(
        heights
            .iter()
            .zip(wanted)
            .all(|(height, wanted)| (height - wanted).abs() < TIDY),
        "{heights:?}"
    );
    assert_eq!(
        told["nothing_lies_under"],
        json!([{ "id": "kite", "name": "The kite" }])
    );
    assert_eq!(told["scene"]["undo_would_undo"], "set down");

    client.does("undo", json!({ "scene": LEDGES }));

    assert_eq!(stands_on_the_ledges(&mut client, "crate").0.y, 5.0);
    assert_eq!(stands_on_the_ledges(&mut client, "lid").0.y, 8.0);

    client.ends_well();
}

#[test]
fn an_agent_leans_what_it_sets_down_a_flat_scene_with_the_slope_under_it() {
    let scratch = a_project_with_ledges();
    let mut client = scratch.client_without_a_card();

    client.does("set_down", json!({ "scene": LEDGES, "ids": ["sled"] }));

    let (upright, level) = stands_on_the_ledges(&mut client, "sled");

    client.does("undo", json!({ "scene": LEDGES }));
    client.does(
        "set_down",
        json!({ "scene": LEDGES, "ids": ["sled"], "leans_with_the_slope": true }),
    );

    let (leaned, roll) = stands_on_the_ledges(&mut client, "sled");

    assert_eq!(level, 0.0);
    assert!((upright.y - 4.0).abs() < TIDY, "{upright}");
    assert!((roll + 45.0).abs() < 0.05, "{roll}");
    assert!(
        (leaned.y - (leaned.x - 8.0) - 0.5 * SQRT_2).abs() < TIDY,
        "{leaned}"
    );

    client.ends_well();
}

const HOUSE: &str = "scenes/house.toml";
const ONE_WALL: &str = "laurus = \"scene\"
version = 1

[entities.hall]
place = {}
block.size = [8.0, 3.0, 0.3]

[entities.lamp]
place.at = [0.0, 2.0, 2.0]
lamp.lumens = 900.0
";

fn a_project_with_one_wall() -> Scratch {
    let scratch = Scratch::made();

    fs::write(scratch.project().join(HOUSE), ONE_WALL).expect("a scene");
    scratch
}

fn changes_the_house(changes: Value) -> Value {
    json!({ "scene": HOUSE, "changes": changes })
}

fn parts_in_the_house(client: &mut Client, entity: &str) -> Value {
    client.does("read_entities", json!({ "scene": HOUSE, "ids": [entity] }))["entities"][0]["parts"]
        .clone()
}

fn models_in(scratch: &Scratch) -> BTreeSet<String> {
    fs::read_dir(scratch.project().join("models"))
        .into_iter()
        .flatten()
        .map(|entry| {
            entry
                .expect("a file")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect()
}

#[test]
fn an_agent_adds_a_block_cuts_it_and_makes_a_model_of_both_that_undo_takes_away() {
    let scratch = a_project_with_one_wall();
    let mut client = scratch.client_without_a_card();
    let models = models_in(&scratch);

    let told = client.does(
        "change_scene",
        changes_the_house(json!([
            {
                "do": "add",
                "id": "shed",
                "parts": { "place": { "at": [20, 0, 0] }, "block": { "size": [6, 3, 0.3] } },
            },
            { "do": "cut_doorway", "entities": ["shed"] },
            {
                "do": "cut_doorway",
                "entities": ["hall"],
                "sort": "window",
                "size": [1.5, 1.0],
                "along": 2.0,
            },
        ])),
    );

    let door = told["entities_each_made_or_renamed"][1][0]
        .as_str()
        .expect("the opening")
        .to_owned();
    let window = told["entities_each_made_or_renamed"][2][0]
        .as_str()
        .expect("the opening")
        .to_owned();
    let cut = parts_in_the_house(&mut client, &window);

    assert_eq!(cut["block"]["sort"], "doorway");
    assert_eq!(cut["block"]["size"][0], 1.5);
    assert_eq!(cut["block"]["size"][1], 1.0);
    assert_eq!(cut["place"]["at"][0], 2.0);
    assert_eq!(
        parts_in_the_house(&mut client, &door)["block"]["sort"],
        "doorway"
    );

    let made = client.does(
        "change_scene",
        changes_the_house(json!([{ "do": "make_model", "entities": ["hall"] }])),
    );

    let file = made["models_made"][0].as_str().expect("a file").to_owned();
    let path = scratch.project().join(&file);
    let bytes = fs::read(&path).expect("the model");

    assert_eq!(
        parts_in_the_house(&mut client, "hall")["model"]["file"],
        file
    );
    assert_eq!(
        parts_in_the_house(&mut client, "hall")["block"],
        Value::Null
    );

    client.does("undo", json!({ "scene": HOUSE }));

    assert!(!path.exists());
    assert_eq!(models_in(&scratch), models);
    assert_eq!(
        parts_in_the_house(&mut client, "hall")["model"],
        Value::Null
    );

    client.does("redo", json!({ "scene": HOUSE }));

    assert_eq!(fs::read(&path).expect("the model"), bytes);

    client.ends_well();
}

#[test]
fn a_change_that_is_refused_fails_or_is_only_tried_leaves_no_file_behind() {
    let scratch = a_project_with_one_wall();
    let mut client = scratch.client_without_a_card();
    let models = models_in(&scratch);
    let mut refused = |changes| client.is_refused("change_scene", changes_the_house(changes));

    let too_wide = refused(json!([
        { "do": "cut_doorway", "entities": ["hall"], "size": [20.0, 2.0] }
    ]));
    let too_far = refused(json!([
        { "do": "cut_doorway", "entities": ["hall"], "size": [1.0, 2.0], "along": 9.0 }
    ]));
    let not_a_box = refused(json!([{ "do": "cut_doorway", "entities": ["lamp"] }]));
    let no_blocks = refused(json!([{ "do": "make_model", "entities": ["lamp"] }]));
    let failed_after_making = refused(json!([
        { "do": "make_model", "entities": ["hall"] },
        { "do": "cut_doorway", "entities": ["lamp"] },
    ]));

    client.does(
        "play",
        json!({
            "scene": HOUSE,
            "seconds": 0.1,
            "changes": [{ "do": "make_model", "entities": ["hall"] }],
        }),
    );

    assert!(too_wide.contains("8 m wide"), "{too_wide}");
    assert!(too_far.contains("no more than 3.5 m"), "{too_far}");
    assert!(not_a_box.contains("lamp"), "{not_a_box}");
    assert!(
        no_blocks.contains("is a box, a ramp or stairs"),
        "{no_blocks}"
    );
    assert!(
        failed_after_making.contains("lamp"),
        "{failed_after_making}"
    );
    assert_eq!(models_in(&scratch), models);
    assert_eq!(
        parts_in_the_house(&mut client, "hall")["block"]["size"][0],
        8.0
    );

    client.ends_well();
}

#[test]
fn the_projects_own_tests_are_played_and_told_case_by_case() {
    let scratch = Scratch::made();
    let tests = scratch.project().join("tests");

    fs::create_dir_all(&tests).expect("a folder");
    fs::write(
        tests.join("street.rhai"),
        "let scene = \"scenes/street.toml\";\n\nfn holds() { print(\"walked\"); }\n\nfn falls() {\n    claim_equal(1, 2);\n}\n\nfn skips() { pass_over(\"not yet\"); }\n",
    )
    .expect("a test");

    let mut client = scratch.client();

    let all = client.does("run_tests", json!({}));
    let one = client.does("run_tests", json!({ "name": "holds" }));
    let none = client.is_refused("run_tests", json!({ "name": "gone" }));

    assert_eq!(all["how_many"], 3, "{all}");
    assert_eq!(all["how_many_fail"], 1, "{all}");
    assert_eq!(all["how_many_passed_over"], 1, "{all}");
    assert_eq!(all["cases"][1]["passed_over"], "not yet", "{all}");
    assert_eq!(all["cases"][1]["holds"], false);
    assert_eq!(all["cases"][0]["case"], "falls");
    assert_eq!(all["cases"][0]["holds"], false);
    assert_eq!(
        all["cases"][0]["at"],
        json!({ "file": "tests/street.rhai", "line": 6 })
    );
    assert!(
        all["cases"][0]["says"]
            .as_str()
            .is_some_and(|says| says.contains("wanted 2")),
        "{all}"
    );
    assert_eq!(all["cases"][2]["printed"], json!(["walked"]));
    assert_eq!(one["how_many"], 1, "{one}");
    assert!(none.contains("gone"), "{none}");
    assert!(all.get("reached").is_none(), "{all}");

    let counted = client.does("run_tests", json!({ "reached": true }));

    assert!(counted["reached"]["files"].is_array(), "{counted}");
}

const TWO: &str = "scenes/two.toml";
const TWO_SCENE: &str = "laurus = \"scene\"
version = 1

[entities.ground]
place.at = [0.0, -0.5, 0.0]
solid.size = [40.0, 1.0, 40.0]

[entities.rules]
script.file = \"scripts/two.rhai\"

[entities.someone-1]
place.at = [1.0, 0.01, 0.0]
walker = {}
person.is_played = true

[entities.eyes-1]
parent = \"someone-1\"
place.at = [0.0, 1.6, 0.0]
view = {}

[entities.someone-2]
place.at = [-1.0, 0.01, 0.0]
walker = {}
person.player = 2

[entities.eyes-2]
parent = \"someone-2\"
place.at = [0.0, 1.6, 0.0]
view = {}
";
const TWO_RULES: &str = "fn begins() {
    asks_for_players(2);
}

fn joins(player) {
    print(\"joined \" + player);
}
";

fn with_two_persons(scratch: &Scratch) {
    for (file, text) in [(TWO, TWO_SCENE), ("scripts/two.rhai", TWO_RULES)] {
        fs::write(scratch.project().join(file), text).expect("a scratch file");
    }
}

fn walking() -> Value {
    json!([{ "at": 1.0, "stick": "walk", "by": [0, 1] }, { "at": 2.0, "release": "walk" }])
}

fn number(value: &Value) -> f64 {
    value
        .as_f64()
        .unwrap_or_else(|| panic!("a number: {value}"))
}

#[test]
fn an_agent_plays_with_one_who_joins_and_is_told_where_both_have_it_the_same_each_time() {
    let scratch = Scratch::made();

    with_two_persons(&scratch);

    let mut client = scratch.client_without_a_card();
    let asked = json!({
        "scene": TWO,
        "seconds": 4,
        "others": [{ "network": "good", "hands": walking() }],
    });

    let first = client.does("play", asked.clone());
    let again = client.does("play", asked);

    let other = &first["others"][0];

    assert_eq!(other["joined"], true, "{first}");
    assert_eq!(other["plays_as"], 2, "{first}");
    assert!(number(&other["joined_after_seconds"]) < 1.0, "{first}");
    assert!(
        number(&other["stands_as_the_host_has_it"]["at"][2]) < -0.5,
        "{first}"
    );
    assert!(number(&other["apart_at_the_end"]) < 0.3, "{first}");
    assert!(number(&other["sent"]["datagrams"]) > 0.0, "{first}");
    assert!(number(&other["heard"]["bytes"]) > 0.0, "{first}");
    assert!(first["log"].to_string().contains("joined 2"), "{first}");
    assert_eq!(first["others"], again["others"]);
    assert_eq!(first["at_the_end"], again["at_the_end"]);
}

#[test]
fn one_who_joins_over_a_network_that_loses_datagrams_is_told_how_many() {
    let scratch = Scratch::made();

    with_two_persons(&scratch);

    let mut client = scratch.client_without_a_card();

    let told = client.does(
        "play",
        json!({
            "scene": TWO,
            "seconds": 6,
            "others": [{
                "network": "delay=60,jitter=10,lost=20,outage=1000,every=3000",
                "hands": walking(),
            }],
        }),
    );

    let other = &told["others"][0];

    assert_eq!(other["plays_as"], 2, "{told}");
    assert!(number(&other["sent"]["lost"]) > 0.0, "{told}");
    assert!(number(&other["heard"]["lost"]) > 0.0, "{told}");
    assert!(
        other["log"].to_string().contains("made worse on purpose"),
        "{told}"
    );
    assert!(
        !told["log"].to_string().contains("made worse on purpose"),
        "{told}"
    );
}

#[test]
fn one_who_joins_a_game_with_nobody_left_to_play_watches_it() {
    let scratch = Scratch::made();

    with_two_persons(&scratch);

    let mut client = scratch.client_without_a_card();

    let told = client.does(
        "play",
        json!({ "scene": TWO, "seconds": 2, "others": [{}, {}] }),
    );

    let played = &told["others"][0];
    let watching = &told["others"][1];

    assert_eq!(played["plays_as"], 2, "{told}");
    assert_eq!(played["did_nothing"], "no hands were given for it");
    assert!(
        watching["plays_as"]
            .as_str()
            .is_some_and(|says| says.contains("watches")),
        "{told}"
    );
    assert_eq!(watching["joined"], true, "{told}");
}

#[test]
fn what_cannot_be_played_with_others_is_refused_with_why() {
    let scratch = Scratch::made();

    with_two_persons(&scratch);

    let mut client = scratch.client_without_a_card();

    let too_long = client.is_refused(
        "play",
        json!({ "scene": TWO, "seconds": 61, "others": [{}] }),
    );
    let no_network = client.is_refused(
        "play",
        json!({ "scene": TWO, "seconds": 1, "others": [{}, { "network": "awful" }] }),
    );
    let too_many_looks = client.is_refused(
        "play",
        json!({
            "scene": TWO,
            "seconds": 1,
            "looks": [{ "at": 0 }, { "at": 1 }, { "at": 1 }],
            "others": [{ "looks": [{ "at": 0 }, { "at": 1 }] }],
        }),
    );

    assert!(too_long.contains("at most 60 seconds"), "{too_long}");
    assert!(no_network.contains("others[1].network"), "{no_network}");
    assert!(too_many_looks.contains("at most 4"), "{too_many_looks}");
}

#[test]
fn a_material_written_in_slang_is_shown_as_nodes_and_undone_gives_the_file_byte_for_byte() {
    const STONE: &str = "materials/stone.toml";
    const CODE: &str = "materials/stone.slang";
    const BROKEN: &str = "materials/broken.toml";
    const BY_NUMBERS: &str = "materials/plain.toml";
    const SURFACE: &str = "import laurus;

struct Properties
{
    [Number(0.4, 0.0, 1.0)]
    float wear;
};

Surface surfaceAt(Place place, Properties my)
{
    Surface surface = Surface(place);

    surface.roughness = my.wear;

    for (int i = 0; i < 3; i++)
    {
        surface.metal += 0.1;
    }

    return surface;
}
";

    let scratch = Scratch::made();
    let written = |text: &str| MaterialFile::read(text).expect("a material").written();
    let stone = written(
        "laurus = \"material\"\nversion = 1\ncode = \"materials/stone.slang\"\n\n[values]\nwear = 0.9\n",
    );
    let broken = written("laurus = \"material\"\nversion = 1\ncode = \"materials/broken.slang\"\n");

    for (file, text) in [
        (STONE, stone.as_str()),
        (CODE, SURFACE),
        (BROKEN, broken.as_str()),
        (
            "materials/broken.slang",
            "Surface surfaceAt(Place place) { return nothing; }\n",
        ),
        (
            BY_NUMBERS,
            "laurus = \"material\"\nversion = 1\nroughness = 0.5\n",
        ),
    ] {
        let path = scratch.project().join(file);

        fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
        fs::write(path, text).expect("a file");
    }

    let mut client = scratch.client();
    let of = |file: &str| json!({ "scene": STREET, "file": file });

    let shown = client.does("show_as_nodes", of(STONE));
    let again = client.is_refused("show_as_nodes", of(STONE));

    client.does("save_scene", json!({ "scene": STREET }));

    let as_nodes = MaterialFile::read(&scratch.read(STONE)).expect("a material");

    client.does("undo", json!({ "scene": STREET }));
    client.does("save_scene", json!({ "scene": STREET }));

    let numbers = client.is_refused("show_as_nodes", of(BY_NUMBERS));
    let wrong = client.is_refused("show_as_nodes", of(BROKEN));

    assert_eq!(shown["kept_as_code"][0]["text"], CODE, "{shown}");
    assert!(
        shown["statements_that_became_nodes"].as_u64() > Some(0),
        "{shown}"
    );
    assert!(as_nodes.nodes().is_some());
    assert!(!as_nodes.table().contains_key("code"));
    assert_eq!(
        as_nodes.values().get("wear"),
        Some(&laurus_scene::Value::Number(0.9))
    );
    assert!(again.contains(STONE), "{again}");
    assert_eq!(scratch.read(STONE), stone);
    assert_eq!(scratch.read(CODE), SURFACE);
    assert!(numbers.contains(BY_NUMBERS), "{numbers}");
    assert!(wrong.contains("compile"), "{wrong}");

    client.ends_well();
}

#[test]
fn what_is_not_saved_is_named_and_is_saved_first_only_when_asked() {
    let scratch = Scratch::made();
    let mut client = scratch.client();

    let tests = scratch.project().join("tests");

    fs::create_dir_all(&tests).expect("a folder");
    fs::write(
        tests.join("street.rhai"),
        "let scene = \"scenes/street.toml\";\n\nfn holds() {}\n",
    )
    .expect("a test");
    client.does("change_scene", three_changes());

    let checked = client.does("check_project", json!({}));
    let tried = client.does("run_tests", json!({}));
    let left = scratch.read(STREET);
    let saving = client.does("check_project", json!({ "saves_first": true }));
    let again = client.does("run_tests", json!({ "saves_first": true }));

    assert_eq!(checked["unsaved"]["files"], json!([STREET]));
    assert_eq!(tried["unsaved"]["files"], json!([STREET]));
    assert_eq!(left, STREET_AT_FIRST);
    assert_eq!(saving["saved_first"], json!([STREET]));
    assert_eq!(saving["scenes_not_saved"], json!([]));
    assert_eq!(saving["unsaved"], Value::Null);
    assert_eq!(again["saved_first"], Value::Null);
    assert_ne!(scratch.read(STREET), STREET_AT_FIRST);

    client.ends_well();
}

#[test]
fn saving_first_is_refused_like_a_save_where_other_scenes_still_say_an_old_id() {
    const TOWN: &str = "laurus = \"scene\"
version = 1

[entities.street]
from = \"street.toml\"

[entities.\"street/lamp\"]
lamp.lumens = 40.0
";

    let scratch = Scratch::made();

    fs::write(scratch.project().join("scenes/town.toml"), TOWN).expect("a town");

    let mut client = scratch.client();

    client.does(
        "change_scene",
        json!({
            "scene": STREET,
            "changes": [{ "do": "rename", "entities": ["lamp"], "id": "lantern" }],
        }),
    );

    let refused = client.is_refused("run_tests", json!({ "saves_first": true }));

    assert!(refused.contains("town.toml"), "{refused}");
    assert_eq!(scratch.read(STREET), STREET_AT_FIRST);

    client.ends_well();
}

#[test]
fn what_each_language_lacks_is_told_by_table_and_key() {
    let scratch = Scratch::made();
    let words = scratch.project().join("words");

    fs::create_dir_all(&words).expect("a folder of words");
    fs::write(
        words.join("en.toml"),
        "laurus = \"words\"\nversion = 1\nhello = \"Hello\"\nbye = \"Bye\"\n",
    )
    .expect("a table");
    fs::write(
        words.join("de.toml"),
        "laurus = \"words\"\nversion = 1\nhello = \"Hallo\"\n",
    )
    .expect("a table");

    let mut client = scratch.client();

    let lacking = client.does("what_words_lack", json!({}));
    let sought = client.does(
        "what_words_lack",
        json!({ "contains": "nothing says this" }),
    );

    assert_eq!(lacking["how_many_match"], 1, "{lacking}");
    assert_eq!(lacking["findings"][0]["key"], "bye");
    assert_eq!(lacking["findings"][0]["language"], "de");
    assert_eq!(sought["findings"], json!([]));

    client.ends_well();
}

#[test]
fn what_words_lack_is_the_report_of_the_command_with_what_nothing_asks_for_and_no_font_draws() {
    let scratch = Scratch::made();
    let words = scratch.project().join("words");

    fs::create_dir_all(&words).expect("a folder of words");
    fs::write(
        words.join("en.toml"),
        "laurus = \"words\"\nversion = 1\nhello = \"Hello\"\nleave = \"Leave\"\nodd = \"字\"\n",
    )
    .expect("a table");
    fs::write(
        words.join("de.toml"),
        "laurus = \"words\"\nversion = 1\nhello = \"Hallo\"\n",
    )
    .expect("a table");
    fs::write(
        scratch.project().join("asks.rhai"),
        "fn begins() { words_of(\"hello\"); }\n",
    )
    .expect("a script");

    let mut client = scratch.client();

    let told = client.does("what_words_lack", json!({}));
    let bounded = client.does("what_words_lack", json!({ "limit": 1 }));
    let tables = WordTables::of(&scratch.project()).expect("tables");
    let found = tables.looked_through().expect("looked through");

    let of_the_command: serde_json::Value =
        serde_json::from_str(tables.document_of(&found).expect("a document").text()).expect("JSON");

    for (name, value) in of_the_command.as_object().expect("an object") {
        assert_eq!(&told[name], value, "{name}");
    }

    assert_eq!(told["unasked"].as_array().map(Vec::len), Some(2), "{told}");
    assert_eq!(told["unlettered"][0]["script"], "Han", "{told}");
    assert_eq!(
        told["left_out"],
        json!({ "findings": 0, "unasked": 0, "unlettered": 0 })
    );
    assert_eq!(bounded["unasked"].as_array().map(Vec::len), Some(1));
    assert_eq!(bounded["findings"].as_array().map(Vec::len), Some(1));
    assert_eq!(bounded["left_out"]["unasked"], 1, "{bounded}");
    assert_eq!(bounded["left_out"]["findings"], 1, "{bounded}");

    client.ends_well();
}

#[test]
fn what_an_export_holds_is_planned_without_writing_anything() {
    let scratch = Scratch::made();

    fs::write(scratch.project().join(STREET), WITH_THINGS_IN_THE_AIR).expect("a scene");

    let mut client = scratch.client();
    let files_of = |folder: PathBuf| {
        let mut found = Vec::new();
        let mut folders = vec![folder];

        while let Some(folder) = folders.pop() {
            for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
                let path = entry.path();

                if path.is_dir() {
                    folders.push(path);
                } else {
                    found.push(path);
                }
            }
        }

        found.sort();
        found
    };

    let before = files_of(scratch.project());
    let held = client.does("what_an_export_holds", json!({}));
    let after = files_of(scratch.project());

    assert_eq!(after, before);
    assert!(held["how_many_files"].as_u64() > Some(0), "{held}");
    assert!(
        held["missing"].to_string().contains("models/box.glb"),
        "{held}"
    );
    assert!(
        held["largest"].to_string().contains("scripts/lamp.rhai"),
        "{held}"
    );

    client.ends_well();
}

#[test]
fn an_agent_works_on_a_mod_over_its_game_and_writes_nothing_of_the_games() {
    let scratch = Scratch::made();

    let game = scratch.exports_a_game_that_takes_mods();
    let camp = scratch.0.join("camp");

    GameToMod::at(&game)
        .and_then(|found| found.begins_a_mod(&camp, "Camp"))
        .expect("a mod");

    let as_it_was = fs::read(game.join("game.laurus")).expect("the game");
    let mut client = scratch.client_in(
        &[camp.as_os_str(), OsStr::new("--over"), game.as_os_str()],
        &[],
    );
    let of_the_street = |client: &mut Client| {
        let told = client.does("read_project", json!({ "contains": "street" }));

        assert_eq!(told["is_a_mod_of"], "Street", "{told}");

        told["files"]
            .as_array()
            .and_then(|files| files.iter().find(|row| row["file"] == STREET))
            .expect("the street")["of_the_game"]
            .clone()
    };

    assert_eq!(of_the_street(&mut client), "as_it_is");

    client.does(
        "change_scene",
        json!({ "scene": STREET, "changes": [
            { "do": "set", "entities": ["lamp"], "parts": { "lamp": { "lumens": 40 } } },
        ] }),
    );
    client.does("save_scene", json!({ "scene": STREET }));

    assert!(camp.join("scenes/street.changes.toml").is_file());
    assert!(!camp.join(STREET).exists());
    assert_eq!(of_the_street(&mut client), "changed_by_the_mod");

    let checked = client.does("check_project", json!({}));
    let why = client.is_refused("what_an_export_holds", json!({}));

    assert_eq!(checked["over_the_game"]["broken"], 0, "{checked}");
    assert_eq!(checked["how_many_are_broken"], 0, "{checked}");
    assert!(why.contains("packed and not exported"), "{why}");

    fs::remove_file(camp.join("scenes/street.changes.toml")).expect("taken back by hand");
    fs::write(camp.join("wet.slang"), "").expect("code for the card");

    assert_eq!(of_the_street(&mut client), "as_it_is");

    let checked = client.does("check_project", json!({}));
    let over = &checked["over_the_game"]["findings"];

    assert!(
        over.as_array().is_some_and(|found| found
            .iter()
            .any(|found| found["kind"] == "brings_code_for_the_card")),
        "{checked}"
    );

    client.ends_well();

    assert_eq!(
        fs::read(game.join("game.laurus")).expect("the game"),
        as_it_was
    );
}
