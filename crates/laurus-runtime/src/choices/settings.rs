use std::collections::BTreeMap;

use bevy_ecs::{resource::Resource, world::World};
use laurus_input::Player;
use laurus_interface::Speech;
use laurus_render::Model;
use laurus_script::{Call, Gives, Refusal, Refuses, Said, Takes, Verb};

use super::{answers_a_press, nearest};
use crate::{
    game::Bound,
    preferences::{Preferences, Volumes},
    screen::ScreensToFill,
    settings::{KEEPS_TO_THE_KEYBOARD, Kind, MODEL, ON_SCREEN, Page, Setting, VOICE_LANGUAGE},
    speech::engine::EngineWords,
    voices::VoicesOfTheGame,
};

const SWITCH: &str = "switch";
const RANGE: &str = "range";
const CHOICE: &str = "choice";

const TEXTS: Gives = Gives::List(&Gives::Text);
const SETTING: Gives = Gives::Table(&[
    ("id", Gives::Text),
    ("title", Gives::Text),
    ("page", Gives::Text),
    ("page_title", Gives::Text),
    ("sort", Gives::Text),
    ("value", Gives::Anything),
    ("shown", Gives::Text),
    ("choices", Gives::OrNothing(&TEXTS)),
    ("choice_titles", Gives::OrNothing(&TEXTS)),
    ("least", Gives::OrNothing(&Gives::Number)),
    ("most", Gives::OrNothing(&Gives::Number)),
    ("step", Gives::OrNothing(&Gives::Number)),
    ("cannot", Gives::OrNothing(&Gives::Text)),
]);

#[derive(Clone, Debug)]
pub struct AsItStands {
    pub setting: Setting,
    pub value: f32,
    pub offered: Vec<usize>,
    pub cannot: Option<EngineWords>,
    pub mode_model: Option<Model>,
}

#[derive(Clone, Debug, Resource)]
pub struct AsSet {
    pub each: Vec<AsItStands>,
    pub wished: BTreeMap<&'static str, (Setting, f32)>,
    pub(crate) screens: ScreensToFill,
}

impl AsItStands {
    pub fn of(setting: Setting, value: f32) -> Self {
        let offered = match setting.kind {
            Kind::Choice(names) => (0..names.len()).collect(),
            Kind::Screen => ScreensToFill::default().offered().collect(),
            Kind::Toggle | Kind::Range { .. } => Vec::new(),
        };

        Self {
            setting,
            value,
            offered,
            cannot: None,
            mode_model: None,
        }
    }
}

impl AsSet {
    fn of(value: impl Fn(Setting) -> f32) -> Self {
        Self {
            each: Page::ALL
                .into_iter()
                .flat_map(Page::settings)
                .map(|setting| AsItStands::of(setting, value(setting)))
                .collect(),
            wished: BTreeMap::new(),
            screens: ScreensToFill::default(),
        }
    }

    pub(crate) fn has_the_screens(&mut self, screens: ScreensToFill) {
        for one in self.each.iter_mut().filter(|one| one.setting == ON_SCREEN) {
            one.offered = screens.offered().collect();
            one.value = screens.chosen() as f32;
        }

        self.screens = screens;
    }

    pub fn preferred(preferences: &Preferences) -> Self {
        Self::of(|setting| preferences.value(setting))
    }

    fn found(&self, id: &str) -> Result<&AsItStands, Refusal> {
        self.each
            .iter()
            .find(|one| one.setting.key == id)
            .ok_or_else(|| Refusal::NoSuchSetting {
                id: id.to_owned(),
                nearest: nearest(id, self.each.iter().map(|one| one.setting.key.to_owned())),
            })
    }

    pub fn value_of(&self, setting: Setting) -> Option<f32> {
        self.each
            .iter()
            .find(|one| one.setting == setting)
            .map(|one| one.value)
    }

