use std::{fs, path::PathBuf};

use egui::{Pos2, Rect, accesskit::Action, pos2, vec2};
use laurus_platform::{Button, Key, Press, Size};
use laurus_render::Emitter;
use laurus_scene::{
    Effect, EffectFile, Written,
    effect::Flow,
    nodes::{Node, Nodes, Said, Sort},
};

use super::{
    CONTROL, Driven,
    aloud::{labels, one_that_starts},
    button, id,
    looks::WINDOWS,
    moved,
};
use crate::{
    bench::Ask,
    dragging::Refused,
    panels::{
        inspector::OPENS_THE_EFFECT,
        nodes::{
            self,
            playing::{BEGINS_AGAIN, ITS_TIME, PAUSES, PLAYS},
            stops::CURVE,
        },
    },
};

const PUFFS: &str = "effects/puffs.toml";
const SHOW: &str = "effects/show.toml";
const SAID_OF_PUFFS: &str = r#"laurus = "effect"
version = 1

[nodes.puffs]
is = "emitter"
lies = [496, 0]
births = "goes"
life = 1
look = "looks"

[nodes.goes]
is = "births"
lies = [248, 0]
a_second = 0
burst = 40

[nodes.looks]
is = "looks"
lies = [248, 160]
size = "grows"
colour = "cools"

[nodes.grows]
is = "life-curve"
lies = [0, 0]
stops = [[0, 0.1], [0.5, 0.4], [1, 0]]

[nodes.cools]
is = "life-colours"
lies = [0, 160]
stops = [[0, 1, 0.6, 0.2], [1, 0.2, 0.2, 0.2]]
"#;
const SAID_OF_SHOW: &str = r#"laurus = "effect"
version = 1

[nodes.smoke]
is = "effect"
file = "effects/puffs.toml"
"#;
const A_CHIMNEY: &str = r#"laurus = "scene"
version = 1

[entities.chimney]
effect.file = "effects/puffs.toml"

[entities.view]
place.at = [0.0, 1.0, 6.0]
view = {}
"#;
const A_PUFF: &str = r#"laurus = "scene"
version = 1

[entities.puff]
effect.file = "effects/puffs.toml"
"#;

impl Driven {
    fn with_puffs(named: &str) -> Option<Self> {
        let mut driven = Self::in_a_project(named)?;

        let scene = driven.at_home("scenes/scene.toml");

        for folder in ["effects", "smoke", "prefabs"] {
            fs::create_dir_all(driven.at_home(folder)).expect("a folder");
        }

        for (file, says) in [(PUFFS, SAID_OF_PUFFS), (SHOW, SAID_OF_SHOW)] {
            fs::write(driven.at_home(file), says).expect("an effect");
        }

        fs::write(&scene, A_CHIMNEY).expect("a scene");
        driven.opens(&scene);
        driven.stage.wait_for_what_is_coming();
        driven.editor.bench.files.look_again();
        driven.until("the effects among the files", |driven| {
            [PUFFS, SHOW].iter().all(|file| driven.is_listed(file))
        });

        Some(driven)
    }

    fn with_puffs_open(named: &str) -> Option<Self> {
        let mut driven = Self::with_puffs(named)?;

        driven.opens_the_effect(PUFFS);

        Some(driven)
    }

    fn at_home(&self, file: &str) -> PathBuf {
        self.folder.join("game").join(file)
    }

    fn is_listed(&self, file: &str) -> bool {
        let mut all = self.editor.bench.files.all();

        all.any(|found| found.file == file)
    }

    fn opens_the_effect(&mut self, file: &str) {
        self.editor.bench.asks.push(Ask::OpenNodes(file.to_owned()));

        for _ in 0..4 {
            self.frame(&[]);
        }

        assert!(self.editor.panels.nodes.is_shown);
        assert_eq!(self.editor.bench.noding.open.as_deref(), Some(file));
    }

    fn effect(&self, file: &str) -> &Nodes {
        self.document().effect(file).expect("an effect").nodes()
    }

