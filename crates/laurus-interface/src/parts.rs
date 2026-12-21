use laurus_scene::Kind;

use crate::easing::{CURVES, Curve, EASED_OUT};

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
pub const UP: &str = "up";
pub const AROUND: &str = "around";
pub const START: &str = "start";
pub const MIDDLE: &str = "middle";
pub const END: &str = "end";
pub const STRETCHED: &str = "stretched";

pub const LEFT: &str = "left";
const HOLDS: [&str; 3] = [DOWN, ACROSS, OVER];
const GATHERS: [&str; 4] = [STRETCHED, START, MIDDLE, END];
const FILLS: [&str; 4] = [ACROSS, DOWN, UP, AROUND];
const LENGTH: Kind = Kind::number(0.0, 1e5, "");
const METRES: Kind = Kind::number(0.0, 1e6, "m");
const SHINES: Kind = Kind::number(0.0, 100.0, "×");
const SHARE: Kind = Kind::number(0.0, 1.0, "×");
const A_VALUE: Kind = Kind::number(-1e9, 1e9, "");
const LIT: [f32; 3] = [0.9, 0.62, 0.3];
const GROUND: [f32; 3] = [0.1, 0.1, 0.12];
const CHOSEN: [f32; 3] = [0.06, 0.17, 0.42];
const A_STEP_OF_NONE: f32 = 0.05;
const THE_VALUE: &str = "{}";
const MOST_DECIMALS: i32 = 6;
const COUNTS_OVER: Kind = Kind::number(0.0, 600.0, "s");
pub const MOST_TYPED: usize = 4096;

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
        shines: f32 = 1.0, SHINES;
        round: f32 = 0.0, LENGTH;
    }
}

laurus_scene::part! {
    "words" => Words {
        says: String = String::new(), Kind::Text;
        size: f32 = 24.0, Kind::number(1.0, 1000.0, "");
        colour: [f32; 3] = [1.0; 3], Kind::Colour;
        opacity: f32 = 1.0, SHARE;
        shines: f32 = 1.0, SHINES;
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
        shines: f32 = 1.0, SHINES;
    }
}

laurus_scene::part! {
    "tick" => Tick {
        is_ticked: bool = false, Kind::Flag;
        size: f32 = 28.0, Kind::number(1.0, 1000.0, "");
        colour: [f32; 3] = LIT, Kind::Colour;
        ground: [f32; 3] = GROUND, Kind::Colour;
        shines: f32 = 1.0, SHINES;
    }
}

laurus_scene::part! {
    "slider" => Slider {
        at: f32 = 0.0, A_VALUE;
        least: f32 = 0.0, A_VALUE;
        most: f32 = 1.0, A_VALUE;
        step: f32 = 0.1, Kind::number(0.0, 1e9, "");
        thick: f32 = 10.0, LENGTH;
        colour: [f32; 3] = LIT, Kind::Colour;
        ground: [f32; 3] = GROUND, Kind::Colour;
        knob: [f32; 3] = [0.95; 3], Kind::Colour;
        shines: f32 = 1.0, SHINES;
    }
}

laurus_scene::part! {
    "field" => Field {
        hint: String = String::new(), Kind::Text;
        most: i32 = 64, Kind::number(1.0, MOST_TYPED as f64, "");
        is_secret: bool = false, Kind::Flag;
        chosen: [f32; 3] = CHOSEN, Kind::Colour;
    }
}

laurus_scene::part! {
    "scrolls" => Scrolls {
        at: f32 = 0.0, Kind::number(0.0, 1e7, "");
        colour: [f32; 3] = [0.6; 3], Kind::Colour;
        opacity: f32 = 0.6, SHARE;
        takes_the_keys: bool = false, Kind::Flag;
    }
}

