use std::{collections::BTreeSet, fs, thread, time::Duration};

use egui::{Pos2, Rect, accesskit::Action, pos2, vec2};
use laurus_asset::Plain;
use laurus_platform::{Button, Event, Key, Modifiers, Press, Scroll, Size};
use laurus_render::Area;
use laurus_runtime::{Act, Cue, Cutscene, Lane, Line, Shot};
use laurus_scene::{Id, Keyed, Keys, Part, View as Seen};

use super::{Driven, FRAME, button, id, looks::WINDOWS, moved};
use crate::{
    dock::Pane,
    look,
    panels::{
        bending::CURVES_OF_THE_VALUES,
        timeline::{
            ADDS, CURVES_VIEW, LOOKS_THROUGH, MAKES_A_CUTSCENE, PAUSES, PLAYS, RULER, SETS_A_KEY,
            SMOOTHS, SNAPS, STANDS_AT_THE_MOMENT,
            curves::{HOLDS_NO_CURVE, SHOWS_THE_ROWS},
        },
    },
    timing::KeyOfALane,
};

const ARRIVES: &str = "laurus = \"scene\"
version = 1

[entities.figure]
model.file = \"figure.glb\"
motion.clip = \"stand\"

[entities.lamp]
place.at = [0.0, 1.5, 1.0]
lamp = { lumens = 800.0 }

[entities.view]
place = { at = [0.0, 1.2, 3.4], pitch = -8.0 }
view = {}

[entities.arrival]
cutscene = { lasts = 10.0 }

[entities.wide]
parent = \"arrival\"
place.at = [0.0, 1.0, 9.0]
view.field = 40.0
shot = {}

