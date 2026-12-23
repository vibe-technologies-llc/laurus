use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    time::Duration,
};

use bevy_ecs::{
    entity::Entity,
    query::{With, Without},
    world::Mut,
};
use glam::DVec3;
use laurus_interface::{Interface, Label, Rect, Seen, Style, Words};
use laurus_physics::Limp;
use laurus_scene::{Clock, Id, Known};
use laurus_script::{Faults, Said, script_keeps_the};

use super::Brought;
use crate::{
    game::Game,
    jolts::{as_it_is_shaken, tests::seen_from},
    motion::Rigs,
    ragdolls::tests::figure,
    scenario::Scenario,
    stage::Folders,
};

const FRAMES_A_SECOND: usize = 60;
const A_SIXTIETH: Duration = Duration::from_nanos(1_000_000_000 / 60 + 1);
const SIZE: [u32; 2] = [1920, 1080];
const POINTS_OF_THE_COMPASS: usize = 13;
const SEEN_AT: [f32; 2] = [960.0, 400.0];

struct Sample(Scenario);

impl Sample {
    fn opened() -> Self {
        let scene = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenes/heads-up.toml");
        let nowhere = PathBuf::from("no-folder-of-the-sample");
        let folders = Folders {
            sources: nowhere.clone(),
            library: nowhere.clone(),
            settings: nowhere.clone(),
            saves: nowhere.clone(),
            upscalers: nowhere.clone(),
            packs: nowhere,
        };
        let mut game = Game::default();

        game.world
            .resource_mut::<Rigs>()
            .keep("models/figure.glb", &mut figure());

        Self(Scenario::open(&scene, &folders, game).expect("the sample opens"))
    }

    fn plays(&mut self, frames: usize) {
        for _ in 0..frames {
            self.0.advance(A_SIXTIETH, &[]);
        }

        let faults = &self.0.game.world.resource::<Faults>().0;

        assert!(faults.is_empty(), "{faults:#?}");
    }

    fn entity(&self, text: &str) -> Entity {
        self.0
            .game
            .world
            .resource::<Known>()
            .entity(&Id::new(text).expect("an id"))
            .unwrap_or_else(|| panic!("no {text}"))
    }

    fn keeps(&self, name: &str) -> Said {
        script_keeps_the(&self.0.game.world, self.entity("heads-up"), name).expect("it is kept")
    }

    fn ids(&mut self) -> BTreeSet<Id> {
        let world = &mut self.0.game.world;

        world.query::<&Id>().iter(world).cloned().collect()
    }

    fn brought(&mut self) -> usize {
        let world = &mut self.0.game.world;

        world
            .query_filtered::<(), With<Brought>>()
            .iter(world)
            .count()
    }

    fn risen(&mut self) -> Vec<String> {
        let world = &mut self.0.game.world;

        world
            .query_filtered::<(&Id, &Words), (With<Label>, Without<Style>)>()
            .iter(world)
            .filter(|(id, _)| id.is_inside())
            .map(|(_, words)| words.says.clone())
            .collect()
    }

    fn lays_out(&mut self) -> Vec<String> {
        let seen = Seen {
            at: Some(SEEN_AT),
            toward: [0.0; 2],
            metres_ahead: 4.0,
            metres_away: 4.0,
        };

        self.0
            .game
            .world
            .resource_scope(|world, mut interface: Mut<'_, Interface>| {
                interface.lays_out(world, SIZE, &|_| Some(seen));

                interface
                    .take_what_is_newly_unworn()
                    .iter()
                    .map(ToString::to_string)
                    .collect()
            })
    }

    fn laid(&self, text: &str) -> Rect {
        self.0
            .game
            .world
            .resource::<Interface>()
            .is_laid_in(self.entity(text))
            .unwrap_or_else(|| panic!("{text} is not laid out"))
    }
}

#[test]
fn the_sample_heads_up_display_stands_where_its_styles_say_it_does() {
    let mut sample = Sample::opened();

    sample.plays(2);

    assert_eq!(sample.lays_out(), [""; 0]);

    for (id, at, size) in [
        ("aim", [957.0, 537.0], [6.0, 6.0]),
        ("compass", [720.0, 32.0], [480.0, 48.0]),
        ("compass-points", [720.0, 32.0], [480.0, 48.0]),
        ("health-bar", [50.0, 1016.0], [320.0, 14.0]),
        ("cooldown", [1626.0, 974.0], [56.0, 56.0]),
    ] {
        assert_eq!(sample.laid(id), Rect { at, size }, "{id}");
    }

    let [vitals, arms, needle, name] =
        ["vitals", "arms", "compass-needle", "name"].map(|id| sample.laid(id));

    assert_eq!(vitals.at[0], 32.0);
    assert_eq!(vitals.at[1] + vitals.size[1], 1048.0);
    assert_eq!(arms.at[0] + arms.size[0], 1888.0);
    assert_eq!(arms.at[1] + arms.size[1], 1048.0);
    assert_eq!(needle.at[0] + needle.size[0] / 2.0, SEEN_AT[0]);
    assert!((name.at[0] + name.size[0] / 2.0 - SEEN_AT[0]).abs() < 1.0);
    assert!((name.at[1] + name.size[1] - SEEN_AT[1]).abs() < 1.0);

    let north = sample.laid("brought-11/mark");
    let twenty_degrees = 20.0 * 120.0 / 45.0;

    assert!(
        (north.at[0] + north.size[0] / 2.0 - SEEN_AT[0] - twenty_degrees).abs() < 1.0,
        "{north:?}"
    );
}

#[test]
fn the_sample_heads_up_display_plays_through_a_run_of_strikes_and_leaves_nothing_of_them_behind() {
    const SECONDS: usize = 30;

    let mut sample = Sample::opened();

    sample.plays(1);

    let before = sample.ids();
    let mut seen = BTreeSet::new();
    let mut spent = BTreeSet::new();
    let mut healths = BTreeSet::new();
    let mut was_none_there = 0;
    let mut most = 0;
    let mut fell = false;
    let mut jolted = false;
    let near = seen_from(DVec3::new(1.4, 1.6, 3.6));
    let mut stopped = false;

    for _ in 0..SECONDS * FRAMES_A_SECOND {
        sample.plays(1);

        let there = sample.risen();
        let figure = sample.entity("figure");

        was_none_there += usize::from(there.is_empty());
        most = most.max(there.len());
        seen.extend(there);
        fell |= sample.0.game.world.get::<Limp>(figure).is_some();
        jolted |= as_it_is_shaken(&sample.0.game.world, near) != near;
        stopped |= sample.0.game.world.resource::<Clock>().slowed == 0.0;

        if let Said::Count(left) = sample.keeps("ammunition") {
            spent.insert(left);
        }

        if let Said::Number(health) = sample.keeps("health") {
            healths.insert(health as i64);
        }
    }

    let Said::Count(struck) = sample.keeps("struck") else {
        panic!("no count");
    };

    assert!(struck >= 25, "{struck}");
    assert!(seen.len() > 5, "{seen:?}");
    assert!(was_none_there > 0);
    assert!(fell);
    assert!(jolted && stopped);
    assert_eq!(most, 1);
    assert_eq!(spent, (0..12).chain([12]).collect());
    assert!(healths.contains(&100) && healths.iter().any(|health| *health < 30));

    while !sample.risen().is_empty() {
        sample.plays(1);
    }

    assert_eq!(sample.ids(), before);
    assert_eq!(sample.brought(), POINTS_OF_THE_COMPASS);
}
