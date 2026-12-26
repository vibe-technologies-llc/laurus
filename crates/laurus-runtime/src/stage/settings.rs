use std::{
    collections::{BTreeMap, BTreeSet},
    mem,
    time::Duration,
};

use laurus_asset::write_whole;
use laurus_audio::HeardThrough;
use laurus_input::{Acts, Binding, Player, TurnsBy};
use laurus_interface::{Given, Inked, Interface, Language, Speech};
use laurus_platform::{Caps, Event, PadId, PadLight, Rumble, ScreenNamed, WiredPad, Wirings};
use laurus_render::{Effort, Gpu, Helped, Lens, MadeWhole, Renderer, Shutter, View};

use super::Stage;
use crate::{
    carried::ViewMoves,
    choices::{AsSet, BoundAnew},
    error::Result,
    game::Bound,
    interface::{Pads, Pointing, Screen},
    lights::lit_in,
    pads::PadThere,
    person::{CrouchStays, Person},
    project::Opened,
    rumble::felt_in,
    screen::ScreensToFill,
    settings::{
        BACKED, CALM, CROUCH, Change, DEPTH_OF_FIELD, FULL, GENERATED, HEARD_THROUGH, HELPED_BY,
        HELPED_TO_SEE, INVERT, KEEPS_TO_THE_KEYBOARD, Kind, LANGUAGE, MICROPHONE, MODEL,
        MOTION_AIM, MOTION_BLUR, OF_THE_MICROPHONE, OF_THE_NETWORK, ON_SCREEN, Page, QUALITY, RATE,
        RUMBLE, SILENCES_EVERYONE, STICK_REST, SUBTITLE_SIZE, SUBTITLES, Setting, UPSCALER,
        VIEW_MOVES, VOICE_LANGUAGE, WORDS, chosen_as, chosen_to_act, effort, heard_through,
        helped_to_see, how_motion_acts, language, motion_as_asked, mouse_as_asked, read_as_asked,
        stick_as_asked, times_larger,
    },
    sketches::MAKING,
    speech::{
        SpokenIn,
        engine::{EngineWords, in_english},
        is_spoken_in,
    },
    subtitles::Asked,
    upscaling::{
        MAY_RUN_ANOTHER_MODEL, NOTHING_YET, NOW_RUNNING, Requested, Unavailable, UpscaledBy,
    },
    verbs::player,
    voices::{HeardIn, VoicedIn, VoicesWished, voices_asked_for_in},
    walk::{AIM, SWIVEL},
};

#[derive(Clone, Copy, Debug)]
pub struct Preview {
    pub quality: f32,
    pub limit: f32,
    pub volume: f32,
    pub sensitivity: f32,
    pub inverted: bool,
}

impl Stage {
    pub fn preview(&mut self, preview: Preview) {
        self.preview = Some(preview);
    }

    pub(crate) fn screen_for_settings(&self, gpu: &Gpu) -> Screen {
        Screen::new(gpu, self.roots.clone(), &self.watcher)
    }

    pub fn fixed_quality(&self) -> Effort {
        let quality = match self.preview {
            Some(preview) if self.is_still() => preview.quality,
            _ => self.setting(QUALITY),
        };

        Effort {
            lit: self.lit(),
            ..effort(quality)
        }
    }

    pub(crate) fn follow_the_mouse(&mut self) {
        let (speeds, invert) = match self.preview {
            Some(preview) if self.is_still() => ([preview.sensitivity; 2], preview.inverted),
            _ => (
                mouse_as_asked(|setting| self.setting(setting)),
                self.setting(INVERT) != 0.0,
            ),
        };

        self.game
            .world
            .resource_mut::<Bound>()
            .0
            .moves_the_pointer_by(speeds, invert);
    }

    pub(crate) fn follow_the_stick(&mut self) {
        let times = stick_as_asked(|setting| self.setting(setting));

        self.game
            .world
            .resource_mut::<Bound>()
            .0
            .leans_once_squared_by(SWIVEL, times);
    }

    pub(crate) fn follow_the_motion(&mut self) {
        let by = TurnsBy {
            times: motion_as_asked(|setting| self.setting(setting)),
            acts: if self.is_still() {
                Some(Acts::Never)
            } else {
                self.preferences.said(MOTION_AIM).map(how_motion_acts)
            },
        };

        self.game.world.resource_mut::<Bound>().0.turns_by(AIM, by);
    }

