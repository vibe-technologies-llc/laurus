use std::{collections::BTreeMap, env, fs, path::PathBuf, process, time::Duration};

use bevy_ecs::{
    entity::Entity,
    query::{Or, With, Without},
    world::{EntityWorldMut, World as Entities},
};
use glam::{DVec3, Vec3};
use laurus_asset::Plain;
use laurus_core::Through;
use laurus_physics::{Breaks, Cloth, Shard, Soft, Solid};
use laurus_render::{Gpu, Validation};
use laurus_scene::{Id, Model, Place, Standing, Strewn};

use super::{Ask, Askers};
use crate::{
    game::Game,
    models::{Dressing, Guise, Shade, broken::LookedThrough},
    motion::Motion,
    regions::Afar,
    stage::{Folders, Stage},
};

const GPU: &str = "LAURUS_GPU";
const FRAME: Duration = Duration::from_millis(16);
const FILES: [&str; 4] = ["", "ball.glb", "reed.glb", "nowhere.glb"];
const SHAPES: [&str; 3] = ["box", "mesh", "hull"];
const NEAR: DVec3 = DVec3::ZERO;
const FAR: DVec3 = DVec3::new(9000.0, 0.0, 0.0);
const SCENE: &str = r#"
laurus = "scene"
version = 1

[entities.ball]
model.file = "ball.glb"

[entities.yard]
from = "yard.toml"
region.reach = 100.0
"#;
const YARD: &str = r#"
laurus = "scene"
version = 1

[entities.reed]
model.file = "reed.glb"
solid.shape = "hull"

[entities.twin]
parent = "reed"
model = { file = "ball.glb", nits = 3.0 }
motion.clips_of = "reed.glb"
"#;

type Counted = BTreeMap<Ask<String>, usize>;
type AllThatAsk<'a> = (
    Option<&'a Model>,
    Option<&'a Strewn>,
    Option<&'a Motion>,
    Option<&'a Solid>,
    Dressing<'a>,
);
type HasAPartThatAsks = Or<(With<Model>, With<Strewn>, With<Motion>)>;

struct Dice(u64);

struct Yard(PathBuf);

impl Dice {
    fn under(&mut self, most: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);

        (self.0 >> 33) as usize % most
    }

    fn one_of<T: Copy>(&mut self, all: &[T]) -> T {
        all[self.under(all.len())]
    }

    fn file(&mut self) -> String {
        self.one_of(&FILES).to_owned()
    }

    fn model(&mut self) -> Model {
        Model {
            file: self.file(),
            nits: self.one_of(&[0.0, 1.0, 3.0]),
            kelvin: self.one_of(&[None, Some(2100.0)]),
            ..Model::default()
        }
    }

    fn solid(&mut self) -> Solid {
        Solid {
            shape: self.one_of(&SHAPES).to_owned(),
            ..Solid::default()
        }
    }

    fn strewn(&mut self) -> Strewn {
        Strewn {
            model: self.file(),
            ..Strewn::default()
        }
    }

    fn motion(&mut self) -> Motion {
        Motion {
            clips_of: self.file(),
            ..Motion::default()
        }
    }
}