    pub(super) fn set(&mut self, setting: Setting, value: f32) {
        for one in self.each.iter_mut().filter(|one| one.setting == setting) {
            one.value = value;
        }

        self.wished.insert(setting.key, (setting, value));
    }
}

impl Default for AsSet {
    fn default() -> Self {
        Self::of(|setting| setting.default)
    }
}

fn means_something_here(world: &World, all: &AsSet, setting: Setting) -> bool {
    if setting == ON_SCREEN {
        return all.screens.offered().len() > 1;
    }

    if setting == VOICE_LANGUAGE {
        return world
            .get_resource::<VoicesOfTheGame>()
            .is_some_and(|voices| !voices.all().is_empty());
    }

    setting != KEEPS_TO_THE_KEYBOARD || world.resource::<Bound>().0.most_players() > Player::FIRST
}

fn page_of(setting: Setting) -> Page {
    Page::ALL
        .into_iter()
        .find(|page| page.settings().contains(&setting))
        .unwrap_or(Page::Graphics)
}

fn value_now(world: &World, one: &AsItStands) -> f32 {
    world
        .resource::<Volumes>()
        .of(one.setting.key)
        .unwrap_or(one.value)
}

fn shown(speech: &Speech, all: &AsSet, one: &AsItStands, value: f32) -> String {
    if one.setting == ON_SCREEN {
        return all.screens.shown_by(speech, value);
    }

    let shown = one.setting.shown_by(speech, value);

    match one.mode_model {
        Some(model) if one.setting == MODEL && value == MODEL.default => {
            format!("{shown} · {model}")
        }

        _ => shown,
    }
}

fn number(value: f32) -> Said {
    Said::Number(f64::from(value))
}

fn names_of(all: &AsSet, setting: Setting) -> Vec<&str> {
    match setting.kind {
        Kind::Choice(names) => names.to_vec(),
        Kind::Screen => all.screens.written().iter().map(String::as_str).collect(),
        Kind::Toggle | Kind::Range { .. } => Vec::new(),
    }
}

fn described(world: &World, all: &AsSet, one: &AsItStands) -> Said {
    let speech = world.resource::<Speech>();
    let setting = one.setting;
    let value = value_now(world, one);
    let page = page_of(setting);

    let [least, most, step] = match setting.kind {
        Kind::Range {
            least, most, step, ..
        } => [number(least), number(most), number(step)],

        Kind::Toggle | Kind::Choice(_) | Kind::Screen => {
            [Said::Nothing, Said::Nothing, Said::Nothing]
        }
    };
    let (sort, said, choices, titles) = match setting.kind {
        Kind::Toggle => (
            SWITCH,
            Said::Flag(value != 0.0),
            Said::Nothing,
            Said::Nothing,
        ),
        Kind::Range { .. } => (RANGE, number(value), Said::Nothing, Said::Nothing),

        Kind::Choice(_) | Kind::Screen => {
            let names = names_of(all, setting);
            let name = names.get(value as usize).copied().unwrap_or_default();
            let offered = one.offered.iter().filter_map(|&at| names.get(at));
            let titles = one
                .offered
                .iter()
                .map(|&at| Said::Text(shown(speech, all, one, at as f32)));

            (
                CHOICE,
                Said::Text(name.to_owned()),
                Said::List(offered.map(|name| Said::Text((*name).to_owned())).collect()),
                Said::List(titles.collect()),
            )
        }
    };
    let cannot = one
        .cannot
        .map_or(Said::Nothing, |why| Said::Text(why.said_by(speech)));

    Said::Table(
        [
            ("id", Said::Text(setting.key.to_owned())),
            ("title", Said::Text(setting.title_by(speech))),
            ("page", Said::Text(page.title().to_lowercase())),
            ("page_title", Said::Text(page.title_by(speech))),
            ("sort", Said::Text(sort.to_owned())),
            ("value", said),
            ("shown", Said::Text(shown(speech, all, one, value))),
            ("choices", choices),
            ("choice_titles", titles),
            ("least", least),
            ("most", most),
            ("step", step),
            ("cannot", cannot),
        ]
        .into_iter()
        .map(|(name, said)| (name.to_owned(), said))
        .collect(),
    )
}

