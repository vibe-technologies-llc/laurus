use std::{
    collections::VecDeque,
    fs, mem, thread,
    time::{Duration, Instant},
};

use laurus_core::{Doing, Span};
use laurus_platform::{Event, Picture};
use laurus_render::Overlay;
use laurus_runtime::{
    Around, FrameTold, Game, Latency, Nobody, Overseer, Oversight, Session, Validation, Window,
    settings::{Change, LATENCY, TEARS},
};

use crate::{
    gpu_is_skipped,
    hosted::Compositor,
    judged::{Judge, Pictured, Verdict},
    narrowed::{what_is_missed, without},
    presenting::{SETTLES_WITHIN, request, session_in},
    staging::Scratch,
};

const A_REFRESH: Duration = Duration::from_nanos(16_666_667);
const A_SECOND: usize = 60;
const COMES_WITHIN: Duration = Duration::from_secs(60);
const MOST_FROM_REAL_TIME: Duration = Duration::from_millis(250);
const FRAMES_THE_CARD_IS_HEARD_AFTER: usize = 8;
const ROUNDING_OF_A_REFRESH: f64 = 0.02;
const WAITED_AT_ALL: Duration = Duration::from_millis(1);
const THE_TIME_OF_DISPLAY: &str = "wp_presentation";

struct Busy {
    works: Vec<u64>,
    frames: usize,
    tears: bool,
    lowers_latency: bool,
    began: Instant,
    world: Duration,
    steps: Vec<Duration>,
    from_real_time: VecDeque<Duration>,
    stood: Duration,
    told: Option<FrameTold>,
}

impl Busy {
    fn with(works: &[u64]) -> Self {
        Self {
            works: works.to_vec(),
            frames: 0,
            tears: false,
            lowers_latency: true,
            began: Instant::now(),
            world: Duration::ZERO,
            steps: Vec::new(),
            from_real_time: VecDeque::new(),
            stood: Duration::ZERO,
            told: None,
        }
    }

    fn keeps_how_far_from_real_time_it_is(&mut self) {
        if self.from_real_time.len() == A_SECOND {
            self.from_real_time.pop_front();
        }

        self.from_real_time
            .push_back(self.world.abs_diff(self.began.elapsed()));
    }
}

impl Overseer for Busy {
    fn oversees(&mut self, mut around: Around<'_>) -> laurus_runtime::Result<Oversight> {
        self.world += around.passed;
        self.steps.push(around.passed);
        self.keeps_how_far_from_real_time_it_is();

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

        self.stood = time_this_thread_has_stood_in_line();
        self.told = around.told.take();

        Ok(Oversight {
            asks_for_spans: true,
            ..Nobody.oversees(around)?
        })
    }

    fn overlay(&self) -> Option<Overlay<'_>> {
        None
    }
}

fn time_this_thread_has_stood_in_line() -> Duration {
    fs::read_to_string("/proc/thread-self/schedstat")
        .ok()
        .and_then(|told| told.split_whitespace().nth(1)?.parse().ok())
        .map_or(Duration::ZERO, Duration::from_nanos)
}

struct Drawn {
    waited_before_input: Duration,
    held_for: Duration,
    let_begin_at: Option<Instant>,
    begun: Instant,
    worked: Duration,
    at: Instant,
    run: Option<u64>,
}

impl Drawn {
    fn told(told: &FrameTold) -> Option<Self> {
        let spans = &told.threads.iter().find(|of| of.took_them)?.spans;
        let named = |name: &str| spans.iter().find(|span| span.name == name);

        let until_it_was_let = named("wait to keep latency low")?;
        let begun = named("wait until a frame is due")?.ended();
        let at = told.began + told.took;

        let mut waits: Vec<_> = spans
            .iter()
            .filter(|span| span.doing == Doing::Waiting && span.began >= begun)
            .collect();

        waits.sort_unstable_by_key(|span| span.began);

        let (waited, _) =
            waits
                .into_iter()
                .fold((Duration::ZERO, begun), |(waited, until), span| {
                    let more = span
                        .ended()
                        .saturating_duration_since(until.max(span.began));

                    (waited + more, until.max(span.ended()))
                });

        Some(Self {
            waited_before_input: until_it_was_let.took,
            held_for: told.meant_to_take,
            let_begin_at: (until_it_was_let.took > WAITED_AT_ALL)
                .then(|| Span::ended(until_it_was_let)),
            begun,
            worked: (at - begun).saturating_sub(waited),
            at,
            run: told.run,
        })
    }
}

