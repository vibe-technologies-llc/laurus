use std::{
    env, fs,
    path::Path,
    process,
    sync::Arc,
    thread::sleep,
    time::{Duration, Instant},
};

use assert_no_alloc::assert_no_alloc;
use glam::{DVec3, Vec3};
use laurus_audio::{
    Bands, Clip, Desk, Ears, Enters, From, Group, Heard, MOST_REFLECTIONS, Meter, MeterChange,
    Mixer, Piece, RATE, Score, Sounding, Treated, Treatment, Treatments, Way, Ways, When,
    desk_and_mixer,
};

use crate::wave::wave;

const LAYERS: usize = 8;
const SECONDS: usize = 10;
const MUSIC_OF_A_GAME: &str = "../../scenes/parkour/sounds/music.ogg";
const FRAMES_AT_ONCE: usize = 1024;

const AT_ONCE: Enters = Enters {
    from: From::Seconds(0.0),
    when: When::AtOnce,
    over: 0.0,
    gain: 1.0,
    rests: false,
};

fn tone(rate: u32, seconds: usize, hertz: f64) -> Vec<f32> {
    (0..rate as usize * seconds)
        .map(|frame| {
            let at = frame as f64 / f64::from(rate);

            0.05 * (at * hertz * std::f64::consts::TAU).sin() as f32
        })
        .flat_map(|sample| [sample, sample])
        .collect()
}

fn read_whole(rate: u32, hertz: f64) -> Piece {
    Piece::Clip(Arc::new(
        Clip::of(rate, 2, tone(rate, SECONDS, hertz)).expect("a clip"),
    ))
}

fn read_as_it_is_heard(name: &str, rate: u32, hertz: f64) -> Piece {
    let path = env::temp_dir().join(format!("laurus-{name}-{hertz}-{}.wav", process::id()));
    let samples: Vec<i16> = tone(rate, 40, hertz)
        .into_iter()
        .map(|sample| (sample * 32_000.0) as i16)
        .collect();

    fs::write(&path, wave(2, rate, &samples)).expect("a file");

    let piece = Piece::read(&path).expect("a reel");

    assert!(matches!(piece, Piece::Reel(_)));

    piece
}

fn forgets(name: &str) {
    for layer in 0..LAYERS {
        let hertz = hertz_of(layer);

        fs::remove_file(
            env::temp_dir().join(format!("laurus-{name}-{hertz}-{}.wav", process::id())),
        )
        .ok();
    }
}

fn hertz_of(layer: usize) -> f64 {
    110.0 * (layer + 1) as f64
}

fn scored(layer: impl Fn(usize) -> Piece) -> Score {
    scored_by(Meter::of(120.0, 4), layer)
}

fn scored_round_a_range(layer: impl Fn(usize) -> Piece) -> Score {
    let meter = Meter::of(120.0, 4).with_changes(&[MeterChange {
        bar: 2,
        tempo: 190.0,
        beats: 3,
    }]);

    scored_by(meter, layer).loops_between(1.25, 4.5)
}

fn scored_by(meter: Meter, layer: impl Fn(usize) -> Piece) -> Score {
    let mut score = Score::new(meter, true).of_group(Group::numbered(0));

    for index in 0..LAYERS {
        score.takes(layer(index)).expect("a layer");
    }

    score
}

fn heard_everywhere() -> Heard {
    Ears {
        at: DVec3::ZERO,
        ahead: Vec3::NEG_Z,
        up: Vec3::Y,
    }
    .hear(&Sounding {
        at: DVec3::ZERO,
        decibels: -20.0,
        pitch: 1.0,
        across: 0.1,
        is_everywhere: true,
        comes_nearer: 0.0,
        passes: Bands::OPEN,
        bent: None,
        sent: 0.0,
        mirrored: [None; MOST_REFLECTIONS],
        parted: None,
        faces: None,
        spread: 0.0,
        falls: None,
    })
}

fn mixes(mixer: &mut Mixer, samples: &mut [f32]) {
    assert_no_alloc(|| mixer.fill(samples));
}

fn treated_by_turns(turn: usize, groups: [Treated; 2]) -> Treatments {
    let mut treatments = Treatments::default();

    for (number, whom) in groups.into_iter().chain([Treated::All]).enumerate() {
        if !(turn + number).is_multiple_of(3) {
            treatments.treats(
                whom,
                Treatment {
                    share: 0.5 + 0.1 * (turn % 5) as f32,
                    over: 0.02 * (turn % 4) as f32,
                    keeps_from: 100.0 * (turn + 1) as f32,
                    keeps_to: 5000.0,
                    driven: turn as f32,
                    louder: 0.0,
                    rings_at: 4000.0,
                    rings: -40.0,
                },
            );
        }
    }

    treatments
}

