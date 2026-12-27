use super::{
    About, COLOUR, Carries, EASED, FILE, Given, Holds, NOTHING_ELSE, NUMBER, Of, STOPS, Setting,
    Sort, THREE, Taken, Unwired, VALUE, gives, own, setting, takes,
};

const AMONG_PARTICLES: &str = "Each one";
const LET_GO: &str = "Letting go";
const EMITTERS: &str = "Emitter";

pub const SHAPE: &str = "from";
pub const A_POINT: &str = "point";
pub const A_BALL: &str = "ball";
pub const A_BOX: &str = "box";
pub const A_RING: &str = "ring";
pub const WHEN: &str = "when";
pub const AT_ITS_END: &str = "its end";
pub const AT_ITS_BIRTH: &str = "its birth";
pub const ALONG_ITS_WAY: &str = "along its way";
pub const AS_IT_STRIKES: &str = "as it strikes";
pub const DOES: &str = "does";
pub const COLUMNS: &str = "columns";
pub const ROWS: &str = "rows";
pub const SEED: &str = "seed";
pub const ALREADY_GOING: &str = "already_going";
pub const CARRIED: &str = "carried";

const SHAPES: Setting = setting(
    SHAPE,
    Holds::OneOf(&[A_BALL, A_POINT, A_BOX, A_RING]),
    "Where they start: a point, anywhere in a ball or a box, or on a ring that lies flat.",
);

const fn whole(usual: f64, least: f64, most: f64) -> Holds {
    Holds::Whole { usual, least, most }
}

const fn socket(
    name: &'static str,
    of: Of,
    (usual, least, most): (f64, f64, f64),
    says: &'static str,
) -> Taken {
    takes(name, of, own(usual, least, most), says)
}

const fn whole_one(
    name: &'static str,
    carries: Carries,
    unwired: &'static str,
    says: &'static str,
) -> Taken {
    takes(name, Of::This(carries), Unwired::Plain(unwired), says)
}

const fn given(name: &'static str, carries: Carries, says: &'static str) -> Given {
    gives(name, Of::This(carries), says)
}

const EASES: Setting = setting(
    EASED,
    Holds::Flag(false),
    "Whether it goes from stop to stop softly, and not in a straight line.",
);