    pub(crate) fn wants_motion(&self) -> bool {
        !self.is_still() && self.game.world.resource::<Bound>().0.wants_motion()
    }

    pub(crate) fn learns_how_pads_rest(&mut self, events: &[Event]) {
        let controls = &mut self.game.world.resource_mut::<Bound>().0;

        for event in events {
            controls.learn_how_a_pad_rests(event);
        }
    }

    pub(crate) fn lights(&self, there: &[PadId]) -> BTreeMap<PadId, PadLight> {
        if self.is_still() {
            BTreeMap::new()
        } else {
            lit_in(&self.game.world, there)
        }
    }

    pub(crate) fn follow_how_one_crouches(&mut self) {
        let said = self.preferences.said(CROUCH).map(|stays| stays != 0.0);

        self.game.world.insert_resource(CrouchStays(said));
    }

    pub(crate) fn follow_who_keeps_to_the_keyboard(&mut self) {
        let said = self
            .preferences
            .said(KEEPS_TO_THE_KEYBOARD)
            .map(|keeps| keeps != 0.0);

        self.game
            .world
            .resource_mut::<Bound>()
            .0
            .a_person_keeps_the_first_to_the_keyboard(said);
    }

    pub fn means_something_here(&self, setting: Setting) -> bool {
        if setting == VOICE_LANGUAGE {
            return !self.voice_languages().is_empty();
        }

        if setting == ON_SCREEN {
            return !self.screens_there.is_empty();
        }

        setting != KEEPS_TO_THE_KEYBOARD || self.is_for_several()
    }

    pub(crate) fn is_for_several(&self) -> bool {
        self.game.world.resource::<Bound>().0.most_players() > Player::FIRST
    }

    pub(crate) fn follow_how_much_the_view_moves(&mut self) {
        let moves = if self.setting(CALM) == 0.0 {
            self.setting(VIEW_MOVES)
        } else {
            0.0
        };

        self.game.world.insert_resource(ViewMoves(moves));
    }

    pub(crate) fn times_words_are_larger(&self) -> f32 {
        times_larger(self.setting(WORDS))
    }

    pub(crate) fn follow_how_the_interface_is_read(&mut self) {
        let asked = |setting: Setting| {
            if self.is_still() {
                setting.default
            } else {
                self.setting(setting)
            }
        };
        let read = read_as_asked(asked);
        let backs_its_words = asked(BACKED) != 0.0;

        let world = &mut self.game.world;
        let mut pointing = world.resource_mut::<Pointing>();

        pointing.words_are_larger_by = read.words_are_larger_by;
        pointing.moves_less = read.moves_less;
        pointing.sees = read.sees;

        world
            .resource_mut::<Interface>()
            .backs_its_words(backs_its_words);
    }

    pub(crate) fn helps_to_see(&self) -> Option<Helped> {
        let strength = self.setting(HELPED_BY);

        helped_to_see(self.setting(HELPED_TO_SEE))
            .filter(|_| strength > 0.0 && !self.is_still())
            .map(|sees_as| Helped { sees_as, strength })
    }

    pub(crate) fn as_the_person_has_it(&self, view: View) -> View {
        if self.is_still() {
            return view;
        }

        let blurs = if self.setting(CALM) == 0.0 {
            self.setting(MOTION_BLUR)
        } else {
            0.0
        };

        View {
            lens: if self.setting(DEPTH_OF_FIELD) == 0.0 {
                Lens::NONE
            } else {
                view.lens
            },
            shutter: if blurs == 0.0 {
                Shutter::NONE
            } else if blurs > MOTION_BLUR.default {
                Shutter {
                    turning: 1.0,
                    ..view.shutter
                }
            } else {
                view.shutter
            },
            ..view
        }
    }

    pub(crate) fn subtitling(&self) -> Asked {
        Asked {
            on: self.setting(SUBTITLES) != 0.0,
            larger: times_larger(self.setting(SUBTITLE_SIZE)),
            language: match self.words.as_nobody_made_up(self.spoken) {
                SpokenIn::WhatThePersonChose => language(self.setting(LANGUAGE)),
                SpokenIn::WhatItIsMadeIn => Some(self.made_in()),
                SpokenIn::This(language) => Some(language),
            },
        }
    }

