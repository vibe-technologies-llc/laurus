use std::{fs, path::Path, time::Duration};

use laurus_asset::Wanted;
use laurus_runtime::{
    Game, Gpu, MaterialDrafts, Opened, Portraits, Roots, Scenario, Sets, SharedNow, SharedValues,
    Stage, Workshop, cooked_ahead, exported, pack_made,
};
use laurus_scene::{Id, SharedFile, Value};
use laurus_script::Faults;

use crate::{
    gpu_is_skipped,
    noding::{
        BLUE, GREEN, HEAD, RED, SHARED, goes_on_until, opened, pixels_in_the_middle, set_up,
        strongest, surfaces_kept,
    },
    staging::{Scratch, gpu},
};

const GLOWS: &str = r#"import laurus;

struct Properties
{
    [Shared("glows")] float3 light;
    [Number(1.0, 0.0, 1.0)] float share;
    [Shared("bright")] float nits;
};

Surface surfaceAt(Place place, Properties my)
{
    Surface surface = Surface(place);

    surface.colour = 0.0;
    surface.reflectance = 0.0;
    surface.glow = my.light * my.share * my.nits;

    return surface;
}
"#;
const OF_NODES: &str = r#"
[nodes.end]
is = "end"
surface = "lit"

[nodes.lit]
is = "surface"
colour = [0.0, 0.0, 0.0]
reflectance = 0.0
glow = "light"
nits = "bright"

[nodes.light]
is = "shared"
reads = "glows"
of = "colour"

[nodes.bright]
is = "shared"
reads = "bright"
"#;

fn of_three_kinds() -> Scratch {
    let scratch = set_up(&[
        format!("{HEAD}code = \"one.slang\"\n"),
        format!("{HEAD}code = \"other.slang\"\n"),
        format!("{HEAD}{OF_NODES}"),
    ]);

    fs::write(scratch.path("one.slang"), GLOWS).expect("a text");
    fs::write(
        scratch.path("other.slang"),
        GLOWS.replace("my.light * my.share", "my.share * my.light"),
    )
    .expect("a text");

    scratch
}

fn seen(stage: &mut Stage, gpu: &Gpu, scratch: &Scratch, squares: usize) -> Vec<[bool; 3]> {
    pixels_in_the_middle(stage, gpu, scratch, squares)
        .into_iter()
        .map(strongest)
        .collect()
}

fn usual_of(stage: &Stage, name: &str) -> Option<Value> {
    Some(stage.shared_values().get(name)?.is.usual())
}

fn red() -> Sets {
    Sets {
        value: "glows".to_owned(),
        colour: [1.0, 0.0, 0.0],
        ..Sets::default()
    }
}

#[test]
fn one_value_changes_every_material_that_reads_it_at_once_and_compiles_nothing() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = of_three_kinds();
    let gpu = gpu();

    let mut stage = opened(&scratch, &gpu);

    let as_the_project_has_it = seen(&mut stage, &gpu, &scratch, 3);
    let kept = surfaces_kept(&scratch);

    let sets = stage.game.world.spawn(red()).id();

    stage.advance(Duration::ZERO);

    let is_bringing = stage.is_bringing().is_some();
    let as_set = seen(&mut stage, &gpu, &scratch, 3);

    stage.game.world.despawn(sets);

    let let_go = seen(&mut stage, &gpu, &scratch, 3);

    fs::write(
        scratch.path("values.toml"),
        SHARED.replace("[0.0, 1.0, 0.0]", "[0.0, 0.0, 1.0]"),
    )
    .expect("values");

    let is_read_again = goes_on_until(&mut stage, |stage| {
        usual_of(stage, "glows") == Some(Value::Three([0.0, 0.0, 1.0]))
    });
    let written_again = seen(&mut stage, &gpu, &scratch, 3);

    assert_eq!(as_the_project_has_it, [GREEN; 3]);
    assert!(!is_bringing);
    assert_eq!(as_set, [RED; 3]);
    assert_eq!(let_go, [GREEN; 3]);
    assert!(is_read_again);
    assert_eq!(written_again, [BLUE; 3]);
    assert_eq!(surfaces_kept(&scratch), kept);
    assert!(stage.missing().is_empty(), "{:?}", stage.missing());
    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}

