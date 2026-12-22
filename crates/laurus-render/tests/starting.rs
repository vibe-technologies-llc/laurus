use std::{
    fs,
    iter::repeat_n,
    path::{Path, PathBuf},
    process,
    time::{Duration, SystemTime},
};

use laurus_color::ImageDescription;
use laurus_platform::Size;
use laurus_render::{Area, Aspect, Cover, Effort, Outlines, Reveal, Scene, Shot, Spot, Studio};

use crate::{
    gpu_is_skipped,
    lighting::{Lit, NIGHT, NO_STOPS, down_at_the_floor, floor},
};

const SIZE: Size = Size {
    width: 48,
    height: 32,
};
const FRAMES: usize = 4;
const COLOUR_OF_THE_SURFACES: Spot = Spot {
    pass: "surface",
    nth: 0,
    through: "diffuse",
};

struct Library(PathBuf);

impl Library {
    fn new() -> Self {
        Self(Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("starting-{}", process::id())))
    }

    fn kept(&self) -> (u64, SystemTime) {
        let files: Vec<_> = fs::read_dir(self.0.join("pipelines"))
            .expect("a folder of pipelines")
            .map(|entry| entry.expect("a file kept").metadata().expect("its size"))
            .collect();
        let [file] = &files[..] else {
            panic!("{} files", files.len());
        };

        (file.len(), file.modified().expect("when it was written"))
    }
}

impl Drop for Library {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

fn played_from(library: &Library, effort: Effort, peeks_at: Option<Spot>, shows: Option<Aspect>) {
    let mut lit = Lit::of(&[floor(0.5)]);

    let gpu = lit
        .gpu
        .clone()
        .compiling_beside(&library.0)
        .expect("a place for pipelines");
    let shot = Shot {
        scene: Scene {
            placings: &lit.placings,
            sky: NIGHT,
            ..Scene::default()
        },
        view: down_at_the_floor(NO_STOPS),
        effort,
        size: SIZE,
        since_the_last: Duration::from_millis(16),
        reveals: shows.map(Reveal::of),
    };
    let cover = Cover {
        world_in: Area::whole(SIZE),
        overlays: &[],
        outlines: Outlines::default(),
        helped: None,
        glances: &[],
    };

    lit.studio = Studio::new(&gpu).expect("a studio");
    lit.studio.peeks_at(peeks_at);
    lit.studio
        .filmed_under(
            &lit.world,
            repeat_n(shot, FRAMES),
            &ImageDescription::UNDESCRIBED,
            Some((&cover, SIZE)),
        )
        .expect("frames that ran");
    lit.heard_nothing();
}

#[test]
fn what_is_for_looking_inside_or_standing_still_is_compiled_only_once_it_is_asked_for() {
    if gpu_is_skipped() {
        return;
    }

    let library = Library::new();

    played_from(&library, Effort::LIVE, None, None);

    let played = library.kept();

    played_from(&library, Effort::LIVE, None, None);

    let played_again = library.kept();

    played_from(&library, Effort::LIVE, Some(COLOUR_OF_THE_SURFACES), None);

    let peeked = library.kept();

    played_from(&library, Effort::LIVE, None, Some(Aspect::Normals));

    let shown = library.kept();

    played_from(&library, Effort::REFERENCE, None, None);

    let traced = library.kept();

    assert_eq!(played_again, played);
    assert!(peeked.0 > played.0);
    assert!(shown.0 > peeked.0);
    assert!(traced.0 > shown.0);
}
