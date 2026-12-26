use std::{
    io,
    net::SocketAddr,
    path::{Path, PathBuf},
    time::Duration,
};

use bevy_ecs::resource::Resource;
use laurus_asset::write_whole;
use laurus_net::{Conditions, PublicKey};
use laurus_platform::ScreenNamed;
use laurus_render::Model;
use laurus_scene::{Step, headed, undated};
use toml::{Table, Value};

use crate::{
    error::{Error, Result},
    settings::{
        self, FULL, LOUD_OF_ANOTHER, MODEL, NetworkChosen, ON_SCREEN, RATE, Setting, UPSCALER,
    },
    sound::GROUPS,
    upscaling::UpscaledBy,
};

pub const WHOLE: &str = "whole";

const KIND: &str = "preferences";
const FILE: &str = "preferences.toml";
const VOLUMES: &str = "volumes";
const RENDEZVOUS: &str = "rendezvous";
const SETTLES_AFTER: Duration = Duration::from_secs(1);

const STEPS: &[Step] = &[];
const OF_VOICES: &str = "voices";
const ALLOWED_IN: &str = "microphone_allowed_in";
const WHICH_MICROPHONE: &str = "microphone";
const OTHERS: &str = "others";
const MAKE: &str = "make";
const MODEL_OF_A_SCREEN: &str = "model";
const CONNECTOR: &str = "connector";
const SILENCED: Setting = Setting::toggle("silenced", "Silenced", false);
const MOST_GAMES_ALLOWED: usize = 256;
const MOST_REMEMBERED: usize = 1024;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HowLoud {
    pub is_silenced: bool,
    pub loud: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Resource)]
pub struct Volumes {
    whole: f32,
    of: [f32; GROUPS.len()],
}

#[derive(Debug, Default)]
pub struct Preferences {
    kept_at: Option<PathBuf>,
    volumes: Volumes,
    besides: Table,
    screen: Option<ScreenNamed>,
    unsaved_for: Option<Duration>,
}

fn screen_written(besides: &Table) -> Option<ScreenNamed> {
    let written = besides.get(ON_SCREEN.key)?.as_table()?;
    let said = |named| {
        written
            .get(named)
            .and_then(Value::as_str)
            .unwrap_or_default()
    };

    Some(ScreenNamed::said(
        said(MAKE),
        said(MODEL_OF_A_SCREEN),
        said(CONNECTOR),
    ))
    .filter(ScreenNamed::is_told_apart)
}

fn forgets_one_past_the_most(others: &mut Table) {
    if others.len() < MOST_REMEMBERED {
        return;
    }

    let is_silenced = |one: &Value| one.as_table().is_some_and(|one| SILENCED.value(one) != 0.0);
    let forgotten = others
        .iter()
        .find(|(_, one)| !is_silenced(one))
        .or_else(|| others.iter().next())
        .map(|(key, _)| key.clone());

    if let Some(forgotten) = forgotten {
        others.remove(&forgotten);
    }
}

impl HowLoud {
    pub const AS_THEY_ARE: Self = Self {
        is_silenced: false,
        loud: 1.0,
    };
}

impl Default for Volumes {
    fn default() -> Self {
        Self {
            whole: 1.0,
            of: [1.0; GROUPS.len()],
        }
    }
}

impl Volumes {
    pub fn named() -> impl Iterator<Item = &'static str> {
        [WHOLE].into_iter().chain(GROUPS.iter().copied())
    }

    fn place(&mut self, named: &str) -> Option<&mut f32> {
        if named == WHOLE {
            return Some(&mut self.whole);
        }

        let index = GROUPS.iter().position(|group| *group == named)?;

        self.of.get_mut(index)
    }

    pub fn of(mut self, named: &str) -> Option<f32> {
        self.place(named).copied()
    }

    pub fn set(&mut self, named: &str, to: f32) -> bool {
        let Some(volume) = self.place(named).filter(|_| to.is_finite()) else {
            return false;
        };

        *volume = to.clamp(0.0, 1.0);

        true
    }

    pub fn is_all_turned_down(self) -> bool {
        self.whole <= 0.0
    }

    pub fn share(self, group: &str) -> f32 {
        let volume = self.whole * self.of(group).unwrap_or(1.0);

        volume * volume
    }
}

