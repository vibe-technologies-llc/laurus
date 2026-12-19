use std::{collections::BTreeMap, sync::Arc};

use bevy_ecs::{
    change_detection::{DetectChangesMut, Mut},
    component::Component,
    entity::Entity,
    hierarchy::ChildOf,
    query::Without,
    resource::Resource,
    world::World,
};
use glam::{Affine3A, Mat3};
use laurus_asset::{Playing, Rig};
use laurus_render::Pose;
use laurus_scene::{Clock, Kind, Model, Place};
use laurus_script::{Call, Refusal, Said, Takes, Verb};
use rayon::prelude::*;

use crate::verbs::tells_it_and_all_above;

const MOST_BLENDED: usize = 4;

pub const VERBS: &[Verb] = &[
    Verb {
        name: "clips",
        takes: &[("entity", Takes::Entity)],
        does: |world, call| {
            Ok(rig_of(world, call)?.map_or(Said::Nothing, |rig| {
                Said::List(
                    rig.clips
                        .iter()
                        .map(|clip| Said::Text(clip.name.clone()))
                        .collect(),
                )
            }))
        },
    },
    Verb {
        name: "lasts",
        takes: &[("entity", Takes::Entity), ("clip", Takes::Text)],
        does: |world, call| {
            let clip = call.text(1)?;
            let lasts = rig_of(world, call)?
                .and_then(|rig| rig.clip_named(clip).map(|clip| rig.clips[clip].seconds));

            Ok(lasts.map_or(Said::Nothing, |seconds| Said::Number(f64::from(seconds))))
        },
    },
];

laurus_scene::part! {
    "motion" => Motion {
        clip: String = String::new(), Kind::Text;
        plays: bool = true, Kind::Flag;
        loops: bool = true, Kind::Flag;
        pace: f32 = 1.0, Kind::number(-100.0, 100.0, "×");
        seconds: f32 = 0.0, Kind::number(0.0, 1e6, "s");
        blends_over: f32 = 0.2, Kind::number(0.0, 60.0, "s");
    }
}

laurus_scene::part! {
    "grip" => Grip {
        joint: String = String::new(), Kind::Text;
    }
}

laurus_scene::part! {
    "mark" => Mark {
        clip: String = String::new(), Kind::Text;
        seconds: f32 = 0.0, Kind::number(0.0, 1e6, "s");
        tells: String = String::new(), Kind::Text;
    }
}

#[derive(Clone, Debug, Default, PartialEq, Resource)]
pub struct HeldAt(pub Option<(Entity, f32)>);

#[derive(Clone, Copy, Debug, PartialEq)]
struct Passage {
    from: f32,
    by: f32,
    lasts: f32,
    loops: bool,
    has_just_begun: bool,
}

#[derive(Clone, Debug, Default, Resource)]
pub struct Rigs(Arc<BTreeMap<String, Arc<Rig>>>);

#[derive(Clone, Debug, PartialEq)]
struct Layer {
    clip: String,
    seconds: f32,
    pace: f32,
    loops: bool,
    share: f32,
}

#[derive(Debug, Default, Component)]
pub struct Posture {
    file: String,
    rig: Arc<Rig>,
    layers: Vec<Layer>,
    left_at: f32,
    stands: Vec<Affine3A>,
    poses: Vec<Pose>,
    passage: Option<Passage>,
}

fn rig_of(world: &World, call: &Call<'_>) -> Result<Option<Arc<Rig>>, Refusal> {
    let entity = call.entity(0)?;

    Ok(world
        .get::<Model>(entity)
        .and_then(|model| world.resource::<Rigs>().of(&model.file)))
}

