use std::fs;

use bevy_ecs::resource::Resource;
use laurus_runtime::{Error, Game, Gpu, Holding, Plugin, Result, Saves, Stage};
use laurus_scene::{Id, Refused, Wrong};
use toml::{Table, Value};

use crate::{
    gpu_is_skipped,
    staging::{Scratch, gpu},
};

const COINS: &str = "coins";
const AT_FIRST: i64 = 3;

#[derive(Clone, Debug, PartialEq, Eq, Resource)]
struct Purse(i64);

struct Banking;

impl Holding for Purse {
    const NAME: &'static str = "purse";

    fn handed_over(&self) -> Table {
        Table::from_iter([(COINS.to_owned(), self.0.into())])
    }

    fn taken_back(held: &Table) -> std::result::Result<Self, Wrong> {
        held.get(COINS)
            .and_then(Value::as_integer)
            .filter(|coins| *coins >= 0)
            .map(Self)
            .ok_or(Wrong::Field {
                field: COINS,
                refused: Refused::OutOfRange,
            })
    }
}

impl Plugin for Banking {
    fn plugged(&self, into: &mut Game) -> Result<()> {
        into.holds::<Purse>()?;
        into.world.insert_resource(Purse(AT_FIRST));

        Ok(())
    }
}

fn banking() -> Game {
    Game::with(&[&Banking]).expect("a game")
}

fn opened(gpu: &Gpu, scratch: &Scratch, game: Game) -> Stage {
    Stage::open(gpu, &scratch.path("scene.toml"), &scratch.folders(), game).expect("a stage")
}

fn coins(stage: &Stage) -> Option<i64> {
    stage
        .game
        .world
        .get_resource::<Purse>()
        .map(|purse| purse.0)
}

#[test]
fn two_plugins_that_hold_something_under_one_name_are_refused_as_the_game_is_made() {
    assert!(matches!(
        Game::with(&[&Banking, &Banking]).err(),
        Some(Error::HeldTwice { name: "purse" })
    ));
}

#[test]
fn what_a_plugin_holds_comes_back_with_a_save_and_outlives_a_game_without_the_plugin() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let [rich, passed_on] = ["rich", "passed-on"].map(|slot| Id::new(slot).expect("an id"));

    let mut stage = opened(&gpu, &scratch, banking());

    stage.game.world.insert_resource(Purse(70));
    stage.save(&rich).expect("it is saved");
    stage.start_over(banking()).expect("it starts over");

    assert_eq!(coins(&stage), Some(AT_FIRST));

    stage.load(&rich, banking()).expect("it comes back");

    assert_eq!(coins(&stage), Some(70));

    let mut without = opened(&gpu, &scratch, Game::default());

    without.load(&rich, Game::default()).expect("it comes back");
    without.save(&passed_on).expect("it is saved");

    assert_eq!(coins(&without), None);

    stage.start_over(banking()).expect("it starts over");
    stage.load(&passed_on, banking()).expect("it comes back");

    assert_eq!(coins(&stage), Some(70));
}

#[test]
fn a_save_from_before_a_plugin_held_anything_loads_and_one_the_plugin_refuses_does_not() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let slot = Id::new("one").expect("an id");

    let mut stage = opened(&gpu, &scratch, banking());

    stage.save(&slot).expect("it is saved");

    let path = stage.game.world.resource::<Saves>().path(&slot);
    let good = fs::read_to_string(&path).expect("a save");
    let before: Table = good.parse().expect("a table");
    let older = Table::from_iter(before.into_iter().filter(|(name, _)| name != "holds"));

    assert_ne!(older.to_string().parse::<Table>(), good.parse::<Table>());

    fs::write(&path, older.to_string()).expect("a file");
    stage.game.world.insert_resource(Purse(9));
    stage.load(&slot, banking()).expect("it comes back");

    assert_eq!(coins(&stage), Some(AT_FIRST));

    fs::write(&path, good.replace("coins = 3", "coins = -3")).expect("a file");
    stage.game.world.insert_resource(Purse(9));

    assert!(matches!(
        stage.load(&slot, banking()),
        Err(Error::NotTakenBack { name: "purse", .. })
    ));
    assert_eq!(coins(&stage), Some(9));
}