impl Preferences {
    fn understood(text: &str, path: &Path) -> laurus_scene::Result<Self> {
        let mut besides = undated(text, KIND, STEPS)?;
        let mut volumes = Volumes::default();

        settings::QUALITY.discard_invalid(&mut besides);

        let written = besides.remove(VOLUMES);

        for (named, volume) in written.iter().filter_map(Value::as_table).flatten() {
            let volume = volume
                .as_float()
                .or_else(|| volume.as_integer().map(|whole| whole as f64));

            if !volume.is_some_and(|volume| volumes.set(named, volume as f32)) {
                tracing::warn!(named, "a volume is of nothing here, or makes no sense");
            }
        }

        let screen = screen_written(&besides);

        Ok(Self {
            kept_at: Some(path.to_owned()),
            volumes,
            besides,
            screen,
            unsaved_for: None,
        })
    }

    pub fn within(settings: &Path) -> Result<Self> {
        let path = settings.join(FILE);
        let reading = |source| Error::ReadingPreferences {
            path: path.clone(),
            source,
        };

        let text = match settings::read(&path) {
            Ok(text) => text,

            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(Self {
                    kept_at: Some(path),
                    ..Self::default()
                });
            }

            Err(error) => return Err(reading(error)),
        };

        Self::understood(&text, &path).map_err(|source| Error::Preferences { path, source })
    }

    pub fn of_this_person(settings: &Path) -> Self {
        Self::within(settings).unwrap_or_else(|error| {
            tracing::warn!(
                error = &error as &dyn std::error::Error,
                "everything is as loud as it was made"
            );

            Self::default()
        })
    }

    pub const fn volumes(&self) -> Volumes {
        self.volumes
    }

    pub fn frames_a_second(&self) -> Option<f32> {
        RATE.read(&self.besides)
    }

    pub fn fills_the_screen(&self) -> Option<bool> {
        FULL.read(&self.besides).map(|fills| fills != 0.0)
    }

    pub const fn screen(&self) -> Option<&ScreenNamed> {
        self.screen.as_ref()
    }

    pub fn prefers_the_screen(&mut self, chosen: Option<ScreenNamed>) {
        match &chosen {
            Some(screen) => {
                let written = [
                    (MAKE, &screen.make),
                    (MODEL_OF_A_SCREEN, &screen.model),
                    (CONNECTOR, &screen.connector),
                ]
                .into_iter()
                .map(|(named, said)| (named.to_owned(), Value::from(said.as_str())))
                .collect();

                self.besides
                    .insert(ON_SCREEN.key.to_owned(), Value::Table(written));
            }

            None => {
                self.besides.remove(ON_SCREEN.key);
            }
        }

        self.screen = chosen;
        self.unsaved_for = Some(Duration::ZERO);
    }

    pub fn upscaled_by(&self) -> Option<UpscaledBy> {
        self.besides
            .get(UPSCALER.key)
            .and_then(Value::as_str)
            .and_then(UpscaledBy::named)
    }

    pub fn dlss_model(&self) -> Option<Model> {
        settings::model(self.value(MODEL))
    }

    pub fn rendezvous(&self) -> Option<SocketAddr> {
        let written = self.besides.get(RENDEZVOUS)?.as_str()?;

        written
            .parse()
            .inspect_err(|_| tracing::warn!(written, "the rendezvous is no address and port"))
            .ok()
    }

    pub fn network(&self) -> Conditions {
        NetworkChosen::of(|setting| self.value(setting)).conditions()
    }

    pub fn prefers_the_screen_filled(&mut self, fills: bool) {
        self.set(FULL, Some(f32::from(u8::from(fills))));
    }

    pub fn value(&self, setting: Setting) -> f32 {
        setting.value(&self.besides)
    }

    pub fn said(&self, setting: Setting) -> Option<f32> {
        setting.read(&self.besides)
    }

    pub fn set(&mut self, setting: Setting, value: Option<f32>) {
        if setting == ON_SCREEN && value.is_none() {
            self.screen = None;
        }

        if let Some(value) = value {
            setting.store(&mut self.besides, value);
        } else {
            self.besides.remove(setting.key);
        }

        self.unsaved_for = Some(Duration::ZERO);
    }

    fn of_voices(&self) -> Option<&Table> {
        self.besides.get(OF_VOICES)?.as_table()
    }

    fn changes_voices(&mut self, change: impl FnOnce(&mut Table)) {
        let mut voices = match self.besides.remove(OF_VOICES) {
            Some(Value::Table(voices)) => voices,
            _ => Table::new(),
        };

        change(&mut voices);
        self.besides
            .insert(OF_VOICES.to_owned(), Value::Table(voices));
        self.unsaved_for = Some(Duration::ZERO);
    }

    pub fn is_the_microphone_allowed_in(&self, game: &Path) -> bool {
        self.of_voices()
            .and_then(|voices| voices.get(ALLOWED_IN)?.as_array())
            .is_some_and(|games| {
                games
                    .iter()
                    .filter_map(Value::as_str)
                    .any(|allowed| Path::new(allowed) == game)
            })
    }

    pub fn allows_the_microphone_in(&mut self, game: &Path, allows: bool) {
        let Some(game) = game.to_str() else {
            return;
        };

        self.changes_voices(|voices| {
            let mut games: Vec<Value> = voices
                .get(ALLOWED_IN)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter(|allowed| allowed.as_str().is_some_and(|allowed| allowed != game))
                .cloned()
                .collect();

            if allows {
                games.push(Value::from(game));
            }

            games.drain(..games.len().saturating_sub(MOST_GAMES_ALLOWED));
            voices.insert(ALLOWED_IN.to_owned(), Value::Array(games));
        });
    }

    pub fn microphone(&self) -> Option<&str> {
        self.of_voices()?.get(WHICH_MICROPHONE)?.as_str()
    }

    pub fn speaks_into(&mut self, microphone: Option<&str>) {
        self.changes_voices(|voices| {
            if let Some(named) = microphone {
                voices.insert(WHICH_MICROPHONE.to_owned(), Value::from(named));
            } else {
                voices.remove(WHICH_MICROPHONE);
            }
        });
    }

    pub fn how_loud_is(&self, key: PublicKey) -> HowLoud {
        let written = self
            .of_voices()
            .and_then(|voices| voices.get(OTHERS)?.get(key.to_string())?.as_table());

        written.map_or(HowLoud::AS_THEY_ARE, |written| HowLoud {
            is_silenced: SILENCED.value(written) != 0.0,
            loud: LOUD_OF_ANOTHER.value(written),
        })
    }

    pub fn is_heard_as(&mut self, key: PublicKey, how: HowLoud) {
        self.changes_voices(|voices| {
            let mut others = match voices.remove(OTHERS) {
                Some(Value::Table(others)) => others,
                _ => Table::new(),
            };

            others.remove(&key.to_string());

            if how != HowLoud::AS_THEY_ARE {
                forgets_one_past_the_most(&mut others);

                let mut written = Table::new();

                SILENCED.store(&mut written, f32::from(u8::from(how.is_silenced)));
                LOUD_OF_ANOTHER.store(&mut written, how.loud);
                others.insert(key.to_string(), Value::Table(written));
            }

            voices.insert(OTHERS.to_owned(), Value::Table(others));
        });
    }

    pub fn written(&self) -> String {
        let volumes = Volumes::named()
            .filter_map(|named| {
                let volume = f64::from(self.volumes.of(named)?);

                Some((named.to_owned(), Value::Float((volume * 1e3).round() / 1e3)))
            })
            .collect();
        let mut table = self.besides.clone();

        table.insert(VOLUMES.to_owned(), Value::Table(volumes));

        format!("{}\n{table}", headed(KIND, STEPS))
    }

    pub fn follow(&mut self, volumes: Volumes, passed: Duration) {
        if volumes != self.volumes {
            self.volumes = volumes;
            self.unsaved_for = Some(Duration::ZERO);

            return;
        }

        if let Some(waited) = &mut self.unsaved_for {
            *waited += passed;

            if *waited >= SETTLES_AFTER {
                self.save();
            }
        }
    }

    pub fn save(&mut self) {
        if self.unsaved_for.take().is_none() {
            return;
        }

        let Some(path) = &self.kept_at else {
            return;
        };

        if let Err(error) = write_whole(path, &[self.written().as_bytes()]) {
            tracing::warn!(
                error = &error as &dyn std::error::Error,
                "what was set is not remembered"
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, time::Duration};

    use laurus_fuzz::Scratch as FuzzScratch;
    use laurus_net::{Conditions, Outages, PublicKey};

    use super::{FILE, HowLoud, Preferences, Volumes};
    use crate::{
        error::Error,
        settings::{NETWORK, OUTAGE_EVERY, OUTAGE_LASTS},
    };

    struct Scratch(FuzzScratch);

    impl Scratch {
        fn new(named: &str) -> Self {
            Self(FuzzScratch::named(&format!("laurus-preferences-{named}")))
        }

        fn folder(&self) -> &std::path::Path {
            self.0.folder()
        }

        fn path(&self, name: &str) -> std::path::PathBuf {
            self.0.path(name)
        }
    }

    #[test]
    fn oversized_preferences_are_neither_loaded_nor_replaced() {
        let scratch = Scratch::new("oversized");
        let path = scratch.path(FILE);
        let text = " ".repeat(crate::settings::MOST_BYTES as usize + 1);

        fs::create_dir_all(scratch.folder()).expect("a folder");
        fs::write(&path, &text).expect("a large file");

        assert!(matches!(
            Preferences::within(scratch.folder()),
            Err(Error::ReadingPreferences { .. })
        ));

        let mut preferences = Preferences::of_this_person(scratch.folder());

        preferences.prefers_the_screen_filled(true);
        preferences.save();

        assert_eq!(fs::metadata(path).expect("a file").len(), text.len() as u64);
    }

    #[test]
    fn a_microphone_is_allowed_in_the_one_game_it_was_turned_on_in_and_kept_so() {
        let scratch = Scratch::new("microphone");
        let [one, other] = ["one", "other"].map(|game| scratch.path(game));

        let mut preferences = Preferences::of_this_person(scratch.folder());

        assert!(!preferences.is_the_microphone_allowed_in(&one));

        preferences.allows_the_microphone_in(&one, true);
        preferences.save();

        let mut again = Preferences::of_this_person(scratch.folder());

        assert!(again.is_the_microphone_allowed_in(&one));
        assert!(!again.is_the_microphone_allowed_in(&other));

        again.allows_the_microphone_in(&one, false);
        again.save();

        assert!(!Preferences::of_this_person(scratch.folder()).is_the_microphone_allowed_in(&one));
    }

    #[test]
    fn how_another_is_heard_is_remembered_by_their_key_and_by_no_other() {
        let scratch = Scratch::new("others");
        let [one, other] = [PublicKey([7; 32]), PublicKey([8; 32])];
        let softly = HowLoud {
            is_silenced: true,
            loud: 0.5,
        };

        let mut preferences = Preferences::of_this_person(scratch.folder());

        preferences.is_heard_as(one, softly);
        preferences.save();

        let again = Preferences::of_this_person(scratch.folder());

        assert_eq!(again.how_loud_is(one), softly);
        assert_eq!(again.how_loud_is(other), HowLoud::AS_THEY_ARE);
    }

    #[test]
    fn voices_written_as_something_else_allow_nothing_and_silence_nobody() {
        for text in [
            "voices = 3\n",
            "[voices]\nmicrophone_allowed_in = true\nmicrophone = 4\nothers = 1\n",
        ] {
            let scratch = Scratch::new("odd-voices");

            fs::create_dir_all(scratch.folder()).expect("a folder");
            fs::write(scratch.path(FILE), text).expect("a file");

            let preferences = Preferences::of_this_person(scratch.folder());

            assert!(!preferences.is_the_microphone_allowed_in(scratch.folder()));
            assert_eq!(preferences.microphone(), None);
            assert_eq!(
                preferences.how_loud_is(PublicKey([1; 32])),
                HowLoud::AS_THEY_ARE
            );
        }
    }

    #[test]
    fn a_volume_is_remembered_a_second_after_it_was_last_moved() {
        let scratch = Scratch::new("moved");
        let a_moment = Duration::from_millis(400);

        let mut preferences = Preferences::within(scratch.folder()).expect("nothing yet");

        let mut volumes = preferences.volumes();

        assert!(volumes.set("music", 0.25));

        preferences.follow(volumes, a_moment);
        preferences.follow(volumes, a_moment);
        preferences.follow(volumes, a_moment);

        assert!(!scratch.path(FILE).exists());

        preferences.follow(volumes, a_moment);

        let again = Preferences::within(scratch.folder()).expect("preferences");

        assert_eq!(again.volumes(), volumes);
        assert!((again.volumes().share("music") - 0.0625).abs() < 1e-6);
        assert!((again.volumes().share("effects") - 1.0).abs() < 1e-6);
    }

    #[test]
    fn a_rendezvous_is_none_until_one_is_written_as_an_address_and_a_port() {
        let scratch = Scratch::new("rendezvous");
        let path = scratch.path(FILE);

        fs::create_dir_all(scratch.folder()).expect("a folder");

        assert_eq!(
            Preferences::of_this_person(scratch.folder()).rendezvous(),
            None
        );

        for written in ["rendezvous = \"somewhere\"", "rendezvous = 7337"] {
            fs::write(
                &path,
                format!("laurus = \"preferences\"\nversion = 1\n{written}\n"),
            )
            .expect("a file");

            assert_eq!(
                Preferences::of_this_person(scratch.folder()).rendezvous(),
                None
            );
        }

        fs::write(
            &path,
            "laurus = \"preferences\"\nversion = 1\nrendezvous = \"192.0.2.9:7000\"\n",
        )
        .expect("a file");

        assert_eq!(
            Preferences::of_this_person(scratch.folder()).rendezvous(),
            Some("192.0.2.9:7000".parse().expect("an address"))
        );
    }

    #[test]
    fn a_network_is_as_it_is_until_a_kind_there_is_is_chosen() {
        let scratch = Scratch::new("network");
        let network = || Preferences::of_this_person(scratch.folder()).network();
        let mut preferences = Preferences::within(scratch.folder()).expect("nothing yet");

        assert_eq!(network(), Conditions::NONE);

        preferences.set(NETWORK, Some(2.0));
        preferences.save();

        assert_eq!(network(), Conditions::POOR);

        fs::write(
            scratch.path(FILE),
            "laurus = \"preferences\"\nversion = 1\nnetwork = \"splendid\"\n",
        )
        .expect("a file");

        assert_eq!(network(), Conditions::NONE);
    }

    #[test]
    fn outages_chosen_are_kept_and_go_with_whichever_kind_is_chosen() {
        let scratch = Scratch::new("outages");
        let network = || Preferences::of_this_person(scratch.folder()).network();
        let mut preferences = Preferences::within(scratch.folder()).expect("nothing yet");

        preferences.set(OUTAGE_EVERY, Some(2.0));
        preferences.save();

        assert_eq!(network(), Conditions::NONE);

        preferences.set(NETWORK, Some(2.0));
        preferences.set(OUTAGE_LASTS, Some(2.0));
        preferences.save();

        let chosen = Conditions {
            outages: Outages {
                each_lasts: Duration::from_secs(1),
                every: Duration::from_secs(120),
            },
            ..Conditions::POOR
        };

        assert_eq!(network(), chosen);
        assert!(chosen.outages.are_possible());
    }

    #[test]
    fn what_makes_no_sense_is_left_alone_and_what_is_not_known_is_kept() {
        let scratch = Scratch::new("kept");
        let path = scratch.path(FILE);

        fs::create_dir_all(scratch.folder()).expect("a folder");
        fs::write(
            &path,
            "laurus = \"preferences\"\nversion = 1\n\n[volumes]\nwhole = 4\ndrums = 0.5\nmusic = \"loud\"\n\n[seen]\nhints = true\n",
        )
        .expect("a file");

        let mut preferences = Preferences::within(scratch.folder()).expect("preferences");

        let mut volumes = preferences.volumes();

        assert_eq!(volumes, Volumes::default());
        assert!(!volumes.set("drums", 0.5) && !volumes.set("music", f32::NAN));
        assert!(volumes.set("whole", 0.5));

        preferences.follow(volumes, Duration::ZERO);
        preferences.save();

        let text = fs::read_to_string(&path).expect("a file");

        assert!(
            text.contains("hints = true") && text.contains("whole = 0.5"),
            "{text}"
        );

        fs::write(&path, "volumes = [").expect("a file");

        assert!(matches!(
            Preferences::within(scratch.folder()),
            Err(Error::Preferences { .. })
        ));

        let mut untold = Preferences::of_this_person(scratch.folder());

        untold.follow(volumes, Duration::ZERO);
        untold.save();

        assert_eq!(
            fs::read_to_string(&path).ok().as_deref(),
            Some("volumes = [")
        );
    }
}

#[cfg(test)]
mod settings_tests {
    use std::path::Path;

    use laurus_platform::ScreenNamed;

    use super::Preferences;
    use crate::settings::{
        FULL, INVERT, LATENCY, MOTION_UPWARD_SPEED, ON_SCREEN, QUALITY, RATE, SPEED,
        STICK_UPWARD_SPEED, TEARS, UPWARD_SPEED, WORDS, motion_as_asked, mouse_as_asked,
        stick_as_asked,
    };

    #[test]
    fn a_screen_chosen_is_kept_by_what_tells_it_again_until_it_is_given_up() {
        let path = Path::new("preferences.toml");
        let dell = ScreenNamed::said("Dell", "U2720Q", "DP-1");

        let mut preferences = Preferences::understood(
            "laurus = \"preferences\"\nversion = 1\nfills_the_screen = true",
            path,
        )
        .expect("old preferences");

        assert_eq!(preferences.screen(), None);

        preferences.prefers_the_screen(Some(dell.clone()));

        let written = preferences.written();
        let mut again = Preferences::understood(&written, path).expect("written preferences");

        assert!(written.contains("[screen]"), "{written}");
        assert_eq!(again.screen(), Some(&dell));
        assert_eq!(again.fills_the_screen(), Some(true));

        again.set(ON_SCREEN, None);

        assert_eq!(again.screen(), None);
        assert!(!again.written().contains("screen]"));

        again.prefers_the_screen(Some(dell));
        again.prefers_the_screen(None);

        assert!(!again.written().contains("screen]"));
    }

    #[test]
    fn a_screen_written_that_nothing_tells_again_is_none_chosen() {
        let path = Path::new("preferences.toml");

        for written in [
            "screen = 2",
            "[screen]",
            "[screen]\nmake = \"unknown\"\nmodel = 4",
        ] {
            let text = format!("laurus = \"preferences\"\nversion = 1\n{written}");
            let preferences = Preferences::understood(&text, path).expect("preferences");

            assert_eq!(preferences.screen(), None, "{written}");
        }
    }

    #[test]
    fn looking_as_set_before_is_as_fast_up_as_across_until_a_share_says_so_for_one_device() {
        let text = "laurus = \"preferences\"\nversion = 1\nsensitivity = 2.0\nstick_sensitivity = 1.5\ninvert_stick_y = true\nmotion_sensitivity = 0.5\ninvert_motion_x = true";
        let mut preferences =
            Preferences::understood(text, Path::new("preferences.toml")).expect("old preferences");
        let asked = |preferences: &Preferences| {
            let value = |setting| preferences.value(setting);

            [
                mouse_as_asked(value),
                stick_as_asked(value),
                motion_as_asked(value),
            ]
        };

        assert_eq!(asked(&preferences), [[2.0, 2.0], [1.5, -1.5], [-0.5, 0.5]]);

        preferences.set(UPWARD_SPEED, Some(0.5));

        assert_eq!(asked(&preferences), [[2.0, 1.0], [1.5, -1.5], [-0.5, 0.5]]);

        preferences.set(STICK_UPWARD_SPEED, Some(2.0));

        assert_eq!(asked(&preferences), [[2.0, 1.0], [1.5, -3.0], [-0.5, 0.5]]);

        preferences.set(MOTION_UPWARD_SPEED, Some(0.5));

        assert_eq!(asked(&preferences), [[2.0, 1.0], [1.5, -3.0], [-0.5, 0.25]]);
        assert_eq!(preferences.value(SPEED), 2.0);
    }

    #[test]
    fn old_preferences_and_unrelated_tables_survive_settings_changes() {
        let path = Path::new("preferences.toml");
        let text = "laurus = \"preferences\"\nversion = 1\nframes_a_second = 90\nfills_the_screen = true\n[volumes]\nmusic = 0.25\n[other]\nkey = 1";

        let mut preferences = Preferences::understood(text, path).expect("old preferences");

        assert_eq!(preferences.value(FULL), 1.0);
        assert_eq!(preferences.value(RATE), 90.0);
        assert_eq!(preferences.value(TEARS), 0.0);
        assert_eq!(preferences.value(WORDS), 0.0);
        assert_eq!(preferences.said(LATENCY), None);
        assert_eq!(preferences.value(LATENCY), 1.0);

        preferences.set(QUALITY, Some(3.0));
        preferences.set(SPEED, Some(1.25));
        preferences.set(INVERT, Some(1.0));
        preferences.set(TEARS, Some(1.0));
        preferences.set(WORDS, Some(2.0));
        preferences.set(LATENCY, Some(0.0));
        preferences.set(FULL, None);

        let written = preferences.written();
        let again = Preferences::understood(&written, path).expect("written preferences");

        assert!(written.contains("[other]"));
        assert_eq!(again.fills_the_screen(), None);
        assert_eq!(again.frames_a_second(), Some(90.0));
        assert_eq!(again.volumes().of("music"), Some(0.25));
        assert_eq!(again.value(QUALITY), 3.0);
        assert_eq!(again.value(SPEED), 1.25);
        assert_eq!(again.value(INVERT), 1.0);
        assert_eq!(again.value(TEARS), 1.0);
        assert_eq!(again.value(WORDS), 2.0);
        assert_eq!(again.value(LATENCY), 0.0);
        assert!(written.contains("low_latency = false"), "{written}");
    }
}