    fn of_puffs(&self, word: &str) -> &Node {
        self.effect(PUFFS)
            .get(&id(word))
            .unwrap_or_else(|| panic!("{word} is not there"))
    }

    fn stops_of(&self, word: &str) -> Vec<[f64; 4]> {
        self.of_puffs(word).stops()
    }

    fn on_disk(&self, file: &str) -> EffectFile {
        let text = fs::read_to_string(self.at_home(file)).expect("a file");

        EffectFile::read(&text).expect("an effect")
    }

    fn told_as(&mut self, file: &str) -> Vec<Flow> {
        self.editor
            .bench
            .effect_known(file)
            .expect("it is known")
            .flows
            .clone()
            .expect("it is right")
    }

    fn in_the_air(&self) -> u32 {
        self.editor
            .panels
            .nodes
            .playing
            .alone()
            .emitters(|_, _| None)
            .iter()
            .map(Emitter::count)
            .sum()
    }

    fn where_is(&mut self, starts: &str) -> Rect {
        let told = self.reads();
        let (_, node) = one_that_starts(&told, starts);
        let bounds = node.bounds().expect("bounds");

        Rect::from_min_max(
            pos2(bounds.x0 as f32, bounds.y0 as f32),
            pos2(bounds.x1 as f32, bounds.y1 as f32),
        )
    }

    fn chooses_the_node(&mut self, word: &str) {
        self.editor.bench.noding.chooses(&id(word), false);
        self.frame(&[]);
        self.frame(&[]);
    }

    fn is_wrong_at(&mut self, word: &str) -> Option<String> {
        let told = self.reads();
        let (_, node) = one_that_starts(&told, &format!("{word}, "));

        node.label()
            .and_then(|said| said.split_once("wrong: "))
            .map(|(_, why)| why.to_owned())
    }

    fn takes_back(&mut self) {
        self.press_with_control(Key::KeyZ);
    }

    fn presses_right(&mut self, at: Pos2) {
        self.frame(&[moved(at)]);
        self.frame(&[button(Button::Right, Press::Pressed)]);
        self.frame(&[button(Button::Right, Press::Released)]);
        self.frame(&[]);
    }
}

#[test]
fn an_effect_made_from_nothing_plays_is_changed_on_the_canvas_and_read_back_as_it_was_left() {
    let Some(mut driven) = Driven::with_puffs("effect-made") else {
        return;
    };

    driven.editor.bench.makes_an_effect(Some("smoke"));

    for _ in 0..30 {
        driven.frame(&[]);
    }

    let made = "smoke/effect.toml";

    assert_eq!(driven.editor.bench.noding.open.as_deref(), Some(made));
    assert!(driven.at_home(made).is_file());
    assert!(driven.in_the_air() > 0, "it plays by itself");

    let begun = driven.effect(made).clone();
    let canvas = driven.where_is("Nodes of the effect");

    driven.click(canvas.right_bottom() - vec2(24.0, 24.0));
    driven.frame(&[]);

    assert!(driven.editor.bench.noding.is_worked_in);

    driven.press(Key::Space);
    driven.frame(&[]);
    driven.types("chance");
    driven.press(Key::Enter);
    driven.frame(&[]);
    driven.frame(&[]);

    let added = driven.editor.bench.noding.foremost.clone().expect("a node");

    assert_eq!(driven.effect(made).count(), begun.count() + 1);
    assert_eq!(driven.document().can_undo(), Some("add a node"));

    driven.takes_back();

    assert_eq!(driven.effect(made), &begun);

    driven.press_with_control(Key::KeyY);

    assert!(driven.effect(made).get(&added).is_some());
    assert_ne!(driven.on_disk(made).nodes(), driven.effect(made));

    driven.press_with_control(Key::KeyS);
    driven.until("it is saved", |driven| !driven.document().is_unsaved());

    assert_eq!(driven.on_disk(made).nodes(), driven.effect(made));
    assert_eq!(driven.told_as(made).len(), 1);
}

