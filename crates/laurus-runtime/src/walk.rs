use std::{f32::consts::FRAC_PI_2, time::Duration};

use glam::Vec3;
use laurus_input::{Acts, Context, Input, Reads, Source};
use laurus_platform::{Button, Key, PadButton, Side};
use laurus_render::View;

use crate::person::goes_on_foot;

const METRES_A_SECOND: f32 = 2.5;
const TIMES_FASTER_IN_A_HURRY: f32 = 4.0;
const TIMES_FASTER_A_NOTCH: f32 = 1.25;
const SLOWEST: f32 = 0.05;
const FASTEST: f32 = 200.0;
const TURNED_BY_ONE_UNIT: f32 = 0.003;
const HIGHEST_LOOK: f32 = FRAC_PI_2 - 0.01;
const SECONDS_TO_GATHER_PACE: f32 = 0.08;
const DEGREES_A_SECOND: f32 = 200.0;
const LONGEST_STEP: Duration = Duration::from_millis(100);
const STILL: f32 = 1e-3;

pub const SWIVEL: &str = "swivel";
pub const AIM: &str = "aim";
pub const FLYING: &str = "flying";
const VIEWS: [(&str, Key); 9] = [
    ("view-1", Key::Digit1),
    ("view-2", Key::Digit2),
    ("view-3", Key::Digit3),
    ("view-4", Key::Digit4),
    ("view-5", Key::Digit5),
    ("view-6", Key::Digit6),
    ("view-7", Key::Digit7),
    ("view-8", Key::Digit8),
    ("view-9", Key::Digit9),
];

pub struct Walk {
    view: View,
    turning: bool,
    pace: f32,
    moving: Vec3,
}

pub fn asked_to_stand_at(input: &Input) -> Option<usize> {
    VIEWS.iter().position(|(action, _)| input.pressed(action))
}

pub fn walks() -> Reads {
    let [left, right, down, up] = Source::four_ways_of(Side::Left);

    Reads::way(
        [Key::KeyA.into(), Key::ArrowLeft.into(), left],
        [Key::KeyD.into(), Key::ArrowRight.into(), right],
        [Key::KeyS.into(), Key::ArrowDown.into(), down],
        [Key::KeyW.into(), Key::ArrowUp.into(), up],
    )
}

pub fn swivels() -> Reads {
    let [left, right, down, up] = Source::four_ways_of(Side::Right);

    Reads::way([left], [right], [down], [up])
}

fn swivelled(input: &Input, passed: Duration) -> [f32; 2] {
    let [right, up] = input.toward(SWIVEL);

    let gently = right.hypot(up);
    let degrees = DEGREES_A_SECOND * gently * passed.min(LONGEST_STEP).as_secs_f32();

    [right * degrees, -up * degrees]
}

pub const fn aims(while_held: Vec<Source>) -> Reads {
    Reads::Turn {
        times: 1.0,
        acts: Acts::Never,
        held: while_held,
    }
}

pub fn swivelled_and_aimed(input: &Input, passed: Duration) -> [f32; 2] {
    let [right, down] = swivelled(input, passed);
    let [aimed_right, aimed_down] = input.toward(AIM);

    [right + aimed_right, down + aimed_down]
}

pub fn flying() -> Context {
    let (goes_on_foot, reads) = goes_on_foot();

    let controls = Context::default()
        .with(goes_on_foot, reads)
        .with("turn", Reads::button([Button::Left, Button::Right]))
        .with("look", Reads::Push { times: 1.0 })
        .with(SWIVEL, swivels())
        .with(AIM, aims(vec![PadButton::LeftShoulder.into()]))
        .with("pace", Reads::wheel(1.0))
        .with(
            "hurry",
            Reads::button([Source::from(Key::ShiftLeft), PadButton::LeftStick.into()]),
        )
        .with(
            "rise",
            Reads::between(
                [
                    Key::KeyQ.into(),
                    Key::ControlLeft.into(),
                    Source::Trigger(Side::Left),
                ],
                [
                    Key::KeyE.into(),
                    Key::Space.into(),
                    Source::Trigger(Side::Right),
                ],
            ),
        )
        .with("walk", walks());

    VIEWS.into_iter().fold(controls, |controls, (action, key)| {
        controls.with(action, Reads::button([key]))
    })
}

impl Walk {
    pub fn from(view: View) -> Self {
        Self {
            view,
            turning: false,
            pace: METRES_A_SECOND,
            moving: Vec3::ZERO,
        }
    }

    pub const fn is_turning(&self) -> bool {
        self.turning
    }

    pub const fn view(&self) -> View {
        self.view
    }

    pub fn stand_at(&mut self, view: View) {
        self.view = view;
        self.moving = Vec3::ZERO;
    }

    fn turn(&mut self, right: f32, down: f32) {
        let toward = self.view.toward.normalize_or(Vec3::NEG_Z);
        let bearing = toward.x.atan2(-toward.z) + right;
        let height = (toward.y.clamp(-1.0, 1.0).asin() - down).clamp(-HIGHEST_LOOK, HIGHEST_LOOK);

        self.view.up = Vec3::Y;
        self.view.toward = Vec3::new(
            bearing.sin() * height.cos(),
            height.sin(),
            -bearing.cos() * height.cos(),
        );
        self.view = self.view.without_a_lens();
    }