    pub fn speaks(&mut self, spoken: SpokenIn) {
        self.spoken = spoken;
        self.follow_the_language();
    }

    pub(crate) const fn speech(&self) -> &Speech {
        self.words.speech()
    }

    pub(crate) const fn made_in(&self) -> Language {
        self.words.made_in()
    }

    pub fn speech_as_asked(&self) -> Speech {
        let played_by = (!self.is_still()).then_some(&self.preferences);

        self.speech()
            .speaking(self.words.asked_for(self.spoken, played_by))
    }

    pub fn inks(&mut self, says: &str, size: f32) -> Inked {
        let speech = self.speech_as_asked();

        self.screen
            .inks(&mut self.game.world, &speech, (says, size))
    }

    pub(crate) fn follow_the_language(&mut self) {
        let speech = self.speech_as_asked();

        is_spoken_in(&mut self.game.world, speech);
        self.follow_the_language_of_the_voices();
    }

    fn follow_the_language_of_the_voices(&mut self) {
        let wished = self.game.world.remove_resource::<VoicesWished>();

        if let Some(VoicesWished(language)) = wished {
            self.adjust(Change::Set(VOICE_LANGUAGE, chosen_as(language)));
        }

        let played_by = (!self.is_still()).then_some(&self.preferences);
        let heard_in = self
            .words
            .voices_asked_for(self.spoken, self.voiced, played_by);

        self.sounds.is_heard_in(heard_in);
        self.films.is_heard_in(heard_in);
        self.follow_what_voices_there_are();

        if self.game.world.get_resource::<HeardIn>() != Some(&heard_in) {
            self.game.world.insert_resource(heard_in);
        }
    }

    fn follow_what_voices_there_are(&mut self) {
        let made_in = self.made_in();
        let heard = self.sounds.languages();
        let filmed = self.films.languages();

        self.voices.is_made_in(made_in);
        self.voices.are_also(heard);
        self.voices.are_also(filmed);
        self.game.world.insert_resource(self.voices.clone());
    }

    pub fn voiced(&mut self, voiced: VoicedIn) {
        self.voiced = voiced;
        self.follow_the_language_of_the_voices();
    }

    pub fn voices_in(&self) -> HeardIn {
        voices_asked_for_in(&self.game.world)
    }

    pub fn voice_languages(&self) -> BTreeSet<Language> {
        self.voices.known_by_now()
    }

    fn may_speak(&self, language: Language) -> bool {
        let spoken = self.speech().languages_of_the_game();

        spoken.is_empty() || spoken.contains(&language) || self.captions.are_said_in(language)
    }

    pub(crate) fn heard_through(&self) -> HeardThrough {
        heard_through(self.setting(HEARD_THROUGH))
    }

    pub(crate) fn rumbles(&self) -> Rumble {
        if self.is_held() {
            return Rumble::default();
        }

        felt_in(&self.game.world, self.setting(RUMBLE))
    }

    pub fn pads(&self) -> Vec<PadThere> {
        self.pads.there()
    }

    pub(crate) fn caps(&self) -> &Caps {
        &self.game.world.resource::<Pointing>().caps
    }

    pub fn caps_are(&mut self, caps: Caps) -> bool {
        let is_another_board = *self.caps() != caps;

        if is_another_board {
            self.game.world.resource_mut::<Pointing>().caps = caps;
        }

        is_another_board
    }

    pub fn screens_are(&mut self, there: &[ScreenNamed]) -> bool {
        let are_others = self.screens_there != there;

        if are_others {
            self.screens_there = there.to_vec();
        }

        are_others
    }

    pub(crate) fn screens_to_fill(&self) -> ScreensToFill {
        ScreensToFill::among(&self.screens_there, self.preferences.screen())
    }

    pub fn screen_chosen(&self) -> Option<&ScreenNamed> {
        self.preferences.screen()
    }

    fn chooses_the_screen(&mut self, value: Option<f32>) {
        let Some(value) = value else {
            self.preferences.set(ON_SCREEN, None);

            return;
        };

        let at = value as usize;

        if at == 0 {
            self.preferences.prefers_the_screen(None);
        } else if let Some(screen) = self.screens_there.get(at - 1) {
            let screen = screen.clone();

            self.preferences.prefers_the_screen(Some(screen));
        }
    }

