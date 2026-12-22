use std::time::Duration;

use super::{By, Change, HeldAndWanted, Kind, Levels, MOST_COARSER, OffBy, Plan, Policy, Want};

const MEGABYTE: u64 = 1 << 20;
const A_FRAME: Duration = Duration::from_millis(16);
const PLENTY: u64 = 1 << 40;
const TAIL: u32 = 4;

fn halving(finest: u64) -> Levels {
    Levels {
        bytes: (0..=TAIL).map(|level| finest >> (2 * level)).collect(),
        off_by: OffBy::ALevelEach,
    }
}

fn weighing(bytes: [u64; 3]) -> Levels {
    Levels {
        bytes: bytes.into(),
        off_by: OffBy::ALevelEach,
    }
}

fn holding(streams: u32, finest: u64) -> Policy {
    let mut policy = Policy::default();

    for stream in 0..streams {
        policy.adds(stream, Kind::Texture, halving(finest), TAIL);
    }

    policy
}

fn does_all_it_plans(policy: &mut Policy, passed: Duration, room: u64) -> Vec<Change> {
    let plan = policy.passes(passed, room, true);
    let planned = [plan.sheds, plan.raises].concat();

    for Change { stream, to } in &planned {
        policy.now_holds(*stream, *to);
    }

    planned
}

fn goes_on(policy: &mut Policy, turns: u32, room: u64, asks: &[(u32, u32, By)]) {
    for _ in 0..turns {
        for (stream, level, by) in asks {
            policy.hears(*stream, *level, *by);
        }

        let had = policy.held();
        let plan = policy.passes(A_FRAME, room, true);
        let most = policy.held() + policy.coming;

        assert!(plan.raises.is_empty() || most <= room, "{most} of {room}");

        for Change { stream, to } in [plan.sheds, plan.raises].concat() {
            policy.now_holds(stream, to);
        }

        assert!(
            policy.held() <= room.max(had),
            "{} of {room}",
            policy.held()
        );
    }
}

fn resident(policy: &Policy, streams: std::ops::Range<u32>) -> Vec<u32> {
    streams
        .map(|stream| policy.resident(stream).expect("a stream"))
        .collect()
}

#[test]
fn what_nothing_asks_for_stays_at_its_tail() {
    let mut policy = holding(3, 16 * MEGABYTE);

    goes_on(&mut policy, 50, PLENTY, &[(1, 2, By::Pixels)]);

    assert_eq!(resident(&policy, 0..3), [TAIL, 2, TAIL]);
}

#[test]
fn pixels_and_rays_are_both_heeded_and_pixels_first() {
    let mut policy = holding(2, 16 * MEGABYTE);

    policy.hears(0, 1, By::Rays);
    policy.hears(1, 1, By::Pixels);

    let plan = policy.passes(A_FRAME, PLENTY, true);

    assert_eq!(
        plan.raises,
        [Change { stream: 1, to: 1 }, Change { stream: 0, to: 1 }]
    );
    assert_eq!(plan.sheds, []);
}

#[test]
fn what_is_no_longer_asked_for_is_kept_while_there_is_room_and_goes_first_when_there_is_none() {
    let mut policy = holding(3, 16 * MEGABYTE);

    goes_on(&mut policy, 5, PLENTY, &[(0, 0, By::Pixels)]);
    goes_on(&mut policy, 300, PLENTY, &[(1, 0, By::Pixels)]);

    assert_eq!(resident(&policy, 0..3), [0, 0, TAIL]);

    goes_on(
        &mut policy,
        300,
        40 * MEGABYTE,
        &[(1, 0, By::Pixels), (2, 0, By::Pixels)],
    );

    assert_eq!(resident(&policy, 0..3), [TAIL, 0, 0]);
}

#[test]
fn when_room_is_short_rays_make_do_with_less_before_pixels_and_all_come_back_with_the_room() {
    let mut policy = holding(8, 16 * MEGABYTE);

    let asks: Vec<_> = (0..8)
        .map(|stream| {
            let by = if stream < 4 { By::Pixels } else { By::Rays };

            (stream, 0, by)
        })
        .collect();

    goes_on(&mut policy, 300, PLENTY, &asks);

    assert_eq!(resident(&policy, 0..8), [0; 8]);

    goes_on(&mut policy, 300, 90 * MEGABYTE, &asks);

    assert_eq!(resident(&policy, 0..8), [0, 0, 0, 0, 1, 1, 1, 1]);
    assert!(policy.held() <= 90 * MEGABYTE);

    goes_on(&mut policy, 300, 30 * MEGABYTE, &asks);

    assert_eq!(resident(&policy, 0..4), [1; 4]);
    assert!(resident(&policy, 4..8).contains(&2));
    assert!(policy.held() <= 30 * MEGABYTE);

    goes_on(&mut policy, 300, PLENTY, &asks);

    assert_eq!(resident(&policy, 0..8), [0; 8]);
}

