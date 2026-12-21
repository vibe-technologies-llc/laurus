use std::{
    collections::BTreeMap,
    thread,
    time::{Duration, Instant},
};

use laurus_platform::{Event, Picture};
use laurus_render::Overlay;
use laurus_runtime::{
    Around, Game, Nobody, Overseer, Oversight, Session, Validation, Window,
    settings::{Change, LATENCY, TEARS},
};

use crate::{
    gpu_is_skipped,
    hosted::Compositor,
    narrowed::{what_is_missed, without},
    presenting::{SETTLES_WITHIN, request, session_in},
    staging::Scratch,
};

const A_REFRESH: Duration = Duration::from_nanos(16_666_667);
const AN_EVEN_STRETCH: usize = 60;
const COMES_WITHIN: Duration = Duration::from_secs(60);
const MOST_OFF_ITS_PLACE: Duration = Duration::from_millis(1);
const MOST_FROM_REAL_TIME: Duration = Duration::from_millis(250);
const THE_TIME_OF_DISPLAY: &str = "wp_presentation";

struct Busy {
    works: Vec<u64>,
    frames: usize,
    tears: bool,
    lowers_latency: bool,
    world: Duration,
}

impl Overseer for Busy {
    fn oversees(&mut self, mut around: Around<'_>) -> laurus_runtime::Result<Oversight> {
        self.world += around.passed;

        if let Some(watched) = &mut around.watched {
            let tears = f32::from(u8::from(self.tears));

            if watched.stage.setting(TEARS) != tears {
                watched.stage.adjust(Change::Set(TEARS, tears));
            }

            let lowered = f32::from(u8::from(self.lowers_latency));

            if watched.stage.setting(LATENCY) != lowered {
                watched.stage.adjust(Change::Set(LATENCY, lowered));
            }
        }

        thread::sleep(Duration::from_millis(
            self.works[self.frames % self.works.len()],
        ));
        self.frames += 1;

        Nobody.oversees(around)
    }

    fn overlay(&self) -> Option<Overlay<'_>> {
        None
    }
}

struct Seen {
    at: Instant,
    world: Duration,
}

struct Played {
    session: Session,
    _scratch: Scratch,
    busy: Busy,
    began: Instant,
    worlds: BTreeMap<Picture, Duration>,
    next: Picture,
}

impl Played {
    fn over(mut session: Session, works: &[u64]) -> Self {
        let scratch = Scratch::with_a_scene();

        session
            .play(&scratch.path("scene.toml"), None, scratch.folders(), || {
                Ok(Game::default())
            })
            .expect("a scene");

        let asked = Instant::now();
        let mut next = Picture(0);

        while !session.is_playing() {
            assert!(asked.elapsed() < SETTLES_WITHIN);

            session.frame().expect("a frame");
            next.0 += 1;
        }

        Self {
            session,
            _scratch: scratch,
            busy: Busy {
                works: works.to_vec(),
                frames: 0,
                tears: false,
                lowers_latency: true,
                world: Duration::ZERO,
            },
            began: Instant::now(),
            worlds: BTreeMap::new(),
            next,
        }
    }

    fn frame(&mut self) -> Vec<Seen> {
        self.session
            .frame_under(&mut self.busy)
            .expect("a frame of a game");
        self.worlds.insert(self.next, self.busy.world);
        self.next.0 += 1;

        self.session
            .events_of_the_last_frame()
            .iter()
            .filter_map(|event| {
                let Event::Seen { picture, at, .. } = event else {
                    return None;
                };

                Some(Seen {
                    at: *at,
                    world: self.worlds.remove(picture)?,
                })
            })
            .collect()
    }

    fn how_many_are_never_seen_in(&mut self, frames: usize) -> usize {
        (0..frames)
            .map(|_| {
                self.frame();

                self.session
                    .events_of_the_last_frame()
                    .iter()
                    .filter(|event| matches!(event, Event::NeverSeen { .. }))
                    .count()
            })
            .sum()
    }