#[test]
fn only_what_means_something_in_an_effect_is_offered_among_its_nodes() {
    let Some(mut driven) = Driven::with_puffs_open("effect-offered") else {
        return;
    };

    driven.asks_of(nodes::ADDS_A_NODE, Action::Click);

    let told = driven.reads();

    one_that_starts(&told, "Emitter, ");
    driven.types("surface");

    let told = driven.reads();
    let offers_a_surface = labels(&told)
        .iter()
        .any(|said| said.starts_with("Surface, "));

    assert!(!offers_a_surface);
}

#[test]
fn a_fault_of_an_effect_is_told_at_its_node_and_goes_once_it_is_mended() {
    let Some(mut driven) = Driven::with_puffs_open("effect-faults") else {
        return;
    };

    assert_eq!(driven.is_wrong_at("goes"), None);

    let before = driven.told_as(PUFFS);

    driven.editor.bench.joins_nodes(
        (id("grows"), "value".to_owned()),
        (&id("goes"), Some("a_second")),
    );
    driven.frame(&[]);

    let why = driven.is_wrong_at("goes").expect("it is wrong");

    assert!(why.contains("a_second"), "{why}");
    assert_eq!(driven.is_wrong_at("looks"), None);
    assert!(
        !driven.editor.panels.nodes.playing.alone().is_nothing(),
        "what played before plays on"
    );

    driven.takes_back();

    assert_eq!(driven.is_wrong_at("goes"), None);
    assert_eq!(driven.told_as(PUFFS), before);
}

#[test]
fn an_effect_within_itself_is_told_where_it_is_named() {
    let Some(mut driven) = Driven::with_puffs_open("effect-within-itself") else {
        return;
    };

    driven
        .editor
        .bench
        .adds_a_node(Sort::Effect, [0.0; 2], None);

    let named = driven.editor.bench.noding.foremost.clone().expect("a node");

    driven
        .editor
        .bench
        .has_a_node_say(&named, "file", Some(SHOW.into()), None);
    driven.frame(&[]);

    let why = driven.is_wrong_at(named.as_str()).expect("it is wrong");

    assert!(why.contains("itself"), "{why}");

    driven.takes_back();
    driven.takes_back();

    assert_eq!(driven.told_as(PUFFS).len(), 1);
}

#[test]
fn a_point_of_a_curve_dragged_changes_what_plays_in_one_deed() {
    let Some(mut driven) = Driven::with_puffs_open("effect-curve-dragged") else {
        return;
    };

    driven.chooses_the_node("grows");

    let before = driven.stops_of("grows");
    let told = driven.told_as(PUFFS);
    let stop = driven.where_is("Stop 2 at 0.5").center();

    driven.drag(stop, stop + vec2(20.0, 25.0));
    driven.frame(&[]);

    let after = driven.stops_of("grows");

    assert!(after[1][0] > before[1][0], "{after:?}");
    assert!(after[1][1] < before[1][1], "{after:?}");
    assert_eq!([after[0], after[2]], [before[0], before[2]]);
    assert_ne!(driven.told_as(PUFFS), told);
    assert_eq!(driven.document().can_undo(), Some("change a node"));

    driven.takes_back();

    assert_eq!(driven.stops_of("grows"), before);
    assert_eq!(driven.told_as(PUFFS), told);
    assert_eq!(driven.document().can_undo(), None);
}

