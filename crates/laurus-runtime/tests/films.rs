use std::{
    fs,
    fs::File,
    ops::RangeInclusive,
    path::Path,
    thread::sleep,
    time::{Duration, Instant},
};

use laurus_asset::Wanted;
use laurus_color::{Primaries, Transfer};
use laurus_render::Area;
use laurus_runtime::{
    Capture, Error, Filming, Game, Playhead, Portraits, Saves, Size, Stage, Video, captured,
    settings::{Change, SUBTITLE_SIZE, SUBTITLES},
};
use laurus_scene::{Id, Known};
use laurus_script::{Said, script_keeps_the};
use laurus_video::{Film, MediaSource, Still};

use crate::{
    gpu_is_skipped,
    staging::{Scratch, gpu, shown},
};

const A_FONT: &[u8] = include_bytes!("../../laurus-interface/src/fuzzed/few-signs.ttf");
const SAID_IN_FEW_LETTERS: &str = "WEBVTT\n\n00:00.000 --> 00:00.450\nAVA AV\n";
const FILM: &[u8] = include_bytes!("../../laurus-video/tests/opus.webm");
const AS_LARGE_AS_THE_FILM: Size = Size {
    width: 64,
    height: 32,
};
const LOOKED_AT: Size = Size {
    width: 96,
    height: 64,
};
const SUBTITLED_AT: Size = Size {
    width: 320,
    height: 180,
};
const CAPTURES_UNTIL_THE_PICTURE_SETTLES: usize = 8;
const STEPS_OF_A_CODE_APART: f64 = 3.0;
const THE_STILL_A_TILE_SHOWS: usize = 3;
const A_TURN_OF_THE_DECODER: Duration = Duration::from_millis(2);
const WITHIN_THE_GAMUT: RangeInclusive<f64> = 0.01..=0.99;
const A_STEP: Duration = Duration::from_nanos(1_000_000_000 / 60 + 1);
const COMES_WITHIN: Duration = Duration::from_secs(10);

const SCENE: &str = r#"
laurus = "scene"
version = 1

[sky]
lux = 0.0
sun_height = -30.0

[entities.cutscene]
video = { file = "cut.webm" }

[entities.screen]
place = { at = [0.0, 1.0, -3.0] }
video = { file = "cut.webm", fills_the_screen = false, loops = true, plays = false, wide = 2.0 }

[entities.director]
script = { file = "director.rhai" }

[entities.eye]
name = "eye"
place = { at = [0.0, 1.0, 0.0] }
view = { field = 60.0 }
"#;

const SUBTITLED: &str = r#"
laurus = "scene"
version = 1

[entities.cutscene]
video = { file = "cut.webm" }

[entities.eye]
name = "eye"
place = { at = [0.0, 1.0, 0.0] }
view = { field = 60.0 }
"#;

const TWO_FILMS: &str = r#"
laurus = "scene"
version = 1

[entities.cutscene]
video = { file = "cut.webm" }

[entities.held]
place = { at = [0.0, 1.0, -3.0] }
video = { file = "cut.webm", fills_the_screen = false, wide = 2.0 }

[entities.untouched]
place = { at = [3.0, 1.0, -3.0] }
video = { file = "cut.webm", fills_the_screen = false, wide = 2.0, plays = false }

[entities.eye]
name = "eye"
place = { at = [0.0, 1.0, 0.0] }
view = { field = 60.0 }
"#;

const SAID: &str =
    "WEBVTT\n\n00:00.000 --> 00:00.200\nFirst words\n\n00:00.250 --> 00:00.450\n<i>Then</i> more\n";

const DIRECTOR: &str = r#"
let ended = "";

fn ends(video) {
    ended += video.id;
    play_video(find("screen"));
}
"#;

const ASKS_HOW_IT_IS: &str = r#"
let told = "";

fn ends(video) {
    told += video_state(video);
    play_video(video);
    told += " " + video_state(video);
    stop_video(video);
    told += " " + video_state(video);
}
"#;

const ONE_FILM_AND_A_DIRECTOR: &str = r#"
laurus = "scene"
version = 1

[entities.cutscene]
video = { file = "cut.webm" }

[entities.director]
script = { file = "director.rhai" }
"#;

fn opened(path: &Path) -> std::io::Result<Box<dyn MediaSource>> {
    Ok(Box::new(File::open(path)?))
}