    fn goes_on_evenly(&mut self, refreshes: u32) {
        let asked = Instant::now();
        let mut last: Option<Seen> = None;
        let mut first: Option<Seen> = None;
        let mut evenly = 0;
        let mut longest = 0;

        while evenly < AN_EVEN_STRETCH {
            assert!(
                asked.elapsed() < COMES_WITHIN,
                "at most {longest} in a row were shown for {refreshes} and in their place"
            );

            for seen in self.frame() {
                let is_even = last.as_ref().is_some_and(|last| {
                    let apart = seen.at.saturating_duration_since(last.at);

                    apart.abs_diff(A_REFRESH * refreshes) < A_REFRESH / 10
                });
                let is_in_its_place = first.as_ref().is_some_and(|first| {
                    let passed = seen.at.saturating_duration_since(first.at);

                    passed.abs_diff(seen.world.saturating_sub(first.world)) < MOST_OFF_ITS_PLACE
                });

                if is_even && is_in_its_place {
                    evenly += 1;
                    longest = longest.max(evenly);
                } else {
                    evenly = 0;
                    first = Some(Seen { ..seen });
                }

                last = Some(seen);
            }
        }
    }

    fn seen_after_begun_in_the_middle(&mut self, lowers_latency: bool) -> Option<Duration> {
        self.busy.lowers_latency = lowers_latency;

        for _ in 0..AN_EVEN_STRETCH {
            self.frame();
        }

        self.session.forgets_lags();

        let seen_at: Vec<Instant> = (0..2 * AN_EVEN_STRETCH)
            .flat_map(|_| self.frame())
            .map(|seen| seen.at)
            .collect();

        let is_seen_at_every_refresh = seen_at.windows(2).all(|pair| {
            let apart = pair[1].saturating_duration_since(pair[0]);

            apart.abs_diff(A_REFRESH) < A_REFRESH / 10
        });

        is_seen_at_every_refresh.then(|| {
            self.session
                .lags()
                .at_the_share(0.5)
                .expect("pictures were seen")
        })
    }

    fn seen_after_begun_while_frames_outrun_the_display(
        &mut self,
        lowers_latency: bool,
    ) -> Option<Duration> {
        let asked = Instant::now();

        while asked.elapsed() < COMES_WITHIN {
            if let Some(seen_after) = self.seen_after_begun_in_the_middle(lowers_latency) {
                return Some(seen_after);
            }
        }

        None
    }

    fn ends_at_real_time_with_nothing_said_wrong(self) {
        assert!(
            self.busy.world.abs_diff(self.began.elapsed()) < MOST_FROM_REAL_TIME,
            "{:?} in the world and {:?} outside",
            self.busy.world,
            self.began.elapsed()
        );
        assert_eq!(
            self.session.complaints().heard,
            0,
            "{:?}",
            self.session.complaints().kept
        );
    }
}

fn hosted() -> Option<Compositor> {
    if gpu_is_skipped() {
        return None;
    }

    Compositor::hosted("1")
}

#[test]
fn frames_of_a_refresh_and_a_half_are_shown_at_an_even_two_with_the_world_in_its_place() {
    let Some(compositor) = hosted() else {
        return;
    };

    let mut played = Played::over(session_in(&compositor), &[20, 16, 22, 18, 24]);

    played.goes_on_evenly(2);
    played.ends_at_real_time_with_nothing_said_wrong();
}

#[test]
fn frames_that_keep_up_but_for_one_in_eight_are_shown_at_every_refresh_where_the_queue_is_let_fill()
{
    let Some(compositor) = hosted() else {
        return;
    };

    let mut played = Played::over(session_in(&compositor), &[0, 2, 0, 3, 1, 0, 2, 28]);

    played.busy.lowers_latency = false;
    played.goes_on_evenly(1);
    played.ends_at_real_time_with_nothing_said_wrong();
}

