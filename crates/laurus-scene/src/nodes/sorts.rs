mod of_effects;

use std::{borrow::Cow, fmt};

pub use self::of_effects::{
    A_BALL, A_BOX, A_POINT, A_RING, ALONG_ITS_WAY, ALREADY_GOING, AS_IT_STRIKES, AT_ITS_BIRTH,
    AT_ITS_END, CARRIED, COLUMNS, DOES, ROWS, SEED, SHAPE, WHEN,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Carries {
    Number,
    Two,
    Three,
    Colour,
    Switch,
    Picture,
    Spot,
    Sides,
    Surface,
    Births,
    Motion,
    Look,
    Strikes,
    Particles,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Making {
    #[default]
    Material,
    Effect,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Sort {
    Number,
    Colour,
    Switch,
    Shared,
    Picture,
    Spot,
    Tiled,
    Sides,
    Place,
    Facing,
    Tint,
    Seconds,
    Reckon,
    Shaped,
    Mix,
    Remap,
    Ramp,
    Curve,
    Apart,
    Together,
    Noise,
    Cells,
    Relief,
    Surface,
    Layer,
    End,
    Code,
    Group,
    Takes,
    Gives,
    Chance,
    Life,
    LifeCurve,
    LifeColours,
    Born,
    Handed,
    Births,
    LetGo,
    Moves,
    Looks,
    Strikes,
    Emitter,
    Effect,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Unwired {
    Own {
        usual: [f64; 3],
        least: f64,
        most: f64,
    },
    Spot,
    OwnPlace,
    Normal,
    PlainSurface,
    ItsOwnPicture,
    Plain(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Of {
    This(Carries),
    TheNode,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Socket {
    pub name: Cow<'static, str>,
    pub takes: Carries,
    pub also: Option<Carries>,
    pub unwired: Unwired,
    pub says: Cow<'static, str>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Output {
    pub name: Cow<'static, str>,
    pub gives: Carries,
    pub says: Cow<'static, str>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Holds {
    Number { usual: f64, least: f64, most: f64 },
    Whole { usual: f64, least: f64, most: f64 },
    Colour([f64; 3]),
    Flag(bool),
    OneOf(&'static [&'static str]),
    Words,
    File,
    EffectFile,
    Text(&'static str),
    Stops { are_colours: bool },
    Named,
    Shared,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Setting {
    pub name: &'static str,
    pub holds: Holds,
    pub says: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Taken {
    pub name: &'static str,
    pub of: Of,
    pub unwired: Unwired,
    pub says: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Given {
    pub name: &'static str,
    pub of: Of,
    pub says: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct About {
    pub sort: Sort,
    pub name: &'static str,
    pub title: &'static str,
    pub among: &'static str,
    pub says: &'static str,
    pub settings: &'static [Setting],
    pub(super) takes: &'static [Taken],
    pub(super) gives: &'static [Given],
}

const NOTHING_ELSE: &[Setting] = &[];
const VALUES: &str = "Values";
const WHERE: &str = "Where";
const RECKONING: &str = "Arithmetic";
const PATTERNS: &str = "Patterns";
const SURFACES: &str = "Surface";
const YOUR_OWN: &str = "Your own";
const WITHIN_A_GROUP: &str = "Group";

pub const FARTHEST: f64 = 1e9;
pub const OF: &str = "of";
pub const OFFERED: &str = "offered";
pub const HINT: &str = "hint";
pub const USUAL: &str = "usual";
pub const FILE: &str = "file";
pub const HOLDS: &str = "holds";
pub const TEXT: &str = "text";
pub const TAKES: &str = "takes";
pub const GIVES: &str = "gives";
pub const STOPS: &str = "stops";
pub const VALUE: &str = "value";
pub const READS: &str = "reads";
pub const WAY: &str = "way";
pub const EASED: &str = "eased";
pub(super) const OPACITY: &str = "opacity";
pub(super) const LETS_THROUGH: &str = "lets_through";
pub(super) const SHEEN: &str = "sheen";
pub(super) const SHEEN_ROUGHNESS: &str = "sheen_roughness";
pub(super) const SEEPS: &str = "seeps";
pub(super) const SEEPS_MILLIMETRES: &str = "seeps_millimetres";
pub(super) const SEEPS_FORWARD: &str = "seeps_forward";
pub(super) const COAT: &str = "coat";
pub(super) const COAT_ROUGHNESS: &str = "coat_roughness";
pub(super) const COAT_NORMAL: &str = "coat_normal";
pub(super) const GRAIN: &str = "grain";
pub(super) const GRAIN_TURNED: &str = "grain_turned";
pub(super) const WHOLLY_THERE: f64 = 1.0;
pub(super) const NOTHING_GOES_THROUGH: f64 = 0.0;
pub const HOLDS_COLOUR: &str = "colour";
pub const HOLDS_RELIEF: &str = "relief";
pub const HOLDS_FINISH: &str = "finish";
pub const HOLDS_DATA: &str = "data";
pub const HOLDS_CHANNELS: &str = "channels";
const KINDS_SHARED: &[&str] = &["number", "colour", "switch"];
const WIDTHS: &[&str] = &["number", "two", "three", "colour"];
const ALL_CARRIED: &[&str] = &[
    "number",
    "two",
    "three",
    "colour",
    "switch",
    "picture",
    "spot",
    "sides",
    "surface",
    "births",
    "motion",
    "look",
    "strikes",
    "particles",
];
const BEGINS_AS: &str = "return a;";

const fn setting(name: &'static str, holds: Holds, says: &'static str) -> Setting {
    Setting { name, holds, says }
}

const fn number(usual: f64, least: f64, most: f64) -> Holds {
    Holds::Number { usual, least, most }
}

const fn own(usual: f64, least: f64, most: f64) -> Unwired {
    Unwired::Own {
        usual: [usual; 3],
        least,
        most,
    }
}

const fn takes(name: &'static str, of: Of, unwired: Unwired, says: &'static str) -> Taken {
    Taken {
        name,
        of,
        unwired,
        says,
    }
}

const fn gives(name: &'static str, of: Of, says: &'static str) -> Given {
    Given { name, of, says }
}

const NUMBER: Of = Of::This(Carries::Number);
const TWO: Of = Of::This(Carries::Two);
const THREE: Of = Of::This(Carries::Three);
const COLOUR: Of = Of::This(Carries::Colour);
const SPOT: Of = Of::This(Carries::Spot);
const SURFACE: Of = Of::This(Carries::Surface);

const OFFERS: Setting = setting(
    OFFERED,
    Holds::Flag(true),
    "Whether it is set from outside by its name: by a material made after this one, or by whatever plays this effect.",
);
const HINTS: Setting = setting(
    HINT,
    Holds::Words,
    "What it is for, said where it is set anew.",
);
const WIDTH: Setting = setting(
    OF,
    Holds::OneOf(WIDTHS),
    "What it works on: a number, two, three or a colour.",
);
const IS_EASED: Setting = setting(
    EASED,
    Holds::Flag(false),
    "Whether it goes from stop to stop softly, and not in a straight line.",
);
const WHERE_NOT_WIRED_IS_ITS_OWN: &str =
    "Where it is looked up: on the thing itself, in metres, unless something is wired to it.";

pub(super) static ABOUT: [About; 30] = [
    About {
        sort: Sort::Number,
        name: "number",
        title: "Number",
        among: VALUES,
        says: "A number of your choosing, within a range.",
        settings: &[
            setting(USUAL, number(0.5, -FARTHEST, FARTHEST), "The number."),
            setting(
                "least",
                number(0.0, -FARTHEST, FARTHEST),
                "The least it can be set to.",
            ),
            setting(
                "most",
                number(1.0, -FARTHEST, FARTHEST),
                "The most it can be set to.",
            ),
            OFFERS,
            HINTS,
        ],
        takes: &[],
        gives: &[gives(VALUE, NUMBER, "The number.")],
    },
    About {
        sort: Sort::Colour,
        name: "colour",
        title: "Colour",
        among: VALUES,
        says: "A colour of your choosing.",
        settings: &[
            setting(USUAL, Holds::Colour([0.5; 3]), "The colour."),
            OFFERS,
            HINTS,
        ],
        takes: &[],
        gives: &[gives(VALUE, COLOUR, "The colour.")],
    },
    About {
        sort: Sort::Switch,
        name: "switch",
        title: "Switch",
        among: VALUES,
        says: "On or off: one where it is on and nothing where it is off, to mix by.",
        settings: &[
            setting(USUAL, Holds::Flag(true), "Whether it is on."),
            OFFERS,
            HINTS,
        ],
        takes: &[],
        gives: &[gives(VALUE, Of::This(Carries::Switch), "Whether it is on.")],
    },
    About {
        sort: Sort::Shared,
        name: "shared",
        title: "Shared value",
        among: VALUES,
        says: "A value the whole project shares, set in one place for every material that reads it.",
        settings: &[
            setting(
                READS,
                Holds::Shared,
                "Which of the values the project shares it is.",
            ),
            setting(
                OF,
                Holds::OneOf(KINDS_SHARED),
                "What that value is: a number, a colour or a switch.",
            ),
        ],
        takes: &[],
        gives: &[gives(VALUE, Of::TheNode, "The value, as it is now.")],
    },
    About {
        sort: Sort::Picture,
        name: "picture",
        title: "Picture",
        among: VALUES,
        says: "A picture of the project, read where the thing lays it or where it is told to.",
        settings: &[
            setting(FILE, Holds::File, "The picture."),
            setting(
                HOLDS,
                Holds::OneOf(&[
                    HOLDS_COLOUR,
                    HOLDS_RELIEF,
                    HOLDS_FINISH,
                    HOLDS_DATA,
                    HOLDS_CHANNELS,
                ]),
                "What it holds: a colour, a relief as a normal map, a finish with roughness in green and metal in blue, one value, in red, or channels, four values as they are.",
            ),
            OFFERS,
            HINTS,
        ],
        takes: &[
            takes(
                "where",
                SPOT,
                Unwired::Spot,
                "Where on the picture it is read: a place on it, or from three sides.",
            ),
            takes(
                "strength",
                NUMBER,
                own(1.0, 0.0, 4.0),
                "How strongly a relief leans the surface.",
            ),
            takes(
                "from",
                Of::This(Carries::Picture),
                Unwired::ItsOwnPicture,
                "The picture of another node, read here a second time.",
            ),
        ],
        gives: &[],
    },
    About {
        sort: Sort::Spot,
        name: "spot",
        title: "Place on pictures",
        among: WHERE,
        says: "Where a point of the thing lies on its pictures, as its model lays them.",
        settings: &[setting(
            "set",
            Holds::Whole {
                usual: 0.0,
                least: 0.0,
                most: 7.0,
            },
            "Which of the ways its model lays pictures, the first being 0.",
        )],
        takes: &[],
        gives: &[gives(
            "where",
            SPOT,
            "The place, for a picture or for tiles.",
        )],
    },
    About {
        sort: Sort::Tiled,
        name: "tiled",
        title: "Tiles",
        among: WHERE,
        says: "Repeats, turns and moves a place on the pictures.",
        settings: NOTHING_ELSE,
        takes: &[
            takes("where", SPOT, Unwired::Spot, "The place that is repeated."),
            takes(
                "across",
                NUMBER,
                own(1.0, 0.1, 20.0),
                "How many times it repeats across.",
            ),
            takes(
                "down",
                NUMBER,
                own(1.0, 0.1, 20.0),
                "How many times it repeats down.",
            ),
            takes(
                "turned",
                NUMBER,
                own(0.0, -180.0, 180.0),
                "How far it is turned, in degrees.",
            ),
            takes(
                "moved",
                TWO,
                own(0.0, -1.0, 1.0),
                "How far it is moved across and down, in pictures.",
            ),
        ],
        gives: &[gives("where", SPOT, "The place, repeated.")],
    },
    About {
        sort: Sort::Sides,
        name: "sides",
        title: "Three sides",
        among: WHERE,
        says: "Lays a picture from three sides at once, so it needs no laying out and shows no seam.",
        settings: &[setting(
            OF,
            Holds::OneOf(&["own", "world"]),
            "Whose metres it goes by: the thing's own, which go along with it, or the world's.",
        )],
        takes: &[takes(
            "repeats",
            NUMBER,
            own(1.0, 0.05, 10.0),
            "How many times a picture repeats in a metre.",
        )],
        gives: &[gives(
            "where",
            Of::This(Carries::Sides),
            "The three places, for a picture.",
        )],
    },
    About {
        sort: Sort::Place,
        name: "place",
        title: "Where it is",
        among: WHERE,
        says: "Where the point stands, in metres, and which way the surface faces there.",
        settings: NOTHING_ELSE,
        takes: &[],
        gives: &[
            gives(
                "own",
                THREE,
                "Where it is on the thing itself, from the middle of it, which goes along with it.",
            ),
            gives(
                "varied",
                THREE,
                "The same, and elsewhere for each thing, so that two of them differ.",
            ),
            gives("world", THREE, "Where it is in the world."),
            gives("normal", THREE, "Which way the surface faces in the world."),
            gives(
                "own_normal",
                THREE,
                "Which way it faces on the thing itself.",
            ),
            gives(
                "across",
                NUMBER,
                "How many metres wide the pixel or the ray is there, to fade what is finer.",
            ),
            gives(
                "chance",
                NUMBER,
                "A number from 0 to 1 of the thing's own, the same all over it.",
            ),
        ],
    },
    About {
        sort: Sort::Facing,
        name: "facing",
        title: "Facing the eye",
        among: WHERE,
        says: "How squarely the surface faces the eye, and its edge where it turns away.",
        settings: NOTHING_ELSE,
        takes: &[
            takes(
                "normal",
                THREE,
                Unwired::Normal,
                "Which way the surface faces.",
            ),
            takes(
                "sharpness",
                NUMBER,
                own(3.0, 0.5, 8.0),
                "How narrow the edge is.",
            ),
        ],
        gives: &[
            gives(
                "edge",
                NUMBER,
                "One where it turns away from the eye, nothing where it faces it.",
            ),
            gives(
                "facing",
                NUMBER,
                "One where it faces the eye, nothing where it turns away.",
            ),
        ],
    },
    About {
        sort: Sort::Tint,
        name: "tint",
        title: "Colour of the corners",
        among: WHERE,
        says: "The colour its model paints on its corners, white where it paints none.",
        settings: NOTHING_ELSE,
        takes: &[],
        gives: &[
            gives("colour", COLOUR, "The colour."),
            gives(
                "alpha",
                NUMBER,
                "Its alpha, one on a model that says it is solid.",
            ),
        ],
    },
    About {
        sort: Sort::Seconds,
        name: "seconds",
        title: "Time",
        among: WHERE,
        says: "The seconds that have passed, for what flows or flickers.",
        settings: NOTHING_ELSE,
        takes: &[takes(
            "rate",
            NUMBER,
            own(1.0, -4.0, 4.0),
            "How fast it goes by.",
        )],
        gives: &[gives(VALUE, NUMBER, "The seconds, times the rate.")],
    },
    About {
        sort: Sort::Reckon,
        name: "reckon",
        title: "Reckon",
        among: RECKONING,
        says: "Two values added, taken away, multiplied and so on.",
        settings: &[
            setting(
                WAY,
                Holds::OneOf(&[
                    "add",
                    "subtract",
                    "multiply",
                    "divide",
                    "power",
                    "least",
                    "greatest",
                    "remainder",
                ]),
                "What is done with the two. What is divided by nothing is nothing.",
            ),
            WIDTH,
        ],
        takes: &[
            takes("a", Of::TheNode, own(0.0, -1.0, 1.0), "The first."),
            takes("b", Of::TheNode, own(1.0, -1.0, 1.0), "The second."),
        ],
        gives: &[gives(VALUE, Of::TheNode, "What comes of it.")],
    },
    About {
        sort: Sort::Shaped,
        name: "shaped",
        title: "Shape",
        among: RECKONING,
        says: "One value turned over, rounded, bent or held between nothing and one.",
        settings: &[
            setting(
                WAY,
                Holds::OneOf(&[
                    "turned over",
                    "held",
                    "eased",
                    "size",
                    "opposite",
                    "whole",
                    "fraction",
                    "sine",
                    "cosine",
                    "root",
                ]),
                "What is done with it: turned over is one less it, held stays between 0 and 1, size is it without its sign.",
            ),
            WIDTH,
        ],
        takes: &[takes("a", Of::TheNode, own(0.5, 0.0, 1.0), "The value.")],
        gives: &[gives(VALUE, Of::TheNode, "What comes of it.")],
    },
    About {
        sort: Sort::Mix,
        name: "mix",
        title: "Mix",
        among: RECKONING,
        says: "Goes over from one value into another by a share.",
        settings: &[setting(
            OF,
            Holds::OneOf(&["colour", "number", "two", "three"]),
            "What it works on: a number, two, three or a colour.",
        )],
        takes: &[
            takes(
                "a",
                Of::TheNode,
                own(0.0, 0.0, 1.0),
                "What it is at a share of 0.",
            ),
            takes(
                "b",
                Of::TheNode,
                own(1.0, 0.0, 1.0),
                "What it is at a share of 1.",
            ),
            takes(
                "share",
                NUMBER,
                own(0.5, 0.0, 1.0),
                "How much of the second there is.",
            ),
        ],
        gives: &[gives(VALUE, Of::TheNode, "The two mixed.")],
    },
    About {
        sort: Sort::Remap,
        name: "remap",
        title: "Remap",
        among: RECKONING,
        says: "Stretches a number from one range over another.",
        settings: &[setting(
            "held",
            Holds::Flag(true),
            "Whether it stays within the range it is stretched over.",
        )],
        takes: &[
            takes(VALUE, NUMBER, own(0.5, 0.0, 1.0), "The number."),
            takes(
                "from_least",
                NUMBER,
                own(0.0, 0.0, 1.0),
                "Where the range it comes from begins.",
            ),
            takes(
                "from_most",
                NUMBER,
                own(1.0, 0.0, 1.0),
                "Where the range it comes from ends.",
            ),
            takes(
                "to_least",
                NUMBER,
                own(0.0, 0.0, 1.0),
                "What the beginning becomes.",
            ),
            takes(
                "to_most",
                NUMBER,
                own(1.0, 0.0, 1.0),
                "What the end becomes.",
            ),
        ],
        gives: &[gives(VALUE, NUMBER, "The number, stretched.")],
    },
    About {
        sort: Sort::Ramp,
        name: "ramp",
        title: "Ramp of colours",
        among: RECKONING,
        says: "Turns a number into a colour along stops of your choosing.",
        settings: &[
            setting(
                STOPS,
                Holds::Stops { are_colours: true },
                "Where each colour stands, and the colour.",
            ),
            IS_EASED,
        ],
        takes: &[takes(
            VALUE,
            NUMBER,
            own(0.5, 0.0, 1.0),
            "Where along the ramp.",
        )],
        gives: &[gives("colour", COLOUR, "The colour there.")],
    },
    About {
        sort: Sort::Curve,
        name: "curve",
        title: "Curve",
        among: RECKONING,
        says: "Bends a number along points of your choosing.",
        settings: &[
            setting(
                STOPS,
                Holds::Stops { are_colours: false },
                "Where each point stands, and how high.",
            ),
            IS_EASED,
        ],
        takes: &[takes(
            VALUE,
            NUMBER,
            own(0.5, 0.0, 1.0),
            "Where along the curve.",
        )],
        gives: &[gives(VALUE, NUMBER, "How high it is there.")],
    },
    About {
        sort: Sort::Apart,
        name: "apart",
        title: "Take apart",
        among: RECKONING,
        says: "The three numbers of a colour or of a place, each by itself, and how light the colour is.",
        settings: NOTHING_ELSE,
        takes: &[takes(
            VALUE,
            THREE,
            own(0.5, 0.0, 1.0),
            "What is taken apart.",
        )],
        gives: &[
            gives("x", NUMBER, "The first: red, or across."),
            gives("y", NUMBER, "The second: green, or up."),
            gives("z", NUMBER, "The third: blue, or along."),
            gives("light", NUMBER, "How light it is as a colour."),
        ],
    },
    About {
        sort: Sort::Together,
        name: "together",
        title: "Put together",
        among: RECKONING,
        says: "Three numbers as one place or one colour.",
        settings: NOTHING_ELSE,
        takes: &[
            takes(
                "x",
                NUMBER,
                own(0.0, 0.0, 1.0),
                "The first: red, or across.",
            ),
            takes("y", NUMBER, own(0.0, 0.0, 1.0), "The second: green, or up."),
            takes(
                "z",
                NUMBER,
                own(0.0, 0.0, 1.0),
                "The third: blue, or along.",
            ),
        ],
        gives: &[gives(VALUE, THREE, "The three.")],
    },
    About {
        sort: Sort::Noise,
        name: "noise",
        title: "Noise",
        among: PATTERNS,
        says: "Soft patches with finer ones upon them, from 0 to 1, and no seam anywhere.",
        settings: &[setting(
            "detail",
            Holds::Whole {
                usual: 4.0,
                least: 1.0,
                most: 8.0,
            },
            "How many times finer patches are laid upon the last.",
        )],
        takes: &[
            takes(
                "where",
                THREE,
                Unwired::OwnPlace,
                WHERE_NOT_WIRED_IS_ITS_OWN,
            ),
            takes(
                "scale",
                NUMBER,
                own(4.0, 0.1, 100.0),
                "How many patches there are in a metre.",
            ),
        ],
        gives: &[gives(
            VALUE,
            NUMBER,
            "How much of a patch there is, from 0 to 1.",
        )],
    },
    About {
        sort: Sort::Cells,
        name: "cells",
        title: "Cells",
        among: PATTERNS,
        says: "Space parted among points strewn about, as cracked mud or scales are.",
        settings: NOTHING_ELSE,
        takes: &[
            takes(
                "where",
                THREE,
                Unwired::OwnPlace,
                WHERE_NOT_WIRED_IS_ITS_OWN,
            ),
            takes(
                "scale",
                NUMBER,
                own(4.0, 0.1, 100.0),
                "How many cells there are in a metre.",
            ),
        ],
        gives: &[
            gives(
                "edge",
                NUMBER,
                "How far it is to the edge of the cell: nothing on it.",
            ),
            gives("middle", NUMBER, "How far it is to the middle of the cell."),
            gives("chance", NUMBER, "A number from 0 to 1 of the cell's own."),
        ],
    },
    About {
        sort: Sort::Relief,
        name: "relief",
        title: "Relief from height",
        among: SURFACES,
        says: "Leans the surface as if it rose and sank by a height.",
        settings: NOTHING_ELSE,
        takes: &[
            takes(
                "height",
                NUMBER,
                own(0.0, 0.0, 1.0),
                "How high it is; a pattern or a picture is wired here.",
            ),
            takes(
                "deep",
                NUMBER,
                own(0.01, 0.0, 0.1),
                "How many metres a height of 1 is.",
            ),
        ],
        gives: &[gives("normal", THREE, "Which way the surface faces then.")],
    },
    About {
        sort: Sort::Surface,
        name: "surface",
        title: "Surface",
        among: SURFACES,
        says: "How a surface looks: its colour, its finish, how it leans and glows, and where it has holes.",
        settings: NOTHING_ELSE,
        takes: &[
            takes("colour", COLOUR, own(0.5, 0.0, 1.0), "Its colour."),
            takes(
                "metal",
                NUMBER,
                own(0.0, 0.0, 1.0),
                "How much of a metal it is.",
            ),
            takes("roughness", NUMBER, own(0.6, 0.0, 1.0), "How rough it is."),
            takes(
                "reflectance",
                NUMBER,
                own(0.04, 0.0, 0.2),
                "How much light what is no metal throws back squarely: 0.02 is water, 0.04 most things, 0.17 diamond.",
            ),
            takes(
                "occlusion",
                NUMBER,
                own(1.0, 0.0, 1.0),
                "How much of the light about reaches it.",
            ),
            takes(
                "normal",
                THREE,
                Unwired::Normal,
                "Which way it faces; a relief is wired here.",
            ),
            takes(
                "glow",
                COLOUR,
                own(1.0, 0.0, 1.0),
                "The colour it glows in.",
            ),
            takes(
                "nits",
                NUMBER,
                own(0.0, 0.0, 10_000.0),
                "How brightly it glows, in nits.",
            ),
            takes(
                OPACITY,
                NUMBER,
                own(WHOLLY_THERE, 0.0, 1.0),
                "How much of it is there: 0 is a hole, and between a share of it is.",
            ),
            takes(
                LETS_THROUGH,
                NUMBER,
                own(NOTHING_GOES_THROUGH, 0.0, 1.0),
                "How much of the light scattered by it comes out behind, as with leaves and cloth.",
            ),
            takes(
                SHEEN,
                COLOUR,
                own(0.0, 0.0, 1.0),
                "The colour of the light its fibres give back where one looks along them, as velvet and wool do; black, it has none.",
            ),
            takes(
                SHEEN_ROUGHNESS,
                NUMBER,
                own(0.5, 0.0, 1.0),
                "How far that light spreads: low, it stays about the edges as on velvet; high, it lies over all of it as on wool.",
            ),
            takes(
                SEEPS,
                NUMBER,
                own(0.0, 0.0, 1.0),
                "How much of the light it scatters goes about beneath its surface first and comes out at another place of the same thing.",
            ),
            takes(
                SEEPS_MILLIMETRES,
                THREE,
                own(10.0, 0.0, 60_000.0),
                "How far red, green and blue light gets in it, in millimetres, before it has turned about.",
            ),
            takes(
                SEEPS_FORWARD,
                NUMBER,
                own(0.0, -1.0, 1.0),
                "How much that light goes on ahead where it turns: 0 is every way alike, towards 1 straight on, below 0 back.",
            ),
            takes(
                COAT,
                NUMBER,
                own(0.0, 0.0, 1.0),
                "How much of it lies under a clear coat that mirrors by a finish of its own, as lacquer and the clear over car paint do.",
            ),
            takes(
                COAT_ROUGHNESS,
                NUMBER,
                own(0.05, 0.0, 1.0),
                "How rough that coat is, whatever lies beneath it.",
            ),
            takes(
                COAT_NORMAL,
                THREE,
                Unwired::Normal,
                "Which way the coat faces; a relief of its own is wired here, and without one it lies smooth over the relief beneath.",
            ),
            takes(
                GRAIN,
                NUMBER,
                own(0.0, 0.0, 1.0),
                "How far what it mirrors is drawn out along its grain, as on brushed metal and satin.",
            ),
            takes(
                GRAIN_TURNED,
                NUMBER,
                own(0.0, -180.0, 180.0),
                "How far that grain is turned, in degrees, from the way pictures run across, towards the way they run up.",
            ),
        ],
        gives: &[gives("surface", SURFACE, "The surface.")],
    },
    About {
        sort: Sort::Layer,
        name: "layer",
        title: "Layer",
        among: SURFACES,
        says: "One whole surface laid over another by a share, as moss is over stone.",
        settings: NOTHING_ELSE,
        takes: &[
            takes(
                "under",
                SURFACE,
                Unwired::PlainSurface,
                "The surface beneath.",
            ),
            takes(
                "over",
                SURFACE,
                Unwired::PlainSurface,
                "The surface laid over it.",
            ),
            takes(
                "share",
                NUMBER,
                own(0.5, 0.0, 1.0),
                "How much of the one above there is.",
            ),
        ],
        gives: &[gives("surface", SURFACE, "The two as one.")],
    },
    About {
        sort: Sort::End,
        name: "end",
        title: "Material",
        among: SURFACES,
        says: "What is worn: the surface wired here is what the material looks like.",
        settings: NOTHING_ELSE,
        takes: &[takes(
            "surface",
            SURFACE,
            Unwired::PlainSurface,
            "The surface that is worn.",
        )],
        gives: &[],
    },
    About {
        sort: Sort::Code,
        name: "code",
        title: "Code",
        among: YOUR_OWN,
        says: "A few lines of Slang of your own, that take values and give one.",
        settings: &[
            setting(
                TAKES,
                Holds::Named,
                "What it takes: each a name and what it is, and called by that name in the lines.",
            ),
            setting(
                GIVES,
                Holds::OneOf(&["number", "two", "three", "colour", "spot", "surface"]),
                "What it gives.",
            ),
            setting(
                TEXT,
                Holds::Text(BEGINS_AS),
                "The lines, which end in return and what is given. They have the place too, as place.",
            ),
        ],
        takes: &[],
        gives: &[],
    },
    About {
        sort: Sort::Group,
        name: "group",
        title: "Group",
        among: YOUR_OWN,
        says: "Several nodes used as one.",
        settings: &[HINTS],
        takes: &[],
        gives: &[],
    },
    About {
        sort: Sort::Takes,
        name: "takes",
        title: "What comes in",
        among: WITHIN_A_GROUP,
        says: "What the group is given, by the name of this node.",
        settings: &[setting(OF, Holds::OneOf(ALL_CARRIED), "What it is."), HINTS],
        takes: &[],
        gives: &[gives(VALUE, Of::TheNode, "What is wired to the group.")],
    },
    About {
        sort: Sort::Gives,
        name: "gives",
        title: "What goes out",
        among: WITHIN_A_GROUP,
        says: "What the group gives, by the name of this node.",
        settings: &[setting(OF, Holds::OneOf(ALL_CARRIED), "What it is."), HINTS],
        takes: &[takes(
            VALUE,
            Of::TheNode,
            own(0.0, 0.0, 1.0),
            "What the group gives.",
        )],
        gives: &[],
    },
];

impl Carries {
    pub const ALL: [Self; 14] = [
        Self::Number,
        Self::Two,
        Self::Three,
        Self::Colour,
        Self::Switch,
        Self::Picture,
        Self::Spot,
        Self::Sides,
        Self::Surface,
        Self::Births,
        Self::Motion,
        Self::Look,
        Self::Strikes,
        Self::Particles,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Number => "number",
            Self::Two => "two",
            Self::Three => "three",
            Self::Colour => "colour",
            Self::Switch => "switch",
            Self::Picture => "picture",
            Self::Spot => "spot",
            Self::Sides => "sides",
            Self::Surface => "surface",
            Self::Births => "births",
            Self::Motion => "motion",
            Self::Look => "look",
            Self::Strikes => "strikes",
            Self::Particles => "particles",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|carries| carries.name() == name)
    }

    pub const fn joins(self, into: Self) -> bool {
        matches!(
            (self, into),
            (
                Self::Number,
                Self::Number | Self::Two | Self::Three | Self::Colour
            ) | (Self::Two, Self::Two | Self::Three)
                | (Self::Three | Self::Colour, Self::Three | Self::Colour)
                | (Self::Switch, Self::Switch | Self::Number)
                | (Self::Picture, Self::Picture)
                | (Self::Spot, Self::Spot | Self::Two | Self::Three)
                | (Self::Sides, Self::Sides)
                | (Self::Surface, Self::Surface)
                | (Self::Births, Self::Births)
                | (Self::Motion, Self::Motion)
                | (Self::Look, Self::Look)
                | (Self::Strikes, Self::Strikes)
                | (Self::Particles, Self::Particles)
        )
    }

    pub const fn numbers(self) -> Option<usize> {
        match self {
            Self::Number => Some(1),
            Self::Two => Some(2),
            Self::Three | Self::Colour => Some(3),
            _ => None,
        }
    }

    pub(super) const fn unwired(self) -> Unwired {
        match self {
            Self::Number | Self::Two | Self::Three | Self::Switch => own(0.0, 0.0, 1.0),
            Self::Colour => own(0.5, 0.0, 1.0),
            Self::Picture => Unwired::ItsOwnPicture,
            Self::Spot | Self::Sides => Unwired::Spot,
            Self::Surface => Unwired::PlainSurface,

            Self::Births | Self::Motion | Self::Look | Self::Strikes | Self::Particles => {
                Unwired::Plain("the usual")
            }
        }
    }
}

impl fmt::Display for Carries {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Number => "a number",
            Self::Two => "two numbers",
            Self::Three => "three numbers",
            Self::Colour => "a colour",
            Self::Switch => "a switch",
            Self::Picture => "a picture",
            Self::Spot => "a place on the pictures",
            Self::Sides => "three sides",
            Self::Surface => "a surface",
            Self::Births => "what is let go",
            Self::Motion => "a movement",
            Self::Look => "a look",
            Self::Strikes => "what strikes",
            Self::Particles => "particles",
        })
    }
}

impl Sort {
    pub fn all() -> impl Iterator<Item = &'static About> {
        ABOUT.iter().chain(&of_effects::ABOUT)
    }

    pub fn all_of(making: Making) -> impl Iterator<Item = &'static About> {
        Self::all().filter(move |about| about.sort.is_of(making))
    }

    pub const fn about(self) -> &'static About {
        let at = self as usize;

        if at < ABOUT.len() {
            &ABOUT[at]
        } else {
            &of_effects::ABOUT[at - ABOUT.len()]
        }
    }

    pub const fn is_of(self, making: Making) -> bool {
        match self {
            Self::Number
            | Self::Colour
            | Self::Switch
            | Self::Reckon
            | Self::Shaped
            | Self::Mix
            | Self::Remap
            | Self::Ramp
            | Self::Curve
            | Self::Apart
            | Self::Together
            | Self::Group
            | Self::Takes
            | Self::Gives => true,

            _ => matches!(making, Making::Effect) == (self as usize >= ABOUT.len()),
        }
    }

    pub const fn has_stops_of_colours(self) -> bool {
        matches!(self, Self::Ramp | Self::LifeColours)
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::all()
            .find(|about| about.name == name)
            .map(|about| about.sort)
    }

    pub const fn is_only_within_a_group(self) -> bool {
        matches!(self, Self::Takes | Self::Gives)
    }
}

impl Carries {
    pub const fn is_of(self, making: Making) -> bool {
        match self {
            Self::Number | Self::Two | Self::Three | Self::Colour | Self::Switch => true,

            Self::Picture | Self::Spot | Self::Sides | Self::Surface => {
                matches!(making, Making::Material)
            }

            Self::Births | Self::Motion | Self::Look | Self::Strikes | Self::Particles => {
                matches!(making, Making::Effect)
            }
        }
    }
}

impl Socket {
    pub fn accepts(&self, given: Carries) -> bool {
        given.joins(self.takes) || self.also == Some(given)
    }
}

impl Setting {
    pub const fn names_a_file(&self) -> bool {
        matches!(self.holds, Holds::File | Holds::EffectFile)
    }
}

impl About {
    pub fn setting(&self, name: &str) -> Option<&'static Setting> {
        self.settings.iter().find(|setting| setting.name == name)
    }
}

#[cfg(test)]
mod tests {
    use super::{Carries, Holds, OF, Of, Sort, WIDTHS};

    #[test]
    fn every_sort_is_told_in_its_own_row_by_a_name_no_other_has() {
        for (at, about) in Sort::all().enumerate() {
            assert_eq!(about.sort as usize, at, "{}", about.name);
            assert_eq!(Sort::named(about.name), Some(about.sort));
            assert!(about.says.ends_with('.'), "{}", about.name);
        }
    }

    #[test]
    fn what_goes_by_the_width_of_its_node_has_a_setting_of_that_width() {
        for about in Sort::all() {
            let goes_by_it = about.takes.iter().any(|taken| taken.of == Of::TheNode)
                || about.gives.iter().any(|given| given.of == Of::TheNode);
            let of = about.setting(OF).map(|setting| setting.holds);

            assert!(
                !goes_by_it
                    || matches!(of, Some(Holds::OneOf(choices)) if choices.iter().all(|choice| Carries::named(choice).is_some())),
                "{}",
                about.name
            );
        }

        assert!(
            WIDTHS
                .iter()
                .all(|width| Carries::named(width)
                    .is_some_and(|carries| carries.numbers().is_some()))
        );
    }

    #[test]
    fn a_value_joins_what_is_as_wide_or_wider_and_never_what_would_lose_some_of_it() {
        for from in Carries::ALL {
            assert!(from.joins(from));

            for into in Carries::ALL {
                let is_narrowed = from
                    .numbers()
                    .zip(into.numbers())
                    .is_some_and(|(from, into)| from > into);

                assert!(!(is_narrowed && from.joins(into)), "{from} into {into}");
            }
        }

        assert!(Carries::Number.joins(Carries::Colour));
        assert!(Carries::Spot.joins(Carries::Three));
        assert!(!Carries::Two.joins(Carries::Colour));
        assert!(!Carries::Two.joins(Carries::Spot));
        assert!(!Carries::Colour.joins(Carries::Switch));
    }
}
