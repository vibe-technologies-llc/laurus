use std::time::Duration;

use laurus_asset::write_whole;
use laurus_input::Binding;
use laurus_platform::{Rumble, WiredPad, Wirings};
use laurus_render::{Effort, Gpu};

use super::Stage;
use crate::{
    error::Result,
    game::Bound,
    interface::Screen,
    pads::PadThere,
    person::{CrouchStays, Person},
    project::Opened,
    rumble::felt_in,
    settings::{
        CROUCH, Change, FULL, INVERT, Page, QUALITY, RATE, RUMBLE, SPEED, Setting, UPSCALER, effort,
    },
    upscaling::UpscaledBy,
    verbs::player,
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

    pub(crate) fn fixed_quality(&self) -> Effort {
        if self.is_still()
            && let Some(preview) = self.preview
        {
            return effort(preview.quality);
        }

        effort(self.setting(QUALITY))
    }

    pub(crate) fn follow_the_mouse(&mut self) {
        let (speed, invert) = match self.preview {
            Some(preview) if self.is_still() => (preview.sensitivity, preview.inverted),
            _ => (self.setting(SPEED), self.setting(INVERT) != 0.0),
        };

        self.game
            .world
            .resource_mut::<Bound>()
            .0
            .moves_the_pointer_by(speed, invert);
    }

    pub(crate) fn follow_how_one_crouches(&mut self) {
        let said = self.preferences.said(CROUCH).map(|stays| stays != 0.0);

        self.game.world.insert_resource(CrouchStays(said));
    }

    pub(crate) fn rumbles(&self) -> Rumble {
        felt_in(&self.game.world, self.setting(RUMBLE))
    }

    pub fn pads(&self) -> Vec<PadThere> {
        self.pads.there()
    }

    pub fn pads_are_there(&mut self, there: &[WiredPad]) -> bool {
        self.pads.are_there(there)
    }

    pub(crate) fn take_what_pads_were_named(&mut self) -> Option<Wirings> {
        self.pads.take_news()
    }

    pub fn fsr_unavailable(&self) -> Option<&'static str> {
        self.upscaling.failure.map(|why| why.reason())
    }

    pub fn setting(&self, setting: Setting) -> f32 {
        if setting == UPSCALER {
            return f32::from(u8::from(!self.upscaling.uses_fsr));
        }

        if setting == FULL {
            let fills = self.preferences.fills_the_screen().unwrap_or_else(|| {
                self.project
                    .as_ref()
                    .is_some_and(|p| p.project.window.fills_the_screen)
            });

            return f32::from(u8::from(fills));
        }

        if setting == RATE {
            return self
                .preferences
                .frames_a_second()
                .or_else(|| self.project.as_ref()?.project.frames_a_second)
                .unwrap_or(RATE.default);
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
        self.game.world.resource::<Bound>().0.bindings()
    }

    fn set(&mut self, setting: Setting, value: Option<f32>) {
        let mut volumes = self.volumes();

        if volumes.set(setting.key, value.unwrap_or(setting.default)) {
            self.sound_at(volumes);
            self.preferences.follow(volumes, Duration::ZERO);
        } else if [Page::Graphics, Page::Controls]
            .into_iter()
            .any(|page| page.settings().contains(&setting))
        {
            self.preferences.set(setting, value);

            if setting == UPSCALER {
                self.upscaling.requested =
                    Some(self.preferences.upscaled_by().unwrap_or(UpscaledBy::Fsr));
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

                self.bindings()
                    .into_iter()
                    .map(|binding| (binding, None))
                    .collect()
            }

            Change::Bind(binding, sources) => vec![(binding, sources)],

            Change::Wire(model, named) => {
                self.pads.name(model, named);

                return;
            }
        };

        let mut bound = self.game.world.resource_mut::<Bound>();

        for (binding, sources) in bindings {
            bound.0.rebind(&binding, sources.as_deref());
        }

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