    pub fn pads_are_there(&mut self, there: &[WiredPad]) -> bool {
        self.game.world.resource_mut::<Pointing>().pads = Pads::alike(there);

        self.pads.are_there(there)
    }

    pub(crate) fn take_what_pads_were_named(&mut self) -> Option<Wirings> {
        self.pads.take_news()
    }

    pub fn upscaler_unavailable(&self) -> Option<Unavailable> {
        self.upscaling.failure
    }

    pub fn unavailable(&self, setting: Setting) -> Option<EngineWords> {
        if setting == UPSCALER {
            return self
                .upscaling
                .failure
                .filter(|failure| failure.leaves_no_choice())
                .map(Unavailable::reason);
        }

        if setting == MODEL {
            return self.upscaling.chooses_no_model();
        }

        if setting == GENERATED {
            return self.upscaling.ungenerated().map(|why| why.reason());
        }

        None
    }

    pub fn shown(&self, setting: Setting, value: f32) -> String {
        self.shown_by(in_english(), setting, value)
    }

    pub(crate) fn shown_by(&self, speech: &Speech, setting: Setting, value: f32) -> String {
        if setting == ON_SCREEN {
            return self.screens_to_fill().shown_by(speech, value);
        }

        let shown = setting.shown_by(speech, value);

        match self.upscaling.mode_of_dlss() {
            Some(mode) if setting == MODEL && value == MODEL.default => {
                format!("{shown} · {}", mode.model())
            }

            _ => shown,
        }
    }

    pub fn offers(&self, setting: Setting, value: f32) -> bool {
        if setting == LANGUAGE {
            return language(value).is_none_or(|language| self.may_speak(language));
        }

        if setting == VOICE_LANGUAGE {
            return language(value)
                .is_none_or(|language| self.voice_languages().contains(&language));
        }

        if setting == ON_SCREEN {
            return self.screens_to_fill().offered().contains(&(value as usize));
        }

        setting != UPSCALER
            || UpscaledBy::ALL
                .get(value as usize)
                .is_some_and(|by| self.upscaling.offers(*by))
    }

    pub(crate) fn chosen_next(&self, setting: Setting, choices: usize) -> f32 {
        let chosen = self.setting(setting);

        if setting != UPSCALER {
            return (1..=choices)
                .map(|on| ((chosen as usize + on) % choices) as f32)
                .find(|next| self.offers(setting, *next))
                .unwrap_or(chosen);
        }

        let next = self
            .upscaling
            .offered_after(UpscaledBy::of(self.upscaling.running));

        place_of(next)
    }

    pub(crate) fn chosen_next_screen(&self) -> f32 {
        self.screens_to_fill().after_the_chosen() as f32
    }

    pub const fn made_whole(&self) -> &MadeWhole {
        &self.upscaling.made_whole
    }

    pub fn said_of_what_upscales(&self) -> impl Iterator<Item = String> {
        self.said_of_what_upscales_by(in_english())
    }

    pub(crate) fn said_of_what_upscales_by(
        &self,
        speech: &Speech,
    ) -> impl Iterator<Item = String> + use<> {
        let made_whole = &self.upscaling.made_whole;

        let what = match made_whole {
            MadeWhole::NothingYet => NOTHING_YET.said_by(speech),
            MadeWhole::ByLaurus | MadeWhole::By(_) => made_whole.to_string(),
        };
        let running =
            NOW_RUNNING.said_with(speech, &[("what".to_owned(), Given::Text(what))].into());
        let doubt = self
            .upscaling
            .may_run_another_model()
            .then(|| MAY_RUN_ANOTHER_MODEL.said_by(speech));

        [running].into_iter().chain(doubt)
    }

    pub(crate) fn follow_the_upscaler(&mut self, renderer: &mut Renderer) -> bool {
        let is_by_default = self.preferences.upscaled_by().is_none();

        self.upscaling.follow(renderer, is_by_default)
    }

