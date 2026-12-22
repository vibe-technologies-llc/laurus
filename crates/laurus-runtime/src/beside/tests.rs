use std::{collections::BTreeMap, env, fs, path::PathBuf, process, time::Duration};

use glam::{DVec3, Vec3};
use laurus_asset::{Heights, Plant};
use laurus_platform::Size;
use laurus_render::{Crowd, Effort, EyeId, Gpu, Validation, View};

use super::Beside;
use crate::{
    game::Game,
    making::plant_into,
    stage::{Folders, Stage},
};

const GPU: &str = "LAURUS_GPU";
const FIELD: &str = r#"
laurus = "scene"
version = 1

[entities.field]
terrain = { heights = "field.png", across = 512.0, rises = 1.0 }

[entities.grasses]
parent = "field"
strewn = { model = "grass.glb", a_square_metre = 0.5 }
"#;
const LARGE: Size = Size {
    width: 960,
    height: 540,
};
const SMALL: Size = Size {
    width: 160,
    height: 90,
};

type AsSeen = BTreeMap<u64, (f32, Vec<f32>)>;

struct Field(PathBuf);

impl Field {
    fn new() -> Self {
        let field = Self(env::temp_dir().join(format!("laurus-beside-{}", process::id())));

        fs::create_dir_all(&field.0).expect("a folder");
        fs::write(field.0.join("scene.toml"), FIELD).expect("a scene");
        fs::write(
            field.0.join("field.png"),
            Heights::made(65, 65, |_, _| 0.0).as_png(),
        )
        .expect("a picture");
        plant_into(&field.0.join("grass.glb"), Plant::Grass, 1).expect("a plant");

        field
    }

    fn opened(&self, gpu: &Gpu) -> Stage {
        let folders = Folders {
            sources: self.0.join("sources"),
            library: self.0.join("library"),
            settings: self.0.join("settings"),
            saves: self.0.join("saves"),
            upscalers: self.0.join("data"),
            packs: self.0.join("packs"),
        };

        Stage::open(gpu, &self.0.join("scene.toml"), &folders, Game::default()).expect("a stage")
    }
}

impl Drop for Field {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

fn as_seen(crowds: &[Crowd]) -> AsSeen {
    crowds
        .iter()
        .map(|crowd| {
            let coarser = crowd.details.all().iter().map(|detail| detail.from);

            (crowd.whose, (crowd.all_within, coarser.collect()))
        })
        .collect()
}

fn has_all_of(together: &AsSeen, alone: &AsSeen) -> bool {
    alone
        .iter()
        .all(|(whose, seen)| together.get(whose) == Some(seen))
}

#[test]
fn what_is_strewn_is_there_for_each_eye_as_it_is_for_that_one_alone() {
    if env::var(GPU).as_deref() == Ok("skip") {
        return;
    }

    let gpu = Gpu::without_a_window(c"beside", Validation::Off).expect("a device");
    let field = Field::new();

    let mut stage = field.opened(&gpu);

    let whole = stage.view(None).expect("a view");
    let at = |x: f64| View {
        position: DVec3::new(x, 2.0, 0.0),
        toward: Vec3::NEG_Z,
        ..whole
    };
    let [here, there] = [at(-200.0), at(200.0)];
    let another = Beside {
        eye: EyeId(1),
        view: there,
        size: SMALL,
        effort: Effort::LIVE,
        reveals: None,
        one_frame_in: 1,
        rests_after: None,
    };

    stage.waits_for_all_in_sight_of(&there, SMALL);

    let there_alone = as_seen(stage.scene_seen_from(there.position).crowds);

    stage.waits_for_all_in_sight_of(&here, LARGE);

    let here_alone = as_seen(stage.scene_seen_from(here.position).crowds);

    assert!(!has_all_of(&here_alone, &there_alone));

    stage.also_shows([another]);
    stage.waits_for_all_in_sight_of(&here, LARGE);

    let here_too = as_seen(stage.scene_seen_from(here.position).crowds);
    let glances = stage.glances(Duration::ZERO);
    let there_too = as_seen(glances[0].shot.scene.crowds);

    assert!(has_all_of(&here_too, &here_alone));
    assert!(has_all_of(&there_too, &there_alone));
    assert!(here_too.values().ne(there_too.values()));
}