fn settings(world: &mut World, _: &Call<'_>) -> Result<Said, Refusal> {
    let all = world.resource::<AsSet>();

    Ok(Said::List(
        all.each
            .iter()
            .filter(|one| means_something_here(world, all, one.setting))
            .map(|one| described(world, all, one))
            .collect(),
    ))
}

fn setting(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    let all = world.resource::<AsSet>();

    Ok(described(world, all, all.found(call.text(0)?)?))
}

fn chosen(world: &World, all: &AsSet, one: &AsItStands, call: &Call<'_>) -> Result<f32, Refusal> {
    let of = |takes| call.refusal(1, takes);

    match one.setting.kind {
        Kind::Toggle => call.flag(1).map(|on| f32::from(u8::from(on))),

        Kind::Range { least, most, .. } => {
            let value = call.number(1)?;

            if !value.is_finite() {
                return Err(of(Takes::Number));
            }

            Ok((value as f32).clamp(least, most))
        }

        Kind::Choice(_) | Kind::Screen => {
            let names = names_of(all, one.setting);
            let written = call.text(1)?;
            let offered = || {
                one.offered
                    .iter()
                    .filter_map(|&at| Some((at, *names.get(at)?)))
            };

            offered()
                .find(|(_, name)| *name == written)
                .map(|(at, _)| at as f32)
                .ok_or_else(|| Refusal::NoSuchChoice {
                    setting: one.setting.key.to_owned(),
                    value: written.to_owned(),
                    nearest: nearest(written, offered().map(|(_, name)| name.to_owned())),
                })
        }
    }
    .and_then(|value| {
        if one.cannot.is_some() || !means_something_here(world, all, one.setting) {
            Err(Refusal::CannotBeSet {
                setting: one.setting.key.to_owned(),
            })
        } else {
            Ok(value)
        }
    })
}

fn set_setting(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    answers_a_press(world)?;

    let all = world.resource::<AsSet>();
    let one = all.found(call.text(0)?)?;

    let value = chosen(world, all, one, call)?;
    let setting = one.setting;

    if world.resource_mut::<Volumes>().set(setting.key, value) {
        return Ok(Said::Nothing);
    }

    world.resource_mut::<AsSet>().set(setting, value);

    Ok(Said::Nothing)
}

pub const VERBS: &[Verb] = &[
    Verb {
        name: "settings",
        takes: &[],
        gives: Gives::List(&SETTING),
        refuses: &[],
        says: "Every setting of the person at this screen that means something here: its id, title, page, sort (switch, range or choice), value, the words the engine's settings show for it, the choices and their words or the least, most and step, and, where the card or build cannot have it changed, why.",
        example: "for one in settings() {\n    print(`${one.title}: ${one.shown}`);\n}",
        does: settings,
    },
    Verb {
        name: "setting",
        takes: &[("id", Takes::Text)],
        gives: SETTING,
        refuses: &[Refuses::NoSuchSetting],
        says: "One setting by its id, as settings() gives it.",
        example: "let words = setting(\"subtitles\");\n\nif words.value {\n    print(words.title);\n}",
        does: setting,
    },
    Verb {
        name: "set_setting",
        takes: &[("id", Takes::Text), ("value", Takes::Anything)],
        gives: Gives::Nothing,
        refuses: &[
            Refuses::NothingWasPressed,
            Refuses::NoSuchSetting,
            Refuses::NoSuchChoice,
            Refuses::CannotBeSet,
        ],
        says: "Sets a setting of the person at this screen as the engine's settings do, a range held within its least and most; only in answer to a press of theirs, which the last second counts as.",
        example: "if pressed(\"mute\") {\n    set_setting(\"subtitles\", !setting(\"subtitles\").value);\n}",
        does: set_setting,
    },
];