#[test]
fn the_points_of_a_curve_are_added_moved_and_removed_by_keys_each_in_a_deed() {
    let Some(mut driven) = Driven::with_puffs_open("effect-curve-keys") else {
        return;
    };

    driven.chooses_the_node("grows");
    driven.asks_of("Stop 2 at", Action::Click);

    assert_eq!(driven.stands_on(), "Stop 2 at 0.5, as high as 0.4");

    driven.press(Key::ArrowRight);

    assert_eq!(driven.stands_on(), "Stop 3 at 1, as high as 0");

    driven.press(Key::ArrowLeft);
    driven.press(Key::Enter);
    driven.frame(&[]);

    assert_eq!(driven.stops_of("grows").len(), 4);
    assert_eq!(driven.stands_on(), "Stop 3 at 0.75, as high as 0.2");

    driven.press_with(CONTROL, Key::ArrowLeft);
    driven.press_with(CONTROL, Key::ArrowUp);

    let [at, high, ..] = driven.stops_of("grows")[2];

    assert!(at < 0.75 && high > 0.2, "{at} {high}");

    driven.press(Key::Delete);
    driven.frame(&[]);

    assert_eq!(driven.stops_of("grows").len(), 3);
    assert!(
        driven.effect(PUFFS).get(&id("grows")).is_some(),
        "the node itself stays"
    );

    for left in [4, 4, 4, 3] {
        driven.takes_back();

        assert_eq!(driven.stops_of("grows").len(), left);
    }

    assert_eq!(driven.document().can_undo(), None);
}

#[test]
fn a_point_is_added_where_the_strip_is_pressed_twice_and_removed_from_its_menu() {
    let Some(mut driven) = Driven::with_puffs_open("effect-colours") else {
        return;
    };

    driven.chooses_the_node("cools");

    let strip = driven.where_is(nodes::stops::COLOURS);

    driven.double_click(strip.center() - vec2(0.0, 8.0));

    let stops = driven.stops_of("cools");

    assert_eq!(stops.len(), 3);
    assert!((stops[1][0] - 0.5).abs() < 0.02, "{stops:?}");
    assert!((stops[1][1] - 0.6).abs() < 0.05, "{stops:?}");

    let added = driven.where_is("Stop 2 at").center();

    driven.presses_right(added);
    driven.click_on("Remove");

    assert_eq!(driven.stops_of("cools").len(), 2);

    driven.chooses_the_node("grows");
    driven.where_is(CURVE);
}

#[test]
fn what_plays_is_held_begun_again_and_stood_anywhere_in_its_time_without_a_pointer() {
    let Some(mut driven) = Driven::with_puffs_open("effect-plays") else {
        return;
    };

    for _ in 0..10 {
        driven.frame(&[]);
    }

    assert_eq!(driven.in_the_air(), 40);

    driven.asks_of(PAUSES, Action::Click);

    let held = driven.editor.panels.nodes.playing.alone().seconds();

    for _ in 0..10 {
        driven.frame(&[]);
    }

    let alone = driven.editor.panels.nodes.playing.alone();

    assert!(alone.is_paused());
    assert_eq!(alone.seconds(), held);

    driven.asks_of(BEGINS_AGAIN, Action::Click);

    assert_eq!(driven.editor.panels.nodes.playing.alone().seconds(), 0.0);
    assert_eq!(driven.in_the_air(), 0);

    let bar = driven.where_is(ITS_TIME);

    driven.click(bar.center());

    let alone = driven.editor.panels.nodes.playing.alone();
    let half = alone.is_told_for() * 0.5;

    assert!((alone.seconds() - half).abs() < 0.1, "{}", alone.seconds());
    assert_eq!(driven.in_the_air(), 40);

    driven.asks_of(PLAYS, Action::Click);
    driven.frame(&[]);

    assert!(!driven.editor.panels.nodes.playing.alone().is_paused());
}

