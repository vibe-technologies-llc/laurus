use std::{
    env, fs,
    path::Path,
    process,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

use bevy_ecs::entity::Entity;
use glam::{Affine3A, DVec3, Mat3, Vec3};
use laurus_asset::{Joint, Library, Model, Plain, Rig, Skin, imported, rows_of};
use laurus_physics::{Limbs, Trailed};
use laurus_scene::{Clock, Dress, Id, Known, Place, Scene, Standing};
use laurus_script::{Faults, Scripts};
use toml::Table;

use super::{Chains, Swing, Swings, scale_of};
use crate::{
    cloths::{Weaves, framed},
    game::{Game, STEP, Taped},
    models::woven::woven,
    motion::{GoesOnAlone, HeldAt, HeldClip, Posture, Rigs, shown_now},
    ragdolls::Ragdoll,
    regions::{LooksFrom, Regions},
    saves::{comes_back_in, names_what_has_none, section_of},
};

const SLOWEST: Duration = Duration::from_nanos(1_000_000_000 / 30 + 1);
const A_SIXTIETH: Duration = Duration::from_nanos(1_000_000_000 / 60 + 1);
const FAST: Duration = Duration::from_nanos(1_000_000_000 / 144);
const RATES: [Duration; 3] = [SLOWEST, A_SIXTIETH, FAST];

const RUNNER: &str = "models/runner.glb";
const HEADER: &str = "laurus = \"scene\"\nversion = 1\n";
const HAIR: &str = "swing.joint = \"hair 1\"";
const TIPS: [&str; 4] = ["hair 6", "left scarf 6", "right scarf 6", "strap 3"];
const CHAINS: [(&str, usize); 4] = [
    ("hair", 6),
    ("left scarf", 6),
    ("right scarf", 6),
    ("strap", 3),
];
const METRES_APART_AT_ANOTHER_FRAME_RATE: f64 = 0.08;
const METRES_APART_WHERE_A_CLIP_LEAPS: f64 = 0.01;
const METRES_THAT_ARE_ROUNDING: f64 = 1e-4;

static FOLDERS: AtomicUsize = AtomicUsize::new(0);

fn in_a_folder<T>(does: impl FnOnce(&Path) -> T) -> T {
    let folder = env::temp_dir().join(format!(
        "laurus-swings-{}-{}",
        process::id(),
        FOLDERS.fetch_add(1, Ordering::Relaxed)
    ));

    fs::create_dir_all(&folder).expect("a folder");

    let done = does(&folder);

    fs::remove_dir_all(&folder).ok();
    done
}

fn read_from(path: &Path, library: &Path) -> Model {
    imported(path, &Library::in_folder(library.to_owned()))
        .expect("a model")
        .it
}

fn scenes() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenes")
}

fn made() -> Game {
    let mut game = Game::default();

    let mut runner = in_a_folder(|folder| read_from(&scenes().join(RUNNER), folder));

    game.world
        .resource_mut::<Rigs>()
        .keep(RUNNER, &mut runner.rig);
    game.world
        .resource_mut::<Scripts>()
        .read(
            "scripts/halts.rhai",
            include_str!("../../../../../scenes/scripts/halts.rhai"),
        )
        .expect("a script");
    game
}