impl Yard {
    fn new(named: &str) -> Self {
        let yard = Self(env::temp_dir().join(format!("laurus-askers-{named}-{}", process::id())));

        fs::create_dir_all(yard.path("")).expect("a folder");
        fs::write(yard.path("scene.toml"), SCENE).expect("a scene");
        fs::write(yard.path("yard.toml"), YARD).expect("a region");
        yard.holds("ball.glb", Plain::Ball);
        yard.holds("reed.glb", Plain::Reed);

        yard
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    fn holds(&self, file: &str, plain: Plain) {
        fs::write(self.path(file), plain.as_glb()).expect("a model");
    }

    fn opened_to_edit(&self, gpu: &Gpu) -> Stage {
        let folders = Folders {
            sources: self.path("sources"),
            library: self.path("library"),
            settings: self.path("settings"),
            saves: self.path("saves"),
            upscalers: self.path("data"),
            packs: self.path("packs"),
        };

        Stage::open_to_edit(gpu, &self.path("scene.toml"), &folders, Game::default())
            .expect("a stage")
    }
}

impl Drop for Yard {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

fn counted_in_full(entities: &mut Entities) -> Counted {
    let mut all = entities.query_filtered::<AllThatAsk<'_>, Without<Afar>>();
    let mut counted = Counted::new();

    for (model, strewn, motion, solid, dressing) in all.iter(entities) {
        let (.., shard) = dressing;
        let cast = solid.and_then(Solid::cast);
        let mut asks = Vec::new();

        if let Some(model) = model
            && !model.file.is_empty()
        {
            asks.push(Ask::Seen {
                file: model.file.clone(),
                variant: model.variant.clone(),
                wears: model.wears.clone(),
                shade: Shade::of(model, Guise::of(dressing)),
                cast: cast.filter(|_| shard.is_none()),
            });
        }

        if let (Some(strewn), Some(cast)) = (strewn, cast)
            && !strewn.model.is_empty()
        {
            asks.push(Ask::Felt {
                file: strewn.model.clone(),
                cast,
            });
        }

        if let Some(motion) = motion
            && !motion.clips_of.is_empty()
        {
            asks.push(Ask::Moves {
                file: motion.clips_of.clone(),
            });
        }

        for ask in asks {
            *counted.entry(ask).or_default() += 1;
        }
    }

    counted
}

fn is_as_a_full_count(entities: &mut Entities, when: usize) {
    let all_that_may_ask = entities
        .query_filtered::<Entity, HasAPartThatAsks>()
        .iter(entities)
        .count();
    let counted = counted_in_full(entities);

    let askers = entities.resource::<Askers>();
    let kept: Counted = askers
        .asks
        .iter()
        .map(|(ask, asking)| (Ask::clone(ask), asking.by))
        .collect();

    assert_eq!(kept, counted, "after {when} changes");
    assert_eq!(askers.of.len(), all_that_may_ask, "after {when} changes");
    assert!(askers.stirred.is_empty(), "after {when} changes");
}

fn changes_one(entities: &mut Entities, dice: &mut Dice) {
    let all: Vec<Entity> = entities
        .query_filtered::<Entity, HasAPartThatAsks>()
        .iter(entities)
        .collect();
    let what = dice.under(if all.len() < 5 { 4 } else { 27 });

    match what {
        0 => {
            entities.spawn((Place::default(), Standing::default(), dice.model()));
        }

        1 => {
            entities.spawn((Place::default(), dice.model(), dice.solid(), dice.motion()));
        }

        2 => {
            entities.spawn((dice.strewn(), dice.solid()));
        }

        3 => {
            entities.spawn((dice.motion(), Afar));
        }

        _ => changes_what_is_there(&mut entities.entity_mut(dice.one_of(&all)), what, dice),
    }
}

fn changes_what_is_there(one: &mut EntityWorldMut<'_>, what: usize, dice: &mut Dice) {
    match what {
        4 => {
            if let Some(mut model) = one.get_mut::<Model>() {
                model.file = dice.file();
            }
        }

        5 => {
            if let Some(mut model) = one.get_mut::<Model>() {
                model.nits += 1.0;
            }
        }

        6 => {
            if let Some(mut solid) = one.get_mut::<Solid>() {
                solid.shape = dice.one_of(&SHAPES).to_owned();
            }
        }

        7 => {
            if let Some(mut strewn) = one.get_mut::<Strewn>() {
                strewn.model = dice.file();
            }
        }

        8 => {
            if let Some(mut motion) = one.get_mut::<Motion>() {
                motion.clips_of = dice.file();
            }
        }

        9 => {
            one.insert(dice.model());
        }

        10 => {
            one.insert((dice.solid(), dice.motion()));
        }

        11 => {
            one.remove::<Solid>();
        }

        12 => {
            one.remove::<(Model, Motion)>();
        }

        13 => {
            one.insert(Afar);
        }

        14 => {
            one.remove::<Afar>();
        }

        15 => {
            one.insert(Cloth::default());
        }

        16 => {
            one.remove::<Cloth>();
        }

        17 => {
            one.insert(Breaks {
                pieces: dice.one_of(&[8, 24]),
                ..Breaks::default()
            });
        }

        18 => {
            one.remove::<Breaks>();
        }

        19 => {
            one.insert(Shard {
                seed: dice.one_of(&[1, 2]),
                ..Shard::default()
            });
        }

        20 => {
            one.remove::<Shard>();
        }

        21 => {
            if let Some(mut model) = one.get_mut::<Model>() {
                dice.one_of(&["", "red"]).clone_into(&mut model.variant);
                dice.one_of(&["", "gold.toml"]).clone_into(&mut model.wears);
            }
        }

        22 => {
            let through = dice.one_of(&[Vec3::X, Vec3::Z]);

            one.insert(LookedThrough(Through::along(through).expect("a way")));
        }

        23 => {
            one.remove::<LookedThrough>();
        }

        24 => {
            one.insert(Soft {
                fine: dice.one_of(&[3, 5]),
                ..Soft::default()
            });
        }

        25 => {
            one.remove::<Soft>();
        }

        _ => {
            one.insert(dice.strewn());
        }
    }
}

#[test]
fn what_is_kept_is_what_a_full_count_finds_after_every_change_and_after_many_unseen() {
    let mut dice = Dice(7);
    let mut game = Game::default();

    for change in 0..6000 {
        changes_one(&mut game.world, &mut dice);

        if dice.under(5) == 0 {
            let one_there = game
                .world
                .query_filtered::<Entity, HasAPartThatAsks>()
                .iter(&game.world)
                .next();

            if let Some(one_there) = one_there {
                game.world.despawn(one_there);
            }
        }

        if dice.under(3) == 0 {
            game.world.clear_trackers();
        }

        if dice.under(4) == 0 {
            Askers::catch_up_with(&mut game.world);
            is_as_a_full_count(&mut game.world, change);
        }
    }
}

#[test]
fn nothing_is_looked_at_while_nothing_that_asks_changes_however_many_there_are() {
    for many in [10, 10_000] {
        let mut game = Game::default();

        let all: Vec<Entity> = game
            .world
            .spawn_batch((0..many).map(|_| {
                (
                    Place::default(),
                    Standing::default(),
                    Model {
                        file: "ball.glb".to_owned(),
                        ..Model::default()
                    },
                )
            }))
            .collect();

        let looked_at_first = Askers::catch_up_with(&mut game.world);
        let mut looked_at = || {
            game.advance(FRAME);

            Askers::catch_up_with(&mut game.world)
        };

        let at_rest = [looked_at(), looked_at()];

        game.world.get_mut::<Place>(all[0]).expect("a place").at[0] = 3.0;
        game.advance(FRAME);

        let as_one_moves = Askers::catch_up_with(&mut game.world);

        game.world.despawn(all[1]);

        let as_one_goes = Askers::catch_up_with(&mut game.world);
        let askers = game.world.resource::<Askers>();

        assert!(looked_at_first >= all.len());
        assert_eq!(at_rest, [0, 0]);
        assert_eq!(as_one_moves, 0);
        assert_eq!(as_one_goes, 1);
        assert_eq!(askers.asks().count(), 1);
    }
}

#[test]
fn a_game_nobody_stages_keeps_nothing_of_what_goes() {
    let mut game = Game::default();

    for _ in 0..100 {
        let one = game.world.spawn((Model::default(), Afar)).id();

        game.world.entity_mut(one).remove::<Afar>();
        game.world.despawn(one);
    }

    assert!(game.world.resource::<Askers>().stirred.is_empty());
}

#[test]
fn what_a_stage_keeps_is_a_full_count_through_play_saves_regions_and_files_written_again() {
    if env::var(GPU).as_deref() == Ok("skip") {
        return;
    }

    let gpu = Gpu::without_a_window(c"askers", Validation::Off).expect("a device");
    let yard = Yard::new("stage");
    let slot = Id::new("slot").expect("an id");

    let mut dice = Dice(11);
    let mut stage = yard.opened_to_edit(&gpu);
    let mut has_saved = false;
    let mut gone_far = 0;
    let mut loaded = 0;

    for change in 0..1500 {
        match dice.under(40) {
            0 => stage.looks_from(FAR),
            1 | 2 => stage.looks_from(NEAR),
            3 => stage.play(Game::default()).expect("a game"),
            4 => stage.stop(),

            5 if !stage.is_still() => {
                stage.save(&slot, None).expect("a save");
                has_saved = true;
            }

            6 if !stage.is_still() && has_saved => {
                stage.load(&slot, Game::default()).expect("a saved game");
                loaded += 1;
            }

            7 => yard.holds("ball.glb", dice.one_of(&[Plain::Ball, Plain::Reed])),
            _ => changes_one(&mut stage.game.world, &mut dice),
        }

        stage.advance(FRAME);
        is_as_a_full_count(&mut stage.game.world, change);

        gone_far += usize::from(
            stage
                .game
                .world
                .query_filtered::<(), (With<Afar>, With<Id>)>()
                .iter(&stage.game.world)
                .next()
                .is_some(),
        );
    }

    assert!(gone_far > 0);
    assert!(loaded > 0);
}
