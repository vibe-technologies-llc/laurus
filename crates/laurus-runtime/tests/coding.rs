use std::{fs, path::Path, thread, time::Duration};

use laurus_asset::{Library, Made, SurfaceWorked, Wanted};
use laurus_runtime::{
    Capture, CodeDrafts, Filming, Game, Gpu, MaterialDrafts, Portraits, Roots, SharedValues, Size,
    Stage, Texts, Workshop, captured, cooked_ahead, exported,
};
use laurus_scene::{MaterialFile, Value};

use crate::{
    gpu_is_skipped,
    staging::{Scratch, gpu, gpu_checking_every_shader_it_uses, shown},
};

const SCENE: &str = r#"
laurus = "scene"
version = 1

[sky]
lux = 0.0

[entities.square]
place = { at = [10.0, 0.0, 0.0], bearing = 90.0, scale = 2.0 }
model = { file = "models/square.gltf", nits = 100.0, wears = "WORN" }

[entities.eyes]
place = { at = [5.0, 1.0, 1.0], bearing = 90.0 }
view = { field = 45.0, stops = 10.0 }
"#;
const IN_A_MIRROR: &str = r#"
[entities.screen]
place = { bearing = 90.0, scale = 2.0 }
model = { file = "models/square.gltf", nits = 100.0, wears = "lit.toml" }

[entities.beyond]
place = { at = [-2.0, -1.0, -1.0], bearing = 90.0, scale = 4.0 }
model = { file = "models/square.gltf", nits = 100.0, wears = "beyond.toml" }
"#;
const HEAD: &str = "laurus = \"material\"\nversion = 1\n";
const LIT: &str = "code = \"looks/lit.slang\"\n";
const TEXT: &str = r#"import laurus;
import shared.brightness;

struct Properties
{
    [Colour(0.0, 1.0, 0.0)] float3 light;
    [Switch(1)] bool isLit;
};

Surface surfaceAt(Place place, Properties my)
{
    Surface surface = Surface(place);

    surface.colour = 0.0;
    surface.reflectance = 0.0;
    surface.glow = my.isLit ? my.light * brightness() : float3(0.0);

    return surface;
}
"#;
const BRIGHTNESS: &str = "float brightness() { return 100.0; }\n";
const RED: [bool; 3] = [true, false, false];
const GREEN: [bool; 3] = [false, true, false];
const BLUE: [bool; 3] = [false, false, true];
const DARK: [bool; 3] = [false; 3];
const LONG_ENOUGH: usize = 400;

fn set_up(text: &str) -> Scratch {
    let scratch = Scratch::with_a_scene();

    for folder in ["looks", "shared"] {
        fs::create_dir_all(scratch.path(folder)).expect("a folder");
    }

    for (file, held) in [
        ("scene.toml", SCENE.replace("WORN", "lit.toml").as_str()),
        ("lit.toml", &format!("{HEAD}{LIT}")),
        ("looks/lit.slang", text),
        ("shared/brightness.slang", BRIGHTNESS),
    ] {
        fs::write(scratch.path(file), held).expect("a file");
    }

    scratch
}

fn opened(scene: &Path, scratch: &Scratch, gpu: &Gpu) -> Stage {
    Stage::open(gpu, scene, &scratch.folders(), Game::default()).expect("a scene")
}

fn colour_of(stage: &mut Stage, gpu: &Gpu, scratch: &Scratch) -> [bool; 3] {
    let into = &scratch.path("shown.png");
    let capture = Capture {
        view: Some("eyes"),
        size: Size {
            width: 33,
            height: 33,
        },
        frames: 1,
        filming: Filming::Settled,
        hdr: false,
        upscalers: None,
        accounts: false,
        counts_rays: false,
        peeks_at: None,
        into,
    };

    captured(gpu, stage, &capture).expect("a capture");

    let (info, pixels) = shown(into);

    let middle = &pixels[16 * info.line_size + 16 * 3..];
    let strongest = middle[..3].iter().copied().max().unwrap_or(0);

    [0, 1, 2].map(|part| middle[part] == strongest && strongest > 100)
}

fn goes_on_until(stage: &mut Stage, holds: impl Fn(&Stage) -> bool) -> bool {
    (0..LONG_ENOUGH).any(|_| {
        thread::sleep(Duration::from_millis(20));
        stage.advance(Duration::ZERO);

        holds(stage)
    })
}

fn surfaces_kept(scratch: &Scratch) -> usize {
    fs::read_dir(scratch.path("library/surfaces")).map_or(0, Iterator::count)
}

