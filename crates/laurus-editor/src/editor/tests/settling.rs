use std::{
    fs, thread,
    time::{Duration, Instant},
};

use egui::{Pos2, accesskit::Action, vec2};
use glam::{DVec3, Vec3};
use laurus_asset::Plain;
use laurus_platform::{Button, Event, Key, Modifiers, Press};

use super::{CONTROL, Driven, aloud::SHIFT, button, id, moved};
use crate::{
    commands::{FOLLOWS_SURFACES, SET_DOWN},
    handles::Tool,
    panels::viewport::bounds_of,
};

const A_YARD: &str = "laurus = \"scene\"
version = 1

[entities.ground]
model.file = \"ground.glb\"

[entities.table]
place.at = [0.0, 0.0, 0.0]
place.bearing = 0.0
model.file = \"box.glb\"

[entities.ramp]
place = { at = [6.0, 0.5, 0.0], roll = 20.0, scale = 3.0 }
model.file = \"box.glb\"

[entities.cup]
name = \"The cup\"
place = { at = [0.1, 2.6, 0.1], scale = 0.25 }
model.file = \"box.glb\"

[entities.flame]
parent = \"cup\"
place.at = [0.0, -6.0, 0.0]
model.file = \"box.glb\"

[entities.book]
place = { at = [0.0, 4.0, 0.0], scale = 0.5 }
model.file = \"box.glb\"

[entities.lamp]
place.at = [-3.0, 2.0, 0.0]
lamp = {}

[entities.far]
name = \"The kite\"
place.at = [90.0, 5.0, 0.0]
model.file = \"box.glb\"

[entities.sled]
place = { at = [6.0, 6.0, 0.0], bearing = 0.0, scale = 0.5 }
model.file = \"box.glb\"

[entities.shelf]
place = { at = [-6.0, 0.0, 2.0], scale = 1.0 }
model.file = \"box.glb\"

[entities.trunk]
place = { at = [-6.0, 0.5, 6.0], scale = 1.0 }
model.file = \"box.glb\"

[entities.view]
place = { at = [0.0, 3.0, 14.0], pitch = -10.0 }
view = {}
";
const LONGEST: Duration = Duration::from_secs(20);
const FRAMES_UNTIL_ALL_IS_SAID: usize = 4;
const TIDY: f64 = 2e-3;

impl Driven {
    fn in_a_yard(named: &str) -> Option<Self> {
        let mut driven = Self::with(named, |folder| {
            for plain in [Plain::Ground, Plain::Box] {
                fs::write(folder.join(format!("{}.glb", plain.name())), plain.as_glb())
                    .expect("a model");
            }

            fs::write(folder.join("scene.toml"), A_YARD).expect("a scene");
        })?;
        let began = Instant::now();

        while driven.stage.reach_of(&id("far")).is_none()
            || driven.stage.reach_of(&id("ground")).is_none()
        {
            assert!(began.elapsed() < LONGEST, "the models never came");

            driven.frame(&[]);
            thread::sleep(Duration::from_millis(5));
        }

        driven.sounds = true;
        driven.editor.bench.tool = Tool::Move;

        Some(driven)
    }

    fn takes_up(&mut self, words: &[&str]) {
        for (number, word) in words.iter().enumerate() {
            self.editor.bench.choose(&id(word), number > 0);
        }

        self.frame(&[]);
    }

    fn is_told_all(&mut self) {
        for _ in 0..FRAMES_UNTIL_ALL_IS_SAID {
            self.frame(&[]);
        }
    }

    fn bounds(&self, word: &str) -> [DVec3; 2] {
        bounds_of(&self.stage, &id(word)).expect("bounds")
    }

    fn underside(&self, word: &str) -> f64 {
        self.bounds(word)[0].y
    }

    fn top(&self, word: &str) -> f64 {
        self.bounds(word)[1].y
    }

    fn at(&self, word: &str) -> DVec3 {
        self.document().standing(&id(word)).at
    }

