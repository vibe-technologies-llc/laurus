use std::{
    fs,
    path::{Component, Path},
    sync::Arc,
    time::Duration,
};

use bevy_ecs::{entity::EntityHashSet, resource::Resource, world::Mut};
use glam::{DQuat, DVec3, Vec3};
use laurus_audio::Packed;
use laurus_fuzz::{Fuzzer, Scratch, Verdict};
use laurus_input::{FromAfar, Player, is_a_word};
use laurus_navigation::Toll;
use laurus_net::PublicKey;
use laurus_physics::{Doing, Driving, Hands, Moving, Track};
use laurus_scene::{
    Clock, Id, MadeClip, Part, Parts, Place, Refused, Registry, Scene, Telling, Tilemap, Tiles,
    Unfolded, Wire, Written, Wrong,
};
use laurus_script::{Said, Scripts};
use toml::{Table, Value};

use crate::{
    console::Typed,
    course::Kept,
    crashes::{Crashes, Ended},
    cutscenes::{How, Voices},
    game::{Bound, Game, pace_within_bounds},
    holdings::Holding,
    jolts::{Jolted, Reaches},
    models::made::{made, tests::figure},
    mods::{Choice, ModsPlayed, Named as NamedMod, PlayedMod},
    motion::Condition,
    navigation::{Costs, LEAST_COST, MOST_COST, NEVER},
    net::{
        cut_to::{ToldCut, cuts_read, cuts_written},
        driven::{Driven, Runs, driven_read, driven_written},
        files::{Digest, Files, Held, Holds as FileHolds, files_read, files_written},
        following::Follower,
        going::{Goes as HostGoes, arrived_read, arrived_written},
        greeting::Greeting,
        input::{self, Answered, Does, Flight, Gets, Holds, Levers, Looks, Stepped, Wish},
        jolted::{ToldJolt, jolts_read, jolts_written},
        limbs::{Lies, LiesLimp, limbs_read, limbs_written},
        moves::{Bearing, Gone, Move, Moves, Roped},
        rolls::{Goes as RollGoes, Roll, rolls_read, rolls_written},
        stood::{Goes, Rolls, Stood, stood_read, stood_written},
        talk::{KnownBy, talk_read, talk_written, who_plays_read, who_plays_written},
        tides,
        trodden::{ToldTrack, tracks_read, tracks_written},
        voiced::{voiced_read, voiced_written},
        with_others::Whom,
    },
    prefabs::PrefabFiles,
    preferences::{Preferences, Volumes},
    program::{STAMP, stamps_in, unrunnable_by_its_header},
    project::Opened,
    project_tables::{table_at, table_in},
    record::{self, Record},
    regions::with_the_regions,
    rehearsal::tape::Tape,
    roots::Roots,
    saves::{Head, Saved, picture_meant, plain, taken},
    settings::Page,
    stage::{Folders, begun_or_come_back},
};

const A_MADE_CLIP: &str = r#"laurus = "clip"
version = 1
joins_over = 0.2
travels = "hips"

[from]
clip = "walk"
begins = 0.1
ends = 1.0
pace = 1.5
mirrored = true

[pairs]
"left arm" = "right hand"

[joints.head]
adds = true
turn = "0 0 0 0 in-out\n0.4 10 -20 0"

[joints.hips]
place = "0 0 0.9 0 hold\n0.5 0 1 0"
size = "0 1 1 1 out\n0.3 2 1 1"

[[marks]]
seconds = 0.25
tells = "step"
"#;

const START: &str = r#"laurus = "scene"
version = 1
called_anew = [["case", "box"], ["ring", "ball"], ["guard", "aside"], ["aside", "guard"]]

[sky]
sun_height = 38.0

[day]
hour = 20.0
minutes_a_day = 1.0
moon_age = 12.0

[entities.ground]
place.at = [0.0, -0.25, 0.0]
solid.size = [40.0, 0.5, 40.0]

[entities.box]
place = { at = [-0.8, 0.5, -3.0], bearing = 20.0 }
solid = {}
body = { kilograms = 4 }
script = { file = "a.rhai", speed = 2 }

[entities.ball]
place = { at = [1.1, 0.5, -2.4], scale = 2 }
solid = { shape = "ball", bounce = 0.6, layer = "balls", passes = "ghosts" }
body = { drag = 0.1 }
sound = { file = "sounds/tap.ogg" }

[entities.hinge]
place.at = [4, 1, 0]
hinge = { least = 0, most = 90, turns = 90, strength = 1000, breaks_over = 1e6 }

[entities.door]
parent = "hinge"
place.at = [0.5, 0, 0]
solid = { size = [1, 1.8, 0.1] }
body = {}

[entities.rope]
place.at = [8, 4, 0]
rope = { length = 2 }

[entities.weight]
parent = "rope"
solid = { shape = "capsule", size = [0.2, 1, 0.2] }
body = {}

[entities.pond]
place.at = [-8, 0, 0]
solid = { shape = "cylinder", size = [4, 2, 4], lets_through = true }
fluid = { speed = 1, drags = 2 }

[entities.person]
place.at = [0.0, 0.05, 3.0]
walker = { height = 1.8, crouched = 1.1 }
person.is_played = true

[entities.eyes]
parent = "person"
place.at = [0.0, 1.65, 0.0]
view = { rank = 10, field = 60.0 }

[entities.guard]
place = { at = [6.0, 0.02, -6.0], bearing = 45.0 }
walker = {}
mind = { watches = "person", sight = 20.0 }

[entities.guard-watches]
parent = "guard"
intent = { name = "watches", does = "look", begins = true }

[entities.guard-chases]
parent = "guard"
intent = { name = "chases", does = "follow", within = 1.5, speed = 3.0, plays = "wave" }

[entities.guard-roams]
parent = "guard"
intent = { name = "roams", does = "wander", reach = 4.0, lasts = 3.0, then = "watches" }

[entities.guard-flees]
parent = "guard"
intent = { name = "flees", does = "flee", at = "car", reach = 6.0, then = "goes" }

[entities.guard-goes]
parent = "guard"
intent = { name = "goes", does = "go", to = [6.0, 0.0, -6.0], then = "watches" }

[entities.guard-spots]
parent = "guard"
turn = { to = "chases", when = "sees and distance < 15" }

[entities.guard-loses]
parent = "guard"
turn = { from = "chases", to = "roams", when = "unseen > 2", rank = -1 }

[entities.guard-hears]
parent = "guard"
turn = { to = "flees", when = "horn" }

[entities.car]
place.at = [-4.0, 0.6, 6.0]
solid.size = [1.7, 0.5, 4.0]
body.kilograms = 1200
vehicle = { gears = "3.2, 1.9, x, 1.0", anti_roll = 5000, shifts_by_hand = true }

[entities.seat]
parent = "car"
place.at = [-0.4, 0.55, 0.3]
seat = { out = [-1.4, -1.0, 0.0] }

[entities.front]
parent = "car"
place.at = [-0.8, -0.25, -1.3]
wheel = { steers = true, drives = true }

[entities.back]
parent = "car"
place.at = [0.8, -0.25, 1.3]
wheel = { held_by_hand = true, grip = 0.8 }

[entities.lake]
place.at = [20.0, -1.0, 0.0]
solid.size = [20.0, 2.0, 20.0]
fluid = {}

[entities.boat]
place.at = [20.0, 0.2, 0.0]
solid.size = [1.8, 0.8, 4.8]
body.kilograms = 1500
boat = { rpm = 2000, steers = 30, drags_aside = 6 }

[entities.boat-screw]
parent = "boat"
place.at = [0.0, -0.45, 2.0]
screw = { across = 0.35, steers = true }

[entities.boat-rudder]
parent = "boat"
place.at = [0.0, -0.45, 2.4]
rudder = { wide = 0.3, high = 0.6 }

[entities.village]
from = "village.toml"
place.at = [10, 0, 0]
region.reach = 50

