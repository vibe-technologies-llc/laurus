use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

use laurus_platform::Picture;

use super::{A_SIXTIETH, Pace, Took};

const IMAGES_WAITING: usize = 3;
const A_WHILE: usize = 60;
const WHAT_ROUNDING_LEAVES: Duration = Duration::from_micros(10);

struct Shown {
    at: Instant,
    world: Duration,
}

struct Display {
    pace: Pace,
    limit: Option<Duration>,
    varies: bool,
    is_heard: bool,
    pictures: u32,
    takes_up_ahead: Duration,
    began: Instant,
    now: Instant,
    world: Duration,
    waiting: VecDeque<(Picture, Instant)>,
    shown: Vec<Shown>,
    chance: u64,
    lowers_latency: bool,
    on_the_device: Duration,
    device_free: Instant,
}

fn ms(milliseconds: f64) -> Duration {
    Duration::from_secs_f64(milliseconds / 1e3)
}

impl Display {
    fn new() -> Self {
        let began = Instant::now();

        Self {
            pace: Pace::from(began),
            limit: None,
            varies: false,
            is_heard: true,
            pictures: 1,
            takes_up_ahead: ms(2.0),
            began,
            now: began,
            world: Duration::ZERO,
            waiting: VecDeque::new(),
            shown: Vec::new(),
            chance: 1,
            lowers_latency: false,
            on_the_device: Duration::ZERO,
            device_free: began,
        }
    }

    fn up_to(&mut self, most: f64) -> f64 {
        self.chance = self
            .chance
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);

        (self.chance >> 40) as f64 / (1u64 << 24) as f64 * most
    }

    fn hears(&mut self) {
        while let Some((picture, at)) = self
            .waiting
            .front()
            .copied()
            .filter(|(_, at)| *at <= self.now)
        {
            self.waiting.pop_front();

            if self.is_heard {
                self.pace
                    .sees(picture, at, (!self.varies).then_some(A_SIXTIETH));
            }
        }
    }

    fn would_show(&self, ready: Instant) -> Instant {
        let free = self
            .shown
            .last()
            .map_or(self.began, |before| before.at + A_SIXTIETH * self.pictures);
        let taken_up = ready + self.takes_up_ahead;

        if self.varies {
            return taken_up.max(free);
        }

        let refreshes = taken_up
            .saturating_duration_since(self.began)
            .as_nanos()
            .div_ceil(A_SIXTIETH.as_nanos());

        (self.began + A_SIXTIETH * u32::try_from(refreshes).expect("a short run")).max(free)
    }

    fn frame(&mut self, works: Duration) {
        self.pace.shows_pictures_a_frame(self.pictures);
        self.pace.keeps_latency_low(self.lowers_latency);

        if self.lowers_latency
            && let Some(must_be_seen) = self
                .shown
                .len()
                .checked_sub(self.pace.frames_on_their_way() as usize)
        {
            let is_shown_whole = self.shown[must_be_seen].at + A_SIXTIETH * (self.pictures - 1);

            self.now = self.now.max(is_shown_whole);
        }

        self.hears();

        if let Some(due) = self.pace.begins_at(self.limit, self.now) {
            self.now = self.now.max(due);
            self.hears();
        }

        let passed = self.pace.begins(self.now);
        let picture = Picture(self.shown.len() as u64);

        self.world += passed;
        self.now += works;

        let mut waited = Duration::ZERO;

        if self.waiting.len() >= IMAGES_WAITING
            && let Some((_, frees)) = self.waiting.front()
        {
            waited = frees.saturating_duration_since(self.now);
            self.now += waited;
        }

        let done = self.now.max(self.device_free) + self.on_the_device;
        let at = self.would_show(done);

        self.device_free = done;

        self.pace.drew(
            picture,
            self.now,
            Took {
                waited,
                on_the_device: self.on_the_device,
            },
        );
        self.waiting.push_back((picture, at));
        self.shown.push(Shown {
            at,
            world: self.world,
        });
    }

    fn frames(&mut self, count: usize, works: f64, give_or_take: f64) {
        for _ in 0..count {
            let works = works - give_or_take + self.up_to(2.0 * give_or_take);

            self.frame(ms(works));
        }
    }

    fn refreshes_each_of_the_last(&self, count: usize) -> Vec<u32> {
        self.shown[self.shown.len() - count - 1..]
            .windows(2)
            .map(|pair| {
                (pair[1].at - pair[0].at)
                    .div_duration_f64(A_SIXTIETH)
                    .round() as u32
            })
            .collect()
    }

    fn farthest_from_where_it_should_be_of_the_last(&self, count: usize) -> Duration {
        let behind: Vec<_> = self.shown[self.shown.len() - count..]
            .iter()
            .map(|shown| (shown.at - self.began).as_secs_f64() - shown.world.as_secs_f64())
            .collect();
        let [least, most] = [
            behind.iter().copied().fold(f64::INFINITY, f64::min),
            behind.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        ];

        Duration::from_secs_f64(most - least)
    }
}