#[test]
fn code_is_worn_followed_as_it_is_written_and_kept_where_it_no_longer_compiles() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = set_up(TEXT);
    let gpu = gpu();
    let writes = |file: &str, text: &str| {
        fs::write(scratch.path(file), text).expect("a file");
    };

    let mut stage = opened(&scratch.path("scene.toml"), &scratch, &gpu);

    let as_written = colour_of(&mut stage, &gpu, &scratch);

    writes(
        "looks/lit.slang",
        &TEXT.replace("0.0, 1.0, 0.0", "1.0, 0.0, 0.0"),
    );

    let is_red = |stage: &mut Stage| {
        goes_on_until(stage, |_| surfaces_kept(&scratch) == 2)
            && goes_on_until(stage, |stage| stage.is_bringing().is_none())
    };

    assert!(is_red(&mut stage));

    let written_again = colour_of(&mut stage, &gpu, &scratch);

    writes("looks/lit.slang", &TEXT.replace("my.isLit ?", "my.isLot ?"));

    let is_told = goes_on_until(&mut stage, |stage| {
        stage.missing().contains("looks/lit.slang")
    });
    let said = Workshop::of_this_process().said_of("looks/lit.slang");
    let while_it_is_broken = colour_of(&mut stage, &gpu, &scratch);

    writes("looks/lit.slang", TEXT);

    let is_mended = goes_on_until(&mut stage, |stage| stage.missing().is_empty());

    assert!(goes_on_until(&mut stage, |stage| stage
        .is_bringing()
        .is_none()));

    let mended = colour_of(&mut stage, &gpu, &scratch);

    writes(
        "shared/brightness.slang",
        &BRIGHTNESS.replace("100.0", "0.0"),
    );

    let is_heard = goes_on_until(&mut stage, |_| surfaces_kept(&scratch) == 3)
        && goes_on_until(&mut stage, |stage| stage.is_bringing().is_none());
    let without_light = colour_of(&mut stage, &gpu, &scratch);

    assert_eq!(as_written, GREEN);
    assert_eq!(written_again, RED);
    assert!(is_told);
    assert_eq!(while_it_is_broken, RED);
    assert!(is_mended);
    assert_eq!(mended, GREEN);
    assert!(is_heard);
    assert_eq!(without_light, DARK);
    assert!(
        said.iter()
            .any(|said| said.at.as_ref().is_some_and(|at| at.line == 16)),
        "{said:?}"
    );
    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}

#[test]
fn what_is_written_to_have_a_hole_has_it_in_a_mirror_too_and_closes_once_it_is_not() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = set_up(TEXT);
    let gpu = gpu_checking_every_shader_it_uses();
    let writes = |file: &str, text: &str| {
        fs::write(scratch.path(file), text).expect("a file");
    };
    let holed = TEXT.replace(
        "surface.colour = 0.0;",
        "surface.colour = 0.0; surface.alpha = 0.0;",
    );

    writes(
        "scene.toml",
        &format!("{}{IN_A_MIRROR}", SCENE.replace("WORN", "mirror.toml")),
    );
    writes(
        "mirror.toml",
        &format!("{HEAD}metal = 1.0\nroughness = 0.0\n"),
    );
    writes(
        "beyond.toml",
        &format!("{HEAD}colour = [0.0, 0.0, 0.0]\nglow = [1.0, 0.0, 0.0]\nnits = 100.0\n"),
    );

    let mut stage = opened(&scratch.path("scene.toml"), &scratch, &gpu);

    let whole = colour_of(&mut stage, &gpu, &scratch);

    let mut seen_once_it_says = |text: &str, surfaces: usize| {
        writes("looks/lit.slang", text);

        let is_followed = goes_on_until(&mut stage, |_| surfaces_kept(&scratch) == surfaces)
            && goes_on_until(&mut stage, |stage| stage.is_bringing().is_none());

        assert!(is_followed);

        colour_of(&mut stage, &gpu, &scratch)
    };

    let open = seen_once_it_says(&holed, 2);
    let closed = seen_once_it_says(&TEXT.replace("Switch(1)", "Switch(true)"), 3);

    assert_eq!(whole, GREEN);
    assert_eq!(open, RED);
    assert_eq!(closed, GREEN);
    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}