[entities.panel]
panel = { wide = 620, gap = 10 }

[entities.slider]
parent = "panel"
panel = { rank = 1, high = 52 }
slider = { at = 1, step = 0.05 }
button.tells = "volume"
field = { hint = "name", most = 4 }
words = { says = "Music" }
wears.style = "look"

[entities.look]
style.rests_on = "plain"
panel = { opacity = 0, gap = 4, wide = { nothing = true } }
words.size = 24

[entities.plain]
style = {}
panel = { opacity = 0.5, high = 60 }
"#;
const AT_THE_ENDS_OF_WHAT_MAY_BE: &str = r#"laurus = "scene"
version = 1

[entities.far]
place = { at = [1e7, 1e7, -1e7], scale = 1e6 }
solid = { size = [1e7, 1e-4, 1e7], density = 1e5 }
body = { kilograms = 1e6, gravity = -100 }

[entities.small]
place = { at = [0, 0, 0], scale = 1e-6 }
solid = { shape = "ball", size = [1e-4, 1e-4, 1e-4], bounce = 1, friction = 100 }
body = { gravity = 100 }

[entities.within]
solid = { shape = "cylinder", size = [1e-4, 1e7, 1e-4] }
body = { moves = "led" }

[entities.spring]
place = { at = [0, 0, 0] }
spring = { length = 0, stiffness = 1e12, damping = 1e12 }

[entities.sprung]
parent = "spring"
solid = { shape = "capsule", size = [1e-4, 1e-4, 1e-4] }
body = { spin_drag = 0 }

[entities.turns]
hinge = { least = 180, most = -180, turns = 1e5, strength = 1e12 }

[entities.racer]
place = { at = [0, 1e3, 0], scale = 1e-6 }
solid = { size = [1e-4, 1e-4, 1e-4] }
body = { kilograms = 1e6 }
vehicle = { torque = 1e7, idle = 1e5, redline = 1e5, peak_at = 0, gears = "1e308, -1, NaN, inf, 0", final_drive = 100, brakes = 1e7, steers = 89, steers_in = 0, drag = 1e5, anti_roll = 1e9 }

[entities.spinner]
parent = "racer"
wheel = { radius = 100, width = 0.01, travel = 100, stiffness = 1e9, damping = 1e9, drives = true, steers = true, grip = 10, kilograms = 0.1 }

[entities.sailer]
place = { at = [0, -1e3, 0], scale = 1e-6 }
solid = { size = [1e-4, 1e-4, 1e-4] }
body = { kilograms = 1e-4 }
boat = { rpm = 1e5, revs_in = 0, steers = 89, steers_in = 0, drags_ahead = 1000, drags_aside = 1000 }

[entities.churns]
parent = "sailer"
screw = { across = 100, advances = 100, steers = true }

[entities.veers]
parent = "sailer"
rudder = { wide = 100, high = 100 }

[entities.turned]
parent = "turns"
solid = {}
body = {}

[entities.slides]
rail = { least = 1e4, most = -1e4, goes = 1000, strength = 1e12 }

[entities.slid]
parent = "slides"
solid = {}
body = { kilograms = 1e9 }

[entities.sea]
solid = { size = [1e7, 1e7, 1e7], lets_through = true }
fluid = { density = 1e5, speed = -1000, drags = 1000 }

[entities.person]
place = { at = [0, 1e7, 0], pitch = 360, scale = 1e3 }
walker = { height = 0.1, width = 10, crouched = 10, slope = 89, step = 100 }
person.is_played = true

[entities.minded]
place = { at = [-1e7, -1e7, 1e7], scale = 1e-6 }
walker = { height = 1000, width = 1000 }
mind = { state = "flees", seconds = 1e9, sight = 1000, view = 360, seen_at = [1e7, -1e7, 1e7], unseen = 1e9, heard = "on" }

[entities.minded-flees]
parent = "minded"
intent = { name = "flees", does = "flee", reach = 1000, within = 1000, speed = 100, lasts = 1e6, then = "wanders" }

[entities.minded-wanders]
parent = "minded"
intent = { name = "wanders", does = "wander", at = "far", reach = 0, within = 0, speed = 0, lasts = 0, then = "flees" }

[entities.minded-turns]
parent = "minded"
turn = { from = "flees", to = "wanders", when = "on and seconds >= 1e9 and distance > -1e30", rank = -1e6 }
"#;
const VILLAGE: &str = r#"laurus = "scene"
version = 1
called_anew = [["wheel", "mill"]]

[entities.crate]
place.at = [1, 2, 0]
solid = {}
body = {}

[entities.mill]
script.file = "a.rhai"
"#;
const TAPE: &str = r#"laurus = "tape"
version = 1

steps = 900
moments = [
    { at = 0, holds = { walk = [0.0, 1.0] } },
    { at = 12, holds = { leap = [1.0, 0.0] }, lets_go = ["leap"], pushes = { look = [12.5, -0.1] } },
    { at = 40, lets_go = ["walk", "hurry"] },
    { at = 41, does = [{ presses = "done-again" }, { says = "Ada" }] },
    { at = 42, does = [{ strikes = "Control+Shift+ArrowLeft" }, { takes_back = [1, 0] }] },
    { at = 43, does = [{ presses = "go" }] },
    { at = 44, does = [{ presses_twice = "go" }, { presses_second = "a-row" }] },
    { at = 45, does = [{ binds = "ControlLeft+KeyG" }, { binds = "PadSouth" }] },
    { at = 46, does = [{ gives_up_binding = true }] },
]
"#;
const RECORD: &str = r#"laurus = "record"
version = 1

[recorded]
best = 41.25
runs = 12
clean = true
at = { vector = [1.0, -2.5, 3e10] }
levels = ["roofs", { table = { name = "bay", open = false, by = { nothing = true } } }]
never = nan
day = 2025-12-21
"#;

const RECORD_TOLD: &str = r#"best = 41.25
forgotten = { nothing = true }
levels = ["roofs", { table = { at = { vector = [1.0, 2.0, 3.0] } } }]
"#;

const HEADED_SAVE: &str = r#"laurus = "save"
version = 1
head_bytes = 111
scene = "start.toml"
time_played = 40.5
says = { chapter = 2, at = { vector = [1.0, 2.0, 3.0] }, by = "a\nb" }

[changes]
"#;

const SAVE: &str = r#"laurus = "save"
version = 1
scene = "start.toml"
seconds = 12.5
steps = 750
pace = 1.0
is_paused = false
dice = -42
holds_the_pointer = true
watches = "eyes"
looks_from = [0.0, 1.7, 3.0]
has_blown = [40.0, 0.0, -12.5]
players = 3
asleep = ["ball", "door", "nobody"]
waits_given = 3
later = [[13.0, "box", "later", { nothing = true }, 2, 0.5], [13.5, "box", "once", { nothing = true }, 3], [12.6, "village/mill", "hello", { table = { a = [1, 2.5] } }]]
easing = [["box", "lamp.lumens", 0.0, 90.0, 2.0, 30, "in-out", "box"], ["ball", "place.at", [0.0, 1.0, 2.0], [3.0, 4.0, 5.0], 1.0, 0, "linear", ""]]

[called_anew]
"start.toml" = [["case", "box"]]
"village.toml" = []

[changes]
gone = ["ball", "ring"]

[changes.versions]
place = 1

[changes.entities.box]
place.at = [3.0, 4.0, 5.0]
solid = {}
body = {}
script = { file = "a.rhai" }

[changes.entities.made-1]
parent = "box"
lamp = { lumens = 40 }

[asks]
open = ["KeyE", "PadWest"]
steer = { less = ["KeyA"], more = ["KeyD"] }

[pad_lights]
2 = [255, 40, 0]
9 = [0, 0, 256]

[kept]
coins = 4
best = { vector = [1.0, 2.0, 3.0] }
friend = { entity = "box" }
miller = { entity = "village/wheel" }

