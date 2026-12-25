use laurus_scene::{Kind, Step};

pub const ALONG: &str = "along";
pub const ACROSS: &str = "across";
pub const NUMBER: &str = "number";
pub const FLAG: &str = "flag";
pub const TRIGGER: &str = "trigger";
pub const COLOUR: &str = "colour";
pub const ALIKE: &str = "alike";
pub const RATHER: &str = "rather";
pub const SELDOM: &str = "seldom";
pub const NEVER: &str = "never";
pub const HIGHEST_RANK: i32 = 1_000_000;

const A_SHARE: Kind = Kind::number(0.0, 1.0, "×");
const KILOGRAMS_A_METRE: Kind = Kind::number(0.0, 1e5, "kg/m");
const METRES: Kind = Kind::number(0.0, 1000.0, "m");
const A_FIGURE: Kind = Kind::number(-1e6, 1e6, "");
const SECONDS: Kind = Kind::number(0.0, 60.0, "s");
const A_RANK: Kind = Kind::number(-HIGHEST_RANK as f64, HIGHEST_RANK as f64, "");
const VALUES: [&str; 4] = [NUMBER, FLAG, TRIGGER, COLOUR];
pub const HOW_IT_IS_ENTERED: [&str; 4] = [ALIKE, RATHER, SELDOM, NEVER];
pub const JOINT: &str = "joint";
pub const BODY: &str = "body";
pub const NOTHING: &str = "nothing";
const WHAT_FACES: [&str; 3] = [JOINT, BODY, NOTHING];
const A_WEIGHT: Kind = Kind::number(0.0, 100.0, "×");

const GAITS_STAND_AT_X_AND_Y: Step = |mut table| {
    for (was, is) in [(ALONG, "x"), (ACROSS, "y")] {
        if let Some(said) = table.remove(was) {
            table.insert(is.to_owned(), said);
        }
    }

    table
};

laurus_scene::part! {
    "motion" => Motion says "Plays a clip of the model beside it, blending from one to the next." {
        clip: String = String::new(), Kind::Text, "The clip that is playing, by its name.";
        plays: bool = true, Kind::Flag, "Whether it is playing; a clip that does not loop sets it back when it ends.";
        loops: bool = true, Kind::Flag, "Whether the clip begins again when it ends.";
        pace: f32 = 1.0, Kind::number(-100.0, 100.0, "×"), "How many times as fast it plays; below nothing it plays backwards.";
        seconds: f32 = 0.0, Kind::number(0.0, 1e6, "s"), "Where in the clip it is, in seconds.";
        blends_over: f32 = 0.2, Kind::number(0.0, 60.0, "s"), "How many seconds another clip takes to fade in over it.";
        next: String = String::new(), Kind::Text, "The clip that follows when this one ends; nothing leaves it ended.";
        along: f32 = 0.0, A_FIGURE, "How fast it is asked to go along the way it faces, for gaits placed by it.";
        across: f32 = 0.0, A_FIGURE, "How fast it is asked to go across the way it faces, for gaits placed by it.";
        carries: String = String::new(), Kind::Text, "The joint whose way over the ground moves the entity.";
        clips_of: String = String::new(), Kind::Text, "The file of another model whose clips this skeleton wears.";
        state: String = String::new(), Kind::Text, "Where it is in a graph of states, the names of states with a slash between.";
    },
    shown: {
        "" [
            clip,
            plays as "Playing",
            loops,
            pace in -2.0 .. 2.0,
            seconds as "Time",
            next,
        ]
        "Blending" [
            blends_over as "Blends over" in 0.0 .. 2.0,
            along as "Speed ahead",
            across as "Speed aside",
            state,
        ]
        "Skeleton" [
            carries as "Moved by joint",
            clips_of as "Clips from",
        ]
    }
}

