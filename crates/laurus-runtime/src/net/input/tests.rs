use glam::{DVec3, Vec3};
use laurus_input::{FromAfar, Player, Word};
use laurus_physics::Hands;
use laurus_scene::{Id, Packs, Unpacking};

use super::{
    Answered, Does, FARTHEST, Flight, Garbled, Gets, Holds, Levers, Looks, MOST_ACTIONS,
    MOST_STEPS_TOLD, ROOM, Stepped, Wish, read, seat_read, seat_written, written,
};

const SHORT: Garbled = Garbled::Unpacking(Unpacking::Short);

fn holds(actions: &[(&str, FromAfar)]) -> Holds {
    actions
        .iter()
        .map(|(action, from)| (Word::from((*action).to_owned()), *from))
        .collect()
}

const fn hop(held: bool, presses: u8, by: [f32; 2]) -> FromAfar {
    FromAfar { held, presses, by }
}

fn step(number: u32, holds: Holds, does: Does) -> Stepped {
    Stepped {
        number,
        holds,
        does,
        ..Stepped::default()
    }
}

fn message(names: &[&[u8]], steps: u8, newest: u8, rest: &[u8]) -> Vec<u8> {
    let mut message = vec![names.len() as u8];

    for name in names {
        message.push(name.len() as u8);
        message.extend_from_slice(name);
    }

    message.extend_from_slice(&[steps, newest]);
    message.extend_from_slice(rest);
    message
}

#[test]
fn the_steps_last_taken_are_read_back_as_they_were_written() {
    let runs = Wish::of(
        Vec3::new(1.5, 0.0, -4.25),
        0.0,
        false,
        Looks::at([359.0, -20.0]),
    );
    let leaps = Wish::of(
        Vec3::new(1.5, 0.0, -4.25),
        2.97,
        true,
        Looks::at([10.0, 89.0]),
    );
    let go = |by| {
        holds(&[
            ("hop", hop(true, 7, [0.0; 2])),
            ("go", hop(true, 1, by)),
            ("pace", hop(false, 255, [0.0; 2])),
        ])
    };

    let steps = [
        step(7, go([-0.5, 0.25]), Does::Walks(runs)),
        step(8, go([-0.5, 0.25]), Does::Walks(runs)),
        step(9, go([-0.5, 0.5]), Does::Walks(leaps)),
        step(10, go([-0.5, 0.5]), Does::Nothing),
    ];

    let told = written(&steps);

    assert_eq!(told.left_out, 0);
    assert_eq!(read(&told.bytes), Ok(steps.to_vec()));
    assert!(told.bytes.len() < 100, "{}", told.bytes.len());

    let [bearing, pitch] = Does::Walks(runs).looks().expect("it looks");

    assert!((bearing - 359.0).abs() < 0.01 && (pitch + 20.0).abs() < 0.01);
    assert_eq!(runs.wanted(), Vec3::new(1.5, 0.0, -4.25));
}

#[test]
fn how_one_drives_flies_and_lands_is_read_back_as_it_is_told() {
    let driving = Levers::of(
        &Hands {
            throttle: 1.0,
            steer: -0.5,
            handbrake: true,
            shifts: -1,
        },
        Looks::at([90.0, -5.0]),
    );
    let flight = Flight::at(DVec3::new(-9.5e6, 120.25, f64::NAN));

    let steps = [
        Stepped {
            gets: Some(Gets::In),
            ..step(1, Holds::new(), Does::Drives(driving))
        },
        Stepped {
            gets: Some(Gets::Out),
            ..step(2, Holds::new(), Does::Drives(driving))
        },
        step(3, Holds::new(), Does::Flies(flight)),
        Stepped {
            lands: Some(DVec3::new(0.1, -7.0, 1.0e6)),
            skips: Some(300),
            ..step(4, Holds::new(), Does::Walks(Wish::default()))
        },
    ];

    let hands = driving.hands();

    assert_eq!(read(&written(&steps).bytes), Ok(steps.to_vec()));
    assert_eq!((hands.throttle, hands.shifts), (1.0, -1));
    assert!((hands.steer + 0.5).abs() < 0.005 && hands.handbrake);
    assert_eq!(flight.looks_from(), DVec3::new(-9.5e6, 120.25, 0.0));
}

