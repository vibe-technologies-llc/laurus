use crate::verb::{Gives, Takes};

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub enum Hook {
    Begins,
    ComesBack,
    EachFrame,
    EachStep,
    Leads,
    Touches,
    LetsGo,
    Told,
    Joins,
    Leaves,
    Ends,
    TurnsTo,
    ComesTo,
    Beats,
    Speaks,
    PicksUp,
    WouldTake,
    SetsDown,
    PutsBack,
    StandsOn,
    Finishes,
}

const SECONDS: &[(&str, Takes)] = &[("seconds", Takes::Number)];
const OTHER: &[(&str, Takes)] = &[("other", Takes::Entity)];
const OTHER_AND_BLOW: &[(&str, Takes)] = &[("other", Takes::Entity), ("blow", Takes::Table)];
const PLAYER: &[(&str, Takes)] = &[("player", Takes::Number)];
const WHAT_AND_WITH_IT: &[(&str, Takes)] = &[("what", Takes::Text), ("with_it", Takes::Anything)];
const WHAT_WITH_IT_AND_HOW: &[(&str, Takes)] = &[
    ("what", Takes::Text),
    ("with_it", Takes::Anything),
    ("how", Takes::Anything),
];

impl Hook {
    pub const ALL: [Self; 21] = [
        Self::Begins,
        Self::ComesBack,
        Self::EachFrame,
        Self::EachStep,
        Self::Leads,
        Self::Touches,
        Self::LetsGo,
        Self::Told,
        Self::Joins,
        Self::Leaves,
        Self::Ends,
        Self::TurnsTo,
        Self::ComesTo,
        Self::Beats,
        Self::Speaks,
        Self::PicksUp,
        Self::WouldTake,
        Self::SetsDown,
        Self::PutsBack,
        Self::StandsOn,
        Self::Finishes,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Begins => "begins",
            Self::ComesBack => "comes_back",
            Self::EachFrame => "each_frame",
            Self::EachStep => "each_step",
            Self::Leads => "leads",
            Self::Touches => "touches",
            Self::LetsGo => "lets_go",
            Self::Told => "told",
            Self::Joins => "joins",
            Self::Leaves => "leaves",
            Self::Ends => "ends",
            Self::TurnsTo => "turns_to",
            Self::ComesTo => "comes_to",
            Self::Beats => "beats",
            Self::Speaks => "speaks",
            Self::PicksUp => "picks_up",
            Self::WouldTake => "would_take",
            Self::SetsDown => "sets_down",
            Self::PutsBack => "puts_back",
            Self::StandsOn => "stands_on",
            Self::Finishes => "finishes",
        }
    }

    pub const fn takes(self) -> &'static [(&'static str, Takes)] {
        match self {
            Self::Begins | Self::ComesBack => &[],
            Self::EachFrame | Self::EachStep => SECONDS,
            Self::Leads => &[("player", Takes::Number), ("seconds", Takes::Number)],
            Self::Touches => OTHER_AND_BLOW,
            Self::LetsGo => OTHER,
            Self::Told => WHAT_WITH_IT_AND_HOW,
            Self::Joins | Self::Leaves => PLAYER,
            Self::Ends => &[("what", Takes::Entity)],
            Self::TurnsTo => &[("state", Takes::Text)],
            Self::ComesTo => &[("node", Takes::Text)],
            Self::Beats => &[
                ("music", Takes::Entity),
                ("bar", Takes::Number),
                ("beat", Takes::Number),
            ],
            Self::Speaks => &[("language", Takes::Text)],
            Self::PicksUp | Self::PutsBack => &[("thing", Takes::Entity)],
            Self::WouldTake => &[("thing", Takes::Entity), ("place", Takes::Entity)],
            Self::SetsDown => &[("thing", Takes::Entity), ("place", Takes::Anything)],
            Self::StandsOn => &[("what", Takes::Text), ("button", Takes::Entity)],
            Self::Finishes => &[("clip", Takes::Text), ("sprite", Takes::Entity)],
        }
    }

    pub fn shapes(self) -> Vec<&'static [(&'static str, Takes)]> {
        match self {
            Self::Touches => vec![OTHER, OTHER_AND_BLOW],
            Self::Told => vec![WHAT_AND_WITH_IT, WHAT_WITH_IT_AND_HOW],
            _ => vec![self.takes()],
        }
    }

    pub fn is_written_to_take(self, takes: usize) -> bool {
        self.shapes().iter().any(|shape| shape.len() == takes)
    }

    pub const fn gives(self) -> Gives {
        match self {
            Self::WouldTake => Gives::Flag,
            _ => Gives::Nothing,
        }
    }

    pub const fn says(self) -> &'static str {
        match self {
            Self::Begins => {
                "Called once, when the entity first plays; its variables are already what the scene says."
            }

            Self::ComesBack => {
                "Called instead of begins when a saved game is loaded, its variables already what they were."
            }

            Self::EachFrame => "Called every frame with the seconds since the last one.",

            Self::EachStep => {
                "Called every fixed step of the physics with its seconds, so what moves bodies goes here."
            }

            Self::Leads => {
                "Called every fixed step for each player with its seconds, hearing what that player holds alone; what it walks or moves is moved at once on the machine of one who joined, and put right by the host."
            }

            Self::Touches => {
                "Called when a solid of the entity begins to touch another's; one that also takes blow is handed a table of at, where they met, made_of, what other sounds like there, facing, the way out of other toward the entity, speed, the metres a second at which they came together along it, and push, the newton seconds between them, each left out where there is none: what only passes through a solid that lets through has at and made_of alone."
            }

            Self::LetsGo => "Called when a solid of the entity stops touching another's.",

            Self::Told => {
                "Called with what tell, after or a button said, and what came with it, or () when nothing did; one that also takes how is handed \"double\" for a button pressed twice in a row by the pointer and \"second\" for the second button of the mouse pressed on one, which is told to no other, and () otherwise."
            }

            Self::Joins => {
                "Called when a player joins, at this screen or over the network, but never the first."
            }

            Self::Leaves => "Called when a player leaves, but never the first.",

            Self::Ends => {
                "Called when a video, a cutscene, a story or a piece of music ends, is stopped or gives way to another, with that entity; what loops never ends by itself."
            }

            Self::TurnsTo => {
                "Called when the entity's mind turns to another state, with the name of that state."
            }

            Self::ComesTo => {
                "Called when the entity's story comes to another node, with the id of that node."
            }

            Self::Beats => {
                "Called on each beat of the music that plays, with that entity, which bar it is and which beat of it, both from 1; never while the game is paused."
            }

            Self::Speaks => {
                "Called when the game speaks another language while it is played, with its code, so words written by words_of are written again."
            }

            Self::PicksUp => {
                "Called when something that drags is picked up in the interface, on it and on all it hangs from."
            }

            Self::WouldTake => {
                "Asked as something carried comes over a place that takes and once more as it is set down there, of the nearest script from the place outward: false refuses it."
            }

            Self::SetsDown => {
                "Called when what was carried is set down, on the place that takes it or beside every place, which is (); the engine has moved nothing, so this is where a script does."
            }

            Self::PutsBack => {
                "Called when what was carried is given up, is set down where it was, or on a place that does not take it."
            }

            Self::StandsOn => {
                "Called once each time a button comes to be stood on, by keys, pad or pointer, on it and on all it hangs from, with what it tells and the button."
            }

            Self::Finishes => {
                "Called once as a clip of a flipbook that does not loop is done, on the sprite and on all it hangs from, with the clip's name and the sprite, before a clip that follows begins; what loops or is replaced first never is."
            }
        }
    }

    pub const fn example(self) -> &'static str {
        match self {
            Self::Begins => "fn begins() {\n    asks(\"open\", \"KeyE\");\n}",
            Self::ComesBack => "fn comes_back() {\n    print(\"loaded again\");\n}",

            Self::EachFrame => {
                "fn each_frame(seconds) {\n    me.place.bearing = (me.place.bearing + 45.0 * seconds) % 360.0;\n}"
            }

            Self::EachStep => {
                "fn each_step(seconds) {\n    let crate = find(\"crate\");\n\n    set_velocity(crate, vec(0, 1, 0));\n}"
            }

            Self::Leads => {
                "fn leads(player, seconds) {\n    let cart = find(`cart-${player}`);\n\n    if cart != () {\n        cart.place.at.x += 3.0 * seconds;\n    }\n}"
            }

            Self::Touches => {
                "fn touches(other, blow) {\n    if blow.speed != () && blow.speed > 2.0 {\n        play(\"thud.ogg\", blow.at, -6);\n    }\n}"
            }

            Self::LetsGo => "fn lets_go(other) {\n    print(`no longer on ${other.id}`);\n}",

            Self::Told => {
                "fn told(what, with_it, how) {\n    if how == \"second\" {\n        print(`more about ${what}`);\n    } else if what == \"open\" {\n        me.place.bearing = 90.0;\n    }\n}"
            }

            Self::Joins => "fn joins(player) {\n    print(`player ${player} joins`);\n}",
            Self::Leaves => "fn leaves(player) {\n    print(`player ${player} leaves`);\n}",
            Self::Ends => "fn ends(what) {\n    print(`${what.id} is over`);\n}",
            Self::TurnsTo => "fn turns_to(state) {\n    print(`now it ${state}`);\n}",
            Self::ComesTo => "fn comes_to(node) {\n    print(`the story is at ${node}`);\n}",

            Self::Beats => {
                "fn beats(music, bar, beat) {\n    let lamp = find(\"lamp\");\n\n    if beat == 1 {\n        lamp.lamp.lumens = 2000.0;\n    }\n}"
            }

            Self::Speaks => "fn speaks(language) {\n    print(words_of(\"menu.play\"));\n}",

            Self::PicksUp => "fn picks_up(thing) {\n    play(\"thud.ogg\", stands_at(me), -12);\n}",

            Self::WouldTake => {
                "fn would_take(thing, place) {\n    let there = place.children;

    return there.len() == 0;\n}"
            }

            Self::SetsDown => {
                "fn sets_down(thing, place) {\n    if place != () {\n        thing.parent = place;\n    }\n}"
            }

            Self::PutsBack => "fn puts_back(thing) {\n    print(`${thing.id} stays`);\n}",

            Self::StandsOn => {
                "fn stands_on(what, button) {\n    play(\"thud.ogg\", stands_at(me), -18);\n}"
            }

            Self::Finishes => {
                "fn finishes(clip, sprite) {\n    if clip == \"swing\" {\n        play_frames(sprite, \"idle\");\n    }\n}"
            }
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|hook| hook.name() == name)
    }
}