#[test]
fn frames_that_keep_up_are_seen_at_every_refresh_with_the_world_where_it_is_then() {
    let mut display = Display::new();

    display.frames(4 * A_WHILE, 8.0, 5.0);

    assert_eq!(display.refreshes_each_of_the_last(A_WHILE), [1; A_WHILE]);
    assert!(display.farthest_from_where_it_should_be_of_the_last(A_WHILE) < WHAT_ROUNDING_LEAVES);
}

#[test]
fn frames_of_a_refresh_and_a_half_are_seen_at_an_even_two_and_lighter_ones_at_every_one_again() {
    let mut display = Display::new();

    display.frames(4 * A_WHILE, 25.0, 4.0);

    assert_eq!(display.refreshes_each_of_the_last(A_WHILE), [2; A_WHILE]);
    assert!(display.farthest_from_where_it_should_be_of_the_last(A_WHILE) < WHAT_ROUNDING_LEAVES);

    display.frames(2 * A_WHILE, 6.0, 3.0);

    assert_eq!(display.refreshes_each_of_the_last(A_WHILE), [1; A_WHILE]);

    display.frames(2 * A_WHILE, 42.0, 4.0);

    assert_eq!(display.refreshes_each_of_the_last(A_WHILE), [3; A_WHILE]);
}

#[test]
fn frames_shown_with_one_generated_between_are_two_refreshes_apart_and_heavier_ones_three() {
    let mut display = Display::new();

    display.pictures = 2;
    display.frames(4 * A_WHILE, 8.0, 5.0);

    assert_eq!(display.refreshes_each_of_the_last(A_WHILE), [2; A_WHILE]);
    assert!(display.farthest_from_where_it_should_be_of_the_last(A_WHILE) < WHAT_ROUNDING_LEAVES);

    display.frames(2 * A_WHILE, 42.0, 4.0);

    assert_eq!(display.refreshes_each_of_the_last(A_WHILE), [3; A_WHILE]);

    display.pictures = 1;
    display.frames(4 * A_WHILE, 8.0, 5.0);

    assert_eq!(display.refreshes_each_of_the_last(A_WHILE), [1; A_WHILE]);
}

#[test]
fn a_frame_that_is_late_once_changes_nothing_of_how_long_the_rest_are_shown() {
    let mut display = Display::new();

    display.frames(2 * A_WHILE, 8.0, 2.0);
    display.frames(1, 60.0, 0.0);
    display.frames(2 * A_WHILE, 8.0, 2.0);

    assert_eq!(display.refreshes_each_of_the_last(A_WHILE), [1; A_WHILE]);
    assert_eq!(display.pace.refreshes_each, 1);
}

#[test]
fn frames_are_begun_clear_of_when_the_compositor_takes_pictures_up_wherever_that_moves() {
    let mut display = Display::new();

    display.frames(2 * A_WHILE, 25.0, 3.0);

    for ahead in [12.0, 16.0, 30.0, 7.0, 1.0] {
        display.takes_up_ahead = ms(ahead);
        display.frames(2 * A_WHILE, 25.0, 3.0);

        assert_eq!(
            display.refreshes_each_of_the_last(A_WHILE),
            [2; A_WHILE],
            "taken up {ahead} ms ahead, thought {:?}",
            display.pace.taken_up_ahead
        );
    }
}

