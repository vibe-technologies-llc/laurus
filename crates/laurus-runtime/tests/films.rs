use std::{fs, fs::File, ops::RangeInclusive, path::Path, thread::sleep, time::Duration};

use laurus_color::{Primaries, Transfer};
use laurus_runtime::{Capture, Filming, Game, Size, Stage, captured};
use laurus_scene::{Id, Known};
use laurus_script::{Said, script_keeps_the};
use laurus_video::{Film, MediaSource, Still};

use crate::{
    gpu_is_skipped,
    staging::{Scratch, gpu, shown},
};

const FILM: &[u8] = include_bytes!("../../laurus-video/tests/opus.webm");
const AS_LARGE_AS_THE_FILM: Size = Size {
    width: 64,
    height: 32,
};
const LOOKED_AT: Size = Size {
    width: 96,
    height: 64,
};
const STEPS_OF_A_CODE_APART: f64 = 3.0;
const A_TURN_OF_THE_DECODER: Duration = Duration::from_millis(2);
const WITHIN_THE_GAMUT: RangeInclusive<f64> = 0.01..=0.99;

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

const DIRECTOR: &str = r#"
let ended = "";

fn ends(video) {
    ended += video.id;
    play_video(find("screen"));
}
"#;

fn opened(path: &Path) -> std::io::Result<Box<dyn MediaSource>> {
    Ok(Box::new(File::open(path)?))
}

fn from_half(bits: u16) -> f64 {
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

    stage.play_for(Duration::from_millis(100));

    let cut = capture(&mut stage, AS_LARGE_AS_THE_FILM);
    let apart: Vec<f64> = stills
        .iter()
        .map(|still| farthest_apart(&cut, &as_shown(still)))
        .collect();
    let (nearest, by) = apart
        .iter()
        .copied()
        .enumerate()
        .min_by(|one, other| one.1.total_cmp(&other.1))
        .expect("a still");

    assert!(stage.footage_on_screen().is_some());

    stage.play_for(Duration::from_secs(1));

    let world = &stage.game.world;
    let director = world
        .resource::<Known>()
        .entity(&Id::new("director").expect("an id"))
        .expect("a director");

    let ended = script_keeps_the(world, director, "ended");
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
    assert_eq!(ended, Some(Said::Text("cutscene".to_owned())));
    assert!(stage.footage_on_screen().is_none());
    assert!(
        on_the_screen > 10.0 * around_it.max(1.0),
        "{on_the_screen} against {around_it}"
    );
    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}