#[test]
fn no_more_than_the_last_few_steps_are_told_and_none_that_asked_for_other_actions() {
    let many: Vec<Stepped> = (1..=20)
        .map(|number| step(number, Holds::new(), Does::Nothing))
        .collect();
    let mut other = many.clone();

    other[17].holds = holds(&[("hop", hop(true, 1, [0.0; 2]))]);

    let numbers = |steps: &[Stepped]| -> Vec<u32> {
        read(&written(steps).bytes)
            .expect("what was written")
            .iter()
            .map(|step| step.number)
            .collect()
    };

    assert_eq!(numbers(&many).len(), MOST_STEPS_TOLD);
    assert_eq!(numbers(&many).last(), Some(&20));
    assert_eq!(numbers(&other), [19, 20]);
    assert_eq!(numbers(&[]), [0; 0]);
}

#[test]
fn what_must_be_heard_is_told_beside_the_last_few_steps_until_it_is_too_long_ago() {
    let nothing = |number| step(number, Holds::new(), Does::Nothing);
    let gets = |number, gets| Stepped {
        gets: Some(gets),
        ..nothing(number)
    };
    let shifts = step(
        7,
        Holds::new(),
        Does::Drives(Levers::of(
            &Hands {
                shifts: 1,
                ..Hands::default()
            },
            Looks::default(),
        )),
    );
    let lands = Stepped {
        lands: Some(DVec3::new(4.0, 0.0, -2.5)),
        ..nothing(9)
    };
    let last = (60..66).map(nothing);

    let kept = [gets(3, Gets::In), shifts, gets(8, Gets::Out), lands];
    let told: Vec<Stepped> = kept.iter().cloned().chain(last.clone()).collect();
    let and_more: Vec<Stepped> = [gets(1, Gets::Out), nothing(2)]
        .into_iter()
        .chain(told.clone())
        .collect();

    assert_eq!(read(&written(&told).bytes), Ok(told.clone()));
    assert_eq!(read(&written(&and_more).bytes), Ok(told));
    assert_eq!(
        read(&written(&last.clone().collect::<Vec<_>>()).bytes),
        Ok(last.collect())
    );
}

#[test]
fn what_must_be_heard_is_told_though_other_actions_were_asked_for_by_then() {
    let gets_in = Stepped {
        gets: Some(Gets::In),
        ..step(1, holds(&[("hop", hop(true, 1, [0.0; 2]))]), Does::Nothing)
    };
    let asked_since = holds(&[("steer", hop(false, 0, [0.0; 2]))]);

    let read_back = read(&written(&[gets_in, step(2, asked_since.clone(), Does::Nothing)]).bytes)
        .expect("what was written");

    assert_eq!(read_back.len(), 2);
    assert_eq!(read_back[0].gets, Some(Gets::In));
    assert!(read_back.iter().all(|step| step.holds == asked_since));
}

#[test]
fn what_cannot_be_told_is_left_out_and_what_is_beyond_bounds_is_brought_within_them() {
    let long = "a".repeat(65);
    let many: Vec<String> = (0..=MOST_ACTIONS).map(|n| format!("a{n}")).collect();
    let mut beyond = holds(&[
        ("far", hop(true, 0, [f32::INFINITY, -1.0e9])),
        ("lost", hop(true, 0, [f32::NAN, 0.0])),
        ("Not A Word", hop(true, 0, [0.0; 2])),
    ]);

    beyond.insert(Word::from(long), hop(true, 0, [0.0; 2]));

    let beyond = [step(1, beyond, Does::Nothing)];
    let read_back = read(&written(&beyond).bytes).expect("what was written");
    let crowded: Vec<Stepped> = (1..=4)
        .map(|number| {
            let crowd = many
                .iter()
                .map(|name| {
                    let by = [0.5, number as f32];

                    (Word::from(name.clone()), hop(true, 1, by))
                })
                .collect();

            step(number, crowd, Does::Nothing)
        })
        .collect();
    let crowded = written(&crowded);
    let wild = Wish::of(
        Vec3::new(f32::NAN, f32::INFINITY, -1.0e9),
        -3.0,
        false,
        Looks::at([f32::NAN, 1.0e9]),
    );

    assert_eq!(written(&beyond).left_out, 2);
    assert_eq!(read_back[0].holds.len(), 2);
    assert_eq!(read_back[0].holds["far"].by, [0.0, -FARTHEST]);
    assert_eq!(read_back[0].holds["lost"].by, [0.0; 2]);
    assert!(crowded.left_out > 0);
    assert!(crowded.bytes.len() <= ROOM);
    assert!(read(&crowded.bytes).is_ok_and(|steps| steps[0].holds.len() > 40));
    assert_eq!(wild.wanted(), Vec3::new(0.0, 0.0, -FARTHEST));
    assert_eq!(wild.leaps(), 0.0);
    assert!(
        Does::Walks(wild)
            .looks()
            .is_some_and(|looks| looks.iter().all(|by| by.is_finite()))
    );
}