impl Rigs {
    pub fn is(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    pub fn of(&self, file: &str) -> Option<Arc<Rig>> {
        self.0.get(file).cloned()
    }

    pub fn keep(&mut self, file: &str, rig: &mut Arc<Rig>) {
        match self.0.get(file) {
            Some(held) if **held == **rig => *rig = Arc::clone(held),
            _ if rig.is_empty() => self.let_go(file),

            _ => {
                Arc::make_mut(&mut self.0).insert(file.to_owned(), Arc::clone(rig));
            }
        }
    }

    pub fn let_go(&mut self, file: &str) {
        if self.0.contains_key(file) {
            Arc::make_mut(&mut self.0).remove(file);
        }
    }
}

fn gone_on(seconds: f32, by: f32, lasts: f32, loops: bool) -> (f32, bool) {
    let on = seconds + by;

    if loops && lasts > 0.0 {
        return (on.rem_euclid(lasts).min(lasts), false);
    }

    let has_ended = (by > 0.0 && on >= lasts) || (by < 0.0 && on <= 0.0);

    (on.clamp(0.0, lasts), has_ended)
}

impl Passage {
    fn comes_by(&self, moment: f32) -> bool {
        if moment > self.lasts {
            return false;
        }

        if self.has_just_begun && moment.total_cmp(&self.from).is_eq() {
            return true;
        }

        let far = self.by.abs();
        let ahead = if self.by < 0.0 {
            self.from - moment
        } else {
            moment - self.from
        };

        if ahead > 0.0 {
            return ahead <= far;
        }

        self.loops && self.lasts > 0.0 && far > 0.0 && ahead + self.lasts <= far
    }
}

impl Layer {
    fn of(motion: &Motion, share: f32) -> Self {
        Self {
            clip: motion.clip.clone(),
            seconds: motion.seconds,
            pace: motion.pace,
            loops: motion.loops,
            share,
        }
    }
}

impl Posture {
    fn of(file: &str, rig: &Arc<Rig>) -> Self {
        Self {
            file: file.to_owned(),
            rig: Arc::clone(rig),
            ..Self::default()
        }
    }

    pub fn is_of(&self, file: &str, rig: &Arc<Rig>) -> bool {
        self.file == file && Arc::ptr_eq(&self.rig, rig)
    }

    fn lasts(&self, clip: &str) -> Option<f32> {
        self.rig
            .clip_named(clip)
            .map(|clip| self.rig.clips[clip].seconds)
    }

    fn takes_up(&mut self, motion: &mut Motion) {
        if !motion.clip.is_empty() && self.lasts(&motion.clip).is_none() {
            let there_are: Vec<&str> = self
                .rig
                .clips
                .iter()
                .map(|clip| clip.name.as_str())
                .collect();

            tracing::warn!(clip = motion.clip, ?there_are, "a model has no such clip");
        }

        let begins_anew =
            !self.layers.is_empty() && motion.seconds.total_cmp(&self.left_at).is_eq();

        if begins_anew {
            motion.seconds = if motion.pace < 0.0 {
                self.lasts(&motion.clip).unwrap_or(0.0)
            } else {
                0.0
            };
        }

        let is_sudden = self.layers.is_empty() || motion.blends_over <= 0.0;

        self.layers
            .push(Layer::of(motion, if is_sudden { 1.0 } else { 0.0 }));

        let past_the_most = self.layers.len().saturating_sub(MOST_BLENDED);

        self.layers.drain(..past_the_most);
    }

    fn goes_on(&mut self, motion: &mut Motion, passed: f32) {
        let has_just_begun = self
            .layers
            .last()
            .is_none_or(|last| last.clip != motion.clip);

        if has_just_begun {
            self.takes_up(motion);
        }

        let lasts = self.lasts(&motion.clip);

        self.passage = None;

        if let (true, Some(lasts)) = (motion.plays, lasts) {
            self.passage = Some(Passage {
                from: motion.seconds,
                by: motion.pace * passed,
                lasts,
                loops: motion.loops,
                has_just_begun,
            });

            let (seconds, has_ended) =
                gone_on(motion.seconds, motion.pace * passed, lasts, motion.loops);

            motion.seconds = seconds;
            motion.plays = !has_ended;
        }

        let rig = Arc::clone(&self.rig);
        let under = self.layers.len().saturating_sub(1);

        for layer in &mut self.layers[..under] {
            if let Some(clip) = rig.clip_named(&layer.clip) {
                layer.seconds = gone_on(
                    layer.seconds,
                    layer.pace * passed,
                    rig.clips[clip].seconds,
                    layer.loops,
                )
                .0;
            }
        }

        if let Some(top) = self.layers.last_mut() {
            let share = if motion.blends_over > 0.0 {
                (top.share + passed / motion.blends_over).min(1.0)
            } else {
                1.0
            };

            *top = Layer::of(motion, share);

            if share >= 1.0 {
                self.layers.drain(..under);
            }
        }

        self.left_at = motion.seconds;
    }

