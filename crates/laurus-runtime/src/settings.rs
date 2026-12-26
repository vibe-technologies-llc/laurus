use std::{
    fs,
    io::{self, Read},
    path::Path,
    time::Duration,
};

use laurus_audio::HeardThrough;
use laurus_color::Dichromacy;
use laurus_input::{Acts, Binding, DEAD_ZONE, NamedPad, Picking, Source, WIDEST_DEAD_ZONE};
use laurus_interface::{MadeUp, Sees, Speech};
use laurus_net::{Conditions, Outages};
use laurus_platform::{Event, Key, PadButton, PadModel};
use laurus_render::{Effort, Model, Traced};
use laurus_scene::Project;
use toml::{Table, Value};

use crate::{
    interface::Pointing,
    preferences::{Volumes, WHOLE},
    screen::ScreensToFill,
    speech::engine::{EngineWords, in_english, said_by_the_name},
    upscaling::UpscaledBy,
};

pub const MOST_BYTES: u64 = 1 << 20;

pub fn read(path: &Path) -> io::Result<String> {
    let found = fs::metadata(path)?;

    if !found.is_file() || found.len() > MOST_BYTES {
        return Err(io::ErrorKind::FileTooLarge.into());
    }

    let mut text = String::new();

    fs::File::open(path)?
        .take(MOST_BYTES + 1)
        .read_to_string(&mut text)?;

    if text.len() as u64 > MOST_BYTES {
        return Err(io::ErrorKind::FileTooLarge.into());
    }

    Ok(text)
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum Page {
    Graphics,
    Audio,
    Controls,
    Accessibility,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Toggle,
    Range {
        least: f32,
        most: f32,
        step: f32,
        unit: &'static str,
    },
    Choice(&'static [&'static str]),
    Screen,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Setting {
    pub key: &'static str,
    pub label: &'static str,
    pub kind: Kind,
    pub default: f32,
}

#[derive(Clone, Debug)]
pub enum Change {
    Set(Setting, f32),
    Reset(Page),
    Bind(Binding, Option<Vec<Source>>),
    PressOnce(Binding, bool),
    Wire(PadModel, Option<NamedPad>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Listening {
    pub binding: Binding,
    slot: usize,
    picking: Picking,
}

const BY_THE_MODE: &str = "By the mode";
const TRACING: [u32; 4] = [100, 67, 59, 50];
const LARGER: [u32; 5] = [100, 125, 150, 175, 200];
const ON: EngineWords = EngineWords::by("engine.on");
const OFF: EngineWords = EngineWords::by("engine.off");
const AUTOMATIC: &str = "automatic";
const LIKE_THE_WORDS: &str = "Like the words";
const LANGUAGES: [&str; 30] = [
    AUTOMATIC, "en", "fr", "de", "es", "it", "pt", "nl", "pl", "cs", "sv", "da", "nb", "fi", "hu",
    "ro", "el", "tr", "ru", "uk", "ar", "he", "fa", "hi", "th", "vi", "id", "ja", "ko", "zh",
];
const NAMES_OF_LANGUAGES: [&str; 30] = [
    "Automatic",
    "English",
    "French",
    "German",
    "Spanish",
    "Italian",
    "Portuguese",
    "Dutch",
    "Polish",
    "Czech",
    "Swedish",
    "Danish",
    "Norwegian",
    "Finnish",
    "Hungarian",
    "Romanian",
    "Greek",
    "Turkish",
    "Russian",
    "Ukrainian",
    "Arabic",
    "Hebrew",
    "Persian",
    "Hindi",
    "Thai",
    "Vietnamese",
    "Indonesian",
    "Japanese",
    "Korean",
    "Chinese",
];
const SAID_OF_THE_SYSTEM: [&str; 4] = ["LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"];
const ALSO_CALLED: [(&str, &str); 3] = [("no", "nb"), ("nn", "nb"), ("iw", "he")];
const DISPLAY: &str = "display";
const BEFORE_THE_FIRST_RATE: f32 = *Project::FRAMES_A_SECOND.start() - 1.0;

pub const UPSCALER: Setting = Setting {
    key: "upscaler",
    label: "Upscaler",
    kind: Kind::Choice(&[
        UpscaledBy::Dlss.name(),
        UpscaledBy::Fsr.name(),
        UpscaledBy::Xess.name(),
        UpscaledBy::Laurus.name(),
    ]),
    default: 0.0,
};

pub const MODEL: Setting = Setting {
    key: "dlss_model",
    label: "DLSS model",
    kind: Kind::Choice(&[
        BY_THE_MODE,
        Model::K.letter(),
        Model::L.letter(),
        Model::M.letter(),
    ]),
    default: 0.0,
};
pub const GENERATED: Setting = Setting::toggle("frame_generation", "Frame generation", false);
pub const QUALITY: Setting = Setting {
    key: "quality",
    label: "Tracing quality",
    kind: Kind::Choice(&["Native AA", "Quality", "Balanced", "Performance"]),
    default: 0.0,
};
pub const RATE: Setting = Setting {
    key: "frames_a_second",
    label: "Frame rate limit",
    kind: Kind::Range {
        least: BEFORE_THE_FIRST_RATE,
        most: *Project::FRAMES_A_SECOND.end(),
        step: 1.0,
        unit: " fps",
    },
    default: BEFORE_THE_FIRST_RATE,
};
pub const FULL: Setting = Setting::toggle("fills_the_screen", "Fullscreen", false);
pub const ON_SCREEN: Setting = Setting {
    key: "screen",
    label: "Screen to fill",
    kind: Kind::Screen,
    default: 0.0,
};
pub const TEARS: Setting = Setting::toggle("tears", "Allow tearing", false);
pub const LATENCY: Setting = Setting::toggle("low_latency", "Low latency", true);
pub const WORDS: Setting = Setting {
    key: "larger_words",
    label: "Larger words",
    kind: Kind::Choice(&["Off", "125%", "150%", "175%", "200%"]),
    default: 0.0,
};
pub const SUBTITLES: Setting = Setting::toggle("subtitles", "Subtitles", true);
pub const SUBTITLE_SIZE: Setting = Setting {
    key: "subtitle_size",
    label: "Subtitle size",
    kind: Kind::Choice(&["100%", "125%", "150%", "175%", "200%"]),
    default: 0.0,
};
pub const HELPED_TO_SEE: Setting = Setting {
    key: "colour_correction",
    label: "Colour correction",
    kind: Kind::Choice(&["Off", "Protanopia", "Deuteranopia", "Tritanopia"]),
    default: 0.0,
};
pub const HELPED_BY: Setting = Setting {
    default: 0.5,
    ..Setting::volume("correction_strength", "Correction strength")
};
pub const CALM: Setting = Setting::toggle("less_motion", "Less motion", false);
pub const DEPTH_OF_FIELD: Setting = Setting::toggle("depth_of_field", "Depth of field", true);
pub const MOTION_BLUR: Setting = Setting {
    key: "motion_blur",
    label: "Motion blur",
    kind: Kind::Choice(&["Off", "On", "When turning too"]),
    default: 1.0,
};
pub const BACKED: Setting = Setting::toggle("backed_words", "Backing behind words", false);
pub const LANGUAGE: Setting = Setting {
    key: "language",
    label: "Language",
    kind: Kind::Choice(&LANGUAGES),
    default: 0.0,
};
pub const VOICE_LANGUAGE: Setting = Setting {
    key: "voice_language",
    label: "Voice language",
    kind: Kind::Choice(&LANGUAGES),
    default: 0.0,
};
pub const HEARD_THROUGH: Setting = Setting {
    key: "heard_through",
    label: "Heard through",
    kind: Kind::Choice(&["Automatic", "Headphones", "Speakers"]),
    default: 0.0,
};
pub const SPEED: Setting = Setting {
    key: "sensitivity",
    label: "Mouse sensitivity",
    kind: Kind::Range {
        least: 0.1,
        most: 4.0,
        step: 0.05,
        unit: "×",
    },
    default: 1.0,
};
pub const UPWARD_SPEED: Setting =
    Setting::share_of_a_speed("sensitivity_upward", "Mouse up and down");
pub const INVERT: Setting = Setting::toggle("invert_y", "Invert mouse Y", false);
pub const STICK_SPEED: Setting = Setting {
    key: "stick_sensitivity",
    label: "Stick sensitivity",
    ..SPEED
};
pub const STICK_UPWARD_SPEED: Setting =
    Setting::share_of_a_speed("stick_sensitivity_upward", "Stick up and down");
pub const INVERT_STICK: Setting = Setting::toggle("invert_stick_y", "Invert stick Y", false);
pub const STICK_REST: Setting = Setting {
    key: "stick_dead_zone",
    label: "Stick dead zone",
    kind: Kind::Range {
        least: 0.0,
        most: WIDEST_DEAD_ZONE,
        step: 0.01,
        unit: "%",
    },
    default: DEAD_ZONE,
};
pub const MOTION_AIM: Setting = Setting {
    key: "motion_aim",
    label: "Aim by moving the pad",
    kind: Kind::Choice(&["Off", "Always", "While held", "While not held"]),
    default: 0.0,
};
pub const MOTION_SPEED: Setting = Setting {
    key: "motion_sensitivity",
    label: "Motion sensitivity",
    ..SPEED
};
pub const MOTION_UPWARD_SPEED: Setting =
    Setting::share_of_a_speed("motion_sensitivity_upward", "Motion up and down");
pub const INVERT_MOTION_X: Setting = Setting::toggle("invert_motion_x", "Invert motion X", false);
pub const INVERT_MOTION_Y: Setting = Setting::toggle("invert_motion_y", "Invert motion Y", false);
pub const RUMBLE: Setting = Setting::volume("rumble", "Pad rumble");
pub const CROUCH: Setting = Setting {
    key: "crouch",
    label: "Crouch",
    kind: Kind::Choice(&["Hold", "Press once"]),
    default: 0.0,
};
pub const KEEPS_TO_THE_KEYBOARD: Setting = Setting::toggle(
    "first_keeps_to_the_keyboard",
    "Player 1 keeps to the keyboard",
    false,
);
pub const NETWORK: Setting = Setting {
    key: "network",
    label: "Network",
    kind: Kind::Choice(&[
        Conditions::KINDS[0].0,
        Conditions::KINDS[1].0,
        Conditions::KINDS[2].0,
        Conditions::KINDS[3].0,
    ]),
    default: 0.0,
};
pub const OUTAGE_LASTS: Setting = Setting {
    key: "network_outage",
    label: "Goes dead for",
    kind: Kind::Choice(&["Never", "A quarter of a second", "A second", "Four seconds"]),
    default: 0.0,
};
pub const OUTAGE_EVERY: Setting = Setting {
    key: "network_outage_every",
    label: "Goes dead every",
    kind: Kind::Choice(&["Ten seconds", "Half a minute", "Two minutes"]),
    default: 1.0,
};
pub const OF_THE_NETWORK: [Setting; 3] = [NETWORK, OUTAGE_LASTS, OUTAGE_EVERY];
const OUTAGES_LAST: [Duration; 4] = [
    Duration::ZERO,
    Duration::from_millis(250),
    Duration::from_secs(1),
    Duration::from_secs(4),
];
const OUTAGES_COME_EVERY: [Duration; 3] = [
    Duration::from_secs(10),
    Duration::from_secs(30),
    Duration::from_secs(120),
];
pub const MICROPHONE: Setting = Setting::toggle("microphone", "Microphone", false);
pub const MICROPHONE_SENDS: Setting = Setting {
    key: "microphone_sends",
    label: "Others hear you",
    kind: Kind::Choice(&["While held", "When you speak"]),
    default: 0.0,
};
pub const MICROPHONE_LOUD: Setting = Setting::up_to_twice("microphone_volume", "Your volume");
pub const MICROPHONE_CLOSES: Setting = Setting::toggle(
    "microphone_closes_in_the_background",
    "Close it in the background",
    true,
);
pub const SILENCES_EVERYONE: Setting =
    Setting::toggle("everyone_silenced", "Silence everyone", false);
pub const LOUD_OF_ANOTHER: Setting = Setting::up_to_twice("voice_volume", "Volume");
pub const OF_THE_MICROPHONE: [Setting; 4] = [
    MICROPHONE,
    MICROPHONE_SENDS,
    MICROPHONE_LOUD,
    MICROPHONE_CLOSES,
];
pub const VIEW_MOVES: Setting = Setting::volume("view_moves", "View movement");

impl Page {
    pub const ALL: [Self; 4] = [
        Self::Graphics,
        Self::Audio,
        Self::Controls,
        Self::Accessibility,
    ];

    pub const fn title(self) -> &'static str {
        match self {
            Self::Graphics => "Graphics",
            Self::Audio => "Audio",
            Self::Controls => "Controls",
            Self::Accessibility => "Accessibility",
        }
    }

    pub(crate) fn title_by(self, speech: &Speech) -> String {
        said_by_the_name(speech, "page", self.title()).unwrap_or_else(|| self.title().to_owned())
    }

    pub fn settings(self) -> Vec<Setting> {
        match self {
            Self::Graphics => vec![
                QUALITY,
                UPSCALER,
                MODEL,
                GENERATED,
                RATE,
                FULL,
                ON_SCREEN,
                TEARS,
                LATENCY,
                LANGUAGE,
                VOICE_LANGUAGE,
            ],
            Self::Audio => Volumes::named()
                .map(|name| Setting::volume(name, if name == WHOLE { "Master" } else { name }))
                .chain([HEARD_THROUGH])
                .collect(),
            Self::Controls => vec![
                SPEED,
                UPWARD_SPEED,
                INVERT,
                STICK_SPEED,
                STICK_UPWARD_SPEED,
                INVERT_STICK,
                STICK_REST,
                MOTION_AIM,
                MOTION_SPEED,
                MOTION_UPWARD_SPEED,
                INVERT_MOTION_X,
                INVERT_MOTION_Y,
                RUMBLE,
                CROUCH,
                KEEPS_TO_THE_KEYBOARD,
            ],
            Self::Accessibility => vec![
                WORDS,
                BACKED,
                SUBTITLES,
                SUBTITLE_SIZE,
                HELPED_TO_SEE,
                HELPED_BY,
                DEPTH_OF_FIELD,
                MOTION_BLUR,
                CALM,
                VIEW_MOVES,
            ],
        }
    }
}

impl Setting {
    pub const fn toggle(key: &'static str, label: &'static str, on: bool) -> Self {
        Self {
            key,
            label,
            kind: Kind::Toggle,
            default: if on { 1.0 } else { 0.0 },
        }
    }

    pub const fn volume(key: &'static str, label: &'static str) -> Self {
        Self {
            key,
            label,
            kind: Kind::Range {
                least: 0.0,
                most: 1.0,
                step: 0.01,
                unit: "%",
            },
            default: 1.0,
        }
    }

    pub const fn share_of_a_speed(key: &'static str, label: &'static str) -> Self {
        Self {
            key,
            label,
            kind: Kind::Range {
                least: 0.1,
                most: 2.0,
                step: 0.05,
                unit: "%",
            },
            default: 1.0,
        }
    }

    pub const fn up_to_twice(key: &'static str, label: &'static str) -> Self {
        Self {
            key,
            label,
            kind: Kind::Range {
                least: 0.0,
                most: 2.0,
                step: 0.05,
                unit: "%",
            },
            default: 1.0,
        }
    }

    pub fn title(self) -> String {
        self.title_by(in_english())
    }

    pub(crate) fn title_by(self, speech: &Speech) -> String {
        said_by_the_name(speech, "setting", self.key).unwrap_or_else(|| capitalized(self.label))
    }

    pub fn read(self, table: &Table) -> Option<f32> {
        let written = table.get(self.key)?;

        if self == RATE {
            return if written.as_str() == Some(DISPLAY) {
                Some(RATE.default)
            } else {
                laurus_scene::frames_a_second(written)
            };
        }

        match self.kind {
            Kind::Toggle => Some(f32::from(u8::from(written.as_bool()?))),
            Kind::Choice(names) => Some(
                names
                    .iter()
                    .position(|name| Some(*name) == written.as_str())? as f32,
            ),

            Kind::Range { least, most, .. } => {
                let value = written
                    .as_float()
                    .or_else(|| written.as_integer().map(|v| v as f64))?
                    as f32;

                (least..=most).contains(&value).then_some(value)
            }

            Kind::Screen => None,
        }
    }

    pub fn discard_invalid(self, table: &mut Table) {
        if self.read(table).is_none() {
            table.remove(self.key);
        }
    }

    pub fn value(self, table: &Table) -> f32 {
        self.read(table).unwrap_or(self.default)
    }

    pub fn store(self, table: &mut Table, value: f32) {
        if !value.is_finite() {
            return;
        }

        if self == RATE && value < *Project::FRAMES_A_SECOND.start() {
            table.insert(self.key.to_owned(), Value::from(DISPLAY));

            return;
        }

        let written = match self.kind {
            Kind::Toggle => Value::Boolean(value != 0.0),

            Kind::Choice(names) => {
                let Some(name) = names.get(value as usize) else {
                    return;
                };

                Value::String((*name).to_owned())
            }

            Kind::Range { least, most, .. } => Value::from(value.clamp(least, most)),
            Kind::Screen => return,
        };

        table.insert(self.key.to_owned(), written);
    }

    pub fn shown(self, value: f32) -> String {
        self.shown_by(in_english(), value)
    }

    pub(crate) fn shown_by(self, speech: &Speech, value: f32) -> String {
        let chosen = |named: &str| {
            said_by_the_name(speech, &format!("choice.{}", self.key), named)
                .unwrap_or_else(|| named.to_owned())
        };

        if self == UPSCALER {
            return UpscaledBy::ALL
                .get(value as usize)
                .map_or("", |by| by.title())
                .to_owned();
        }

        if self == NETWORK {
            return Conditions::KINDS
                .get(value as usize)
                .map(|(name, _)| capitalized(name))
                .unwrap_or_default();
        }

        if self == MODEL
            && let Some(model) = model(value)
        {
            return model.to_string();
        }

        if self == RATE && value == RATE.default {
            return chosen(DISPLAY);
        }

        if self == VOICE_LANGUAGE && language(value).is_none() {
            return chosen(LIKE_THE_WORDS);
        }

        if self == VOICE_LANGUAGE {
            return LANGUAGE.shown_by(speech, value);
        }

        if self == LANGUAGE {
            return NAMES_OF_LANGUAGES
                .get(value as usize)
                .map(|named| chosen(named))
                .unwrap_or_default();
        }

        if self == QUALITY
            && let Some(percent) = TRACING.get(value as usize)
            && let Kind::Choice(names) = self.kind
        {
            return format!("{} · {percent}%", chosen(names[value as usize]));
        }

        match self.kind {
            Kind::Toggle => if value == 0.0 { OFF } else { ON }.said_by(speech),
            Kind::Choice(names) => names
                .get(value as usize)
                .map(|named| chosen(named))
                .unwrap_or_default(),
            Kind::Range { unit: "%", .. } => format!("{:.0}%", value * 100.0),
            Kind::Range { unit, step, .. } if step >= 1.0 => format!("{value:.0}{unit}"),
            Kind::Range { unit, .. } => format!("{value:.2}{unit}"),
            Kind::Screen => ScreensToFill::default().shown_by(speech, value),
        }
    }
}

fn titled(speech: &Speech, context: &str, label: &str) -> String {
    let of = format!("action.{context}");

    said_by_the_name(speech, &of, label)
        .or_else(|| said_by_the_name(in_english(), &of, label))
        .unwrap_or_else(|| capitalized(label))
}

pub fn title_in(speech: &Speech, binding: &Binding) -> String {
    titled(speech, binding.context, &binding.label())
}

pub fn title_of(binding: &Binding) -> String {
    title_in(in_english(), binding)
}

pub fn title_of_an_action(context: &str, action: &str) -> String {
    titled(in_english(), context, &action.replace('-', " "))
}

pub fn capitalized(text: &str) -> String {
    let mut letters = text.chars();

    letters.next().map_or_else(String::new, |first| {
        format!("{}{}", first.to_uppercase(), letters.as_str())
    })
}

pub fn effort(quality: f32) -> Effort {
    let percent = TRACING.get(quality as usize).copied().unwrap_or(TRACING[0]);

    Effort {
        traced: Traced::percent_of_each_side(percent),
        ..Effort::LIVE
    }
}

pub fn model(chosen: f32) -> Option<Model> {
    let at = (chosen as usize).checked_sub(1)?;

    Model::ALL.get(at).copied()
}

pub(crate) fn mouse_as_asked(value: impl Fn(Setting) -> f32) -> [f32; 2] {
    let across = value(SPEED);

    [across, across * value(UPWARD_SPEED)]
}

pub(crate) fn stick_as_asked(value: impl Fn(Setting) -> f32) -> [f32; 2] {
    let across = value(STICK_SPEED);
    let upward = across * value(STICK_UPWARD_SPEED);

    if value(INVERT_STICK) == 0.0 {
        [across, upward]
    } else {
        [across, -upward]
    }
}

pub(crate) fn motion_as_asked(value: impl Fn(Setting) -> f32) -> [f32; 2] {
    let speed = value(MOTION_SPEED);
    let along = |inverted: Setting, share: f32| {
        if value(inverted) == 0.0 {
            speed * share
        } else {
            -speed * share
        }
    };

    [
        along(INVERT_MOTION_X, 1.0),
        along(INVERT_MOTION_Y, value(MOTION_UPWARD_SPEED)),
    ]
}

pub fn how_motion_acts(chosen: f32) -> Acts {
    Acts::ALL
        .get(chosen as usize)
        .map_or(Acts::Never, |(_, acts)| *acts)
}

pub fn chosen_to_act(acts: Acts) -> f32 {
    Acts::ALL
        .iter()
        .position(|(_, one)| *one == acts)
        .unwrap_or_default() as f32
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NetworkChosen {
    pub kind: usize,
    pub outage: usize,
    pub every: usize,
}

impl Default for NetworkChosen {
    fn default() -> Self {
        Self::of(|setting| setting.default)
    }
}

impl NetworkChosen {
    pub fn of(value: impl Fn(Setting) -> f32) -> Self {
        Self {
            kind: value(NETWORK) as usize,
            outage: value(OUTAGE_LASTS) as usize,
            every: value(OUTAGE_EVERY) as usize,
        }
    }

    pub const fn settings(self) -> [(Setting, f32); 3] {
        [
            (NETWORK, self.kind as f32),
            (OUTAGE_LASTS, self.outage as f32),
            (OUTAGE_EVERY, self.every as f32),
        ]
    }

    pub fn conditions(self) -> Conditions {
        let kind = Conditions::KINDS
            .get(self.kind)
            .map_or(Conditions::NONE, |(_, conditions)| *conditions);
        let lasts = OUTAGES_LAST.get(self.outage).copied().unwrap_or_default();
        let outages = OUTAGES_COME_EVERY
            .get(self.every)
            .filter(|_| !lasts.is_zero())
            .map_or(Outages::NONE, |&every| Outages {
                each_lasts: lasts,
                every,
            });

        Conditions { outages, ..kind }
    }
}

pub fn times_larger(chosen: f32) -> f32 {
    let percent = LARGER.get(chosen as usize).copied().unwrap_or(LARGER[0]);

    percent as f32 / 100.0
}

pub fn name_of_a_language(code: &str) -> &'static str {
    if let Some(made_up) = MadeUp::named(code) {
        return match made_up {
            MadeUp::LongerAndAccented => "Made up, longer and accented",
            MadeUp::TurnedAround => "Made up, from right to left",
        };
    }

    LANGUAGES
        .iter()
        .position(|known| *known == code)
        .map_or("", |at| NAMES_OF_LANGUAGES[at])
}

pub fn scripts_written_in(language: &str) -> &'static [&'static str] {
    match language {
        "el" => &["greek"],
        "ru" | "uk" => &["cyrillic"],
        "ar" | "fa" => &["arabic"],
        "he" => &["hebrew"],
        "hi" => &["devanagari"],
        "th" => &["thai"],
        "ja" => &["han", "hiragana", "katakana"],
        "ko" => &["hangul"],
        "zh" => &["han"],
        _ => &["latin"],
    }
}

pub fn languages() -> &'static [&'static str] {
    &LANGUAGES[1..]
}