pub(super) static ABOUT: [About; 13] = [
    About {
        sort: Sort::Chance,
        name: "chance",
        title: "Chance",
        among: AMONG_PARTICLES,
        says: "A number of each one's own between two, the same for all its life. Two of these nodes give numbers that have nothing to do with one another.",
        settings: NOTHING_ELSE,
        takes: &[
            socket("least", NUMBER, (0.0, 0.0, 1.0), "The least it can be."),
            socket("most", NUMBER, (1.0, 0.0, 1.0), "The most it can be."),
        ],
        gives: &[gives(VALUE, NUMBER, "The number.")],
    },
    About {
        sort: Sort::Life,
        name: "life",
        title: "Its life",
        among: AMONG_PARTICLES,
        says: "How far one is through its life.",
        settings: NOTHING_ELSE,
        takes: &[],
        gives: &[
            gives(
                "share",
                NUMBER,
                "From 0 as it is let go to 1 as it is gone.",
            ),
            gives("age", NUMBER, "How many seconds it has lived."),
            gives("lasts", NUMBER, "How many seconds it will have lived."),
        ],
    },
    About {
        sort: Sort::LifeCurve,
        name: "life-curve",
        title: "Curve over its life",
        among: AMONG_PARTICLES,
        says: "A number that goes along a curve from its birth to its end.",
        settings: &[
            setting(
                STOPS,
                Holds::Stops { are_colours: false },
                "Where in its life each point stands, from 0 to 1, and how high.",
            ),
            EASES,
        ],
        takes: &[socket(
            "times",
            NUMBER,
            (1.0, 0.0, 10.0),
            "What the height is multiplied by.",
        )],
        gives: &[gives(VALUE, NUMBER, "How high it is now.")],
    },
    About {
        sort: Sort::LifeColours,
        name: "life-colours",
        title: "Colours over its life",
        among: AMONG_PARTICLES,
        says: "A colour that goes from one to the next from its birth to its end.",
        settings: &[
            setting(
                STOPS,
                Holds::Stops { are_colours: true },
                "Where in its life each colour stands, from 0 to 1, and the colour.",
            ),
            EASES,
        ],
        takes: &[],
        gives: &[gives("colour", COLOUR, "The colour it has now.")],
    },
    About {
        sort: Sort::Born,
        name: "born",
        title: "Where it was let go",
        among: AMONG_PARTICLES,
        says: "What sets one apart as it is let go: where in the ball or the box, and which of those let go together.",
        settings: NOTHING_ELSE,
        takes: &[],
        gives: &[
            gives(
                "place",
                THREE,
                "How far it is from the middle of what they start in, in metres.",
            ),
            gives(
                "turn",
                NUMBER,
                "Which one it is of those another lets go, from 0 for the first to nearly 1 for the last.",
            ),
        ],
    },
    About {
        sort: Sort::Handed,
        name: "handed",
        title: "What let it go",
        among: AMONG_PARTICLES,
        says: "How the one that let it go was at that moment, where another lets it go.",
        settings: NOTHING_ELSE,
        takes: &[],
        gives: &[
            gives("colour", COLOUR, "Its colour then."),
            gives("size", NUMBER, "How far across it was, in metres."),
            gives("opacity", NUMBER, "How much it hid."),
            gives("nits", NUMBER, "How brightly it glowed."),
            gives(
                "speed",
                NUMBER,
                "How fast it went, in metres a second; nothing where it struck.",
            ),
            gives("share", NUMBER, "How far it was through its life."),
        ],
    },
    About {
        sort: Sort::Births,
        name: "births",
        title: "Let go",
        among: LET_GO,
        says: "How many are let go, when and where.",
        settings: &[
            SHAPES,
            setting(
                ALREADY_GOING,
                Holds::Flag(true),
                "Whether it looks as if it had been going for long when the scene begins.",
            ),
            setting(
                SEED,
                whole(0.0, 0.0, 1e6),
                "Tells one from another; the same number does the same every time.",
            ),
        ],
        takes: &[
            socket(
                "a_second",
                NUMBER,
                (30.0, 0.0, 500.0),
                "How many are let go a second.",
            ),
            socket(
                "burst",
                NUMBER,
                (0.0, 0.0, 500.0),
                "How many are let go at once when it starts, and each time it is let go again.",
            ),
            socket(
                "waits",
                NUMBER,
                (0.0, 0.0, 10.0),
                "How many seconds after the effect it starts.",
            ),
            socket(
                "goes_on",
                NUMBER,
                (0.0, 0.0, 10.0),
                "For how many seconds it lets them go; 0 is for as long as the effect plays.",
            ),
            socket(
                "size",
                THREE,
                (0.3, 0.0, 2.0),
                "How large what they start in is along each side, in metres.",
            ),
            socket(
                "at",
                THREE,
                (0.0, -2.0, 2.0),
                "Where the middle of it is, in metres from where the effect stands.",
            ),
        ],
        gives: &[given(
            "births",
            Carries::Births,
            "What an emitter lets go by.",
        )],
    },
    About {
        sort: Sort::LetGo,
        name: "let-go",
        title: "Let go by another",
        among: LET_GO,
        says: "Each one of another emitter lets some go, from where it is then.",
        settings: &[
            setting(
                WHEN,
                Holds::OneOf(&[AT_ITS_END, AT_ITS_BIRTH, ALONG_ITS_WAY, AS_IT_STRIKES]),
                "When it does: at its end, as it is let go itself, all along its way, or as it strikes something.",
            ),
            SHAPES,
            setting(
                SEED,
                whole(0.0, 0.0, 1e6),
                "Tells one from another; the same number does the same every time.",
            ),
        ],
        takes: &[
            whole_one(
                "of",
                Carries::Particles,
                "nothing yet",
                "The emitter whose particles let these go.",
            ),
            socket(
                "how_many",
                NUMBER,
                (20.0, 0.0, 200.0),
                "How many each lets go; along its way, how many a second.",
            ),
            socket(
                "keeps_speed",
                NUMBER,
                (0.0, 0.0, 1.0),
                "How much of the speed of the one that lets them go they start with, over their own.",
            ),
            socket(
                "size",
                THREE,
                (0.0, 0.0, 2.0),
                "How large what they start in is along each side, in metres.",
            ),
        ],
        gives: &[given(
            "births",
            Carries::Births,
            "What an emitter lets go by.",
        )],
    },
    About {
        sort: Sort::Moves,
        name: "moves",
        title: "Movement",
        among: EMITTERS,
        says: "How each one moves. It is settled as one is let go, so that where it is follows from its age alone.",
        settings: NOTHING_ELSE,
        takes: &[
            takes(
                "toward",
                THREE,
                Unwired::Own {
                    usual: [0.0, 1.0, 0.0],
                    least: -1.0,
                    most: 1.0,
                },
                "Which way they start, as the effect is turned.",
            ),
            socket(
                "speed",
                NUMBER,
                (1.0, 0.0, 20.0),
                "How fast they start, in metres a second.",
            ),
            socket(
                "spread",
                NUMBER,
                (20.0, 0.0, 180.0),
                "How far from that way they start, in degrees; 180 is every way.",
            ),
            socket(
                "weight",
                NUMBER,
                (0.0, -2.0, 2.0),
                "How strongly they fall, 1 as a stone does; negative rises.",
            ),
            socket(
                "drag",
                NUMBER,
                (1.0, 0.0, 10.0),
                "How fast the air slows them and the wind takes them along, by the second; the same for all.",
            ),
            socket(
                "swirls",
                NUMBER,
                (0.0, 0.0, 5.0),
                "How far the air stirs them from their way over their life, in metres.",
            ),
            socket(
                "spin",
                NUMBER,
                (0.0, 0.0, 720.0),
                "How fast the fastest of them turn, in degrees a second.",
            ),
        ],
        gives: &[given("motion", Carries::Motion, "How they move.")],
    },
    About {
        sort: Sort::Looks,
        name: "looks",
        title: "Look",
        among: EMITTERS,
        says: "How each one looks, which may change all through its life.",
        settings: &[
            setting(
                FILE,
                Holds::File,
                "A picture of one, or a sheet of frames played once over its life; nothing draws a soft ball.",
            ),
            setting(
                COLUMNS,
                whole(1.0, 1.0, 64.0),
                "How many frames the picture is cut into across.",
            ),
            setting(
                ROWS,
                whole(1.0, 1.0, 64.0),
                "How many frames the picture is cut into down.",
            ),
        ],
        takes: &[
            socket(
                "size",
                NUMBER,
                (0.3, 0.0, 5.0),
                "How far across one is, in metres.",
            ),
            socket(
                "colour",
                COLOUR,
                (0.8, 0.0, 1.0),
                "What colour of the light it gives back, and glows in.",
            ),
            socket(
                "opacity",
                NUMBER,
                (0.3, 0.0, 1.0),
                "How much it hides, from 0 to 1.",
            ),
            socket(
                "nits",
                NUMBER,
                (0.0, 0.0, 10_000.0),
                "How brightly it glows, in nits.",
            ),
            socket(
                "ragged",
                NUMBER,
                (0.5, 0.0, 1.0),
                "How ragged one is where no picture says, from 0 for a soft ball to 1; the same for all.",
            ),
            socket(
                "streaks",
                NUMBER,
                (0.0, 0.0, 1.0),
                "How many seconds of its way one is drawn out over; the same for all.",
            ),
        ],
        gives: &[given("look", Carries::Look, "How they look.")],
    },
    About {
        sort: Sort::Strikes,
        name: "strikes",
        title: "Where it strikes",
        among: EMITTERS,
        says: "What one does where it strikes a wall, the ground, water or anything else that is seen.",
        settings: &[setting(
            DOES,
            Holds::OneOf(&["bounces", "slides", "stays", "goes"]),
            "What it does: bounces, slides along it, stays there lying flat, or goes; in a flat scene all pass.",
        )],
        takes: &[
            socket(
                "keeps_along",
                NUMBER,
                (0.7, 0.0, 1.0),
                "How much of its speed along a surface it keeps; one that slides keeps as much of it with every second.",
            ),
            socket(
                "keeps_against",
                NUMBER,
                (0.4, 0.0, 1.0),
                "How much of its speed against a surface it springs back with.",
            ),
            socket(
                "solid",
                NUMBER,
                (0.5, 0.0, 1.0),
                "How much of its size is solid to what it strikes.",
            ),
            socket(
                "at_most",
                NUMBER,
                (0.0, 0.0, 10.0),
                "How often it strikes before it is gone; 0 is as often as it lives to.",
            ),
        ],
        gives: &[given(
            "strikes",
            Carries::Strikes,
            "What they do where they strike.",
        )],
    },
    About {
        sort: Sort::Emitter,
        name: "emitter",
        title: "Emitter",
        among: EMITTERS,
        says: "Lets particles go. An effect is all of its emitters together.",
        settings: &[setting(
            CARRIED,
            Holds::Flag(false),
            "Whether what is aloft goes with its entity, as a glow about a sword, instead of staying where it was let go; one let go by another goes as that one does, and one that strikes is not carried.",
        )],
        takes: &[
            whole_one(
                "births",
                Carries::Births,
                "30 a second",
                "How many are let go, when and where.",
            ),
            socket(
                "life",
                NUMBER,
                (2.0, 0.1, 10.0),
                "How long one lasts, in seconds; settled as it is let go.",
            ),
            socket(
                "varies",
                NUMBER,
                (0.3, 0.0, 1.0),
                "How far lives, speeds and sizes fall short of what is said, from 0 to 1.",
            ),
            whole_one("motion", Carries::Motion, "slowly up", "How they move."),
            whole_one("look", Carries::Look, "soft and grey", "How they look."),
            whole_one(
                "strikes",
                Carries::Strikes,
                "pass through",
                "What they do where they strike something.",
            ),
        ],
        gives: &[given(
            "particles",
            Carries::Particles,
            "What it lets go, for each of them to let others go.",
        )],
    },
    About {
        sort: Sort::Effect,
        name: "effect",
        title: "Another effect",
        among: EMITTERS,
        says: "All the emitters of another effect, beside these or let go by one of them. Its values are the usual ones.",
        settings: &[setting(FILE, Holds::EffectFile, "The file of the effect.")],
        takes: &[whole_one(
            "births",
            Carries::Births,
            "as it says itself",
            "What of these lets it go: each of its emitters then lets go at once what it says it does when it starts.",
        )],
        gives: &[],
    },
];
