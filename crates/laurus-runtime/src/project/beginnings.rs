use laurus_asset::Plain;

use super::FIRST_SCENE;

pub(super) const MODELS: &str = "models";
const PROGRAM: &str = "program";

const PLAIN: [(&str, Plain); 6] = [
    ("ground.glb", Plain::Ground),
    ("box.glb", Plain::Box),
    ("ball.glb", Plain::Ball),
    ("cylinder.glb", Plain::Cylinder),
    ("reed.glb", Plain::Reed),
    ("figure.glb", Plain::Figure),
];

const PLAIN_OF_SEVERAL: [(&str, Plain); 4] = [
    ("ground.glb", Plain::Ground),
    ("box.glb", Plain::Box),
    ("ball.glb", Plain::Ball),
    ("figure.glb", Plain::Figure),
];

const PLAIN_OF_A_PLUGIN: [(&str, Plain); 2] =
    [("ground.glb", Plain::Ground), ("box.glb", Plain::Box)];

pub(super) const START: &str = r#"laurus = "scene"
version = 1

[sky]
sun_height = 38.0
sun_bearing = 140.0

[entities.ground]
place.at = [0.0, -0.25, 0.0]
model.file = "models/ground.glb"
solid.size = [40.0, 0.5, 40.0]

[entities.box]
place = { at = [-0.8, 0.5, -3.0], bearing = 20.0 }
model.file = "models/box.glb"
solid = {}
body = {}

[entities.ball]
place = { at = [1.1, 0.5, -2.4] }
model.file = "models/ball.glb"
solid = { shape = "ball", bounce = 0.6 }
body = {}

[entities.reed]
place.at = [2.4, 0.0, -4.0]
model.file = "models/reed.glb"
motion.clip = "sway"

[entities.view]
place = { at = [3.6, 2.4, 3.2], bearing = -35.0, pitch = -16.0 }
view = { rank = 1 }

[entities.person]
place.at = [0.0, 0.05, 3.0]
walker = {}
person.is_played = true

[entities.eyes]
parent = "person"
place.at = [0.0, 1.65, 0.0]
view = { rank = 10, field = 60.0 }
"#;

pub(super) const EMPTY: &str = r#"laurus = "scene"
version = 1

[sky]

[entities.view]
place.at = [0.0, 1.7, 4.0]
view = {}
"#;

macro_rules! carried {
    ($beginning:literal: $($file:literal),+ $(,)?) => {
        &[$((
            $file,
            include_str!(concat!("../../beginnings/", $beginning, "/", $file)),
        )),+]
    };
}

const OF_FLAT: &[(&str, &str)] = carried!("flat":
    "scenes/start.toml",
    "scripts/coin.rhai",
    "scripts/flag.rhai",
    "scripts/runner.rhai",
    "scripts/score.rhai",
    "tests/level.rhai",
);

const OF_SEVERAL: &[(&str, &str)] = carried!("several":
    "scenes/start.toml",
    "scripts/beacon.rhai",
    "scripts/menu.rhai",
    "scripts/status.rhai",
    "tests/beacon.rhai",
);

const OF_A_PLUGIN: &[(&str, &str)] = carried!("plugin":
    "program/.gitignore",
    "program/Cargo.toml",
    "program/src/main.rs",
    "program/src/spins.rs",
    "scenes/start.toml",
    "scripts/faster.rhai",
    "tests/spins.rhai",
);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Template {
    Empty,
    #[default]
    Walk,
    Flat,
    Several,
    Plugin,
}

impl Template {
    pub const ALL: [Self; 5] = [
        Self::Empty,
        Self::Walk,
        Self::Flat,
        Self::Several,
        Self::Plugin,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::Walk => "walk",
            Self::Flat => "flat",
            Self::Several => "several",
            Self::Plugin => "plugin",
        }
    }

    pub fn named(word: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|template| template.name() == word)
    }

    pub(super) const fn files(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::Empty => &[(FIRST_SCENE, EMPTY)],
            Self::Walk => &[(FIRST_SCENE, START)],
            Self::Flat => OF_FLAT,
            Self::Several => OF_SEVERAL,
            Self::Plugin => OF_A_PLUGIN,
        }
    }

    pub(super) const fn plain_models(self) -> &'static [(&'static str, Plain)] {
        match self {
            Self::Empty | Self::Walk => &PLAIN,
            Self::Flat => &[],
            Self::Several => &PLAIN_OF_SEVERAL,
            Self::Plugin => &PLAIN_OF_A_PLUGIN,
        }
    }

    pub(super) const fn program_package(self) -> Option<&'static str> {
        match self {
            Self::Plugin => Some(PROGRAM),
            Self::Empty | Self::Walk | Self::Flat | Self::Several => None,
        }
    }
}