[kept_before]
coins = 3

[moving]
box = [[1.0, 0.0, 2.0], [0.0, 3.0, 0.0]]

[walking]
box = { does = "hanging", goes = [0.0, -0.5, 0.0], wanted = [1.5, 0.0, 0.0], let_go_of = [0.0, 0.0, 1.0], holds = { held = "ledge", above_the_feet = 1.8, into = [1.0, 0.0, 0.0], facing = [-1.0, 0.0, 0.0] } }

[driving]
box = { gear = 2, rpm = 3200.0, throttle = 0.5, steer = -0.25, steered = -0.1, brake = 0.0, handbrake = false }

[limp]
box = [[0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, -1.0, 0.0, 0.0, 0.5, 0.0], [0.0, 1.2, 0.1, 0.1, 0.0, 0.0, 0.995, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]]

crate = { limbs = [[0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, -1.0, 0.0, 0.0, 0.5, 0.0]], still_for = 0.75 }

[cloths]
box = { from = [0.0, 1.0, 0.0], at = [0.0, 0.0, 0.5, 1.0, 0.0, 0.0], speeds = [0.0, -1.0, 0.0, 0.0, 0.0, 0.0] }

[softs]
box = { from = [0.0, 1.0, 0.0], at = [0.0, 0.0, 0.5, 1.0, 0.0, 0.0], speeds = [0.0, -1.0, 0.0, 0.0, 0.0, 0.0], turned = [0.0, 0.0, 0.0, 1.0], scale = 1.0, still_for = 3 }

[cables]
box = [{ from = [0.0, 1.0, 0.0], at = [0.0, 0.0, 0.0, 0.0, -0.5, 0.0, 0.0, -1.0, 0.0], speeds = [0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.5] }]

[swings]
box = [{ from = [0.0, 1.0, 0.0], went = [0.0, 0.0, 0.1], at = [0.0, -0.1, 0.0, 0.0, -0.2, 0.0], speeds = [0.0, -1.0, 0.0, 0.0, 0.0, 0.0] }, {}]

[sheltered]
box = 0.25

[films]
box = 12.25

[midway.box]
since = 0.1
played = [
    { clip = "body", state = "goes", seconds = 0.5, pace = 1.0, loops = true, share = 1.0, fades_over = 0.0, point = [0.5, 0.0] },
    { clip = "body", state = "stands", seconds = 0.1, pace = 1.0, loops = true, share = 0.4, fades_over = 0.3, chosen = "walk" },
]
inertia = { since = 0.05, joints = [[], [0.0, 1.0, 0.0, 0.2, -1.0, 0.3, 1.0, 0.0, 0.0, 0.5, 0.0, 0.3]] }
switch = { of = "body", from = "goes", to = "stands", over = 0.3, fades = true }
rising = { from = [[1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.3, 0.0]], seconds = 0.25, over = 0.6 }

[scripts.box]
speed = 5.0
names = ["a", { table = { deep = true } }]

[holds.purse]
version = 1
held = { gold = 2.0 }

[holds.maps]
version = 3
held = { seen = [1, 2] }

[regions.village]
later = []

[regions.village.changes]
gone = ["village/crate"]

[regions.village.changes.entities."village/mill"]
parent = "village"
script = { file = "a.rhai" }

[regions.village.scripts."village/mill"]
speed = 3.0

[regions.village.moving]
"#;
const SCRIPT: &str = r#"let speed = 1.0;
let names = [];
fn comes_back() { speed += 1; }
fn each_step(seconds) { if me.body != () { push(me, vec(speed, 0, 0)); } }
fn told(what, with_it) { names.push(what); me.place.bearing += 1; }
"#;
const TYPED: &str = r#"laurus = "console"
version = 1
lines = ["me.place.at", "let lamp = find(\"lamp\");", " ", "print(\"\u00e9\")"]
"#;
const PREFERENCES: &str = r#"laurus = "preferences"
version = 1
frames_a_second = 120
fills_the_screen = true
quality = "Balanced"
upscaler = "laurus"
sensitivity = 0.5
invert_y = true
crouch = "Press once"
rumble = 0.25
theirs = { a = [1, 2] }

[volumes]
whole = 0.5
music = 1
effects = 0.25

[screen]
make = "Dell"
model = "U2720Q"
connector = "DP-1"
"#;
const WORDS: [&str; 94] = [
    "binds",
    "gives_up_binding",
    "does",
    "presses",
    "says",
    "strikes",
    "takes_back",
    "called_anew",
    "laurus",
    "version",
    "scene",
    "changes",
    "gone",
    "versions",
    "regions",
    "scripts",
    "moving",
    "asleep",
    "felt",
    "driving",
    "gear",
    "rpm",
    "handbrake",
    "later",
    "easing",
    "\"lamp.lumens\"",
    "waits_given",
    "asks",
    "players",
    "kept",
    "kept_before",
    "holds",
    "held",
    "nothing",
    "vector",
    "entity",
    "table",
    "entities",
    "parent",
    "from",
    "place",
    "box",
    "ball",
    "village",
    "\"village/mill\"",
    "\"village\"",
    "\"box\"",
    "\"eyes\"",
    "\"person\"",
    "\"capsule\"",
    "\"cylinder\"",
    "\"hull\"",
    "\"mesh\"",
    "\"ball\"",
    "\"led\"",
    "\"display\"",
    "\"village.toml\"",
    "\"../village.toml\"",
    "[1, 2, 3]",
    "[1e7, -1e7, 1e-7]",
    "[1e30, 0.0, 0.0]",
    "[[1e38, 0.0, 0.0], [0.0, 1e38, 0.0]]",
    "{ vector = [1, 2, 3] }",
    "{ entity = \"box\" }",
    "{ nothing = true }",
    "true",
    "false",
    "whole",
    "volumes",
    "pace",
    "seconds",
    "1e-6",
    "1e6",
    "1e7",
    "1e12",
    "89",
    "[entities.a]",
    "[changes.entities.box]",
    "{}",
    "[]",
    "\"\"",
    "sphere",
    "\"wait\"",
    "\"go\"",
    "\"follow\"",
    "\"flee\"",
    "\"wander\"",
    "\"look\"",
    "\"sees and distance < 3\"",
    "\"guard\"",
    "wears",
    "style",
    "\"look\"",
    "\"plain\"",
];
const CONDITIONS: [&str; 3] = [
    "speed > 0.1 and on_the_ground",
    "not jumped and height <= -2.5",
    "jump and turn != 0 and turn >= 1e3 and lean < 4 and lean == 2",
];
const OF_CONDITIONS: [&str; 12] = [
    " and ", "not", "<", "<=", ">", ">=", "==", "!=", "speed", "1.5", "-0", "inf",
];
const WHAT_GROUND_COSTS: [&str; 2] = [
    "road: 0.5\nmud: 4\nlawn: never",
    "wet sand : 0.01\n\nroad: 1000\nroad: 2\nice\n: 3\nsnow: deep",
];
const OF_COSTS: [&str; 10] = [
    ": ", "\n", "never", "road", "1000", "0.01", "-0", "inf", "NaN", "1e-300",
];
const MEMORY: u64 = 1 << 30;
const AS_LONG_AS_COLLISIONS_OF_THE_FASTEST_TAKE: Duration = Duration::from_secs(20);
const A_FRAME: Duration = Duration::from_nanos(1_000_000_000 / 60);
const FRAMES: usize = 3;
const ROUNDED_OFF: f32 = 1e-3;
const FARTHEST: f64 = 1e12;

#[derive(Clone, Debug, PartialEq, Resource)]
struct Purse(f64);

impl Holding for Purse {
    const NAME: &'static str = "purse";

    fn handed_over(&self) -> Table {
        Table::from_iter([("gold".to_owned(), self.0.into())])
    }