#[test]
fn the_world_keeps_to_real_time_whatever_the_frames_do() {
    let mut display = Display::new();

    display.frames(A_WHILE, 10.0, 2.0);

    let ahead_of = |display: &Display| {
        display.world.as_secs_f64() - (display.now - display.began).as_secs_f64()
    };
    let at_first = ahead_of(&display);

    for _ in 0..500 {
        let works = display.up_to(60.0);
        let frames = 1 + display.up_to(40.0) as usize;

        display.frames(frames, works, 0.0);

        let drifted = (ahead_of(&display) - at_first).abs();

        assert!(
            drifted < (A_SIXTIETH * 8).as_secs_f64(),
            "{drifted} seconds after {} frames",
            display.shown.len()
        );
    }
}

#[test]
fn a_limit_of_whole_refreshes_is_kept_evenly_and_any_other_by_its_own_time() {
    let mut halved = Display::new();

    halved.limit = Some(ms(1000.0 / 30.0));
    halved.frames(4 * A_WHILE, 8.0, 6.0);

    assert_eq!(halved.refreshes_each_of_the_last(A_WHILE), [2; A_WHILE]);
    assert!(halved.farthest_from_where_it_should_be_of_the_last(A_WHILE) < WHAT_ROUNDING_LEAVES);

    let mut between = Display::new();

    between.limit = Some(ms(25.0));
    between.frames(4 * A_WHILE, 8.0, 6.0);

    let last = between.pace.began;

    assert_eq!(
        between.pace.begins_at(between.limit, between.now),
        Some(last + ms(25.0))
    );

    let mut as_quick_as_the_display = Display::new();

    as_quick_as_the_display.limit = Some(ms(1000.0 / 60.0));
    as_quick_as_the_display.frames(4 * A_WHILE, 8.0, 6.0);

    assert_eq!(
        as_quick_as_the_display.refreshes_each_of_the_last(A_WHILE),
        [1; A_WHILE]
    );
}

#[test]
fn where_the_refresh_varies_nothing_is_held_and_the_world_goes_by_when_frames_are_begun() {
    let mut display = Display::new();

    display.varies = true;
    display.frames(4 * A_WHILE, 25.0, 3.0);

    assert_eq!(display.pace.begins_at(None, display.now), None);
    assert_eq!(display.world, display.pace.began - display.began);
    assert!(
        display.farthest_from_where_it_should_be_of_the_last(A_WHILE) <= ms(6.0),
        "more than the frames themselves differ by"
    );
}

#[test]
fn frames_are_shown_evenly_again_once_pictures_wait_their_turn_again() {
    let mut display = Display::new();

    display.frames(A_WHILE, 25.0, 3.0);
    display.pace.shows_in_turn(false);
    display.frames(A_WHILE, 25.0, 3.0);

    assert_eq!(display.pace.begins_at(None, display.now), None);

    display.pace.shows_in_turn(true);
    display.frames(2 * A_WHILE, 25.0, 3.0);

    assert_eq!(display.refreshes_each_of_the_last(A_WHILE), [2; A_WHILE]);
    assert!(display.farthest_from_where_it_should_be_of_the_last(A_WHILE) < WHAT_ROUNDING_LEAVES);
}

#[test]
fn a_display_that_says_nothing_is_stepped_by_when_frames_are_begun() {
    let mut display = Display::new();

    display.is_heard = false;
    display.frames(A_WHILE, 25.0, 3.0);

    assert_eq!(display.world, display.pace.began - display.began);
    assert_eq!(display.pace.begins_at(None, display.now), None);
}

#[test]
fn a_picture_that_was_never_seen_is_waited_for_no_longer() {
    let mut display = Display::new();

    display.frames(A_WHILE, 8.0, 0.0);

    let next = Picture(display.shown.len() as u64);

    display.pace.drew(
        next,
        display.now,
        Took {
            waited: Duration::ZERO,
            on_the_device: Duration::ZERO,
        },
    );

    let due = display.pace.due(display.now);

    display.pace.never_sees(next);

    assert_eq!(
        due.map(|due| due - A_SIXTIETH),
        display.pace.due(display.now)
    );
}