laurus_scene::part! {
    "over" => Over says "Lays the clip of the motion beside it over the model's own, from a joint outward." {
        rank: i32 = 0, A_RANK, "Where it comes among the layers; the lowest is laid first.";
        joint: String = String::new(), Kind::Text, "The joint it is laid from outward; nothing lays it over the whole model.";
        adds: bool = false, Kind::Flag, "Whether it adds what its clip changes instead of taking its place.";
        from: String = String::new(), Kind::Text, "The clip whose first moment it measures what it adds from; nothing uses its own.";
        share: f32 = 1.0, A_SHARE, "How much of it is laid over, from 0 to 1.";
        fades_over: f32 = 0.0, SECONDS, "How many seconds it fades in and out over.";
        leaves: bool = false, Kind::Flag, "Whether its entity is taken away once its motion stops.";
    }
}

laurus_scene::part! {
    "gait" => Gait says "Gives a clip its place in a blend space, so a motion that names it plays it by how fast it is asked to go." {
        of: String = String::new(), Kind::Text, "The name the gaits of one blend share, which a motion's clip names to play them.";
        clip: String = String::new(), Kind::Text, "The clip it plays, by its name.";
        x: f32 = 0.0, A_FIGURE, "Where it stands along the first value of its space.";
        y: f32 = 0.0, A_FIGURE, "Where it stands along the second value of its space.";
    },
    steps: &[GAITS_STAND_AT_X_AND_Y]
}

laurus_scene::part! {
    "space" => Space says "Names the values the gaits of a clip are placed over." {
        name: String = String::new(), Kind::Text, "The name its gaits share.";
        x: String = ALONG.to_owned(), Kind::Text, "The value of its first axis.";
        y: String = ACROSS.to_owned(), Kind::Text, "The value of its second axis; nothing makes it a line.";
    }
}

laurus_scene::part! {
    "repertoire" => Repertoire says "Names clips of which the moment that goes on best is chosen again and again, by what the body does and is asked to do." {
        name: String = String::new(), Kind::Text, "The name it is known by, which a motion's clip or a state names to play it.";
        clips: String = String::new(), Kind::Text, "The clips it chooses from, named with commas between; nothing takes them all.";
        feet: String = String::new(), Kind::Text, "The joints of the feet, named with commas between; nothing takes those its feet name.";
        root: String = String::new(), Kind::Text, "The joint that goes where the body does; nothing takes the one its legs hang from.";
        every: f32 = 0.1, Kind::number(0.0, 10.0, "s"), "How many seconds pass from one choice to the next; a sudden change of what is asked is answered at once.";
        over: f32 = 0.25, SECONDS, "How many seconds a switch from one moment to another is eased over.";
        stays: f32 = 0.05, Kind::number(0.0, 100.0, ""), "How much better another moment has to be before the one that plays is left.";
        gives: f32 = 0.2, Kind::number(0.0, 0.9, "×"), "How much faster or slower a clip may play to keep up with the body, as a share of its pace.";
        way: f32 = 1.0, A_WEIGHT, "How much it counts where the body will be a moment from now.";
        faces: f32 = 1.0, A_WEIGHT, "How much it counts which way the body will face by then.";
        hips: f32 = 1.0, A_WEIGHT, "How much it counts that the hips go on as fast as they went.";
        stance: f32 = 1.0, A_WEIGHT, "How much it counts that the feet are where they were.";
        steps: f32 = 1.0, A_WEIGHT, "How much it counts that the feet go on as fast as they went.";
    },
    shown: {
        "" [name, clips, feet, root]
        "Choice" [every as "Chosen every" in 0.0 .. 1.0, over as "Eased over" in 0.0 .. 1.0, stays as "Stays unless" in 0.0 .. 1.0, gives as "Pace gives"]
        "Weights" [way as "Way ahead" in 0.0 .. 4.0, faces as "Facing" in 0.0 .. 4.0, hips in 0.0 .. 4.0, stance in 0.0 .. 4.0, steps in 0.0 .. 4.0]
    }
}