pub fn from_half(bits: u16) -> f64 {
    let sign = if bits >> 15 == 0 { 1.0 } else { -1.0 };
    let exponent = i32::from((bits >> 10) & 0x1f);
    let fraction = f64::from(bits & 0x3ff) / 1024.0;

    sign * match exponent {
        0 => fraction * 2.0_f64.powi(-14),
        _ => (1.0 + fraction) * 2.0_f64.powi(exponent - 15),
    }
}

fn every_still_of(path: &Path) -> Vec<Still> {
    let film = Film::open(path, opened).expect("a film");
    let mut rolling = film.rolls(0.0).expect("a film rolling");
    let mut stills = Vec::new();
    let mut at = 0.0;

    while !rolling.has_ended() {
        match rolling.at(at) {
            Some(still) => {
                at = still.seconds + still.lasts * 1.5;
                stills.push(still);
            }

            None => sleep(A_TURN_OF_THE_DECODER),
        }
    }

    stills
}

fn as_shown(still: &Still) -> Vec<Option<[u8; 3]>> {
    let to_bt709 = Primaries::WORKING
        .adapted_to(Primaries::BT709)
        .expect("a matrix");

    still
        .texels
        .as_chunks::<8>()
        .0
        .iter()
        .map(|texel| {
            let working = [0, 1, 2].map(|channel| {
                from_half(u16::from_ne_bytes([
                    texel[channel * 2],
                    texel[channel * 2 + 1],
                ]))
            });
            let shown = to_bt709.rows.map(|row| {
                row.iter()
                    .zip(working)
                    .map(|(weight, light)| weight * light)
                    .sum::<f64>()
            });

            let is_within_the_gamut = shown.iter().all(|light| WITHIN_THE_GAMUT.contains(light));

            is_within_the_gamut
                .then(|| shown.map(|light| (Transfer::Srgb.encoded(light) * 255.0).round() as u8))
        })
        .collect()
}

fn farthest_apart(captured: &[u8], wanted: &[Option<[u8; 3]>]) -> f64 {
    captured
        .as_chunks::<3>()
        .0
        .iter()
        .zip(wanted)
        .filter_map(|(captured, wanted)| Some((captured, (*wanted)?)))
        .flat_map(|(captured, wanted)| captured.iter().zip(wanted))
        .map(|(one, other)| (f64::from(*one) - f64::from(other)).abs())
        .fold(0.0, f64::max)
}

fn mean_of(pixels: &[u8], within: impl Fn(usize, usize) -> bool) -> f64 {
    let width = LOOKED_AT.width as usize;
    let chosen: Vec<f64> = pixels
        .as_chunks::<3>()
        .0
        .iter()
        .enumerate()
        .filter(|(at, _)| within(at % width, at / width))
        .map(|(_, pixel)| pixel.iter().map(|part| f64::from(*part)).sum::<f64>())
        .collect();

    chosen.iter().sum::<f64>() / chosen.len().max(1) as f64
}

