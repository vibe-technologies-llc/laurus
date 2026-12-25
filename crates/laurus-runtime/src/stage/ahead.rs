use std::time::Duration;

use super::{Stage, comes_to_life, lends_its_making_aids};
use crate::{
    ahead::{Ahead, GoesAlong, HowReady, readying::MakesDo},
    choices::AsSet,
    crashes,
    pads::Pads,
    preferences::Preferences,
    regions::Regions,
    settings::GENERATED,
};

impl Stage {
    pub fn makes_ready(&mut self, scene: &str) {
        let read = self
            .found(scene)
            .and_then(|path| self.written_in(&path).map(drop));
        let stands = read.map_or_else(
            |error| HowReady::failed(scene, &error),
            |()| HowReady::Ready,
        );

        Ahead::stands(&mut self.game.world, stands);
    }

    pub(crate) fn makes_do(&self) -> MakesDo {
        MakesDo {
            levels_coarser: self.streaming().levels_coarser,
            regions_shut_out: self
                .game
                .world
                .resource::<Regions>()
                .how_many_are_shut_out(),
        }
    }

    pub(super) fn brings_what_an_opening_waits_for(&mut self) {
        self.brings_the_ground();
        self.of_the_sky
            .follow_until_it_is_here(&mut self.game.world, &mut self.world);
        self.sprites
            .follow_until_what_breaks_is_cut(&mut self.game.world, &mut self.world);
        self.tables
            .follow_until_all_is_here(&mut self.game.world, &mut self.world);
        self.of_lamps
            .follow_until_all_is_here(&mut self.game.world, &mut self.world);
    }

    pub(crate) fn is_noted_again(&self) {
        crashes::notes_the_scene(&self.played.path, self.project.as_ref());
    }

    pub(crate) fn is_gone_over_to(&mut self, along: GoesAlong) {
        crashes::notes_the_scene(&self.played.path, self.project.as_ref());

        self.played.kept_before = along.kept().clone();
        self.played.played_before = along.played_before();

        along.goes_into(&mut self.game);
        self.heeds_what_the_person_set_meanwhile();
        lends_its_making_aids(&mut self.game, self.project.as_ref(), self.is_being_made);

        comes_to_life(&mut self.game);
        self.scripts.bring_what_is_asked_for(&mut self.game.world);
        self.game.advance(Duration::ZERO);

        self.brings_what_an_opening_waits_for();
        self.gather(Duration::ZERO);
    }

    fn heeds_what_the_person_set_meanwhile(&mut self) {
        self.preferences = Preferences::of_this_person(&self.settings);
        self.pads = Pads::of_this_person(&self.settings);
        self.upscaling.model = self.preferences.dlss_model();
        self.upscaling.generates = self.preferences.value(GENERATED) != 0.0;

        if let Err(error) = self.reload_bindings() {
            tracing::warn!(
                error = &error as &dyn std::error::Error,
                "the bindings stay as they were when the scene was made ready"
            );
        }

        let asked = self.words.asked_for(self.spoken, Some(&self.preferences));
        let heard_in =
            self.words
                .voices_asked_for(self.spoken, self.voiced, Some(&self.preferences));
        let speech = self.words.speech().speaking(asked);

        self.sounds.is_heard_in(heard_in);

        let world = &mut self.game.world;

        world.insert_resource(speech);
        world.insert_resource(heard_in);
        world.insert_resource(self.preferences.volumes());
        world.insert_resource(AsSet::preferred(&self.preferences));
    }
}
