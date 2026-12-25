use std::{
    f32::consts::TAU,
    sync::Arc,
    time::{Duration, Instant},
};

use glam::{DVec3, Vec3};
use laurus_audio::{
    Bands, Clip, Ears, Group, HeardThrough, MOST_GROUPS, MOST_REFLECTIONS, MOST_VOICES,
    MadeUpMicrophones, Microphones, Mirrored, Parted, Piece, RATE, Seat, Sends, Sounding, Speakers,
    Speaking, Talkers, Treated, Treatment, Treatments, Way, Ways, desk_and_mixer,
};

const FRAMES_OF_A_PICTURE: usize = RATE as usize / 60;
const SECONDS: usize = 10;

const AROUND: [Seat; 6] = [
    Seat::FrontLeft,
    Seat::FrontRight,
    Seat::Centre,
    Seat::Low,
    Seat::RearLeft,
    Seat::RearRight,
];

fn hum(hertz: f32) -> Piece {
    let samples = (0..RATE)
        .map(|frame| 0.2 * (TAU * hertz * frame as f32 / RATE as f32).sin())
        .collect();

    Piece::Clip(Arc::new(Clip::of(RATE, 1, samples).expect("a clip")))
}

fn turned(seconds: f32) -> Ears {
    Ears {
        at: DVec3::ZERO,
        ahead: Vec3::new(seconds.sin(), 0.0, -seconds.cos()),
        up: Vec3::Y,
    }
}

fn walls_around(at: DVec3) -> [Option<Mirrored>; MOST_REFLECTIONS] {
    let behind = |wall: DVec3| Mirrored {
        at: at + 2.0 * (wall - at * wall.normalize().abs()),
        kept: Bands::splat(0.9),
    };

    [
        DVec3::X,
        DVec3::NEG_X,
        DVec3::Y,
        DVec3::NEG_Y,
        DVec3::Z,
        DVec3::NEG_Z,
    ]
    .map(|side| Some(behind(side * 30.0)))
}

fn standing_around(voice: usize, echoing: usize) -> Sounding {
    let bearing = voice as f64 * 0.7;
    let at = DVec3::new(bearing.sin(), (voice as f64 * 0.31).sin(), -bearing.cos())
        * (0.3 + voice as f64 * 0.4);

    Sounding {
        at,
        decibels: 0.0,
        pitch: 1.0 + voice as f32 * 0.01,
        across: 0.5,
        is_everywhere: voice % 16 == 5,
        comes_nearer: 0.0,
        passes: Bands::OPEN,
        bent: None,
        sent: 0.0,
        mirrored: if voice < echoing {
            walls_around(at)
        } else {
            [None; MOST_REFLECTIONS]
        },
        parted: None,
        faces: None,
        spread: 0.0,
        falls: None,
    }
}

#[derive(Clone, Copy)]
struct AsAHeadTurns<'a> {
    echoing: usize,
    parted: Option<Parted>,
    treatments: &'a Treatments,
}

fn as_a_head_turns(speakers: &Speakers, through: HeardThrough, how: AsAHeadTurns<'_>) -> f64 {
    let (mut desk, mut mixer) = desk_and_mixer();
    let standing = |voice: usize| Sounding {
        parted: how.parted,
        ..standing_around(voice, how.echoing)
    };

    mixer.sits_before(speakers.clone());
    desk.hear_through(through);
    desk.treat(how.treatments, true);

    let voices: Vec<_> = (0..MOST_VOICES)
        .map(|voice| {
            let heard = turned(0.0)
                .hear(&standing(voice))
                .of_group(Group::numbered(voice % MOST_GROUPS), false);

            desk.begin(&hum(110.0 + 37.0 * voice as f32), 0.0, true, heard)
                .expect("a voice")
        })
        .collect();

    let mut samples = vec![0.0; FRAMES_OF_A_PICTURE * speakers.count()];
    let mut spent = 0.0;

    for picture in 0..SECONDS * 60 {
        let ears = turned(picture as f32 / 60.0);

        for (voice, id) in voices.iter().enumerate() {
            let heard = ears
                .hear(&standing(voice))
                .of_group(Group::numbered(voice % MOST_GROUPS), false);

            desk.hear(*id, heard);
        }

        let began = Instant::now();

        mixer.fill(&mut samples);
        spent += began.elapsed().as_secs_f64();
    }

    spent / SECONDS as f64
}