struct Framed {
    picture: Picture,
    asked: Duration,
    step: Duration,
    world: Duration,
    stood: Duration,
    drawn: Option<Drawn>,
    done: Option<Instant>,
    seen: Option<Instant>,
}

impl Framed {
    fn pictured(&self) -> Option<Pictured> {
        let drawn = self.drawn.as_ref()?;

        Some(Pictured {
            waited_before_input: drawn.waited_before_input,
            step: self.step,
            held_for: drawn.held_for,
            let_begin_at: drawn.let_begin_at,
            begun: drawn.begun,
            asked: self.asked,
            worked: drawn.worked,
            stood: self.stood,
            drawn: drawn.at,
            done: self.done,
            seen: self.seen?,
            world: self.world,
        })
    }
}

struct Played {
    session: Session,
    _scratch: Option<Scratch>,
    busy: Busy,
    stood: Duration,
    framed: VecDeque<Framed>,
    judge: Judge,
    next: Picture,
}

impl Played {
    fn over(session: Session, works: &[u64]) -> Self {
        Self {
            session,
            _scratch: None,
            busy: Busy::with(works),
            stood: time_this_thread_has_stood_in_line(),
            framed: VecDeque::new(),
            judge: Judge::of(A_REFRESH),
            next: Picture(0),
        }
    }

    fn a_scene_over(mut session: Session, works: &[u64]) -> Self {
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
            _scratch: Some(scratch),
            next,
            ..Self::over(session, works)
        }
    }

    fn frame(&mut self) -> usize {
        let asked = self.busy.works[self.busy.frames % self.busy.works.len()];

        self.session
            .frame_under(&mut self.busy)
            .expect("a frame of a game");

        if let Some(told) = self.busy.told.take() {
            self.hears_of_the_frame_before(&told);
        }

        let stood = mem::replace(&mut self.stood, self.busy.stood);

        self.framed.push_back(Framed {
            picture: self.next,
            asked: Duration::from_millis(asked),
            step: self.busy.steps.last().copied().unwrap_or_default(),
            world: self.busy.world,
            stood: self.busy.stood.saturating_sub(stood),
            drawn: None,
            done: None,
            seen: None,
        });
        self.next.0 += 1;

        let seen = self.hears_what_was_seen();

        self.gives_what_is_known_to_the_judge();

        seen
    }

    fn hears_of_the_frame_before(&mut self, told: &FrameTold) {
        if let Some(last) = self.framed.back_mut() {
            last.drawn = Drawn::told(told);
        }

        let done = told
            .measured
            .began
            .map(|began| began + told.measured.passes.iter().map(|pass| pass.took).sum());
        let measured = self.framed.iter_mut().find(|framed| {
            framed
                .drawn
                .as_ref()
                .is_some_and(|drawn| drawn.run == Some(told.measured.run))
        });

        if let Some(measured) = measured {
            measured.done = done;
        }
    }

    fn hears_what_was_seen(&mut self) -> usize {
        let mut count = 0;

        for event in self.session.events_of_the_last_frame() {
            let Event::Seen { picture, at, .. } = event else {
                continue;
            };

            count += 1;

            if let Some(framed) = self
                .framed
                .iter_mut()
                .find(|framed| framed.picture == *picture)
            {
                framed.seen = Some(*at);
            }
        }

        count
    }

    fn gives_what_is_known_to_the_judge(&mut self) {
        while self.framed.len() > FRAMES_THE_CARD_IS_HEARD_AFTER {
            let pictured = self.framed.pop_front().and_then(|framed| framed.pictured());

            if let Some(pictured) = pictured {
                self.judge.sees(pictured);
            }
        }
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

    fn goes_on_evenly(&mut self) {
        let asked = Instant::now();

        self.judge = Judge::of(A_REFRESH);

        loop {
            self.frame();

            match self.judge.verdict() {
                Verdict::Right => return,

                Verdict::Wrong => panic!("the pace is wrong: {}", self.judge),

                Verdict::TooSoon => assert!(
                    asked.elapsed() < COMES_WITHIN,
                    "the pace was not seen to be right in {COMES_WITHIN:?}: {}",
                    self.judge
                ),
            }
        }
    }

    fn how_many_step_by_whole_refreshes_in(&mut self, frames: usize) -> usize {
        self.busy.steps.clear();

        for _ in 0..frames {
            self.frame();
        }

        self.busy
            .steps
            .iter()
            .filter(|step| {
                let refreshes = step.div_duration_f64(A_REFRESH);

                (refreshes - refreshes.round()).abs() < ROUNDING_OF_A_REFRESH
            })
            .count()
    }

    fn how_many_wait_before_input_in(&mut self, frames: usize) -> usize {
        for _ in 0..2 * FRAMES_THE_CARD_IS_HEARD_AFTER {
            self.frame();
        }

        self.judge = Judge::of(A_REFRESH);

        for _ in 0..frames {
            self.frame();
        }

        self.judge
            .last()
            .iter()
            .filter(|picture| picture.let_begin_at.is_some())
            .count()
    }

    fn seen_after_begun_in_the_middle(&self) -> Duration {
        in_the_middle(self.judge.last(), |picture| {
            picture.seen.saturating_duration_since(picture.begun)
        })
    }

    fn done_after_begun_in_the_middle(&self) -> Duration {
        in_the_middle(self.judge.last(), |picture| {
            picture
                .done
                .unwrap_or(picture.drawn)
                .saturating_duration_since(picture.begun)
        })
    }

    fn ends_at_real_time_with_nothing_said_wrong(self) {
        let nearest_of_late = self
            .busy
            .from_real_time
            .iter()
            .min()
            .expect("frames were begun");

        assert!(
            *nearest_of_late < MOST_FROM_REAL_TIME,
            "never nearer to real time than {nearest_of_late:?}"
        );
        assert_eq!(
            self.session.complaints().heard,
            0,
            "{:?}",
            self.session.complaints().kept
        );
    }
}

