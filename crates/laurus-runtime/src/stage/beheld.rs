use std::mem;

use glam::DVec3;
use laurus_render::{Area, METRES_A_FLAT_EYE_STANDS_BACK, View};
use laurus_scene::{Id, Known};

use super::Stage;
use crate::{
    beheld::{
        ASKS_WHAT_IS, Beheld as Wishes, How, Met, SHOWS_SOLIDS, Wished, met_by_solids,
        solid_lines_of, told_of,
    },
    console::{Answer, Given, LineAsked, Lines},
    error::Result,
    game::Asked,
    interface::Pointing,
    overseer::Pointed,
    speech::engine::EngineWords,
};

const TITLE: EngineWords = EngineWords::by("engine.making.what-is.title");

#[derive(Clone, Copy)]
struct Looked {
    pixel: [u32; 2],
    size: [u32; 2],
    view: View,
}

#[derive(Default)]
pub struct Beholding {
    is_asking: bool,
    is_from_the_key: bool,
    looked: Option<Looked>,
    last: Option<Met>,
    pinned: Option<Met>,
}

impl Stage {
    pub(super) fn hears_what_is_asked_of_what_is_there(&mut self) {
        let asked = &self.game.world.resource::<Asked>().0;
        let [asks_what_is, shows_solids] =
            [ASKS_WHAT_IS, SHOWS_SOLIDS].map(|action| asked.pressed(action));

        if shows_solids {
            self.shows_solids(!self.game.are_solids_shown());
        }

        if asks_what_is && self.beholding.pinned.take().is_none() {
            self.beholding.is_asking = true;
            self.beholding.is_from_the_key = true;
        }

        let wished = self
            .game
            .world
            .resource_mut::<Wishes>()
            .takes_what_was_wished();

        match wished {
            Some(Wished::InTheView) => self.beholding.is_asking = true,

            Some(Wished::Of(entity)) => {
                let met = self.named_itself_or_above(entity).map(|id| Met {
                    id,
                    how: How::ByName,
                    away: None,
                    slot: None,
                });

                self.is_answered_what_is(met);
            }

            None => {}
        }
    }

    pub fn shows_solids(&mut self, shows: bool) {
        self.game.shows_solids(shows && self.is_being_made);
    }

    pub(crate) fn asks_what_is_at(&mut self, world_in: Area, view: &View) -> Option<[u32; 2]> {
        if !self.beholding.is_asking {
            return None;
        }

        let size = [world_in.size.width, world_in.size.height];
        let free_pointer = self
            .game
            .world
            .resource::<Pointing>()
            .at
            .filter(|_| !self.holds_the_pointer())
            .filter(|at| (0..2).all(|axis| at[axis] >= 0.0 && at[axis] < size[axis] as f32));

        let pixel = free_pointer.map_or_else(
            || size.map(|side| side / 2),
            |at| at.map(|side| side as u32),
        );

        self.beholding.looked = Some(Looked {
            pixel,
            size,
            view: *view,
        });
        Some(pixel)
    }

    pub(crate) fn is_found(&mut self, found: Option<Pointed>) {
        let Some(looked) = self.beholding.looked.take() else {
            return;
        };

        self.beholding.is_asking = false;

        let at = looked.pixel.map(|side| side as f32 + 0.5);
        let size = looked.size.map(|side| side as f32);

        let sightline = looked.view.sightline(at, size);
        let is_flat = looked.view.flat.is_some();

        let met = match found {
            Some(found) => {
                let ahead = looked.view.toward.normalize_or(glam::Vec3::NEG_Z);
                let along = f64::from(sightline.toward.dot(ahead));
                let stands_back = if is_flat {
                    METRES_A_FLAT_EYE_STANDS_BACK
                } else {
                    0.0
                };

                let away = (!is_flat && along > 0.0)
                    .then(|| (f64::from(found.metres_ahead) - stands_back) / along);

                Some(Met {
                    id: found.id,
                    how: How::ByWhatIsDrawn,
                    away,
                    slot: found.slot,
                })
            }

            None => met_by_solids(&self.game.world, sightline, is_flat),
        };

        self.is_answered_what_is(met);
    }

    fn is_answered_what_is(&mut self, met: Option<Met>) {
        let speech = self.speech_as_asked();
        let answer = Answer {
            line: LineAsked {
                says: TITLE.said_by(&speech),
                to: None,
            },
            printed: told_of(&self.game.world, met.as_ref(), &speech),
            gives: Given::Nothing,
        };

        self.game.world.resource_mut::<Lines>().is_answered(answer);
        self.beholding.last = met;

        if mem::take(&mut self.beholding.is_from_the_key) {
            self.wishes_for_its_console();
        }
    }

    pub(super) fn pins_what_was_asked(&mut self) -> bool {
        self.beholding.pinned.clone_from(&self.beholding.last);
        self.beholding.pinned.is_some()
    }

    pub(super) fn draws_what_is_beheld(&mut self, world_in: Area, view: &View) -> Result<()> {
        if !self.is_being_made {
            return Ok(());
        }

        let speech = self.speech_as_asked();
        let larger = self.times_words_are_larger();
        let is_gone = |id: &Id| self.game.world.resource::<Known>().entity(id).is_none();

        if self
            .beholding
            .pinned
            .as_ref()
            .is_some_and(|pinned| is_gone(&pinned.id))
        {
            self.beholding.pinned = None;
        }

        let pinned = self
            .beholding
            .pinned
            .as_ref()
            .map(|pinned| told_of(&self.game.world, Some(pinned), &speech))
            .unwrap_or_default();
        let solids = self.game.are_solids_shown().then(|| {
            let high = f64::from(world_in.size.height.max(1));
            let metres_a_point = |at: DVec3| match view.flat {
                Some(flat) => f64::from(flat.high) / high,

                None => {
                    at.distance(view.position) * 2.0 * f64::from((view.vertical_field / 2.0).tan())
                        / high
                }
            };

            solid_lines_of(&mut self.game.world, view.position, &metres_a_point)
        });

        self.beheld.follow(
            solids.as_ref(),
            &pinned,
            (world_in, view),
            (&speech, larger),
        )
    }
}