#[test]
fn a_cutscene_is_shown_whole_as_it_was_made_and_a_script_hears_it_end_and_lights_a_screen() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let into = scratch.path("shown.png");

    fs::write(scratch.path("cut.webm"), FILM).expect("a film");
    fs::write(scratch.path("director.rhai"), DIRECTOR).expect("a script");
    fs::write(scratch.path("scene.toml"), SCENE).expect("a scene");

    let stills = every_still_of(&scratch.path("cut.webm"));
    let mut stage = Stage::open(
        &gpu,
        &scratch.path("scene.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a scene");

    let capture = |stage: &mut Stage, size: Size| {
        captured(
            &gpu,
            stage,
            &Capture {
                view: Some("eye"),
                size,
                frames: 4,
                filming: Filming::Settled,
                hdr: false,
                upscalers: None,
                accounts: false,
                counts_rays: false,
                peeks_at: None,
                into: &into,
            },
        )
        .expect("a capture");

        shown(&into).1
    };

    let nearest_still_to = |cut: &[u8]| {
        let apart: Vec<f64> = stills
            .iter()
            .map(|still| farthest_apart(cut, &as_shown(still)))
            .collect();
        let (nearest, by) = apart
            .iter()
            .copied()
            .enumerate()
            .min_by(|one, other| one.1.total_cmp(&other.1))
            .expect("a still");

        (nearest, by, apart)
    };

    stage.play_for(Duration::from_millis(100));

    let asked = Instant::now();
    let mut cut = capture(&mut stage, AS_LARGE_AS_THE_FILM);

    while nearest_still_to(&cut).0 == 0 && asked.elapsed() < COMES_WITHIN {
        sleep(A_TURN_OF_THE_DECODER);
        cut = capture(&mut stage, AS_LARGE_AS_THE_FILM);
    }

    let (nearest, by, apart) = nearest_still_to(&cut);

    assert!(stage.footage_on_screen().is_some());

    stage.play_for(Duration::from_secs(1));

    let director = stage
        .game
        .world
        .resource::<Known>()
        .entity(&Id::new("director").expect("an id"))
        .expect("a director");
    let ended = |stage: &Stage| script_keeps_the(&stage.game.world, director, "ended");
    let hears_it_end = Some(Said::Text("cutscene".to_owned()));

    let asked = Instant::now();

    while ended(&stage) != hears_it_end && asked.elapsed() < COMES_WITHIN {
        sleep(A_TURN_OF_THE_DECODER);
        stage.play_for(A_STEP);
    }

    let ended = ended(&stage);
    let world = capture(&mut stage, LOOKED_AT);
    let width = LOOKED_AT.width as usize;
    let height = LOOKED_AT.height as usize;

    let on_the_screen = mean_of(&world, |x, y| {
        x.abs_diff(width / 2) < 8 && y.abs_diff(height / 2) < 4
    });
    let around_it = mean_of(&world, |x, y| x < 4 && y < 4);

    assert_eq!(stills.len(), 12);
    assert!(by <= STEPS_OF_A_CODE_APART, "{apart:?}");
    assert!((1..=3).contains(&nearest), "{apart:?}");
    assert_eq!(ended, hears_it_end);
    assert!(stage.footage_on_screen().is_none());
    assert!(
        on_the_screen > 10.0 * around_it.max(1.0),
        "{on_the_screen} against {around_it}"
    );
    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}

fn said_at(seconds: f64) -> &'static [&'static str] {
    match seconds {
        _ if seconds < 0.2 => &["First words"],
        _ if (0.25..0.45).contains(&seconds) => &["Then more"],
        _ => &[],
    }
}

#[test]
fn the_subtitles_of_a_project_are_written_in_the_font_it_names_for_them() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let project = "laurus = \"project\"\nversion = 2\nname = \"Film\"\nopens = \"scene.toml\"\n";

    fs::write(scratch.path("cut.webm"), FILM).expect("a film");
    fs::write(scratch.path("cut.vtt"), SAID_IN_FEW_LETTERS).expect("subtitles");
    fs::write(scratch.path("film.ttf"), A_FONT).expect("a font");
    fs::write(scratch.path("scene.toml"), SUBTITLED).expect("a scene");

    let wide = |says: &str| {
        fs::write(scratch.path("project.toml"), says).expect("a project");

        let mut stage = Stage::open(
            &gpu,
            &scratch.path("scene.toml"),
            &scratch.folders(),
            Game::default(),
        )
        .expect("a scene");

        let view = stage.view(Some("eye")).expect("a view");

        stage.play_for(Duration::from_millis(100));
        stage
            .lays_its_interface(Area::whole(SUBTITLED_AT), &view)
            .expect("an interface");

        let shown = stage.subtitles_shown();

        assert_eq!(shown[0].0, "AVA AV");

        shown[0].1.size[0]
    };

    let of_the_engine = wide(project);
    let of_the_project = wide(&format!("{project}subtitle_font = \"film.ttf\"\n"));

    assert_ne!(of_the_engine, of_the_project);
}

