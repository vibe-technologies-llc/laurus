use std::{collections::BTreeSet, sync::Arc};

use bevy_ecs::world::Mut;
use laurus_audio::MadeUpMicrophones;
use laurus_core::{Asking, Asks, Is, Read, ReadId, Reading};
use laurus_input::Player;
use laurus_interface::Interface;
use laurus_net::Key as NetKey;
use laurus_platform::{Caps, Key, ScreenNamed, Writes};

use super::{Menu, SIZE, Seen, opened};
use crate::{
    game::Bound,
    net::{Net, Role},
    settings::{
        FULL, KEEPS_TO_THE_KEYBOARD, Kind, ON_SCREEN, Page, Setting, VOICE_LANGUAGE, title_in,
    },
};

fn is_a_button(part: &Read) -> bool {
    matches!(
        part.is,
        Is::Button | Is::Tick { .. } | Is::Tab { .. } | Is::Slider(_)
    )
}

fn named<'a>(reading: &'a Reading, name: &str) -> &'a Read {
    reading
        .parts
        .iter()
        .find(|part| part.name == name && is_a_button(part))
        .unwrap_or_else(|| panic!("no {name}"))
}

fn title_of(seen: &Seen, setting: Setting) -> String {
    setting.title_by(&seen.stage.speech_as_asked())
}

#[test]
fn the_voices_are_reached_from_the_settings_and_the_microphone_stays_off_until_it_is_turned_on() {
    let Some((_scratch, gpu, mut seen)) = opened("menu-voices") else {
        return;
    };
    let microphones = MadeUpMicrophones::pitched(130.0);

    seen.stage
        .speaks_through(Some(Arc::new(microphones.clone())));
    seen.stage.game.world.insert_resource(
        Net::of(Role::Hosts { port: 0 }, NetKey::new().expect("a key")).expect("hosting"),
    );
    seen.menu = Menu::new(seen.stage.screen_for_settings(&gpu), &seen.stage);

    let tab = named(&seen.reads(), "Voice chat").id;

    assert!(seen.is_asked(tab, Asks::ChoosesIt));

    assert_eq!(
        named(&seen.reads(), "Microphone").is,
        Is::Tick { is_ticked: false }
    );
    assert!(!seen.stage.is_the_microphone_allowed());

    let switch = named(&seen.reads(), "Microphone").id;

    assert!(seen.is_asked(switch, Asks::ChoosesIt));

    assert!(seen.stage.is_the_microphone_allowed());
    assert_eq!(
        named(&seen.reads(), "Microphone").is,
        Is::Tick { is_ticked: true }
    );

    named(&seen.reads(), "Hear yourself");

    assert_eq!(microphones.open_now(), 0);
}

impl Seen {
    fn reads(&mut self) -> Reading {
        assert!(self.hears(&[]));

        self.menu
            .layout
            .world
            .resource_scope(|world, mut interface: Mut<'_, Interface>| {
                interface.lays_out(world, [SIZE.width, SIZE.height], &|_| None);
            });

        self.menu.reads(&self.stage, "A game".to_owned())
    }

    fn is_asked(&mut self, of: ReadId, what: Asks) -> bool {
        self.menu.is_asked(&mut self.stage, &Asking { of, what })
    }
}

#[test]
fn every_setting_is_told_by_its_name_and_what_it_says_now() {
    let Some((_scratch, _gpu, mut seen)) = opened("told") else {
        return;
    };

    seen.shows(Page::Controls);

    let for_one = seen.reads();
    let keeps = title_of(&seen, KEEPS_TO_THE_KEYBOARD);

    assert!(for_one.parts.iter().all(|part| part.name != keeps));
    assert!(!seen.stage.means_something_here(VOICE_LANGUAGE));

    seen.stage
        .game
        .world
        .resource_mut::<Bound>()
        .0
        .ask_for_players(Player::LAST);

    assert!(!seen.stage.means_something_here(ON_SCREEN));
    assert!(
        seen.stage
            .screens_are(&[ScreenNamed::said("", "", "HDMI-A-1")])
    );

    for page in Page::ALL {
        seen.shows(page);

        let reading = seen.reads();
        let nameless: Vec<&Read> = reading
            .parts
            .iter()
            .filter(|part| is_a_button(part) && part.name.is_empty())
            .collect();

        assert!(nameless.is_empty(), "{nameless:?}");
        assert_eq!(named(&reading, page.title()).is, Is::Tab { is_open: true });

        for setting in page.settings() {
            if seen.stage.unavailable(setting).is_some() || setting == VOICE_LANGUAGE {
                continue;
            }

            let speech = seen.stage.speech_as_asked();
            let told = named(&reading, &setting.title_by(&speech));
            let shown = seen
                .stage
                .shown_by(&speech, setting, seen.stage.setting(setting));

            match setting.kind {
                Kind::Toggle => assert_eq!(
                    told.is,
                    Is::Tick {
                        is_ticked: seen.stage.setting(setting) > 0.5
                    }
                ),

                Kind::Choice(_) | Kind::Screen => {
                    assert_eq!(told.says, shown, "{}", setting.label);
                }

                Kind::Range { .. } => {
                    let Is::Slider(slid) = &told.is else {
                        panic!("{told:?}");
                    };

                    assert_eq!(slid.at as f32, seen.stage.setting(setting));
                    assert_eq!(told.says, shown, "{}", setting.label);
                }
            }
        }
    }
}