laurus_scene::part! {
    "picture" => Picture {
        file: String = String::new(), Kind::Text;
        edge: f32 = 0.0, Kind::number(0.0, 1e4, "px");
        times: f32 = 1.0, Kind::number(0.0, 1e3, "×");
        keeps_its_shape: bool = true, Kind::Flag;
        points: bool = false, Kind::Flag;
        colour: [f32; 3] = [1.0; 3], Kind::Colour;
        opacity: f32 = 1.0, SHARE;
        shines: f32 = 1.0, SHINES;
        share: f32 = 1.0, SHARE;
        way: String = ACROSS.to_owned(), Kind::OneOf(&FILLS);
    }
}

laurus_scene::part! {
    "bar" => Bar {
        share: f32 = 1.0, SHARE;
        way: String = ACROSS.to_owned(), Kind::OneOf(&FILLS);
        thick: f32 = 12.0, LENGTH;
        round: f32 = 0.0, LENGTH;
        colour: [f32; 3] = LIT, Kind::Colour;
        ground: [f32; 3] = GROUND, Kind::Colour;
        ground_opacity: f32 = 1.0, SHARE;
        shines: f32 = 1.0, SHINES;
    }
}

laurus_scene::part! {
    "follows" => Follows {
        variable: String = String::new(), Kind::Text;
        least: f32 = 0.0, A_VALUE;
        most: f32 = 1.0, A_VALUE;
        writes: String = THE_VALUE.to_owned(), Kind::Text;
        decimals: i32 = 0, Kind::number(0.0, MOST_DECIMALS as f64, "");
        counts_over: f32 = 0.0, COUNTS_OVER;
        eases: String = EASED_OUT.to_owned(), Kind::OneOf(&CURVES);
    }
}

laurus_scene::part! {
    "label" => Label {
        hides: bool = true, Kind::Flag;
        reaches: Option<f32> = None, METRES;
        shrinks_from: Option<f32> = None, METRES;
        smallest: f32 = 0.3, SHARE;
        stays_on_screen: bool = false, Kind::Flag;
        must_be_seen: bool = false, Kind::Flag;
    }
}