#[test]
fn a_cutscene_says_the_cue_of_its_playhead_none_after_its_end_none_when_switched_off_and_larger_when_asked()
 {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let into = scratch.path("said.png");

    fs::write(scratch.path("cut.webm"), FILM).expect("a film");
    fs::write(scratch.path("cut.en.vtt"), SAID).expect("subtitles");
    fs::write(scratch.path("scene.toml"), SUBTITLED).expect("a scene");

    let mut stage = Stage::open(
        &gpu,
        &scratch.path("scene.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a scene");

    let view = stage.view(Some("eye")).expect("a view");
    let cutscene = stage
        .game
        .world
        .resource::<Known>()
        .entity(&Id::new("cutscene").expect("an id"))
        .expect("a cutscene");

    let said = |stage: &mut Stage| {
        stage
            .lays_its_interface(Area::whole(SUBTITLED_AT), &view)
            .expect("an interface");

        let playhead = stage
            .game
            .world
            .get::<Playhead>(cutscene)
            .copied()
            .unwrap_or_default();

        (playhead.seconds, stage.subtitles_shown())
    };
    let capture = |stage: &mut Stage| {
        captured(
            &gpu,
            stage,
            &Capture {
                view: Some("eye"),
                size: SUBTITLED_AT,
                frames: 1,
                filming: Filming::Settled,
                hdr: false,
                upscalers: None,
                accounts: false,
                counts_rays: false,
                peeks_at: None,
                into: &into,
            },
        )
        .expect("a capture");

        shown(&into).1
    };
    let texts = |shown: &[(String, _)]| -> Vec<String> {
        shown.iter().map(|(says, _)| says.clone()).collect()
    };

    stage.play_for(Duration::from_millis(100));

    let (seconds, before) = said(&mut stage);

    assert!(stage.footage_on_screen().is_some());
    assert!(seconds < 0.2, "{seconds}");
    assert_eq!(texts(&before), ["First words"], "{seconds}");

    stage.adjust(Change::Set(SUBTITLES, 0.0));

    let (_, off) = said(&mut stage);
    let mut without_them = capture(&mut stage);

    for _ in 0..CAPTURES_UNTIL_THE_PICTURE_SETTLES {
        let again = capture(&mut stage);

        if again == without_them {
            break;
        }

        without_them = again;
    }

    stage.adjust(Change::Set(SUBTITLES, 1.0));

    let with_them = capture(&mut stage);

    stage.adjust(Change::Set(SUBTITLE_SIZE, 4.0));

    let (_, larger) = said(&mut stage);

    let half = with_them.len() / 2;
    let apart = |from: usize, to: usize| {
        with_them[from..to]
            .iter()
            .zip(&without_them[from..to])
            .map(|(with, without)| with.abs_diff(*without))
            .max()
            .unwrap_or_default()
    };

    assert!(off.is_empty());
    assert!(larger[0].1.size[1] > 1.5 * before[0].1.size[1]);
    assert_eq!(with_them.len(), without_them.len());
    assert!(apart(0, half) <= 1, "{}", apart(0, half));
    assert!(
        apart(half, with_them.len()) > 64,
        "{}",
        apart(half, with_them.len())
    );

    stage.adjust(Change::Set(SUBTITLE_SIZE, 0.0));

    let mut heard = Vec::new();

    for _ in 0..10 {
        stage.play_for(Duration::from_millis(40));
        heard.push(said(&mut stage));
    }

    for (seconds, shown) in &heard {
        assert_eq!(texts(shown), said_at(*seconds), "{seconds}");
    }

    assert!(heard.iter().any(|(_, shown)| texts(shown) == ["Then more"]));

    stage.play_for(Duration::from_secs(1));

    let asked = Instant::now();

    while stage.footage_on_screen().is_some() && asked.elapsed() < COMES_WITHIN {
        sleep(A_TURN_OF_THE_DECODER);
        stage.play_for(A_STEP);
    }

    let (_, after_its_end) = said(&mut stage);

    assert!(stage.footage_on_screen().is_none());
    assert!(after_its_end.is_empty());
    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}

#[test]
fn the_still_a_video_is_shown_by_is_one_some_way_in_as_the_film_is_shown() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();

    fs::write(scratch.path("cut.webm"), FILM).expect("a film");
    fs::write(scratch.path("broken.webm"), "no film at all").expect("a file");

    let stills = every_still_of(&scratch.path("cut.webm"));
    let mut portraits = Portraits::new(&gpu(), &scratch.path("library"), Wanted::default());

    let shown = portraits
        .of_a_film(&scratch.path("cut.webm"))
        .expect("a still");
    let broken = portraits.of_a_film(&scratch.path("broken.webm"));

    let colours: Vec<u8> = shown
        .pixels
        .iter()
        .flat_map(|[red, green, blue, _]| [*red, *green, *blue])
        .collect();
    let apart: Vec<f64> = stills
        .iter()
        .map(|still| farthest_apart(&colours, &as_shown(still)))
        .collect();

    assert_eq!(
        [shown.width, shown.height],
        [AS_LARGE_AS_THE_FILM.width, AS_LARGE_AS_THE_FILM.height]
    );
    assert!(
        apart[THE_STILL_A_TILE_SHOWS] <= STEPS_OF_A_CODE_APART,
        "{apart:?}"
    );
    assert!(apart[0] > STEPS_OF_A_CODE_APART, "{apart:?}");
    assert!(matches!(broken, Err(Error::Film { .. })));
}

