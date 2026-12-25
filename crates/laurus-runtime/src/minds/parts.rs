use laurus_scene::Kind;

pub const WAITS: &str = "wait";
pub const GOES: &str = "go";
pub const FOLLOWS: &str = "follow";
pub const FLEES: &str = "flee";
pub const WANDERS: &str = "wander";
pub const LOOKS: &str = "look";
pub const MOST_SECONDS: f64 = 1e9;

pub const BY_SIGHT: &str = "sight";
pub const BY_SOUND: &str = "sound";

const SENSES: [&str; 2] = [BY_SIGHT, BY_SOUND];
const DOINGS: [&str; 6] = [WAITS, GOES, FOLLOWS, FLEES, WANDERS, LOOKS];
const A_FIGURE: Kind = Kind::number(-1e6, 1e6, "");
const METRES: Kind = Kind::number(0.0, 1000.0, "m");
const SECONDS: Kind = Kind::number(0.0, MOST_SECONDS, "s");
const HIGHEST_RANK: f64 = 1e6;

laurus_scene::part! {
    "mind" => Mind says "Gives a walker a mind of states that sends it about by what it sees, hears and has done." {
        state: String = String::new(), Kind::Text, "The state it is in, by its intent's name, or none to begin.";
        seconds: f64 = 0.0, SECONDS, "How long it has been in its state, in seconds.";
        watches: String = String::new(), Kind::Entity, "Whom it watches, or whoever plays where none is named.";
        has: String = String::new(), Kind::Entity, "Which of those who play it has, where it watches nobody by name and there are several.";
        sight: f32 = 15.0, METRES, "How far it sees, in metres.";
        view: f32 = 120.0, Kind::number(0.0, 360.0, "°"), "How wide it sees, in degrees across.";
        seen_at: Option<[f64; 3]> = None, Kind::Place, "Where the one it watches was last seen.";
        unseen: f64 = 0.0, SECONDS, "How long the one it watches has gone unseen, in seconds.";
        hearing: f32 = 0.0, METRES, "How far it hears a sound of 0 dB with nothing between, in metres; louder ones farther.";
        heard_at: Option<[f64; 3]> = None, Kind::Place, "Where the last sound it heard came from.";
        unheard: f64 = 0.0, SECONDS, "How long it has heard no sound, in seconds.";
        heard: String = String::new(), Kind::Text, "A word it was told, heeded at its next step.";
    },
    shown: {
        "" [
            state,
            watches,
            has as "Has",
        ]
        "Sight" [
            sight as "Sees up to",
            view as "Sees across",
            seen_at as "Last seen at",
            unseen as "Unseen for",
        ]
        "Hearing" [
            hearing as "Hears up to",
            heard_at as "Heard at",
            unheard as "Unheard for",
            heard as "Was told",
        ]
        "Now" folded [
            seconds as "In state for",
        ]
    }
}

laurus_scene::part! {
    "intent" => Intent says "One state of the mind above it, and what the walker does while in it." {
        name: String = String::new(), Kind::Text, "The name of the state.";
        does: String = WAITS.to_owned(), Kind::OneOf(&DOINGS), "What the walker does while in it.";
        at: String = String::new(), Kind::Entity, "Whom it is done toward, else the place below, else what its sense tells of.";
        to: Option<[f64; 3]> = None, Kind::Place, "Where it is done toward where no one is named.";
        by: String = BY_SIGHT.to_owned(), Kind::OneOf(&SENSES), "Which sense leads it where neither is said: sight to the one watched, sound to where one was heard.";
        within: f32 = 0.5, METRES, "How near counts as there, in metres.";
        reach: f32 = 8.0, METRES, "How far it wanders or flees, in metres.";
        speed: f32 = 1.4, Kind::number(0.0, 100.0, "m/s"), "How fast it goes, in metres a second.";
        lasts: Option<f32> = None, Kind::number(0.0, 1e6, "s"), "How long it lasts before it is done, in seconds, or until done of itself.";
        then: String = String::new(), Kind::Text, "The state it turns to once it is done.";
        plays: String = String::new(), Kind::Text, "A clip played over the model as it is entered.";
        begins: bool = false, Kind::Flag, "Whether the mind begins in it.";
        x: Option<f32> = None, A_FIGURE, "Where the editor draws its box across; no game reads it.";
        y: Option<f32> = None, A_FIGURE, "Where the editor draws its box down; no game reads it.";
    },
    shown: {
        "" [
            name,
            does,
            begins as "Begins here",
            plays as "Plays clip",
        ]
        "Where" [
            at as "Toward",
            to as "Place",
            by as "Led by",
            within as "There within",
            reach as "Reaches",
            speed in 0.0 .. 10.0,
        ]
        "After" [
            lasts,
            then,
        ]
        "In the graph" folded [
            x as "Across",
            y as "Down",
        ]
    }
}

laurus_scene::part! {
    "turn" => Turn says "Leads the mind above it from one state to another when its condition holds." {
        from: String = String::new(), Kind::Text, "The state it leads from, or any where none is named.";
        to: String = String::new(), Kind::Text, "The state it leads to.";
        when: String = String::new(), Kind::Text, "The condition that takes it, as a way's is written.";
        rank: i32 = 0, Kind::number(-HIGHEST_RANK, HIGHEST_RANK, ""), "Which is asked first among turns that could be taken, the lowest first.";
    },
    shown: {
        "" [
            from,
            to,
            when,
            rank as "Asked at",
        ]
    }
}