#[test]
fn broken_input_is_refused_for_what_is_wrong_with_it() {
    let leans = |by: &[f32]| -> Vec<u8> {
        let mut rest = vec![0, 2, 0];

        for part in by {
            rest.extend_from_slice(&part.to_le_bytes());
        }

        rest
    };
    let one = |rest: &[u8]| message(&[b"go"], 1, 1, rest);

    let refused = [
        (vec![0; ROOM + 1], Garbled::TooLong { bytes: ROOM + 1 }),
        (Vec::new(), SHORT),
        (vec![1, 3, b'h'], SHORT),
        (vec![65], Garbled::TooMany { actions: 65 }),
        (message(&[b""], 0, 0, &[]), Garbled::NameLength { bytes: 0 }),
        (
            message(&[&[b'a'; 65]], 0, 0, &[]),
            Garbled::NameLength { bytes: 65 },
        ),
        (message(&[b"Hop"], 0, 0, &[]), Garbled::NotAWord),
        (message(&[&[0xff, 0xfe]], 0, 0, &[]), Garbled::NotAWord),
        (message(&[b"hop", b"hop"], 0, 0, &[]), Garbled::Twice),
        (message(&[], 7, 9, &[]), Garbled::TooManySteps { steps: 7 }),
        (
            message(&[], 3, 1, &[0; 3]),
            Garbled::BeforeTheFirst {
                number: 1,
                steps: 3,
            },
        ),
        (one(&[0, 4, 0]), Garbled::Flags(4)),
        (one(&[1]), Garbled::Flags(1)),
        (one(&[2]), Garbled::Flags(2)),
        (one(&[128, 0, 0]), Garbled::Flags(128)),
        (one(&[12, 0, 0]), Garbled::Flags(12)),
        (message(&[], 1, 1, &[0, 4]), Garbled::Flags(4)),
        (message(&[], 1, 1, &[0, 33]), Garbled::Flags(33)),
        (message(&[], 1, 1, &[0, 10]), Garbled::Flags(10)),
        (message(&[], 1, 1, &[0, 0xc2, 0, 0]), Garbled::Flags(0xc2)),
        (message(&[], 1, 1, &[0, 7]), Garbled::Flags(7)),
        (
            one(&leans(&[f32::NAN, 0.0])),
            Garbled::Unpacking(Unpacking::NotFinite),
        ),
        (one(&leans(&[0.0, 2.0e4])), Garbled::TooFar),
        (one(&leans(&[0.0])), SHORT),
        (
            message(&[], 1, 1, &[0, 1, 0xff, 0xff, 0xff, 0xff, 0x0f, 0, 0]),
            Garbled::TooFar,
        ),
        (one(&[0, 1, 0, 0, 9]), Garbled::TooManySteps { steps: 9 }),
    ];

    let beside_step_nine = |earlier: &[u8]| message(&[], 1, 9, &[&[0, 0], earlier].concat());
    let refused_beside_the_last = [
        (beside_step_nine(&[0]), Garbled::TooManySteps { steps: 0 }),
        (beside_step_nine(&[5]), Garbled::TooManySteps { steps: 5 }),
        (beside_step_nine(&[1, 2]), SHORT),
        (beside_step_nine(&[1, 2, 1, 0]), Garbled::Flags(1)),
        (beside_step_nine(&[1, 2, 12, 0]), Garbled::Flags(12)),
        (
            beside_step_nine(&[1, 0, 4, 0]),
            Garbled::OutOfOrder { number: 9 },
        ),
        (
            beside_step_nine(&[1, 9, 4, 0]),
            Garbled::OutOfOrder { number: 0 },
        ),
        (
            beside_step_nine(&[2, 3, 4, 0, 3, 8, 0]),
            Garbled::OutOfOrder { number: 6 },
        ),
        (
            beside_step_nine(&[1, 3, 0, 0]),
            Garbled::NothingThatMustBeHeard { number: 6 },
        ),
        (
            beside_step_nine(&[1, 2, 4, 0, 9]),
            Garbled::Unpacking(Unpacking::Trailing { bytes: 1 }),
        ),
    ];

    for (bytes, garbled) in refused.into_iter().chain(refused_beside_the_last) {
        assert_eq!(read(&bytes), Err(garbled), "{bytes:?}");
    }
}

