use std::{collections::BTreeSet, f32::consts::FRAC_PI_2, time::Duration};

use glam::Vec3;
use laurus_platform::{Button, Event, Key, Position, Press};
use laurus_render::View;

const METRES_A_SECOND: f32 = 2.5;
const TIMES_FASTER_IN_A_HURRY: f32 = 4.0;
const TIMES_FASTER_A_NOTCH: f32 = 1.25;
const SLOWEST: f32 = 0.05;
const FASTEST: f32 = 200.0;
const TURNED_BY_ONE_UNIT: f32 = 0.003;
const HIGHEST_LOOK: f32 = FRAC_PI_2 - 0.01;
const SECONDS_TO_GATHER_PACE: f32 = 0.08;
const LONGEST_STEP: Duration = Duration::from_millis(100);
const STILL: f32 = 1e-3;

pub struct Walk {
    view: View,
    held: BTreeSet<Key>,
    pointer: Option<Position>,
    turning: bool,
    pace: f32,
    moving: Vec3,
}

impl Walk {
    pub fn from(view: View) -> Self {
        Self {
            view,
            held: BTreeSet::new(),
            pointer: None,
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
        let bearing = toward.x.atan2(-toward.z) + right * TURNED_BY_ONE_UNIT;
        let height = (toward.y.clamp(-1.0, 1.0).asin() - down * TURNED_BY_ONE_UNIT)
            .clamp(-HIGHEST_LOOK, HIGHEST_LOOK);

        self.view.up = Vec3::Y;
        self.view.toward = Vec3::new(
            bearing.sin() * height.cos(),
            height.sin(),
            -bearing.cos() * height.cos(),
        );
    }

    pub fn hear(&mut self, event: &Event) {
        match *event {
            Event::Key {
                key,
                press: Press::Pressed,
            } => {
                self.held.insert(key);
            }

            Event::Key {
                key,
                press: Press::Released,
            } => {
                self.held.remove(&key);
            }

            Event::Focused(false) => {
                self.held.clear();
                self.turning = false;
            }

            Event::PointerButton {
                button: Button::Left | Button::Right,
                press,
            } => self.turning = press == Press::Pressed,

            Event::PointerPushed { by } => self.turn(by.x as f32, by.y as f32),

            Event::PointerEntered { at } => self.pointer = Some(at),
            Event::PointerLeft => self.pointer = None,

            Event::PointerMoved { to } => {
                if let Some(from) = self.pointer.replace(to)
                    && self.turning
                {
                    self.turn((to.x - from.x) as f32, (to.y - from.y) as f32);
                }
            }

            Event::Scrolled(scroll) => {
                let notches = -scroll.notches_down as f32;

                self.pace =
                    (self.pace * TIMES_FASTER_A_NOTCH.powf(notches)).clamp(SLOWEST, FASTEST);
            }

            _ => {}
        }
    }

    fn wanted(&self) -> Vec3 {
        let toward = self.view.toward.normalize_or(Vec3::NEG_Z);
        let right = toward.cross(self.view.up).normalize_or(Vec3::X);

        let pulled = [
            ([Key::KeyW, Key::ArrowUp], toward),
            ([Key::KeyS, Key::ArrowDown], -toward),
            ([Key::KeyD, Key::ArrowRight], right),
            ([Key::KeyA, Key::ArrowLeft], -right),
            ([Key::KeyE, Key::Space], Vec3::Y),
            ([Key::KeyQ, Key::ControlLeft], Vec3::NEG_Y),
        ]
        .into_iter()
        .filter(|(keys, _)| keys.iter().any(|key| self.held.contains(key)))
        .map(|(_, way)| way)
        .sum::<Vec3>();
        let hurry = if self.held.contains(&Key::ShiftLeft) {
            TIMES_FASTER_IN_A_HURRY
        } else {
            1.0
        };

        pulled.normalize_or_zero() * self.pace * hurry
    }

    pub fn step(&mut self, passed: Duration) {
        let seconds = passed.min(LONGEST_STEP).as_secs_f32();
        let wanted = self.wanted();

        self.moving = wanted + (self.moving - wanted) * (-seconds / SECONDS_TO_GATHER_PACE).exp();

        if wanted == Vec3::ZERO && self.moving.length() < STILL {
            self.moving = Vec3::ZERO;
        }

        self.view.position += (self.moving * seconds).as_dvec3();
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use glam::{DVec3, Vec3};
    use laurus_platform::{Button, Event, Key, Position, Press};
    use laurus_render::{Exposure, View};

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
        })
    }

    #[test]
    fn a_held_key_walks_and_a_released_one_comes_to_rest() {
        let mut walk = walk();

        walk.hear(&Event::Key {
            key: Key::KeyW,
            press: Press::Pressed,
        });

        for _ in 0..100 {
            walk.step(FRAME);
        }

        let gone = walk.view().position;

        assert!((-2.6..-2.0).contains(&gone.z), "{gone}");

        walk.hear(&Event::Focused(false));

        for _ in 0..200 {
            walk.step(FRAME);
        }

        let rested = walk.view();

        walk.step(FRAME);

        assert_eq!(walk.view(), rested);
    }

    #[test]
    fn a_pointer_that_is_held_turns_the_view_by_what_it_is_pushed() {
        let mut dragged = walk();
        let mut pushed = walk();

        let button = Event::PointerButton {
            button: Button::Right,
            press: Press::Pressed,
        };

        for event in [
            Event::PointerEntered {
                at: Position { x: 5.0, y: 5.0 },
            },
            button,
            Event::PointerMoved {
                to: Position { x: 35.0, y: -15.0 },
            },
        ] {
            dragged.hear(&event);
        }

        pushed.hear(&button);
        pushed.hear(&Event::PointerPushed {
            by: Position { x: 30.0, y: -20.0 },
        });

        assert!(pushed.is_turning());
        assert_eq!(dragged.view(), pushed.view());
    }

    #[test]
    fn the_view_turns_only_while_a_button_is_held_and_never_past_upright() {
        let mut walk = walk();

        let start = walk.view();

        walk.hear(&Event::PointerEntered {
            at: Position { x: 0.0, y: 0.0 },
        });
        walk.hear(&Event::PointerMoved {
            to: Position { x: 50.0, y: 0.0 },
        });

        assert_eq!(walk.view(), start);

        walk.hear(&Event::PointerButton {
            button: Button::Left,
            press: Press::Pressed,
        });
        walk.hear(&Event::PointerMoved {
            to: Position {
                x: 150.0,
                y: -90_000.0,
            },
        });

        let turned = walk.view();

        assert!(turned.toward.x > 0.0);
        assert!(turned.toward.y > 0.99);
        assert!(turned.toward.is_normalized());
        assert_eq!(turned.up, Vec3::Y);
    }
}