    fn hears_last(&self) -> String {
        self.editor
            .bench
            .messages
            .last()
            .map(|message| message.said)
            .unwrap_or_default()
    }

    fn takes_hold_of(&mut self, word: &str) -> Pos2 {
        let grip = self.shown(self.at(word)) + vec2(60.0, 0.0);

        self.frame(&[moved(grip)]);
        self.frame(&[button(Button::Left, Press::Pressed)]);
        grip
    }

    fn drags_over(&mut self, to: Pos2) {
        self.frame(&[moved(to)]);
        self.is_told_all();
    }

    fn leaves_it_there(&mut self) {
        self.frame(&[button(Button::Left, Press::Released)]);
        self.is_told_all();
    }
}

fn is_near(one: f64, other: f64) -> bool {
    (one - other).abs() < TIDY
}

#[test]
fn what_is_set_down_lies_on_what_is_under_it_and_never_on_what_hangs_from_it() {
    let Some(mut driven) = Driven::in_a_yard("sets-down") else {
        return;
    };

    let table = driven.top("table");
    let before = driven.document().scene().clone();
    let was = driven.at("cup");
    let below = was.y - driven.underside("flame");

    driven.takes_up(&["cup"]);
    driven.press(Key::KeyG);
    driven.is_told_all();

    let lies = driven.at("cup");

    assert!(is_near(lies.x, was.x) && is_near(lies.z, was.z));
    assert!(is_near(lies.y - below, table), "{lies} over {table}");
    assert_eq!(driven.document().can_undo(), Some("set down"));

    driven.press(Key::KeyG);
    driven.is_told_all();

    assert!(is_near(driven.at("cup").y, lies.y));

    driven.press_with(CONTROL, Key::KeyZ);
    driven.frame(&[]);

    assert_eq!(driven.document().scene(), &before);
    assert_eq!(driven.document().can_undo(), None);
}

#[test]
fn all_that_is_chosen_is_set_down_as_one_deed_and_lies_one_upon_another() {
    let Some(mut driven) = Driven::in_a_yard("sets-down-many") else {
        return;
    };

    let before = driven.document().scene().clone();
    let ground = driven.top("ground");
    let table = driven.top("table");

    driven
        .editor
        .bench
        .document
        .as_mut()
        .expect("a document")
        .edit("empty the cup", None, |editing| {
            editing.take(&id("flame"));
        });
    driven.frame(&[]);
    driven.takes_up(&["book", "cup", "lamp"]);
    driven.press(Key::KeyG);
    driven.is_told_all();

    assert!(is_near(driven.underside("cup"), table));
    assert!(
        is_near(driven.underside("book"), driven.top("cup")),
        "{} on {}",
        driven.underside("book"),
        driven.top("cup")
    );
    assert!(is_near(driven.at("lamp").y, ground));

    driven.press_with(CONTROL, Key::KeyZ);
    driven.press_with(CONTROL, Key::KeyZ);

    assert_eq!(driven.document().scene(), &before);
}

#[test]
fn what_nothing_lies_under_stays_and_is_told_of_by_its_name() {
    let Some(mut driven) = Driven::in_a_yard("lies-on-nothing") else {
        return;
    };

    let stood = driven.at("far");

    driven.takes_up(&["far"]);
    driven.press(Key::KeyG);
    driven.is_told_all();

    assert_eq!(driven.at("far"), stood);
    assert_eq!(driven.document().can_undo(), None);
    assert_eq!(
        driven.hears_last(),
        "Nothing lies under The kite, so it stays"
    );
}