#[test]
fn a_value_set_anew_changes_the_picture_and_compiles_nothing() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = set_up(TEXT);
    let gpu = gpu();

    let mut stage = opened(&scratch.path("scene.toml"), &scratch, &gpu);

    let as_declared = colour_of(&mut stage, &gpu, &scratch);

    let mut drafted = MaterialFile::read(&format!("{HEAD}{LIT}")).expect("a material");

    drafted
        .sets_a_value("light", Value::Three([0.0, 0.0, 1.0]))
        .expect("a colour");
    stage.drafts_a_material("lit.toml", Some(drafted.clone()));
    stage.advance(Duration::ZERO);

    let is_bringing = stage.is_bringing().is_some();
    let as_set = colour_of(&mut stage, &gpu, &scratch);

    drafted
        .sets_a_value("isLit", Value::Flag(false))
        .expect("a switch");
    stage.drafts_a_material("lit.toml", Some(drafted));
    stage.advance(Duration::ZERO);

    let switched_off = colour_of(&mut stage, &gpu, &scratch);

    assert_eq!(as_declared, GREEN);
    assert!(!is_bringing);
    assert_eq!(as_set, BLUE);
    assert_eq!(switched_off, DARK);
    assert_eq!(surfaces_kept(&scratch), 1);
}

#[test]
fn code_that_never_compiled_or_is_told_to_be_cut_shows_that_it_does_not_work_and_is_said() {
    if gpu_is_skipped() {
        return;
    }

    let gpu = gpu();

    for (text, says) in [
        (TEXT.replace("Surface surface =", "Surface surface"), ""),
        (TEXT.replace("shared.brightness", "shared.gone"), ""),
        (TEXT.to_owned(), "alpha = \"cut\"\n"),
        (TEXT.to_owned(), "transmission = 0.5\n"),
    ] {
        let scratch = set_up(&text);

        fs::write(scratch.path("lit.toml"), format!("{HEAD}{LIT}{says}")).expect("a file");

        let scene = fs::read_to_string(scratch.path("scene.toml")).expect("a scene");

        fs::write(
            scratch.path("scene.toml"),
            scene.replace("lux = 0.0", "lux = 100000.0"),
        )
        .expect("a file");

        let mut stage = opened(&scratch.path("scene.toml"), &scratch, &gpu);

        assert_ne!(colour_of(&mut stage, &gpu, &scratch), GREEN, "{says}");
        assert_eq!(
            stage.missing().into_iter().collect::<Vec<_>>(),
            ["looks/lit.slang"],
            "{says}"
        );
    }
}

#[test]
fn code_is_seen_on_a_ball_and_told_by_all_it_is_made_of() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = set_up(TEXT);
    let roots = Roots::of(&scratch.path("scene.toml"), None, &scratch.path("nowhere"));
    let mut portraits = Portraits::new(&gpu(), &scratch.path("library"), Wanted::default());

    let ball = portraits
        .of_a_material(
            "lit.toml",
            (&MaterialDrafts::new(), &roots, &SharedValues::of(&roots)),
            None,
        )
        .expect("a ball");

    let middle = ball.picture.pixels[(ball.picture.width * (ball.picture.height + 1) / 2) as usize];

    assert!(middle[1] > 100 && middle[0] < middle[1], "{middle:?}");
    assert_eq!(
        ball.made_of,
        [
            scratch.path("lit.toml"),
            scratch.path("looks/lit.slang"),
            scratch.path("shared/brightness.slang"),
        ]
    );
}

fn as_a_project(scratch: &Scratch) {
    fs::write(
        scratch.path("project.toml"),
        "laurus = \"project\"\nversion = 1\nname = \"yard\"\nopens = \"scene.toml\"\n",
    )
    .expect("a file");
}

#[test]
fn code_is_cooked_ahead_and_played_out_of_an_export_that_asks_for_no_compiler() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = set_up(TEXT);
    let elsewhere = Scratch::with_a_scene();
    let into = elsewhere.path("export");
    let program = elsewhere.path("program");
    let gpu = gpu();

    as_a_project(&scratch);
    fs::write(&program, "a program").expect("a file");

    let project = scratch.path("");
    let cooked = cooked_ahead(&project, &elsewhere.folders(), |_| {}).expect("it is cooked");
    let again = cooked_ahead(&project, &elsewhere.folders(), |_| {}).expect("it is cooked");

    exported(&project, &into, &elsewhere.folders(), &program).expect("an export");

    let pack = into.join("game.laurus");
    let packed = Library::in_folder(pack.join("cooked"));
    let roots = Roots::of(&pack.join("scene.toml"), None, &scratch.path("nowhere"));

    let looked = Workshop::with(None).works_out(
        "looks/lit.slang",
        Texts {
            roots: &roots,
            drafts: &CodeDrafts::new(),
            shared: &SharedValues::default(),
        },
        &packed,
    );

    let mut stage = opened(&pack.join("scene.toml"), &elsewhere, &gpu);

    assert_eq!((cooked.made, cooked.failed), (2, 0));
    assert_eq!((again.made, again.there_before), (0, 2));
    assert!(looked.found.is_ok_and(|worked| worked.made == Made::Before));
    assert_eq!(colour_of(&mut stage, &gpu, &elsewhere), GREEN);
    assert!(stage.missing().is_empty(), "{:?}", stage.missing());
}

