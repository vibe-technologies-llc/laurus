use std::{
    io,
    net::SocketAddr,
    path::{Path, PathBuf},
    time::Duration,
};

use bevy_ecs::resource::Resource;
use laurus_asset::write_whole;
use laurus_net::Conditions;
use laurus_render::Model;
use laurus_scene::{Step, headed, undated};
use toml::{Table, Value};

use crate::{
    error::{Error, Result},
    settings::{self, FULL, MODEL, NetworkChosen, RATE, Setting, UPSCALER},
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
    unsaved_for: Option<Duration>,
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

        Ok(Self {
            kept_at: Some(path.to_owned()),
            volumes,
            besides,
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
        if let Some(value) = value {
            setting.store(&mut self.besides, value);
        } else {
            self.besides.remove(setting.key);
        }

        self.unsaved_for = Some(Duration::ZERO);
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
    use std::{env, fs, path::PathBuf, process, time::Duration};

    use laurus_net::{Conditions, Outages};

    use super::{FILE, Preferences, Volumes};
    use crate::{
        error::Error,
        settings::{NETWORK, OUTAGE_EVERY, OUTAGE_LASTS},
    };

    struct Scratch(PathBuf);

    impl Scratch {
        fn new(named: &str) -> Self {
            Self(env::temp_dir().join(format!("laurus-preferences-{named}-{}", process::id())))
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).ok();
        }
    }

    #[test]
    fn oversized_preferences_are_neither_loaded_nor_replaced() {
        let scratch = Scratch::new("oversized");
        let path = scratch.0.join(FILE);
        let text = " ".repeat(crate::settings::MOST_BYTES as usize + 1);

        fs::create_dir_all(&scratch.0).expect("a folder");
        fs::write(&path, &text).expect("a large file");

        assert!(matches!(
            Preferences::within(&scratch.0),
            Err(Error::ReadingPreferences { .. })
        ));

        let mut preferences = Preferences::of_this_person(&scratch.0);

        preferences.prefers_the_screen_filled(true);
        preferences.save();

        assert_eq!(fs::metadata(path).expect("a file").len(), text.len() as u64);
    }

    #[test]
    fn a_volume_is_remembered_a_second_after_it_was_last_moved() {
        let scratch = Scratch::new("moved");
        let a_moment = Duration::from_millis(400);

        let mut preferences = Preferences::within(&scratch.0).expect("nothing yet");

        let mut volumes = preferences.volumes();

        assert!(volumes.set("music", 0.25));

        preferences.follow(volumes, a_moment);
        preferences.follow(volumes, a_moment);
        preferences.follow(volumes, a_moment);

        assert!(!scratch.0.join(FILE).exists());

        preferences.follow(volumes, a_moment);

        let again = Preferences::within(&scratch.0).expect("preferences");

        assert_eq!(again.volumes(), volumes);
        assert!((again.volumes().share("music") - 0.0625).abs() < 1e-6);
        assert!((again.volumes().share("effects") - 1.0).abs() < 1e-6);
    }

    #[test]
    fn a_rendezvous_is_none_until_one_is_written_as_an_address_and_a_port() {
        let scratch = Scratch::new("rendezvous");
        let path = scratch.0.join(FILE);

        fs::create_dir_all(&scratch.0).expect("a folder");

        assert_eq!(Preferences::of_this_person(&scratch.0).rendezvous(), None);

        for written in ["rendezvous = \"somewhere\"", "rendezvous = 7337"] {
            fs::write(
                &path,
                format!("laurus = \"preferences\"\nversion = 1\n{written}\n"),
            )
            .expect("a file");

            assert_eq!(Preferences::of_this_person(&scratch.0).rendezvous(), None);
        }

        fs::write(
            &path,
            "laurus = \"preferences\"\nversion = 1\nrendezvous = \"192.0.2.9:7000\"\n",
        )
        .expect("a file");

        assert_eq!(
            Preferences::of_this_person(&scratch.0).rendezvous(),
            Some("192.0.2.9:7000".parse().expect("an address"))
        );
    }

    #[test]
    fn a_network_is_as_it_is_until_a_kind_there_is_is_chosen() {
        let scratch = Scratch::new("network");
        let network = || Preferences::of_this_person(&scratch.0).network();
        let mut preferences = Preferences::within(&scratch.0).expect("nothing yet");

        assert_eq!(network(), Conditions::NONE);

        preferences.set(NETWORK, Some(2.0));
        preferences.save();

        assert_eq!(network(), Conditions::POOR);

        fs::write(
            scratch.0.join(FILE),
            "laurus = \"preferences\"\nversion = 1\nnetwork = \"splendid\"\n",
        )
        .expect("a file");

        assert_eq!(network(), Conditions::NONE);
    }

    #[test]
    fn outages_chosen_are_kept_and_go_with_whichever_kind_is_chosen() {
        let scratch = Scratch::new("outages");
        let network = || Preferences::of_this_person(&scratch.0).network();
        let mut preferences = Preferences::within(&scratch.0).expect("nothing yet");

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
        let path = scratch.0.join(FILE);

        fs::create_dir_all(&scratch.0).expect("a folder");
        fs::write(
            &path,
            "laurus = \"preferences\"\nversion = 1\n\n[volumes]\nwhole = 4\ndrums = 0.5\nmusic = \"loud\"\n\n[seen]\nhints = true\n",
        )
        .expect("a file");

        let mut preferences = Preferences::within(&scratch.0).expect("preferences");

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
            Preferences::within(&scratch.0),
            Err(Error::Preferences { .. })
        ));

        let mut untold = Preferences::of_this_person(&scratch.0);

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

    use super::Preferences;
    use crate::settings::{FULL, INVERT, LATENCY, QUALITY, RATE, SPEED, TEARS, WORDS};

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