#[test]
fn a_value_gone_or_of_another_kind_is_told_where_it_is_read_and_what_compiled_is_worn_on() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = of_three_kinds();
    let gpu = gpu();
    let drafts = |stage: &mut Stage, text: &str| {
        let file = SharedFile::read(text).expect("values");

        stage.drafts_shared_values("values.toml", Some(file));
    };
    let said = |file: &str| {
        Workshop::of_this_process()
            .said_of(file)
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
    };

    let mut stage = opened(&scratch, &gpu);

    seen(&mut stage, &gpu, &scratch, 3);

    drafts(&mut stage, &SHARED.replace("values.glows", "values.shines"));

    let is_told = goes_on_until(&mut stage, |stage| stage.missing().len() == 3);
    let of_one_gone = said("one.slang");
    let of_nodes = Workshop::of_this_process().said_of("made-2.toml");
    let worn_on = seen(&mut stage, &gpu, &scratch, 3);

    drafts(
        &mut stage,
        &SHARED.replace("\"colour\"\nusual = [0.0, 1.0, 0.0]", "\"switch\""),
    );

    let is_told_again = goes_on_until(&mut stage, |_| said("one.slang") != of_one_gone);
    let of_another_kind = said("one.slang");

    drafts(&mut stage, SHARED);

    let is_mended = goes_on_until(&mut stage, |stage| stage.missing().is_empty());

    assert!(is_told);
    assert_eq!(
        of_one_gone,
        ["one.slang:5:1: the project shares no value called glows"]
    );
    assert_eq!(
        of_another_kind,
        ["one.slang:5:1: the value glows is a switch, and is read as a colour"]
    );
    assert!(is_told_again && is_mended);
    assert_eq!(worn_on, [GREEN; 3]);

    let node = laurus_scene::MaterialFile::read(&format!("{HEAD}{OF_NODES}"))
        .expect("a material")
        .nodes()
        .expect("nodes")
        .told(laurus_scene::nodes::As::Worn)
        .expect("a text")
        .node_at(of_nodes[0].at.as_ref().expect("a line").line)
        .cloned();

    assert_eq!(node, Id::new("light"));
}

#[test]
fn a_value_set_goes_on_in_a_save_and_is_never_written_into_the_project() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = of_three_kinds();
    let gpu = gpu();
    let slot = Id::new("first").expect("an id");

    let mut stage = opened(&scratch, &gpu);

    stage.game.world.spawn(red());
    stage.save(&slot, None).expect("it is being saved");
    stage.wait_for_its_saves().expect("it is saved");

    let mut later = opened(&scratch, &gpu);

    let before = seen(&mut later, &gpu, &scratch, 3);

    later.load(&slot, Game::default()).expect("it comes back");

    assert_eq!(before, [GREEN; 3]);
    assert_eq!(seen(&mut later, &gpu, &scratch, 3), [RED; 3]);
    assert_eq!(
        fs::read_to_string(scratch.path("values.toml")).ok(),
        Some(SHARED.to_owned())
    );
}

