use std::{collections::BTreeSet, mem, time::Duration};

use bevy_ecs::world::World as Everything;
use laurus_interface::{EyeLaid, Interface, LitAs};
use laurus_platform::Size;
use laurus_render::{Effort, Glance, Lit, View};
use laurus_scene::{self as scene, Id, Known, Standing};

use super::{Stage, as_the_world_sees, view_of};
use crate::{
    beside::{Beside, Onlooker, Sizes},
    interface::eye_in,
    lenses::{heeds_its_turning, kept_in_focus},
    panning::{as_it_pans, aspect_of},
    regions::LooksBeside,
};

const MOST_PIXELS_OF_AN_EYE: f32 = 4096.0;

#[derive(Default)]
pub struct EyesOfPanels {
    sizes: Sizes,
    said_to_see_nothing: BTreeSet<(Option<Id>, String)>,
}

fn seen_from(world: &Everything, laid: &EyeLaid) -> Option<View> {
    let of = Id::new(&laid.eye.of)?;
    let from = world
        .resource::<Known>()
        .found_from(world.get::<Id>(laid.shown_by), &of)?;

    let standing = world.get::<Standing>(from)?;
    let plain = scene::View::default();
    let view = world.get::<scene::View>(from).unwrap_or(&plain);

    let seen = kept_in_focus(world, from, view_of(view, standing));

    let seen = as_the_world_sees(world, heeds_its_turning(seen));

    Some(as_it_pans(
        world,
        from,
        seen,
        aspect_of(laid.size.map(f64::from)),
    ))
}

fn pixels_of(laid: &EyeLaid) -> Size {
    let [width, height] = laid.size.map(|side| {
        (side * laid.eye.times)
            .round()
            .clamp(1.0, MOST_PIXELS_OF_AN_EYE) as u32
    });

    Size { width, height }
}

impl Stage {
    pub fn also_shows(&mut self, beside: impl IntoIterator<Item = Beside>) {
        self.beside.clear();
        self.beside.extend(beside);
        self.opens_every_eye();
    }

    pub(super) fn opens_every_eye(&mut self) {
        let of_panels = self.what_its_panels_see();
        let beside = mem::take(&mut self.beside);

        self.opens(beside.iter().copied().chain(of_panels));
        self.beside = beside;
    }

    fn what_its_panels_see(&mut self) -> Vec<Beside> {
        let laid = if self.screen.is_hidden || self.revealed().is_some() {
            Vec::new()
        } else {
            self.game.world.resource::<Interface>().eyes()
        };
        let sizes = laid
            .iter()
            .map(|laid| (eye_in(laid.shown_by), pixels_of(laid)));

        self.eyes_of_panels.sizes.once_they_stay(sizes);

        laid.iter()
            .filter_map(|laid| {
                let world = &self.game.world;
                let Some(view) = seen_from(world, laid) else {
                    let panel = world.get::<Id>(laid.shown_by).cloned();

                    self.eyes_of_panels
                        .says_it_sees_nothing(panel, &laid.eye.of);

                    return None;
                };
                let eye = eye_in(laid.shown_by);

                Some(Beside {
                    eye,
                    view: self.as_the_person_has_it(view),
                    size: self.eyes_of_panels.sizes.of(eye)?,
                    effort: Effort {
                        lit: match laid.eye.lit_as() {
                            LitAs::Rasterized => Lit::Rasterized,
                            LitAs::Traced => Lit::Traced,
                            LitAs::Played => self.lit(),
                        },
                        ..self.fixed_quality()
                    },
                    reveals: None,
                    one_frame_in: laid.eye.every.max(1).unsigned_abs(),
                    rests_after: None,
                })
            })
            .collect()
    }

    fn opens(&mut self, beside: impl IntoIterator<Item = Beside>) {
        let Self {
            game,
            strewing,
            onlookers,
            ..
        } = self;

        let mut before = mem::take(onlookers);

        onlookers.extend(beside.into_iter().map(|looks| {
            let sight = looks.sight();
            let is_it = |onlooker: &Onlooker| {
                onlooker.looks.eye == looks.eye
                    && onlooker.looks.sight().angle_of_a_pixel == sight.angle_of_a_pixel
            };

            let crowds = match before.iter().position(is_it) {
                Some(known) => before.swap_remove(known).crowds,

                None => {
                    let mut crowds = Vec::new();

                    strewing.stood_into(&game.world, sight.angle_of_a_pixel, &mut crowds);
                    crowds
                }
            };

            Onlooker { looks, crowds }
        }));

        game.world.insert_resource(LooksBeside(
            onlookers
                .iter()
                .map(|onlooker| onlooker.looks.view.position)
                .collect(),
        ));
    }

    pub(crate) fn glances(&self, since_the_last: Duration) -> Vec<Glance<'_>> {
        self.onlookers
            .iter()
            .map(|onlooker| {
                let scene = self.shown.scene_seen_from(
                    onlooker.looks.view.position,
                    &self.waters,
                    &self.game.world,
                );

                onlooker.glance(scene, since_the_last)
            })
            .chain(self.asides.glance(since_the_last))
            .collect()
    }
}

impl EyesOfPanels {
    fn says_it_sees_nothing(&mut self, panel: Option<Id>, of: &str) {
        if self
            .said_to_see_nothing
            .insert((panel.clone(), of.to_owned()))
        {
            tracing::warn!(
                panel = panel.as_ref().map(tracing::field::display),
                of,
                "a panel shows what is seen from something that is not there"
            );
        }
    }
}
