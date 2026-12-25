use std::fs;

use egui::{
    Pos2,
    accesskit::{Action, Role},
    pos2, vec2,
};
use glam::Vec3;
use laurus_asset::Plain;
use laurus_platform::{Key, Modifiers};
use laurus_scene::{Began, Channel, Keyed, MadeClip};

use super::{
    Driven,
    aloud::{labels, without_a_name},
    id,
    looks::WINDOWS,
};
use crate::{
    clipping::{Chosen, Whose},
    commands::SET_DOWN,
    dock::Pane,
    handles::Tool,
    look,
    panels::{
        bending::CURVES_OF_THE_VALUES,
        clips::{
            ADDS_A_MARK, COPIES_IT, CURVES_VIEW, MAKES_ONE_FROM, MAKES_ONE_FROM_NOTHING,
            ONLY_KEYED, REMOVES_IT, RULER, SETS_A_KEY, curves::CHOOSE_A_JOINT, rows::JOINTS,
        },
        timeline::{PAUSES, PLAYS, SNAPS},
    },
};

const FIGURE: &str = "laurus = \"scene\"
version = 1

[entities.figure]
model.file = \"figure.glb\"
motion.clip = \"stand\"

[entities.lamp]
place.at = [0.0, 3.0, 2.0]
lamp = { lumens = 4000.0 }

[entities.view]
place = { at = [0.0, 1.2, 3.4], pitch = -8.0 }
view = {}
";
const WAVE: &str = "laurus = \"clip\"
version = 1
lasts = 2.0