#[test]
fn what_is_set_down_on_a_slope_leans_with_it_or_stays_as_it_is_turned() {
    let Some(mut driven) = Driven::in_a_yard("sets-down-leaning") else {
        return;
    };

    let slope = driven
        .document()
        .standing(&id("ramp"))
        .turned
        .y_axis
        .normalize();
    let ramp = driven.document().standing(&id("ramp"));
    let upright = driven.document().standing(&id("sled")).turned;

    driven.takes_up(&["sled"]);
    driven.press(Key::KeyG);
    driven.is_told_all();

    let kept = driven.document().standing(&id("sled"));

    assert_eq!(kept.turned, upright);
    assert!(kept.at.y < 5.0);

    driven.press_with(SHIFT, Key::KeyG);
    driven.is_told_all();
    driven.is_told_all();

    let leans = driven.document().standing(&id("sled"));
    let corners = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
    let reach = driven.stage.reach_of(&id("sled")).expect("a reach");
    let ramp_reach = driven.stage.reach_of(&id("ramp")).expect("a reach");
    let top = ramp.point(Vec3::Y * ramp_reach.within[1].y);

    assert!(leans.turned.y_axis.normalize().distance(slope) < 1e-3);
    assert!(is_near(leans.at.x, kept.at.x));

    for [x, z] in corners {
        let foot = reach.standing.point(Vec3::new(
            if x < 0.0 {
                reach.within[0].x
            } else {
                reach.within[1].x
            },
            reach.within[0].y,
            if z < 0.0 {
                reach.within[0].z
            } else {
                reach.within[1].z
            },
        ));

        assert!(
            (foot - top).dot(slope.as_dvec3()).abs() < 5e-3,
            "{foot} is off the ramp"
        );
    }

    assert_eq!(driven.document().can_undo(), Some("set down"));
}

#[test]
fn what_is_dragged_with_shift_lies_on_what_is_under_the_pointer_and_freely_without() {
    let Some(mut driven) = Driven::in_a_yard("drags-along") else {
        return;
    };

    let table = driven.top("table");
    let ground = driven.top("ground");

    driven.takes_up(&["book"]);
    driven.takes_hold_of("book");
    driven.frame(&[Event::Modified(SHIFT)]);

    let on_the_table = driven.shown(DVec3::new(0.3, table, 0.2));

    driven.drags_over(on_the_table);

    let [_, corner] = driven.bounds("table");
    let [_, most] = driven.bounds("book");

    assert!(is_near(driven.underside("book"), table), "{most}");
    assert!(is_near(most.x, corner.x) && is_near(most.z, corner.z));

    let on_the_ground = driven.shown(DVec3::new(-3.0, ground, 4.0));

    driven.drags_over(on_the_ground);

    let stood = driven.at("book");

    assert!(is_near(driven.underside("book"), ground));
    assert!((stood.x + 3.0).abs() < 0.02 && (stood.z - 4.0).abs() < 0.02);

    let up_the_wall = driven.shown(DVec3::new(-0.2, (table + ground) * 0.5, 0.5));

    driven.frame(&[moved(up_the_wall)]);
    driven.leaves_it_there();

    let [least, _] = driven.bounds("book");

    assert!(
        is_near(least.z, driven.bounds("table")[1].z),
        "{least} is not against the table"
    );
    assert_eq!(driven.document().can_undo(), Some("move"));
    assert!(!driven.editor.panels.viewport.holds_a_handle());

    driven.press_with(CONTROL, Key::KeyZ);

    assert!(is_near(driven.at("book").y, 4.0));
    assert_eq!(driven.document().can_undo(), None);

    driven.frame(&[Event::Modified(Modifiers::default())]);
    driven.frame(&[]);

    let grip = driven.takes_hold_of("book");

    driven.drags_over(grip + vec2(80.0, 40.0));
    driven.leaves_it_there();

    let moved = driven.at("book");

    assert!(moved.x > 0.1 && is_near(moved.y, 4.0) && is_near(moved.z, 0.0));
}