#[test]
fn a_world_that_has_just_been_opened_begins_with_no_time_gone_by() {
    let mut display = Display::new();

    display.frames(A_WHILE, 8.0, 0.0);
    display.now += Duration::from_secs(3);
    display.pace.starts_over(display.now);

    assert_eq!(display.pace.begins(display.now), Duration::ZERO);
}

struct Way {
    works: f64,
    on_the_device: f64,
    takes_up_ahead: f64,
}

impl Display {
    fn keeping_latency_low(way: &Way) -> Self {
        let mut display = Self::new();

        display.lowers_latency = true;
        display.takes(way);

        display
    }

    fn takes(&mut self, way: &Way) {
        self.on_the_device = ms(way.on_the_device);
        self.takes_up_ahead = ms(way.takes_up_ahead);
    }

    fn frames_until_so_many_are_let(&mut self, on_their_way: u32, works: f64) {
        for _ in 0..A_WHILE {
            if self.pace.frames_on_their_way() == on_their_way {
                break;
            }

            self.frames(1, works, 1.0);
        }

        assert_eq!(self.pace.frames_on_their_way(), on_their_way);
    }

    fn how_many_were_not_shown_at_every_refresh_from(&self, first: usize) -> usize {
        self.refreshes_each_of_the_last(self.shown.len() - first - 1)
            .into_iter()
            .filter(|refreshes| *refreshes != 1)
            .count()
    }
}

const UNTIL_IT_IS_EVEN: usize = 20;
const ONCE_LET: usize = 30;
const A_LIGHT_WAY: Way = Way {
    works: 8.0,
    on_the_device: 2.0,
    takes_up_ahead: 4.0,
};
const LONGER_THAN_TWO_REFRESHES: Way = Way {
    works: 14.0,
    on_the_device: 14.0,
    takes_up_ahead: 8.0,
};

#[test]
fn frames_that_fit_are_shown_evenly_while_latency_is_low_however_long_their_way_to_the_display_is()
{
    let cases = [
        (A_LIGHT_WAY, 1, 2),
        (LONGER_THAN_TWO_REFRESHES, 1, 3),
        (
            Way {
                works: 8.0,
                on_the_device: 1.0,
                takes_up_ahead: 30.0,
            },
            1,
            3,
        ),
        (
            Way {
                works: 25.0,
                on_the_device: 25.0,
                takes_up_ahead: 4.0,
            },
            2,
            2,
        ),
        (
            Way {
                works: 25.0,
                on_the_device: 25.0,
                takes_up_ahead: 20.0,
            },
            2,
            3,
        ),
    ];

    for (way, refreshes, on_their_way) in cases {
        let mut display = Display::keeping_latency_low(&way);

        display.frames(UNTIL_IT_IS_EVEN, way.works, 1.0);
        display.frames_until_so_many_are_let(on_their_way, way.works);
        display.frames(UNTIL_IT_IS_EVEN + ONCE_LET, way.works, 1.0);

        let told = format!(
            "{} ms of work, {} on the device, taken up {} ahead",
            way.works, way.on_the_device, way.takes_up_ahead
        );

        assert_eq!(
            display.refreshes_each_of_the_last(ONCE_LET),
            [refreshes; ONCE_LET],
            "{told}"
        );
        assert!(
            display.farthest_from_where_it_should_be_of_the_last(ONCE_LET) < WHAT_ROUNDING_LEAVES,
            "{told}"
        );
        assert_eq!(display.pace.frames_on_their_way(), on_their_way, "{told}");
    }
}

#[test]
fn a_frame_in_eight_that_is_late_while_latency_is_low_lets_no_more_on_their_way() {
    let mut display = Display::keeping_latency_low(&A_LIGHT_WAY);

    for _ in 0..A_WHILE {
        display.frames(7, A_LIGHT_WAY.works, 1.0);
        display.frames(1, 36.0, 1.0);
    }

    assert_eq!(display.pace.frames_on_their_way(), 2);
}