    pub fn setting(&self, setting: Setting) -> f32 {
        if setting == UPSCALER {
            return place_of(UpscaledBy::of(self.upscaling.running));
        }

        if setting == GENERATED && self.upscaling.ungenerated().is_some() {
            return GENERATED.default;
        }

        if setting == MICROPHONE {
            let is_allowed = self.is_the_microphone_allowed();

            return f32::from(u8::from(is_allowed));
        }

        if setting == FULL {
            let fills = self.preferences.fills_the_screen().unwrap_or_else(|| {
                self.project
                    .as_ref()
                    .is_some_and(|p| p.project.window.fills_the_screen)
            });

            return f32::from(u8::from(fills));
        }

        if setting == ON_SCREEN {
            return self.screens_to_fill().chosen() as f32;
        }

        if setting == RATE {
            return self
                .preferences
                .frames_a_second()
                .or_else(|| self.project.as_ref()?.project.frames_a_second)
                .unwrap_or(RATE.default);
        }

        if setting == STICK_REST {
            return self.game.world.resource::<Bound>().0.dead_zone();
        }

        if setting == KEEPS_TO_THE_KEYBOARD {
            let controls = &self.game.world.resource::<Bound>().0;
            let asked = f32::from(u8::from(controls.is_first_asked_to_keep_to_the_keyboard()));

            return self.preferences.said(setting).unwrap_or(asked);
        }

        if setting == MOTION_AIM {
            let made = || {
                let controls = &self.game.world.resource::<Bound>().0;

                chosen_to_act(controls.made_to_act(AIM))
            };

            return self.preferences.said(MOTION_AIM).unwrap_or_else(made);
        }

        if setting == CROUCH {
            let world = &self.game.world;
            let as_made = || {
                let stays = world.get::<Person>(player(world)?)?.crouch_stays;

                Some(f32::from(u8::from(stays)))
            };

            return self
                .preferences
                .said(CROUCH)
                .or_else(as_made)
                .unwrap_or(CROUCH.default);
        }

        self.volumes()
            .of(setting.key)
            .unwrap_or_else(|| self.preferences.value(setting))
    }

    pub(crate) fn tells_scripts_what_is_set(&mut self) {
        let mut all = self.game.world.resource::<AsSet>().clone();
        let spoken = self.speech().languages_of_the_game();
        let voices = self.voice_languages();

        for one in &mut all.each {
            let setting = one.setting;

            one.value = self.setting(setting);
            one.cannot = self.unavailable(setting);
            one.mode_model = self.upscaling.mode_of_dlss().map(|mode| mode.model());

            if let Kind::Choice(names) = setting.kind {
                one.offered = (0..names.len())
                    .filter(|&at| match language(at as f32) {
                        Some(of) if setting == LANGUAGE => {
                            spoken.is_empty()
                                || spoken.contains(&of)
                                || self.captions.are_said_in(of)
                        }

                        Some(of) if setting == VOICE_LANGUAGE => voices.contains(of),
                        _ if setting == LANGUAGE || setting == VOICE_LANGUAGE => true,
                        _ => self.offers(setting, at as f32),
                    })
                    .collect();
            }
        }

        all.has_the_screens(self.screens_to_fill());
        self.game.world.insert_resource(all);
    }

    pub(crate) fn takes_what_scripts_set(&mut self) {
        let wished = mem::take(&mut self.game.world.resource_mut::<AsSet>().wished);

        for (setting, value) in wished.into_values() {
            self.adjust(Change::Set(setting, value));

            if setting == LANGUAGE || setting == VOICE_LANGUAGE {
                self.follow_the_language();
            }
        }

        if mem::take(&mut self.game.world.resource_mut::<BoundAnew>().0) {
            self.keep_the_bindings();
        }
    }

    pub fn reload_bindings(&mut self) -> Result<()> {
        self.bindings_at = None;

        let project = self
            .project
            .as_ref()
            .map(|project| Opened::at(&project.folder))
            .transpose()?;

        self.binding_files.follows(&self.watcher, project.as_ref());

        let (made, file) = self.binding_files.read(&self.game, project.as_ref())?;

        if let Some(game) = self
            .edited
            .as_mut()
            .and_then(|edited| edited.set_aside.as_mut())
        {
            let (other, _) = self.binding_files.read(game, project.as_ref())?;

            game.world
                .resource_mut::<Bound>()
                .0
                .take_bindings_from(other);
        }

        self.game
            .world
            .resource_mut::<Bound>()
            .0
            .take_bindings_from(made);
        self.bindings_at = Some(file);
        self.words.is_of(project.as_ref());
        self.project = project;

        Ok(())
    }