#[test]
fn what_plays_is_turned_and_drawn_near_by_the_pointer_and_by_keys() {
    let Some(mut driven) = Driven::with_puffs_open("effect-turned") else {
        return;
    };
    let seen = |driven: &Driven| {
        let (_, seen) = driven
            .editor
            .panels
            .nodes
            .playing
            .what_is_seen()
            .expect("it is seen");

        seen
    };

    let shown = driven.where_is("puffs, as it plays");
    let before = seen(&driven);

    driven.drag(shown.center(), shown.center() + vec2(60.0, 0.0));
    driven.frame(&[]);

    let turned = seen(&driven);

    assert!(turned.toward.angle_between(before.toward) > 0.3);

    driven.press(Key::ArrowLeft);

    let by_keys = seen(&driven);

    assert!(by_keys.toward.angle_between(turned.toward) > 0.05);

    driven.press(Key::Minus);
    driven.frame(&[]);

    assert!(seen(&driven).from.length() > by_keys.from.length());

    driven.press(Key::Home);
    driven.frame(&[]);

    assert!((seen(&driven).from.length() - by_keys.from.length()).abs() < 1e-3);

    driven.press(Key::Enter);

    assert!(driven.editor.panels.nodes.playing.alone().is_paused());
}

#[test]
fn an_effect_changed_on_the_disk_is_taken_up_node_by_node_beside_what_is_not_saved() {
    let Some(mut driven) = Driven::with_puffs_open("effect-elsewhere") else {
        return;
    };

    driven
        .editor
        .bench
        .has_a_node_say(&id("goes"), "burst", Some(Said::from(12.0)), None);

    let theirs = SAID_OF_PUFFS
        .replace("[1, 0]]", "[1, 0.3]]")
        .replace("burst = 40", "burst = 40\nseed = 9");

    fs::write(driven.at_home(PUFFS), &theirs).expect("an effect");
    driven.until("the file is taken in", |driven| {
        driven.stops_of("grows")[2][1] == 0.3
    });
    driven.frame(&[]);

    assert_eq!(driven.of_puffs("goes").number("burst"), 12.0);
    assert_eq!(driven.told_as(PUFFS).len(), 1);
    assert!(driven.document().is_unsaved());

    driven.press_with_control(Key::KeyS);
    driven.until("it is saved", |driven| !driven.document().is_unsaved());

    let written = driven.on_disk(PUFFS);
    let goes = written.nodes().get(&id("goes")).expect("a node");

    assert_eq!(goes.number("burst"), 12.0);
    assert_eq!(written.nodes(), driven.effect(PUFFS));
}

#[test]
fn an_effect_moved_is_named_where_it_went_by_the_scene_and_other_effects_and_stays_where_a_prefab_would_lose_it()
 {
    let Some(mut driven) = Driven::with_puffs_open("effect-moved") else {
        return;
    };

    fs::write(driven.at_home("prefabs/puff.toml"), A_PUFF).expect("a prefab");
    fs::write(driven.at_home("smoke/hiss.ogg"), []).expect("a file");
    driven.editor.bench.files.look_again();
    driven.until("all are listed", |driven| {
        driven.is_listed("prefabs/puff.toml") && driven.is_listed("smoke/hiss.ogg")
    });

    let refused = driven.editor.bench.would_move(PUFFS, Some("smoke"));

    assert!(matches!(refused, Err(Refused::NamedBy(by)) if by == "prefabs/puff.toml"));

    fs::remove_file(driven.at_home("prefabs/puff.toml")).expect("it is gone");
    driven.editor.bench.files.look_again();
    driven.until("it is listed no more", |driven| {
        !driven.is_listed("prefabs/puff.toml")
    });

    let moving = driven
        .editor
        .bench
        .would_move(PUFFS, Some("smoke"))
        .expect("it may move");

    driven.editor.bench.moves(&moving);

    for _ in 0..3 {
        driven.frame(&[]);
    }

    let went = "smoke/puffs.toml";
    let names = |scene: &Written| scene.part::<Effect>().map(|effect| effect.file);

    assert!(driven.at_home(went).is_file());
    assert_eq!(driven.editor.bench.noding.open.as_deref(), Some(went));
    assert_eq!(
        names(&driven.document().scene().entities[&id("chimney")]).as_deref(),
        Some(went)
    );

    driven.press_with_control(Key::KeyS);
    driven.until("it is saved", |driven| !driven.document().is_unsaved());

    let show = driven.on_disk(SHOW);
    let smoke = show.nodes().get(&id("smoke")).expect("a node");

    assert_eq!(smoke.text("file"), went);

    driven.opens_the_effect(SHOW);

    assert_eq!(driven.told_as(SHOW).len(), 1);
}