#[test]
#[ignore = "it measures and proves nothing"]
fn what_all_voices_cost_as_a_head_turns() {
    for (speakers, through) in [
        (Speakers::default(), HeardThrough::Speakers),
        (Speakers::default(), HeardThrough::Headphones),
        (Speakers::seated(&AROUND), HeardThrough::Speakers),
    ] {
        for echoing in [0, 16, MOST_VOICES] {
            let shares: Vec<f64> = (0..5)
                .map(|_| {
                    let how = AsAHeadTurns {
                        echoing,
                        parted: None,
                        treatments: &Treatments::default(),
                    };

                    as_a_head_turns(&speakers, through, how) * 100.0
                })
                .collect();

            println!(
                "{through:?} {}, {echoing} with echoes: {shares:.2?} % of a core",
                speakers.count()
            );
        }
    }
}

fn every_group_and_all_treated() -> Treatments {
    let mut treatments = Treatments::default();
    let groups = (0..MOST_GROUPS)
        .filter_map(Group::numbered)
        .map(Treated::Group);

    for whom in groups.chain([Treated::All]) {
        treatments.treats(
            whom,
            Treatment {
                share: 1.0,
                over: 0.0,
                keeps_from: 300.0,
                keeps_to: 3400.0,
                driven: 18.0,
                louder: 0.0,
                rings_at: 6000.0,
                rings: -40.0,
            },
        );
    }

    treatments
}

#[test]
#[ignore = "it measures and proves nothing"]
fn what_ears_under_water_and_treated_groups_cost() {
    let under_water = Parted {
        ears_under: 1.0,
        in_the_air: 0.0,
        in_the_water: 1.0,
    };
    let treated = every_group_and_all_treated();

    let ways = [
        ("in the air", None, Treatments::default()),
        ("under water", Some(under_water), Treatments::default()),
        ("treated", None, treated),
        ("treated under water", Some(under_water), treated),
    ];

    for through in [HeardThrough::Speakers, HeardThrough::Headphones] {
        let mut shares = ways.map(|_| Vec::new());

        for _ in 0..9 {
            for ((_, parted, treatments), shares) in ways.iter().zip(&mut shares) {
                let how = AsAHeadTurns {
                    echoing: 16,
                    parted: *parted,
                    treatments,
                };

                shares.push(as_a_head_turns(&Speakers::default(), through, how) * 100.0);
            }
        }

        for ((said, ..), shares) in ways.iter().zip(&mut shares) {
            shares.sort_by(f64::total_cmp);

            println!(
                "{through:?}, {said}: {:.2} % of a core at best, {:.2} % in the middle",
                shares[0], shares[4]
            );
        }
    }
}

fn all_make_way_for_all() -> Ways {
    let mut ways = Ways::default();

    for (group, to) in (0..MOST_GROUPS * MOST_GROUPS).filter_map(|pair| {
        Group::numbered(pair / MOST_GROUPS).zip(Group::numbered(pair % MOST_GROUPS))
    }) {
        ways.gives(
            group,
            to,
            Way {
                decibels: 6.0,
                over: 1.0,
                comes_back_over: 1.0,
            },
        );
    }

    ways
}

