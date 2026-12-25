use std::collections::BTreeMap;

use egui::{
    Context, Event, Key as Pressed, Modifiers, PointerButton, Pos2, RawInput, Rect, pos2, vec2,
};
use laurus_scene::{Keyed, Keys};

use super::{Asked, Graph, Named, Plotted};
use crate::{along::Scale, aloud, bending, look};

const WIDE: f32 = 800.0;
const HIGH: f32 = 400.0;
const LABELS: f32 = 100.0;
const SECONDS: f64 = 4.0;

struct Driven {
    context: Context,
    graph: Graph,
    keys: Keys,
    chosen: Option<usize>,
    heard: BTreeMap<String, Rect>,
    value_of_the_stop: String,
    asked: Vec<Asked>,
    time: f64,
}

impl Driven {
    fn over(written: &str) -> Self {
        let context = Context::default();

        look::dressed(&context);
        aloud::is_read_from_now(&context, true);

        let mut driven = Self {
            context,
            graph: Graph::default(),
            keys: Keys::read(written).expect("keys"),
            chosen: None,
            heard: BTreeMap::new(),
            value_of_the_stop: String::new(),
            asked: Vec::new(),
            time: 0.0,
        };

        driven.frames(3);
        driven
    }

    fn frames(&mut self, frames: usize) {
        for _ in 0..frames {
            self.frame(Vec::new(), Modifiers::NONE);
        }
    }

    fn frame(&mut self, mut events: Vec<Event>, modifiers: Modifiers) {
        events.insert(0, Event::ModifiersChanged(modifiers));

        self.time += 1.0 / 60.0;

        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(WIDE, HIGH))),
            time: Some(self.time),
            events,
            ..RawInput::default()
        };
        let keys = self.keys.clone();
        let chosen = self.chosen;
        let graph = &mut self.graph;
        let mut asked = Vec::new();

        let mut output = self.context.run_ui(input, |ui| {
            let area = ui.max_rect();
            let scale = Scale::of([0.0, SECONDS], area.with_min_x(area.left() + LABELS));
            let sample = |at: f64| keys.at(at).map(|is| bending::numbers_of(&is));
            let settle = |at: f64, _: f64, _: bool| (at * 1000.0).round() / 1000.0;
            let axes: &[&str] = match keys.get(0).map(|key| &key.is) {
                Some(Keyed::Three(_)) => &["X", "Y", "Z"],
                _ => &["Value"],
            };

            let plotted = Plotted {
                keys: &keys,
                turns: false,
                axes,
                sample: &sample,
                chosen,
                scale,
                snaps: false,
                settle: &settle,
            };

            asked = graph.show(ui, &plotted, (LABELS, area));
        });

        output.textures_delta.clear();

        if let Some(told) = output.platform_output.accesskit_update {
            for (_, node) in &told.nodes {
                if let Some(value) = node.value() {
                    value.clone_into(&mut self.value_of_the_stop);
                }

                if let Some((label, bounds)) = node.label().zip(node.bounds()) {
                    let rect = Rect::from_min_max(
                        pos2(bounds.x0 as f32, bounds.y0 as f32),
                        pos2(bounds.x1 as f32, bounds.y1 as f32),
                    );

                    self.heard.insert(label.to_owned(), rect);
                }
            }
        }

        for asked in &asked {
            match asked {
                Asked::Chooses(at) => {
                    self.chosen = self.keys.iter().position(|key| key.at == *at);
                }

                Asked::Writes {
                    keys, chosen: at, ..
                } => {
                    self.keys = keys.clone();

                    if let Some(at) = at {
                        self.chosen = self.keys.iter().position(|key| key.at == *at);
                    }
                }

                _ => {}
            }
        }

        self.asked.extend(asked);
    }

    fn spot(&self, starts: &str) -> Pos2 {
        self.heard
            .iter()
            .find(|(label, _)| label.starts_with(starts))
            .map_or_else(
                || panic!("nothing starts with {starts} among {:?}", self.heard.keys()),
                |(_, rect)| rect.center(),
            )
    }

    fn pointer(&mut self, at: Pos2, pressed: Option<bool>) {
        let mut events = vec![Event::PointerMoved(at)];

        if let Some(pressed) = pressed {
            events.push(Event::PointerButton {
                pos: at,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            });
        }

        self.frame(events, Modifiers::NONE);
    }

    fn drags(&mut self, from: Pos2, to: Pos2) {
        self.pointer(from, None);
        self.pointer(from, Some(true));
        self.pointer(from.lerp(to, 0.5), None);
        self.pointer(to, None);
    }

    fn lets_go(&mut self, at: Pos2) {
        self.pointer(at, Some(false));
        self.frames(1);
    }

    fn presses(&mut self, key: Pressed, modifiers: Modifiers) {
        let event = |pressed| Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        };

        self.frame(vec![event(true)], modifiers);
        self.frame(vec![event(false)], Modifiers::NONE);
    }

    fn stands_in_it(&mut self) {
        let empty = pos2(WIDE - 20.0, 20.0);

        self.pointer(empty, None);
        self.pointer(empty, Some(true));
        self.lets_go(empty);
        self.asked.clear();
    }

    fn written(&self) -> String {
        self.keys.written()
    }

    fn releases(&self) -> usize {
        self.asked
            .iter()
            .filter(|asked| **asked == Asked::Releases)
            .count()
    }
}

