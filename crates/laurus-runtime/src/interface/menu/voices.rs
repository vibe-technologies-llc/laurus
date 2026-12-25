use std::collections::BTreeMap;

use bevy_ecs::entity::Entity;
use laurus_audio::MicrophoneStands;
use laurus_interface::{Given, Number, Slider, Speech, Words};

use super::{
    BLUE, Does, INK, LONGEST_LIST_OF_KEYS, Layout, SECONDARY, SELECTED, TYPE, WARNING, WINDOW,
    limited,
};
use crate::{
    settings::{Kind, LOUD_OF_ANOTHER, OF_THE_MICROPHONE, SILENCES_EVERYONE},
    speech::engine::EngineWords,
    stage::{Stage, TalkShown},
    talkover::talking::Trouble,
};

pub(super) const TITLE: EngineWords = EngineWords::by("engine.talking.title");
pub(super) const HELP: EngineWords = EngineWords::by("engine.help.voices");
const WHICH: EngineWords = EngineWords::by("engine.talking.which");
const ANY: EngineWords = EngineWords::by("engine.talking.any");
const HEAR_YOURSELF: EngineWords = EngineWords::by("engine.talking.hear-yourself");
const STOP: EngineWords = EngineWords::by("engine.talking.stop");
const WHO_PLAYS: EngineWords = EngineWords::by("engine.talking.who-plays");
const NOBODY_ELSE: EngineWords = EngineWords::by("engine.talking.nobody-else");
const PLAYER: EngineWords = EngineWords::by("engine.talking.player");
const SILENCED: EngineWords = EngineWords::by("engine.talking.silenced");
const HEARD: EngineWords = EngineWords::by("engine.talking.heard");
const NO_SERVER: EngineWords = EngineWords::by("engine.talking.no-server");
const NONE_IS_THERE: EngineWords = EngineWords::by("engine.talking.none-is-there");
const IS_NOT_THERE: EngineWords = EngineWords::by("engine.talking.is-not-there");
const IS_REFUSED: EngineWords = EngineWords::by("engine.talking.is-refused");
const IS_GONE: EngineWords = EngineWords::by("engine.talking.is-gone");
const CANNOT_BE_PACKED: EngineWords = EngineWords::by("engine.talking.cannot-be-packed");
const WIDE_OF_A_NAME: f32 = 355.0;
const WIDE_OF_A_SHARE: f32 = 130.0;
const WIDE_OF_A_SWITCH: f32 = 220.0;

const fn why(trouble: Trouble) -> Option<EngineWords> {
    match trouble {
        Trouble::CannotBePacked => Some(CANNOT_BE_PACKED),

        Trouble::Microphone(stands) => match stands {
            MicrophoneStands::IsOpening | MicrophoneStands::IsOpen => None,
            MicrophoneStands::NoServer => Some(NO_SERVER),
            MicrophoneStands::NoneIsThere => Some(NONE_IS_THERE),
            MicrophoneStands::IsNotThere => Some(IS_NOT_THERE),
            MicrophoneStands::IsRefused => Some(IS_REFUSED),
            MicrophoneStands::IsGone => Some(IS_GONE),
        },
    }
}

fn player_named(number: u8, speech: &Speech) -> String {
    let number = Number {
        is: number.into(),
        decimals: Some(0),
    };
    let given: BTreeMap<String, Given> = [("number".to_owned(), Given::Number(number))].into();

    PLAYER.said_with(speech, &given)
}

impl Layout {
    pub(super) fn voices(&mut self, list: Entity, shown: &TalkShown, stage: &Stage) {
        let speech = self.speech.clone();

        if let Some(why) = shown.trouble.and_then(why) {
            let why = self.said_in_full(list, &why.said_by(&speech), WARNING);

            self.speaks_up(why);
        }

        for setting in OF_THE_MICROPHONE {
            self.setting(list, setting, stage);
        }

        self.which_microphone(list, shown, &speech);

        if shown.is_allowed {
            let row = self.raised_row(list);
            let says = if shown.is_tried { STOP } else { HEAR_YOURSELF };

            self.button(row, &says.said_by(&speech), None, Does::HearOneself);
        }

        let row = self.row(list, 46.0);

        self.text(row, &WHO_PLAYS.said_by(&speech), 22.0, BLUE, None);
        self.setting(list, SILENCES_EVERYONE, stage);

        if shown.others.is_empty() {
            self.said_in_full(list, &NOBODY_ELSE.said_by(&speech), SECONDARY);
        }

        for index in 0..shown.others.len() {
            self.another(list, shown, index, &speech);
        }
    }

    fn which_microphone(&mut self, list: Entity, shown: &TalkShown, speech: &Speech) {
        let row = self.raised_row(list);
        let title = WHICH.said_by(speech);

        let named = shown.microphone.as_ref().map_or_else(
            || ANY.said_by(speech),
            |named| {
                shown
                    .there
                    .iter()
                    .find(|one| one.name == *named)
                    .map_or(named, |one| &one.said)
                    .clone()
            },
        );

        self.text(row, &title, TYPE, INK, Some(WIDE_OF_A_NAME));

        let button = self.button(
            row,
            &limited(&named, LONGEST_LIST_OF_KEYS),
            None,
            Does::NextMicrophone,
        );

        self.calls(button, &title);
        self.highlight(button, SELECTED, INK);
    }

    fn another(&mut self, list: Entity, shown: &TalkShown, index: usize, speech: &Speech) {
        let one = &shown.others[index];
        let row = self.raised_row(list);
        let named = player_named(one.player.number(), speech);

        self.text(row, &named, TYPE, INK, Some(WIDE_OF_A_NAME));

        if let Kind::Range {
            least, most, step, ..
        } = LOUD_OF_ANOTHER.kind
        {
            let slider = self.button(row, "", None, Does::SetLoudOf(index));

            self.calls(slider, &named);
            self.world
                .entity_mut(slider)
                .remove::<Words>()
                .insert(Slider {
                    at: one.how.loud,
                    least,
                    most,
                    step,
                    colour: BLUE,
                    ground: WINDOW,
                    ..Slider::default()
                });

            let share = self.text(
                row,
                &LOUD_OF_ANOTHER.shown_by(speech, one.how.loud),
                TYPE,
                BLUE,
                Some(WIDE_OF_A_SHARE),
            );

            self.shown_of.insert(slider, share);
        }

        let says = if one.how.is_silenced { SILENCED } else { HEARD };
        let switch = self.button(
            row,
            &says.said_by(speech),
            Some(WIDE_OF_A_SWITCH),
            Does::Silence(index),
        );

        self.calls(switch, &format!("{named}, {}", SILENCED.said_by(speech)));

        if one.how.is_silenced {
            self.highlight(switch, SELECTED, WARNING);
        }
    }
}