pub fn language(chosen: f32) -> Option<&'static str> {
    LANGUAGES
        .get(chosen as usize)
        .copied()
        .filter(|code| *code != AUTOMATIC)
}

pub fn chosen_as(language: Option<&str>) -> f32 {
    LANGUAGES
        .iter()
        .position(|code| Some(*code) == language)
        .unwrap_or_default() as f32
}

pub fn language_of_the_system(said: impl Fn(&str) -> Option<String>) -> Option<&'static str> {
    let named = SAID_OF_THE_SYSTEM
        .iter()
        .filter_map(|variable| said(variable))
        .find(|value| !value.is_empty())?;

    understood(&named)
}

pub fn understood(named: &str) -> Option<&'static str> {
    let code = named
        .split([':', '_', '-', '.', '@'])
        .next()?
        .to_ascii_lowercase();
    let code = ALSO_CALLED
        .iter()
        .find(|(called, _)| *called == code)
        .map_or(code.as_str(), |(_, meant)| meant);

    languages().iter().copied().find(|known| *known == code)
}

pub fn understood_while_made(named: &str) -> Option<&'static str> {
    MadeUp::named(named)
        .map(MadeUp::language)
        .or_else(|| understood(named))
}

pub fn read_as_asked(value: impl Fn(Setting) -> f32) -> Pointing {
    Pointing {
        words_are_larger_by: times_larger(value(WORDS)),
        moves_less: value(CALM) != 0.0,
        sees: if helped_to_see(value(HELPED_TO_SEE)).is_some() {
            Sees::Otherwise
        } else {
            Sees::AsItIsMade
        },
        ..Pointing::default()
    }
}