[joints.\"left arm\"]
turn = \"0 0 0 0\\n1 0 0 60\"

[joints.\"right arm\"]
turn = \"1 0 0 -60\"

[[marks]]
seconds = 0.5
tells = \"waved\"
";
const CONTROL: Modifiers = Modifiers {
    control: true,
    shift: false,
    alt: false,
    logo: false,
};
const LASTS: f32 = 2.0;
const LEFT_ARM: &str = "left arm";

impl Driven {
    fn opens_the_names(&mut self, clip: &str) {
        let above = self.within(RULER).top();
        let named = self
            .editor
            .face
            .said
            .iter()
            .rfind(|(text, within)| text == clip && within.bottom() <= above);
        let at = named.expect("the clip is named").1.center();

        self.click(at);
        self.goes_on(2);
    }

    fn stands_told(&mut self) -> String {
        let told = self.reads();
        let named = labels(&told)
            .into_iter()
            .find(|one| one.starts_with("View, "));

        named.expect("the view is told").to_owned()
    }

    fn with_clips(named: &str, clips: &[(&str, &str)]) -> Option<Self> {
        let mut driven = Self::with(named, |folder| {
            let made = folder.join("figure.clips");

            fs::create_dir_all(&made).expect("a folder");
            fs::write(folder.join("figure.glb"), Plain::Figure.as_glb()).expect("a model");
            fs::write(folder.join("scene.toml"), FIGURE).expect("a scene");

            for (name, clip) in clips {
                fs::write(made.join(format!("{name}.toml")), clip).expect("a clip");
            }
        })?;

        driven.stage.wait_for_what_is_coming();
        driven.editor.brings_up(Some(Pane::Clips));
        driven.editor.choose("figure").expect("it is there");
        driven.goes_on(4);

        Some(driven)
    }

    fn clip(&self) -> MadeClip {
        let opened = self.editor.bench.clipping.opened.as_ref();
        let file = opened.expect("a clip is open").file();

        MadeClip::clone(self.document().clip(&file).expect("the clip"))
    }

    fn on_the_ruler_of_the_clip(&self, seconds: f32) -> Pos2 {
        let ruler = self.within(RULER);
        let across = LASTS * 1.05;
        let share = (seconds + LASTS * 0.01) / across;

        pos2(
            ruler.left() + share * (ruler.width() - look::PAD),
            ruler.center().y,
        )
    }

    fn on_the_row_of(&self, joint: &str, seconds: f32) -> Pos2 {
        let ruler = self.within(RULER);
        let said = self.editor.face.said.iter().find(|(text, within)| {
            text == joint && within.top() >= ruler.bottom() && within.right() <= ruler.left()
        });
        let (_, said) = said.unwrap_or_else(|| panic!("{joint} is not among {:?}", self.said()));

        pos2(self.on_the_ruler_of_the_clip(seconds).x, said.center().y)
    }

    fn turns_of(&self, joint: &str) -> Vec<(f64, [f64; 3])> {
        let clip = self.clip();
        let turned = clip.joints.get(joint).map(|keyed| {
            keyed
                .keys(Channel::Turn)
                .iter()
                .map(|key| match key.is {
                    Keyed::Three(three) => (key.at, three),
                    _ => panic!("a turn is three numbers"),
                })
                .collect()
        });

        turned.unwrap_or_default()
    }

    fn stands(&self, joint: &str) -> Vec3 {
        let clips = self.stage.clips_of("figure.glb").expect("the clips");
        let joint = clips.as_it_came().joint_named(joint).expect("a joint");
        let joints = self.stage.joints_of(&id("figure")).expect("it stands");

        joints[joint].translation.into()
    }
}

#[test]
fn a_clip_is_begun_from_nothing_keyed_saved_and_undone() {
    let Some(mut driven) = Driven::with_clips("clips-begun", &[]) else {
        return;
    };
    let file = driven
        .document()
        .path()
        .with_file_name("figure.clips")
        .join("clip.toml");

    driven.click_on(MAKES_ONE_FROM_NOTHING);
    driven.goes_on(3);

    assert_eq!(driven.clip(), MadeClip::from_nothing(1.0));
    assert!(!file.exists());

    let arm = driven.on_the_row_of(LEFT_ARM, 0.0);

    driven.click(pos2(driven.within(RULER).left() - look::SPACE * 2.0, arm.y));
    driven.goes_on(1);

    assert_eq!(
        driven.editor.bench.clipping.joint.as_deref(),
        Some(LEFT_ARM)
    );

    driven.click_on(SETS_A_KEY);
    driven.goes_on(2);

    assert_eq!(driven.turns_of(LEFT_ARM).len(), 1);

    driven.press_with_control(Key::KeyS);
    driven.goes_on_until(|driven| !driven.document().is_unsaved());

    let written = fs::read_to_string(&file).expect("the clip");

    assert_eq!(MadeClip::read(&written).expect("a clip"), driven.clip());

    driven.press_with_control(Key::KeyZ);
    driven.press_with_control(Key::KeyZ);
    driven.goes_on(2);

    assert!(driven.editor.bench.clipping.opened.is_none());
    assert!(driven.finds(MAKES_ONE_FROM_NOTHING).is_some());
}

#[test]
fn a_clip_is_made_from_one_the_model_came_with_and_from_a_copy_of_itself() {
    let Some(mut driven) = Driven::with_clips("clips-from", &[]) else {
        return;
    };

    driven.click_on(MAKES_ONE_FROM);
    driven.goes_on(2);
    driven.click_on("walk");
    driven.goes_on(3);

    let opened = |driven: &Driven| driven.editor.bench.clipping.opened.clone();

    assert_eq!(
        opened(&driven).map(|opened| opened.clip),
        Some("walk 2".into())
    );
    assert_eq!(driven.clip(), MadeClip::from_a_clip("walk"));

    driven.opens_the_names("walk 2");
    driven.click_on(COPIES_IT);
    driven.goes_on(3);

    assert_eq!(
        opened(&driven).map(|opened| opened.clip),
        Some("walk 2 2".into())
    );
    assert_eq!(driven.clip(), MadeClip::from_a_clip("walk"));

    driven.opens_the_names("walk 2 2");
    driven.click_on(REMOVES_IT);
    driven.goes_on(3);

    assert_eq!(
        opened(&driven).map(|opened| opened.clip),
        Some("walk 2".into())
    );
}

#[test]
fn scrubbing_poses_the_model_as_the_clip_has_it_and_changes_nothing_of_the_scene() {
    let Some(mut driven) = Driven::with_clips("clips-scrubs", &[("wave", WAVE)]) else {
        return;
    };
    let scene = driven.document().scene().clone();

    driven.click(driven.on_the_ruler_of_the_clip(0.0));
    driven.goes_on(3);

    let begins = driven.stands("left hand");

    driven.click(driven.on_the_ruler_of_the_clip(1.0));
    driven.goes_on(3);

    let raised = driven.stands("left hand");

    assert!((driven.editor.bench.clipping.at - 1.0).abs() < 0.02);
    assert!((raised.y - begins.y).abs() > 0.3, "{begins} {raised}");
    assert_eq!(driven.document().scene(), &scene);
    assert_eq!(driven.document().can_undo(), None);
}

#[test]
fn a_clip_plays_round_from_where_it_is_and_halts_where_it_got_to() {
    let Some(mut driven) = Driven::with_clips("clips-plays", &[("wave", WAVE)]) else {
        return;
    };

    driven.click(driven.on_the_ruler_of_the_clip(1.9));
    driven.goes_on(1);

    let began = driven.editor.bench.clipping.at;

    driven.click_on(PLAYS);
    driven.goes_on(20);

    let went = driven.editor.bench.clipping.at;

    assert!(went < began, "{began} {went}");

    driven.click_on(PAUSES);
    driven.goes_on(1);

    let halted = driven.editor.bench.clipping.at;

    driven.goes_on(5);

    assert_eq!(driven.editor.bench.clipping.at, halted);
    assert!(driven.editor.bench.clipping.stands);
}

#[test]
fn a_key_is_dragged_along_its_row_and_the_row_of_all_drags_every_joint_at_once() {
    let Some(mut driven) = Driven::with_clips("clips-drags", &[("wave", WAVE)]) else {
        return;
    };
    let before = driven.clip();

    driven.click_on(SNAPS);
    driven.drag(
        driven.on_the_row_of(LEFT_ARM, 1.0),
        driven.on_the_row_of(LEFT_ARM, 1.5),
    );
    driven.goes_on(2);

    let moved = driven.turns_of(LEFT_ARM);

    assert!((moved[1].0 - 1.5).abs() < 0.03, "{moved:?}");
    assert_eq!(driven.turns_of("right arm")[0].0, 1.0);

    driven.press_with_control(Key::KeyZ);
    driven.goes_on(1);

    assert_eq!(driven.clip(), before);

    driven.drag(
        driven.on_the_row_of("All joints", 1.0),
        driven.on_the_row_of("All joints", 1.5),
    );
    driven.goes_on(2);

    let [left, right] = [LEFT_ARM, "right arm"].map(|arm| driven.turns_of(arm));

    assert!((left[1].0 - 1.5).abs() < 0.03, "{left:?}");
    assert_eq!(left[1].0, right[0].0);
}

#[test]
fn keys_are_copied_eased_put_down_at_the_playhead_and_removed() {
    let Some(mut driven) = Driven::with_clips("clips-copies", &[("wave", WAVE)]) else {
        return;
    };

    driven.click(driven.on_the_row_of("All joints", 1.0));
    driven.goes_on(1);

    assert!(matches!(
        &driven.editor.bench.clipping.chosen,
        Some(Chosen::Keys {
            whose: Whose::All,
            at: 1000
        })
    ));

    let copied = driven.editor.bench.keys_copied().expect("keys");

    driven.click(driven.on_the_ruler_of_the_clip(1.5));
    driven.goes_on(1);

    let at = driven.editor.bench.clipping.at;

    driven.editor.bench.paste(&copied);
    driven.goes_on(2);

    assert_eq!(driven.turns_of(LEFT_ARM)[2], (at, [0.0, 0.0, 60.0]));
    assert_eq!(driven.turns_of("right arm")[1], (at, [0.0, 0.0, -60.0]));

    driven.click(driven.on_the_row_of(LEFT_ARM, 1.0));
    driven.goes_on(1);
    driven.press(Key::Delete);
    driven.goes_on(1);

    assert_eq!(driven.turns_of(LEFT_ARM).len(), 2);
    assert_eq!(driven.turns_of("right arm").len(), 2);
    assert!(
        driven
            .document()
            .scene()
            .entities
            .contains_key(&id("figure"))
    );
}

#[test]
fn a_joint_shown_as_curves_is_moved_and_bent_each_in_one_step() {
    let Some(mut driven) = Driven::with_clips("clips-curves", &[("wave", WAVE)]) else {
        return;
    };
    let before = driven.clip();

    driven.click_on(CURVES_VIEW);
    driven.goes_on(2);

    assert!(driven.editor.panels.clips.shows_curves());
    assert!(
        driven.finds(CHOOSE_A_JOINT).is_some(),
        "{:?}",
        driven.said()
    );

    driven.click_on(CURVES_VIEW);
    driven.goes_on(1);
    driven.click(driven.on_the_row_of(LEFT_ARM, 1.0));
    driven.click_on(CURVES_VIEW);
    driven.goes_on(2);

    assert!(driven.finds(CURVES_OF_THE_VALUES).is_some());

    driven.asks_of("X at 1.00 s", Action::Click);
    driven.press_with_control(Key::ArrowLeft);
    driven.goes_on(1);

    assert_eq!(driven.turns_of(LEFT_ARM)[1].0, 0.9);

    driven.press_with_control(Key::KeyZ);
    driven.goes_on(1);

    assert_eq!(driven.clip(), before);
}

#[test]
fn a_mark_is_added_at_the_playhead_and_dragged() {
    let Some(mut driven) = Driven::with_clips("clips-marks", &[("wave", WAVE)]) else {
        return;
    };

    driven.click(driven.on_the_ruler_of_the_clip(1.0));
    driven.goes_on(1);
    driven.click_on(ADDS_A_MARK);
    driven.goes_on(1);

    let [_, added] = driven.clip().marks.try_into().expect("two marks");

    assert!((added.seconds - 1.0).abs() < 0.02);

    driven.click_on(SNAPS);
    driven.drag(
        driven.on_the_row_of("Marks", 0.5),
        driven.on_the_row_of("Marks", 1.4),
    );
    driven.goes_on(2);

    let marks = driven.clip().marks;

    assert!((marks[0].seconds - 1.4).abs() < 0.03, "{marks:?}");
    assert_eq!(marks[0].tells, "waved");
}

#[test]
fn every_joint_and_key_is_gone_through_and_moved_by_keys() {
    let Some(mut driven) = Driven::with_clips("clips-keys", &[("wave", WAVE)]) else {
        return;
    };

    driven.click_on(ONLY_KEYED);
    driven.goes_on(1);
    driven.click(driven.on_the_row_of("All joints", 1.0));
    driven.goes_on(1);

    driven.press(Key::ArrowDown);
    driven.goes_on(1);

    assert_eq!(
        driven.editor.bench.clipping.chosen,
        Some(Chosen::Keys {
            whose: Whose::Joint(LEFT_ARM.to_owned()),
            at: 1000
        })
    );

    for _ in 0..3 {
        driven.press_with(CONTROL, Key::ArrowRight);
        driven.goes_on(1);
    }

    assert_eq!(driven.turns_of(LEFT_ARM)[1], (1.3, [0.0, 0.0, 60.0]));

    driven.press(Key::ArrowLeft);
    driven.goes_on(1);
    driven.press(Key::Delete);
    driven.goes_on(1);

    assert_eq!(driven.turns_of(LEFT_ARM), [(1.3, [0.0, 0.0, 60.0])]);
    assert!(driven.finds(JOINTS).is_some());
}

#[test]
fn a_clip_that_cannot_be_read_says_why_and_is_not_written_over() {
    const BROKEN: &str = "laurus = \"clip\"\nversion = 1\nlasts = -4\n";

    let Some(mut driven) = Driven::with_clips("clips-broken", &[("wave", BROKEN)]) else {
        return;
    };

    assert!(driven.finds("This clip cannot be opened").is_some());

    driven.press_with_control(Key::KeyS);
    driven.goes_on(5);

    let written = driven
        .document()
        .path()
        .with_file_name("figure.clips")
        .join("wave.toml");

    assert_eq!(fs::read_to_string(written).expect("the clip"), BROKEN);
}

#[test]
fn the_pane_fits_every_window_with_a_clip_open() {
    let Some(mut driven) = Driven::with_clips("clips-fits", &[("wave", WAVE)]) else {
        return;
    };

    driven.click(driven.on_the_row_of(LEFT_ARM, 1.0));
    driven.goes_on(1);

    for (size, scale) in WINDOWS {
        for _ in 0..3 {
            driven.frame_at(&[], size, scale);
        }

        assert!(driven.finds(RULER).is_some(), "{size:?}");
    }
}

#[test]
fn a_clip_shown_stands_still_however_many_frames_go_by() {
    let Some(mut driven) = Driven::with_clips("clips-goes", &[("wave", WAVE)]) else {
        return;
    };

    driven.editor.bench.clipping.at = 0.75;
    driven.editor.bench.clipping.stands = true;
    driven.goes_on(3);

    let shown = driven.stands("left hand");

    driven.goes_on(7);

    assert_eq!(driven.stands("left hand"), shown);
    assert!(matches!(driven.clip().origin, Began::Nothing { lasts } if lasts == 2.0));
}

fn posing(named: &str) -> Option<Driven> {
    let mut driven = Driven::with_clips(named, &[("wave", WAVE)])?;

    driven.click(driven.on_the_ruler_of_the_clip(0.5));
    driven.goes_on(4);

    Some(driven)
}

#[test]
fn a_hand_pulled_in_the_view_takes_its_arm_along_and_is_keyed_once_where_the_playhead_is() {
    let Some(mut driven) = posing("clips-pulls") else {
        return;
    };
    let at = driven.editor.bench.clipping.at;
    let before = driven.clip();
    let foot = driven.stands("left foot");
    let hand = driven.stands("left hand");

    let from = driven.shown(hand.as_dvec3());

    driven.drag(from, from + vec2(-40.0, -30.0));
    driven.goes_on(3);

    let raised = driven.stands("left hand");
    let shown = driven.shown(raised.as_dvec3());

    assert!(
        shown.distance(from + vec2(-40.0, -30.0)) < 4.0,
        "{shown:?} {from:?} {hand} {raised}"
    );
    assert!(driven.stands("left foot").distance(foot) < 1e-4);
    assert_eq!(
        driven.editor.bench.clipping.joint.as_deref(),
        Some("left hand")
    );

    for joint in [LEFT_ARM, "left forearm", "left hand"] {
        let keyed = driven.turns_of(joint);

        assert_eq!(
            keyed.iter().filter(|(moment, _)| *moment == at).count(),
            1,
            "{joint}"
        );
    }

    driven.press_with_control(Key::KeyZ);
    driven.goes_on(3);

    assert_eq!(driven.clip(), before);
    assert!(driven.stands("left hand").distance(hand) < 1e-4);

    driven.drag(from, from + vec2(-40.0, 25.0));
    driven.goes_on(3);

    let lowered = driven.shown(driven.stands("left hand").as_dvec3());

    assert!(
        lowered.distance(from + vec2(-40.0, 25.0)) < 4.0,
        "{lowered:?}"
    );
}

#[test]
fn a_pull_given_up_leaves_the_clip_as_it_was_and_a_click_only_takes_a_joint() {
    let Some(mut driven) = posing("clips-gives-up") else {
        return;
    };
    let before = driven.clip();
    let scene = driven.document().scene().clone();
    let head = driven.shown(driven.stands("head").as_dvec3());

    driven.click(head);
    driven.goes_on(1);

    assert_eq!(driven.editor.bench.clipping.joint.as_deref(), Some("head"));
    assert_eq!(driven.clip(), before);

    driven.click(head + vec2(180.0, 0.0));
    driven.goes_on(1);

    assert_eq!(driven.editor.bench.clipping.joint, None);
    assert_eq!(driven.editor.bench.foremost, Some(id("figure")));
    assert_eq!(driven.clip(), before);
    assert_eq!(driven.document().scene(), &scene);
}

#[test]
fn a_joint_is_turned_and_hips_are_moved_by_keys_and_what_is_posed_is_told() {
    let Some(mut driven) = posing("clips-by-keys") else {
        return;
    };

    driven.editor.bench.clipping.joint = Some("left forearm".to_owned());
    driven.editor.bench.tool = Tool::Turn;
    driven.goes_on(1);

    let told = driven.stands_told();

    assert!(
        told.starts_with("View, posing left forearm of wave at 0.5"),
        "{told}"
    );

    let hand = driven.stands("left hand");

    driven.asks_of(&told, Action::Focus);
    driven.press_with(CONTROL, Key::ArrowRight);
    driven.press_with(CONTROL, Key::ArrowRight);
    driven.goes_on(2);

    assert_eq!(driven.turns_of("left forearm").len(), 1);
    assert!(driven.stands("left hand").distance(hand) > 0.05);

    driven.editor.bench.clipping.joint = Some("hips".to_owned());
    driven.editor.bench.tool = Tool::Move;

    let hips = driven.stands("hips");

    driven.press_with(CONTROL, Key::ArrowRight);
    driven.goes_on(2);

    let moved = driven.stands("hips") - hips;

    assert!((moved - Vec3::X * 0.25).length() < 1e-3, "{moved}");
}

#[test]
fn a_model_whose_joint_is_posed_is_not_set_down() {
    let Some(mut driven) = posing("clips-stay-put") else {
        return;
    };

    driven.editor.bench.chosen = [id("figure")].into();

    assert!(!SET_DOWN.is_possible(&driven.editor.bench));

    driven.editor.bench.clipping.lets_go();

    assert!(SET_DOWN.is_possible(&driven.editor.bench));
}

#[test]
fn a_pose_is_mirrored_to_the_other_side() {
    let Some(mut driven) = posing("clips-mirrors") else {
        return;
    };
    let from = driven.shown(driven.stands("left hand").as_dvec3());

    driven.drag(from, from + vec2(20.0, -70.0));
    driven.goes_on(2);
    driven.editor.bench.clipping.joint = Some(LEFT_ARM.to_owned());
    driven.goes_on(1);
    driven.editor.bench.mirrors_the_pose(&driven.stage);
    driven.goes_on(3);

    let left = driven.stands("left hand");
    let right = driven.stands("right hand");

    assert!(
        right.distance(Vec3::new(-left.x, left.y, left.z)) < 5e-3,
        "{left} {right}"
    );
    assert!(driven.document().can_undo().is_some());
}

#[test]
fn everything_in_the_pane_that_can_be_gone_to_has_a_name() {
    let Some(mut driven) = posing("clips-names") else {
        return;
    };

    for at in [
        driven.on_the_row_of(LEFT_ARM, 1.0),
        driven.on_the_row_of("Marks", 0.5),
    ] {
        driven.click(at);
        driven.goes_on(1);

        let told = driven.reads();
        let below = f64::from(driven.within(RULER).top() - look::CONTROL);

        let nameless: Vec<_> = without_a_name(&told)
            .into_iter()
            .filter(|node| node.role() != Role::ScrollBar)
            .filter(|node| node.bounds().is_some_and(|bounds| bounds.y0 >= below))
            .map(|node| (node.role(), node.bounds()))
            .collect();

        assert!(nameless.is_empty(), "{nameless:?}");
    }
}

#[test]
fn a_held_model_is_not_posed_by_hand_or_by_a_command() {
    let Some(mut driven) = posing("clips-held") else {
        return;
    };
    let from = driven.shown(driven.stands("left hand").as_dvec3());
    let stood = driven.stands("left hand");

    driven
        .editor
        .bench
        .kept_back
        .turns_held(&[id("figure")].into());
    driven.drag(from, from + vec2(20.0, -70.0));
    driven.goes_on(2);
    driven.editor.bench.clipping.joint = Some(LEFT_ARM.to_owned());
    driven.editor.bench.mirrors_the_pose(&driven.stage);
    driven.goes_on(2);

    assert!(driven.stands("left hand").distance(stood) < 1e-3);
    assert!(
        driven
            .said()
            .iter()
            .any(|said| said.contains("is held in place"))
    );
}