#[test]
fn what_is_dragged_along_catches_at_the_corners_and_edges_of_others() {
    let Some(mut driven) = Driven::in_a_yard("catches") else {
        return;
    };

    driven.press_with(CONTROL, Key::KeyG);

    assert!(driven.editor.bench.follows_surfaces);

    let ground = driven.top("ground");
    let [least, most] = driven.bounds("shelf");
    let [low, high] = driven.bounds("trunk");

    let wide = high - low;

    driven.takes_up(&["trunk"]);
    driven.takes_hold_of("trunk");

    let beside = DVec3::new(
        most.x + wide.x * 0.5 + 0.03,
        ground,
        most.z - wide.z * 0.5 + 0.04,
    );

    driven.drags_over(driven.shown(beside));

    let [low, high] = driven.bounds("trunk");

    assert!(is_near(low.x, most.x), "{low} beside {most}");
    assert!(is_near(high.z, most.z), "{high} beside {most}");
    assert!(is_near(low.y, ground));

    let along = DVec3::new(beside.x, ground, beside.z + 0.4);

    driven.drags_over(driven.shown(along));

    let [low, high] = driven.bounds("trunk");

    assert!(is_near(low.x, most.x), "{low} beside {most}");
    assert!(high.z > most.z + 0.3 && low.z > least.z);

    let far_off = DVec3::new(beside.x + 1.0, ground, beside.z + 1.0);

    driven.drags_over(driven.shown(far_off));

    let off = driven.at("trunk") - far_off;

    assert!(off.x.abs() < 0.02 && off.z.abs() < 0.02, "{off}");

    driven.leaves_it_there();
}

#[test]
fn keys_alone_set_down_and_move_along_what_lies_under_and_catch_at_its_edges() {
    let Some(mut driven) = Driven::in_a_yard("nudges-along") else {
        return;
    };

    let table = driven.top("table");
    let edge = driven.bounds("table")[0].x;
    let ground = driven.top("ground");

    driven
        .editor
        .bench
        .document
        .as_mut()
        .expect("a document")
        .edit("empty the cup", None, |editing| editing.take(&id("flame")));
    driven.asks_of("View, nothing selected", Action::Focus);
    driven.takes_up(&["cup"]);
    driven.press(Key::KeyG);
    driven.is_told_all();
    driven.press_with(CONTROL, Key::KeyG);

    let steps: Vec<[DVec3; 2]> = (0..3)
        .map(|_| {
            driven.press_with(CONTROL, Key::ArrowLeft);
            driven.is_told_all();
            driven.bounds("cup")
        })
        .collect();
    let [first, second, third] = [steps[0], steps[1], steps[2]];

    assert!(is_near(first[0].y, table), "{steps:?}");
    assert!(
        is_near(second[0].y, table) && is_near(second[0].x, edge),
        "{steps:?}"
    );
    assert!(
        is_near(third[0].y, ground) && is_near(third[1].x, edge),
        "{steps:?}"
    );
    assert_eq!(driven.document().can_undo(), Some("move"));

    driven.press_with(CONTROL, Key::KeyZ);
    driven.frame(&[]);

    assert!(is_near(driven.underside("cup"), table));
    assert!(is_near(driven.bounds("cup")[0].x, edge));
}

#[test]
fn what_is_set_down_while_a_game_plays_lies_where_the_game_has_what_is_under_it() {
    let Some(mut driven) = Driven::in_a_yard("sets-down-while-playing") else {
        return;
    };
    let table = driven.top("table");
    let was = driven.at("cup");

    let below = was.y - driven.underside("flame");

    driven.takes_up(&["cup"]);
    driven.press(Key::F5);
    driven.press(Key::Escape);
    driven.is_told_all();

    assert!(SET_DOWN.is_possible(&driven.editor.bench));
    assert!(FOLLOWS_SURFACES.is_possible(&driven.editor.bench));

    driven.press(Key::KeyG);
    driven.is_told_all();

    let lies = driven.at("cup");

    assert!(is_near(lies.x, was.x) && is_near(lies.z, was.z));
    assert!(is_near(lies.y - below, table), "{lies} over {table}");
    assert_eq!(driven.document().can_undo(), Some("set down"));
}
