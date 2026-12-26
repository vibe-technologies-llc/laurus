use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use bevy_ecs::component::Component;
use laurus_asset::{Library, NO_PICTURE, Rig, imported};
use laurus_input::{Input, Now};
use laurus_scene::{Id, Known, Place};
use laurus_script::Faults;

use crate::{
    game::{Game, Taped},
    models::made::{ClipsOfAModel, FilesOfClips, HeldOver},
    motion::{Motion, Posture, Rigs},
    roots::Roots,
    scenario::Scenario,
    stage::Folders,
};

const FIGURE: &str = "puppet/person.figure";
const A_STEP: Duration = Duration::from_nanos(1_000_000_000 / 60 + 1);
const STEPS_BEFORE_IT_GREETS: usize = 80;
const STEPS_OF_A_WAVE: usize = 60 * 3;

struct Puppet {
    scenario: Scenario,
    _scratch: laurus_fuzz::Scratch,
}

fn folders(scratch: &laurus_fuzz::Scratch) -> Folders {
    Folders {
        sources: scratch.path("sources"),
        library: scratch.path("library"),
        saves: scratch.path("saves"),
        packs: scratch.path("packs"),
        settings: scratch.path("settings"),
        upscalers: scratch.path("upscalers"),
    }
}

fn the_puppet() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenes/puppet.toml")
}

pub fn rig_of_the_puppet() -> Arc<Rig> {
    let scratch = laurus_fuzz::Scratch::named("laurus-puppet");
    let scenes = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenes");
    let library = Library::in_folder(scratch.path("library"));

    let model = imported(&scenes.join(FIGURE), &library)
        .expect("the figure")
        .it;
    let made =
        FilesOfClips::beside(FIGURE, &Roots::of(&the_puppet(), None, scratch.folder())).read();

    let mut clips = ClipsOfAModel::of(FIGURE, model.rig, made);

    clips.lays(&HeldOver::new());

    for clip in ["stands", "walks", "waves"] {
        let laid = clips
            .laid(clip)
            .and_then(|laid| laid.as_ref().ok())
            .expect("a clip");

        assert!(laid.gone.is_empty() && laid.unworn.is_empty(), "{clip}");
    }

    clips.rig()
}

impl Puppet {
    fn begun() -> Self {
        let scratch = laurus_fuzz::Scratch::named("laurus-puppet");
        let mut scenario = Scenario::open(&the_puppet(), &folders(&scratch), Game::default())
            .expect("the puppet opens");

        scenario
            .game
            .world
            .resource_mut::<Rigs>()
            .keep(FIGURE, &mut rig_of_the_puppet());

        scenario.advance(A_STEP, &[]);
        Self {
            scenario,
            _scratch: scratch,
        }
    }

    fn has<T: Component>(&self, id: &str) -> &T {
        let world = &self.scenario.game.world;
        let entity = world
            .resource::<Known>()
            .entity(&Id::new(id).expect("an id"))
            .expect("known");

        world.get(entity).expect("what has one")
    }

    fn picture_of(&self, piece: &str) -> &str {
        let posture: &Posture = self.has("figure");
        let rig = posture.rig();
        let at = rig.piece_named(piece).expect("a piece");

        posture.worn()[at].picture.map_or(NO_PICTURE, |picture| {
            &rig.pieces[at].pictures[picture as usize].name
        })
    }

    fn goes(&mut self, across: f32, steps: usize) {
        let walks = Input::default().with(
            "walk",
            Now {
                held: across.abs() > 0.0,
                by: [across, 0.0],
                ..Now::default()
            },
        );

        for _ in 0..steps {
            self.scenario.replay(&[Taped {
                passed: A_STEP,
                steps: vec![walks.clone()],
                ..Taped::default()
            }]);
        }

        let faults = &self.scenario.game.world.resource::<Faults>().0;

        assert!(faults.is_empty(), "{faults:?}");
    }
}

#[test]
fn the_puppet_stands_walks_both_ways_and_waves_with_an_open_hand() {
    let mut puppet = Puppet::begun();

    puppet.goes(0.0, STEPS_BEFORE_IT_GREETS);

    let stands = puppet.has::<Motion>("figure").clip.clone();
    let hand_at_rest = puppet.picture_of("near-hand").to_owned();

    assert_eq!([&*stands, &*hand_at_rest], ["stands", "itself"]);

    let mut hands = Vec::new();

    for _ in 0..STEPS_OF_A_WAVE {
        puppet.goes(0.0, 1);
        hands.push(puppet.picture_of("near-hand").to_owned());
    }

    hands.dedup();

    assert_eq!(hands, ["itself", "open", "itself"]);

    puppet.goes(1.0, 60);

    let right = puppet.has::<Place>("person").at[0];

    assert_eq!(puppet.has::<Motion>("figure").clip, "walks");
    assert!(right > 1.0, "{right}");
    assert!(puppet.has::<Place>("figure").bearing.abs() < 1e-3);

    puppet.goes(-1.0, 120);

    let left = puppet.has::<Place>("person").at[0];

    assert!(left < right - 2.0, "{left}");
    assert!((puppet.has::<Place>("figure").bearing - 180.0).abs() < 1e-3);
}
