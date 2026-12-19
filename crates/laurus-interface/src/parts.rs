use laurus_scene::Kind;

pub const STANDS: [&str; 9] = [
    "top-left",
    "top",
    "top-right",
    "left",
    "middle",
    "right",
    "bottom-left",
    "bottom",
    "bottom-right",
];
pub const DOWN: &str = "down";
pub const ACROSS: &str = "across";
pub const OVER: &str = "over";
pub const START: &str = "start";
pub const MIDDLE: &str = "middle";
pub const END: &str = "end";
pub const STRETCHED: &str = "stretched";

const LEFT: &str = "left";
const HOLDS: [&str; 3] = [DOWN, ACROSS, OVER];
const GATHERS: [&str; 4] = [STRETCHED, START, MIDDLE, END];
const LENGTH: Kind = Kind::number(0.0, 1e5, "");
const SHARE: Kind = Kind::number(0.0, 1.0, "×");

laurus_scene::part! {
    "panel" => Panel {
        shown: bool = true, Kind::Flag;
        rank: i32 = 0, Kind::number(-1e6, 1e6, "");
        stands: String = MIDDLE.to_owned(), Kind::OneOf(&STANDS);
        holds: String = DOWN.to_owned(), Kind::OneOf(&HOLDS);
        gathers: String = STRETCHED.to_owned(), Kind::OneOf(&GATHERS);
        wide: Option<f32> = None, LENGTH;
        high: Option<f32> = None, LENGTH;
        share: Option<f32> = None, SHARE;
        fills: bool = false, Kind::Flag;
        gap: f32 = 0.0, LENGTH;
        within: f32 = 0.0, LENGTH;
        apart: f32 = 0.0, LENGTH;
        colour: [f32; 3] = [0.02, 0.02, 0.025], Kind::Colour;
        opacity: f32 = 0.0, SHARE;
        round: f32 = 0.0, LENGTH;
    }
}

laurus_scene::part! {
    "words" => Words {
        says: String = String::new(), Kind::Text;
        size: f32 = 24.0, Kind::number(1.0, 1000.0, "");
        colour: [f32; 3] = [1.0; 3], Kind::Colour;
        opacity: f32 = 1.0, SHARE;
        stands: String = LEFT.to_owned(), Kind::OneOf(&STANDS);
        wraps: bool = true, Kind::Flag;
        font: String = String::new(), Kind::Text;
    }
}

laurus_scene::part! {
    "button" => Button {
        tells: String = String::new(), Kind::Text;
        is_on: bool = true, Kind::Flag;
        over: [f32; 3] = [0.16, 0.16, 0.2], Kind::Colour;
        over_opacity: f32 = 1.0, SHARE;
    }
}

laurus_scene::part! {
    "picture" => Picture {
        file: String = String::new(), Kind::Text;
        edge: f32 = 0.0, Kind::number(0.0, 1e4, "px");
        times: f32 = 1.0, Kind::number(0.0, 1e3, "×");
        keeps_its_shape: bool = true, Kind::Flag;
        colour: [f32; 3] = [1.0; 3], Kind::Colour;
        opacity: f32 = 1.0, SHARE;
    }
}

laurus_scene::part! {
    "label" => Label {
        hides: bool = true, Kind::Flag;
        reaches: Option<f32> = None, Kind::number(0.0, 1e6, "m");
    }
}

pub fn shares_of(stands: &str) -> [f32; 2] {
    STANDS
        .iter()
        .position(|known| *known == stands)
        .map_or([0.5; 2], |index| {
            [(index % 3) as f32 / 2.0, (index / 3) as f32 / 2.0]
        })
}

#[cfg(test)]
mod tests {
    use super::shares_of;

    #[test]
    fn what_stands_somewhere_stands_by_its_shares_of_the_room() {
        assert_eq!(shares_of("top-left"), [0.0, 0.0]);
        assert_eq!(shares_of("right"), [1.0, 0.5]);
        assert_eq!(shares_of("bottom"), [0.5, 1.0]);
        assert_eq!(shares_of("nowhere"), [0.5, 0.5]);
    }
}