laurus_scene::part! {
    "state" => State says "A state of a graph of motion, which plays a clip, a space, a repertoire or another graph." {
        of: String = String::new(), Kind::Text, "The name of the graph it belongs to, which a motion's clip names to play it.";
        name: String = String::new(), Kind::Text, "The name it is known by within the graph.";
        plays: String = String::new(), Kind::Text, "What it plays: a clip, a space, a repertoire or another graph, by name.";
        begins: bool = false, Kind::Flag, "Whether the graph begins in it.";
        pace: f32 = 1.0, Kind::number(-100.0, 100.0, "×"), "How many times as fast it plays; below nothing it plays backwards.";
        loops: bool = true, Kind::Flag, "Whether what it plays begins again when it ends.";
        x: Option<f32> = None, A_FIGURE, "Where the editor draws its box across; no game reads it.";
        y: Option<f32> = None, A_FIGURE, "Where the editor draws its box down; no game reads it.";
    }
}

laurus_scene::part! {
    "way" => Way says "Leads from one state of a graph to another when its condition holds." {
        of: String = String::new(), Kind::Text, "The name of the graph it belongs to.";
        from: String = String::new(), Kind::Text, "The state it leads from, by name; nothing leads from any state but the one it leads to.";
        to: String = String::new(), Kind::Text, "The state it leads to.";
        when: String = String::new(), Kind::Text, "The condition: names of values, not, and numbers compared, joined by and; nothing always holds.";
        ended: bool = false, Kind::Flag, "Whether it waits for the clip to end.";
        marked: String = String::new(), Kind::Text, "A word a mark must tell for it to be taken.";
        over: f32 = 0.2, SECONDS, "How many seconds the switch is eased over.";
        fades: bool = false, Kind::Flag, "Whether both clips blend over its time and not by an offset laid on the new one.";
        in_step: bool = false, Kind::Flag, "Whether the new clip starts where the marks of the old one were.";
        rank: i32 = 0, A_RANK, "Where it comes among the ways from one state; the lowest first.";
    }
}

laurus_scene::part! {
    "value" => Value says "A number, a flag, a trigger or a colour a graph of motion or an effect goes by." {
        name: String = String::new(), Kind::Text, "The name it is known by.";
        is: String = NUMBER.to_owned(), Kind::OneOf(&VALUES), "What it is: a number, a flag, a trigger or a colour.";
        number: f32 = 0.0, A_FIGURE, "The number it holds.";
        set: bool = false, Kind::Flag, "Whether the flag is up or the trigger is waiting to be taken back.";
        colour: [f32; 3] = [1.0; 3], Kind::Colour, "The colour it holds.";
    }
}

laurus_scene::part! {
    "gaze" => Gaze says "Turns a joint to see where its own entity stands, or the one it names." {
        joint: String = String::new(), Kind::Text, "The joint that turns.";
        along: String = String::new(), Kind::Text, "The joints below it that share the turn with it, named with commas between; nothing turns it alone.";
        at: String = String::new(), Kind::Entity, "The entity it looks at; nothing looks at its own.";
        ahead: [f64; 3] = [0.0, 0.0, 1.0], Kind::Place, "The way the joint faces in the model at rest.";
        most: f32 = 70.0, Kind::number(0.0, 180.0, "°"), "How far it turns from where the clips have it, in degrees.";
        share: f32 = 1.0, A_SHARE, "How much of the way it turns, from 0 to 1.";
        eases_over: f32 = 0.2, Kind::number(0.0, 60.0, "s"), "How many seconds it takes to turn to a new place.";
    }
}

laurus_scene::part! {
    "reach" => Reach says "Puts a joint where its own entity stands, or the one it names, by bending the two above it." {
        joint: String = String::new(), Kind::Text, "The joint that reaches.";
        at: String = String::new(), Kind::Entity, "The entity it reaches for; nothing reaches for its own.";
        toward: String = String::new(), Kind::Entity, "The entity the elbow or knee points at; nothing bends it as it was bending.";
        turns: bool = false, Kind::Flag, "Whether the joint turns with what it reaches for.";
        share: f32 = 1.0, A_SHARE, "How much of the way it reaches, from 0 to 1.";
    }
}

