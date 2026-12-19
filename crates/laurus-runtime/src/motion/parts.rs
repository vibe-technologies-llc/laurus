use laurus_scene::Kind;

const A_SHARE: Kind = Kind::number(0.0, 1.0, "×");
const METRES: Kind = Kind::number(0.0, 1000.0, "m");
const A_FIGURE: Kind = Kind::number(-1e6, 1e6, "");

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
    }
}

laurus_scene::part! {
    "over" => Over {
        rank: i32 = 0, Kind::number(-1e6, 1e6, "");
        joint: String = String::new(), Kind::Text;
        adds: bool = false, Kind::Flag;
        share: f32 = 1.0, A_SHARE;
    }
}

laurus_scene::part! {
    "gait" => Gait {
        of: String = String::new(), Kind::Text;
        clip: String = String::new(), Kind::Text;
        along: f32 = 0.0, A_FIGURE;
        across: f32 = 0.0, A_FIGURE;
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
