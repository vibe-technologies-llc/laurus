use std::{fs, path::Path, sync::Arc};

use laurus_asset::{Figure, Wanted};
use laurus_physics::Forms;

use crate::{
    game::Game, models::Models, motion::Rigs, rehearsal::scratch::Scratch, roots::Roots,
    scenario::Scenario, stage::Folders, watch::Watcher,
};

const FILE: &str = "person.figure";

struct Drafting {
    scratch: Scratch,
    scenario: Scenario,
    models: Models,
}

impl Drafting {
    fn begun() -> Self {
        let scratch = Scratch::made().expect("a folder");
        let puppet = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenes/puppet");

        for name in [FILE, "person.png"] {
            fs::copy(puppet.join(name), scratch.path(name)).expect("a file of the puppet");
        }

        fs::write(
            scratch.path("scene.toml"),
            "laurus = \"scene\"\nversion = 1\n\n[entities.one]\nmodel.file = \"person.figure\"\n",
        )
        .expect("a scene");

        let folders = Folders {
            sources: scratch.path("sources"),
            library: scratch.path("library"),
            saves: scratch.path("saves"),
            packs: scratch.path("packs"),
            settings: scratch.path("settings"),
            upscalers: scratch.path("upscalers"),
        };
        let scenario = Scenario::open(&scratch.path("scene.toml"), &folders, Game::default())
            .expect("a scene");
        let models = Models::kept_in(
            folders.library.clone(),
            Roots::of(&scratch.path("scene.toml"), None, &folders.sources),
            &Watcher::default(),
            Wanted::default(),
        );

        let mut drafting = Self {
            scratch,
            scenario,
            models,
        };

        drafting.follows();
        drafting
    }

    fn follows(&mut self) {
        self.models
            .follow_with_no_picture(&mut self.scenario.game.world);
    }

    fn written(&self) -> Figure {
        Figure::at(&self.scratch.path(FILE)).expect("a figure")
    }

    fn drafts(&mut self, figure: Option<&Figure>) {
        let draft = figure.map(|figure| Arc::from(figure.written().expect("sound")));

        self.models
            .drafts_a_figure(FILE, draft, self.scenario.game.world.resource::<Forms>());
    }

    fn hips_high(&self) -> f32 {
        let rig = self
            .scenario
            .game
            .world
            .resource::<Rigs>()
            .of(FILE)
            .expect("a rig");
        let hips = rig.joint_named("hips").expect("hips");

        rig.joints[hips].rows[1][3]
    }
}

fn raised(mut figure: Figure, high: f64) -> Figure {
    figure.joints.get_mut("hips").expect("hips").at = [0.0, high];
    figure
}

#[test]
fn a_draft_shows_at_once_without_being_written_and_undoing_it_shows_the_file_again() {
    let mut drafting = Drafting::begun();

    let on_disk = fs::read(drafting.scratch.path(FILE)).expect("a figure");
    let as_written = drafting.hips_high();

    drafting.drafts(Some(&raised(drafting.written(), 1.5)));
    drafting.follows();

    assert_eq!(drafting.hips_high(), 1.5);
    assert_eq!(
        fs::read(drafting.scratch.path(FILE)).expect("a figure"),
        on_disk
    );
    assert!(drafting.models.take_draft_faults().is_empty());

    drafting.drafts(None);
    drafting.follows();

    assert_eq!(drafting.hips_high(), as_written);
}

#[test]
fn a_draft_that_cannot_be_drawn_shows_the_last_that_could_and_says_why() {
    let mut drafting = Drafting::begun();

    drafting.drafts(Some(&raised(drafting.written(), 1.5)));
    drafting.follows();

    let mut broken = raised(drafting.written(), 2.0);

    broken.pictures.get_mut("sheet").expect("a sheet").file = "gone.png".to_owned();
    drafting.drafts(Some(&broken));
    drafting.follows();

    assert_eq!(drafting.hips_high(), 1.5);
    assert!(matches!(&drafting.models.take_draft_faults()[..], [(file, _)] if file == FILE));
}

#[test]
fn of_two_drafts_given_before_a_look_the_newest_shows() {
    let mut drafting = Drafting::begun();

    drafting.drafts(Some(&raised(drafting.written(), 1.5)));
    drafting.drafts(Some(&raised(drafting.written(), 1.25)));
    drafting.follows();

    assert_eq!(drafting.hips_high(), 1.25);
}