    pub(crate) fn follow_bindings(&mut self) -> bool {
        if !self.binding_files.written_again() {
            return false;
        }

        match self.reload_bindings() {
            Ok(()) => true,

            Err(error) => {
                tracing::warn!(
                    error = &error as &dyn std::error::Error,
                    "the bindings stay as they were"
                );

                false
            }
        }
    }

    pub fn bindings(&self) -> Vec<Binding> {
        let heeds_what_is_held = how_motion_acts(self.setting(MOTION_AIM)).heeds_what_is_held();
        let mut bindings = self.all_bindings();

        bindings.retain(|binding| heeds_what_is_held || binding.action != AIM);

        bindings
    }

    fn all_bindings(&self) -> Vec<Binding> {
        let mut bindings = self.game.world.resource::<Bound>().0.bindings();

        bindings.retain(|binding| self.is_being_made || binding.context != MAKING);

        bindings
    }

    fn set(&mut self, setting: Setting, value: Option<f32>) {
        if setting == STICK_REST {
            self.game
                .world
                .resource_mut::<Bound>()
                .0
                .has_the_dead_zone(value);
            self.keep_the_bindings();

            return;
        }

        if setting == ON_SCREEN {
            self.chooses_the_screen(value);

            return;
        }

        let mut volumes = self.volumes();

        if volumes.set(setting.key, value.unwrap_or(setting.default)) {
            self.sound_at(volumes);
            self.preferences.follow(volumes, Duration::ZERO);
        } else if setting == MICROPHONE {
            let allows = value.is_some_and(|value| value != 0.0);
            let game = self.game_talked_in();

            self.preferences.allows_the_microphone_in(&game, allows);
        } else if OF_THE_NETWORK.contains(&setting)
            || OF_THE_MICROPHONE.contains(&setting)
            || setting == SILENCES_EVERYONE
            || Page::ALL
                .into_iter()
                .any(|page| page.settings().contains(&setting))
        {
            self.preferences.set(setting, value);

            if setting == UPSCALER {
                self.upscaling.requested = Some(
                    self.preferences
                        .upscaled_by()
                        .map_or(Requested::ByDefault, Requested::By),
                );
            }

            if setting == MODEL {
                self.upscaling.model = self.preferences.dlss_model();
            }

            if setting == GENERATED {
                self.upscaling.generates = self.preferences.value(GENERATED) != 0.0;
            }
        }
    }

    pub fn adjust(&mut self, change: Change) {
        let bindings = match change {
            Change::Set(setting, value) => {
                self.set(setting, Some(value));

                return;
            }

            Change::Reset(page) => {
                for setting in page.settings() {
                    self.set(setting, None);
                }

                if page != Page::Controls {
                    return;
                }

                self.all_bindings()
                    .into_iter()
                    .map(|binding| (binding, None))
                    .collect()
            }

            Change::Bind(binding, sources) => vec![(binding, sources)],

            Change::PressOnce(binding, stays) => {
                self.game
                    .world
                    .resource_mut::<Bound>()
                    .0
                    .is_pressed_once(&binding, stays);
                self.keep_the_bindings();

                return;
            }

            Change::Wire(model, named) => {
                self.pads.name(model, named);

                return;
            }
        };

        let mut bound = self.game.world.resource_mut::<Bound>();

        for (binding, sources) in bindings {
            bound.0.rebind(&binding, sources.as_deref());

            if sources.is_none() {
                bound.0.is_pressed_once_as_every_game_says(&binding);
            }
        }

        self.keep_the_bindings();
    }

    fn keep_the_bindings(&mut self) {
        let bound = self.game.world.resource::<Bound>();

        if let Some(game) = self
            .edited
            .as_mut()
            .and_then(|edited| edited.set_aside.as_mut())
        {
            let set_aside = &mut game.world.resource_mut::<Bound>().0;

            if let Err(error) = set_aside.wishes_are(bound.0.wishes().clone()) {
                tracing::warn!(
                    error = &error as &dyn std::error::Error,
                    "what is edited keeps the bindings it had"
                );
            }
        }

        if let Some(path) = &self.bindings_at {
            let text = bound.0.changes();

            if text.len() as u64 > crate::settings::MOST_BYTES {
                tracing::warn!("the bindings are too large to remember");
            } else if let Err(error) = write_whole(path, &[text.as_bytes()]) {
                tracing::warn!(
                    error = &error as &dyn std::error::Error,
                    "the bindings could not be remembered"
                );
            }
        }
    }
}

