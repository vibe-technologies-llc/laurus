use laurus_scene::{Kind, Step};

pub const ALONG: &str = "along";
pub const ACROSS: &str = "across";
pub const NUMBER: &str = "number";
pub const FLAG: &str = "flag";
pub const TRIGGER: &str = "trigger";
pub const HIGHEST_RANK: i32 = 1_000_000;

const A_SHARE: Kind = Kind::number(0.0, 1.0, "×");
const METRES: Kind = Kind::number(0.0, 1000.0, "m");
const A_FIGURE: Kind = Kind::number(-1e6, 1e6, "");
const SECONDS: Kind = Kind::number(0.0, 60.0, "s");
const A_RANK: Kind = Kind::number(-HIGHEST_RANK as f64, HIGHEST_RANK as f64, "");
const VALUES: [&str; 3] = [NUMBER, FLAG, TRIGGER];

const GAITS_STAND_AT_X_AND_Y: Step = |mut table| {
    for (was, is) in [(ALONG, "x"), (ACROSS, "y")] {
        if let Some(said) = table.remove(was) {
            table.insert(is.to_owned(), said);
        }
    }

    table
};

laurus_scene::part! {
    "motion" => Motion {
        clip: String = String::new(), Kind::Text;
        plays: bool = true, Kind::Flag;
        loops: bool = true, Kind::Flag;
        pace: f32 = 1.0, Kind::number(-100.0, 100.0, "×");
        seconds: f32 = 0.0, Kind::number(0.0, 1e6, "s");
        blends_over: f32 = 0.2, Kind::number(0.0, 60.0, "s");
        next: String = String::new(), Kind::Text;
        along: f32 = 0.0, A_FIGURE;
        across: f32 = 0.0, A_FIGURE;
        carries: String = String::new(), Kind::Text;
        clips_of: String = String::new(), Kind::Text;
        state: String = String::new(), Kind::Text;
    }
}

laurus_scene::part! {
    "over" => Over {
        rank: i32 = 0, A_RANK;
        joint: String = String::new(), Kind::Text;
        adds: bool = false, Kind::Flag;
        from: String = String::new(), Kind::Text;
        share: f32 = 1.0, A_SHARE;
        fades_over: f32 = 0.0, SECONDS;
        leaves: bool = false, Kind::Flag;
    }
}

laurus_scene::part! {
    "gait" => Gait {
        of: String = String::new(), Kind::Text;
        clip: String = String::new(), Kind::Text;
        x: f32 = 0.0, A_FIGURE;
        y: f32 = 0.0, A_FIGURE;
    },
    steps: &[GAITS_STAND_AT_X_AND_Y]
}

laurus_scene::part! {
    "space" => Space {
        name: String = String::new(), Kind::Text;
        x: String = ALONG.to_owned(), Kind::Text;
        y: String = ACROSS.to_owned(), Kind::Text;
    }
}

laurus_scene::part! {
    "state" => State {
        of: String = String::new(), Kind::Text;
        name: String = String::new(), Kind::Text;
        plays: String = String::new(), Kind::Text;
        begins: bool = false, Kind::Flag;
        pace: f32 = 1.0, Kind::number(-100.0, 100.0, "×");
        loops: bool = true, Kind::Flag;
        x: Option<f32> = None, A_FIGURE;
        y: Option<f32> = None, A_FIGURE;
    }
}

laurus_scene::part! {
    "way" => Way {
        of: String = String::new(), Kind::Text;
        from: String = String::new(), Kind::Text;
        to: String = String::new(), Kind::Text;
        when: String = String::new(), Kind::Text;
        ended: bool = false, Kind::Flag;
        marked: String = String::new(), Kind::Text;
        over: f32 = 0.2, SECONDS;
        fades: bool = false, Kind::Flag;
        in_step: bool = false, Kind::Flag;
        rank: i32 = 0, A_RANK;
    }
}

laurus_scene::part! {
    "value" => Value {
        name: String = String::new(), Kind::Text;
        is: String = NUMBER.to_owned(), Kind::OneOf(&VALUES);
        number: f32 = 0.0, A_FIGURE;
        set: bool = false, Kind::Flag;
    }
}

laurus_scene::part! {
    "gaze" => Gaze {
        joint: String = String::new(), Kind::Text;
        at: String = String::new(), Kind::Entity;
        ahead: [f64; 3] = [0.0, 0.0, 1.0], Kind::Place;
        most: f32 = 70.0, Kind::number(0.0, 180.0, "°");
        share: f32 = 1.0, A_SHARE;
        eases_over: f32 = 0.2, Kind::number(0.0, 60.0, "s");
    }
}

laurus_scene::part! {
    "reach" => Reach {
        joint: String = String::new(), Kind::Text;
        at: String = String::new(), Kind::Entity;
        turns: bool = false, Kind::Flag;
        share: f32 = 1.0, A_SHARE;
    }
}

laurus_scene::part! {
    "foot" => Foot {
        joint: String = String::new(), Kind::Text;
        hips: String = String::new(), Kind::Text;
        height: Option<f32> = None, METRES;
        lifted_by: f32 = 0.12, METRES;
        farthest: f32 = 0.4, METRES;
        most: f32 = 35.0, Kind::number(0.0, 80.0, "°");
        share: f32 = 1.0, A_SHARE;
        eases_over: f32 = 0.25, Kind::number(0.0, 60.0, "s");
    }
}

laurus_scene::part! {
    "grip" => Grip {
        joint: String = String::new(), Kind::Text;
    }
}

laurus_scene::part! {
    "mark" => Mark {
        clip: String = String::new(), Kind::Text;
        seconds: f32 = 0.0, Kind::number(0.0, 1e6, "s");
        tells: String = String::new(), Kind::Text;
    }
}