fn stood_at(stage: &Stage, id: &str) -> f64 {
    let world = &stage.game.world;
    let video = world
        .resource::<Known>()
        .entity(&Id::new(id).expect("an id"))
        .expect("a video");

    world
        .get::<Playhead>(video)
        .copied()
        .unwrap_or_default()
        .seconds
}

#[test]
fn a_script_is_told_a_video_is_over_and_no_longer_once_it_plays_it_again() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();

    fs::write(scratch.path("cut.webm"), FILM).expect("a film");
    fs::write(scratch.path("director.rhai"), ASKS_HOW_IT_IS).expect("a script");
    fs::write(scratch.path("scene.toml"), ONE_FILM_AND_A_DIRECTOR).expect("a scene");

    let mut stage = Stage::open(
        &gpu,
        &scratch.path("scene.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a scene");

    let director = stage
        .game
        .world
        .resource::<Known>()
        .entity(&Id::new("director").expect("an id"))
        .expect("a director");
    let told = |stage: &Stage| script_keeps_the(&stage.game.world, director, "told");
    let is_quiet = |stage: &Stage| told(stage) == Some(Said::Text(String::new()));

    stage.play_for(A_STEP);

    let asked = Instant::now();

    while is_quiet(&stage) && asked.elapsed() < COMES_WITHIN {
        sleep(A_TURN_OF_THE_DECODER);
        stage.play_for(A_STEP);
    }

    assert_eq!(
        told(&stage),
        Some(Said::Text("over opening stopped".to_owned()))
    );
}

#[test]
fn a_game_saved_while_videos_play_comes_back_with_each_where_it_stood() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let slot = Id::new("halfway").expect("an id");
    let folders = scratch.folders();

    fs::write(scratch.path("cut.webm"), FILM).expect("a film");
    fs::write(scratch.path("scene.toml"), TWO_FILMS).expect("a scene");

    let opened = || {
        Stage::open(&gpu, &scratch.path("scene.toml"), &folders, Game::default()).expect("a scene")
    };
    let mut stage = opened();

    stage.play_for(Duration::from_millis(100));

    let held = stage
        .game
        .world
        .resource::<Known>()
        .entity(&Id::new("held").expect("an id"))
        .expect("a video");

    stage
        .game
        .world
        .get_mut::<Video>(held)
        .expect("a video")
        .paused = true;
    stage.play_for(Duration::from_millis(150));

    let [played, paused] = ["cutscene", "held"].map(|id| stood_at(&stage, id));

    stage.save(&slot, None).expect("it is asked for");
    stage.wait_for_its_saves().expect("it is saved");
    drop(stage);

    let mut back = opened();

    back.load(&slot, Game::default()).expect("it is loaded");
    back.play_for(A_STEP);

    let [played_on, still_paused] = ["cutscene", "held"].map(|id| stood_at(&back, id));

    assert!(
        played > 0.2 && paused > 0.05 && paused < played - 0.1,
        "{played} {paused}"
    );
    assert!(
        (played..played + 0.1).contains(&played_on),
        "{played} {played_on}"
    );
    assert!((still_paused - paused).abs() < 1e-9);
    assert!(stood_at(&back, "untouched") <= 0.0);
    assert!(back.footage_on_screen().is_some());

    let file = back.game.world.resource::<Saves>().path(&slot);
    let text = fs::read_to_string(&file).expect("a save");
    let older: String = text
        .split("\n[films]\n")
        .enumerate()
        .map(|(which, part)| match which {
            0 => part,
            _ => part.find("\n[").map_or("", |next| &part[next..]),
        })
        .collect();

    fs::write(&file, &older).expect("a save");
    back.load(&slot, Game::default()).expect("it is loaded");
    back.play_for(A_STEP);

    assert_ne!(older, text);
    assert!(stood_at(&back, "cutscene") < 0.1);
}
