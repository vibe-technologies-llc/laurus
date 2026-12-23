use std::{fs, time::Duration};

use laurus_render::{Lens, Shutter};
use laurus_runtime::{Game, Stage};

use crate::{decals::with_models, gpu_is_skipped, staging::gpu};

const A_SIXTIETH: Duration = Duration::from_nanos(1_000_000_000 / 60);
const OPENS_ITS_LENS: &str = r#"
let steps = 0;

fn each_step(seconds) {
    steps += 1;

    if steps == 3 {
        me.view.aperture = 2.0;
        me.view.focus = 6.0;
        me.view.shutter = 0.02;
    }

    if steps == 20 {
        me.view.focuses_on = "post";
    }

    if steps == 40 {
        let post = find("post");

        post.place.at = vec(0, 0, -9);
    }

    if steps == 60 {
        me.view.aperture = ();
        me.view.shutter = ();
    }
}
"#;
const SCENE: &str = r#"
laurus = "scene"
version = 1

[sky]
sun_height = 40.0

[entities.post]
name = "post"
place.at = [1.0, 0.0, -4.0]
model.file = "models/ground.glb"

[entities.looking]
name = "looking"
view = { field = 40.0 }
script.file = "opens.rhai"
"#;

#[test]
fn a_script_opens_the_lens_and_the_shutter_of_a_view_and_says_what_is_kept_in_focus() {
    if gpu_is_skipped() {
        return;
    }

    let gpu = gpu();
    let scratch = with_models();

    fs::write(scratch.path("opens.rhai"), OPENS_ITS_LENS).expect("a script");
    fs::write(scratch.path("scene.toml"), SCENE).expect("a scene");

    let mut stage = Stage::open(
        &gpu,
        &scratch.path("scene.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a stage");

    let mut after = |steps: u32| {
        for _ in 0..steps {
            stage.advance(A_SIXTIETH);
        }

        let view = stage.view(None).expect("the only view");

        (view.lens, view.shutter)
    };

    let closed = after(0);
    let opened = after(10);
    let follows = after(20);
    let followed = after(20);
    let closed_again = after(20);

    let wanted = Lens::of(2.0, 0.024, 40.0_f32.to_radians(), 6.0);

    assert_eq!(closed, (Lens::NONE, Shutter::NONE));
    assert_eq!(opened.0, wanted);
    assert!((opened.1.seconds - 0.02).abs() < 1e-7);
    assert!((follows.0.focused_at - 4.0).abs() < 1e-4, "{follows:?}");
    assert!((followed.0.focused_at - 9.0).abs() < 1e-4, "{followed:?}");
    assert_eq!(closed_again, (Lens::NONE, Shutter::NONE));
}