#[test]
fn room_a_whole_level_of_all_would_not_fill_is_given_to_some_and_they_keep_it() {
    let room = 100 * MEGABYTE;
    let mut policy = holding(8, 16 * MEGABYTE);

    let asks: Vec<_> = (0..8).map(|stream| (stream, 0, By::Pixels)).collect();

    goes_on(&mut policy, 300, room, &asks);

    let given = resident(&policy, 0..8);

    assert!(given.contains(&0) && given.contains(&1), "{given:?}");
    assert!(policy.held() > room * 3 / 4, "{}", policy.held());

    for _ in 0..300 {
        for (stream, level, by) in &asks {
            policy.hears(*stream, *level, *by);
        }

        assert_eq!(does_all_it_plans(&mut policy, A_FRAME, room), []);
    }

    assert_eq!(resident(&policy, 0..8), given);
}

#[test]
fn a_tail_is_never_given_up_though_there_is_no_room_at_all() {
    let mut policy = holding(4, 16 * MEGABYTE);
    let asks = [(0, 0, By::Pixels), (3, 1, By::Rays)];

    goes_on(&mut policy, 20, PLENTY, &asks);

    for _ in 0..300 {
        does_all_it_plans(&mut policy, A_FRAME, 0);
    }

    assert_eq!(resident(&policy, 0..4), [TAIL; 4]);
}

#[test]
fn a_want_that_comes_and_goes_changes_nothing() {
    let mut policy = holding(12, 16 * MEGABYTE);
    let steady: Vec<_> = (0..11).map(|stream| (stream, 0, By::Pixels)).collect();
    let room = 200 * MEGABYTE;

    goes_on(&mut policy, 300, room, &steady);

    let mut changes = 0;

    for turn in 0..1200 {
        for (stream, level, by) in &steady {
            policy.hears(*stream, *level, *by);
        }

        if turn % 30 == 0 {
            policy.hears(11, 1, By::Rays);
        }

        changes += does_all_it_plans(&mut policy, A_FRAME, room).len();
    }

    assert!(changes <= 2, "{changes} changes");
}

#[test]
fn no_more_is_raised_at_once_than_a_frame_can_bear_and_nothing_while_that_comes() {
    let mut policy = holding(20, 16 * MEGABYTE);

    for stream in 0..20 {
        policy.hears(stream, 0, By::Pixels);
    }

    let plan = policy.passes(A_FRAME, PLENTY, true);

    assert_eq!(plan.raises.len(), 3);
    assert_eq!(policy.passes(A_FRAME, PLENTY, false).raises, []);
}

#[test]
fn nothing_is_raised_that_the_device_could_not_hold_beside_what_it_has() {
    let mut policy = holding(2, 16 * MEGABYTE);
    let asks = [(0, 0, By::Pixels), (1, 0, By::Pixels)];

    policy.takes_no_more_at_once_than(Some(8 * MEGABYTE));
    goes_on(&mut policy, 60, PLENTY, &asks);

    assert_eq!(resident(&policy, 0..2), [TAIL; 2]);

    policy.takes_no_more_at_once_than(None);
    goes_on(&mut policy, 60, PLENTY, &asks);

    assert_eq!(resident(&policy, 0..2), [0; 2]);
}

#[test]
fn what_could_not_be_read_is_not_asked_for_again() {
    let mut policy = holding(1, 16 * MEGABYTE);

    policy.hears(0, 0, By::Pixels);

    assert_eq!(policy.passes(A_FRAME, PLENTY, true).raises.len(), 1);

    policy.stays_as_it_is(0);

    for _ in 0..10 {
        policy.hears(0, 0, By::Pixels);

        assert_eq!(policy.passes(A_FRAME, PLENTY, true).raises, []);
    }

    assert_eq!(policy.of_a_kind(Kind::Texture).wanted, policy.held());
}

#[test]
fn what_is_let_go_of_leaves_nothing_counted() {
    let mut policy = holding(3, 16 * MEGABYTE);

    policy.hears(0, 0, By::Pixels);
    policy.hears(1, 1, By::Rays);
    policy.passes(A_FRAME, PLENTY, true);

    for stream in 0..3 {
        policy.removes(stream);
    }

    assert_eq!(
        (
            policy.held(),
            policy.of_a_kind(Kind::Texture).wanted,
            policy.coming
        ),
        (0, 0, 0)
    );
    assert!(policy.urgent.is_empty() && policy.spare.is_empty());
}

#[test]
fn asked_at_once_everything_wanted_comes_in_a_few_plans() {
    let mut policy = holding(20, 16 * MEGABYTE);

    for stream in 0..20 {
        policy.hears(stream, stream % 3, By::Rays);
    }

    for _ in 0..20 {
        for Change { stream, to } in policy.plans_at_once(PLENTY).raises {
            policy.now_holds(stream, to);
        }
    }

    let wanted: Vec<u32> = (0..20).map(|stream| stream % 3).collect();

    assert_eq!(resident(&policy, 0..20), wanted);
}