fn in_the_middle(pictures: &[Pictured], of: impl Fn(&Pictured) -> Duration) -> Duration {
    let mut sorted: Vec<_> = pictures.iter().map(of).collect();

    sorted.sort_unstable();
    sorted[sorted.len() / 2]
}

fn hosted() -> Option<Compositor> {
    if gpu_is_skipped() {
        return None;
    }

    Compositor::hosted("1")
}

#[test]
#[ignore = "real-time display pacing; run explicitly"]
fn frames_of_a_refresh_and_a_half_are_shown_at_an_even_two_with_the_world_in_its_place() {
    let Some(compositor) = hosted() else {
        return;
    };

    let mut played = Played::over(session_in(&compositor), &[22, 18, 24, 20, 26]);

    played.goes_on_evenly();
    played.ends_at_real_time_with_nothing_said_wrong();
}

#[test]
#[ignore = "real-time display pacing; run explicitly"]
fn frames_that_keep_up_but_for_one_in_eight_are_shown_at_every_refresh_where_the_queue_is_let_fill()
{
    let Some(compositor) = hosted() else {
        return;
    };

    let session = session_in(&compositor).with_latency(Some(Latency::Usual));
    let mut played = Played::over(session, &[6, 8, 6, 9, 7, 6, 8, 34]);

    played.goes_on_evenly();
    played.ends_at_real_time_with_nothing_said_wrong();
}

#[test]
#[ignore = "real-time display pacing; run explicitly"]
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

        let seen: usize = (0..2 * A_SECOND).map(|_| played.frame()).sum();

        assert_eq!(seen == 0, hidden.contains(&THE_TIME_OF_DISPLAY));

        played.ends_at_real_time_with_nothing_said_wrong();
    }
}