    fn holds_still(&mut self, motion: &Motion, at: Option<f32>) {
        let held = Layer {
            seconds: at.unwrap_or(motion.seconds),
            ..Layer::of(motion, 1.0)
        };

        self.passage = None;
        self.layers = vec![held];
        self.left_at = motion.seconds;
    }

    fn follows(&mut self, motion: Option<Mut<'_, Motion>>, passed: Passing) {
        let before = self.layers.clone();

        if let Some(mut motion) = motion {
            let mut moved = motion.clone();

            match passed {
                Passing::By(passed) => self.goes_on(&mut moved, passed),
                Passing::Still { at } => self.holds_still(&moved, at),
            }

            motion.set_if_neq(moved);
        } else {
            self.passage = None;
            self.layers.clear();
        }

        if self.stands.is_empty() || self.layers != before {
            self.stands();
        }
    }

    fn playing(&self) -> Vec<Playing> {
        let mut left = 1.0;

        self.layers
            .iter()
            .enumerate()
            .rev()
            .filter_map(|(depth, layer)| {
                let share = if depth == 0 { left } else { layer.share * left };

                left -= share;

                Some(Playing {
                    clip: self.rig.clip_named(&layer.clip)?,
                    seconds: layer.seconds,
                    share,
                })
            })
            .collect()
    }

    fn stands(&mut self) {
        self.stands = self.rig.stands(&self.playing());
        self.poses = (0..self.rig.skins.len())
            .map(|skin| Pose::of(self.rig.bends(skin, &self.stands)))
            .collect();
    }

    pub fn pose(&self, skin: u32) -> Option<&Pose> {
        self.poses.get(skin as usize)
    }