fn place_of(by: UpscaledBy) -> f32 {
    UpscaledBy::ALL
        .into_iter()
        .position(|one| one == by)
        .unwrap_or_default() as f32
}

#[cfg(test)]
mod tests {
    use std::{env, fs, path::PathBuf, process, time::Duration};

    use glam::{DVec3, Vec3};
    use laurus_audio::{HeardThrough, desk_and_mixer};
    use laurus_interface::Sees;
    use laurus_platform::{Event, Key, Press, Size};
    use laurus_render::{Area, Exposure, Gpu, Grading, Lens, Shutter, Validation, View};

    use crate::{
        capture::without_a_window,
        game::Game,
        interface::Pointing,
        settings::{
            CALM, Change, DEPTH_OF_FIELD, HEARD_THROUGH, HELPED_TO_SEE, MOTION_BLUR, Page, Setting,
            WORDS,
        },
        stage::{Folders, Stage},
    };

    const VIEW: View = View {
        position: DVec3::ZERO,
        toward: Vec3::NEG_Z,
        up: Vec3::Y,
        vertical_field: 1.0,
        exposure: Exposure::Metered { brighter: 0.0 },
        white: None,
        flat: None,
        grade: Grading::NONE,
        lens: Lens::NONE,
        shutter: Shutter::NONE,
    };

    struct Scratch(PathBuf);