pub fn helped_to_see(chosen: f32) -> Option<Dichromacy> {
    let at = (chosen as usize).checked_sub(1)?;

    Dichromacy::ALL.get(at).copied()
}

pub fn heard_through(chosen: f32) -> HeardThrough {
    [
        HeardThrough::WhatTheSinkSays,
        HeardThrough::Headphones,
        HeardThrough::Speakers,
    ]
    .get(chosen as usize)
    .copied()
    .unwrap_or_default()
}

pub fn opens(source: Source) -> bool {
    matches!(
        source,
        Source::Key(Key::F10) | Source::Pad(PadButton::Guide)
    )
}

pub fn gives_up(event: &Event) -> bool {
    Source::struck(event).is_some_and(|source| opens(source) || source == Source::Key(Key::Escape))
}

impl Listening {
    pub fn to(binding: Binding, slot: usize) -> Self {
        Self {
            binding,
            slot,
            picking: Picking::default(),
        }
    }

    pub fn held(&self) -> Option<Source> {
        self.picking.held()
    }

    pub fn heard(&mut self, events: &[Event]) -> Option<Option<Change>> {
        let mut picked = None;

        for event in events {
            if gives_up(event) {
                return Some(None);
            }

            picked = self.picking.hears(event);

            if picked.is_some() {
                break;
            }
        }

        let source = picked?;

        let mut sources = self.binding.sources.clone();

        if self.slot < sources.len() {
            sources.remove(self.slot);
        }

        if !sources.contains(&source) {
            sources.insert(self.slot.min(sources.len()), source);
        }

        Some(Some(Change::Bind(self.binding.clone(), Some(sources))))
    }
}