    fn taken_back(held: &Table) -> std::result::Result<Self, Wrong> {
        held.get("gold")
            .and_then(Value::as_float)
            .map(Self)
            .ok_or(Wrong::Field {
                field: "gold",
                refused: Refused::OfAnotherKind,
            })
    }
}

fn words(game: &Game) -> Vec<String> {
    let of_the_parts = game.registry().parts().flat_map(|part| {
        [part.name]
            .into_iter()
            .chain(part.fields.iter().map(|field| field.name))
    });

    of_the_parts.chain(WORDS).map(str::to_owned).collect()
}

fn game() -> Game {
    let mut game = Game::default();

    game.holds::<Purse>().expect("the first purse");
    game.world.insert_resource(Purse(1.0));
    game.world
        .resource_mut::<Scripts>()
        .read("a.rhai", SCRIPT)
        .expect("a script");
    game
}

fn around(scratch: &Scratch) -> PrefabFiles {
    let scene = scratch.write("start.toml", START.as_bytes());

    scratch.write("village.toml", VILLAGE.as_bytes());

    PrefabFiles::within(Roots::of(&scene, None, scratch.folder()))
}

fn plays_on(game: &mut Game) {
    for _ in 0..FRAMES {
        game.advance(A_FRAME);
    }

    let mut places = game.world.query::<&Place>();
    let mut moving = game.world.query::<&Moving>();

    for place in places.iter(&game.world) {
        let is_near = place.at.iter().all(|along| along.abs() <= FARTHEST);
        let turned = [place.bearing, place.pitch, place.roll, place.scale];

        assert!(
            is_near && turned.iter().all(|number| number.is_finite()),
            "{place:?}"
        );
    }

    for moving in moving.iter(&game.world) {
        assert!(
            moving.velocity.is_finite() && moving.spin.is_finite(),
            "{moving:?}"
        );
    }
}

fn saved_again(game: &mut Game, began: &Arc<Unfolded>, to: &Path) {
    let taken = with_the_regions(&mut game.world, |regions, world| {
        taken(world, regions, "start.toml", began, &Kept::default())
    });

    taken.written_to(to).expect("what is played is saved");

    Saved::read(to, game.registry(), game.world.resource()).expect("what was saved is read again");
}

#[test]
fn a_game_of_any_scene_plays_or_is_refused() {
    let scratch = Scratch::made();
    let files = around(&scratch);

    Fuzzer::of_text([START, AT_THE_ENDS_OF_WHAT_MAY_BE], words(&game()))
        .within(MEMORY)
        .no_longer_than(AS_LONG_AS_COLLISIONS_OF_THE_FASTEST_TAKE)
        .texts(|text| {
            let mut game = game();
            let mut files = files.clone();

            let read = files.pasted(text, game.registry());

            if let Ok(scene) = &read {
                let copied = files
                    .copied(scene, game.registry())
                    .expect("what was pasted is copied");

                files
                    .pasted(&copied, game.registry())
                    .expect("what was copied is pasted");

                let began = files
                    .to_play(scene, game.registry())
                    .expect("what was pasted is played");
                let files = files.leaving_regions_folded();

                begun_or_come_back(&mut game, &began, files, None).expect("what was read is begun");
                plays_on(&mut game);
            }

            Verdict::of(&read)
        });
}

#[test]
fn a_save_of_any_text_goes_on_and_is_saved_again_or_is_refused() {
    let scratch = Scratch::made();
    let files = around(&scratch).leaving_regions_folded();
    let path = scratch.path("save.toml");

    let began = files
        .clone()
        .opened_with_regions(&scratch.path("start.toml"), game().registry())
        .expect("the scene it was begun from");
    let began = Arc::new(began);

    Fuzzer::of_text([SAVE], words(&game()))
        .within(MEMORY)
        .texts(|text| {
            let mut game = game();

            scratch.write("save.toml", text.as_bytes());

            let read =
                Saved::read(&path, game.registry(), game.world.resource()).and_then(|saved| {
                    begun_or_come_back(&mut game, &began, files.clone(), Some(saved))
                });

            if read.is_ok() {
                let pace = game.world.resource::<Clock>().pace;

                assert_eq!(pace.to_bits(), pace_within_bounds(pace).to_bits());

                plays_on(&mut game);
                saved_again(&mut game, &began, &path);
            }

            Verdict::of(&read)
        });
}

#[test]
fn a_head_of_any_bytes_is_read_or_left_unknown() {
    Fuzzer::of_bytes([SAVE.as_bytes(), HEADED_SAVE.as_bytes()]).each(|bytes| {
        let head = Head::understood(bytes);

        assert!(
            head.played
                .is_none_or(|played| played.as_secs_f64().is_finite())
        );

        if head.scene.is_some() {
            Verdict::Taken
        } else {
            Verdict::REFUSED
        }
    });
}

#[test]
fn a_condition_of_any_text_is_read_and_written_as_the_same_or_refused() {
    Fuzzer::of_text(CONDITIONS, OF_CONDITIONS).texts(|text| {
        let read = Condition::read(text);

        if let Ok(condition) = &read {
            let again =
                Condition::read(&condition.to_string()).expect("what was read is read again");

            assert_eq!(&again, condition);
        }

        Verdict::of(&read)
    });
}

#[test]
fn what_ground_costs_in_any_text_is_told_line_by_line_and_read_back_as_the_same() {
    Fuzzer::of_text(WHAT_GROUND_COSTS, OF_COSTS).texts(|text| {
        let (costs, misread) = Costs::read(text);

        let said = text.lines().filter(|line| !line.trim().is_empty()).count();
        let written: String = costs
            .iter()
            .map(|(kind, toll)| match toll {
                Toll::Times(times) => format!("{kind}: {times}\n"),
                Toll::Never => format!("{kind}: {NEVER}\n"),
            })
            .collect();

        for (_, toll) in costs.iter() {
            assert!(match toll {
                Toll::Times(times) => (LEAST_COST..=MOST_COST).contains(&times),
                Toll::Never => true,
            });
        }

        assert!(misread.len() + costs.iter().count() <= said);
        assert!(misread.iter().all(|why| !why.to_string().is_empty()));
        assert_eq!(Costs::read(&written), (costs, Vec::new()));

        Verdict::Taken
    });
}

#[test]
fn a_made_clip_of_any_text_is_laid_into_one_its_rig_can_play_or_refused() {
    let own = figure();
    let words = own
        .joints
        .iter()
        .map(|joint| joint.name.clone())
        .chain(own.clips.iter().map(|clip| clip.name.clone()))
        .chain(["true", "false", "0", "0.4", "600", "in-out", "hold"].map(str::to_owned));

    Fuzzer::of_text([A_MADE_CLIP], words).texts(|text| {
        let Ok(clip) = MadeClip::read(text) else {
            return Verdict::REFUSED;
        };
        let read = made("made", &clip, ("figure.glb", &own), None);

        if let Ok(made) = &read {
            assert!(own.holds(&made.clip));
            assert_eq!(made.clip.name, "made");
        }

        Verdict::of(&read)
    });
}

#[test]
fn preferences_of_any_text_are_read_and_written_as_the_same_or_refused() {
    let scratch = Scratch::made();

    Fuzzer::of_text([PREFERENCES], WORDS).texts(|text| {
        let path = scratch.write("preferences.toml", text.as_bytes());

        let read = Preferences::within(scratch.folder());

        if let Ok(preferences) = &read {
            let settings = || Page::ALL.into_iter().flat_map(Page::settings);

            scratch.write("preferences.toml", preferences.written().as_bytes());

            let again = Preferences::within(scratch.folder()).expect("preferences");

            assert!(Volumes::named().all(|name| {
                let [was, is] = [preferences, &again].map(|of| of.volumes().of(name));

                was.zip(is)
                    .is_some_and(|(was, is)| (was - is).abs() <= ROUNDED_OFF)
            }));

            for setting in settings() {
                let value = preferences.value(setting);

                assert!(value.is_finite() && !setting.shown(value).is_empty());
                assert_eq!(again.said(setting), preferences.said(setting));
            }
        }

        fs::remove_file(path).expect("the preferences");
        Verdict::of(&read)
    });
}