    pub fn joint(&self, joint: u32) -> Option<&Affine3A> {
        self.stands.get(joint as usize)
    }
}

pub fn at_rest(rig: &Rig) -> Vec<Pose> {
    let stands = rig.stands(&[]);

    (0..rig.skins.len())
        .map(|skin| Pose::of(rig.bends(skin, &stands)))
        .collect()
}

#[derive(Clone, Copy, Debug)]
enum Passing {
    By(f32),
    Still { at: Option<f32> },
}

fn move_on(world: &mut World, passed: Option<f32>) {
    let rigs = world.resource::<Rigs>().clone();

    if rigs.0.is_empty() {
        return;
    }

    let mut unposed = world.query_filtered::<(Entity, &Model), Without<Posture>>();

    let unposed: Vec<(Entity, Posture)> = unposed
        .iter(world)
        .filter_map(|(entity, model)| {
            Some((entity, Posture::of(&model.file, &rigs.of(&model.file)?)))
        })
        .collect();

    for (entity, posture) in unposed {
        world.entity_mut(entity).insert(posture);
    }

    let held = world.resource::<HeldAt>().0;
    let mut moving = world.query::<(Entity, &Model, Option<&mut Motion>, &mut Posture)>();

    moving
        .iter_mut(world)
        .collect::<Vec<_>>()
        .into_par_iter()
        .for_each(|(entity, model, motion, mut posture)| {
            let Some(rig) = rigs.of(&model.file) else {
                return;
            };

            if !posture.is_of(&model.file, &rig) {
                *posture = Posture::of(&model.file, &rig);
            }

            let passing = passed.map_or_else(
                || Passing::Still {
                    at: held
                        .filter(|(of, _)| *of == entity)
                        .map(|(_, seconds)| seconds),
                },
                Passing::By,
            );

            posture.follows(motion, passing);
        });

    what_is_gripped_follows(world);
}

fn marks_are_told(world: &mut World) {
    let mut marks = world.query::<(Entity, &Mark, &ChildOf)>();

    let mut come_by: Vec<(f32, Entity, String)> = marks
        .iter(world)
        .filter_map(|(entity, mark, above)| {
            let posture = world.get::<Posture>(above.parent())?;
            let passage = posture.passage?;
            let playing = &posture.layers.last()?.clip;

            let is_come_by =
                (mark.clip.is_empty() || mark.clip == *playing) && passage.comes_by(mark.seconds);

            is_come_by.then(|| (mark.seconds, entity, mark.tells.clone()))
        })
        .collect();

    come_by.sort_by(|(one, of_one, _), (other, of_other, _)| {
        one.total_cmp(other).then_with(|| of_one.cmp(of_other))
    });

    for (_, mark, tells) in come_by {
        tells_it_and_all_above(world, mark, &tells);
    }
}

fn what_is_gripped_follows(world: &mut World) {
    let mut gripping = world.query::<(Entity, &Grip, &ChildOf, Option<&Place>)>();

    let moved: Vec<(Entity, Place)> = gripping
        .iter(world)
        .filter_map(|(entity, grip, above, place)| {
            let posture = world.get::<Posture>(above.parent())?;
            let joint = posture.rig.joint_named(&grip.joint)?;

            let stands = place_at(posture.stands.get(joint)?);

            (place != Some(&stands)).then_some((entity, stands))
        })
        .collect();

    for (entity, stands) in moved {
        world.entity_mut(entity).insert(stands);
    }
}

fn place_at(stands: &Affine3A) -> Place {
    let (size, turned, at) = stands.to_scale_rotation_translation();
    let scale = size.abs().element_sum() / 3.0;

    Place {
        at: at.as_dvec3().to_array(),
        scale: if scale.is_finite() && scale > 0.0 {
            scale
        } else {
            1.0
        },
        ..Place::default()
    }
    .turned_to(Mat3::from_quat(turned))
}

pub fn motions_go_on(world: &mut World) {
    let passed = world.resource::<Clock>().seconds();

    move_on(world, Some(passed));
    marks_are_told(world);
}

pub fn motions_hold_still(world: &mut World) {
    move_on(world, None);
}

#[cfg(test)]
mod tests {
    use std::{sync::Arc, time::Duration};

    use bevy_ecs::{entity::Entity, hierarchy::ChildOf};
    use glam::{Affine3A, Vec3};
    use laurus_asset::{Between, Clip, Joint, Keys, Rig, Skin, Track, rows_of};
    use laurus_scene::{Model, Place, Scene, Standing};
    use laurus_script::{Faults, Script, Scripts};

    use super::{Grip, HeldAt, Mark, Motion, Passage, Posture, Rigs};
    use crate::game::Game;

    const A_TENTH: Duration = Duration::from_millis(100);
    const FILE: &str = "arm.glb";

    fn clip(name: &str, seconds: f32, ends_at: Vec3) -> Clip {
        Clip {
            name: name.to_owned(),
            seconds,
            tracks: vec![Track {
                joint: 0,
                between: Between::Straight,
                seconds: vec![0.0, seconds],
                keys: Keys::Places(vec![[0.0; 3], ends_at.to_array()]),
            }],
        }
    }

    fn sliding() -> Rig {
        let rows = rows_of(&Affine3A::IDENTITY);

        Rig {
            joints: vec![Joint {
                name: "hand".to_owned(),
                under: None,
                rows,
            }],
            skins: vec![Skin {
                joints: vec![0],
                into_the_joints: vec![rows],
            }],
            clips: vec![
                clip("out", 4.0, Vec3::X * 4.0),
                clip("up", 1.0, Vec3::Y * 10.0),
            ],
        }
    }