#[test]
fn nothing_is_allocated_or_freed_where_music_is_mixed_whatever_is_asked_of_it() {
    let flowing =
        scored_round_a_range(|layer| read_as_it_is_heard("unallocated", 44_100, hertz_of(layer)));
    let mut whole = scored_round_a_range(|layer| read_whole(48_000, hertz_of(layer)));
    let mut samples = vec![0.0; FRAMES_AT_ONCE * 2];

    whole.begins_with(read_whole(44_100, 50.0));

    let (mut desk, mut mixer) = desk_and_mixer();

    let [music, voices] = [0, 1].map(|group| Group::numbered(group).expect("a group"));

    for turn in 0..40 {
        let mut ways = Ways::default();

        if turn % 3 != 2 {
            ways.gives(
                music,
                voices,
                Way {
                    decibels: turn as f32,
                    over: 0.1,
                    comes_back_over: 0.05,
                },
            );
        }

        desk.give_way(&ways);
        desk.treat(
            &treated_by_turns(turn, [Treated::Group(voices), Treated::Group(music)]),
            false,
        );

        let voice = (turn % 4 == 1).then(|| {
            desk.begin(
                &read_whole(48_000, 200.0),
                0.0,
                true,
                heard_everywhere().of_group(Some(voices), true),
            )
            .expect("a voice")
        });

        let score = if turn % 2 == 0 { &flowing } else { &whole };
        let performed = desk.performs(
            score,
            &[1.0; LAYERS],
            Enters {
                over: 0.05,
                when: [When::AtOnce, When::OnTheBeat, When::OnTheBar][turn % 3],
                ..AT_ONCE
            },
        );

        for layer in 0..LAYERS {
            if let Some(performed) = performed {
                desk.layer(performed, layer, (turn % 2) as f32, 0.02);
                desk.hear_the_score(performed, 0.5, turn % 5 == 4);
            }
        }

        for _ in 0..40 {
            mixes(&mut mixer, &mut samples);
        }

        if let Some(performed) = performed.filter(|_| turn % 7 == 6) {
            desk.stops(performed, 0.01);
        }

        if let Some(voice) = voice {
            desk.leave(voice);
        }

        sleep(Duration::from_millis(2));
    }

    forgets("unallocated");
}

fn spent(desk: &mut Desk, mixer: &mut Mixer, score: &Score, share: f32) -> f64 {
    let mut samples = vec![0.0; FRAMES_AT_ONCE * 2];
    let mut spent = Duration::ZERO;
    let mut mixed = 0;

    desk.performs(score, &[share; LAYERS], AT_ONCE)
        .expect("a score");
    mixer.fill(&mut samples);
    sleep(Duration::from_millis(500));

    while mixed < RATE as usize * SECONDS {
        let began = Instant::now();

        mixer.fill(&mut samples);
        spent += began.elapsed();
        mixed += FRAMES_AT_ONCE;

        if mixed % (FRAMES_AT_ONCE * 8) == 0 {
            sleep(Duration::from_millis(10));
        }
    }

    spent.as_secs_f64() / SECONDS as f64 * 100.0
}

#[test]
#[ignore = "it measures and proves nothing"]
fn what_a_piece_of_eight_layers_costs() {
    for rate in [44_100, 48_000] {
        let flowing = scored(|layer| read_as_it_is_heard("costs", rate, hertz_of(layer)));
        let whole = scored(|layer| read_whole(rate, hertz_of(layer)));

        for (said, score, share) in [
            ("read whole", &whole, 1.0),
            ("read as it is heard", &flowing, 1.0),
            ("read as it is heard and silent", &flowing, 0.0),
        ] {
            let least = (0..5)
                .map(|_| {
                    let (mut desk, mut mixer) = desk_and_mixer();

                    spent(&mut desk, &mut mixer, score, share)
                })
                .fold(f64::INFINITY, f64::min);

            println!("{rate} Hz, {said}: {least:.3} % of a core");
        }
    }

    let (_, mut mixer) = desk_and_mixer();
    let mut samples = vec![0.0; RATE as usize * 2];
    let began = Instant::now();

    mixer.fill(&mut samples);
    println!("nothing: {:.3} %", began.elapsed().as_secs_f64() * 100.0);

    let recorded = Path::new(env!("CARGO_MANIFEST_DIR")).join(MUSIC_OF_A_GAME);
    let bytes = fs::read(recorded).expect("music");
    let began = Instant::now();
    let clip = Clip::read(bytes, Some("ogg")).expect("a clip");

    println!(
        "a layer of Ogg Vorbis read as it is heard: {:.3} %",
        began.elapsed().as_secs_f64() / clip.lasts().as_secs_f64() * 100.0
    );
    forgets("costs");
}