[entities.led]
parent = \"arrival\"
view = {}
shot = { begins = 4.0, along = \"sweep\", eases = \"linear\" }

[entities.walks]
parent = \"arrival\"
act = { begins = 1.0, of = \"figure\", clip = \"walk\" }

[entities.says]
parent = \"arrival\"
line = { begins = 1.0, lasts = 3.0, says = \"There it is.\" }

[entities.dims]
parent = \"arrival\"
lane = { of = \"lamp\", sets = \"lamp.lumens\", keys = \"0 800\\n8 100\" }

[entities.sweep]
parent = \"arrival\"
dolly = {}

[entities.sweep-1]
parent = \"sweep\"
place.at = [-2.0, 1.0, 5.0]
point.rank = 1

[entities.sweep-2]
parent = \"sweep\"
place.at = [2.0, 1.0, 5.0]
point.rank = 2
";
const A_BOX_THAT_SLIDES: &str = "
[entities.box]
place.at = [-1.0, 1.0, 0.0]
lamp = {}

[entities.slides]
parent = \"arrival\"
lane = { of = \"box\", sets = \"place.at\", keys = \"0 0 1 0\\n8 2 1 0\" }
";
const SECONDS_OF_THE_BELL: u32 = 6;
const A_BELL_THAT_RINGS: &str = "
[entities.bell]
place.at = [0.0, 1.0, 0.0]
sound = { file = \"bell.wav\", plays = false }

[entities.rings]
parent = \"arrival\"
cue = { begins = 2.0, lasts = 5.0, of = \"bell\" }
";
const A_VOICE_THAT_SPEAKS: &str = "
[entities.voice]
place.at = [0.0, 1.0, 2.0]
sound = { file = \"voice.wav\", plays = false }

[entities.speaks]
parent = \"arrival\"
cue = { begins = 6.0, of = \"voice\" }
";
const WHAT_THE_VOICE_SAYS: &str = "WEBVTT

00:00.500 --> 00:01.500
Come nearer
";
const SHIFT: Modifiers = Modifiers {
    control: false,
    shift: true,
    alt: false,
    logo: false,
};
const CONTROL_AND_SHIFT: Modifiers = Modifiers {
    control: true,
    shift: true,
    alt: false,
    logo: false,
};
const LASTS: f32 = 10.0;
const BEFORE_THE_START: f32 = 0.1;
const ACROSS: f32 = 10.5;
const LANE: &str = "lamp lamp.lumens";

pub(super) fn a_wave(seconds: u32) -> Vec<u8> {
    const RATE: u32 = 8000;

    let bytes = RATE * seconds * 2;
    let mut wave = Vec::new();

    wave.extend_from_slice(b"RIFF");
    wave.extend_from_slice(&(36 + bytes).to_le_bytes());
    wave.extend_from_slice(b"WAVEfmt ");
    wave.extend_from_slice(&16_u32.to_le_bytes());
    wave.extend_from_slice(&[1, 0, 1, 0]);
    wave.extend_from_slice(&RATE.to_le_bytes());
    wave.extend_from_slice(&(RATE * 2).to_le_bytes());
    wave.extend_from_slice(&[2, 0, 16, 0]);
    wave.extend_from_slice(b"data");
    wave.extend_from_slice(&bytes.to_le_bytes());
    wave.resize(wave.len() + bytes as usize, 0);

    wave
}

impl Driven {
    fn with_an_arrival(named: &str) -> Option<Self> {
        Self::with_a_timeline(named, ARRIVES, "arrival")
    }

    pub(super) fn with_a_timeline(named: &str, scene: &str, chosen: &str) -> Option<Self> {
        let mut driven = Self::with(named, |folder| {
            fs::write(folder.join("figure.glb"), Plain::Figure.as_glb()).expect("a model");
            fs::write(folder.join("scene.toml"), scene).expect("a scene");
        })?;

        driven.stage.wait_for_what_is_coming();
        driven.editor.brings_up(Some(Pane::Timeline));
        driven.editor.choose(chosen).expect("it is there");
        driven.goes_on(3);

        Some(driven)
    }

    pub(super) fn goes_on(&mut self, frames: usize) {
        for _ in 0..frames {
            self.frame(&[]);
        }
    }

    pub(super) fn within(&self, said: &str) -> Rect {
        let found = self.editor.face.said.iter().rfind(|(text, _)| text == said);

        found.map_or_else(
            || panic!("{said} is not among {:?}", self.said()),
            |(_, within)| *within,
        )
    }

    fn moment(&self, seconds: f32) -> f32 {
        let ruler = self.within(RULER);

        ruler.left() + (seconds + BEFORE_THE_START) / ACROSS * (ruler.width() - look::PAD)
    }

    fn on(&self, said: &str, seconds: f32) -> Pos2 {
        let ruler = self.within(RULER);
        let found = self.editor.face.said.iter().find(|(text, within)| {
            text == said && within.top() >= ruler.bottom() && within.right() <= ruler.right()
        });
        let (_, within) = found.expect("it is on the timeline");

        pos2(self.moment(seconds), within.center().y)
    }

    fn scrubs(&mut self, seconds: f32) {
        let at = pos2(self.moment(seconds), self.within(RULER).center().y);

        self.click(at);
        self.goes_on(2);
    }

    fn laid<T: Part>(&self, word: &str) -> T {
        self.document().scene().entities[&id(word)]
            .part::<T>()
            .expect("a part")
    }

    pub(super) fn goes_on_until(&mut self, is_so: impl Fn(&Self) -> bool) {
        for _ in 0..500 {
            self.goes_on(2);

            if is_so(self) {
                return;
            }

            thread::sleep(Duration::from_millis(10));
        }

        panic!("it has not come to that");
    }

    fn writes_the_first_number_of(&mut self, label: &str, typed: &str) {
        let row = self.within(label);
        let mut axes = self.editor.face.said.iter();

        let (_, axis) = axes
            .find(|(text, within)| {
                text.starts_with("X ") && row.y_range().contains(within.center().y)
            })
            .expect("the first of three numbers");
        let at = axis.center();

        self.click(at);
        self.goes_on(1);
        self.press_with_control(Key::KeyA);
        self.types(typed);
        self.press(Key::Enter);
        self.goes_on(2);
    }

    fn writes_the_moment(&mut self, seconds: &str) {
        let said = self.within("The key at");
        let at = pos2(said.right() + look::INDENT, said.center().y);

        self.click(at);
        self.goes_on(1);
        self.press_with_control(Key::KeyA);
        self.types(seconds);
        self.press(Key::Enter);
        self.goes_on(1);
    }

    fn hears(&mut self, frames: usize) -> BTreeSet<Id> {
        for _ in 0..frames {
            self.frame(&[]);
            self.stage.hear(None, &self.view, FRAME);
        }

        self.stage.sounding()
    }

    fn stands_at(&self) -> Option<f64> {
        self.editor.panels.timeline.at()
    }

    fn drags_and_undoes(&mut self, from: Pos2, to: Pos2, named: &str) {
        let before = self.document().scene().clone();

        self.drag(from, to);
        self.goes_on(1);

        assert_eq!(self.document().can_undo(), Some(named));

        let after = self.document().scene().clone();

        self.press_with_control(Key::KeyZ);

        assert_eq!(self.document().scene(), &before, "{named}");

        self.press_with_control(Key::KeyY);

        assert_eq!(self.document().scene(), &after, "{named}");
        assert_ne!(before, after, "{named}");
    }
}

#[test]
fn scrubbing_shows_the_scene_at_the_moment_through_its_camera_and_letting_go_puts_all_back() {
    let Some(mut driven) = Driven::with_an_arrival("timeline-scrubs") else {
        return;
    };

    let scene = driven.document().scene().clone();
    let stood = driven.view;
    let lumens = |driven: &Driven| {
        driven
            .stage
            .game
            .world
            .resource::<laurus_scene::Known>()
            .entity(&id("lamp"))
            .and_then(|lamp| driven.stage.game.world.get::<laurus_scene::Lamp>(lamp))
            .expect("a lamp")
            .lumens
    };

    assert_eq!(driven.stands_at(), None);

    driven.scrubs(2.0);

    let through_the_wide = driven.view;
    let dimmed = lumens(&driven);

    assert!((driven.stands_at().expect("a moment") - 2.0).abs() < 0.05);
    assert!((through_the_wide.position.z - 9.0).abs() < 1e-3);
    assert!((through_the_wide.vertical_field.to_degrees() - 40.0).abs() < 1e-3);
    assert!((620.0..630.0).contains(&dimmed), "{dimmed}");

    driven.scrubs(7.0);

    let led = driven.view;

    assert!((led.position.z - 5.0).abs() < 1e-3, "{led:?}");
    assert!(led.position.x.abs() < 0.1, "{led:?}");

    driven.click_on(STANDS_AT_THE_MOMENT);
    driven.goes_on(2);

    assert_eq!(driven.stands_at(), None);
    assert_eq!(driven.view, stood);
    assert_eq!(lumens(&driven), 800.0);
    assert_eq!(driven.document().scene(), &scene);
    assert_eq!(driven.document().can_undo(), None);
}

#[test]
fn a_cutscene_is_played_in_the_view_and_stops_at_its_end() {
    let Some(mut driven) = Driven::with_an_arrival("timeline-plays") else {
        return;
    };

    driven.passes = Duration::from_millis(100);
    driven.click_on(PLAYS);

    let began = driven.stands_at().expect("it plays");

    driven.goes_on(10);

    let went = driven.stands_at().expect("it plays") - began;

    assert!((went - 1.0).abs() < 1e-6, "{went}");
    assert!(driven.editor.panels.timeline.looks());

    driven.click_on(PAUSES);

    let paused = driven.stands_at();

    driven.goes_on(5);

    assert_eq!(driven.stands_at(), paused);

    driven.click_on(PLAYS);
    driven.goes_on(120);

    assert_eq!(driven.stands_at(), Some(f64::from(LASTS)));
    assert!(driven.finds(PLAYS).is_some());

    driven.passes = FRAME;
}

#[test]
fn who_flies_while_looking_through_the_shots_goes_on_from_there_with_their_own_lens() {
    let Some(mut driven) = Driven::with_an_arrival("timeline-flies") else {
        return;
    };

    let own = driven.view.vertical_field;

    driven.scrubs(2.0);

    let middle = driven.editor.panels.viewport.shown_in.center();

    driven.frame(&[moved(middle)]);
    driven.frame(&[button(Button::Right, Press::Pressed)]);
    driven.frame(&[button(Button::Right, Press::Released)]);
    driven.goes_on(1);

    assert!(!driven.editor.panels.timeline.looks());
    assert!((driven.view.position.z - 9.0).abs() < 1e-3);
    assert_eq!(driven.view.vertical_field, own);

    driven.click_on(LOOKS_THROUGH);
    driven.goes_on(2);

    assert!(driven.editor.panels.timeline.looks());
    assert_ne!(driven.view.vertical_field, own);

    driven.frame(&[
        moved(middle),
        Event::Scrolled(Scroll {
            notches_down: -2.0,
            ..Scroll::default()
        }),
    ]);
    driven.goes_on(2);

    let nearer = driven.view;

    assert!(!driven.editor.panels.timeline.looks());
    assert!(nearer.position.z < 9.0, "{nearer:?}");
    assert_eq!(nearer.vertical_field, own);
}

#[test]
fn what_lies_on_the_timeline_is_dragged_trimmed_and_undone_a_gesture_at_a_time() {
    let Some(mut driven) = Driven::with_an_arrival("timeline-drags") else {
        return;
    };

    let says = driven.on("There it is.", 2.0);
    let to = pos2(driven.moment(4.52), says.y);

    driven.drags_and_undoes(says, to, "move on the timeline");

    assert_eq!(driven.laid::<Line>("says").begins, 3.5);
    assert_eq!(driven.laid::<Line>("says").lasts, 3.0);
    assert_eq!(driven.editor.bench.foremost, Some(id("says")));

    let end = driven.on("There it is.", 6.5) - vec2(1.0, 0.0);
    let to = pos2(driven.moment(9.96), end.y);

    driven.drags_and_undoes(end, to, "trim");

    assert_eq!(driven.laid::<Line>("says").begins, 3.5);
    assert_eq!(driven.laid::<Line>("says").lasts, 6.5);

    let cut = driven.on("wide", 4.0) - vec2(2.0, 0.0);
    let to = pos2(driven.moment(5.0) - 2.0, cut.y);

    driven.drags_and_undoes(cut, to, "trim");

    assert_eq!(driven.laid::<Shot>("led").begins, 5.0);

    let act = driven.on("walk", 5.0);
    let to = pos2(driven.moment(1.0), act.y);

    driven.drags_and_undoes(act, to, "move on the timeline");

    assert_eq!(driven.laid::<Act>("walks").begins, 0.0);

    let end = pos2(driven.moment(LASTS), driven.within(RULER).center().y);
    let to = pos2(driven.moment(8.0), end.y);

    driven.drags_and_undoes(end, to, "set the end of the cutscene");

    assert_eq!(driven.laid::<Cutscene>("arrival").lasts, 8.0);
}

#[test]
fn a_drag_on_the_timeline_given_up_leaves_the_scene_as_it_was() {
    let Some(mut driven) = Driven::with_an_arrival("timeline-gives-up") else {
        return;
    };

    let before = driven.document().scene().clone();
    let says = driven.on("There it is.", 2.0);

    driven.frame(&[moved(says)]);
    driven.frame(&[button(Button::Left, Press::Pressed)]);
    driven.frame(&[moved(says + vec2(60.0, 0.0))]);

    assert_ne!(driven.document().scene(), &before);

    driven.press(Key::Escape);
    driven.frame(&[button(Button::Left, Press::Released)]);
    driven.goes_on(1);

    assert_eq!(driven.document().scene(), &before);
    assert_eq!(driven.document().can_undo(), None);
}

#[test]
fn keys_are_set_moved_and_deleted_and_the_lane_they_are_on_stays() {
    let Some(mut driven) = Driven::with_an_arrival("timeline-keys") else {
        return;
    };

    driven.click_on(LANE);

    assert_eq!(driven.editor.bench.foremost, Some(id("dims")));

    driven.scrubs(4.0);
    driven.click_on(SNAPS);
    driven.click_on(SNAPS);

    let before = driven.document().scene().clone();

    driven.click_on(SETS_A_KEY);

    assert_eq!(driven.laid::<Lane>("dims").keys, "0 800\n4 450\n8 100\n");
    assert_eq!(driven.document().can_undo(), Some("set a key"));

    let key = driven.on(LANE, 4.0);
    let to = pos2(driven.moment(6.0), key.y);

    driven.drags_and_undoes(key, to, "move a key");

    assert_eq!(driven.laid::<Lane>("dims").keys, "0 800\n6 450\n8 100\n");

    let key = driven.on(LANE, 6.0);

    driven.click(key);
    driven.press(Key::Delete);

    assert_eq!(driven.laid::<Lane>("dims").keys, "0 800\n8 100\n");
    assert_eq!(driven.document().can_undo(), Some("remove a key"));

    for _ in 0..3 {
        driven.press_with_control(Key::KeyZ);
    }

    assert_eq!(driven.document().scene(), &before);
}

#[test]
fn a_cutscene_is_made_and_filled_from_the_pane() {
    const WITHOUT_ONE: &str = "laurus = \"scene\"
version = 1

[entities.lamp]
lamp = {}

[entities.view]
place.at = [0.0, 1.0, 6.0]
view = {}
";

    let Some(mut driven) = Driven::with_a_timeline("timeline-makes", WITHOUT_ONE, "lamp") else {
        return;
    };

    let before = driven.document().scene().clone();

    driven.click_on(MAKES_A_CUTSCENE);

    assert_eq!(driven.editor.bench.foremost, Some(id("cutscene")));

    driven.goes_on(2);
    driven.click_on(ADDS);
    driven.goes_on(2);
    driven.click_on("Shot from here");
    driven.goes_on(2);

    let stood = driven.view.position;

    assert_eq!(driven.laid::<Shot>("shot").begins, 0.0);
    assert!(driven.laid::<Seen>("shot").field > 0.0);
    assert!(driven.document().standing(&id("shot")).at.distance(stood) < 1e-3);

    driven.press_with_control(Key::KeyZ);
    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.document().scene(), &before);
}

#[test]
fn a_piece_of_music_is_offered_among_what_can_be_cued_and_laid_as_a_cue() {
    let with_a_tune = format!("{ARRIVES}\n[entities.tune]\nmusic = {{}}\n");

    let Some(mut driven) = Driven::with_a_timeline("timeline-music", &with_a_tune, "arrival")
    else {
        return;
    };

    for said in [ADDS, "Sound, video or music", "tune"] {
        driven.click_on(said);
        driven.goes_on(2);
    }

    assert_eq!(driven.laid::<Cue>("tune-cue").of, "tune");
}

#[test]
fn what_a_lane_drives_is_keyed_by_a_drag_in_the_view_and_the_scene_keeps_where_it_stood() {
    let scene = format!("{ARRIVES}{A_BOX_THAT_SLIDES}");
    let Some(mut driven) = Driven::with_a_timeline("timeline-keyed-in-the-view", &scene, "box")
    else {
        return;
    };

    driven.scrubs(4.0);
    driven.click_on(LOOKS_THROUGH);
    driven.goes_on(2);

    let written = driven.document().scene().entities[&id("box")].clone();
    let stands = driven.stage.standing_of(&id("box")).expect("a box").at;

    assert!((stands.x - 1.0).abs() < 1e-3, "{stands}");

    let dragged = driven.shown(stands + glam::DVec3::X * 0.5);

    driven.click_on(PLAYS);
    driven.frame(&[moved(dragged)]);
    driven.scrubs(4.0);
    driven.drags_and_undoes(dragged, dragged + vec2(60.0, 0.0), "set a key");
    driven.goes_on(1);

    let keys = Keys::read(&driven.laid::<Lane>("slides").keys).expect("keys");
    let set = keys.at(4.0);
    let stands_then = driven.stage.standing_of(&id("box")).expect("a box").at;

    assert_eq!(keys.count(), 3);
    assert!(stands_then.x > stands.x + 0.1, "{stands_then}");
    assert_eq!(set, Some(Keyed::Three(stands_then.to_array())));
    assert_eq!(driven.document().scene().entities[&id("box")], written);

    driven.click_on(STANDS_AT_THE_MOMENT);
    driven.goes_on(2);

    let stands_as_written = driven.stage.standing_of(&id("box")).expect("a box").at;

    assert_eq!(stands_as_written, glam::DVec3::new(-1.0, 1.0, 0.0));
}

#[test]
fn the_moment_of_a_key_is_typed_beside_its_value_and_never_put_on_another_key() {
    let Some(mut driven) = Driven::with_an_arrival("timeline-typed-moment") else {
        return;
    };

    driven.click(driven.on(LANE, 8.0));
    driven.goes_on(2);

    let before = driven.document().scene().clone();

    driven.writes_the_moment("6.5");

    assert_eq!(driven.laid::<Lane>("dims").keys, "0 800\n6.5 100\n");
    assert_eq!(driven.document().can_undo(), Some("change"));
    assert_eq!(
        driven.editor.bench.key,
        Some(KeyOfALane::new(&id("dims"), 6.5))
    );

    driven.writes_the_moment("0");

    assert_eq!(driven.laid::<Lane>("dims").keys, "0 800\n6.5 100\n");

    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.document().scene(), &before);
}

#[test]
fn what_is_cued_is_heard_while_the_timeline_is_scrubbed_and_played_and_stops_with_it() {
    let scene = format!("{ARRIVES}{A_BELL_THAT_RINGS}");
    let Some(mut driven) = Driven::with("timeline-heard", |folder| {
        fs::write(folder.join("figure.glb"), Plain::Figure.as_glb()).expect("a model");
        fs::write(folder.join("bell.wav"), a_wave(SECONDS_OF_THE_BELL)).expect("a bell");
        fs::write(folder.join("scene.toml"), &scene).expect("a scene");
    }) else {
        return;
    };

    driven.stage.wait_for_what_is_coming();
    driven.editor.brings_up(Some(Pane::Timeline));
    driven.editor.choose("arrival").expect("it is there");
    driven.goes_on(3);

    let written = driven.document().scene().clone();
    let bell: BTreeSet<Id> = [id("bell")].into();

    assert!(driven.hears(5).is_empty());

    driven.scrubs(3.0);

    assert!(
        driven.hears(1).is_empty(),
        "it has only come to stand there"
    );

    driven.stage.wait_for_what_is_coming();

    driven.scrubs(4.0);

    assert_eq!(driven.hears(2), bell);
    assert!(driven.hears(20).is_empty());

    driven.click_on(PLAYS);

    assert_eq!(driven.hears(10), bell);

    driven.click_on(PAUSES);

    assert!(driven.hears(3).is_empty());

    driven.scrubs(1.0);

    assert!(driven.hears(2).is_empty());

    driven.scrubs(3.0);
    driven.click_on(PLAYS);

    assert_eq!(driven.hears(10), bell);

    driven.press(Key::F5);

    assert!(driven.hears(3).is_empty());

    driven.press(Key::F5);

    assert!(driven.hears(3).is_empty());
    assert_eq!(driven.document().scene(), &written);
}

#[test]
fn a_dolly_is_drawn_in_the_view_and_its_points_are_dragged_there() {
    let Some(mut driven) = Driven::with_an_arrival("timeline-dolly") else {
        return;
    };

    let point = driven.document().standing(&id("sweep-2")).at;

    driven.view.position.z = 12.0;
    driven.goes_on(1);
    driven.click(driven.shown(point));

    assert_eq!(driven.editor.bench.foremost, Some(id("sweep-2")));

    let led = driven.stage.led_by(&id("sweep")).expect("a dolly");

    assert_eq!(led.points.len(), 2);
    assert!(led.along.len() > 2);

    let dragged = driven.shown(point + glam::DVec3::X * 0.5);

    driven.drag(dragged, dragged + vec2(60.0, 0.0));
    driven.goes_on(1);

    let led_then = driven.stage.led_by(&id("sweep")).expect("a dolly");

    assert!(led_then.points[1].1.x > led.points[1].1.x + 0.1);
    assert_eq!(driven.document().can_undo(), Some("move"));
}

#[test]
fn nothing_said_on_the_timeline_is_cut_short_sideways_in_any_window_at_any_scale() {
    let Some(mut driven) = Driven::with_an_arrival("timeline-cut-short") else {
        return;
    };

    driven.scrubs(3.0);

    for chosen in ["arrival", "says", "dims", "sweep-1"] {
        driven.editor.choose(chosen).expect("it is there");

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

#[test]
fn a_game_takes_the_view_and_the_moment_and_gives_the_view_back() {
    let Some(mut driven) = Driven::with_an_arrival("timeline-game") else {
        return;
    };

    let stood = driven.view;

    driven.scrubs(2.0);
    driven.press(Key::F5);
    driven.goes_on(3);

    assert_eq!(driven.stands_at(), None);
    assert!(driven.editor.bench.plays);

    driven.press(Key::F5);
    driven.goes_on(3);

    assert_eq!(driven.view, stood);
}

#[test]
fn a_cue_is_drawn_as_long_as_its_sound_and_what_it_says_is_shown_at_the_moment() {
    let scene = format!("{ARRIVES}{A_VOICE_THAT_SPEAKS}");
    let Some(mut driven) = Driven::with("timeline-speaks", |folder| {
        fs::write(folder.join("figure.glb"), Plain::Figure.as_glb()).expect("a model");
        fs::write(folder.join("voice.wav"), a_wave(2)).expect("a voice");
        fs::write(folder.join("voice.vtt"), WHAT_THE_VOICE_SAYS).expect("subtitles");
        fs::write(folder.join("scene.toml"), &scene).expect("a scene");
    }) else {
        return;
    };

    driven.stage.wait_for_what_is_coming();
    driven.editor.brings_up(Some(Pane::Timeline));
    driven.editor.choose("arrival").expect("it is there");
    driven.goes_on(3);
    driven.goes_on_until(|driven| !driven.editor.panels.timeline.is_reading());

    let spoken = driven.editor.panels.timeline.bar(&id("speaks"));

    assert_eq!(spoken, Some([6.0, 8.0]));

    let said = |driven: &mut Driven, seconds: f32| {
        driven.scrubs(seconds);
        driven.stage.wait_for_what_is_coming();

        let view = driven.view;

        driven
            .stage
            .lays_its_interface(
                Area::whole(Size {
                    width: 800,
                    height: 600,
                }),
                &view,
            )
            .expect("it is laid out");
        driven
            .stage
            .subtitles_shown()
            .into_iter()
            .map(|(says, _)| says)
            .collect::<Vec<String>>()
    };

    assert_eq!(said(&mut driven, 7.0), ["Come nearer"]);
    assert!(said(&mut driven, 6.2).is_empty());
    assert!(said(&mut driven, 7.8).is_empty());
    assert_eq!(said(&mut driven, 2.0), ["There it is."]);
}

#[test]
fn a_place_typed_in_the_inspector_at_a_moment_is_a_key_and_the_scene_keeps_what_it_says() {
    let scene = format!("{ARRIVES}{A_BOX_THAT_SLIDES}");
    let Some(mut driven) = Driven::with_a_timeline("timeline-typed-place", &scene, "box") else {
        return;
    };

    driven.scrubs(4.0);

    let written = driven.document().scene().entities[&id("box")].clone();
    let before = driven.document().scene().clone();
    let stands = |driven: &Driven| driven.stage.standing_of(&id("box")).expect("a box").at;

    assert!((stands(&driven).x - 1.0).abs() < 1e-3);

    driven.writes_the_first_number_of("Position", "3");

    let keys = Keys::read(&driven.laid::<Lane>("slides").keys).expect("keys");

    assert_eq!(keys.count(), 3);
    assert_eq!(keys.at(4.0), Some(Keyed::Three([3.0, 1.0, 0.0])));
    assert_eq!(driven.document().scene().entities[&id("box")], written);
    assert!((stands(&driven).x - 3.0).abs() < 1e-3);
    assert_eq!(driven.editor.bench.foremost, Some(id("box")));

    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.document().scene(), &before);

    driven.click_on("at set by slides");
    driven.goes_on(1);

    assert_eq!(driven.editor.bench.foremost, Some(id("slides")));

    driven.editor.choose("box").expect("it is there");
    driven.click_on(STANDS_AT_THE_MOMENT);
    driven.goes_on(2);
    driven.writes_the_first_number_of("Position", "3");

    let place = driven.laid::<laurus_scene::Place>("box");

    assert_eq!(place.at, [3.0, 1.0, 0.0]);
    assert_eq!(
        driven.document().scene().entities[&id("slides")],
        before.entities[&id("slides")]
    );
}

#[test]
fn what_is_laid_on_a_timeline_is_said_gone_through_moved_and_trimmed_by_keys() {
    let Some(mut driven) = Driven::with_an_arrival("timeline-by-keys") else {
        return;
    };
    let foremost = |driven: &Driven| driven.editor.bench.foremost.clone();

    driven.asks_of("Tracks of the cutscene", Action::Focus);
    driven.press(Key::ArrowRight);

    assert_eq!(foremost(&driven), Some(id("wide")));
    assert!(
        driven.stands_on().ends_with("wide 0.00 s to 4.00 s"),
        "{}",
        driven.stands_on()
    );

    driven.press(Key::ArrowRight);

    assert_eq!(foremost(&driven), Some(id("led")));

    driven.press_with_control(Key::ArrowRight);
    driven.press_with_control(Key::ArrowRight);

    assert_eq!(driven.laid::<Shot>("led").begins, 4.2);

    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.laid::<Shot>("led").begins, 4.1);

    driven.asks_of("Lines: ", Action::Click);

    assert_eq!(foremost(&driven), Some(id("says")));

    driven.press_with(CONTROL_AND_SHIFT, Key::ArrowLeft);

    assert_eq!(driven.laid::<Line>("says").lasts, 2.9);

    driven.press(Key::Enter);

    assert_eq!(driven.stands_at(), Some(1.0));

    driven.stops_only_at_what_has_a_name("a timeline");
}

#[test]
fn keys_of_a_lane_are_gone_through_and_moved_by_keys_and_so_is_the_playhead() {
    let Some(mut driven) = Driven::with_an_arrival("lane-by-keys") else {
        return;
    };
    let chosen = |driven: &Driven| driven.editor.bench.key.clone();
    let lane = id("dims");

    driven.asks_of(&format!("{LANE}: 800"), Action::Click);

    assert_eq!(chosen(&driven), Some(KeyOfALane::new(&lane, 0.0)));

    driven.press(Key::ArrowRight);

    assert_eq!(chosen(&driven), Some(KeyOfALane::new(&lane, 8.0)));

    driven.press_with_control(Key::ArrowLeft);

    assert_eq!(chosen(&driven), Some(KeyOfALane::new(&lane, 7.9)));
    assert!(
        driven.stands_on().contains("100 at 7.90 s"),
        "{}",
        driven.stands_on()
    );

    driven.asks_of(RULER, Action::Focus);
    driven.press(Key::Home);
    driven.press(Key::PageDown);
    driven.press(Key::ArrowRight);

    assert_eq!(driven.stands_at(), Some(1.1));

    driven.press(Key::End);

    assert_eq!(driven.stands_at(), Some(10.0));

    driven.press_with_control(Key::ArrowLeft);

    assert_eq!(driven.laid::<Cutscene>("arrival").lasts, 9.9);

    driven.press(Key::Home);
    driven.press(Key::Space);

    assert!(driven.finds(PAUSES).is_some());
}

#[test]
fn a_menu_asked_for_by_a_key_on_a_timeline_is_that_of_the_bar_stood_on() {
    let Some(mut driven) = Driven::with_an_arrival("timeline-menu") else {
        return;
    };

    driven.asks_of("Lines: ", Action::Click);
    driven.press(Key::ContextMenu);
    driven.goes_on(2);

    assert!(driven.finds("Duplicate").is_some(), "{:?}", driven.said());
}

#[test]
fn a_lane_shown_as_curves_is_bent_smoothed_and_keyed_each_in_one_step() {
    let Some(mut driven) = Driven::with_an_arrival("lane-curves") else {
        return;
    };

    driven.click_on(LANE);
    driven.click_on(CURVES_VIEW);
    driven.goes_on(2);

    assert!(driven.editor.panels.timeline.shows_curves());
    assert!(driven.finds(CURVES_OF_THE_VALUES).is_some());

    driven.asks_of("Value at 0.00 s", Action::Click);
    driven.press(Key::ArrowRight);
    driven.press_with_control(Key::ArrowLeft);

    assert_eq!(driven.laid::<Lane>("dims").keys, "0 800\n7.9 100\n");
    assert_eq!(driven.document().can_undo(), Some("move a key"));

    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.laid::<Lane>("dims").keys, "0 800\n8 100\n");

    driven.asks_of("Value at 0.00 s", Action::Click);
    driven.press_with(SHIFT, Key::ArrowRight);
    driven.press_with_control(Key::ArrowUp);

    assert!(driven.laid::<Lane>("dims").keys.contains("bend"));

    driven.press_with_control(Key::KeyZ);
    driven.click_on(SMOOTHS);
    driven.goes_on(1);

    assert_eq!(driven.document().can_undo(), Some("smooth a key"));
}

#[test]
fn text_in_a_lane_is_not_drawn_as_curves_and_the_rows_are_offered() {
    let scene = format!(
        "{ARRIVES}\n[entities.names]\nparent = \"arrival\"\nlane = {{ of = \"lamp\", sets = \
         \"hidden.is_hidden\", keys = \"0 true\\n8 false\" }}\n"
    );
    let Some(mut driven) = Driven::with_a_timeline("lane-without-curves", &scene, "arrival") else {
        return;
    };

    driven.click_on("lamp hidden.is_hidden");
    driven.click_on(CURVES_VIEW);
    driven.goes_on(2);

    assert!(
        driven.finds(HOLDS_NO_CURVE).is_some(),
        "{:?}",
        driven.said()
    );

    driven.click_on(SHOWS_THE_ROWS);
    driven.goes_on(2);

    assert!(!driven.editor.panels.timeline.shows_curves());
}