#[cfg(test)]
mod tests {
    use laurus_audio::HeardThrough;
    use laurus_input::{Context, Controls, Reads};
    use laurus_interface::{MadeUp, is_a_script};
    use laurus_platform::{Button, Event, Key, PadButton, PadId, Press};
    use toml::{Table, Value};

    use super::{
        Change, HEARD_THROUGH, LANGUAGE, Listening, Page, QUALITY, RATE, SPEED, SUBTITLE_SIZE,
        SUBTITLES, WORDS, chosen_as, effort, heard_through, language, language_of_the_system,
        languages, name_of_a_language, scripts_written_in, times_larger, understood,
        understood_while_made,
    };

    #[test]
    fn every_language_is_written_in_scripts_a_project_can_name_a_font_for() {
        for language in languages() {
            let scripts = scripts_written_in(language);

            assert!(!scripts.is_empty(), "{language}");
            assert!(
                scripts.iter().all(|script| is_a_script(script)),
                "{language}: {scripts:?}"
            );
        }
    }

    #[test]
    fn each_setting_round_trips_and_invalid_values_fall_back_to_its_default() {
        let mut table = Table::new();

        let written_as_a_value = Page::ALL
            .into_iter()
            .flat_map(Page::settings)
            .filter(|setting| setting.kind != super::Kind::Screen);

        for setting in written_as_a_value {
            assert_eq!(setting.read(&table), None);

            setting.store(&mut table, setting.default);

            assert_eq!(setting.read(&table), Some(setting.default));
        }

        table.insert(SPEED.key.into(), Value::Float(f64::NAN));
        table.insert(RATE.key.into(), Value::Integer(-1));
        table.insert(QUALITY.key.into(), Value::from("unknown"));

        assert_eq!(SPEED.value(&table), SPEED.default);
        assert_eq!(RATE.value(&table), RATE.default);
        assert_eq!(effort(QUALITY.value(&table)), effort(0.0));

        table.insert(QUALITY.key.into(), Value::from("automatic"));

        assert_eq!(QUALITY.value(&table), 0.0);

        table.insert(QUALITY.key.into(), Value::from("Ultra Performance"));
        QUALITY.discard_invalid(&mut table);

        assert!(!table.contains_key(QUALITY.key));
        assert_eq!(QUALITY.value(&table), 0.0);

        let super::Kind::Choice(choices) = QUALITY.kind else {
            panic!("quality choices")
        };

        assert_eq!(
            choices,
            &["Native AA", "Quality", "Balanced", "Performance"]
        );

        for (index, percent) in [100, 67, 59, 50].into_iter().enumerate() {
            let chosen = effort(index as f32);

            assert_eq!(
                chosen.traced,
                laurus_render::Traced::percent_of_each_side(percent)
            );
            assert_eq!(chosen.turns, laurus_render::Effort::LIVE.turns);
        }
    }