#[test]
fn a_pack_brings_values_of_its_own_and_an_export_holds_them_all() {
    if gpu_is_skipped() {
        return;
    }

    let pack = of_three_kinds();
    let elsewhere = Scratch::with_a_scene();
    let gpu = gpu();

    let made = pack_made(
        &pack.path(""),
        Some("lights"),
        Some(&elsewhere.path("lights.laurus")),
        &elsewhere.folders(),
    )
    .expect("a pack");

    let game = set_up(&[
        format!("{HEAD}{OF_NODES}"),
        format!("{HEAD}code = \"packs/lights/one.slang\"\n"),
        format!("{HEAD}after = \"packs/lights/made-2.toml\"\n"),
    ]);

    fs::write(
        game.path("values.toml"),
        SHARED.replace("[0.0, 1.0, 0.0]", "[0.0, 0.0, 1.0]"),
    )
    .expect("values");

    let mut project = Opened::at(&game.path("")).expect("a project");

    let name = project
        .brings_in_a_pack(&made.path)
        .expect("a pack that is taken in");

    project.project.opens = Some("scene.toml".to_owned());
    project
        .uses_packs(vec![name])
        .expect("a project that is written");

    let mut stage = opened(&game, &gpu);

    let beside_one_another = seen(&mut stage, &gpu, &game, 3);

    stage.game.world.spawn(Sets {
        value: "lights/glows".to_owned(),
        ..red()
    });

    let once_the_packs_is_set = seen(&mut stage, &gpu, &game, 3);

    assert!(stage.missing().is_empty(), "{:?}", stage.missing());
    assert_eq!(made.manifest.values.as_deref(), Some("values.toml"));
    assert_eq!(beside_one_another, [BLUE, GREEN, GREEN]);
    assert_eq!(once_the_packs_is_set, [BLUE, RED, RED]);

    let into = elsewhere.path("export");
    let program = elsewhere.path("program");

    fs::write(&program, "a program").expect("a file");
    cooked_ahead(&game.path(""), &game.folders(), |_| {}).expect("it is cooked");
    exported(&game.path(""), &into, &game.folders(), &program).expect("an export");

    let mut stage = Stage::open(
        &gpu,
        &into.join("game.laurus").join("scene.toml"),
        &elsewhere.folders(),
        Game::default(),
    )
    .expect("a scene");

    assert_eq!(seen(&mut stage, &gpu, &elsewhere, 3), [BLUE, GREEN, GREEN]);
    assert!(stage.missing().is_empty(), "{:?}", stage.missing());
}

#[test]
fn a_ball_shows_a_shared_value_as_the_project_has_it_and_is_made_of_its_file_too() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = of_three_kinds();
    let project = Opened::at(&scratch.path("")).expect("a project");

    let roots = Roots::of(
        &scratch.path("scene.toml"),
        Some(&project),
        &scratch.path("nowhere"),
    );
    let mut portraits = Portraits::new(&gpu(), &scratch.path("library"), Wanted::default());

    let ball = portraits
        .of_a_material(
            "made-0.toml",
            (&MaterialDrafts::new(), &roots, &SharedValues::of(&roots)),
            None,
        )
        .expect("a ball");

    let middle = ball.picture.pixels[(ball.picture.width * (ball.picture.height + 1) / 2) as usize];

    assert!(middle[1] > 100 && middle[0] < middle[1], "{middle:?}");
    assert!(ball.made_of.contains(&scratch.path("values.toml")));
    assert_eq!(SharedValues::of(&roots).each().count(), 4);
}

#[test]
fn the_yard_of_puddles_dries_by_its_script_and_faults_nowhere() {
    let yard = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenes/puddles/yard.toml");
    let scratch = Scratch::with_a_scene();

    let mut scenario =
        Scenario::open(&yard, &scratch.folders(), Game::default()).expect("the yard opens");

    let mut rain = |seconds: u32| {
        for _ in 0..seconds * 60 {
            scenario.advance(Duration::from_nanos(16_666_667), &[]);
        }

        let world = &mut scenario.game.world;

        assert!(world.resource::<Faults>().0.is_empty());

        SharedNow::of(world).get("rain")
    };

    let Some(Value::Number(soon)) = rain(1) else {
        panic!("the yard shares how much it has rained");
    };
    let later = rain(7);

    assert!(soon < 0.75 && soon > 0.5, "{soon}");
    assert_eq!(later, Some(Value::Number(0.0)));
}