    fn with_an_arm(motion: Motion) -> (Game, Entity, Entity) {
        let mut game = Game::default();

        game.world
            .resource_mut::<Rigs>()
            .keep(FILE, &mut Arc::new(sliding()));
        game.begin(&Scene::default()).expect("it begins");

        let arm = game
            .world
            .spawn((
                Model {
                    file: FILE.to_owned(),
                    ..Model::default()
                },
                Place {
                    at: [10.0, 0.0, 0.0],
                    ..Place::default()
                },
                Standing::default(),
                motion,
            ))
            .id();
        let held = game
            .world
            .spawn((
                Grip {
                    joint: "hand".to_owned(),
                },
                Place::default(),
                Standing::default(),
                ChildOf(arm),
            ))
            .id();

        (game, arm, held)
    }

    fn playing(clip: &str) -> Motion {
        Motion {
            clip: clip.to_owned(),
            ..Motion::default()
        }
    }

    fn advanced(game: &mut Game, frames: usize) {
        for _ in 0..frames {
            game.advance(A_TENTH);
        }
    }

    fn hand(game: &Game, arm: Entity) -> Vec3 {
        game.world
            .get::<Posture>(arm)
            .and_then(|posture| posture.joint(0))
            .expect("a hand")
            .translation
            .into()
    }

    fn is_near(found: Vec3, wanted: Vec3) -> bool {
        found.distance(wanted) < 1e-3
    }

    #[test]
    fn a_clip_goes_round_and_what_grips_a_joint_goes_with_it() {
        let (mut game, arm, held) = with_an_arm(playing("out"));

        advanced(&mut game, 15);

        let there = hand(&game, arm);
        let stands = game.world.get::<Standing>(held).expect("it stands").at;

        assert!(is_near(there, Vec3::X * 1.5), "{there}");
        assert!(
            is_near(stands.as_vec3(), Vec3::X * 11.5),
            "{stands} is not where the hand is"
        );

        advanced(&mut game, 30);

        let round = hand(&game, arm);

        assert!(is_near(round, Vec3::X * 0.5), "{round}");
    }

    #[test]
    fn a_clip_played_once_stops_at_its_end_and_one_played_backwards_at_its_beginning() {
        let (mut game, arm, _) = with_an_arm(Motion {
            loops: false,
            pace: 2.0,
            ..playing("up")
        });

        advanced(&mut game, 8);

        let ended = game.world.get::<Motion>(arm).expect("a motion").clone();

        assert!(!ended.plays);
        assert!(is_near(hand(&game, arm), Vec3::Y * 10.0));

        *game.world.get_mut::<Motion>(arm).expect("a motion") = Motion {
            pace: -2.0,
            plays: true,
            ..ended
        };
        advanced(&mut game, 8);

        assert!(!game.world.get::<Motion>(arm).expect("a motion").plays);
        assert!(is_near(hand(&game, arm), Vec3::ZERO));
    }

    #[test]
    fn a_clip_that_takes_over_starts_at_its_beginning_and_is_blended_in() {
        let (mut game, arm, _) = with_an_arm(Motion {
            blends_over: 0.4,
            ..playing("out")
        });

        advanced(&mut game, 20);

        "up".clone_into(&mut game.world.get_mut::<Motion>(arm).expect("a motion").clip);

        advanced(&mut game, 2);

        let halfway = hand(&game, arm);

        advanced(&mut game, 2);

        let over = hand(&game, arm);

        assert!(is_near(halfway, Vec3::new(1.1, 1.0, 0.0)), "{halfway}");
        assert!(is_near(over, Vec3::Y * 4.0), "{over}");
    }

    #[test]
    fn a_mark_is_come_by_once_each_time_round_whichever_way_a_clip_is_played() {
        let passage = |from: f32, by: f32, has_just_begun: bool| Passage {
            from,
            by,
            lasts: 1.0,
            loops: true,
            has_just_begun,
        };

        assert!(passage(0.4, 0.2, false).comes_by(0.5));
        assert!(passage(0.4, 0.1, false).comes_by(0.5));
        assert!(!passage(0.5, 0.1, false).comes_by(0.5));
        assert!(passage(0.9, 0.2, false).comes_by(0.05));
        assert!(!passage(0.9, 0.2, false).comes_by(0.5));
        assert!(passage(0.5, 1.0, false).comes_by(0.5));
        assert!(passage(0.6, -0.2, false).comes_by(0.5));
        assert!(passage(0.1, -0.2, false).comes_by(0.95));
        assert!(passage(0.0, 0.1, true).comes_by(0.0));
        assert!(!passage(0.0, 0.1, false).comes_by(0.0));
        assert!(!passage(0.5, 5.0, false).comes_by(2.0));
    }