impl Slider {
    pub fn share(&self) -> f32 {
        let whole = self.most - self.least;

        if whole > 0.0 {
            ((self.at - self.least) / whole).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    pub fn at_a_share(&self, share: f32) -> f32 {
        let whole = (self.most - self.least).max(0.0);
        let along = share.clamp(0.0, 1.0) * whole;

        let on_a_step = if self.step > 0.0 {
            (along / self.step).round() * self.step
        } else {
            along
        };

        self.least + on_a_step.min(whole)
    }

    pub fn a_step_on(&self, sign: f32) -> f32 {
        let whole = (self.most - self.least).max(0.0);
        let step = if self.step > 0.0 {
            self.step
        } else {
            whole * A_STEP_OF_NONE
        };

        (self.at + sign * step).clamp(self.least, self.least + whole)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Followed {
    pub share: f32,
    pub says: Option<String>,
}

impl Follows {
    pub fn shows(&self, value: f64) -> Followed {
        Followed {
            share: self.share_of(value),
            says: self.says(value),
        }
    }

    pub fn shows_nothing(&self) -> Followed {
        Followed {
            share: 0.0,
            says: (!self.writes.is_empty()).then(String::new),
        }
    }

    pub fn curve(&self) -> Curve {
        Curve::named(&self.eases).unwrap_or_default()
    }

    fn says(&self, value: f64) -> Option<String> {
        if self.writes.is_empty() {
            return None;
        }

        let decimals = self.decimals.clamp(0, MOST_DECIMALS) as usize;
        let mut number = format!("{value:.decimals$}");

        if number.starts_with('-')
            && number
                .bytes()
                .all(|byte| matches!(byte, b'-' | b'0' | b'.'))
        {
            number.remove(0);
        }

        Some(self.writes.replace(THE_VALUE, &number))
    }

    pub fn share_of(&self, value: f64) -> f32 {
        let whole = f64::from(self.most) - f64::from(self.least);
        let share = (value - f64::from(self.least)) / whole;

        if share.is_nan() {
            0.0
        } else {
            share.clamp(0.0, 1.0) as f32
        }
    }
}

impl Field {
    pub fn holds(&self) -> usize {
        (self.most.max(1) as usize).min(MOST_TYPED)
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
    use super::{Follows, Slider, shares_of};

    #[test]
    fn a_slider_stands_on_its_steps_and_never_past_its_ends() {
        let slider = Slider {
            at: 10.0,
            least: 10.0,
            most: 20.0,
            step: 4.0,
            ..Slider::default()
        };

        assert_eq!(slider.at_a_share(0.5), 14.0);
        assert_eq!(slider.at_a_share(1.0), 20.0);
        assert_eq!(slider.a_step_on(-1.0), 10.0);
        assert_eq!(slider.a_step_on(1.0), 14.0);
        assert_eq!(slider.share(), 0.0);
    }

    #[test]
    fn what_follows_a_value_shows_its_share_between_least_and_most_and_no_more() {
        let health = Follows {
            variable: "health".to_owned(),
            least: 0.0,
            most: 200.0,
            ..Follows::default()
        };
        let cooling = Follows {
            least: 5.0,
            most: 0.0,
            ..health.clone()
        };
        let nowhere = Follows {
            least: 3.0,
            most: 3.0,
            ..health.clone()
        };

        assert_eq!(health.share_of(50.0), 0.25);
        assert_eq!(health.share_of(-10.0), 0.0);
        assert_eq!(health.share_of(1e9), 1.0);
        assert_eq!(health.share_of(f64::NAN), 0.0);
        assert_eq!(health.share_of(f64::INFINITY), 1.0);
        assert_eq!(cooling.share_of(1.0), 0.8);
        assert_eq!(nowhere.share_of(3.0), 0.0);
        assert_eq!(nowhere.share_of(4.0), 1.0);
    }

    #[test]
    fn followed_words_say_the_value_as_they_are_written_to() {
        let ammunition = Follows {
            variable: "ammunition".to_owned(),
            writes: "{} left".to_owned(),
            ..Follows::default()
        };
        let speed = Follows {
            writes: "{} m/s, {} m/s".to_owned(),
            decimals: 2,
            ..ammunition.clone()
        };
        let caption = Follows {
            writes: String::new(),
            ..ammunition.clone()
        };
        let beyond = Follows {
            decimals: 40,
            ..Follows::default()
        };

        assert_eq!(ammunition.shows(12.0).says.as_deref(), Some("12 left"));
        assert_eq!(ammunition.shows(11.6).says.as_deref(), Some("12 left"));
        assert_eq!(ammunition.shows(-0.3).says.as_deref(), Some("0 left"));
        assert_eq!(
            speed.shows(12.3456).says.as_deref(),
            Some("12.35 m/s, 12.35 m/s")
        );
        assert_eq!(
            speed.shows(-0.001).says.as_deref(),
            Some("0.00 m/s, 0.00 m/s")
        );
        assert_eq!(
            speed.shows(-2.5).says.as_deref(),
            Some("-2.50 m/s, -2.50 m/s")
        );
        assert_eq!(beyond.shows(0.5).says.as_deref(), Some("0.500000"));
        assert_eq!(caption.shows(12.0).says, None);
        assert_eq!(caption.shows_nothing().says, None);
        assert_eq!(ammunition.shows_nothing().says.as_deref(), Some(""));
        assert_eq!(Follows::default().shows(1.0).says.as_deref(), Some("1"));
    }

    #[test]
    fn what_stands_somewhere_stands_by_its_shares_of_the_room() {
        assert_eq!(shares_of("top-left"), [0.0, 0.0]);
        assert_eq!(shares_of("right"), [1.0, 0.5]);
        assert_eq!(shares_of("bottom"), [0.5, 1.0]);
        assert_eq!(shares_of("nowhere"), [0.5, 0.5]);
    }
}
