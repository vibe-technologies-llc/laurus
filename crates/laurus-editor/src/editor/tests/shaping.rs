use std::{
    fs, io,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::sleep,
    time::{Duration, Instant},
};

use egui::{Pos2, accesskit::Action, pos2};
use glam::DVec3;
use laurus_asset::{Ground, Heights, MOST_LAID_OVER, Pack, write_whole};
use laurus_platform::{Button, Event, Key, Modifiers, Pen, PenEnd, Press, Scroll};
use laurus_runtime::MANIFEST;
use laurus_scene::{Ground as Cover, Strewn, Terrain};

use super::{
    A_PROJECT, Answer, CONTROL, Dialog, Driven, FRAME, button, id, key_event, moved, started_again,
};
use crate::{
    handles::Tool,
    shaping::{ByPressing, Cannot, Sculpt, land_of, readied},
};

const SAMPLES: u32 = 129;
const COMES_WITHIN: Duration = Duration::from_secs(20);
const HILLS: &str = "land/hills.png";
const RIGHT: &str = "land/right.png";
const SNOW: &str = "land/hills-snow.png";
const PIERCED: &str = "land/hills-holes.png";

const LAND: &str = "laurus = \"scene\"
version = 1

[entities.hills]
terrain = { heights = \"land/hills.png\", across = 64.0, rises = 20.0 }

[entities.rock]
parent = \"hills\"
ground = {}

[entities.snow]
parent = \"hills\"
ground = { over = 1 }

[entities.grass]
parent = \"hills\"
strewn = { model = \"grass.glb\" }

[entities.lamp]
place.at = [20.0, 25.0, 0.0]
lamp = {}

[entities.view]
place = { at = [0.0, 45.0, 30.0], pitch = -50.0 }
view = {}
";

const TWO_LANDS: &str = "laurus = \"scene\"
version = 1

[entities.hills]
terrain = { heights = \"land/hills.png\", across = 64.0, rises = 20.0 }

[entities.right]
place.at = [64.0, 0.0, 0.0]
terrain = { heights = \"land/right.png\", across = 64.0, rises = 20.0 }

[entities.view]
place = { at = [32.0, 45.0, 30.0], pitch = -50.0 }
view = {}
";

const TWO_COVERED_LANDS: &str = "laurus = \"scene\"
version = 1

[entities.hills]
terrain = { heights = \"land/hills.png\", across = 64.0, rises = 20.0 }

[entities.rock]
parent = \"hills\"
ground = {}

[entities.snow]
parent = \"hills\"
ground = { over = 1, tint = [0.9, 0.9, 1.0] }

[entities.grass]
parent = \"hills\"
strewn = { model = \"grass.glb\" }

[entities.right]
place.at = [64.0, 0.0, 0.0]
terrain = { heights = \"land/right.png\", across = 64.0, rises = 20.0 }

[entities.right-rock]
parent = \"right\"
ground = {}

[entities.right-snow]
parent = \"right\"
ground = { over = 1, tint = [0.9, 0.9, 1.0] }

[entities.right-grass]
parent = \"right\"
strewn = { model = \"grass.glb\" }

[entities.view]
place = { at = [32.0, 45.0, 30.0], pitch = -50.0 }
view = {}
";

const PACK_MANIFEST: &str = "laurus = \"pack\"
version = 1

name = \"Border pack\"
release = \"1.0.0\"
licence = \"CC0-1.0\"
";

fn waits_to_write(
    open: &Arc<AtomicBool>,
    refuses: bool,
) -> impl Fn(&Path, &Heights) -> laurus_asset::Result<()> + Send + Sync + use<> {
    let open = Arc::clone(open);

    move |path, heights| {
        while !open.load(Ordering::SeqCst) {
            sleep(Duration::from_millis(1));
        }

        if refuses {
            return Err(laurus_asset::Error::Writing {
                path: path.to_owned(),
                source: io::ErrorKind::PermissionDenied.into(),
            });
        }

        write_whole(path, &[&heights.as_png()])
    }
}

fn rolls(x: u32, z: u32) -> f32 {
    0.4 + 0.05 * (x as f32 * 0.1).sin() + 0.05 * (z as f32 * 0.13).cos()
}

fn written_in(folder: &Path) -> Heights {
    Heights::read(&folder.join(HILLS)).expect("a picture")
}

impl Driven {
    fn over_a_terrain(named: &str) -> Option<Self> {
        let mut driven = Self::with(named, |folder| {
            let heights = Heights::made(SAMPLES, SAMPLES, rolls);

            fs::create_dir_all(folder.join("land")).expect("a folder");
            fs::write(folder.join(HILLS), heights.as_png()).expect("a picture");
            fs::write(folder.join("scene.toml"), LAND).expect("a scene");
        })?;

        driven.stage.wait_for_what_is_coming();
        driven.editor.choose("hills").expect("a terrain");
        driven.editor.bench.tool = Tool::Shape;
        driven.editor.bench.shaping.across = 12.0;
        Some(driven)
    }

    fn over_two_terrains_with(named: &str, scene: &str, extra: impl FnOnce(&Path)) -> Option<Self> {
        let mut driven = Self::with(named, |folder| {
            let heights = Heights::made(SAMPLES, SAMPLES, rolls);
            let right = Heights::made(SAMPLES, SAMPLES, |x, z| rolls(x + SAMPLES / 2, z));

            fs::create_dir_all(folder.join("land")).expect("a folder");
            fs::write(folder.join(HILLS), heights.as_png()).expect("a picture");
            fs::write(folder.join(RIGHT), right.as_png()).expect("a picture");
            fs::write(folder.join("scene.toml"), scene).expect("a scene");
            extra(folder);
        })?;

        driven.stage.wait_for_what_is_coming();
        driven.editor.choose("hills").expect("a terrain");
        driven.editor.bench.tool = Tool::Shape;
        driven.editor.bench.shaping.across = 12.0;
        Some(driven)
    }

    fn over_two_terrains(named: &str) -> Option<Self> {
        Self::over_two_terrains_with(named, TWO_LANDS, |_| {})
    }

    fn holes_of(&self, of: &str) -> String {
        self.document().scene().entities[&id(of)]
            .part::<Terrain>()
            .expect("a terrain")
            .holes
    }

    fn holds(&mut self, chosen: &str, sculpt: Sculpt) {
        self.editor.choose(chosen).expect("an entity");
        self.editor.bench.shaping.does = sculpt;
    }

    fn ground(&self) -> Arc<Ground> {
        self.stage.ground_of(&id("hills")).expect("a ground").1
    }

    fn over_the_ground(&self, x: f32, z: f32) -> Pos2 {
        let height = self.ground().height_as_if_whole(x, z).expect("a height");

        self.shown(DVec3::new(f64::from(x), f64::from(height), f64::from(z)))
    }

    fn presses_over(&mut self, x: f32, z: f32) {
        let at = self.over_the_ground(x, z);

        self.frame(&[moved(at)]);
        self.frame(&[button(Button::Left, Press::Pressed)]);
    }

    fn strokes(&mut self, x: f32, z: f32) {
        self.presses_over(x, z);

        for _ in 0..20 {
            self.frame(&[]);
        }

        self.frame(&[button(Button::Left, Press::Released)]);
    }

    fn picture(&self, file: &str) -> Arc<Heights> {
        Arc::clone(
            self.document()
                .picture(file)
                .unwrap_or_else(|| panic!("no picture {file}")),
        )
    }

    fn writes_pictures_with(
        &mut self,
        writer: impl Fn(&Path, &Heights) -> laurus_asset::Result<()> + Send + Sync + 'static,
    ) {
        self.editor
            .bench
            .document
            .as_mut()
            .expect("a document")
            .writes_pictures_with(writer);
    }

    fn saves(&mut self) {
        self.press_with_control(Key::KeyS);
        self.frames_until(|driven| !driven.document().is_saving());
    }

    fn frames_until(&mut self, holds: impl Fn(&Self) -> bool) {
        let began = Instant::now();

        while !holds(self) {
            assert!(began.elapsed() < COMES_WITHIN, "it never came");

            sleep(Duration::from_millis(5));
            self.frame(&[]);
        }
    }

    fn painted(&self, of: &str) -> String {
        let written = &self.document().scene().entities[&id(of)];
        let strewn = written.part::<Strewn>().map(|strewn| strewn.painted);

        written
            .part::<Cover>()
            .map(|cover| cover.painted)
            .or(strewn)
            .expect("a cover")
    }
}

fn at_the_middle_of(heights: &Heights) -> f32 {
    heights.at(SAMPLES / 2, SAMPLES / 2)
}

#[test]
fn a_terrain_is_shaped_while_a_game_plays_and_the_game_is_shown_the_stroke() {
    let Some(mut driven) = Driven::over_a_terrain("shaped-while-playing") else {
        return;
    };
    let before = written_in(&driven.folder);

    driven.press(Key::F5);
    driven.press(Key::Escape);
    driven.frame(&[]);

    let lay = driven.ground().height_at(0.0, 0.0).expect("a height");

    driven.strokes(0.0, 0.0);
    driven.frames_until(|driven| driven.ground().height_at(0.0, 0.0).expect("a height") > lay);

    assert!(driven.editor.bench.plays && !driven.editor.is_in_the_game);
    assert!(at_the_middle_of(&driven.picture(HILLS)) > at_the_middle_of(&before) + 0.005);
    assert_eq!(driven.document().can_undo(), Some("raise"));
}

#[test]
fn a_terrain_is_shaped_seen_undone_saved_and_opened_again_as_it_was_left() {
    let Some(mut driven) = Driven::over_a_terrain("shaped") else {
        return;
    };

    let before = written_in(&driven.folder);

    driven.strokes(0.0, 0.0);

    let shaped = driven.picture(HILLS);

    assert!(at_the_middle_of(&shaped) > at_the_middle_of(&before) + 0.005);
    assert_eq!(shaped.at(2, 2), before.at(2, 2));
    assert_eq!(driven.document().can_undo(), Some("raise"));
    assert!(driven.document().is_unsaved());
    assert_eq!(driven.editor.bench.foremost, Some(id("hills")));
    assert_eq!(written_in(&driven.folder), before);

    driven.frames_until(|driven| Arc::ptr_eq(driven.ground().heights(), &shaped));
    driven.press_with_control(Key::KeyZ);

    assert_eq!(*driven.picture(HILLS), before);
    assert!(!driven.document().is_unsaved());
    assert_eq!(driven.document().can_undo(), None);

    driven.frames_until(|driven| **driven.ground().heights() == before);
    driven.press_with_control(Key::KeyY);
    driven.saves();

    assert!(!driven.document().is_unsaved());
    assert_eq!(written_in(&driven.folder), *shaped);

    for _ in 0..80 {
        sleep(Duration::from_millis(10));
        driven.frame(&[]);
    }

    assert!(!driven.document().is_unsaved());
    assert_eq!(driven.document().can_undo(), Some("raise"));

    driven.opens(&driven.folder.join("scene.toml"));
    driven.stage.wait_for_what_is_coming();

    assert_eq!(**driven.ground().heights(), *shaped);
    assert!(driven.stage.missing().iter().eq(["grass.glb"]));
}

#[test]
fn a_brush_over_a_terrain_border_shapes_both_and_undoes_them_together() {
    let Some(mut driven) = Driven::over_two_terrains("border") else {
        return;
    };

    let before = [
        Arc::new(Heights::read(&driven.folder.join(HILLS)).expect("a picture")),
        Arc::new(Heights::read(&driven.folder.join(RIGHT)).expect("a picture")),
    ];

    driven.strokes(31.0, 0.0);

    let shaped = [driven.picture(HILLS), driven.picture(RIGHT)];

    assert!(shaped[0].differs_in(&before[0]).is_some());
    assert!(shaped[1].differs_in(&before[1]).is_some());
    assert_eq!(
        shaped[0].at(SAMPLES - 1, SAMPLES / 2),
        shaped[1].at(0, SAMPLES / 2)
    );
    assert_eq!(driven.document().can_undo(), Some("raise"));

    driven.press_with_control(Key::KeyZ);

    assert_eq!(*driven.picture(HILLS), *before[0]);
    assert_eq!(*driven.picture(RIGHT), *before[1]);
    assert_eq!(driven.document().can_undo(), None);

    driven.press_with_control(Key::KeyY);
    driven.saves();

    assert_eq!(written_in(&driven.folder), *shaped[0]);
    assert_eq!(
        Heights::read(&driven.folder.join(RIGHT)).expect("a picture"),
        *shaped[1]
    );
}

#[test]
fn height_brushes_keep_a_shared_rim_equal_when_their_terrains_differ() {
    let Some(mut driven) = Driven::over_two_terrains("border-shapes") else {
        return;
    };

    for sculpt in [Sculpt::Raise, Sculpt::Flatten, Sculpt::Smooth] {
        driven.holds("hills", sculpt);

        let before = [
            Arc::new(Heights::read(&driven.folder.join(HILLS)).expect("a picture")),
            Arc::new(Heights::read(&driven.folder.join(RIGHT)).expect("a picture")),
        ];

        driven.strokes(31.0, 0.0);

        let shaped = [driven.picture(HILLS), driven.picture(RIGHT)];

        assert!(shaped[0].differs_in(&before[0]).is_some());
        assert!(shaped[1].differs_in(&before[1]).is_some());
        assert_eq!(
            shaped[0].at(SAMPLES - 1, SAMPLES / 2),
            shaped[1].at(0, SAMPLES / 2)
        );

        driven.press_with_control(Key::KeyZ);
    }
}

#[test]
fn a_shared_height_file_is_stroked_once() {
    let Some(mut driven) = Driven::with("border-same-file", |folder| {
        let heights = Heights::made(SAMPLES, SAMPLES, rolls);

        fs::create_dir_all(folder.join("land")).expect("a folder");
        fs::write(folder.join(HILLS), heights.as_png()).expect("a picture");
        fs::write(
            folder.join("scene.toml"),
            TWO_LANDS.replace("land/right.png", "land/hills.png"),
        )
        .expect("a scene");
    }) else {
        return;
    };

    driven.stage.wait_for_what_is_coming();
    driven.editor.choose("hills").expect("a terrain");
    driven.editor.bench.tool = Tool::Shape;
    driven.editor.bench.shaping.across = 12.0;

    let before = Arc::new(Heights::read(&driven.folder.join(HILLS)).expect("a picture"));

    driven.strokes(31.0, 0.0);

    let shaped = driven.picture(HILLS);

    assert!(shaped.differs_in(&before).is_some());
    assert_eq!(shaped.at(0, SAMPLES / 2), before.at(0, SAMPLES / 2));
    assert_eq!(driven.document().can_undo(), Some("raise"));
}

#[test]
fn a_gentle_border_stroke_keeps_its_accumulation() {
    let Some(mut alone) = Driven::over_a_terrain("gentle-alone") else {
        return;
    };
    let Some(mut beside) = Driven::over_two_terrains("gentle-border") else {
        return;
    };

    for driven in [&mut alone, &mut beside] {
        driven.editor.bench.shaping.strength = 0.01;
        driven.editor.bench.shaping.softness = 0.8;
        driven.strokes(31.0, 0.0);
    }

    assert_eq!(
        alone.picture(HILLS).at(SAMPLES - 3, SAMPLES / 2),
        beside.picture(HILLS).at(SAMPLES - 3, SAMPLES / 2)
    );
}

#[test]
fn a_neighbour_outside_the_brush_is_not_taken_into_the_document() {
    let Some(mut driven) = Driven::over_two_terrains("unreached-neighbour") else {
        return;
    };

    driven.strokes(0.0, 0.0);

    assert!(driven.document().picture(RIGHT).is_none());
}

#[test]
fn a_hole_is_opened_undone_redone_saved_and_closed_again_by_a_brush() {
    let Some(mut driven) = Driven::over_a_terrain("pierced") else {
        return;
    };
    let before = written_in(&driven.folder);
    let is_open = |driven: &Driven| driven.ground().height_at(0.0, 0.0).is_none();
    let holes = |driven: &Driven| {
        let written = &driven.document().scene().entities[&id("hills")];

        written.part::<Terrain>().expect("a terrain").holes
    };

    driven.press(Key::Digit8);

    assert_eq!(
        land_of(&driven.editor.bench, &driven.stage, Sculpt::Mend).err(),
        Some(Cannot::HasNoHoles)
    );

    driven.holds("grass", Sculpt::Pierce);
    driven.strokes(0.0, 0.0);

    let opened = driven.picture(PIERCED);

    assert_eq!(holes(&driven), PIERCED);
    assert_eq!(driven.document().can_undo(), Some("pierce"));
    assert!(at_the_middle_of(&opened) == 1.0 && opened.at(2, 2) == 0.0);

    driven.frames_until(is_open);

    assert!(driven.ground().height_at(8.0, 0.0).is_some());

    driven.press_with_control(Key::KeyZ);

    assert_eq!(holes(&driven), "");
    assert_eq!(driven.document().can_undo(), None);

    driven.frames_until(|driven| !is_open(driven));
    driven.press_with_control(Key::KeyY);
    driven.frames_until(is_open);
    driven.saves();

    assert_eq!(
        Heights::read(&driven.folder.join(PIERCED)).expect("a picture"),
        *opened
    );

    driven.opens(&driven.folder.join("scene.toml"));
    driven.stage.wait_for_what_is_coming();

    assert!(is_open(&driven));

    driven.editor.choose("hills").expect("a terrain");
    driven.editor.bench.tool = Tool::Shape;
    driven.press(Key::Digit8);

    assert_eq!(driven.editor.bench.shaping.does, Sculpt::Mend);

    driven.press(Key::BracketRight);
    driven.asks_of("View, ", Action::Focus);
    driven.press(Key::ArrowRight);
    driven.press(Key::ArrowLeft);

    let begins = driven.stands_on();

    assert!(begins.ends_with(", over a hole"), "{begins}");

    driven.frame(&[key_event(Key::Space, Press::Pressed)]);
    driven.frame(&[]);
    driven.frame(&[key_event(Key::Space, Press::Released)]);

    assert_eq!(driven.document().can_undo(), Some("mend"));

    driven.frames_until(|driven| !is_open(driven));

    assert!(!driven.stands_on().contains("over a hole"));
    assert_eq!(written_in(&driven.folder), before);
}

#[test]
fn holes_of_another_size_than_the_heights_are_said_and_no_stroke_is_begun_on_them() {
    let Some(mut driven) = Driven::over_a_terrain("misfit") else {
        return;
    };
    let misfit = Heights::made(65, 65, |_, _| 1.0);
    let written = LAND.replace("rises = 20.0", "rises = 20.0, holes = \"land/misfit.png\"");

    fs::write(driven.folder.join("land/misfit.png"), misfit.as_png()).expect("a picture");
    fs::write(driven.folder.join("holed.toml"), written).expect("a scene");
    driven.opens(&driven.folder.join("holed.toml"));
    driven.stage.wait_for_what_is_coming();

    assert!(driven.stage.missing().contains("land/misfit.png"));
    assert!(driven.ground().height_at(0.0, 0.0).is_some());

    driven.editor.choose("hills").expect("a terrain");
    driven.editor.bench.tool = Tool::Shape;
    driven.editor.bench.shaping.does = Sculpt::Mend;
    driven.strokes(0.0, 0.0);

    assert_eq!(driven.document().can_undo(), None);
}

#[test]
fn a_stroke_given_up_leaves_the_ground_as_it_was() {
    let Some(mut driven) = Driven::over_a_terrain("stroke-given-up") else {
        return;
    };

    let before = written_in(&driven.folder);

    driven.holds("hills", Sculpt::Lower);
    driven.presses_over(3.0, 2.0);
    driven.frame(&[]);

    assert_ne!(*driven.picture(HILLS), before);

    driven.press(Key::Escape);
    driven.frame(&[]);
    driven.frame(&[button(Button::Left, Press::Released)]);

    assert_eq!(*driven.picture(HILLS), before);
    assert_eq!(driven.document().can_undo(), None);
    assert_eq!(driven.document().can_redo(), None);
    assert!(!driven.document().is_unsaved());
}

#[test]
fn a_stroke_is_one_step_among_the_others_and_each_goes_back_in_its_turn() {
    let Some(mut driven) = Driven::over_a_terrain("in-turn") else {
        return;
    };

    let before = written_in(&driven.folder);

    driven.strokes(0.0, 0.0);

    let raised = driven.picture(HILLS);

    driven.editor.choose("lamp").expect("a lamp");
    driven.press(Key::Delete);
    driven.holds("hills", Sculpt::Flatten);
    driven.strokes(4.0, 4.0);

    assert_eq!(driven.document().can_undo(), Some("flatten"));

    driven.press_with_control(Key::KeyZ);

    assert!(Arc::ptr_eq(&driven.picture(HILLS), &raised));
    assert_eq!(driven.document().can_undo(), Some("delete"));

    driven.press_with_control(Key::KeyZ);

    assert!(driven.document().scene().entities.contains_key(&id("lamp")));

    driven.press_with_control(Key::KeyZ);

    assert_eq!(*driven.picture(HILLS), before);
    assert_eq!(driven.document().can_undo(), None);
}

#[test]
fn what_is_painted_for_the_first_time_gets_a_picture_of_its_own_in_the_same_step() {
    let Some(mut driven) = Driven::over_a_terrain("painted") else {
        return;
    };

    let at = driven.folder.join(SNOW);

    driven.holds("snow", Sculpt::Paint);
    driven.strokes(0.0, 0.0);

    let sheet = driven.picture(SNOW);

    assert_eq!(driven.painted("snow"), SNOW);
    assert_eq!(driven.document().can_undo(), Some("paint"));
    assert_eq!([sheet.wide(), sheet.deep()], [SAMPLES, SAMPLES]);
    assert!(at_the_middle_of(&sheet) > 0.9);
    assert_eq!(sheet.at(2, 2), 0.0);
    assert!(!at.exists());

    driven.frames_until(|driven| {
        driven.ground().coverings()[0]
            .painted
            .as_ref()
            .is_some_and(|painted| Arc::ptr_eq(painted, &sheet))
    });
    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.painted("snow"), "");
    assert!(!driven.document().is_unsaved());

    driven.saves();

    assert!(!at.exists());

    driven.holds("grass", Sculpt::Unpaint);
    driven.strokes(0.0, 0.0);
    driven.holds("snow", Sculpt::Paint);
    driven.strokes(0.0, 0.0);
    driven.saves();

    let grass = driven.painted("grass");
    let thinned = Heights::read(&driven.folder.join(&grass)).expect("a picture");

    assert_eq!(grass, "land/hills-grass.png");
    assert_eq!(driven.painted("snow"), SNOW);
    assert!(at.exists());
    assert_eq!(at_the_middle_of(&thinned), 0.0);
    assert_eq!(thinned.at(2, 2), 1.0);
    assert!(!driven.document().is_unsaved());
    assert!(driven.stage.missing().iter().eq(["grass.glb"]));
}

#[test]
fn a_picture_that_cannot_be_written_stays_unsaved_and_is_written_once_it_can() {
    let Some(mut driven) = Driven::over_a_terrain("cannot-write") else {
        return;
    };

    let [land, away] = ["land", "away"].map(|named| driven.folder.join(named));

    driven.strokes(0.0, 0.0);

    let shaped = driven.picture(HILLS);

    fs::rename(&land, &away).expect("the folder goes");
    fs::write(&land, "in the way").expect("a file");
    driven.saves();

    assert!(driven.document().is_unsaved());
    assert!(
        driven
            .editor
            .bench
            .messages
            .last()
            .is_some_and(|last| last.said.contains("could not be saved"))
    );

    fs::remove_file(&land).expect("the file goes");
    fs::rename(&away, &land).expect("the folder comes back");
    driven.saves();

    assert!(!driven.document().is_unsaved());
    assert_eq!(written_in(&driven.folder), *shaped);
}

#[test]
fn a_picture_written_elsewhere_is_taken_up_beside_the_strokes_that_are_not_saved() {
    let Some(mut driven) = Driven::over_a_terrain("two-hands") else {
        return;
    };

    driven.strokes(0.0, 0.0);

    let mine = driven.picture(HILLS);
    let theirs = Heights::made(
        SAMPLES,
        SAMPLES,
        |x, z| {
            if x < 10 { 0.9 } else { rolls(x, z) }
        },
    );

    fs::write(driven.folder.join(HILLS), theirs.as_png()).expect("a picture");
    driven.frames_until(|driven| driven.picture(HILLS).at(2, 2) > 0.8);

    let both = driven.picture(HILLS);

    assert_eq!(at_the_middle_of(&both), at_the_middle_of(&mine));
    assert!(driven.document().is_unsaved());

    driven.frames_until(|driven| Arc::ptr_eq(driven.ground().heights(), &both));
    driven.saves();

    assert_eq!(written_in(&driven.folder), *both);

    driven.press_with_control(Key::KeyZ);

    assert!(Arc::ptr_eq(&driven.picture(HILLS), &mine));
    assert!(driven.document().is_unsaved());
}

#[test]
fn what_was_written_elsewhere_a_moment_before_a_save_is_not_written_over() {
    let Some(mut driven) = Driven::over_a_terrain("a-moment-before") else {
        return;
    };

    driven.strokes(0.0, 0.0);

    let mine = driven.picture(HILLS);
    let theirs = Heights::made(
        SAMPLES,
        SAMPLES,
        |x, z| {
            if x < 10 { 0.9 } else { rolls(x, z) }
        },
    );

    fs::write(driven.folder.join(HILLS), theirs.as_png()).expect("a picture");
    driven.saves();

    let written = written_in(&driven.folder);

    assert!(written.at(2, 2) > 0.8);
    assert_eq!(at_the_middle_of(&written), at_the_middle_of(&mine));
    assert!(!driven.document().is_unsaved());

    driven.strokes(0.0, 0.0);
    fs::write(driven.folder.join(HILLS), "no picture at all").expect("a file");
    driven.saves();

    assert!(driven.document().is_unsaved());
    assert_eq!(
        fs::read(driven.folder.join(HILLS)).expect("a file"),
        b"no picture at all"
    );
}

#[test]
fn strokes_that_were_not_saved_when_the_editor_stopped_are_offered_again() {
    let Some(mut driven) = Driven::over_a_terrain("stopped") else {
        return;
    };

    let before = written_in(&driven.folder);

    driven.strokes(0.0, 0.0);
    driven.holds("snow", Sculpt::Paint);
    driven.strokes(0.0, 0.0);

    let [shaped, painted] = [HILLS, SNOW].map(|file| driven.picture(file));

    driven.passes = Duration::from_secs(11);
    driven.frame(&[]);
    driven.passes = FRAME;
    started_again(&mut driven);
    driven.stage.wait_for_what_is_coming();

    let Some(Dialog::Left(left)) = driven.editor.dialog.take() else {
        panic!("nothing is offered");
    };

    assert_eq!(**driven.ground().heights(), before);

    driven.editor.answered(Answer::TakesUp(left.kept));
    driven.frame(&[]);

    assert_eq!(driven.picture(HILLS), shaped);
    assert_eq!(driven.picture(SNOW), painted);
    assert_eq!(driven.painted("snow"), SNOW);
    assert!(driven.document().is_unsaved());

    driven.saves();
    driven.frame(&[]);

    let kept = fs::read_dir(driven.folder.join("settings/unsaved")).expect("a folder");

    assert_eq!(kept.count(), 0);
    assert_eq!(written_in(&driven.folder), *shaped);
    assert!(driven.folder.join(SNOW).exists());
}

#[test]
fn a_game_is_played_on_the_ground_as_it_was_shaped() {
    let Some(mut driven) = Driven::over_a_terrain("played") else {
        return;
    };

    driven.strokes(0.0, 0.0);

    let shaped = driven.picture(HILLS);

    driven.press(Key::F5);

    assert!(driven.editor.bench.plays);

    driven.frames_until(|driven| {
        driven
            .stage
            .ground_of(&id("hills"))
            .is_some_and(|(_, ground)| Arc::ptr_eq(ground.heights(), &shaped))
    });
}

#[test]
fn what_cannot_be_shaped_says_why_and_a_click_still_chooses() {
    let Some(mut driven) = Driven::over_a_terrain("cannot") else {
        return;
    };
    let why = |driven: &Driven, sculpt| land_of(&driven.editor.bench, &driven.stage, sculpt).err();

    assert_eq!(why(&driven, Sculpt::Raise), None);
    assert_eq!(
        why(&driven, Sculpt::Paint),
        Some(Cannot::PaintsTheGroundItself)
    );

    driven.editor.choose("rock").expect("a cover");

    assert_eq!(why(&driven, Sculpt::Raise), None);
    assert_eq!(why(&driven, Sculpt::Paint), Some(Cannot::LiesUnderAll));

    driven.editor.choose("lamp").expect("a lamp");

    assert_eq!(why(&driven, Sculpt::Raise), Some(Cannot::IsNoTerrain));

    driven.editor.bench.choose_nothing();

    assert_eq!(why(&driven, Sculpt::Raise), Some(Cannot::NothingIsChosen));

    driven.click(driven.shown(DVec3::new(20.0, 25.0, 0.0)));

    assert_eq!(driven.editor.bench.foremost, Some(id("lamp")));
}

#[test]
fn a_brush_is_chosen_and_sized_from_the_keys_and_the_wheel_and_the_eye_stays() {
    let Some(mut driven) = Driven::over_a_terrain("keys") else {
        return;
    };

    let stood = driven.view.position;
    let turns = |down| {
        Event::Scrolled(Scroll {
            notches_down: down,
            ..Scroll::default()
        })
    };
    let shift = Modifiers {
        control: false,
        shift: true,
        ..CONTROL
    };

    driven.frame(&[moved(driven.over_the_ground(0.0, 0.0))]);
    driven.press(Key::Digit4);
    driven.press(Key::BracketRight);

    let shaping = driven.editor.bench.shaping;

    assert_eq!(shaping.does, Sculpt::Flatten);
    assert!(shaping.across > 12.0);

    driven.frame(&[Event::Modified(CONTROL), turns(-2.0)]);

    let wider = driven.editor.bench.shaping;

    assert!(wider.across > shaping.across && wider.strength == shaping.strength);

    driven.frame(&[
        Event::Modified(shift),
        turns(-1.0),
        key_event(Key::BracketRight, Press::Pressed),
    ]);

    let stronger = driven.editor.bench.shaping;

    assert!(stronger.across == wider.across && stronger.strength > wider.strength);

    for _ in 0..10 {
        driven.frame(&[Event::Modified(Modifiers::default())]);
    }

    assert_eq!(driven.view.position, stood);

    driven.frame(&[turns(-1.0)]);
    driven.frame(&[]);

    assert_ne!(driven.view.position, stood);
    assert_eq!(driven.editor.bench.shaping, stronger);

    let under_the_bar =
        driven.editor.panels.viewport.shown_in.min.to_vec2() + pos2(30.0, 24.0).to_vec2();

    driven.click(under_the_bar.to_pos2());

    assert_eq!(driven.document().can_undo(), None);
    assert_eq!(driven.editor.bench.foremost, Some(id("hills")));
}

#[test]
fn leaving_waits_for_the_pictures_that_are_still_being_written_and_then_goes() {
    let Some(mut driven) = Driven::over_a_terrain("leaving-waits") else {
        return;
    };
    let open = Arc::new(AtomicBool::new(false));

    driven.strokes(0.0, 0.0);

    let shaped = driven.picture(HILLS);

    driven.writes_pictures_with(waits_to_write(&open, false));
    driven.press_with_control(Key::KeyS);

    assert!(driven.document().is_saving());

    driven.editor.is_asked_to_leave();
    driven.frame(&[]);
    driven.frame(&[]);

    assert!(!driven.editor.leaves());
    assert!(driven.editor.dialog.is_none());
    assert!(driven.document().is_saving());
    assert_ne!(written_in(&driven.folder), *shaped);

    open.store(true, Ordering::SeqCst);
    driven.frames_until(|driven| driven.editor.leaves());

    assert_eq!(written_in(&driven.folder), *shaped);
    assert!(!driven.document().is_unsaved());
    assert!(driven.editor.dialog.is_none());
}

#[test]
fn a_save_that_fails_while_leaving_waits_says_so_and_stays_unsaved() {
    let Some(mut driven) = Driven::over_a_terrain("leaving-fails") else {
        return;
    };
    let open = Arc::new(AtomicBool::new(false));

    driven.strokes(0.0, 0.0);

    let before = written_in(&driven.folder);

    driven.writes_pictures_with(waits_to_write(&open, true));
    driven.press_with_control(Key::KeyS);
    driven.editor.is_asked_to_leave();
    driven.frame(&[]);

    open.store(true, Ordering::SeqCst);
    driven.frames_until(|driven| !driven.document().is_saving());
    driven.frame(&[]);

    assert!(!driven.editor.leaves());
    assert!(driven.document().is_unsaved());
    assert_eq!(written_in(&driven.folder), before);
    assert!(
        driven
            .editor
            .bench
            .messages
            .last()
            .is_some_and(|last| last.said.contains("could not be saved"))
    );

    driven.editor.is_asked_to_leave();
    driven.frame(&[]);

    assert!(!driven.editor.leaves());
    assert!(driven.editor.dialog.is_some());
}

impl Driven {
    fn strokes_with_a_pen(&mut self, end: PenEnd, pressure: f32) {
        let at = self.over_the_ground(0.0, 0.0);
        let pen = |touches: bool| Event::PenMoved {
            to: Pen {
                end,
                touches,
                pressure: if touches { pressure } else { 0.0 },
                ..Pen::default()
            },
        };

        self.frame(&[pen(false), moved(at)]);
        self.frame(&[pen(true), button(Button::Left, Press::Pressed)]);

        for _ in 0..20 {
            self.frame(&[pen(true)]);
        }

        self.frame(&[pen(false), button(Button::Left, Press::Released)]);
        self.frame(&[Event::PenLeft, Event::PointerLeft]);
    }
}

fn differ_across(one: &Heights, other: &Heights) -> usize {
    (0..SAMPLES)
        .filter(|x| one.at(*x, SAMPLES / 2) != other.at(*x, SAMPLES / 2))
        .count()
}

#[test]
fn how_hard_a_pen_is_pressed_is_the_strength_of_a_brush_or_its_size_as_one_chooses() {
    let Some(mut driven) = Driven::over_a_terrain("pressed") else {
        return;
    };

    let before = written_in(&driven.folder);
    let mut pressed = |by_pressing: ByPressing, pressure: f32| {
        driven.editor.bench.shaping.by_pressing = by_pressing;
        driven.strokes_with_a_pen(PenEnd::Tip, pressure);

        let shaped = driven.picture(HILLS);

        driven.press_with_control(Key::KeyZ);

        assert_eq!(*driven.picture(HILLS), before);

        (
            at_the_middle_of(&shaped) - at_the_middle_of(&before),
            differ_across(&shaped, &before),
        )
    };

    let hard = pressed(ByPressing::Stronger, 1.0);
    let lightly = pressed(ByPressing::Stronger, 0.25);
    let narrowly = pressed(ByPressing::Wider, 0.25);
    let as_a_mouse = pressed(ByPressing::Nothing, 0.25);

    assert!(
        (lightly.0 / hard.0 - 0.25).abs() < 0.03,
        "{lightly:?} {hard:?}"
    );
    assert!(narrowly.1 * 3 < hard.1, "{narrowly:?} {hard:?}");
    assert!(
        (as_a_mouse.0 / hard.0 - 1.0).abs() < 0.1,
        "{as_a_mouse:?} {hard:?}"
    );
    assert_eq!(as_a_mouse.1, hard.1);
}

#[test]
fn the_eraser_of_a_pen_turns_a_brush_round_and_the_choice_is_shown_once_there_is_a_pen() {
    let Some(mut driven) = Driven::over_a_terrain("erased") else {
        return;
    };

    let before = written_in(&driven.folder);

    driven.frame(&[]);

    assert!(driven.finds("Pressing the pen").is_none());

    driven.strokes_with_a_pen(PenEnd::Eraser, 1.0);
    driven.frame(&[]);

    assert!(at_the_middle_of(&driven.picture(HILLS)) < at_the_middle_of(&before));
    assert_eq!(driven.document().can_undo(), Some("lower"));
    assert!(driven.finds("Pressing the pen").is_some());
}

#[test]
fn the_ground_is_shaped_by_a_key_held_where_arrows_led_the_brush_as_one_deed() {
    let Some(mut driven) = Driven::over_a_terrain("shaped-by-keys") else {
        return;
    };

    let before = written_in(&driven.folder);

    driven.asks_of("View, ", Action::Focus);

    let begins = driven.stands_on();

    assert!(
        begins.starts_with("View, hills selected, the brush at "),
        "{begins}"
    );

    driven.press(Key::ArrowRight);

    assert_ne!(driven.stands_on(), begins);

    driven.press(Key::ArrowLeft);

    assert_eq!(driven.stands_on(), begins);

    driven.frame(&[key_event(Key::Space, Press::Pressed)]);

    for _ in 0..10 {
        driven.frame(&[]);
    }

    let stood = driven.picture(HILLS);

    driven.press(Key::ArrowRight);
    driven.press(Key::ArrowRight);

    for _ in 0..10 {
        driven.frame(&[]);
    }

    driven.frame(&[key_event(Key::Space, Press::Released)]);
    driven.frame(&[]);

    let risen = |heights: &Heights| {
        (0..SAMPLES)
            .flat_map(|row| (0..SAMPLES).map(move |column| (column, row)))
            .filter(|(column, row)| heights.at(*column, *row) > before.at(*column, *row) + 1e-4)
            .count()
    };

    assert!(risen(&stood) > 0);
    assert!(risen(&driven.picture(HILLS)) > risen(&stood));
    assert_eq!(driven.document().can_undo(), Some("raise"));

    driven.press_with_control(Key::KeyZ);

    assert_eq!(*driven.picture(HILLS), before);
    assert_eq!(driven.document().can_undo(), None);

    driven.frame(&[key_event(Key::Space, Press::Pressed)]);
    driven.frame(&[]);

    assert_ne!(*driven.picture(HILLS), before);

    driven.press(Key::Escape);
    driven.frame(&[key_event(Key::Space, Press::Released)]);

    assert_eq!(*driven.picture(HILLS), before);
    assert_eq!(driven.document().can_redo(), None);
}

#[test]
fn every_shape_of_land_is_one_deed_that_undo_takes_back_and_a_key_chooses() {
    let Some(mut driven) = Driven::over_a_terrain("shapes-of-land") else {
        return;
    };

    let before = written_in(&driven.folder);
    let shift = Modifiers {
        control: false,
        shift: true,
        ..CONTROL
    };

    for (key, sculpt) in [
        (Key::Digit1, Sculpt::Set),
        (Key::Digit2, Sculpt::Terrace),
        (Key::Digit3, Sculpt::Roughen),
        (Key::Digit4, Sculpt::Wear),
    ] {
        driven.press_with(shift, key);

        assert_eq!(driven.editor.bench.shaping.does, sculpt);

        driven.strokes(0.0, 0.0);

        assert_ne!(*driven.picture(HILLS), before, "{sculpt:?}");
        assert_eq!(driven.document().can_undo(), Some(sculpt.name()));

        driven.press_with_control(Key::KeyZ);

        assert_eq!(*driven.picture(HILLS), before, "{sculpt:?}");
    }
}

#[test]
fn a_ramp_is_laid_once_between_the_places_space_is_pressed_at() {
    let Some(mut driven) = Driven::over_a_terrain("ramped-by-keys") else {
        return;
    };

    let before = written_in(&driven.folder);

    driven.editor.bench.shaping.does = Sculpt::Ramp;
    driven.asks_of("View, ", Action::Focus);

    driven.press(Key::Space);
    driven.frame(&[]);

    assert_eq!(*driven.picture(HILLS), before);

    for _ in 0..4 {
        driven.press(Key::ArrowRight);
    }

    driven.frame(&[]);

    assert_ne!(*driven.picture(HILLS), before);

    driven.press(Key::Space);
    driven.frame(&[]);

    let ramped = driven.picture(HILLS);

    driven.press(Key::ArrowRight);
    driven.frame(&[]);

    assert_eq!(driven.picture(HILLS), ramped);
    assert_eq!(driven.document().can_undo(), Some("ramp"));

    driven.press_with_control(Key::KeyZ);

    assert_eq!(*driven.picture(HILLS), before);

    driven.press(Key::Space);
    driven.press(Key::ArrowLeft);
    driven.press(Key::ArrowLeft);
    driven.press(Key::Escape);
    driven.frame(&[]);

    assert_eq!(*driven.picture(HILLS), before);
    assert_eq!(driven.document().can_redo(), None);
}

#[test]
fn a_stamp_without_a_picture_or_with_a_broken_one_is_refused_and_says_why() {
    let Some(mut driven) = Driven::over_a_terrain("stamped") else {
        return;
    };

    let before = written_in(&driven.folder);
    let why =
        |driven: &mut Driven| readied(&mut driven.editor.bench, &driven.stage, Sculpt::Stamp).err();

    assert_eq!(why(&mut driven), Some(Cannot::HasNoStamp));

    fs::write(driven.folder.join("land/torn.png"), b"torn").expect("a file");
    driven.editor.bench.stamp.file = "land/torn.png".to_owned();

    assert_eq!(
        why(&mut driven),
        Some(Cannot::StampIsDamaged {
            file: "land/torn.png".to_owned()
        })
    );

    let wide = Heights::made(4097, 2, |_, _| 1.0);

    fs::write(driven.folder.join("land/wide.png"), wide.as_png()).expect("a picture");
    driven.editor.bench.stamp.file = "land/wide.png".to_owned();

    assert_eq!(
        why(&mut driven),
        Some(Cannot::StampIsTooLarge {
            file: "land/wide.png".to_owned()
        })
    );

    let dome = Heights::made(33, 33, |_, _| 1.0);

    fs::write(driven.folder.join("land/dome.png"), dome.as_png()).expect("a picture");
    driven.editor.bench.stamp.file = "land/dome.png".to_owned();
    driven.editor.bench.shaping.does = Sculpt::Stamp;
    driven.strokes(0.0, 0.0);

    let stamped = driven.picture(HILLS);
    let risen = at_the_middle_of(&stamped) - at_the_middle_of(&before);

    assert!((risen - 5.0 / 20.0).abs() < 1e-3, "{risen}");
    assert_eq!(driven.document().can_undo(), Some("stamp"));
}

#[test]
fn every_brush_of_the_bar_and_what_a_stamp_asks_are_named_to_a_screen_reader() {
    let Some(mut driven) = Driven::over_a_terrain("named-brushes") else {
        return;
    };

    driven.editor.bench.shaping.does = Sculpt::Stamp;
    driven.editor.bench.shaping.is_limited = true;

    let told = driven.reads();
    let names: Vec<&str> = told
        .nodes
        .iter()
        .flat_map(|(_, node)| {
            let labelled = node.labelled_by().iter().filter_map(|by| {
                let (_, by) = told.nodes.iter().find(|(id, _)| id == by)?;

                by.label().or_else(|| by.value())
            });

            node.label().into_iter().chain(labelled)
        })
        .collect();

    for name in Sculpt::ALL
        .into_iter()
        .map(Sculpt::said)
        .chain(["Choose a picture", "Limit"])
    {
        assert!(
            names.iter().any(|told| told.starts_with(name)),
            "{name} is not told among {names:?}"
        );
    }
}

#[test]
fn a_held_terrain_is_not_sculpted_by_pointer_or_keys_and_says_why_once() {
    let Some(mut driven) = Driven::over_a_terrain("shaping-held") else {
        return;
    };

    driven
        .editor
        .bench
        .kept_back
        .turns_held(&[id("hills")].into());
    driven.holds("snow", Sculpt::Paint);
    driven.strokes(0.0, 0.0);

    let told = driven
        .said()
        .into_iter()
        .filter(|said| said.contains("is held in place"))
        .count();

    assert_eq!(told, 1);
    assert_eq!(driven.document().can_undo(), None);
    assert!(!driven.document().is_unsaved());
}

#[test]
fn a_hole_brush_over_a_terrain_border_opens_and_closes_both_and_undoes_them_together() {
    let Some(mut driven) = Driven::over_two_terrains("border-holes") else {
        return;
    };
    let right_holes = "land/right-holes.png";

    driven.holds("hills", Sculpt::Pierce);
    driven.strokes(31.0, 0.0);

    let opened = [driven.picture(PIERCED), driven.picture(right_holes)];

    assert_eq!(driven.holes_of("hills"), PIERCED);
    assert_eq!(driven.holes_of("right"), right_holes);
    assert_eq!(driven.document().can_undo(), Some("pierce"));
    assert!(opened[0].at(SAMPLES - 1, SAMPLES / 2) > 0.5);
    assert_eq!(
        opened[0].at(SAMPLES - 1, SAMPLES / 2),
        opened[1].at(0, SAMPLES / 2)
    );
    assert_eq!(opened[0].at(2, 2), 0.0);
    assert_eq!(opened[1].at(SAMPLES - 3, 2), 0.0);

    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.holes_of("hills"), "");
    assert_eq!(driven.holes_of("right"), "");
    assert_eq!(driven.document().can_undo(), None);
    assert!(!driven.document().is_unsaved());

    driven.press_with_control(Key::KeyY);
    driven.saves();

    assert_eq!(driven.holes_of("hills"), PIERCED);
    assert_eq!(driven.holes_of("right"), right_holes);
    assert_eq!(
        Heights::read(&driven.folder.join(PIERCED)).expect("a picture"),
        *opened[0]
    );
    assert_eq!(
        Heights::read(&driven.folder.join(right_holes)).expect("a picture"),
        *opened[1]
    );

    driven.opens(&driven.folder.join("scene.toml"));
    driven.stage.wait_for_what_is_coming();

    assert!(driven.ground().height_at(31.0, 0.0).is_none());
    assert!(
        driven
            .stage
            .ground_of(&id("right"))
            .expect("right")
            .1
            .height_at(-31.0, 0.0)
            .is_none()
    );

    driven.editor.choose("hills").expect("a terrain");
    driven.editor.bench.tool = Tool::Shape;
    driven.editor.bench.shaping.across = 12.0;
    driven.holds("hills", Sculpt::Mend);
    driven.strokes(31.0, 0.0);

    let closed = [driven.picture(PIERCED), driven.picture(right_holes)];

    assert_eq!(driven.document().can_undo(), Some("mend"));
    assert_eq!(closed[0].at(SAMPLES - 1, SAMPLES / 2), 0.0);
    assert_eq!(closed[1].at(0, SAMPLES / 2), 0.0);

    driven.press_with_control(Key::KeyZ);

    assert_eq!(*driven.picture(PIERCED), *opened[0]);
    assert_eq!(*driven.picture(right_holes), *opened[1]);
}

#[test]
fn a_hole_brush_begins_only_on_the_side_without_holes_when_opening_and_not_when_closing() {
    let scene = TWO_LANDS.replace(
        "heights = \"land/hills.png\", across = 64.0, rises = 20.0",
        "heights = \"land/hills.png\", across = 64.0, rises = 20.0, holes = \"land/hills-holes.png\"",
    );
    let Some(mut driven) =
        Driven::over_two_terrains_with("border-holes-one-side", &scene, |folder| {
            let opened = Heights::made(
                SAMPLES,
                SAMPLES,
                |x, _| if x > SAMPLES - 10 { 1.0 } else { 0.0 },
            );

            fs::write(folder.join(PIERCED), opened.as_png()).expect("a picture");
        })
    else {
        return;
    };
    let right_holes = "land/right-holes.png";

    driven.holds("hills", Sculpt::Mend);
    driven.strokes(31.0, 0.0);

    assert_eq!(driven.picture(PIERCED).at(SAMPLES - 1, SAMPLES / 2), 0.0);
    assert_eq!(driven.holes_of("right"), "");
    assert!(driven.document().picture(right_holes).is_none());

    driven.press_with_control(Key::KeyZ);
    driven.holds("hills", Sculpt::Pierce);
    driven.strokes(31.0, 0.0);

    let opened = [driven.picture(PIERCED), driven.picture(right_holes)];

    assert_eq!(driven.holes_of("right"), right_holes);
    assert!(opened[1].at(0, SAMPLES / 2) > 0.5);
    assert_eq!(
        opened[0].at(SAMPLES - 1, SAMPLES / 2),
        opened[1].at(0, SAMPLES / 2)
    );

    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.holes_of("right"), "");
    assert_eq!(driven.document().can_undo(), None);
}

#[test]
fn a_hole_stroke_given_up_over_a_border_leaves_neither_terrain_changed() {
    let Some(mut driven) = Driven::over_two_terrains("border-holes-given-up") else {
        return;
    };

    driven.holds("hills", Sculpt::Pierce);
    driven.presses_over(31.0, 0.0);
    driven.frame(&[]);

    assert_eq!(driven.holes_of("hills"), PIERCED);
    assert_eq!(driven.holes_of("right"), "land/right-holes.png");

    driven.press(Key::Escape);
    driven.frame(&[]);
    driven.frame(&[button(Button::Left, Press::Released)]);

    assert_eq!(driven.holes_of("hills"), "");
    assert_eq!(driven.holes_of("right"), "");
    assert_eq!(driven.document().can_undo(), None);
    assert_eq!(driven.document().can_redo(), None);
    assert!(!driven.document().is_unsaved());
}

#[test]
fn a_cover_brush_over_a_terrain_border_paints_and_wipes_both_and_undoes_them_together() {
    let Some(mut driven) =
        Driven::over_two_terrains_with("border-cover", TWO_COVERED_LANDS, |_| {})
    else {
        return;
    };
    let right_snow = "land/right-right-snow.png";

    driven.holds("snow", Sculpt::Paint);
    driven.strokes(31.0, 0.0);

    let painted = [driven.picture(SNOW), driven.picture(right_snow)];

    assert_eq!(driven.painted("snow"), SNOW);
    assert_eq!(driven.painted("right-snow"), right_snow);
    assert_eq!(driven.document().can_undo(), Some("paint"));
    assert!(painted[0].at(SAMPLES - 1, SAMPLES / 2) > 0.5);
    assert_eq!(
        painted[0].at(SAMPLES - 1, SAMPLES / 2),
        painted[1].at(0, SAMPLES / 2)
    );
    assert_eq!(painted[0].at(2, 2), 0.0);
    assert_eq!(painted[1].at(SAMPLES - 3, 2), 0.0);

    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.painted("snow"), "");
    assert_eq!(driven.painted("right-snow"), "");
    assert_eq!(driven.document().can_undo(), None);
    assert!(!driven.document().is_unsaved());

    driven.press_with_control(Key::KeyY);
    driven.saves();

    assert_eq!(
        Heights::read(&driven.folder.join(SNOW)).expect("a picture"),
        *painted[0]
    );
    assert_eq!(
        Heights::read(&driven.folder.join(right_snow)).expect("a picture"),
        *painted[1]
    );

    driven.opens(&driven.folder.join("scene.toml"));
    driven.stage.wait_for_what_is_coming();

    assert_eq!(driven.painted("snow"), SNOW);
    assert_eq!(driven.painted("right-snow"), right_snow);

    driven.editor.bench.tool = Tool::Shape;
    driven.editor.bench.shaping.across = 12.0;
    driven.holds("snow", Sculpt::Unpaint);
    driven.strokes(31.0, 0.0);

    let wiped = [driven.picture(SNOW), driven.picture(right_snow)];

    assert_eq!(driven.document().can_undo(), Some("unpaint"));
    assert!(wiped[0].at(SAMPLES - 1, SAMPLES / 2) < painted[0].at(SAMPLES - 1, SAMPLES / 2));
    assert_eq!(
        wiped[0].at(SAMPLES - 1, SAMPLES / 2),
        wiped[1].at(0, SAMPLES / 2)
    );

    driven.press_with_control(Key::KeyZ);

    assert_eq!(*driven.picture(SNOW), *painted[0]);
    assert_eq!(*driven.picture(right_snow), *painted[1]);
}

#[test]
fn a_cover_wiped_over_a_border_begins_white_on_a_neighbour_without_a_picture_and_escape_takes_both_back()
 {
    let scene = TWO_COVERED_LANDS.replace(
        "[entities.snow]\nparent = \"hills\"\nground = { over = 1, tint = [0.9, 0.9, 1.0] }",
        "[entities.snow]\nparent = \"hills\"\nground = { over = 1, tint = [0.9, 0.9, 1.0], painted = \"land/hills-snow.png\" }",
    );
    let Some(mut driven) =
        Driven::over_two_terrains_with("border-cover-one-side", &scene, |folder| {
            let full = Heights::made(SAMPLES, SAMPLES, |_, _| 1.0);

            fs::write(folder.join(SNOW), full.as_png()).expect("a picture");
        })
    else {
        return;
    };
    let right_snow = "land/right-right-snow.png";

    driven.holds("snow", Sculpt::Unpaint);
    driven.presses_over(31.0, 0.0);
    driven.frame(&[]);

    assert_eq!(driven.painted("right-snow"), right_snow);

    driven.press(Key::Escape);
    driven.frame(&[]);
    driven.frame(&[button(Button::Left, Press::Released)]);

    assert_eq!(driven.painted("right-snow"), "");
    assert_eq!(driven.document().can_undo(), None);
    assert_eq!(driven.document().can_redo(), None);
    assert!(!driven.document().is_unsaved());

    driven.strokes(31.0, 0.0);

    let wiped = [driven.picture(SNOW), driven.picture(right_snow)];

    assert_eq!(driven.painted("right-snow"), right_snow);
    assert!(wiped[1].at(0, SAMPLES / 2) < 0.5);
    assert_eq!(wiped[1].at(SAMPLES - 3, 2), 1.0);
    assert_eq!(
        wiped[0].at(SAMPLES - 1, SAMPLES / 2),
        wiped[1].at(0, SAMPLES / 2)
    );

    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.painted("right-snow"), "");
    assert_eq!(driven.picture(SNOW).at(SAMPLES - 1, SAMPLES / 2), 1.0);
}

#[test]
fn covers_of_different_picture_sizes_are_each_painted_by_the_brush_alone() {
    let scene = TWO_COVERED_LANDS
        .replace(
            "[entities.snow]\nparent = \"hills\"\nground = { over = 1, tint = [0.9, 0.9, 1.0] }",
            "[entities.snow]\nparent = \"hills\"\nground = { over = 1, tint = [0.9, 0.9, 1.0], painted = \"land/hills-snow.png\" }",
        )
        .replace(
            "[entities.right-snow]\nparent = \"right\"\nground = { over = 1, tint = [0.9, 0.9, 1.0] }",
            "[entities.right-snow]\nparent = \"right\"\nground = { over = 1, tint = [0.9, 0.9, 1.0], painted = \"land/right-snow.png\" }",
        );
    let right_snow = "land/right-snow.png";

    let Some(mut driven) = Driven::over_two_terrains_with("border-cover-sizes", &scene, |folder| {
        let large = Heights::made(SAMPLES, SAMPLES, |_, _| 0.0);
        let small = Heights::made(65, 65, |_, _| 0.0);

        fs::write(folder.join(SNOW), large.as_png()).expect("a picture");
        fs::write(folder.join(right_snow), small.as_png()).expect("a picture");
    }) else {
        return;
    };

    driven.holds("snow", Sculpt::Paint);
    driven.strokes(31.0, 0.0);

    let left = driven.picture(SNOW);
    let right = driven.picture(right_snow);

    assert_eq!([left.wide(), left.deep()], [SAMPLES, SAMPLES]);
    assert_eq!([right.wide(), right.deep()], [65, 65]);
    assert!(left.at(SAMPLES - 1, SAMPLES / 2) > 0.5);
    assert!(right.at(0, 32) > 0.5);
    assert_eq!(driven.document().can_undo(), Some("paint"));

    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.picture(SNOW).at(SAMPLES - 1, SAMPLES / 2), 0.0);
    assert_eq!(driven.picture(right_snow).at(0, 32), 0.0);
}

#[test]
fn a_neighbour_with_no_alike_cover_or_one_under_all_or_over_too_many_is_left_alone_and_strewn_stays()
 {
    let not_alike = TWO_COVERED_LANDS.replace(
        "[entities.right-snow]\nparent = \"right\"\nground = { over = 1, tint = [0.9, 0.9, 1.0] }",
        "[entities.right-snow]\nparent = \"right\"\nground = { over = 1, tint = [0.3, 0.4, 0.2] }",
    );
    let Some(mut driven) = Driven::over_two_terrains_with("border-not-alike", &not_alike, |_| {})
    else {
        return;
    };

    driven.holds("snow", Sculpt::Paint);
    driven.strokes(31.0, 0.0);

    assert_eq!(driven.painted("snow"), SNOW);
    assert_eq!(driven.painted("right-snow"), "");

    driven.holds("grass", Sculpt::Paint);
    driven.strokes(31.0, 0.0);

    assert_eq!(driven.painted("grass"), "land/hills-grass.png");
    assert_eq!(driven.painted("right-grass"), "");

    let under_all = TWO_COVERED_LANDS.replace(
        "[entities.right-rock]\nparent = \"right\"\nground = {}\n\n",
        "",
    );

    fs::write(driven.folder.join("under-all.toml"), under_all).expect("a scene");
    driven.opens(&driven.folder.join("under-all.toml"));
    driven.stage.wait_for_what_is_coming();
    driven.editor.bench.tool = Tool::Shape;
    driven.editor.bench.shaping.across = 12.0;
    driven.holds("snow", Sculpt::Paint);
    driven.strokes(31.0, 0.0);

    assert_eq!(driven.painted("snow"), SNOW);
    assert_eq!(driven.painted("right-snow"), "");

    let mut over_many = TWO_COVERED_LANDS.to_owned();

    for index in 0..MOST_LAID_OVER {
        over_many.push_str(&format!(
            "\n[entities.extra-{index}]\nparent = \"right\"\nground = {{ over = 1, tint = [0.{index}, 0.2, 0.2] }}\n"
        ));
    }

    let over_many = over_many.replace(
        "[entities.right-snow]\nparent = \"right\"\nground = { over = 1, tint = [0.9, 0.9, 1.0] }",
        "[entities.right-snow]\nparent = \"right\"\nground = { over = 9, tint = [0.9, 0.9, 1.0] }",
    );

    fs::write(driven.folder.join("over-many.toml"), over_many).expect("a scene");
    driven.opens(&driven.folder.join("over-many.toml"));
    driven.stage.wait_for_what_is_coming();
    driven.editor.bench.tool = Tool::Shape;
    driven.editor.bench.shaping.across = 12.0;
    driven.holds("snow", Sculpt::Paint);
    driven.strokes(31.0, 0.0);

    assert_eq!(driven.painted("snow"), SNOW);
    assert_eq!(driven.painted("right-snow"), "");
}

#[test]
fn a_shared_cover_or_hole_picture_is_stroked_once_and_an_unreached_neighbour_is_left_out() {
    let shared_scene = TWO_COVERED_LANDS
        .replace(
            "heights = \"land/hills.png\", across = 64.0, rises = 20.0",
            "heights = \"land/hills.png\", across = 64.0, rises = 20.0, holes = \"land/shared-holes.png\"",
        )
        .replace(
            "heights = \"land/right.png\", across = 64.0, rises = 20.0",
            "heights = \"land/right.png\", across = 64.0, rises = 20.0, holes = \"land/shared-holes.png\"",
        )
        .replace(
            "ground = { over = 1, tint = [0.9, 0.9, 1.0] }",
            "ground = { over = 1, tint = [0.9, 0.9, 1.0], painted = \"land/shared-snow.png\" }",
        );
    let shared_snow = "land/shared-snow.png";
    let shared_holes = "land/shared-holes.png";

    let Some(mut driven) =
        Driven::over_two_terrains_with("border-shared", &shared_scene, |folder| {
            let blank = Heights::made(SAMPLES, SAMPLES, |_, _| 0.0);

            fs::write(folder.join(shared_snow), blank.as_png()).expect("a picture");
            fs::write(folder.join(shared_holes), blank.as_png()).expect("a picture");
        })
    else {
        return;
    };

    driven.holds("snow", Sculpt::Paint);
    driven.strokes(31.0, 0.0);

    let snow = driven.picture(shared_snow);

    assert!(snow.at(SAMPLES - 1, SAMPLES / 2) > 0.5);
    assert_eq!(snow.at(0, SAMPLES / 2), 0.0);

    driven.holds("hills", Sculpt::Pierce);
    driven.strokes(31.0, 0.0);

    let holes = driven.picture(shared_holes);

    assert!(holes.at(SAMPLES - 1, SAMPLES / 2) > 0.5);
    assert_eq!(holes.at(0, SAMPLES / 2), 0.0);

    let separate = TWO_COVERED_LANDS
        .replace(
            "heights = \"land/right.png\", across = 64.0, rises = 20.0",
            "heights = \"land/right.png\", across = 64.0, rises = 20.0, holes = \"land/right-holes.png\"",
        )
        .replace(
            "[entities.right-snow]\nparent = \"right\"\nground = { over = 1, tint = [0.9, 0.9, 1.0] }",
            "[entities.right-snow]\nparent = \"right\"\nground = { over = 1, tint = [0.9, 0.9, 1.0], painted = \"land/right-snow.png\" }",
        );
    let blank = Heights::made(SAMPLES, SAMPLES, |_, _| 0.0);

    fs::write(driven.folder.join("land/right-holes.png"), blank.as_png()).expect("a picture");
    fs::write(driven.folder.join("land/right-snow.png"), blank.as_png()).expect("a picture");
    fs::write(driven.folder.join("separate.toml"), separate).expect("a scene");
    driven.opens(&driven.folder.join("separate.toml"));
    driven.stage.wait_for_what_is_coming();
    driven.editor.bench.tool = Tool::Shape;
    driven.editor.bench.shaping.across = 12.0;

    driven.holds("snow", Sculpt::Paint);
    driven.strokes(0.0, 0.0);

    assert!(driven.document().picture("land/right-snow.png").is_none());

    driven.holds("hills", Sculpt::Pierce);
    driven.strokes(0.0, 0.0);

    assert!(driven.document().picture("land/right-holes.png").is_none());
}

#[test]
fn a_neighbour_with_a_wrong_size_damaged_missing_or_packed_picture_is_left_out_quietly() {
    let wrong_size = TWO_COVERED_LANDS.replace(
        "heights = \"land/right.png\", across = 64.0, rises = 20.0",
        "heights = \"land/right.png\", across = 64.0, rises = 20.0, holes = \"land/misfit.png\"",
    );
    let Some(mut driven) =
        Driven::over_two_terrains_with("border-bad-neighbour", &wrong_size, |folder| {
            let misfit = Heights::made(65, 65, |_, _| 0.0);

            fs::write(folder.join("land/misfit.png"), misfit.as_png()).expect("a picture");
        })
    else {
        return;
    };

    driven.holds("hills", Sculpt::Pierce);
    driven.strokes(31.0, 0.0);

    assert_eq!(driven.holes_of("hills"), PIERCED);
    assert_eq!(driven.document().can_undo(), Some("pierce"));

    let damaged = TWO_COVERED_LANDS.replace(
        "[entities.right-snow]\nparent = \"right\"\nground = { over = 1, tint = [0.9, 0.9, 1.0] }",
        "[entities.right-snow]\nparent = \"right\"\nground = { over = 1, tint = [0.9, 0.9, 1.0], painted = \"land/broken.png\" }",
    );

    fs::write(driven.folder.join("land/broken.png"), b"not a png").expect("a file");
    fs::write(driven.folder.join("damaged.toml"), damaged).expect("a scene");
    driven.opens(&driven.folder.join("damaged.toml"));
    driven.stage.wait_for_what_is_coming();
    driven.editor.bench.tool = Tool::Shape;
    driven.editor.bench.shaping.across = 12.0;
    driven.holds("snow", Sculpt::Paint);
    driven.strokes(31.0, 0.0);

    assert_eq!(driven.painted("snow"), SNOW);
    assert!(driven.document().picture("land/broken.png").is_none());

    let missing = TWO_COVERED_LANDS.replace(
        "[entities.right-snow]\nparent = \"right\"\nground = { over = 1, tint = [0.9, 0.9, 1.0] }",
        "[entities.right-snow]\nparent = \"right\"\nground = { over = 1, tint = [0.9, 0.9, 1.0], painted = \"land/gone.png\" }",
    );

    fs::write(driven.folder.join("missing.toml"), missing).expect("a scene");
    driven.opens(&driven.folder.join("missing.toml"));
    driven.stage.wait_for_what_is_coming();
    driven.editor.bench.tool = Tool::Shape;
    driven.editor.bench.shaping.across = 12.0;
    driven.holds("snow", Sculpt::Paint);
    driven.strokes(31.0, 0.0);

    assert_eq!(driven.painted("snow"), SNOW);
    assert!(driven.document().picture("land/gone.png").is_none());

    let packed_file = "packs/border/land/right-snow.png";
    let packed = TWO_COVERED_LANDS.replace(
        "[entities.right-snow]\nparent = \"right\"\nground = { over = 1, tint = [0.9, 0.9, 1.0] }",
        &format!(
            "[entities.right-snow]\nparent = \"right\"\nground = {{ over = 1, tint = [0.9, 0.9, 1.0], painted = \"{packed_file}\" }}"
        ),
    );
    let project = A_PROJECT.replace("opens =", "packs = [\"border\"]\nopens =");
    let blank = Heights::made(SAMPLES, SAMPLES, |_, _| 0.0).as_png();

    fs::create_dir_all(driven.folder.join("packs")).expect("a folder");
    fs::write(driven.folder.join("project.toml"), project).expect("a project");
    Pack::written_with(
        &driven.folder.join("packs/border.laurus"),
        &[],
        &[
            (MANIFEST, PACK_MANIFEST.as_bytes()),
            ("land/right-snow.png", &blank),
        ],
    )
    .expect("a pack");
    fs::write(driven.folder.join("packed.toml"), packed).expect("a scene");
    driven.opens(&driven.folder.join("packed.toml"));
    driven.stage.wait_for_what_is_coming();
    driven.editor.bench.tool = Tool::Shape;
    driven.editor.bench.shaping.across = 12.0;
    driven.holds("snow", Sculpt::Paint);
    driven.strokes(31.0, 0.0);

    assert_eq!(driven.painted("snow"), SNOW);
    assert!(driven.document().picture(packed_file).is_none());
}

#[test]
fn a_held_neighbour_is_not_shaped_painted_or_pierced_over_the_border() {
    let Some(mut driven) =
        Driven::over_two_terrains_with("border-held-neighbour", TWO_COVERED_LANDS, |_| {})
    else {
        return;
    };

    driven
        .editor
        .bench
        .kept_back
        .turns_held(&[id("right")].into());

    driven.holds("hills", Sculpt::Raise);
    driven.strokes(31.0, 0.0);

    assert!(driven.document().picture(RIGHT).is_none());

    driven.holds("hills", Sculpt::Pierce);
    driven.strokes(31.0, 0.0);

    assert_eq!(driven.holes_of("hills"), PIERCED);
    assert_eq!(driven.holes_of("right"), "");

    driven.holds("snow", Sculpt::Paint);
    driven.strokes(31.0, 0.0);

    assert_eq!(driven.painted("snow"), SNOW);
    assert_eq!(driven.painted("right-snow"), "");

    driven
        .editor
        .bench
        .kept_back
        .turns_held(&[id("right")].into());
    driven
        .editor
        .bench
        .kept_back
        .turns_held(&[id("right-snow")].into());
    driven.holds("snow", Sculpt::Paint);
    driven.strokes(31.0, 0.0);

    assert_eq!(driven.painted("right-snow"), "");
}