#[test]
fn the_settings_name_a_key_as_the_persons_board_writes_it_and_a_reader_is_told_the_same() {
    let Some((_scratch, _gpu, mut seen)) = opened("capped") else {
        return;
    };
    let french = Caps::of_a_board_that(|key| {
        (key == Key::KeyW).then_some(Writes {
            alone: 'z',
            with_shift: Some('Z'),
        })
    });

    seen.shows(Page::Controls);

    let by_its_place = seen.reads();

    assert!(seen.stage.caps_are(french.clone()));
    assert!(!seen.stage.caps_are(french));

    seen.menu.refresh(&seen.stage);

    let as_written = seen.reads();
    let says = |reading: &Reading| named(reading, "Accelerate").says.clone();

    assert!(says(&by_its_place).starts_with("W,  Arrow Up"));
    assert!(says(&as_written).starts_with("Z,  Arrow Up"));
}

#[test]
fn a_reader_goes_through_the_menu_and_changes_what_it_holds() {
    let Some((_scratch, _gpu, mut seen)) = opened("asked") else {
        return;
    };
    let before = seen.stage.setting(FULL);

    let graphics = seen.reads();
    let full = named(&graphics, &title_of(&seen, FULL)).id;

    assert!(seen.is_asked(full, Asks::ChoosesIt));
    assert_ne!(seen.stage.setting(FULL), before);
    assert_eq!(seen.reads().stands_on, Some(full));

    let audio = named(&graphics, Page::Audio.title()).id;

    assert!(seen.is_asked(audio, Asks::ChoosesIt));

    let sounds = seen.reads();
    let slider = sounds
        .parts
        .iter()
        .find(|part| matches!(part.is, Is::Slider(_)))
        .expect("a slider")
        .clone();

    assert!(seen.is_asked(slider.id, Asks::SetsItTo(0.5)));

    let changed = seen.reads();
    let changed = changed.part(slider.id).expect("the slider");

    assert_ne!(changed.says, slider.says);

    let done = named(&sounds, "Done").id;

    assert!(!seen.is_asked(done, Asks::ChoosesIt));
}

#[test]
fn parts_of_one_page_are_never_taken_for_those_of_another() {
    let Some((_scratch, _gpu, mut seen)) = opened("pages") else {
        return;
    };
    let told = |reading: &Reading| -> BTreeSet<ReadId> {
        reading.parts.iter().map(|part| part.id).collect()
    };

    seen.shows(Page::Graphics);

    let graphics = seen.reads();

    seen.shows(Page::Controls);

    let controls = seen.reads();

    assert!(told(&graphics).is_disjoint(&told(&controls)));

    let gone = named(&graphics, &title_of(&seen, FULL)).id;
    let before = seen.stage.setting(FULL);

    assert!(seen.is_asked(gone, Asks::ChoosesIt));
    assert_eq!(seen.stage.setting(FULL), before);
}

#[test]
fn what_the_menu_waits_for_is_spoken_and_nothing_else_is() {
    let Some((_scratch, _gpu, mut seen)) = opened("spoken") else {
        return;
    };
    let speaking_up = |reading: &Reading| -> Vec<String> {
        reading
            .parts
            .iter()
            .filter(|part| part.speaks_up)
            .map(|part| part.name.clone())
            .collect()
    };

    seen.shows(Page::Controls);

    assert_eq!(speaking_up(&seen.reads()), Vec::<String>::new());

    let reading = seen.reads();
    let action = title_in(&seen.stage.speech_as_asked(), &seen.menu.bindings[0]);

    let opens = named(&reading, &action).id;

    assert!(seen.is_asked(opens, Asks::ChoosesIt));

    let action = seen.reads();
    let adds = named(&action, "Add another key or button").id;

    assert!(seen.is_asked(adds, Asks::ChoosesIt));

    let asks = speaking_up(&seen.reads());

    assert_eq!(asks.len(), 1, "{asks:?}");
    assert!(seen.is_asked(adds, Asks::ChoosesIt));

    seen.taps(&[Key::KeyK]);

    assert!(
        seen.reads()
            .parts
            .iter()
            .any(|part| part.name.contains('K') && part.says == "Replace")
    );
}