struct Bench {
    scratch: Scratch,
    library: Library,
    roots: Roots,
}

impl Bench {
    fn set_up() -> Self {
        let scratch = set_up(TEXT);

        Self {
            library: Library::in_folder(scratch.path("library")),
            roots: Roots::of(&scratch.path("scene.toml"), None, &scratch.path("nowhere")),
            scratch,
        }
    }

    fn worked_by(&self, workshop: &Workshop) -> laurus_runtime::Looked {
        workshop.works_out(
            "looks/lit.slang",
            Texts {
                roots: &self.roots,
                drafts: &CodeDrafts::new(),
                shared: &SharedValues::default(),
            },
            &self.library,
        )
    }

    fn sources(&self) -> [u8; 32] {
        let drafts = CodeDrafts::new();
        let texts = Texts {
            roots: &self.roots,
            drafts: &drafts,
            shared: &SharedValues::default(),
        };

        texts
            .gathered("looks/lit.slang")
            .1
            .expect("texts that are there")
            .digest()
    }
}

#[test]
fn without_a_compiler_what_was_cooked_goes_on_and_what_was_not_says_how_to_get_one() {
    let bench = Bench::set_up();
    let without = Workshop::with(None);

    let never_cooked = bench.worked_by(&without);
    let said = without.said_of("looks/lit.slang");
    let cooked = bench.worked_by(&Workshop::default());
    let goes_on = bench.worked_by(&without);

    assert!(never_cooked.found.is_err());
    assert!(
        said.iter().any(|said| said.says.contains("shader-slang")),
        "{said:?}"
    );
    assert!(
        cooked
            .found
            .is_ok_and(|worked| worked.made == Made::JustNow)
    );
    assert!(
        goes_on
            .found
            .is_ok_and(|worked| worked.made == Made::Before)
    );
    assert!(without.said_of("looks/lit.slang").is_empty());
    assert!(cooked.at.contains("shared/brightness.slang"));

    fs::remove_dir_all(bench.scratch.path("library")).ok();
}

#[test]
fn what_was_cooked_with_another_vocabulary_or_compiler_is_worked_out_anew_where_one_is_there() {
    let bench = Bench::set_up();
    let sources = bench.sources();

    bench
        .worked_by(&Workshop::default())
        .found
        .expect("it is cooked");

    let of_today = bench.library.worked_surface(&sources).expect("it is kept");

    for before in [
        SurfaceWorked {
            vocabulary: [1; 32],
            ..of_today.clone()
        },
        SurfaceWorked {
            compiler: "an older one".to_owned(),
            ..of_today.clone()
        },
    ] {
        bench
            .library
            .keeps_a_worked_surface(&sources, &before)
            .expect("it is kept");

        let without = bench.worked_by(&Workshop::with(None));
        let with = bench.worked_by(&Workshop::default());

        assert!(
            without
                .found
                .is_ok_and(|worked| worked.made == Made::Before)
        );
        assert!(with.found.is_ok_and(|worked| worked.made == Made::JustNow));
        assert_eq!(
            bench.library.worked_surface(&sources).expect("it is kept"),
            of_today
        );
    }
}

#[test]
fn what_was_cooked_and_is_broken_is_worked_out_anew() {
    let bench = Bench::set_up();
    let sources = bench.sources();

    let kept_at = bench.library.path_of_a_worked_surface(&sources);

    bench
        .worked_by(&Workshop::default())
        .found
        .expect("it is cooked");

    let whole = fs::read(&kept_at).expect("it is kept");
    let of_today = bench.library.worked_surface(&sources).expect("it is kept");
    let reaches_past_the_seam = SurfaceWorked {
        words: of_today.words[..of_today.words.len() / 2].to_vec(),
        ..of_today
    };

    let breaks: [&dyn Fn(); 2] = [
        &|| fs::write(&kept_at, &whole[..whole.len() / 2]).expect("a file"),
        &|| {
            bench
                .library
                .keeps_a_worked_surface(&sources, &reaches_past_the_seam)
                .expect("it is kept");
        },
    ];

    for broken in breaks {
        broken();

        let without = bench.worked_by(&Workshop::with(None));
        let with = bench.worked_by(&Workshop::default());

        assert!(without.found.is_err());
        assert!(with.found.is_ok_and(|worked| worked.made == Made::JustNow));
        assert_eq!(fs::read(&kept_at).expect("it is kept"), whole);
    }
}