#[test]
#[ignore = "real-time display pacing; run explicitly"]
fn pictures_wait_their_turn_until_a_person_lets_them_tear_and_again_once_they_do_not() {
    let Some(compositor) = hosted() else {
        return;
    };

    let mut played = Played::a_scene_over(session_in(&compositor), &[0]);

    assert_eq!(played.how_many_are_never_seen_in(A_SECOND), 0);

    played.busy.tears = true;

    let asked = Instant::now();

    while played.how_many_are_never_seen_in(A_SECOND) == 0 {
        assert!(asked.elapsed() < COMES_WITHIN, "every picture was seen");
    }

    assert!(played.how_many_step_by_whole_refreshes_in(A_SECOND) < A_SECOND / 2);

    played.busy.tears = false;
    played.how_many_are_never_seen_in(A_SECOND);

    assert_eq!(played.how_many_are_never_seen_in(A_SECOND), 0);
    assert!(played.how_many_step_by_whole_refreshes_in(A_SECOND) > A_SECOND * 3 / 4);

    played.ends_at_real_time_with_nothing_said_wrong();
}

#[test]
#[ignore = "real-time display pacing; run explicitly"]
fn frames_that_keep_up_are_shown_at_every_refresh_while_latency_is_low() {
    let Some(compositor) = hosted() else {
        return;
    };

    let mut played = Played::over(session_in(&compositor), &[6, 8, 6, 9, 7, 6, 8, 14]);

    played.goes_on_evenly();
    played.ends_at_real_time_with_nothing_said_wrong();
}

#[test]
#[ignore = "real-time display pacing; run explicitly"]
fn a_light_frame_is_seen_two_refreshes_after_it_is_begun_while_latency_is_low_and_later_otherwise()
{
    let Some(compositor) = hosted() else {
        return;
    };

    let evenly_with = |latency| {
        let session = session_in(&compositor).with_latency(Some(latency));
        let mut played = Played::over(session, &[0]);

        played.goes_on_evenly();

        played
    };

    let mut kept_low = evenly_with(Latency::Low);
    let mut asked = Instant::now();

    let low = loop {
        let seen = kept_low.seen_after_begun_in_the_middle();
        let done = kept_low.done_after_begun_in_the_middle();

        if seen < (A_REFRESH * 3).max(done + A_REFRESH * 5 / 2) {
            break seen;
        }

        assert!(
            asked.elapsed() < COMES_WITHIN,
            "{seen:?} while latency is low: {}",
            kept_low.judge
        );

        kept_low.frame();
    };

    kept_low.ends_at_real_time_with_nothing_said_wrong();

    let mut as_it_comes = evenly_with(Latency::Usual);

    asked = Instant::now();

    while as_it_comes.seen_after_begun_in_the_middle() < low + A_REFRESH * 3 / 2 {
        assert!(
            asked.elapsed() < COMES_WITHIN,
            "{:?} as it comes against {low:?} kept low: {}",
            as_it_comes.seen_after_begun_in_the_middle(),
            as_it_comes.judge
        );

        as_it_comes.frame();
    }

    as_it_comes.ends_at_real_time_with_nothing_said_wrong();
}

#[test]
#[ignore = "real-time display pacing; run explicitly"]
fn frames_wait_before_input_while_a_person_keeps_latency_low_and_not_otherwise() {
    const HARDLY_ANY: usize = A_SECOND / 10;

    let Some(compositor) = hosted() else {
        return;
    };

    let mut played = Played::a_scene_over(session_in(&compositor), &[0]);

    let waits_at_times = |played: &mut Played| {
        let asked = Instant::now();

        while played.how_many_wait_before_input_in(A_SECOND) <= HARDLY_ANY {
            assert!(
                asked.elapsed() < COMES_WITHIN,
                "no frame waited: {}",
                played.judge
            );
        }
    };

    waits_at_times(&mut played);
    played.busy.lowers_latency = false;

    let turned_off = played.how_many_wait_before_input_in(A_SECOND);

    assert!(turned_off <= HARDLY_ANY, "{turned_off}");

    played.busy.lowers_latency = true;
    waits_at_times(&mut played);

    played.ends_at_real_time_with_nothing_said_wrong();
}

#[test]
#[ignore = "real-time display pacing; run explicitly"]
fn a_session_that_is_not_paced_draws_more_than_the_display_shows() {
    let Some(compositor) = hosted() else {
        return;
    };

    let mut played = Played::over(session_in(&compositor).unpaced(), &[0]);

    assert_ne!(played.how_many_are_never_seen_in(4 * A_SECOND), 0);

    played.ends_at_real_time_with_nothing_said_wrong();
}