    #[test]
    fn words_are_as_large_as_they_are_made_until_a_person_says() {
        let mut table = Table::new();

        let times = |table: &Table| times_larger(WORDS.value(table));

        assert_eq!(times(&table), 1.0);

        for (written, meant) in [("Off", 1.0), ("125%", 1.25), ("200%", 2.0), ("900%", 1.0)] {
            table.insert(WORDS.key.into(), Value::from(written));

            assert_eq!(times(&table), meant, "{written}");
        }
    }

    #[test]
    fn subtitles_are_shown_as_large_as_they_are_made_in_the_language_of_the_system_until_a_person_says()
     {
        let mut table = Table::new();

        assert_eq!(SUBTITLES.value(&table), 1.0);
        assert_eq!(times_larger(SUBTITLE_SIZE.value(&table)), 1.0);
        assert_eq!(language(LANGUAGE.value(&table)), None);
        assert_eq!(LANGUAGE.shown(LANGUAGE.value(&table)), "Automatic");

        table.insert(SUBTITLES.key.into(), Value::Boolean(false));
        table.insert(SUBTITLE_SIZE.key.into(), Value::from("150%"));
        table.insert(LANGUAGE.key.into(), Value::from("fr"));

        assert_eq!(SUBTITLES.value(&table), 0.0);
        assert_eq!(times_larger(SUBTITLE_SIZE.value(&table)), 1.5);
        assert_eq!(language(LANGUAGE.value(&table)), Some("fr"));
        assert_eq!(LANGUAGE.shown(LANGUAGE.value(&table)), "French");

        table.insert(LANGUAGE.key.into(), Value::from("klingon"));

        assert_eq!(language(LANGUAGE.value(&table)), None);
    }