#[test]
fn a_seat_is_read_back_and_one_that_is_no_player_is_refused() {
    let two = Player::numbered(2);

    assert_eq!(seat_read(&seat_written(two)), Ok(two));
    assert_eq!(seat_read(&seat_written(None)), Ok(None));
    assert_eq!(seat_read(&[9]), Err(Garbled::NoSuchPlayer(9)));
    assert_eq!(seat_read(&[]), Err(SHORT));
    assert_eq!(
        seat_read(&[1, 1]),
        Err(Garbled::Unpacking(Unpacking::Trailing { bytes: 1 }))
    );
}

fn answering(number: u32, question: u32) -> Stepped {
    Stepped {
        answers: Some(Answered {
            story: Id::new("yard/talk").expect("an id"),
            question,
            answer: Id::new("pays").expect("an id"),
        }),
        ..step(number, Holds::new(), Does::Nothing)
    }
}

fn packed(text: &str) -> Vec<u8> {
    let mut bytes = Vec::new();

    bytes.pack_text(text);
    bytes
}

fn swapped(bytes: &[u8], old: &[u8], new: &[u8]) -> Vec<u8> {
    let at = bytes
        .windows(old.len())
        .position(|part| part == old)
        .expect("it is there");

    [&bytes[..at], new, &bytes[at + old.len()..]].concat()
}

#[test]
fn an_answer_is_read_as_written_is_told_till_heard_and_one_that_is_no_answer_is_refused() {
    let nothing = |number| step(number, Holds::new(), Does::Nothing);
    let told: Vec<Stepped> = std::iter::once(answering(3, 70_000))
        .chain((60..66).map(nothing))
        .collect();
    let bytes = written(&[answering(1, 1)]).bytes;

    let too_many = [answering(1, 1), answering(2, 2)];

    assert_eq!(read(&written(&told).bytes), Ok(told));
    assert_eq!(read(&written(&too_many).bytes), Err(Garbled::Twice));
    assert_eq!(
        read(&swapped(&bytes, b"yard/talk", b"yard talk")),
        Err(Garbled::NotAnId)
    );
    assert!(read(&bytes[..bytes.len() - 2]).is_err());
    assert_eq!(
        read(&swapped(&bytes, &packed("pays"), &packed(&"a".repeat(256)))),
        Err(Garbled::NotAnId)
    );
}

#[test]
fn an_answer_with_the_longest_ids_leaves_room_for_the_step_it_is_in() {
    let long = Id::new(&"a".repeat(255)).expect("an id");
    let held: Vec<(String, FromAfar)> = (0..MOST_ACTIONS)
        .map(|number| (format!("action-{number}"), hop(true, 1, [1.0, 1.0])))
        .collect();
    let holds: Holds = held
        .iter()
        .map(|(name, from)| (Word::from(name.clone()), *from))
        .collect();

    let answered = Stepped {
        answers: Some(Answered {
            story: long.clone(),
            question: u32::MAX,
            answer: long,
        }),
        ..step(1, holds, Does::Nothing)
    };

    let message = written(&[answered]);
    let read_back = read(&message.bytes).expect("what was written");

    assert!(message.bytes.len() <= ROOM);
    assert!(message.left_out > 0);
    assert!(read_back[0].answers.is_some());
}