#[test]
fn lines_typed_of_any_text_are_read_and_written_as_the_same_or_refused() {
    let scratch = Scratch::made();

    Fuzzer::of_text([TYPED], WORDS).texts(|text| {
        scratch.write("console.toml", text.as_bytes());

        let read = Typed::within(scratch.folder());

        if let Ok(typed) = &read {
            scratch.write("console.toml", typed.written().as_bytes());

            let again = Typed::within(scratch.folder()).expect("what was typed");

            assert_eq!(again.lines(), typed.lines());
        }

        Verdict::of(&read)
    });
}

#[test]
fn a_tape_of_any_text_is_read_and_written_as_the_same_or_refused() {
    Fuzzer::of_text([TAPE], WORDS).texts(|text| {
        let read = Tape::in_text(text);

        if let Ok(Ok(tape)) = &read {
            assert!(tape.moments.keys().all(|at| *at < tape.steps));
            assert_eq!(
                Tape::in_text(&tape.written())
                    .expect("what was written is a tape")
                    .as_ref(),
                Ok(tape)
            );
        }

        match &read {
            Ok(read) => Verdict::of(read),
            Err(why) => Verdict::refused_for(why),
        }
    });
}

const A_TABLE: &str = "laurus = \"table\"\nversion = 1\n\nprice = 3\nodds = 0.5\nopen = true\nnames = [\"a\", \"b\"]\n\n[wares.apple]\nat = [[1, 2], []]\n";

#[test]
fn a_table_of_any_text_is_taken_whole_within_its_bounds_or_refused() {
    let scratch = Scratch::made();

    Fuzzer::of_text([A_TABLE], WORDS).texts(|text| {
        let path = scratch.write("table.toml", text.as_bytes());
        let read = table_at(&path);

        if let Ok(taken) = &read {
            assert!(matches!(taken, Said::Table(_)));
            assert_eq!(&table_in(text).expect("taken twice"), taken);
        }

        fs::remove_file(path).expect("the table");

        match &read {
            Ok(_) => Verdict::Taken,
            Err(why) => Verdict::refused_for(why),
        }
    });
}

#[test]
fn a_record_of_any_text_is_read_and_written_as_the_same_or_refused() {
    let scratch = Scratch::made();

    Fuzzer::of_text([RECORD], WORDS).texts(|text| {
        let path = scratch.write("record.toml", text.as_bytes());
        let read = record::read(&path);

        if let Ok(recorded) = &read {
            scratch.write("record.toml", record::text_of(recorded).as_bytes());

            assert_eq!(
                &record::read(&path).expect("what was written is read"),
                recorded
            );
        }

        fs::remove_file(path).expect("the record");
        Verdict::of(&read)
    });
}

#[test]
fn what_a_host_says_is_recorded_in_any_bytes_is_taken_whole_or_refused() {
    Fuzzer::of_text([RECORD_TOLD], WORDS).each(|bytes| {
        let mut record = Record::default();

        let told = record.is_told(bytes);

        if told.is_ok() {
            let mut again = Record::default();
            let written = record::recorded_written(record.holds()).to_string();

            again
                .is_told(written.as_bytes())
                .expect("what was told is told again");

            assert_eq!(again, record);
        }

        Verdict::of(&told)
    });
}

#[test]
fn a_file_of_any_name_is_found_within_its_folders_alone() {
    const NAMES: [&str; 8] = [
        "inside.toml",
        "./inside.toml",
        "deep/inside.toml",
        "save:slot-1",
        "../outside.toml",
        "/etc/passwd",
        "deep/../../outside.toml",
        "My game: night \u{e9}",
    ];

    let scratch = Scratch::made();
    let folder = scratch.path("project");

    fs::create_dir_all(folder.join("deep")).expect("a folder");
    fs::write(scratch.path("outside.toml"), b"").expect("a file");

    for name in ["inside.toml", "deep/inside.toml"] {
        fs::write(folder.join(name), b"").expect("a file");
    }

    let roots = Roots::of(&folder.join("start.toml"), None, &folder.join("deep"));
    let stays = |path: &Path, folder: &Path| {
        path.strip_prefix(folder).is_ok_and(|within| {
            within
                .components()
                .all(|part| matches!(part, Component::Normal(_) | Component::CurDir))
        })
    };

    Fuzzer::of_text(NAMES, NAMES).texts(|name| {
        if let Ok(found) = roots.found(name) {
            assert!(stays(&found, &folder), "{}", found.display());
        }

        if let Some(picture) = picture_meant(&folder, name) {
            assert!(stays(&picture, &folder), "{}", picture.display());
        }

        let plain = folder.join(plain(name));

        assert!(stays(&plain, &folder) && plain.parent() == Some(&folder));

        if let Some(slot) = Id::new(name) {
            assert!(!slot.as_str().contains(".."));
        }

        Verdict::Taken
    });
}

#[test]
fn a_project_of_any_text_makes_its_game_or_is_refused() {
    const PROJECT: &str = r#"laurus = "project"
version = 1
flight = false
frames_a_second = 60

[bindings.on-foot]
leap = ["KeyJ"]

[bindings.scripted]
open = ["KeyE", "PadWest"]
steer = { less = ["KeyA"], more = ["KeyD"] }
"#;

    let scratch = Scratch::made();
    let path = scratch.path("project.toml");

    Fuzzer::of_text([PROJECT], WORDS).texts(|text| {
        scratch.write("project.toml", text.as_bytes());

        let read = Opened::at(&path).and_then(|opened| {
            let mut game = Game::default();

            opened.makes_its_own(&mut game)?;

            let controls = &game.world.resource::<Bound>().0;
            let mut again = Game::default();

            again
                .world
                .resource_mut::<Bound>()
                .0
                .bind_as_written(&controls.changes())
                .expect("no changes");
            opened.save()?;

            assert_eq!(Opened::at(&path)?.project.name, opened.project.name);
            Ok(())
        });

        Verdict::of(&read)
    });
}