#[test]
fn an_effect_named_by_another_is_followed_as_it_is_changed_before_either_is_saved() {
    let Some(mut driven) = Driven::with_puffs_open("effect-named") else {
        return;
    };

    driven.opens_the_effect(SHOW);

    let before = driven.told_as(SHOW);

    driven.opens_the_effect(PUFFS);
    driven
        .editor
        .bench
        .has_a_node_say(&id("goes"), "burst", Some(Said::from(12.0)), None);
    driven.opens_the_effect(SHOW);

    let after = driven.told_as(SHOW);

    assert_eq!([before.len(), after.len()], [1, 1]);
    assert_ne!(before, after);
}

#[test]
fn an_effect_is_begun_and_opened_among_the_files_and_opened_from_what_wears_it() {
    let Some(mut driven) = Driven::with_puffs("effect-files") else {
        return;
    };

    driven.shows_only("Effects");
    driven.opens_among_the_files("effects");
    driven.until("it is among the tiles", |driven| {
        driven.finds("puffs.toml").is_some()
    });
    driven.opens_among_the_files("puffs.toml");
    driven.frame(&[]);

    assert_eq!(driven.editor.bench.noding.open.as_deref(), Some(PUFFS));
    assert!(driven.editor.panels.nodes.is_shown);
    assert_eq!(driven.document().scene().entities.len(), 2);

    let file = driven.finds("puffs.toml").expect("a tile");

    driven.presses_right(file);

    let beside = driven.finds("Open");

    assert!(beside.is_some(), "{:?}", driven.said());

    driven.press(Key::Escape);
    driven.editor.bench.noding.open = None;
    driven.editor.choose("chimney").expect("it is there");
    driven.frame(&[]);
    driven.frame(&[]);
    driven.click_on(OPENS_THE_EFFECT);
    driven.frame(&[]);

    assert_eq!(driven.editor.bench.noding.open.as_deref(), Some(PUFFS));
}

#[test]
fn every_stop_of_the_nodes_of_an_effect_has_a_name() {
    let Some(mut driven) = Driven::with_puffs_open("effect-stops") else {
        return;
    };

    for word in ["grows", "cools", "looks"] {
        driven.chooses_the_node(word);
        driven.stops_only_at_what_has_a_name("the nodes of an effect");
    }
}

#[test]
fn an_effect_is_drawn_in_every_window_with_nothing_cut_short() {
    let Some(mut driven) = Driven::with_puffs_open("effect-windows") else {
        return;
    };

    for word in ["grows", "cools", "puffs"] {
        driven.editor.bench.noding.chooses(&id(word), false);

        for (size, scale) in WINDOWS {
            for _ in 0..3 {
                driven.frame_at(&[], size, scale);
            }

            let cut_short = &driven.editor.face.cut_short;

            assert!(driven.editor.panels.nodes.is_shown);
            assert!(
                cut_short.is_empty(),
                "{cut_short:?} at {size:?} times {scale}, {word}"
            );
        }
    }
}

#[test]
fn what_plays_has_the_shape_of_the_room_it_is_given_and_nothing_is_drawn_once_the_pane_is_left() {
    let Some(mut driven) = Driven::with_puffs_open("effect-room") else {
        return;
    };

    let room = driven.where_is("puffs, as it plays");
    let playing = &driven.editor.panels.nodes.playing;
    let (_, seen) = playing.what_is_seen().expect("it is seen");
    let Size { width, height } = seen.size;

    assert!((width as f32 - room.width()).abs() <= 1.0);
    assert!((height as f32 - room.height()).abs() <= 1.0);

    driven.brings_up(crate::dock::Pane::View);

    assert!(driven.editor.panels.nodes.playing.what_is_seen().is_none());
}