    #[test]
    fn a_script_is_told_of_the_marks_of_the_clip_that_plays() {
        let (mut game, arm, _) = with_an_arm(playing("up"));

        for (clip, seconds, tells) in [
            ("up", 0.45, "step"),
            ("out", 0.45, "never"),
            ("", 0.0, "go"),
        ] {
            game.world.spawn((
                Mark {
                    clip: clip.to_owned(),
                    seconds,
                    tells: tells.to_owned(),
                },
                ChildOf(arm),
            ));
        }

        game.world
            .resource_mut::<Scripts>()
            .read(
                "a.rhai",
                "fn told(what, with_it) { me.place.at.y += if what == \"never\" { 9.0 } else { 1.0 }; }",
            )
            .expect("a script");
        game.world.entity_mut(arm).insert(Script {
            file: "a.rhai".to_owned(),
            ..Script::default()
        });

        advanced(&mut game, 17);

        let faults = &game.world.resource::<Faults>().0;
        let told = game.world.get::<Place>(arm).expect("a place").at[1];

        assert!(faults.is_empty(), "{faults:?}");
        assert!((told - 4.0).abs() < 1e-9, "{told}");
    }

    #[test]
    fn a_clip_taken_up_at_a_moment_starts_there() {
        let (mut game, arm, _) = with_an_arm(Motion {
            seconds: 1.0,
            blends_over: 0.0,
            ..playing("out")
        });

        advanced(&mut game, 1);

        assert!(is_near(hand(&game, arm), Vec3::X * 1.1));

        {
            let mut motion = game.world.get_mut::<Motion>(arm).expect("a motion");

            "up".clone_into(&mut motion.clip);
            motion.seconds = 0.5;
        }

        advanced(&mut game, 1);

        assert!(is_near(hand(&game, arm), Vec3::Y * 6.0));
    }

    #[test]
    fn a_game_that_is_only_looked_at_shows_the_moment_its_motions_are_written_at() {
        let (mut game, arm, held) = with_an_arm(Motion {
            seconds: 3.0,
            ..playing("out")
        });

        game.stand();
        game.stand();

        let stands = game.world.get::<Standing>(held).expect("it stands").at;

        assert!(is_near(hand(&game, arm), Vec3::X * 3.0));
        assert!(is_near(stands.as_vec3(), Vec3::X * 13.0));

        game.world.resource_mut::<HeldAt>().0 = Some((arm, 1.0));
        game.stand();

        let written = game.world.get::<Motion>(arm).expect("a motion").seconds;

        assert!(is_near(hand(&game, arm), Vec3::X));
        assert_eq!(written, 3.0);

        game.world.entity_mut(arm).remove::<Motion>();
        game.stand();

        assert!(is_near(hand(&game, arm), Vec3::ZERO));
    }

    #[test]
    fn a_script_asks_what_clips_there_are_and_plays_one() {
        let (mut game, arm, _) = with_an_arm(Motion {
            blends_over: 0.0,
            ..Motion::default()
        });

        game.world
            .resource_mut::<Scripts>()
            .read(
                "a.rhai",
                r#"
                fn each_frame(seconds) {
                    let known = clips(me);

                    if known == ["out", "up"] && lasts(me, "up") == 1.0 && lasts(me, "in") == () {
                        me.motion.clip = known[0];
                    }
                }
                "#,
            )
            .expect("a script");
        game.world.entity_mut(arm).insert(Script {
            file: "a.rhai".to_owned(),
            ..Script::default()
        });

        advanced(&mut game, 5);

        let faults = &game.world.resource::<Faults>().0;

        assert!(faults.is_empty(), "{faults:?}");
        assert!(hand(&game, arm).x > 0.2, "{}", hand(&game, arm));
    }
}
