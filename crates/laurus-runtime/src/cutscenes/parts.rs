use laurus_scene::{CURVES, EASED_IN_AND_OUT, Kind, LONGEST_CUTSCENE};

use super::voices::{EVERYONE, WHO_SKIPS};

const SECONDS: Kind = Kind::number(0.0, LONGEST_CUTSCENE, "s");
const A_SHARE: Kind = Kind::number(0.0, 1.0, "×");

laurus_scene::part! {
    "cutscene" => Cutscene says "A stretch of time that plays what lies on it: the shots, acts, cues, lines, prompts and lanes right below its entity." {
        plays: bool = false, Kind::Flag, "Whether it is playing.";
        seconds: f64 = 0.0, SECONDS, "Where it is, in seconds.";
        lasts: f64 = 10.0, SECONDS, "How long it is, in seconds.";
        skips: bool = true, Kind::Flag, "Whether whoever plays may skip it.";
        skipped_by: String = EVERYONE.to_owned(), Kind::OneOf(&WHO_SKIPS), "Where several play over the network, whose wish skips it: everyone together, the host alone, or anyone for all.";
        holds: bool = true, Kind::Flag, "Whether whoever plays is held still while it plays.";
        comes_back_over: f64 = 0.0, SECONDS, "How many of its last seconds the view eases back over to where whoever plays looks from.";
    },
    shown: {
        "" [
            plays as "Playing",
            seconds as "Time",
            lasts as "Length",
        ]
        "Whoever plays" [
            skips as "May skip",
            skipped_by as "Skipped by",
            holds as "Held still",
            comes_back_over as "Eases back",
        ]
    }
}

laurus_scene::part! {
    "shot" => Shot says "What the cutscene above it is seen from, until its next shot begins." {
        begins: f64 = 0.0, SECONDS, "When it begins, in seconds.";
        from: String = String::new(), Kind::Entity, "The view it is seen from, or its own entity where none is named.";
        eases_over: f64 = 0.0, SECONDS, "How many seconds the view eases over from the shot before; 0 cuts.";
        along: String = String::new(), Kind::Entity, "The dolly the camera is led along; nothing leaves it where its view stands.";
        leaves_at: f64 = 0.0, A_SHARE, "How far along the dolly it leaves, from 0 to 1.";
        comes_to: f64 = 1.0, A_SHARE, "How far along the dolly it is when the shot is over, from 0 to 1.";
        eases: String = EASED_IN_AND_OUT.to_owned(), Kind::OneOf(&CURVES), "The curve it goes along the dolly by: linear, in, out or in-out.";
        faces_along: bool = false, Kind::Flag, "Whether the camera faces the way the dolly leads.";
        sees: String = String::new(), Kind::Entity, "Whom the camera keeps its face to; nothing leaves it turned as its view is.";
    },
    shown: {
        "" [
            begins,
            from as "View",
            sees as "Looks at",
            eases_over as "Eases over" in 0.0 .. 5.0,
        ]
        "Along a dolly" [
            along as "Dolly",
            leaves_at as "Starts at",
            comes_to as "Ends at",
            eases as "Curve",
            faces_along as "Faces ahead",
        ]
    }
}

laurus_scene::part! {
    "dolly" => Dolly says "A curve a camera is led along, through the points right below its entity." {
        closes: bool = false, Kind::Flag, "Whether it leads from its last point back to its first.";
    }
}

laurus_scene::part! {
    "point" => Point says "A point the dolly above it goes through, where its entity stands." {
        rank: i32 = 0, Kind::number(-1e6, 1e6, ""), "Where it comes along the dolly; the lowest is where it leaves from.";
    }
}

laurus_scene::part! {
    "act" => Act says "A clip a figure plays from a moment of the cutscene above it." {
        begins: f64 = 0.0, SECONDS, "When it begins, in seconds.";
        of: String = String::new(), Kind::Entity, "The figure that plays it.";
        clip: String = String::new(), Kind::Text, "The clip, or the graph the figure is given back to, by its name.";
        seconds: f32 = 0.0, Kind::number(0.0, 1e6, "s"), "Where in the clip it begins, in seconds.";
        pace: f32 = 1.0, Kind::number(-100.0, 100.0, "×"), "How many times as fast the clip plays.";
        loops: bool = true, Kind::Flag, "Whether the clip begins again when it ends.";
        blends_over: f32 = 0.2, Kind::number(0.0, 60.0, "s"), "How many seconds it fades in over what the figure played before.";
    }
}

laurus_scene::part! {
    "cue" => Cue says "Plays a sound or a video from a moment of the cutscene above it." {
        begins: f64 = 0.0, SECONDS, "When it begins, in seconds.";
        lasts: Option<f64> = None, SECONDS, "How long it plays, in seconds; nothing plays it until it ends or the cutscene does.";
        of: String = String::new(), Kind::Entity, "The entity whose sound or video it plays.";
        goes_on: bool = false, Kind::Flag, "Whether it goes on once the cutscene is over.";
    }
}

laurus_scene::part! {
    "line" => Line says "Words shown as subtitles for a while of the cutscene above it." {
        begins: f64 = 0.0, SECONDS, "When it is shown, in seconds.";
        lasts: f64 = 2.0, SECONDS, "How long it is shown, in seconds.";
        key: String = String::new(), Kind::Text, "The key the words are looked up by in the tables of each language; nothing shows them as they are written.";
        says: String = String::new(), Kind::Text, "The words themselves, or where a key is said what is shown while no table has it.";
        always: bool = false, Kind::Flag, "Whether it is shown to those who turned subtitles off too.";
    }
}

laurus_scene::part! {
    "prompt" => Prompt says "Tells scripts something at a moment of the cutscene above it." {
        begins: f64 = 0.0, SECONDS, "When it is told, in seconds.";
        tells: String = String::new(), Kind::Text, "What is told, which scripts hear in told.";
        to: String = String::new(), Kind::Entity, "Whom it is told to; nothing tells it, the cutscene and all that hangs above.";
    }
}

laurus_scene::part! {
    "lane" => Lane says "Moves one field of an entity's part by keys along the cutscene above it." {
        of: String = String::new(), Kind::Entity, "The entity whose field it is; nothing takes the parts of the scene as a whole, as its sky.";
        sets: String = String::new(), Kind::Text, "The part and its field with a dot between, as lamp.lumens.";
        keys: String = String::new(), Kind::Keys, "A key a line: its seconds, its value and, where it is not linear, how it goes to the next: in, out, in-out or hold.";
    }
}

impl Cue {
    pub fn ends(&self) -> Option<f64> {
        self.lasts.map(|lasts| self.begins + lasts)
    }
}

impl Line {
    pub fn is_shown_at(&self, seconds: f64) -> bool {
        (self.begins..self.begins + self.lasts).contains(&seconds)
    }
}