    #[test]
    fn the_language_of_the_system_is_read_from_its_locale_and_only_where_it_is_known() {
        let of = |pairs: &[(&str, &str)]| {
            let pairs: Vec<(String, String)> = pairs
                .iter()
                .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
                .collect();

            language_of_the_system(|asked| {
                pairs
                    .iter()
                    .find(|(name, _)| name == asked)
                    .map(|(_, value)| value.clone())
            })
        };

        assert_eq!(of(&[]), None);
        assert_eq!(of(&[("LANG", "C.UTF-8")]), None);
        assert_eq!(of(&[("LANG", "POSIX")]), None);
        assert_eq!(of(&[("LANG", "de_AT.UTF-8")]), Some("de"));
        assert_eq!(
            of(&[("LANG", "en_GB.UTF-8"), ("LC_ALL", "fr_FR")]),
            Some("fr")
        );
        assert_eq!(
            of(&[("LANGUAGE", "pt_BR:pt"), ("LANG", "en_US")]),
            Some("pt")
        );
        assert_eq!(of(&[("LANGUAGE", ""), ("LANG", "nn_NO")]), Some("nb"));
        assert_eq!(of(&[("LANG", "../../etc")]), None);
    }

    #[test]
    fn a_made_up_language_is_understood_while_a_game_is_made_and_never_offered_to_a_player() {
        for made_up in MadeUp::ALL {
            let code = made_up.language();

            assert_eq!(understood_while_made(&code.to_lowercase()), Some(code));
            assert_ne!(understood(code), Some(code));
            assert!(!languages().contains(&code));
            assert!(!name_of_a_language(code).is_empty());
            assert_eq!(chosen_as(Some(code)), LANGUAGE.default);
        }

        assert_eq!(understood_while_made("pl_PL"), Some("pl"));
        assert_eq!(understood_while_made("klingon"), None);
    }