#[test]
fn what_a_host_tells_in_any_bytes_is_followed_or_refused() {
    let host = Game::default();
    let started = Scene::read(START, host.registry()).expect("the scene");
    let wire = Wire::of(host.registry());
    let mut told = vec![7];

    wire.packed(
        Telling::Whole {
            before: &Parts::new(),
            after: &started.whole,
        },
        &mut told,
    );

    let wall = Id::new("wall").expect("an id");
    let mut tiled = Written::default().with(&Tilemap {
        grid: "hexagons-flat".to_owned(),
        pixels_high: Some(48),
        metres_high: Some(0.75),
        kinds: "grass counted-sides 0".to_owned(),
        ..Tilemap::default()
    });

    tiled.lay(
        Tilemap::NAME,
        "tiles",
        Tiles::read("1 1 1 .\n2 . 3 4").expect("a grid").into(),
    );

    let all = std::iter::once((&wall, &tiled)).chain(&started.entities);

    for (number, (id, written)) in (1..).zip(all) {
        wire.packed(
            Telling::Comes {
                number,
                id,
                written,
            },
            &mut told,
        );
    }

    Fuzzer::of_bytes([told]).each(|bytes| {
        let mut client = Game::default();
        let mut follower = Follower::default();

        let followed = follower.hears_changes(&mut client.world, bytes, &EntityHashSet::new());

        if followed.is_ok() {
            let there = client
                .world
                .resource_scope(|world, registry: Mut<'_, Registry>| Scene::of(world, &registry));

            assert!(there.entities.keys().all(|id| follower.is_told_of(id)));

            client.advance(Duration::from_millis(16));
        }

        Verdict::of(&followed)
    });
}

#[test]
fn what_a_host_says_moves_in_any_bytes_is_read_back_or_refused() {
    let place = Place {
        at: [1.5, -200.25, 1.0e6],
        bearing: 30.0,
        ..Place::default()
    };
    let walks = Gone {
        does: Doing::Swimming,
        goes: DVec3::new(1.0, 0.0, -2.0),
        wall: Bearing::of(DVec3::X),
        rope: Some(Roped {
            number: 7,
            metres: 3.5,
            climbs: -0.5,
        }),
    };

    let seeds = Moves::written(
        90_000,
        &[
            Move {
                number: 1,
                place: place.clone(),
                walks: None,
            },
            Move {
                number: 300,
                place: Place {
                    pitch: -20.0,
                    roll: 170.0,
                    scale: 2.0,
                    ..place
                },
                walks: Some(walks),
            },
        ],
    );

    Fuzzer::of_bytes(seeds).each(|bytes| {
        let read = Moves::read(bytes);

        if let Ok(moves) = &read {
            let again: Vec<Move> = Moves::written(moves.at, &moves.all)
                .iter()
                .flat_map(|message| Moves::read(message).expect("what was written").all)
                .collect();

            assert_eq!(again, moves.all);
        }

        Verdict::of(&read)
    });
}

#[test]
fn how_a_host_says_figures_lie_in_any_bytes_is_read_back_or_refused() {
    let lies = |number: u32, limbs: u32| LiesLimp {
        number,
        limbs: (0..limbs)
            .map(|index| Lies {
                at: DVec3::new(20.0, f64::from(index) * 0.2, -300.0),
                turned: DQuat::from_rotation_x(f64::from(index)),
            })
            .collect(),
    };

    let seeds = limbs_written(90_000, &[lies(1, 2), lies(300, 16)]);

    Fuzzer::of_bytes(seeds).each(|bytes| {
        let read = limbs_read(bytes);

        if let Ok((at, limp)) = &read {
            for one in limp {
                assert!(
                    one.limbs
                        .iter()
                        .all(|limb| limb.at.is_finite() && limb.turned.is_normalized())
                );
            }

            let again: usize = limbs_written(*at, limp)
                .iter()
                .map(|message| limbs_read(message).expect("what was written").1.len())
                .sum();

            assert!(again <= limp.len());
        }

        Verdict::of(&read)
    });
}

#[test]
fn where_a_host_says_one_stands_in_any_bytes_is_read_back_or_refused() {
    let stands = |number, walks| Stood {
        number,
        place: Place {
            at: [0.1, 2.0, -3.0e5],
            bearing: 12.0,
            ..Place::default()
        },
        walks,
        is_low: walks.is_some(),
        sits_in: None,
        goes: None,
    };
    let goes = |drives| Goes {
        velocity: Vec3::new(0.0, -1.0, 20.0),
        spin: Vec3::Y,
        drives,
    };
    let rolls = Rolls {
        gear: 3,
        rpm: 4200.0,
        shifts_for: 0.1,
        steered: -0.4,
        wheels: vec![[60.0, 0.05]; 4],
    };

    let seeds = [
        stood_written(0, &[], 1000),
        stood_written(
            70_000,
            &[
                stands(3, None),
                stands(
                    200,
                    Some(Gone {
                        does: Doing::InTheAir,
                        goes: DVec3::new(0.5, -9.0, 0.0),
                        wall: None,
                        rope: None,
                    }),
                ),
                stands(
                    201,
                    Some(Gone {
                        does: Doing::Climbing,
                        goes: DVec3::new(0.5, 0.25, 0.0),
                        wall: Bearing::of(DVec3::X),
                        rope: Some(Roped {
                            number: 9,
                            metres: 3.3,
                            climbs: 0.5,
                        }),
                    }),
                ),
                Stood {
                    sits_in: Some(12),
                    ..stands(4, None)
                },
                Stood {
                    goes: Some(goes(None)),
                    ..stands(5, None)
                },
                Stood {
                    goes: Some(goes(Some(rolls))),
                    ..stands(6, None)
                },
            ],
            1000,
        ),
    ];

    Fuzzer::of_bytes(seeds).each(|bytes| {
        let read = stood_read(bytes);

        if let Ok((after, stood)) = &read {
            let again = stood_read(&stood_written(*after, stood, usize::MAX));

            assert_eq!(again.as_ref(), Ok(&(*after, stood.clone())));
        }

        Verdict::of(&read)
    });
}

#[test]
fn how_a_host_says_others_drive_in_any_bytes_is_read_back_or_refused() {
    let driven = |number, driving: Driving| Driven {
        number,
        runs: Runs::of(&driving),
    };
    let seeds = driven_written(
        90_000,
        &[
            driven(1, Driving::default()),
            driven(300, Driving::resumed(4, 5200.0, -0.25)),
        ],
    );

    Fuzzer::of_bytes(seeds).each(|bytes| {
        let read = driven_read(bytes);

        if let Ok((at, driven)) = &read {
            let again: Vec<Driven> = driven_written(*at, driven)
                .iter()
                .flat_map(|message| driven_read(message).expect("what was written").1)
                .collect();

            assert_eq!(&again, driven);
        }

        Verdict::of(&read)
    });
}

#[test]
fn how_far_a_host_says_its_sea_has_come_in_any_bytes_is_read_back_or_refused() {
    let seeds = [(0, 0.0), (90_000, 81.25)].map(|(at, seconds)| tides::Stood { at, seconds });

    Fuzzer::of_bytes(seeds.map(tides::Stood::written)).each(|bytes| {
        let read = tides::Stood::read(bytes);

        if let Ok(stood) = read {
            assert_eq!(tides::Stood::read(&stood.written()), Ok(stood));
        }

        Verdict::of(&read)
    });
}

#[test]
fn which_mods_are_played_in_any_text_is_read_and_written_as_the_same_or_refused() {
    let chosen = "laurus = \"mods\"\nversion = 1\nis_trying = true\nhas_failed = false\nkept = 3\n\n[[mods]]\nname = \"Camp\"\nrelease = \"1.0\"\nis_on = true\n\n[[mods]]\nname = \"Gates\"\n";

    Fuzzer::of_text([chosen], words(&Game::default())).texts(|text| {
        let read = Choice::understood(text);

        if let Ok(choice) = &read {
            let again = Choice::understood(&choice.written()).expect("a choice");

            assert_eq!(format!("{again:?}"), format!("{choice:?}"));
        }

        Verdict::of(&read)
    });
}

#[test]
fn a_greeting_of_any_bytes_is_as_ours_or_told_apart() {
    let played = ModsPlayed::of(
        vec![PlayedMod {
            named: NamedMod::said("Camp", "1.0").expect("a name"),
            digest: Some([7; 32]),
            ..PlayedMod::default()
        }],
        Vec::new(),
    );
    let ours = Greeting::of(&Registry::default(), Some(&played));

    Fuzzer::of_bytes([ours.written()]).each(|bytes| {
        let unlike = ours.unlike(bytes);

        let is_as_ours = Greeting::stay_told_in(bytes)
            .is_some_and(|stay| bytes.starts_with(&ours.clone().in_stay(stay).written()));

        assert_eq!(unlike.is_none(), is_as_ours);

        unlike.map_or(Verdict::Taken, |unlike| Verdict::refused_for(&unlike))
    });
}

#[test]
fn the_steps_one_who_joined_took_in_any_bytes_are_read_back_or_refused() {
    let hop = |held, presses, by| FromAfar { held, presses, by };
    let step = |number, holds: &Holds, does| Stepped {
        number,
        holds: holds.clone(),
        does,
        ..Stepped::default()
    };
    let holds: Holds = [
        ("go".into(), hop(true, 1, [-0.5, 1.0])),
        ("look".into(), hop(false, 0, [120.0, -40.0])),
        ("open-the-door".into(), hop(false, 255, [0.0; 2])),
    ]
    .into();
    let runs = Wish::of(
        Vec3::new(3.0, 0.0, -1.0),
        0.0,
        false,
        Looks::at([90.0, -10.0]),
    );
    let leaps = Wish::of(Vec3::new(3.0, 0.0, -1.0), 2.9, true, Looks::default());
    let steers = Levers::of(
        &Hands {
            throttle: 1.0,
            steer: -0.3,
            handbrake: false,
            shifts: 1,
        },
        Looks::at([5.0, 5.0]),
    );

    let seeds = [
        vec![],
        vec![step(1, &Holds::new(), Does::Nothing)],
        vec![
            step(70_000, &holds, Does::Walks(runs)),
            step(70_001, &holds, Does::Walks(runs)),
            step(70_002, &holds, Does::Walks(leaps)),
        ],
        vec![
            Stepped {
                gets: Some(Gets::In),
                ..step(5, &Holds::new(), Does::Drives(steers))
            },
            step(
                6,
                &Holds::new(),
                Does::Flies(Flight::at(DVec3::new(1.0e6, 40.0, -3.5))),
            ),
            Stepped {
                lands: Some(DVec3::new(9.0, 0.5, 1.0e7)),
                skips: Some(4),
                answers: Some(Answered {
                    story: Id::new("yard/talk").expect("an id"),
                    question: 3,
                    answer: Id::new("pays").expect("an id"),
                }),
                ..step(7, &Holds::new(), Does::Walks(runs))
            },
        ],
        vec![
            Stepped {
                gets: Some(Gets::Out),
                ..step(3, &holds, Does::Drives(steers))
            },
            Stepped {
                lands: Some(DVec3::new(9.0, 0.5, 1.0e7)),
                ..step(40, &holds, Does::Walks(runs))
            },
            step(70_000, &holds, Does::Walks(runs)),
            step(70_001, &holds, Does::Walks(leaps)),
        ],
    ]
    .map(|steps| input::written(&steps).bytes);

    Fuzzer::of_bytes(seeds).each(|bytes| {
        let read = input::read(bytes);

        if let Ok(steps) = &read {
            let written = input::written(steps);
            let holds: Vec<_> = steps.iter().flat_map(|step| &step.holds).collect();

            assert!(steps.len() <= input::MOST_STEPS_TOLD + input::MOST_TOLD_UNTIL_HEARD);
            assert!(
                steps
                    .iter()
                    .all(|step| step.holds.len() <= input::MOST_ACTIONS)
            );
            assert!(holds.iter().all(|(action, _)| is_a_word(action)));
            assert!(
                holds
                    .iter()
                    .flat_map(|(_, from)| from.by)
                    .all(|part| part.is_finite() && part.abs() <= input::FARTHEST)
            );
            assert!(
                steps
                    .iter()
                    .filter_map(|step| step.does.walks())
                    .all(|wish| wish.wanted().is_finite() && wish.leaps() >= 0.0)
            );
            assert_eq!(written.left_out, 0);
            assert_eq!(input::read(&written.bytes).as_ref(), Ok(steps));
        }

        Verdict::of(&read)
    });
}

#[test]
fn a_seat_a_host_tells_in_any_bytes_is_read_back_or_refused() {
    let seeds = [None, Player::numbered(2), Some(Player::LAST)].map(input::seat_written);

    Fuzzer::of_bytes(seeds).each(|bytes| {
        let read = input::seat_read(bytes);

        if let Ok(seat) = read {
            assert_eq!(input::seat_read(&input::seat_written(seat)), Ok(seat));
        }

        Verdict::of(&read)
    });
}

#[test]
fn whom_one_joins_of_any_text_is_somebody_told_again_the_same_or_refused() {
    let words = ["::1", "]", "[", ":", ".", "7337", "0.0.0.0", "255"];

    Fuzzer::of_text(["192.0.2.4:7337", "[2001:db8::7]:9000", "k7qm2x"], words).texts(|text| {
        let Some(whom) = Whom::read(text) else {
            return Verdict::REFUSED;
        };

        let again = match whom {
            Whom::At(at) => {
                assert!(at.port() != 0 && !at.ip().is_unspecified() && !at.ip().is_multicast());

                at.to_string()
            }

            Whom::ByCode(code) => code.to_string(),
        };

        assert_eq!(Whom::read(&again), Some(whom));

        Verdict::Taken
    });
}

#[test]
fn a_scene_a_host_names_by_any_text_is_found_inside_the_project_or_refused() {
    let scratch = Scratch::made();

    fs::create_dir_all(scratch.path("game/houses")).expect("a folder");
    scratch.write("secret.toml", b"");
    scratch.write("game/town.toml", b"");
    scratch.write("game/houses/mill.toml", b"");

    let game = scratch.path("game");
    let sources = scratch.path("sources");

    let roots = Roots::of(&game.join("menu.toml"), None, &sources);
    let words = ["..", "/", "\\", "secret.toml", "game", "."];

    Fuzzer::of_text(["town.toml", "houses/mill.toml"], words).texts(|text| {
        let found = roots.found_in_the_game(text);

        if let Ok(path) = &found {
            let path = path.canonicalize().expect("what is found is there");

            assert!(path.starts_with(game.canonicalize().expect("the project")));
        }

        Verdict::of(&found)
    });
}

#[test]
fn what_the_files_of_another_hold_in_any_bytes_is_read_back_or_refused() {
    let held = |holds, text| Held {
        holds,
        digest: Digest::of(text),
    };
    let files: Files = [
        ("town.toml", held(FileHolds::TheScene, "laurus = \"scene\"")),
        ("houses/mill.toml", held(FileHolds::APrefab, "")),
        (
            "scripts/door.rhai",
            held(FileHolds::AScript, "fn begins() {}"),
        ),
    ]
    .map(|(file, held)| (file.to_owned(), held))
    .into();

    Fuzzer::of_bytes(files_written(&files)).each(|bytes| {
        let read = files_read(bytes);

        if let Ok(files) = &read {
            for message in files_written(files) {
                assert_eq!(files_read(&message).as_ref(), Ok(files));
            }
        }

        Verdict::of(&read)
    });
}

#[test]
fn which_cutscenes_a_host_says_roll_in_any_bytes_is_read_back_or_refused() {
    let on = |number, seconds, pace, asked| Roll {
        number,
        roll: number + 1,
        goes: RollGoes::On {
            seconds,
            pace,
            voices: Voices { asked, of: 4 },
        },
    };
    let over = |how| Roll {
        number: 300,
        roll: 70_000,
        goes: RollGoes::Over(how),
    };

    let seeds = [
        vec![],
        vec![on(1, 0.0, 1.0, 0), on(200, 3599.5, 0.25, 3)],
        [How::Ended, How::Skipped, How::Stopped].map(over).to_vec(),
    ]
    .map(|rolls| rolls_written(72_000, &rolls));

    Fuzzer::of_bytes(seeds).each(|bytes| {
        let read = rolls_read(bytes);

        if let Ok((at, rolls)) = &read {
            assert_eq!(
                rolls_read(&rolls_written(*at, rolls)).as_ref(),
                Ok(&(*at, rolls.clone()))
            );
        }

        Verdict::of(&read)
    });
}

#[test]
fn what_a_host_says_jolts_the_view_in_any_bytes_is_read_back_or_refused() {
    let told = |milliseconds_ago, hard, reaches| ToldJolt {
        milliseconds_ago,
        jolted: Jolted { hard, reaches },
    };
    let from = Reaches {
        from: DVec3::new(-300.5, 2.0, 1e4),
        metres: 30.0,
    };

    let seeds = [
        vec![],
        vec![told(0, 1.0, None), told(48, 0.25, Some(from))],
        vec![told(1000, 0.0, Some(from)); 3],
    ]
    .map(|jolts| jolts_written(72_000, &jolts));

    Fuzzer::of_bytes(seeds).each(|bytes| {
        let read = jolts_read(bytes);

        if let Ok((at, jolts)) = &read {
            assert_eq!(
                jolts_read(&jolts_written(*at, jolts)).as_ref(),
                Ok(&(*at, jolts.clone()))
            );
        }

        Verdict::of(&read)
    });
}

#[test]
fn which_views_a_host_says_are_cut_to_in_any_bytes_are_read_back_or_refused() {
    let told = |milliseconds_ago, number| ToldCut {
        milliseconds_ago,
        number,
    };

    let seeds = [
        vec![],
        vec![told(0, 3), told(48, 70_000)],
        vec![told(1000, u32::MAX); 16],
    ]
    .map(|cuts| cuts_written(72_000, &cuts));

    Fuzzer::of_bytes(seeds).each(|bytes| {
        let read = cuts_read(bytes);

        if let Ok((at, cuts)) = &read {
            assert_eq!(
                cuts_read(&cuts_written(*at, cuts)).as_ref(),
                Ok(&(*at, cuts.clone()))
            );
        }

        Verdict::of(&read)
    });
}

#[test]
fn where_a_host_says_it_has_gone_in_any_bytes_is_read_back_or_refused() {
    let goes = |stay, scene: &str| HostGoes {
        stay,
        scene: scene.to_owned(),
    };

    let seeds = [
        goes(1, "cellar.toml"),
        goes(u32::MAX, "rooms/vault.toml"),
        goes(0, ""),
    ]
    .map(|goes| goes.written());

    Fuzzer::of_bytes(seeds).each(|bytes| {
        let read = HostGoes::read(bytes);

        if let Ok(goes) = &read {
            assert_eq!(HostGoes::read(&goes.written()).as_ref(), Ok(goes));
        }

        Verdict::of(&read)
    });
}

#[test]
fn where_one_who_joined_says_they_stand_in_any_bytes_is_read_back_or_refused() {
    let seeds = [0, 1, u32::MAX].map(arrived_written);

    Fuzzer::of_bytes(seeds).each(|bytes| {
        let read = arrived_read(bytes);

        if let Ok(stay) = read {
            assert_eq!(arrived_read(&arrived_written(stay)), Ok(stay));
        }

        Verdict::of(&read)
    });
}

#[test]
fn what_one_says_in_any_bytes_is_read_back_or_refused() {
    let frame = |number, ends| Packed {
        number,
        ends,
        bytes: vec![0x48, 7, 201, 14, 90, 33],
    };

    let seeds = [
        vec![frame(4, false)],
        vec![frame(u32::MAX, false), frame(0, true)],
        (0..8).map(|number| frame(number, false)).collect(),
    ]
    .map(|frames| talk_written(Player::FIRST, &frames).concat());

    Fuzzer::of_bytes(seeds).each(|bytes| {
        let read = talk_read(bytes);

        if let Ok(talk) = &read
            && !talk.frames.is_empty()
        {
            let written = talk_written(talk.of, &talk.frames);
            let again: Vec<Packed> = written
                .iter()
                .flat_map(|message| talk_read(message).expect("what was written").frames)
                .collect();

            assert_eq!(again, talk.frames);
        }

        Verdict::of(&read)
    });
}

#[test]
fn who_a_host_says_plays_in_any_bytes_is_read_back_or_refused() {
    let known = |count: u8| -> KnownBy {
        (1..=count)
            .filter_map(|number| Some((Player::numbered(number)?, PublicKey([number; 32]))))
            .collect()
    };

    let seeds = [0, 1, 8].map(|count| who_plays_written(&known(count)));

    Fuzzer::of_bytes(seeds).each(|bytes| {
        let read = who_plays_read(bytes);

        if let Ok(known_by) = &read {
            assert_eq!(
                who_plays_read(&who_plays_written(known_by)).as_ref(),
                Ok(known_by)
            );
        }

        Verdict::of(&read)
    });
}

#[test]
fn the_languages_voices_are_said_to_be_heard_in_are_read_back_from_any_bytes_or_refused() {
    let seeds = [
        vec![None],
        vec![Some("de")],
        vec![None, Some("en"), Some("fr"), Some("zh")],
    ]
    .map(|heard_by| voiced_written(&heard_by.into_iter().collect()));

    Fuzzer::of_bytes(seeds).each(|bytes| {
        let read = voiced_read(bytes);

        if let Ok(heard_by) = &read {
            assert_eq!(
                voiced_read(&voiced_written(heard_by)).as_ref(),
                Ok(heard_by)
            );
        }

        Verdict::of(&read)
    });
}

#[test]
fn what_a_host_says_is_trodden_into_snow_in_any_bytes_is_read_back_or_refused() {
    let told = |number, along: f64| ToldTrack {
        number,
        track: Track {
            from: DVec3::new(along, 0.25, -3.0),
            to: DVec3::new(along + 1.5, 0.25, -3.5),
            radius: 0.25,
            pressed: 0.1,
        },
    };

    let seeds = [
        vec![told(0, 0.0)],
        vec![told(900, -300.5), told(901, 1e6)],
        vec![told(u64::MAX, 40.0); 20],
    ]
    .map(|tracks| tracks_written(72_000, &tracks).remove(0));

    Fuzzer::of_bytes(seeds).each(|bytes| {
        let read = tracks_read(bytes);

        if let Ok((at, tracks)) = &read
            && !tracks.is_empty()
        {
            let again: Vec<ToldTrack> = tracks_written(*at, tracks)
                .iter()
                .flat_map(|message| tracks_read(message).expect("it was written").1)
                .collect();

            assert_eq!(&again, tracks);
        }

        Verdict::of(&read)
    });
}

#[test]
fn a_mark_of_any_words_names_a_report_in_its_folder_or_none() {
    const REPORT: &str = "2025-12-21T10-15-30.000.toml";

    let scratch = Scratch::made();
    let crashes = Crashes::of_the_editor(&Folders {
        sources: scratch.path("sources"),
        library: scratch.path("library"),
        settings: scratch.path("settings"),
        saves: scratch.path("saves"),
        upscalers: scratch.path("data"),
        packs: scratch.path("packs"),
    });
    let folder = crashes.folder().to_owned();
    let mark = folder.join("1.playing");

    fs::create_dir_all(&folder).expect("a folder");
    fs::write(folder.join(REPORT), "").expect("a report");
    fs::write(scratch.path("saves.toml"), "").expect("a file outside");

    Fuzzer::of_text([REPORT], ["..", "/", "\\", ".toml", "saves", "~", "\n"]).texts(|said| {
        fs::write(&mark, said).expect("a mark");

        let ended = crashes.left_by(&mark);

        assert!(!mark.exists());

        match ended {
            Some(Ended::Reported { report, .. }) => {
                assert_eq!(report.parent(), Some(folder.as_path()), "{said}");
                assert!(report.is_file());

                Verdict::Taken
            }

            ended => Verdict::refused_for(&ended),
        }
    });
}

#[test]
fn a_program_of_any_bytes_is_judged_and_its_engine_found_or_neither() {
    let stand_in = [
        &b"\x7fELF\x02\x01\x01\x00\0\0\0\0\0\0\0\0\x02\x00"[..],
        &if cfg!(target_arch = "aarch64") {
            183_u16
        } else {
            62
        }
        .to_le_bytes(),
        STAMP.as_bytes(),
    ]
    .concat();

    Fuzzer::of_bytes([stand_in.as_slice()]).each(|bytes| {
        let stamps = stamps_in(bytes).expect("bytes in memory are read");

        assert!(stamps.engines.iter().all(|engine| {
            engine.len() <= 32 && engine.starts_with(|first: char| first.is_ascii_digit())
        }));
        assert!(stamps.profiles.iter().all(|profile| profile.len() <= 32));
        assert!(stamps.features.iter().all(|list| list.len() <= 1024));

        if unrunnable_by_its_header(bytes).is_none() {
            Verdict::Taken
        } else {
            Verdict::REFUSED
        }
    });
}