    fn wanted(&self, input: &Input) -> Vec3 {
        let toward = self.view.toward.normalize_or(Vec3::NEG_Z);
        let right = toward.cross(self.view.up).normalize_or(Vec3::X);

        let [rightward, forward] = input.toward("walk");

        let pulled = right * rightward + toward * forward + Vec3::Y * input.along("rise");
        let hurry = if input.held("hurry") {
            TIMES_FASTER_IN_A_HURRY
        } else {
            1.0
        };

        pulled.clamp_length_max(1.0) * self.pace * hurry
    }

    pub fn step(&mut self, input: &Input, passed: Duration) {
        self.turning = input.held("turn");
        self.pace =
            (self.pace * TIMES_FASTER_A_NOTCH.powf(input.along("pace"))).clamp(SLOWEST, FASTEST);

        if self.turning {
            let [right, down] = input.toward("look");

            if [right, down] != [0.0; 2] {
                self.turn(right * TURNED_BY_ONE_UNIT, down * TURNED_BY_ONE_UNIT);
            }
        }

        let [right, down] = swivelled_and_aimed(input, passed);

        if [right, down] != [0.0; 2] {
            self.turn(right.to_radians(), down.to_radians());
        }

        let seconds = passed.min(LONGEST_STEP).as_secs_f32();
        let wanted = self.wanted(input);

        self.moving = wanted + (self.moving - wanted) * (-seconds / SECONDS_TO_GATHER_PACE).exp();

        if wanted == Vec3::ZERO && self.moving.length() < STILL {
            self.moving = Vec3::ZERO;
        }

        if self.moving != Vec3::ZERO {
            self.view.position += (self.moving * seconds).as_dvec3();
            self.view = self.view.without_a_lens();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use glam::{DVec3, Vec3};
    use laurus_input::{Input, Now};
    use laurus_render::{Exposure, Grading, Lens, Shutter, View};

    use super::Walk;

    const FRAME: Duration = Duration::from_millis(10);

    fn walk() -> Walk {
        Walk::from(View {
            position: DVec3::ZERO,
            toward: Vec3::NEG_Z,
            up: Vec3::new(0.1, 1.0, 0.0),
            vertical_field: 1.0,
            exposure: Exposure::Metered { brighter: 0.0 },
            white: None,
            flat: None,
            grade: Grading::NONE,
            lens: Lens::NONE,
            shutter: Shutter::NONE,
        })
    }

    fn asking(action: &'static str, by: [f32; 2]) -> Input {
        Input::default().with(action, held(by))
    }

    fn held(by: [f32; 2]) -> Now {
        Now {
            held: true,
            by,
            ..Now::default()
        }
    }

    #[test]
    fn asked_to_walk_it_walks_and_asked_no_more_it_comes_to_rest() {
        let mut walk = walk();

        for _ in 0..100 {
            walk.step(&asking("walk", [0.0, 1.0]), FRAME);
        }

        let gone = walk.view().position;

        assert!((-2.6..-2.0).contains(&gone.z), "{gone}");

        for _ in 0..200 {
            walk.step(&Input::default(), FRAME);
        }

        let rested = walk.view();

        walk.step(&Input::default(), FRAME);

        assert_eq!(walk.view(), rested);
    }

    #[test]
    fn the_view_turns_only_while_it_is_asked_to_and_never_past_upright() {
        let mut walk = walk();

        let start = walk.view();

        walk.step(&asking("look", [50.0, 0.0]), FRAME);

        assert_eq!(walk.view(), start);

        walk.step(
            &asking("look", [100.0, -90_000.0]).with("turn", held([1.0, 0.0])),
            FRAME,
        );

        let turned = walk.view();

        assert!(walk.is_turning());
        assert!(turned.toward.x > 0.0);
        assert!(turned.toward.y > 0.99);
        assert!(turned.toward.is_normalized());
        assert_eq!(turned.up, Vec3::Y);
    }

    #[test]
    fn a_stick_swivels_the_view_with_no_button_held_and_finely_near_its_middle() {
        let bearing = |by: [f32; 2]| {
            let mut walk = walk();

            for _ in 0..10 {
                walk.step(&asking("swivel", by), FRAME);
            }

            let toward = walk.view().toward;

            toward.x.atan2(-toward.z).to_degrees()
        };

        let whole = bearing([1.0, 0.0]);
        let half = bearing([0.5, 0.0]);

        assert!((whole - 20.0).abs() < 0.1, "{whole}");
        assert!((half - 5.0).abs() < 0.1, "{half}");
    }

    #[test]
    fn the_wheel_quickens_the_pace_and_it_stays() {
        let mut walk = walk();
        let gone = |walk: &mut Walk| {
            let start = walk.view().position;

            for _ in 0..100 {
                walk.step(&asking("walk", [1.0, 0.0]), FRAME);
            }

            (walk.view().position - start).length()
        };

        gone(&mut walk);

        let slow = gone(&mut walk);

        walk.step(&asking("pace", [3.0, 0.0]), FRAME);
        gone(&mut walk);

        let fast = gone(&mut walk);

        assert!(
            (fast / slow - 1.25_f64.powi(3)).abs() < 0.01,
            "{slow} {fast}"
        );
    }
}
