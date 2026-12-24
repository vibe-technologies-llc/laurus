use std::{
    io::{self, IsTerminal as _, Write as _},
    sync::{Arc, atomic::AtomicBool},
    time::{Duration, Instant},
};

use laurus_runtime::{
    FilmShot, Folders, Game, Language, Makes, Reached, SpokenIn, Validation, VoicedIn, Wrapped,
    scene_asked_for, shoots_a_film, without_a_window_beside,
};
use signal_hook::{
    consts::TERM_SIGNALS,
    flag::{register, register_conditional_shutdown},
};

use crate::{
    asked::Film,
    error::{Error, Result},
};

const STOPPED_AT_ONCE: i32 = 130;
const LEFT_IS_TOLD_AFTER: Duration = Duration::from_secs(2);
const SAYS_HOW_FAR_IT_IS_EVERY: Duration = Duration::from_millis(500);

pub fn spoken_in(language: Option<Language>, voices: Option<Language>) -> Game {
    let mut game = Game::default();

    game.world
        .insert_resource(language.map_or(SpokenIn::WhatItIsMadeIn, SpokenIn::This));
    game.world
        .insert_resource(voices.map_or(VoicedIn::WhatThePersonChose, VoicedIn::This));

    game
}

fn stopped_by_a_signal() -> Result<Arc<AtomicBool>> {
    let stops = Arc::new(AtomicBool::new(false));

    for signal in TERM_SIGNALS {
        register_conditional_shutdown(*signal, STOPPED_AT_ONCE, Arc::clone(&stops))
            .and_then(|_| register(*signal, Arc::clone(&stops)))
            .map_err(|source| Error::DeafToStops { source })?;
    }

    Ok(stops)
}

fn left(taken: Duration, Reached { pictures, of }: Reached) -> Option<Duration> {
    let still_to_come = of.checked_sub(pictures)?;

    (taken >= LEFT_IS_TOLD_AFTER)
        .then(|| taken.mul_f64(still_to_come as f64 / pictures.max(1) as f64))
}

fn in_words(left: Duration) -> String {
    let seconds = left.as_secs();

    match (seconds / 3600, seconds / 60 % 60, seconds % 60) {
        (0, 0, seconds) => format!("{seconds} s"),
        (0, minutes, seconds) => format!("{minutes} min {seconds} s"),
        (hours, minutes, _) => format!("{hours} h {minutes} min"),
    }
}

struct Telling {
    began: Option<Instant>,
    told: Option<Instant>,
    is_seen: bool,
}

impl Telling {
    fn begins() -> Self {
        Self {
            began: None,
            told: None,
            is_seen: io::stderr().is_terminal(),
        }
    }

    fn tells(&mut self, reached: Reached) {
        let now = Instant::now();
        let began = *self.began.get_or_insert(now);
        let is_the_last = reached.pictures == reached.of;
        let was_told_lately = self
            .told
            .is_some_and(|told| now - told < SAYS_HOW_FAR_IT_IS_EVERY);

        if !self.is_seen || was_told_lately && !is_the_last {
            return;
        }

        let left = left(now - began, reached)
            .map(|left| format!(", {} left", in_words(left)))
            .unwrap_or_default();

        eprint!(
            "\r\x1b[K{} of {} pictures{left}",
            reached.pictures, reached.of
        );
        io::stderr().flush().ok();
        self.told = Some(now);
    }

    fn ends(&self) {
        if self.told.is_some() {
            eprintln!();
        }
    }
}

pub fn shot(film: &Film) -> Result<()> {
    let Film {
        scene,
        shooting,
        language,
        voices,
    } = film;

    let stops = stopped_by_a_signal()?;
    let folders = Folders::of_this_person()?;
    let gpu = without_a_window_beside(&folders, Validation::of_this_build())?;
    let scene = scene_asked_for(scene)?;
    let (language, voices) = (*language, *voices);

    let makes = Makes::from(move || Ok(spoken_in(language, voices)));
    let began = Instant::now();
    let mut telling = Telling::begins();

    let ended = shoots_a_film(
        (&gpu, &scene),
        shooting,
        (&folders, &makes),
        &stops,
        &mut |reached| telling.tells(reached),
    );

    telling.ends();

    let FilmShot {
        pictures,
        seconds,
        frames,
        grainiest,
    } = match ended? {
        Wrapped::Made(shot) => shot,
        Wrapped::Stopped => return Err(Error::FilmStopped),
    };

    println!(
        "{}: {pictures} pictures, {seconds:.2} s of film, in {}, {:.0} frames each",
        shooting.into.display(),
        in_words(began.elapsed()),
        frames as f64 / pictures.max(1) as f64
    );

    if let Some(grain) = grainiest {
        println!(
            "grain: {grain:.2} of 255 left in all but the grainiest hundredth of the grainiest picture"
        );
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use laurus_runtime::Reached;

    use super::{in_words, left};

    #[test]
    fn how_long_is_left_is_told_once_it_can_be_known() {
        let reached = Reached {
            pictures: 10,
            of: 40,
        };

        assert_eq!(left(Duration::from_secs(1), reached), None);
        assert_eq!(
            left(Duration::from_secs(20), reached),
            Some(Duration::from_secs(60))
        );
    }

    #[test]
    fn a_time_is_said_as_finely_as_is_of_use() {
        let said = [7, 247, 7500].map(|seconds| in_words(Duration::from_secs(seconds)));

        assert_eq!(said, ["7 s", "4 min 7 s", "2 h 5 min"]);
    }
}