fn as_groups_make_way(ways: &Ways, voices: usize) -> f64 {
    let (mut desk, mut mixer) = desk_and_mixer();

    desk.give_way(ways);

    let voices: Vec<_> = (0..voices)
        .map(|voice| {
            let heard = turned(0.0).hear(&standing_around(voice, 0));

            let voice_of = desk
                .begin(&hum(110.0 + 37.0 * voice as f32), 0.0, true, heard)
                .expect("a voice");

            (voice_of, Group::numbered(voice % MOST_GROUPS), heard)
        })
        .collect();

    let mut samples = vec![0.0; FRAMES_OF_A_PICTURE * 2];
    let mut spent = 0.0;

    for picture in 0..SECONDS * 60 {
        let speaks = picture / 60 % 2 == 0;

        for (voice, group, heard) in &voices {
            desk.hear(*voice, heard.of_group(*group, speaks));
        }

        let began = Instant::now();

        mixer.fill(&mut samples);
        spent += began.elapsed().as_secs_f64();
    }

    spent / SECONDS as f64
}

#[test]
#[ignore = "it measures and proves nothing"]
fn what_making_way_costs() {
    for voices in [0, 1, MOST_VOICES] {
        for (said, ways) in [
            ("none makes way", Ways::default()),
            ("all make way for all", all_make_way_for_all()),
        ] {
            let mut shares: Vec<f64> = (0..9)
                .map(|_| as_groups_make_way(&ways, voices) * 100.0)
                .collect();

            shares.sort_by(f64::total_cmp);

            println!(
                "{voices} voices, {said}: {:.4} % of a core at best, {:.4} % in the middle",
                shares[0], shares[4]
            );
        }
    }
}

const WHO_SPEAK_AT_ONCE: usize = 8;

#[test]
#[ignore = "it measures and proves nothing"]
fn what_eight_who_speak_at_once_cost() {
    let a_frame = Duration::from_millis(20);
    let held = Sends::WhileHeld { is_held: true };

    let mut microphone = MadeUpMicrophones::pitched(130.0).opens(None);
    let mut speaking = Speaking::new().expect("a coder");
    let mut said = Vec::new();
    let mut packing = Duration::ZERO;

    speaking.hears(&[], 1.0, held).expect("nothing yet");

    for _ in 0..SECONDS * 50 {
        let mut samples = Vec::new();

        microphone.hears(a_frame, &mut samples);

        let began = Instant::now();

        said.extend(speaking.hears(&samples, 1.0, held).expect("packed"));
        packing += began.elapsed();
    }

    let bytes: usize = said.iter().map(|packed| packed.bytes.len()).sum();

    println!(
        "packing one: {:.3} % of a core, {} bytes a second",
        packing.as_secs_f64() / SECONDS as f64 * 100.0,
        bytes / SECONDS
    );

    for shows_lips in [false, true] {
        let (mut desk, mut mixer) = desk_and_mixer();
        let mut talkers = Talkers::turned_by_hand();
        let mut stereo = vec![0.0; RATE as usize / 50 * 2];
        let (mut unpacking, mut mixing) = (Duration::ZERO, Duration::ZERO);

        let who: Vec<_> = (0..WHO_SPEAK_AT_ONCE)
            .map(|one| {
                let (id, live) = talkers.begins().expect("a talker");
                let heard = turned(0.0).hear(&standing_around(one, WHO_SPEAK_AT_ONCE));

                desk.begins_live(live, heard).expect("a voice");
                talkers.shows_lips_of(id, shows_lips);

                id
            })
            .collect();

        for packed in &said {
            for id in &who {
                talkers.says(*id, packed.clone());
            }

            let began = Instant::now();

            talkers.turns(a_frame);
            unpacking += began.elapsed();

            let began = Instant::now();

            mixer.fill(&mut stereo);
            mixing += began.elapsed();
        }

        println!(
            "eight heard, lips {shows_lips}: unpacking {:.3} %, mixing {:.3} % of a core",
            unpacking.as_secs_f64() / SECONDS as f64 * 100.0,
            mixing.as_secs_f64() / SECONDS as f64 * 100.0
        );
    }
}