fn begun(text: &str) -> (Game, Scene) {
    let mut game = made();

    let scene = Scene::read(text, game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");
    (game, scene)
}

fn sample_with_no_wind() -> (Game, Scene) {
    begun(&include_str!("../../../../../scenes/swings.toml").replace("speed = 6.0", "speed = 0.0"))
}

fn sample() -> (Game, Scene) {
    begun(include_str!("../../../../../scenes/swings.toml"))
}

fn someone(place: &str, parts: &str, swing: &str) -> String {
    format!(
        "\n[entities.someone]\n{place}\nmodel.file = \"{RUNNER}\"\n{parts}\n\n[entities.swing]\nparent = \"someone\"\n{swing}\n"
    )
}

fn stands_with(swing: &str) -> Game {
    begun(&format!("{HEADER}{}", someone("place = {}", "", swing))).0
}

fn in_a_wind(swing: &str, beside: &str) -> Game {
    let wind = "\n[wind]\ntoward = 90.0\nspeed = 12.0\n";

    begun(&format!(
        "{HEADER}{wind}{}{beside}",
        someone("place = {}", "", swing)
    ))
    .0
}

fn entity(game: &Game, name: &str) -> Entity {
    game.world
        .resource::<Known>()
        .entity(&Id::new(name).expect("an id"))
        .expect("it is known")
}

fn plays_until(game: &mut Game, frame: Duration, steps: u64) {
    while game.world.resource::<Clock>().steps < steps {
        game.advance(frame);
    }
}

fn no_script_failed(game: &Game) {
    let faults = &game.world.resource::<Faults>().0;

    assert!(faults.is_empty(), "{faults:?}");
}

fn joint(game: &Game, name: &str, joint: &str) -> DVec3 {
    let figure = entity(game, name);
    let posture = game.world.get::<Posture>(figure).expect("a posture");
    let joint = posture.joint_named(joint).expect("a joint");

    framed(&shown_now(&game.world, figure)).transform_point3(joint.translation.as_dvec3())
}

fn within(game: &Game, name: &str, named: &str) -> DVec3 {
    let figure = entity(game, name);
    let framed = framed(&shown_now(&game.world, figure));

    framed.inverse().transform_point3(joint(game, name, named))
}

fn as_the_clips_have_it(game: &Game, name: &str, joint: &str) -> DVec3 {
    let posture = game
        .world
        .get::<Posture>(entity(game, name))
        .expect("a posture");
    let joint = posture.rig().joint_named(joint).expect("a joint");

    posture.settled()[joint].translation.as_dvec3()
}

fn lengths_of(place: impl Fn(&str) -> DVec3) -> Vec<f64> {
    let long = |chain: &str, many: usize| {
        let places: Vec<DVec3> = (1..=many)
            .map(|bone| place(&format!("{chain} {bone}")))
            .collect();

        places
            .windows(2)
            .map(|two| two[0].distance(two[1]))
            .collect::<Vec<_>>()
    };

    CHAINS
        .iter()
        .flat_map(|(chain, many)| long(chain, *many))
        .collect()
}

fn lengths(game: &Game, name: &str) -> Vec<f64> {
    lengths_of(|named| joint(game, name, named))
}

fn settled_lengths(game: &Game, name: &str) -> Vec<f64> {
    lengths_of(|named| as_the_clips_have_it(game, name, named))
}

fn assert_lengths_are(game: &Game, name: &str, were: &[f64]) {
    for (is, was) in lengths(game, name).iter().zip(were) {
        assert!((is - was).abs() < METRES_THAT_ARE_ROUNDING, "{is} {was}");
    }
}

fn hung(game: &Game, name: &str) -> Option<super::Hung> {
    game.world
        .get::<Swings>(entity(game, name))
        .and_then(Swings::hung)
}

#[test]
fn it_hangs_as_it_comes_to_rest_from_the_first_frame_on_and_stays_there() {
    let soft = "swing = { joint = \"hair 1\", stiff = 0.02 }";

    for (swing, stays_as_made) in [(HAIR, true), (soft, false)] {
        let mut game = stands_with(swing);

        game.advance(Duration::ZERO);

        let began = joint(&game, "someone", "hair 6");
        let made = as_the_clips_have_it(&game, "someone", "hair 6");

        assert_eq!(began.distance(made) < 0.01, stays_as_made, "{began} {made}");

        for _ in 0..240 {
            game.advance(A_SIXTIETH);

            let is = joint(&game, "someone", "hair 6");

            assert!(is.distance(began) < 4e-3, "{swing}: {is} {began}");
        }
    }
}

#[test]
fn who_runs_halts_and_turns_is_followed_alike_at_every_frame_rate_at_bones_as_long_as_they_were() {
    let just_after_the_halt = (600..=640).step_by(4);
    let moments: Vec<u64> = [90, 180, 300, 420, 560]
        .into_iter()
        .chain(just_after_the_halt)
        .chain([660, 700])
        .collect();

    let [slowest, sixtieth, fast] = RATES.map(|frame| {
        let (mut game, _) = sample();

        game.advance(Duration::ZERO);

        let long = lengths(&game, "runner");

        let seen: Vec<[DVec3; 4]> = moments
            .iter()
            .map(|steps| {
                plays_until(&mut game, frame, *steps);
                assert_lengths_are(&game, "runner", &long);
                TIPS.map(|tip| within(&game, "runner", tip))
            })
            .collect();

        no_script_failed(&game);
        seen
    });

    for (others, frame) in [(&slowest, SLOWEST), (&sixtieth, A_SIXTIETH)] {
        for ((is, was), step) in others.iter().zip(&fast).zip(&moments) {
            for ((is, was), tip) in is.iter().zip(was).zip(TIPS) {
                assert!(
                    is.distance(*was) < METRES_APART_AT_ANOTHER_FRAME_RATE,
                    "{frame:?} {step} {tip}: {}",
                    is.distance(*was)
                );
            }
        }
    }
}

fn plays_exactly_to(game: &mut Game, frame: impl Fn(u64) -> Duration, steps: u64) {
    let until = STEP * steps as u32;

    loop {
        let clock = *game.world.resource::<Clock>();
        let left = until.saturating_sub(clock.since_the_start);

        if left.is_zero() {
            break;
        }

        game.advance(frame(clock.frames).min(left));
    }
}

#[test]
fn where_a_clip_leaps_what_swings_is_thrown_alike_at_every_frame_rate() {
    let the_loop_ends_at = 796;
    let moments: Vec<u64> = (716..=860)
        .step_by(2)
        .filter(|step| *step != the_loop_ends_at)
        .collect();
    let uneven = |number: u64| Duration::from_micros(4_000 + number * 7_919 % 29_000);
    let rates: [&dyn Fn(u64) -> Duration; 4] = [&|_| SLOWEST, &|_| A_SIXTIETH, &|_| FAST, &uneven];

    let of_each = rates.map(|frame| {
        let (mut game, _) = sample();

        let seen: Vec<[DVec3; 4]> = moments
            .iter()
            .map(|steps| {
                plays_exactly_to(&mut game, frame, *steps);
                TIPS.map(|tip| within(&game, "runner", tip))
            })
            .collect();

        no_script_failed(&game);
        seen
    });

    let [_, at_sixty, _, _] = &of_each;

    for (rate, seen) in of_each.iter().enumerate() {
        for ((is, was), step) in seen.iter().zip(at_sixty).zip(&moments) {
            for (tip, (is, was)) in TIPS.iter().zip(is.iter().zip(was)) {
                let apart = is.distance(*was);

                assert!(
                    apart < METRES_APART_WHERE_A_CLIP_LEAPS,
                    "{tip} at {step} of rate {rate}: {apart}"
                );
            }
        }
    }
}

#[test]
fn hair_lags_behind_who_runs_and_swings_past_as_they_halt() {
    let (mut game, _) = sample_with_no_wind();

    let back = |game: &Game| {
        within(game, "runner", "hair 6").z - as_the_clips_have_it(game, "runner", "hair 6").z
    };

    plays_until(&mut game, A_SIXTIETH, 300);

    let mut behind = 0.0;

    while game.world.resource::<Clock>().steps < 600 {
        game.advance(A_SIXTIETH);
        behind -= back(&game) / 300.0;
    }

    let mut farthest_ahead = f64::NEG_INFINITY;

    while game.world.resource::<Clock>().steps < 660 {
        game.advance(A_SIXTIETH);
        farthest_ahead = farthest_ahead.max(back(&game));
    }

    assert!(behind > 0.03, "{behind}");
    assert!(farthest_ahead > 0.02, "{farthest_ahead}");
}

fn deepest_in_a_limb(game: &Game, name: &str) -> f64 {
    let figure = entity(game, name);
    let framed = framed(&shown_now(&game.world, figure));
    let posture = game.world.get::<Posture>(figure).expect("a posture");
    let swings = game.world.get::<Swings>(figure).expect("it swings");
    let swinging = swings.0.as_ref().expect("it swings");

    let places = |stands: &[Affine3A]| -> Vec<DVec3> {
        swinging
            .chains
            .strands
            .iter()
            .enumerate()
            .flat_map(|(strand, _)| swinging.chains.joints_of(strand).skip(1))
            .map(|joint| framed.transform_point3(stands[joint].translation.as_dvec3()))
            .collect()
    };
    let limbs = |stands: &[Affine3A]| -> Vec<[DVec3; 2]> {
        swinging
            .limbs
            .iter()
            .map(|limb| {
                [Vec3::ZERO, limb.reaches].map(|end| {
                    framed.transform_point3(stands[limb.joint].transform_point3(end).as_dvec3())
                })
            })
            .collect()
    };
    let deep = |stands: &[Affine3A]| -> Vec<f64> {
        let limbs = limbs(stands);

        places(stands)
            .iter()
            .flat_map(|at| {
                limbs
                    .iter()
                    .zip(&swinging.limbs)
                    .map(|([from, to], limb)| {
                        let along = *to - *from;
                        let share =
                            ((*at - *from).dot(along) / along.length_squared()).clamp(0.0, 1.0);

                        f64::from(limb.round) * scale_of(&framed)
                            - at.distance(*from + along * share)
                    })
                    .collect::<Vec<_>>()
            })
            .collect()
    };

    let rests = deep(swinging.chains.rest());

    deep(posture.stood())
        .iter()
        .zip(rests)
        .map(|(is, was)| is - was.max(0.0))
        .fold(f64::NEG_INFINITY, f64::max)
}

#[test]
fn nothing_swings_into_a_limb_of_who_wears_it() {
    for frame in RATES {
        let (mut game, _) = sample();
        let mut deepest = f64::NEG_INFINITY;

        plays_until(&mut game, frame, 1);

        while game.world.resource::<Clock>().steps < 900 {
            game.advance(frame);
            deepest = deepest.max(deepest_in_a_limb(&game, "runner"));
        }

        assert!(deepest < 0.015, "{frame:?}: {deepest}");
    }
}

#[test]
fn who_is_set_elsewhere_takes_what_swings_along_without_a_whip() {
    for frame in RATES {
        let mut game = stands_with(HAIR);

        plays_until(&mut game, frame, 30);

        let hung = within(&game, "someone", "hair 6");
        let figure = entity(&game, "someone");

        *game.world.get_mut::<Place>(figure).expect("a place") = Place {
            at: [30.0, 4.0, -12.0],
            bearing: 130.0,
            ..Place::default()
        };

        while game.world.resource::<Clock>().steps < 90 {
            game.advance(frame);

            let is = within(&game, "someone", "hair 6");

            assert!(is.distance(hung) < 0.05, "{frame:?} {is} {hung}");
        }
    }
}

#[test]
fn no_number_a_scene_can_say_bursts_it_or_changes_its_lengths() {
    let mut said: Vec<String> = [
        "stiff = 0.0",
        "stiff = 100000.0",
        "weighs = 0.001",
        "weighs = 100000.0",
        "slowed = 0.0",
        "slowed = 2.0",
        "most = 0.0",
        "most = 180.0",
        "thick = 0.0",
        "thick = 100.0",
        "drag = 0.0",
        "drag = 1000.0",
        "share = 0.0",
        "stiff = 100000.0, weighs = 0.001, drag = 1000.0, thick = 100.0, slowed = 0.0",
        "stiff = 0.0, weighs = 100000.0, slowed = 0.0, most = 180.0",
    ]
    .map(str::to_owned)
    .to_vec();

    said.push(String::new());

    for said in said {
        let text = include_str!("../../../../../scenes/swings.toml").replace(
            "[entities.runner-hair]\nparent = \"runner\"\nswing.joint = \"hair 1\"",
            &format!(
                "[entities.runner-hair]\nparent = \"runner\"\nswing = {{ joint = \"hair 1\", {said} }}"
            ),
        );
        let (mut game, _) = begun(&text.replace("speed = 6.0", "speed = 40.0"));

        game.advance(Duration::ZERO);

        let long = lengths(&game, "runner");

        while game.world.resource::<Clock>().steps < 260 {
            game.advance(A_SIXTIETH);
            assert_lengths_are(&game, "runner", &long);
        }

        let hung = hung(&game, "runner").expect("it swings");
        let fastest = hung
            .0
            .iter()
            .flatten()
            .flat_map(|trailed| &trailed.speeds)
            .map(|speed| speed.length())
            .fold(0.0, f32::max);

        assert!(fastest < 100.0, "{said}: {fastest}");
    }
}

#[test]
fn no_joint_bends_further_than_is_said() {
    let mut game = in_a_wind(
        "swing = { joint = \"left scarf 1\", stiff = 0.0, weighs = 0.02, most = 12.0 }",
        "",
    );

    plays_until(&mut game, A_SIXTIETH, 240);

    let bends = |stands: &[Affine3A], above: usize, below: usize| {
        let [above, below] = [above, below].map(|joint| super::chains::turn(&stands[joint]));

        above.inverse() * below
    };
    let posture = game
        .world
        .get::<Posture>(entity(&game, "someone"))
        .expect("a posture");

    let farthest = (1..6)
        .map(|bone| {
            let [above, below] = [bone, bone + 1].map(|bone| {
                posture
                    .rig()
                    .joint_named(&format!("left scarf {bone}"))
                    .expect("a joint")
            });

            bends(posture.stood(), above, below)
                .angle_between(bends(posture.settled(), above, below))
                .to_degrees()
        })
        .fold(0.0, f32::max);

    assert!((11.0..12.2).contains(&farthest), "{farthest}");
}

#[test]
fn a_share_of_nothing_shows_the_clips_and_half_of_it_half_the_way() {
    let bent = |share: f32| {
        let mut game = in_a_wind(
            &format!("swing = {{ joint = \"hair 1\", drag = 3.0, share = {share:?} }}"),
            "",
        );

        plays_until(&mut game, A_SIXTIETH, 240);
        joint(&game, "someone", "hair 6").distance(as_the_clips_have_it(&game, "someone", "hair 6"))
    };

    let [none, half, all] = [0.0, 0.5, 1.0].map(bent);

    assert!(none < METRES_THAT_ARE_ROUNDING, "{none}");
    assert!(half > all * 0.2 && half < all * 0.8, "{half} {all}");
}

#[test]
fn a_wind_blows_it_and_none_does_behind_a_wall() {
    let wall = "\n[entities.wall]\nplace.at = [-2.0, 1.5, 0.0]\nsolid.size = [0.2, 3.0, 12.0]\n";
    let swing = "swing = { joint = \"left scarf 1\", stiff = 0.004, weighs = 0.06, drag = 3.0 }";
    let blown = |mut game: Game, frame: Duration| {
        plays_until(&mut game, frame, 240);
        hung(&game, "someone").expect("it swings").0[0]
            .clone()
            .expect("it swings")
    };
    let tip = |hung: &Trailed| hung.ends[5];

    let [slowest, sixtieth, fast] = RATES.map(|frame| blown(in_a_wind(swing, ""), frame));
    let behind = blown(in_a_wind(swing, wall), A_SIXTIETH);
    let still = blown(stands_with(swing), A_SIXTIETH);

    assert!(slowest == sixtieth && sixtieth == fast);

    let [fast, behind, still] = [&fast, &behind, &still].map(tip);

    assert!(fast.x > still.x + 0.2, "{fast} {still}");
    assert!((behind.x - still.x).abs() < 0.03, "{behind} {still}");
}

#[test]
fn a_draught_blows_it_where_it_lies_and_not_beside_it() {
    let swing = "swing = { joint = \"left scarf 1\", stiff = 0.004, weighs = 0.06, drag = 3.0 }";
    let draught = |at: f64| {
        let mut game = begun(&format!(
            "{HEADER}{}\n[entities.draught]\nplace = {{ at = [{at:?}, 1.0, 0.0], bearing = 90.0 }}\nsolid.size = [4.0, 4.0, 4.0]\nfluid = {{ density = 1.2, speed = 9.0 }}\n",
            someone("place = {}", "", swing)
        ))
        .0;

        plays_until(&mut game, A_SIXTIETH, 240);
        joint(&game, "someone", "left scarf 6").x
    };

    let [within, beside] = [0.0, 20.0].map(draught);

    assert!(within > beside + 0.15, "{within} {beside}");
}

#[test]
fn a_tape_played_back_swings_everything_to_the_bit_as_it_was() {
    let (mut game, _) = sample();
    let (mut again, _) = sample();

    game.record();
    plays_until(&mut game, FAST, 240);

    let tape: Vec<Taped> = game.recorded();

    for taped in &tape {
        again.replay(taped);
    }

    assert!(hung(&game, "runner").is_some());
    assert_eq!(hung(&game, "runner"), hung(&again, "runner"));
}

#[test]
fn it_goes_on_from_a_save_as_it_swung() {
    let (mut game, scene) = sample();

    plays_until(&mut game, A_SIXTIETH, 260);
    names_what_has_none(&mut game.world, &Regions::default());

    let all: Vec<Entity> = ["runner", "waits"].map(|name| entity(&game, name)).to_vec();
    let section = section_of(&mut game.world, &scene, &all).to_string();
    let read: Table = section.parse().expect("toml");
    let (mut back, _) = sample();

    comes_back_in(&mut back.world, &read);
    back.advance(Duration::ZERO);

    for name in ["runner", "waits"] {
        assert_eq!(hung(&game, name), hung(&back, name), "{name}");
    }
}

#[test]
fn a_save_from_before_anything_swung_is_read_and_what_hangs_comes_to_rest() {
    let (mut game, scene) = sample();

    plays_until(&mut game, A_SIXTIETH, 30);
    names_what_has_none(&mut game.world, &Regions::default());

    let all = [entity(&game, "waits")];
    let mut section = section_of(&mut game.world, &scene, &all);
    let (mut back, _) = sample();

    section.remove("swings").expect("it is kept in the save");
    comes_back_in(&mut back.world, &section);
    back.advance(Duration::ZERO);

    assert!(hung(&back, "waits").is_some());
}

const HEAD: &str = "\n[entities.head]\nparent = \"someone\"\nbone = { joint = \"head\", width = 0.2, length = 0.2 }\n";

fn trotting(beside: &str) -> Game {
    let floor = "\n[entities.floor]\nplace.at = [0.0, -0.5, 0.0]\nsolid.size = [40.0, 1.0, 40.0]\n";

    begun(&format!(
        "{HEADER}{floor}{HEAD}{}",
        someone(
            "place = {}",
            &format!("walker = {{}}\nmotion.clip = \"run\"\n{beside}"),
            HAIR
        )
    ))
    .0
}

#[test]
fn who_goes_limp_and_rises_keeps_what_swings_on_and_never_jerks_it() {
    let mut game = trotting("ragdoll = { rises_after = 1.0, rises_over = 0.6 }");

    plays_until(&mut game, A_SIXTIETH, 60);

    let figure = entity(&game, "someone");
    let mut was = joint(&game, "someone", "hair 6");
    let mut fastest = 0.0_f64;
    let mut has_been_limp = false;
    let mut has_risen = false;

    game.world
        .get_mut::<Ragdoll>(figure)
        .expect("a ragdoll")
        .is_limp = true;

    while game.world.resource::<Clock>().steps < 1800 {
        game.advance(A_SIXTIETH);

        let is = joint(&game, "someone", "hair 6");
        let is_limp = game.world.get::<Limbs>(figure).is_some();

        fastest = fastest.max(is.distance(was));
        was = is;
        has_risen |= has_been_limp && !is_limp;
        has_been_limp |= is_limp;
        assert_lengths_are(&game, "someone", &settled_lengths(&game, "someone"));
    }

    assert!(has_been_limp && has_risen);
    assert!(fastest < 0.3, "{fastest}");
}

#[test]
fn what_is_gripped_goes_where_a_joint_that_swings_is() {
    let mut game = in_a_wind(
        "swing = { joint = \"left scarf 1\", stiff = 0.004, weighs = 0.06, drag = 3.0 }",
        "\n[entities.bell]\nparent = \"someone\"\ngrip.joint = \"left scarf 6\"\n",
    );

    plays_until(&mut game, A_SIXTIETH, 120);

    let bell = game
        .world
        .get::<Standing>(entity(&game, "bell"))
        .expect("it stands")
        .at;
    let hangs = joint(&game, "someone", "left scarf 6");
    let made = as_the_clips_have_it(&game, "someone", "left scarf 6");

    assert!(bell.distance(hangs) < 1e-3, "{bell} {hangs}");
    assert!(bell.distance(made) > 0.1, "{bell} {made}");
}

#[test]
fn one_no_eye_is_near_is_left_alone_and_taken_up_again_without_a_jerk() {
    let mut game = trotting("");

    let looks_from = |game: &mut Game, far: f64| {
        game.world.insert_resource(LooksFrom::Here(DVec3::X * far));
    };

    looks_from(&mut game, 3.0);
    plays_until(&mut game, A_SIXTIETH, 60);
    looks_from(&mut game, 500.0);
    game.advance(A_SIXTIETH);

    let left = hung(&game, "someone");
    let mut was = within(&game, "someone", "hair 6");

    plays_until(&mut game, A_SIXTIETH, 120);

    let alone = hung(&game, "someone");

    looks_from(&mut game, 3.0);

    let mut farthest = 0.0_f64;

    for frame in 0..60 {
        game.advance(A_SIXTIETH);

        let is = within(&game, "someone", "hair 6");

        if frame > 0 {
            farthest = farthest.max(is.distance(was));
        }

        was = is;
    }

    assert_eq!((left, alone), (None, None));
    assert!(hung(&game, "someone").is_some());
    assert!(farthest < 0.06, "{farthest}");
}

#[test]
fn a_figure_swings_alike_at_the_origin_and_far_from_it() {
    let swings_at = |at: f64| {
        let (mut game, _) = begun(&format!(
            "{HEADER}\n[entities.ship]\nplace.at = [{at:?}, 0.0, {at:?}]\n{}",
            someone(
                "parent = \"ship\"\nplace = {}",
                "motion.clip = \"run\"",
                HAIR
            )
        ));

        plays_until(&mut game, A_SIXTIETH, 90);
        within(&game, "someone", "hair 6")
    };

    let [near, far] = [0.0, 3e5].map(swings_at);

    assert!(near.distance(far) < 1e-3, "{near} {far}");
}

#[test]
fn one_twice_as_large_swings_at_bones_twice_as_long() {
    let soft = "swing = { joint = \"left scarf 1\", stiff = 0.004, weighs = 0.06, drag = 3.0 }";
    let hangs = |scale: f32| {
        let (mut game, _) = begun(&format!(
            "{HEADER}\n[wind]\ntoward = 90.0\nspeed = 12.0\n{}",
            someone(&format!("place.scale = {scale:?}"), "", soft)
        ));

        plays_until(&mut game, A_SIXTIETH, 240);
        (
            lengths(&game, "someone"),
            joint(&game, "someone", "left scarf 6"),
        )
    };
    let (short, _) = hangs(1.0);
    let (long, blown) = hangs(2.0);

    for (short, long) in short.iter().zip(&long) {
        assert!((short * 2.0 - long).abs() < METRES_THAT_ARE_ROUNDING);
    }

    assert!(blown.x > 0.2, "{blown}");
}

fn looked_at(game: &mut Game, seconds: f32) -> DVec3 {
    let of = entity(game, "someone");

    game.world.resource_mut::<HeldAt>().0 = Some(HeldClip {
        of,
        clip: None,
        seconds,
        alone: false,
    });
    game.stand();
    within(game, "someone", "hair 6")
}

#[test]
fn it_swings_where_a_clip_is_looked_at_as_it_goes_and_rests_where_it_is_dragged_to() {
    let mut game = trotting("");

    let rests = looked_at(&mut game, 0.1);
    let mut swings = rests;
    let mut afresh = trotting("");

    for frame in 1..=60 {
        swings = looked_at(&mut game, 0.1 + frame as f32 * 0.4 / 60.0);
    }

    looked_at(&mut game, 0.1);

    let dragged_there = looked_at(&mut game, 0.5);
    let rests_there = looked_at(&mut afresh, 0.5);

    assert!(swings.distance(rests) > 0.01, "{swings} {rests}");
    assert!(
        swings.distance(dragged_there) > 0.01,
        "{swings} {dragged_there}"
    );
    assert!(
        dragged_there.distance(rests_there) < 1e-6,
        "{dragged_there} {rests_there}"
    );
}

#[test]
fn a_model_that_goes_on_alone_in_the_editor_swings() {
    let mut game = trotting("");

    game.stand();

    let rests = within(&game, "someone", "hair 6");
    let of = entity(&game, "someone");
    let mut farthest = 0.0_f64;

    for _ in 0..60 {
        *game.world.resource_mut::<GoesOnAlone>() = GoesOnAlone {
            of: Some(of),
            passed: A_SIXTIETH,
        };
        game.stand();
        farthest = farthest.max(within(&game, "someone", "hair 6").distance(rests));
    }

    assert!(farthest > 0.02, "{farthest}");
}

fn hanging_from(name: &str, under: Option<u32>, at: Vec3, turned: Mat3) -> Joint {
    Joint {
        name: name.to_owned(),
        under,
        rows: rows_of(&Affine3A::from_mat3_translation(turned, at)),
    }
}

fn with_branches(turned: Mat3) -> Arc<Rig> {
    let still = Mat3::IDENTITY;
    let joints = vec![
        hanging_from("root", None, Vec3::Y, turned),
        hanging_from("tail 1", Some(0), Vec3::new(0.0, 0.0, -0.1), still),
        hanging_from("tail 2", Some(1), Vec3::new(0.02, 0.0, -0.2), still),
        hanging_from("tail 3", Some(2), Vec3::new(0.03, 0.0, -0.2), still),
        hanging_from("tuft", Some(2), Vec3::new(0.1, 0.0, 0.0), still),
        hanging_from("wisp", Some(4), Vec3::new(0.0, 0.05, 0.0), still),
        hanging_from("arm", Some(0), Vec3::new(0.5, 0.0, 0.0), still),
    ];

    Arc::new(Rig {
        skins: vec![Skin {
            joints: (0..joints.len() as u32).collect(),
            into_the_joints: vec![rows_of(&Affine3A::IDENTITY); joints.len()],
        }],
        joints,
        clips: Vec::new(),
        morphs: Vec::new(),
        dials: Vec::new(),
        skulls: Vec::new(),
        pieces: Vec::new(),
    })
}

fn swing_of(joint: &str, to: &str) -> Swing {
    Swing {
        joint: joint.to_owned(),
        to: to.to_owned(),
        ..Swing::default()
    }
}

#[test]
fn what_branches_off_hangs_from_the_longest_way_down_and_a_joint_beside_it_stays() {
    let rig = with_branches(Mat3::IDENTITY);
    let named = |chains: &Chains| -> Vec<Vec<String>> {
        (0..chains.strands.len())
            .map(|strand| {
                chains
                    .joints_of(strand)
                    .map(|joint| rig.joints[joint].name.clone())
                    .collect()
            })
            .collect()
    };

    let all = Chains::of(&rig, vec![swing_of("tail 1", "")]);
    let part = Chains::of(&rig, vec![swing_of("tail 1", "tail 2")]);
    let astray = Chains::of(&rig, vec![swing_of("tail 1", "arm")]);
    let none = Chains::of(&rig, vec![swing_of("no such joint", "")]);

    assert_eq!(
        named(&all),
        [vec!["tail 1", "tail 2", "tail 3"], vec!["tuft", "wisp"]]
    );
    assert!(!all.swings(0) && !all.swings(6));
    assert_eq!(named(&part), [vec!["tail 1", "tail 2"]]);
    assert!(part.swings(3) && part.swings(5));
    assert_eq!(named(&astray), named(&all));
    assert!(none.strands.is_empty());
}

fn creature(says: &str, turned: Mat3) -> Game {
    let mut game = Game::default();

    game.world
        .resource_mut::<Rigs>()
        .keep("creature.glb", &mut with_branches(turned));

    let scene = Scene::read(
        &format!(
            "{HEADER}\n[entities.creature]\nplace = {{}}\nmodel.file = \"creature.glb\"\n\n[entities.tail]\nparent = \"creature\"\nswing = {{ joint = \"tail 1\", {says} }}\n"
        ),
        game.registry(),
    )
    .expect("a scene");

    game.begin(&scene).expect("it begins");
    game
}

#[test]
fn a_mirrored_skeleton_swings_as_the_one_it_mirrors() {
    let swings = |turned: Mat3| {
        let mut game = creature("stiff = 0.05", turned);

        plays_until(&mut game, A_SIXTIETH, 60);
        ["tail 2", "tail 3", "tuft", "wisp"].map(|name| joint(&game, "creature", name))
    };

    let as_made = swings(Mat3::IDENTITY);
    let mirrored = swings(Mat3::from_diagonal(Vec3::new(-1.0, 1.0, 1.0)));

    for (is, was) in mirrored.iter().zip(as_made) {
        assert!(
            is.distance(was * DVec3::new(-1.0, 1.0, 1.0)) < 1e-3,
            "{is} {was}"
        );
        assert!(was.y < 0.99, "{was}");
    }
}

#[test]
fn a_clip_shown_alone_swings_nothing() {
    let mut game = creature("stiff = 0.0", Mat3::IDENTITY);

    let of = entity(&game, "creature");

    game.stand();

    let hung = within(&game, "creature", "tail 3");

    game.world.resource_mut::<HeldAt>().0 = Some(HeldClip {
        of,
        clip: Some("still".to_owned()),
        seconds: 0.0,
        alone: true,
    });
    game.stand();

    let alone = within(&game, "creature", "tail 3");
    let made = as_the_clips_have_it(&game, "creature", "tail 3");

    assert!(hung.distance(made) > 0.03, "{hung} {made}");
    assert!(alone.distance(made) < METRES_THAT_ARE_ROUNDING);
}

#[test]
fn what_a_swing_says_may_change_as_it_swings_and_taking_it_away_lets_the_clips_be() {
    let mut game = creature("stiff = 0.2", Mat3::IDENTITY);

    plays_until(&mut game, A_SIXTIETH, 30);

    let stiff = joint(&game, "creature", "tail 3");
    let swing = entity(&game, "tail");

    game.world.get_mut::<Swing>(swing).expect("a swing").stiff = 0.0;
    game.advance(A_SIXTIETH);

    let soon = joint(&game, "creature", "tail 3");

    plays_until(&mut game, A_SIXTIETH, 300);

    let limp = joint(&game, "creature", "tail 3");

    game.world.entity_mut(swing).remove::<Swing>();
    game.advance(A_SIXTIETH);

    let let_be = joint(&game, "creature", "tail 3");
    let made = as_the_clips_have_it(&game, "creature", "tail 3");

    assert!(soon.distance(stiff) < 0.02, "{soon} {stiff}");
    assert!(limp.distance(stiff) > 0.05, "{limp} {stiff}");
    assert!(let_be.distance(made) < METRES_THAT_ARE_ROUNDING);
}

fn frames_of(mut game: Game) -> f64 {
    game.world
        .insert_resource(LooksFrom::Here(DVec3::new(0.0, 1.5, 4.0)));
    plays_until(&mut game, A_SIXTIETH, 60);

    let mut frames: Vec<f64> = (0..300)
        .map(|_| {
            let began = Instant::now();

            game.advance(A_SIXTIETH);
            began.elapsed().as_secs_f64() * 1e3
        })
        .collect();

    frames.sort_by(f64::total_cmp);
    frames[frames.len() / 2]
}

fn a_hundred(parts: &str, children: &str) -> String {
    let mut text = format!("{HEADER}\n[wind]\ntoward = 70.0\nspeed = 6.0\n");

    for figure in 0..100 {
        let [x, z] = [figure % 10, figure / 10].map(|place| f64::from(place) - 5.0);

        text += &format!(
            "\n[entities.figure-{figure}]\nplace.at = [{x:?}, 0.0, {z:?}]\nmodel.file = \"{RUNNER}\"\nmotion.clip = \"run\"\n{parts}\n"
        );
        text += &children.replace("NUMBER", &figure.to_string());
    }

    text
}

#[test]
#[ignore = "it measures and proves nothing"]
fn what_swinging_costs_beside_a_cape_and_in_a_hundred_figures() {
    let mut cape = in_a_folder(|folder| {
        let path = folder.join("cape.glb");

        fs::write(&path, Plain::Cape.as_glb()).expect("a model");
        read_from(&path, folder)
    });

    let weave = woven(&mut cape).expect("a cloth");
    let swings = "\n[entities.hair-NUMBER]\nparent = \"figure-NUMBER\"\nswing.joint = \"hair 1\"\n";
    let scarves = "\n[entities.left-NUMBER]\nparent = \"figure-NUMBER\"\nswing = { joint = \"left scarf 1\", stiff = 0.004, weighs = 0.06, drag = 3.0 }\n\n[entities.right-NUMBER]\nparent = \"figure-NUMBER\"\nswing = { joint = \"right scarf 1\", stiff = 0.004, weighs = 0.06, drag = 3.0 }\n\n[entities.strap-NUMBER]\nparent = \"figure-NUMBER\"\nswing = { joint = \"strap 1\", weighs = 4.0 }\n";
    let capes = "\n[entities.cape-NUMBER]\nparent = \"figure-NUMBER\"\nmodel.file = \"models/cape.glb\"\ncloth.weighs = 0.35\n\n[entities.collar-NUMBER]\nparent = \"cape-NUMBER\"\npin = { at = [0.0, 1.47, -0.1], size = [0.6, 0.04, 0.4], joint = \"chest\" }\n";
    let all_four = format!("{swings}{scarves}");

    for (what, children) in [
        ("nothing", ""),
        ("hair", swings),
        ("four chains", &all_four),
        ("a cape", capes),
    ] {
        let mut medians: Vec<f64> = (0..3)
            .map(|_| {
                let mut game = made();
                let mut weaves = Weaves::default();

                weaves.keep(
                    Dress {
                        file: "models/cape.glb".to_owned(),
                        ..Dress::default()
                    },
                    &weave.clone().into(),
                );
                game.world.insert_resource(weaves);

                let scene =
                    Scene::read(&a_hundred("", children), game.registry()).expect("a scene");

                game.begin(&scene).expect("it begins");
                frames_of(game)
            })
            .collect();

        medians.sort_by(f64::total_cmp);
        println!(
            "a hundred figures with {what}: {:.3} ms a frame, {:.3} at least",
            medians[1], medians[0]
        );
    }
}

const SOFT_SCARF: &str = "swing = { joint = \"left scarf 1\", stiff = 0.004, weighs = 0.06 }";
const SCARF: [&str; 6] = [
    "left scarf 1",
    "left scarf 2",
    "left scarf 3",
    "left scarf 4",
    "left scarf 5",
    "left scarf 6",
];
const HOW_FAR_THE_BOX_IS_UNDER_THE_TIP: f64 = 0.2;
const HALF_THE_BOX: DVec3 = DVec3::new(0.3, 0.1, 0.3);

fn lowest_of_the_hair_of_who_lies_limp(frame: Duration, swing: &str) -> f64 {
    let floor = "\n[entities.floor]\nplace.at = [0.0, -0.5, 0.0]\nsolid.size = [40.0, 1.0, 40.0]\n";
    let (mut game, _) = begun(&format!(
        "{HEADER}{floor}{HEAD}{}",
        someone("place = {}", "ragdoll = {}", swing)
    ));
    let figure = entity(&game, "someone");

    plays_until(&mut game, frame, 30);
    game.world
        .get_mut::<Ragdoll>(figure)
        .expect("a ragdoll")
        .is_limp = true;
    plays_until(&mut game, frame, 1200);

    (2..=6)
        .map(|bone| joint(&game, "someone", &format!("hair {bone}")).y)
        .fold(f64::INFINITY, f64::min)
}

#[test]
fn long_hair_of_who_lies_limp_lies_on_the_floor_unless_it_is_said_to_meet_nothing() {
    let unmet = "swing = { joint = \"hair 1\", meets_solids = false }";

    let lies = RATES.map(|frame| lowest_of_the_hair_of_who_lies_limp(frame, HAIR));
    let sinks = lowest_of_the_hair_of_who_lies_limp(A_SIXTIETH, unmet);

    eprintln!("LIES {lies:?} {sinks}");

    for lies in lies {
        assert!(lies > -0.02, "{lies}");
    }

    assert!(sinks < lies[1] - 0.1, "{sinks} {}", lies[1]);
}

fn scarf_over_a_box(
    frame: Duration,
    swing: &str,
    at: DVec3,
    scale: f64,
) -> (f64, DVec3, Option<super::Hung>) {
    let someone = someone(
        &format!(
            "place = {{ at = [{:?}, 0.0, {:?}], scale = {scale:?} }}",
            at.x, at.z
        ),
        "",
        swing,
    );
    let (mut alone, _) = begun(&format!("{HEADER}{someone}"));

    plays_until(&mut alone, A_SIXTIETH, 60);

    let hangs = joint(&alone, "someone", "left scarf 6");
    let half = HALF_THE_BOX * scale;

    let middle = hangs + DVec3::Y * ((HOW_FAR_THE_BOX_IS_UNDER_THE_TIP * scale) - half.y);
    let size = half * 2.0;

    let boxed = format!(
        "\n[entities.box]\nplace.at = [{:?}, {:?}, {:?}]\nsolid.size = [{:?}, {:?}, {:?}]\n",
        middle.x, middle.y, middle.z, size.x, size.y, size.z
    );
    let (mut game, _) = begun(&format!("{HEADER}{someone}{boxed}"));

    plays_until(&mut game, frame, 240);

    let deepest = SCARF
        .iter()
        .map(|named| {
            let inside = half - (joint(&game, "someone", named) - middle).abs();

            inside.min_element()
        })
        .fold(f64::NEG_INFINITY, f64::max);

    (
        deepest,
        within(&game, "someone", "left scarf 6"),
        hung(&game, "someone"),
    )
}

#[test]
fn a_scarf_lies_over_what_is_solid_alike_at_every_frame_rate_near_the_origin_and_far_from_it() {
    let unmet = format!(
        "{} , meets_solids = false }}",
        SOFT_SCARF.trim_end_matches(" }")
    );

    let [slowest, sixtieth, fast] =
        RATES.map(|frame| scarf_over_a_box(frame, SOFT_SCARF, DVec3::ZERO, 1.0));
    let far = scarf_over_a_box(A_SIXTIETH, SOFT_SCARF, DVec3::new(3e5, 0.0, 3e5), 1.0);
    let large = scarf_over_a_box(A_SIXTIETH, SOFT_SCARF, DVec3::ZERO, 2.0);
    let through = scarf_over_a_box(A_SIXTIETH, &unmet, DVec3::ZERO, 1.0);

    assert!(slowest.2 == sixtieth.2 && sixtieth.2 == fast.2);
    assert!(sixtieth.0 < 0.01, "{}", sixtieth.0);
    assert!(far.0 < 0.01, "{}", far.0);
    assert!(large.0 < 0.02, "{}", large.0);
    assert!(through.0 > 0.04, "{}", through.0);
    assert!(
        sixtieth.1.distance(far.1) < 1e-2,
        "{} {}",
        sixtieth.1,
        far.1
    );
}

#[test]
fn a_chain_no_longer_than_a_hand_meets_nothing_until_its_figure_lies_limp() {
    let (mut game, _) = sample();

    game.advance(Duration::ZERO);

    let swings = game
        .world
        .get::<Swings>(entity(&game, "runner"))
        .expect("it swings");
    let swinging = swings.0.as_ref().expect("it swings");
    let meets: Vec<(bool, bool)> = (0..swinging.chains.strands.len())
        .map(|strand| (swinging.meets(strand, false), swinging.meets(strand, true)))
        .collect();

    assert!(meets.contains(&(true, true)), "{meets:?}");
    assert!(meets.contains(&(false, true)), "{meets:?}");
}