#[test]
fn what_is_held_is_counted_as_it_weighs_once_that_is_known() {
    let mut policy = Policy::default();

    policy.adds(0, Kind::Shape, weighing([400, 200, 100]), 2);
    policy.adds(1, Kind::Texture, weighing([400, 200, 100]), 2);
    policy.weighs(0, 2, 130);

    assert_eq!(policy.held(), 230);

    policy.hears(0, 1, By::Pixels);

    assert_eq!(
        policy.passes(A_FRAME, PLENTY, true).raises,
        [Change { stream: 0, to: 1 }]
    );

    policy.weighs(0, 1, 260);

    assert_eq!(policy.on_its_way(), 260);

    policy.now_holds(0, 1);

    let HeldAndWanted {
        count,
        held,
        wanted,
    } = policy.of_a_kind(Kind::Shape);

    assert_eq!((count, held, wanted), (1, 260, 260));
    assert_eq!((policy.held(), policy.on_its_way()), (360, 0));

    policy.removes(0);
    policy.removes(1);

    assert_eq!((policy.held(), policy.on_its_way()), (0, 0));
    assert_eq!(policy.taken, [0; MOST_COARSER]);
}

#[test]
fn shapes_and_textures_share_one_room_and_make_do_with_less_together() {
    let mut policy = Policy::default();

    for (stream, kind) in (0..).zip([Kind::Shape, Kind::Texture]) {
        policy.adds(stream, kind, halving(16 * MEGABYTE), TAIL);
    }

    let asks = [(0, 0, By::Pixels), (1, 0, By::Pixels)];

    goes_on(&mut policy, 100, 40 * MEGABYTE, &asks);

    assert_eq!(resident(&policy, 0..2), [0, 0]);

    goes_on(&mut policy, 200, 10 * MEGABYTE, &asks);

    assert_eq!(resident(&policy, 0..2), [1, 1]);
}

#[test]
fn once_what_was_asked_is_forgotten_shapes_go_back_to_what_is_asked_anew() {
    let mut policy = Policy::default();

    for (stream, kind) in (0..).zip([Kind::Shape, Kind::Shape, Kind::Texture]) {
        policy.adds(stream, kind, halving(16 * MEGABYTE), TAIL);
    }

    goes_on(
        &mut policy,
        50,
        PLENTY,
        &[(0, 0, By::Pixels), (1, 0, By::Rays), (2, 0, By::Pixels)],
    );

    assert_eq!(resident(&policy, 0..3), [0, 0, 0]);

    policy.forgets_what_was_asked();
    policy.hears(0, 2, By::Pixels);

    assert_eq!(policy.plans_at_once(PLENTY), Plan::default());

    let changes = policy.shapes_finer_than_wanted();

    assert_eq!(
        changes,
        [
            Change { stream: 0, to: 2 },
            Change {
                stream: 1,
                to: TAIL
            }
        ]
    );
    assert_eq!(policy.shapes_finer_than_wanted(), []);
}

#[test]
fn a_shape_that_cannot_be_read_coarser_again_is_kept_and_not_planned_over_and_over() {
    let mut policy = Policy::default();

    policy.adds(0, Kind::Shape, halving(16 * MEGABYTE), TAIL);
    goes_on(&mut policy, 50, PLENTY, &[(0, 0, By::Pixels)]);
    policy.forgets_what_was_asked();

    assert_eq!(policy.shapes_finer_than_wanted().len(), 1);

    policy.stays_as_it_is(0);

    assert_eq!(resident(&policy, 0..1), [0]);
    assert_eq!(policy.shapes_finer_than_wanted(), []);
}

#[test]
fn a_shape_gives_up_pages_by_how_far_off_it_would_be_and_not_one_for_one() {
    let steep = OffBy::Errors(vec![0.0, 1.0, 10.0, 100.0]);
    let from = |level, may_be_off_by| {
        let want = Want {
            level,
            may_be_off_by,
        };

        [0, 1, 2, 4, 5, 8].map(|doublings| steep.made_coarser(want, doublings))
    };

    assert_eq!(from(0, 0.5), [0, 1, 1, 1, 2, 3]);
    assert_eq!(from(0, 0.1), [0, 0, 0, 1, 1, 2]);
    assert_eq!(from(2, 12.0), [2, 2, 2, 3, 3, 3]);
    assert_eq!(OffBy::ALevelEach.made_coarser(2.into(), 3), 5);
}

#[test]
fn a_shape_wanted_twice_is_held_to_what_either_can_bear() {
    let mut policy = Policy::default();

    policy.adds(
        0,
        Kind::Shape,
        Levels {
            bytes: vec![400, 200, 100],
            off_by: OffBy::Errors(vec![0.0, 1.0, 10.0]),
        },
        2,
    );

    for (level, may_be_off_by) in [(1, 0.01), (0, 0.9)] {
        policy.hears(
            0,
            Want {
                level,
                may_be_off_by,
            },
            By::Pixels,
        );
    }

    policy.passes(A_FRAME, 220, false);

    assert_eq!(policy.levels_coarser(), 8);
}