    impl Drop for Scratch {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).ok();
        }
    }

    fn with_a_scene(named: &str) -> Option<(Scratch, Gpu, PathBuf, Folders)> {
        if env::var("LAURUS_GPU").as_deref() == Ok("skip") {
            return None;
        }

        let scratch = Scratch(env::temp_dir().join(format!("laurus-{named}-{}", process::id())));
        let folder = |name: &str| scratch.0.join(name);
        let scene = folder("scene.toml");
        let folders = Folders {
            sources: folder("sources"),
            library: folder("library"),
            settings: folder("settings"),
            saves: folder("saves"),
            upscalers: folder("data"),
            packs: folder("packs"),
        };

        fs::create_dir_all(&scratch.0).expect("a folder");
        fs::write(&scene, "laurus = \"scene\"\nversion = 1\n[sky]\n").expect("a scene");

        let gpu = without_a_window(Validation::Off)
            .expect("a device")
            .compiling_once_used();

        Some((scratch, gpu, scene, folders))
    }

    #[test]
    fn what_a_person_hears_through_is_told_to_the_mixer_and_remembered() {
        let Some((_scratch, gpu, scene, folders)) = with_a_scene("ears") else {
            return;
        };

        let opened = || Stage::open(&gpu, &scene, &folders, Game::default()).expect("a stage");
        let (mut desk, _mixer) = desk_and_mixer();
        let mut tells = |stage: &mut Stage| {
            stage.hear(Some(&mut desk), &VIEW, Duration::ZERO);
            desk.is_heard_through()
        };

        let mut stage = opened();

        assert_eq!(tells(&mut stage), HeardThrough::WhatTheSinkSays);

        stage.adjust(Change::Set(HEARD_THROUGH, 1.0));
        stage.keep_what_is_preferred();

        assert_eq!(tells(&mut stage), HeardThrough::Headphones);

        let mut again = opened();

        assert_eq!(tells(&mut again), HeardThrough::Headphones);

        again.adjust(Change::Reset(Page::Audio));

        assert_eq!(tells(&mut again), HeardThrough::WhatTheSinkSays);
    }

    #[test]
    fn what_a_person_says_of_a_lens_and_a_shutter_wins_over_what_a_game_asks_while_it_is_played() {
        let Some((_scratch, gpu, scene, folders)) = with_a_scene("lensed") else {
            return;
        };
        let asked = View {
            lens: Lens::of(2.0, 0.024, 1.0, 3.0),
            shutter: Shutter {
                seconds: 0.02,
                turning: 0.0,
            },
            ..VIEW
        };
        let turning_too = Shutter {
            turning: 1.0,
            ..asked.shutter
        };

        let mut played = Stage::open(&gpu, &scene, &folders, Game::default()).expect("a stage");

        let mut has = |changes: &[(Setting, f32)]| {
            played.adjust(Change::Reset(Page::Accessibility));

            for (setting, value) in changes {
                played.adjust(Change::Set(*setting, *value));
            }

            let seen = played.as_the_person_has_it(asked);

            (seen.lens, seen.shutter)
        };

        assert_eq!(has(&[]), (asked.lens, asked.shutter));
        assert_eq!(has(&[(DEPTH_OF_FIELD, 0.0)]), (Lens::NONE, asked.shutter));
        assert_eq!(has(&[(MOTION_BLUR, 0.0)]), (asked.lens, Shutter::NONE));
        assert_eq!(has(&[(MOTION_BLUR, 2.0)]), (asked.lens, turning_too));
        assert_eq!(
            has(&[(MOTION_BLUR, 2.0), (CALM, 1.0)]),
            (asked.lens, Shutter::NONE)
        );

        let mut edited =
            Stage::open_to_edit(&gpu, &scene, &folders, Game::default()).expect("a stage");

        edited.adjust(Change::Set(DEPTH_OF_FIELD, 0.0));
        edited.adjust(Change::Set(MOTION_BLUR, 0.0));

        assert_eq!(edited.as_the_person_has_it(asked), asked);
    }

    #[test]
    fn words_are_larger_in_what_is_played_and_as_they_are_written_in_what_is_edited() {
        let Some((_scratch, gpu, scene, folders)) = with_a_scene("words") else {
            return;
        };
        let larger = |mut stage: Stage| {
            let area = Area::whole(Size {
                width: 640,
                height: 360,
            });

            stage.adjust(Change::Set(WORDS, 2.0));
            stage.lays_its_interface(area, &VIEW).expect("an interface");

            stage.game.world.resource::<Pointing>().words_are_larger_by
        };

        let played = Stage::open(&gpu, &scene, &folders, Game::default()).expect("a stage");
        let edited = Stage::open_to_edit(&gpu, &scene, &folders, Game::default()).expect("a stage");

        assert_eq!(larger(played), 1.5);
        assert_eq!(larger(edited), 1.0);
    }

    #[test]
    fn what_a_script_sets_in_answer_to_a_press_is_remembered_as_the_menu_would() {
        let Some((scratch, gpu, scene, folders)) = with_a_scene("chosen-by-script") else {
            return;
        };

        fs::write(
            &scene,
            "laurus = \"scene\"\nversion = 1\n[sky]\n[entities.asker]\nscript.file = \"asks.rhai\"\n",
        )
        .expect("a scene");
        fs::write(
            scratch.0.join("asks.rhai"),
            "fn begins() { asks(\"go\", \"KeyG\"); }\nfn each_frame(seconds) { if pressed(\"go\") { set_setting(\"larger_words\", \"150%\"); } }\n",
        )
        .expect("a script");

        let opened = || Stage::open(&gpu, &scene, &folders, Game::default()).expect("a stage");
        let mut stage = opened();
        let area = Area::whole(Size {
            width: 640,
            height: 360,
        });

        stage.game.hear(
            &[Event::Key {
                key: Key::KeyG,
                press: Press::Pressed,
            }],
            area,
            &|_| None,
        );
        stage.advance(Duration::from_millis(16));
        stage.keep_what_is_preferred();

        assert_eq!(stage.setting(WORDS), 2.0);
        assert_eq!(opened().setting(WORDS), 2.0);
    }

    #[test]
    fn who_asks_for_colours_to_be_parted_is_shown_what_styles_say_otherwise_while_playing() {
        let Some((_scratch, gpu, scene, folders)) = with_a_scene("sees-otherwise") else {
            return;
        };
        let sees = |mut stage: Stage| {
            [0.0, 2.0].map(|asked| {
                stage.adjust(Change::Set(HELPED_TO_SEE, asked));
                stage.follow_how_the_interface_is_read();

                stage.game.world.resource::<Pointing>().sees
            })
        };

        let played = Stage::open(&gpu, &scene, &folders, Game::default()).expect("a stage");
        let edited = Stage::open_to_edit(&gpu, &scene, &folders, Game::default()).expect("a stage");

        assert_eq!(sees(played), [Sees::AsItIsMade, Sees::Otherwise]);
        assert_eq!(sees(edited), [Sees::AsItIsMade; 2]);
    }
}