    #[test]
    fn what_sound_is_heard_through_is_left_to_the_sink_until_a_person_says() {
        let mut table = Table::new();

        let chosen = |table: &Table| heard_through(HEARD_THROUGH.value(table));

        assert_eq!(chosen(&table), HeardThrough::WhatTheSinkSays);

        for (written, meant) in [
            ("Automatic", HeardThrough::WhatTheSinkSays),
            ("Headphones", HeardThrough::Headphones),
            ("Speakers", HeardThrough::Speakers),
            ("a horn", HeardThrough::WhatTheSinkSays),
        ] {
            table.insert(HEARD_THROUGH.key.into(), Value::from(written));

            assert_eq!(chosen(&table), meant, "{written}");
        }
    }

    #[test]
    fn rebinding_accepts_keys_mouse_and_pad_and_escape_cancels() {
        let mut controls = Controls::default();

        controls.declare(
            "play",
            Context::default().with("jump", Reads::button([Key::Space])),
        );

        let binding = controls.bindings().remove(0);
        let mut capture = Listening::to(binding.clone(), 0);
        let press = Press::Pressed;
        let released = Press::Released;

        for (event, let_go, source) in [
            (
                Event::Key {
                    key: Key::KeyW,
                    press,
                },
                Event::Key {
                    key: Key::KeyW,
                    press: released,
                },
                laurus_input::Source::from(Key::KeyW),
            ),
            (
                Event::PointerButton {
                    button: Button::Middle,
                    press,
                },
                Event::PointerButton {
                    button: Button::Middle,
                    press: released,
                },
                Button::Middle.into(),
            ),
            (
                Event::PadButton {
                    pad: PadId(1),
                    button: PadButton::North,
                    press,
                },
                Event::PadButton {
                    pad: PadId(1),
                    button: PadButton::North,
                    press: released,
                },
                PadButton::North.into(),
            ),
        ] {
            let Some(Some(Change::Bind(_, Some(sources)))) = capture.heard(&[event, let_go]) else {
                panic!("a binding")
            };

            assert_eq!(sources, vec![source]);
        }

        assert!(matches!(
            capture.heard(&[Event::Key {
                key: Key::Escape,
                press
            }]),
            Some(None)
        ));
    }
}