#[test]
fn a_game_goes_on_where_the_compositor_does_not_say_when_or_hold_a_picture_back() {
    const NEITHER: [&str; 3] = [
        THE_TIME_OF_DISPLAY,
        "wp_fifo_manager_v1",
        "wp_commit_timing_manager_v1",
    ];
    const NOTHING_HELD_BACK: [&str; 2] = ["wp_fifo_manager_v1", "wp_commit_timing_manager_v1"];

    let Some(compositor) = hosted() else {
        return;
    };

    for hidden in [&NEITHER[..], &NOTHING_HELD_BACK[..]] {
        let narrowed = without(compositor.connection(), hidden);
        let (window, missed) =
            what_is_missed(|| Window::open_over(narrowed, &request()).expect("a window"));
        let session = Session::over(window, "laurus pacing tests", Validation::Required, None)
            .expect("a session");

        assert_eq!(
            missed.contains(&THE_TIME_OF_DISPLAY.to_owned()),
            hidden.contains(&THE_TIME_OF_DISPLAY)
        );

        let mut played = Played::over(session, &[4]);

        let seen: usize = (0..2 * AN_EVEN_STRETCH).map(|_| played.frame().len()).sum();

        assert_eq!(seen == 0, hidden.contains(&THE_TIME_OF_DISPLAY));

        played.ends_at_real_time_with_nothing_said_wrong();
    }
}

#[test]
fn pictures_wait_their_turn_until_a_person_lets_them_tear_and_again_once_they_do_not() {
    let Some(compositor) = hosted() else {
        return;
    };

    let mut played = Played::over(session_in(&compositor), &[0]);

    assert_eq!(played.how_many_are_never_seen_in(AN_EVEN_STRETCH), 0);

    played.busy.tears = true;

    assert_ne!(played.how_many_are_never_seen_in(4 * AN_EVEN_STRETCH), 0);

    played.busy.tears = false;
    played.how_many_are_never_seen_in(AN_EVEN_STRETCH);

    assert_eq!(played.how_many_are_never_seen_in(AN_EVEN_STRETCH), 0);

    played.goes_on_evenly(1);
    played.ends_at_real_time_with_nothing_said_wrong();
}

#[test]
fn frames_that_keep_up_are_shown_at_every_refresh_while_latency_is_low() {
    let Some(compositor) = hosted() else {
        return;
    };

    let mut played = Played::over(session_in(&compositor), &[0, 2, 0, 3, 1, 0, 2, 8]);

    played.goes_on_evenly(1);
    played.ends_at_real_time_with_nothing_said_wrong();
}

#[test]
fn a_light_frame_is_seen_two_refreshes_after_it_is_begun_while_latency_is_low_and_later_otherwise()
{
    let Some(compositor) = hosted() else {
        return;
    };

    let mut played = Played::over(session_in(&compositor), &[0]);

    let usual = played.seen_after_begun_while_frames_outrun_the_display(false);
    let low = played.seen_after_begun_while_frames_outrun_the_display(true);

    let (Some(usual), Some(low)) = (usual, low) else {
        eprintln!(
            "passed over: for {COMES_WITHIN:?} this machine never made a light frame at every refresh, \
             so no queue before the display could fill and how long it holds a picture is not measured"
        );

        return;
    };

    assert!(low < A_REFRESH * 3, "{low:?} while latency is low");
    assert!(
        usual > low + A_REFRESH * 3 / 2,
        "{usual:?} as it comes against {low:?} kept low"
    );

    played.ends_at_real_time_with_nothing_said_wrong();
}

#[test]
fn a_session_that_is_not_paced_draws_more_than_the_display_shows() {
    let Some(compositor) = hosted() else {
        return;
    };

    let mut played = Played::over(session_in(&compositor).unpaced(), &[0]);

    assert_ne!(played.how_many_are_never_seen_in(4 * AN_EVEN_STRETCH), 0);

    played.ends_at_real_time_with_nothing_said_wrong();
}