#[test]
fn a_key_is_dragged_in_time_and_value_and_let_go_once() {
    let mut driven = Driven::over("0 0\n2 10\n4 0\n");

    let from = driven.spot("Value at 2.00 s");
    let to = from + vec2(-70.0, 30.0);

    driven.drags(from, to);
    driven.lets_go(to);

    let moved = driven.keys.get(1).expect("the key");
    let Keyed::Number(value) = moved.is else {
        panic!("a number");
    };

    assert!((moved.at - 1.6).abs() < 0.02, "{}", moved.at);
    assert!(value < 9.5, "{value}");
    assert_eq!(driven.chosen, Some(1));
    assert_eq!(driven.releases(), 1);
}

#[test]
fn a_drag_given_up_by_escape_says_so_and_holds_nothing() {
    let mut driven = Driven::over("0 0\n2 10\n4 0\n");

    let from = driven.spot("Value at 2.00 s");
    let to = from + vec2(40.0, 40.0);

    driven.drags(from, to);
    driven.presses(Pressed::Escape, Modifiers::NONE);
    driven.lets_go(to);

    assert!(driven.asked.contains(&Asked::GivesUp));
    assert_eq!(driven.releases(), 0);
}

#[test]
fn a_handle_dragged_bends_a_named_ease_and_the_keys_stay() {
    let mut driven = Driven::over("0 0 in\n2 10\n4 0\n");

    driven.chosen = Some(1);
    driven.frames(2);

    let from = driven.spot("First handle of the stretch before");
    let to = from + vec2(60.0, -60.0);

    driven.drags(from, to);
    driven.lets_go(to);

    let goes = driven.keys.get(0).map(|key| key.goes.name());
    let handles = driven.keys.get(0).map(|key| key.goes.bent().handles());

    assert_eq!(goes, Some("bend"));
    assert!(
        handles.is_some_and(|[x, y, ..]| x > 0.4 && y > 0.05),
        "{handles:?}"
    );
    assert_eq!(driven.keys.get(1).map(|key| key.at), Some(2.0));
}

#[test]
fn a_double_press_adds_a_key_on_the_curve() {
    let mut driven = Driven::over("0 0 bend 0.4 0 0.2 1\n4 8\n");
    let empty = pos2(400.0, 30.0);

    for _ in 0..2 {
        driven.pointer(empty, None);
        driven.pointer(empty, Some(true));
        driven.pointer(empty, Some(false));
    }

    driven.frames(1);

    assert_eq!(driven.keys.count(), 3, "{}", driven.written());
    assert!(driven.asked.iter().any(|asked| matches!(
        asked,
        Asked::Writes {
            named: Named::Adds,
            ..
        }
    )));
}

#[test]
fn keys_alone_go_through_keys_axes_and_handles_and_move_them() {
    let mut driven = Driven::over("0 0 0 0\n2 1 2 3\n4 0 0 0\n");

    driven.stands_in_it();
    driven.presses(Pressed::Home, Modifiers::NONE);
    driven.presses(Pressed::ArrowRight, Modifiers::NONE);

    assert_eq!(driven.chosen, Some(1));

    driven.presses(Pressed::ArrowDown, Modifiers::NONE);
    driven.presses(Pressed::ArrowRight, Modifiers::COMMAND);

    assert_eq!(driven.keys.get(1).map(|key| key.at), Some(2.1));

    driven.presses(Pressed::ArrowRight, Modifiers::COMMAND | Modifiers::SHIFT);

    assert_eq!(driven.keys.get(1).map(|key| key.at), Some(2.11));

    driven.presses(Pressed::ArrowUp, Modifiers::COMMAND);

    let y = |driven: &Driven| match driven.keys.get(1).map(|key| key.is.clone()) {
        Some(Keyed::Three([x, y, z])) => {
            assert_eq!([x, z], [1.0, 3.0]);
            y
        }

        other => panic!("{other:?}"),
    };

    assert!(y(&driven) > 2.0);

    driven.presses(Pressed::ArrowRight, Modifiers::SHIFT);
    driven.presses(Pressed::ArrowUp, Modifiers::COMMAND);

    let handles = driven.keys.get(1).map(|key| key.goes.bent().handles());

    assert_eq!(driven.keys.get(1).map(|key| key.goes.name()), Some("bend"));
    assert!(handles.is_some_and(|[_, y1, ..]| y1 > 0.35), "{handles:?}");
    assert_eq!(driven.keys.get(1).map(|key| key.at), Some(2.11));
}

#[test]
fn a_reader_is_told_of_keys_handles_and_the_value_stood_on() {
    let mut driven = Driven::over("0 0\n2 10 in\n4 0\n");

    driven.chosen = Some(1);
    driven.frames(3);

    let heard: Vec<&str> = driven.heard.keys().map(String::as_str).collect();

    assert!(heard.contains(&"Curves of the values"), "{heard:?}");
    assert!(heard.contains(&"Value at 2.00 s: 10, ease in"), "{heard:?}");
    assert!(
        heard
            .iter()
            .any(|label| label.starts_with("Second handle of the stretch after the chosen key")),
        "{heard:?}"
    );
    assert_eq!(driven.value_of_the_stop, "Value at 2.00 s: 10, ease in");
}
