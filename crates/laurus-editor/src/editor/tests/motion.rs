use std::fs;

use egui::{Pos2, Rect, vec2};
use glam::DVec3;
use laurus_asset::Plain;
use laurus_platform::Key;
use laurus_runtime::{Gait, Repertoire, State, Way};
use laurus_scene::{Part, Value};

use super::{Driven, id, looks::WINDOWS};
use crate::{
    dock::Pane,
    graphing::{Chart, Opened},
    panels::{
        canvas::side::CONDITION,
        motion::{
            MAKES_A_STATE, PREVIEWS, STOPS_PREVIEWING,
            matched::{NOTHING_CHOSEN, THE_ONE_LEFT},
        },
    },
};

const FIGURE: &str = "laurus = \"scene\"
version = 1

[entities.figure]
model.file = \"figure.glb\"
motion.clip = \"body\"

[entities.toes]
parent = \"figure\"
grip.joint = \"left toes\"

[entities.stands]
parent = \"figure\"
state = { of = \"body\", name = \"stands\", plays = \"stand\", begins = true, x = 0.0, y = 0.0 }

[entities.goes]
parent = \"figure\"
state = { of = \"body\", name = \"goes\", plays = \"legs\", x = 240.0, y = 0.0 }

[entities.turns]
parent = \"figure\"
state = { of = \"body\", name = \"turns\", plays = \"turn\", loops = false, x = 120.0, y = 120.0 }

[entities.sets-off]
parent = \"figure\"
way = { of = \"body\", from = \"stands\", to = \"goes\", when = \"speed > 0.1\" }

[entities.halts]
parent = \"figure\"
way = { of = \"body\", from = \"goes\", to = \"stands\", when = \"speed <= 0.1\" }

[entities.turns-about]
parent = \"figure\"
way = { of = \"body\", from = \"stands\", to = \"turns\", when = \"turn\", rank = -1 }

[entities.turned]
parent = \"figure\"
way = { of = \"body\", from = \"turns\", to = \"stands\", ended = true }

[entities.steps]
parent = \"figure\"
state = { of = \"legs\", name = \"steps\", plays = \"paces\", begins = true }

[entities.paces]
parent = \"figure\"
space = { name = \"paces\", x = \"speed\", y = \"heading\" }

[entities.still]
parent = \"figure\"
gait = { of = \"paces\", clip = \"stand\" }

[entities.walking]
parent = \"figure\"
gait = { of = \"paces\", clip = \"walk\", x = 1.4 }

[entities.turning]
parent = \"figure\"
gait = { of = \"paces\", clip = \"turn\", x = 0.4, y = 90.0 }

[entities.speed]
parent = \"figure\"
value = { name = \"speed\" }

[entities.heading]
parent = \"figure\"
value = { name = \"heading\" }

[entities.turn]
parent = \"figure\"
value = { name = \"turn\", is = \"trigger\" }

[entities.view]
place = { at = [0.0, 1.2, 3.4], pitch = -8.0 }
view = {}
";

const ROVER: &str = "laurus = \"scene\"
version = 1

[entities.figure]
model.file = \"figure.glb\"
motion.clip = \"body\"

[entities.roams]
parent = \"figure\"
state = { of = \"body\", name = \"roams\", plays = \"legs\", begins = true, x = 0.0, y = 0.0 }

[entities.waits]
parent = \"figure\"
state = { of = \"body\", name = \"waits\", plays = \"stand\", x = 0.0, y = 120.0 }

[entities.legs]
parent = \"figure\"
repertoire = { name = \"legs\", feet = \"left foot, right foot\" }

[entities.view]
place = { at = [0.0, 1.2, 3.4], pitch = -8.0 }
view = {}
";

impl Driven {
    fn with_a_figure(named: &str) -> Option<Self> {
        Self::with_one_who_moves(named, Plain::Figure, FIGURE)
    }

    fn with_a_rover(named: &str) -> Option<Self> {
        Self::with_one_who_moves(named, Plain::Rover, ROVER)
    }

    fn with_one_who_moves(named: &str, plain: Plain, scene: &str) -> Option<Self> {
        let mut driven = Self::with(named, |folder| {
            fs::write(folder.join("figure.glb"), plain.as_glb()).expect("a model");
            fs::write(folder.join("scene.toml"), scene).expect("a scene");
        })?;

        driven.stage.wait_for_what_is_coming();
        driven.editor.brings_up(Some(Pane::Motion));
        driven.chooses_in_the_graph("figure");

        Some(driven)
    }

    pub fn chooses_in_the_graph(&mut self, word: &str) {
        self.editor.choose(word).expect("it is there");

        for _ in 0..3 {
            self.frame(&[]);
        }
    }

    pub fn bounds_of(&self, said: &str) -> Rect {
        let found = self.editor.face.said.iter().rfind(|(text, _)| text == said);

        found.map_or_else(
            || panic!("{said} is not among {:?}", self.said()),
            |(_, within)| *within,
        )
    }

    fn chart(&self) -> Chart {
        Chart::of(self.document(), &id("figure"))
    }

    pub fn part_of<T: Part>(&self, word: &str) -> T {
        self.document().scene().entities[&id(word)]
            .part::<T>()
            .expect("a part")
    }

    fn toes(&self) -> DVec3 {
        self.stage.standing_of(&id("toes")).expect("toes").at
    }

    fn state_shown(&self) -> Option<String> {
        self.stage
            .graph_of(&id("figure"))
            .map(|graphed| graphed.state)
    }

    pub fn frames(&mut self, many: usize) {
        for _ in 0..many {
            self.frame(&[]);
        }
    }
}

#[test]
fn a_state_made_moved_and_given_a_way_in_the_pane_is_a_deed_each_that_is_undone() {
    let Some(mut driven) = Driven::with_a_figure("motion-deeds") else {
        return;
    };

    let before = driven.document().scene().clone();

    driven.click_on(MAKES_A_STATE);

    let made = driven
        .chart()
        .states
        .iter()
        .find(|(_, state)| state.name == "state")
        .map(|(id, _)| id.clone())
        .expect("a state made");

    assert_eq!(driven.document().can_undo(), Some("make a state"));
    assert_eq!(driven.editor.bench.foremost.as_ref(), Some(&made));

    driven.frame(&[]);

    let made_at = driven.bounds_of("state").center();
    let placed = driven.part_of::<State>(made.as_str());

    driven.drag(made_at, made_at + vec2(40.0, 20.0));
    driven.frame(&[]);

    let moved = driven.part_of::<State>(made.as_str());

    assert!(
        moved.x > placed.x && moved.y > placed.y,
        "{placed:?} {moved:?}"
    );
    assert_eq!(driven.document().can_undo(), Some("move a state"));

    let from = driven.bounds_of("turns").right_center();
    let to = driven.bounds_of("goes").center();

    driven.drag(from, to);
    driven.frame(&[]);

    let drawn: Vec<Way> = driven
        .chart()
        .ways
        .iter()
        .map(|(_, way)| way.clone())
        .filter(|way| way.from == "turns" && way.to == "goes")
        .collect();

    assert_eq!(drawn.len(), 1);
    assert_eq!(driven.document().can_undo(), Some("draw a way"));

    driven.press_with_control(Key::KeyZ);

    assert!(
        driven
            .chart()
            .ways
            .iter()
            .all(|(_, way)| way.from != "turns" || way.to != "goes")
    );

    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.part_of::<State>(made.as_str()), placed);

    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.document().scene(), &before);
}

#[test]
fn a_condition_with_a_fault_says_where_it_is_and_is_refused_until_it_reads() {
    let Some(mut driven) = Driven::with_a_figure("motion-fault") else {
        return;
    };

    driven.chooses_in_the_graph("sets-off");
    driven.writes_over(CONDITION, "speed >");

    assert!(
        driven
            .said()
            .iter()
            .any(|said| said.contains("is no value")),
        "{:?}",
        driven.said()
    );

    driven.press(Key::Enter);

    assert_eq!(driven.part_of::<Way>("sets-off").when, "speed > 0.1");
    assert_eq!(driven.document().can_undo(), None);

    driven.press_with_control(Key::KeyA);
    driven.types("speed > 2  and  not turn");
    driven.press(Key::Enter);

    assert_eq!(
        driven.part_of::<Way>("sets-off").when,
        "speed > 2 and not turn"
    );
    assert_eq!(driven.document().can_undo(), Some("change a way"));
}

#[test]
fn a_sample_dragged_on_its_plane_changes_its_x_and_y() {
    let Some(mut driven) = Driven::with_a_figure("motion-sample") else {
        return;
    };

    driven.chooses_in_the_graph("walking");

    assert_eq!(
        driven.editor.panels.motion.opened(),
        Some(&Opened::Space("paces".to_owned()))
    );

    let before = driven.part_of::<Gait>("walking");
    let at: Pos2 = driven.bounds_of("walk").center();

    driven.drag(at, at + vec2(-60.0, -30.0));
    driven.frame(&[]);

    let after = driven.part_of::<Gait>("walking");

    assert!(
        after.x < before.x && after.y > before.y,
        "{before:?} {after:?}"
    );
    assert_eq!(driven.document().can_undo(), Some("move a sample"));

    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.part_of::<Gait>("walking"), before);
}

#[test]
fn a_value_tried_moves_the_model_as_a_game_would_and_leaves_the_scene_as_it_was() {
    let Some(mut driven) = Driven::with_a_figure("motion-tried") else {
        return;
    };

    let scene = driven.document().scene().clone();
    let standing = driven.toes();

    assert_eq!(driven.state_shown().as_deref(), Some("stands"));

    driven.click_on("Fire turn");
    driven.frames(30);

    let turned = driven.toes();

    assert!(driven.editor.panels.motion.previews());
    assert_eq!(driven.state_shown().as_deref(), Some("turns"));
    assert!(turned.distance(standing) > 0.02, "{standing} {turned}");
    assert_eq!(driven.document().scene(), &scene);
    assert_eq!(driven.document().can_undo(), None);

    driven.click_on(STOPS_PREVIEWING);
    driven.frames(3);

    assert!(!driven.editor.panels.motion.previews());
    assert_eq!(driven.state_shown().as_deref(), Some("stands"));
    assert!(
        driven.toes().distance(standing) < 1e-4,
        "{standing} {}",
        driven.toes()
    );
    assert!(driven.finds(PREVIEWS).is_some());
}

#[test]
fn the_pane_follows_the_state_a_game_switches_to_while_it_plays() {
    let Some(mut driven) = Driven::with_a_figure("motion-live") else {
        return;
    };

    assert_eq!(driven.editor.panels.motion.current(), Some("stands"));

    let speed = std::collections::BTreeSet::from([id("speed")]);

    driven
        .editor
        .bench
        .document
        .as_mut()
        .expect("a document")
        .set(&speed, "value", "number", &Value::Number(0.8), None);
    driven.frame(&[]);
    driven.press(Key::F5);
    driven.press(Key::Escape);
    driven.frames(10);

    assert!(driven.editor.bench.plays);
    assert_eq!(driven.editor.panels.motion.current(), Some("goes"));
    assert!(
        driven
            .state_shown()
            .is_some_and(|state| state.starts_with("goes/"))
    );

    driven.press(Key::F5);
    driven.frames(3);

    assert_eq!(driven.editor.panels.motion.current(), Some("stands"));
}

#[test]
fn the_pane_says_which_clip_a_repertoire_chose_and_what_each_thing_it_weighs_cost() {
    let Some(mut driven) = Driven::with_a_rover("motion-matched") else {
        return;
    };

    driven.chooses_in_the_graph("legs");

    assert_eq!(
        driven.editor.panels.motion.opened(),
        Some(&Opened::Repertoire("legs".to_owned()))
    );
    assert!(
        driven.finds(NOTHING_CHOSEN).is_some(),
        "{:?}",
        driven.said()
    );

    let scene = driven.document().scene().clone();

    driven.click_on(PREVIEWS);
    driven.frames(10);

    assert!(driven.finds("stand").is_some(), "{:?}", driven.said());

    let slider = driven.bounds_of("along");

    driven.drag(slider.left_center() + vec2(8.0, 0.0), slider.right_center());
    driven.frames(20);

    let chosen = driven.said();

    assert!(driven.finds("stand").is_none(), "{chosen:?}");
    assert!(driven.finds("Way ahead").is_some(), "{chosen:?}");
    assert!(driven.finds(THE_ONE_LEFT).is_some(), "{chosen:?}");
    assert!(
        driven.state_shown().is_some_and(|state| state == "roams"),
        "{:?}",
        driven.state_shown()
    );
    assert_eq!(driven.document().scene(), &scene);
}

#[test]
fn what_a_repertoire_counts_is_weighed_in_the_pane_as_one_deed() {
    let Some(mut driven) = Driven::with_a_rover("motion-weighed") else {
        return;
    };

    driven.chooses_in_the_graph("legs");

    let facing = driven.bounds_of("Facing").center();

    driven.drag(facing, facing + vec2(60.0, 0.0));
    driven.frame(&[]);

    assert!(driven.part_of::<Repertoire>("legs").faces > 1.1);
    assert_eq!(
        driven.document().can_undo(),
        Some("weigh a repertoire otherwise")
    );

    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.part_of::<Repertoire>("legs").faces, 1.0);
}

#[test]
fn what_a_repertoire_chose_is_not_cut_short_in_any_window_at_any_scale() {
    let Some(mut driven) = Driven::with_a_rover("motion-matched-short") else {
        return;
    };

    driven.chooses_in_the_graph("legs");

    for tries in [false, true] {
        if tries {
            driven.click_on(PREVIEWS);
            driven.frames(10);
        }

        for (size, scale) in WINDOWS {
            driven.frame_at(&[], size, scale);
            driven.frame_at(&[], size, scale);

            let cut_short = &driven.editor.face.cut_short;

            assert!(
                cut_short.is_empty(),
                "{cut_short:?} at {size:?} times {scale}"
            );
        }
    }
}

#[test]
fn nothing_said_in_the_motion_pane_is_cut_short_sideways_in_any_window_at_any_scale() {
    let Some(mut driven) = Driven::with_a_figure("motion-cut-short") else {
        return;
    };

    for chosen in ["figure", "sets-off", "walking", "steps"] {
        driven.chooses_in_the_graph(chosen);

        for (size, scale) in WINDOWS {
            driven.frame_at(&[], size, scale);
            driven.frame_at(&[], size, scale);

            let cut_short = &driven.editor.face.cut_short;

            assert!(
                cut_short.is_empty(),
                "{cut_short:?} of {chosen} at {size:?} times {scale}"
            );
        }
    }
}