laurus_scene::part! {
    "morph" => Morph says "Sets how much of one of the shapes of its parent's model shows, over what the clips say." {
        name: String = String::new(), Kind::Text, "The shape, by its name.";
        weight: f32 = 0.0, Kind::number(-10.0, 10.0, "×"), "How much of it shows: nothing at 0, all of it at 1.";
        share: f32 = 1.0, A_SHARE, "How much of the way the shape goes there from what the clips say, from 0 to 1.";
    }
}

laurus_scene::part! {
    "foot" => Foot says "Puts a foot on the ground under it, bending the leg and turning the sole to the slope." {
        joint: String = String::new(), Kind::Text, "The joint at the ankle.";
        hips: String = String::new(), Kind::Text, "The joint of the hips, where it is not the nearest above every leg.";
        toward: String = String::new(), Kind::Entity, "The entity the knee points at; nothing bends it as the clips have it.";
        height: Option<f32> = None, METRES, "How high the ankle is, in metres, where the skeleton does not rest on its feet.";
        lifted_by: f32 = 0.12, METRES, "How far the ankle is lifted over its place to count as off the ground, in metres.";
        farthest: f32 = 0.4, METRES, "How far the ankle is let reach for the ground, in metres.";
        most: f32 = 35.0, Kind::number(0.0, 80.0, "°"), "How far the sole is turned to the slope, in degrees.";
        share: f32 = 1.0, A_SHARE, "How much of the way it reaches the ground, from 0 to 1.";
        eases_over: f32 = 0.25, Kind::number(0.0, 60.0, "s"), "How many seconds it takes to go to a new ground.";
        holds: f32 = 0.0, METRES, "How far the body may go from where the clip has it before a foot that was put down is dragged along, in metres; 0 lets it go with the clip.";
    }
}

laurus_scene::part! {
    "swing" => Swing says "Lets a joint of its parent's model and those that hang from it lag behind and swing after, as hair, a tail, an ear or a strap does." {
        joint: String = String::new(), Kind::Text, "The joint it begins at.";
        to: String = String::new(), Kind::Text, "The last joint that swings; nothing swings all that hangs from the first.";
        share: f32 = 1.0, A_SHARE, "How much of its swinging shows over what the clips say, from 0 to 1.";
        stiff: f32 = 0.2, KILOGRAMS_A_METRE, "What each metre of it can carry, in kilograms: with as much as it weighs it stays as it was made while its figure stands, with more it swings back the harder, and with nothing it hangs as a rope.";
        weighs: f32 = 0.2, Kind::number(1e-3, 1e5, "kg/m"), "How heavy each metre of it is, in kilograms: the more, the lower it hangs, the slower it swings and the less the wind moves it.";
        slowed: f32 = 0.3, Kind::number(0.0, 2.0, "×"), "How soon it comes to rest: at 1 it just does not swing past, at 0 it swings on and on.";
        most: f32 = 70.0, Kind::number(0.0, 180.0, "°"), "How far each of its joints bends from the clips, in degrees.";
        thick: f32 = 0.02, Kind::number(0.0, 100.0, "m"), "How thick it is from its middle outward, in metres: it is kept that far from the limbs, and that much of it the wind takes hold of.";
        drag: f32 = 1.0, Kind::number(0.0, 1000.0, "×"), "How many times as strongly the air holds it as it does a cord that thick.";
        meets_solids: bool = true, Kind::Flag, "Whether it lies over what is solid near its figure, as long as it is longer than a hand or its figure lies limp.";
        apart: bool = false, Kind::Flag, "Whether it keeps clear of the other chains of its figure that say so, by how thick each is.";
    },
    shown: {
        "" [joint, to as "Down to", share]
        "Swinging" [
            stiff as "Stiffness" in 0.0 .. 2.0,
            weighs as "Weight" in 0.0 .. 2.0,
            slowed as "Slowed" in 0.0 .. 1.0,
            most as "Bends by",
        ]
        "Contact" [
            thick as "Thickness" in 0.0 .. 0.2,
            drag as "Air drag" in 0.0 .. 4.0,
            meets_solids as "Meets solids",
            apart as "Keeps apart",
        ]
    }
}

