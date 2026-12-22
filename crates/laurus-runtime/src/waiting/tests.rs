use std::{
    env, fs,
    path::PathBuf,
    process,
    sync::atomic::{AtomicUsize, Ordering},
};

use bevy_ecs::{entity::Entity, world::World};
use laurus_interface::{Bar, Follows};
use laurus_scene::{Id, Project};

use super::{Progress, panel_at, shown_while_opening};
use crate::{
    error::{Error, Result},
    game::Game,
    interface::Pointing,
    project::Opened,
    roots::Roots,
};

const PANEL: &str = r#"laurus = "scene"
version = 1

[entities.opening]
panel = { stands = "bottom", wide = 600.0, high = 24.0 }
bar = {}
follows.variable = "opened"

[entities.emptying]
parent = "opening"
bar = { way = "down" }
follows = { variable = "opened", least = 1.0, most = 0.0 }

[entities.health]
parent = "opening"
bar = {}
follows.variable = "health"

[entities.plain]
parent = "opening"
bar = { share = 0.25 }
"#;

struct Scratch(PathBuf);

impl Scratch {
    fn new(named: &str) -> Self {
        static MADE: AtomicUsize = AtomicUsize::new(0);

        let folder = env::temp_dir().join(format!(
            "laurus-waiting-{named}-{}-{}",
            process::id(),
            MADE.fetch_add(1, Ordering::Relaxed)
        ));

        fs::create_dir_all(&folder).expect("a scratch folder");

        Self(folder)
    }

    fn project_waiting_with(&self, panel: Option<&str>) -> (Opened, Roots) {
        if let Some(panel) = panel {
            fs::write(self.0.join("waiting.toml"), panel).expect("a panel");
        }

        let mut project = Project::named("Waits", "scene.toml");

        project.waiting = Some("waiting.toml".to_owned());

        let opened = Opened {
            folder: self.0.clone(),
            project,
        };
        let roots = Roots::of(&self.0.join("scene.toml"), Some(&opened), &self.0);

        (opened, roots)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

fn read(opened: &Opened, roots: &Roots) -> Result<World> {
    let path = opened.waiting().expect("a panel named");

    panel_at(
        &path,
        roots,
        Game::default().registry(),
        Pointing::default(),
    )
}

#[test]
fn how_far_a_scene_has_opened_is_nothing_until_it_is_known_and_grows_to_the_whole() {
    let progress = Progress::default();
    let mut shares = vec![progress.share(false), progress.share(true)];

    progress.has_read_the_scene(3);
    shares.push(progress.share(false));

    for _ in 0..3 {
        progress.steps_on();
        shares.push(progress.share(false));
    }

    for _ in 0..3 {
        progress.steps_on();
        shares.push(progress.share(false));
    }

    shares.push(progress.share(true));

    assert_eq!(shares[..2], [0.0, 0.0]);
    assert!((shares[2] - 1.0 / 8.0).abs() < 1e-6, "{shares:?}");
    assert!(shares.is_sorted(), "{shares:?}");
    assert!(shares[..shares.len() - 1].iter().all(|share| *share < 1.0));
    assert_eq!(shares.last(), Some(&1.0));

    progress.steps_on();

    assert_eq!(progress.share(true), 1.0);
}

#[test]
fn what_follows_the_opening_shows_how_far_it_has_come_and_what_follows_anything_else_nothing() {
    let scratch = Scratch::new("follows");
    let (opened, roots) = scratch.project_waiting_with(Some(PANEL));

    let mut world = read(&opened, &roots).expect("a panel");

    let (shown, unknown) = shown_while_opening(&mut world, 0.75);

    let mut share_of = |id: &str| {
        let entity = world
            .query::<(Entity, &Id)>()
            .iter(&world)
            .find(|(_, of)| of.as_str() == id)
            .map(|(entity, _)| entity)
            .expect("an entity");

        shown.get(&entity).map(|shown| shown.share)
    };

    assert_eq!(share_of("opening"), Some(0.75));
    assert_eq!(share_of("emptying"), Some(0.25));
    assert_eq!(share_of("health"), Some(0.0));
    assert_eq!(share_of("plain"), None);
    assert_eq!(unknown, ["health"]);
    assert_eq!(world.query::<&Bar>().iter(&world).count(), 4);
    assert_eq!(world.query::<&Follows>().iter(&world).count(), 3);
}

#[test]
fn a_panel_that_is_missing_or_makes_no_sense_is_refused_as_a_scene_would_be() {
    let missing = Scratch::new("missing");
    let (opened, roots) = missing.project_waiting_with(None);

    assert!(matches!(
        read(&opened, &roots),
        Err(Error::ReadingAScene { path, .. }) if path == missing.0.join("waiting.toml")
    ));

    let broken = Scratch::new("broken");
    let (opened, roots) =
        broken.project_waiting_with(Some("laurus = \"scene\"\nversion = 1\n[entities.opening\n"));

    assert!(matches!(
        read(&opened, &roots),
        Err(Error::Scene { path, .. }) if path == broken.0.join("waiting.toml")
    ));
}