#[test]
fn frames_with_one_generated_between_are_shown_evenly_however_long_their_way_is_too() {
    let mut display = Display::keeping_latency_low(&A_LIGHT_WAY);

    display.pictures = 2;
    display.frames(2 * A_WHILE, A_LIGHT_WAY.works, 1.0);

    assert_eq!(display.refreshes_each_of_the_last(A_WHILE), [2; A_WHILE]);
    assert_eq!(display.pace.frames_on_their_way(), 2);

    display.takes_up_ahead = ms(50.0);
    display.frames_until_so_many_are_let(3, A_LIGHT_WAY.works);
    display.frames(UNTIL_IT_IS_EVEN + ONCE_LET, A_LIGHT_WAY.works, 1.0);

    assert_eq!(display.refreshes_each_of_the_last(ONCE_LET), [2; ONCE_LET]);
    assert_eq!(display.pace.frames_on_their_way(), 3);
}

#[test]
fn fewer_frames_are_let_on_their_way_again_once_the_way_is_short() {
    const THREE_SECONDS: usize = 3 * A_WHILE;

    let mut display = Display::keeping_latency_low(&LONGER_THAN_TWO_REFRESHES);

    display.frames(A_WHILE, LONGER_THAN_TWO_REFRESHES.works, 1.0);

    assert_eq!(display.pace.frames_on_their_way(), 3);

    let first = display.shown.len();

    display.takes(&A_LIGHT_WAY);
    display.frames(THREE_SECONDS, A_LIGHT_WAY.works, 1.0);

    assert_eq!(display.pace.frames_on_their_way(), 2);
    assert_eq!(
        display.how_many_were_not_shown_at_every_refresh_from(first),
        0
    );
}

#[test]
fn trying_fewer_frames_on_their_way_costs_a_few_uneven_pictures_and_ever_more_seldom() {
    const A_MINUTE: usize = 60 * A_WHILE;
    const UNEVEN_PICTURES_OF_A_TRIAL: usize = 4;

    let mut display = Display::keeping_latency_low(&LONGER_THAN_TWO_REFRESHES);

    display.frames(A_WHILE, LONGER_THAN_TWO_REFRESHES.works, 1.0);

    let mut uneven = Vec::new();

    for _ in 0..3 {
        let first = display.shown.len();

        display.frames(A_MINUTE, LONGER_THAN_TWO_REFRESHES.works, 1.0);
        uneven.push(display.how_many_were_not_shown_at_every_refresh_from(first));
    }

    assert!(uneven[0] <= 5 * UNEVEN_PICTURES_OF_A_TRIAL, "{uneven:?}");
    assert!(
        uneven[1] + uneven[2] <= 2 * UNEVEN_PICTURES_OF_A_TRIAL,
        "{uneven:?}"
    );
}

#[test]
fn frames_that_only_seem_lighter_while_they_are_held_for_longer_are_not_held_now_for_one_and_now_for_two()
 {
    const HELD_FOR_ONE: f64 = 20.0;
    const HELD_FOR_TWO: f64 = 14.0;

    let mut display = Display::new();

    let changes = |display: &mut Display, frames: usize| {
        (0..frames)
            .filter(|_| {
                let before = display.pace.refreshes_each;

                display.frames(
                    1,
                    if before == 1 {
                        HELD_FOR_ONE
                    } else {
                        HELD_FOR_TWO
                    },
                    1.0,
                );

                display.pace.refreshes_each != before
            })
            .count()
    };

    changes(&mut display, 10 * A_WHILE);

    let once_it_is_known = changes(&mut display, 10 * A_WHILE);

    assert!(once_it_is_known <= 4, "{once_it_is_known} changes");

    display.frames(40 * A_WHILE, 8.0, 2.0);

    assert_eq!(display.refreshes_each_of_the_last(A_WHILE), [1; A_WHILE]);

    display.frames(2 * A_WHILE, 25.0, 2.0);
    display.frames(A_WHILE, 8.0, 2.0);

    assert_eq!(
        display.refreshes_each_of_the_last(A_WHILE / 2),
        [1; A_WHILE / 2]
    );
}