laurus_scene::part! {
    "landing" => Landing says "Bends the way and the turn its parent's clip carries it over a stretch of the clip, so that the body, or a joint of it, stands at a place as the stretch ends." {
        clip: String = String::new(), Kind::Text, "The clip it is of, by its name; nothing is of whichever plays.";
        joint: String = String::new(), Kind::Text, "The joint that comes to the place; nothing brings the body itself.";
        at: String = String::new(), Kind::Entity, "The entity the place is measured from, followed as it moves; nothing measures from the scene.";
        to: [f64; 3] = [0.0; 3], Kind::Place, "Where it comes to, in metres.";
        bearing: f32 = 0.0, Kind::number(-360.0, 360.0, "°"), "How far it is turned to the right there seen from above, in degrees, as a place is.";
        faces: String = JOINT.to_owned(), Kind::OneOf(&WHAT_FACES), "What is turned to the bearing: the joint, measured from how it is turned at rest, the body alone, or nothing.";
        begins: f32 = 0.0, Kind::number(0.0, 1e6, "s"), "Where in the clip the stretch begins, in seconds.";
        ends: Option<f32> = None, Kind::number(0.0, 1e6, "s"), "Where in the clip the stretch ends, in seconds; nothing ends it with the clip.";
        begins_at: String = String::new(), Kind::Text, "The word of the mark the stretch begins at, instead of the seconds.";
        ends_at: String = String::new(), Kind::Text, "The word of the mark the stretch ends at, instead of the seconds.";
        climbs: bool = false, Kind::Flag, "Whether what the clip rises or sinks by moves the body too, as over a ledge.";
        through: bool = false, Kind::Flag, "Whether a walker goes through what is solid meanwhile.";
        most: f32 = 2.0, Kind::number(0.0, 100.0, "×"), "How many times as far as the clip itself goes, or as a metre a second does, it is let go; what is farther is refused.";
        leaves: bool = false, Kind::Flag, "Whether its entity is taken away once its clip is over.";
    },
    shown: {
        "" [
            clip,
            joint,
            at as "At entity",
            to as "Place",
            bearing,
            faces as "Turns",
        ]
        "Stretch" [
            begins as "Begins at time",
            ends as "Ends at time",
            begins_at as "Begins at mark",
            ends_at as "Ends at mark",
        ]
        "Way" [climbs, through as "Goes through solids", most as "Farthest" in 0.0 .. 10.0, leaves]
    }
}

laurus_scene::part! {
    "grip" => Grip says "Puts its entity where a joint of its parent's model is, every frame." {
        joint: String = String::new(), Kind::Text, "The joint it follows.";
    }
}

laurus_scene::part! {
    "mark" => Mark says "A moment of a clip, which tells its entity and what it hangs from a word when it comes by, or a while of it a repertoire is drawn to or kept from." {
        clip: String = String::new(), Kind::Text, "The clip it is of; nothing is any clip.";
        seconds: f32 = 0.0, Kind::number(0.0, 1e6, "s"), "Where in the clip it is, in seconds.";
        tells: String = String::new(), Kind::Text, "The word it tells; nothing tells none.";
        lasts: f32 = 0.0, SECONDS, "How many seconds from then on it says how readily a repertoire enters the clip.";
        entered: String = ALIKE.to_owned(), Kind::OneOf(&HOW_IT_IS_ENTERED), "How readily a repertoire enters the clip in that while: as any other, rather, seldom or never.";
    }
}
