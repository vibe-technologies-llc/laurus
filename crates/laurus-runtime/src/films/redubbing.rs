use std::{collections::BTreeMap, sync::mpsc::Receiver};

use crate::{
    voices::{Dubbed, Voices, folder_of},
    watch::{Eye, Watcher},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Why {
    TheFolderChanged,
    AVoiceWasWrittenAgain,
}

pub(super) struct Redubbing {
    written_again: Receiver<String>,
    looks_again: BTreeMap<String, Why>,
}

fn has_other_voices(voices: &Voices, file: &str, dubbed: &Dubbed) -> bool {
    let there = voices.beside(file);

    match &dubbed.spoken {
        Some(spoken) => !spoken.files().eq(there.values().map(String::as_str)),
        None => !there.is_empty(),
    }
}

impl Redubbing {
    pub(super) fn watched_by(watcher: &Watcher) -> (Eye, Self) {
        let (eye, written_again) = watcher.eye();
        let redubbing = Self {
            written_again,
            looks_again: BTreeMap::new(),
        };

        (eye, redubbing)
    }

    fn hears_what_was_written<'a>(
        &mut self,
        voices: &Voices,
        held: &[(&'a str, Option<&'a Dubbed>)],
    ) {
        while let Ok(written) = self.written_again.try_recv() {
            let folder = voices.forgets_what_lies_in(&written);

            for (file, dubbed) in held {
                let is_its_voice = dubbed
                    .and_then(|dubbed| dubbed.spoken.as_ref())
                    .is_some_and(|spoken| spoken.files().any(|voice| voice == written));

                if is_its_voice {
                    self.looks_again
                        .insert((*file).to_owned(), Why::AVoiceWasWrittenAgain);
                } else if folder.as_deref() == Some(folder_of(file)) {
                    self.looks_again
                        .entry((*file).to_owned())
                        .or_insert(Why::TheFolderChanged);
                }
            }
        }
    }

    pub(super) fn due<'a>(
        &mut self,
        voices: &Voices,
        held: &[(&'a str, Option<&'a Dubbed>)],
    ) -> Vec<&'a str> {
        self.hears_what_was_written(voices, held);

        let mut due = Vec::new();

        for (file, dubbed) in held {
            let Some(dubbed) = dubbed else {
                continue;
            };
            let Some(why) = self.looks_again.remove(*file) else {
                continue;
            };

            if why == Why::AVoiceWasWrittenAgain || has_other_voices(voices, file, dubbed) {
                due.push(*file);
            }
        }

        due
    }
}

#[cfg(test)]
mod tests {
    use std::{
        thread::sleep,
        time::{Duration, Instant},
    };

    use super::Redubbing;
    use crate::{
        voices::{
            Dubbed, HeardIn, Voices,
            tests::{Folder, a_tone},
        },
        watch::Watcher,
    };

    const FILM: &str = "intro.webm";
    const LONG_ENOUGH: Duration = Duration::from_secs(10);
    const A_MOMENT: Duration = Duration::from_millis(50);

    fn due_within(
        redubbing: &mut Redubbing,
        voices: &Voices,
        dubbed: &Dubbed,
        longest: Duration,
    ) -> bool {
        let began = Instant::now();

        while began.elapsed() < longest {
            if !redubbing.due(voices, &[(FILM, Some(dubbed))]).is_empty() {
                return true;
            }

            sleep(A_MOMENT);
        }

        false
    }

    #[test]
    fn a_voice_laid_beside_a_film_while_it_is_open_has_the_film_dubbed_again() {
        let folder = Folder::holding([(FILM, a_tone(1.0, 220.0))]);
        let watcher = Watcher::within(folder.roots());
        let (eye, mut redubbing) = Redubbing::watched_by(&watcher);

        let voices = Voices::within(folder.roots(), eye);
        let before = voices.read_for_a_film(FILM, 1.0, HeardIn::default());

        assert!(before.spoken.is_none());
        assert!(!due_within(&mut redubbing, &voices, &before, A_MOMENT * 4));

        folder.holds("intro.de.webm", a_tone(1.0, 440.0));

        assert!(due_within(&mut redubbing, &voices, &before, LONG_ENOUGH));

        let after = voices.read_for_a_film(FILM, 1.0, HeardIn::default());

        assert_eq!(after.spoken.expect("voices").languages().count(), 1);
    }

    #[test]
    fn a_film_being_dubbed_is_looked_at_again_once_it_is_done() {
        let folder = Folder::holding([(FILM, a_tone(1.0, 220.0))]);
        let watcher = Watcher::within(folder.roots());
        let (eye, mut redubbing) = Redubbing::watched_by(&watcher);

        let voices = Voices::within(folder.roots(), eye);
        let before = voices.read_for_a_film(FILM, 1.0, HeardIn::default());

        folder.holds("intro.de.webm", a_tone(1.0, 440.0));
        sleep(Duration::from_millis(1500));

        assert!(redubbing.due(&voices, &[(FILM, None)]).is_empty());
        assert_eq!(redubbing.due(&voices, &[(FILM, Some(&before))]), [FILM]);
        assert!(redubbing.due(&voices, &[(FILM, Some(&before))]).is_empty());
    }
}
