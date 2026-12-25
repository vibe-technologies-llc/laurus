use std::{mem, sync::Arc};

use glam::{DVec3, Vec3};
use laurus_render::{Met, Plumb, Plumbs, Sounded};
use laurus_runtime::Pointed;
use laurus_scene::Id;

use crate::camera::{Camera, Ray};

const FARTHEST_BEHIND: f32 = 10_000.0;

struct Waits<Asked> {
    number: u64,
    asked: Asked,
    along: Ray,
    eye: DVec3,
    ahead: Vec3,
}

pub struct Passing<Asked> {
    waits: Option<Waits<Asked>>,
    to_ask: Option<Arc<Plumbs>>,
    heard: Option<(Asked, Option<Pointed>)>,
}

impl<Asked> Default for Passing<Asked> {
    fn default() -> Self {
        Self {
            waits: None,
            to_ask: None,
            heard: None,
        }
    }
}

pub fn closest_named<'a>(
    ids: impl IntoIterator<Item = &'a Id>,
    things_with_all_below: impl Fn(&Id) -> Vec<u32>,
    thing: u32,
) -> Option<Id> {
    ids.into_iter()
        .filter_map(|id| {
            let things = things_with_all_below(id);

            things
                .binary_search(&thing)
                .is_ok()
                .then_some((things.len(), id))
        })
        .min_by_key(|(many, _)| *many)
        .map(|(_, id)| id.clone())
}

impl<Asked> Passing<Asked> {
    pub fn waits_for(&self) -> Option<&Asked> {
        self.waits.as_ref().map(|waits| &waits.asked)
    }

    pub fn looks_behind(
        &mut self,
        (number, asked): (u64, Asked),
        (camera, at): (&Camera, egui::Pos2),
        passed: Vec<u32>,
    ) {
        let along = camera.ray(at);

        self.to_ask = Some(Arc::new(Plumbs {
            number,
            things: vec![passed],
            lines: vec![Plumb {
                from: along.from,
                toward: along.toward,
                farthest: FARTHEST_BEHIND,
                climbs: 0.0,
                itself: None,
                passes: 0,
            }],
        }));
        self.waits = Some(Waits {
            number,
            asked,
            along,
            eye: camera.at,
            ahead: camera.toward,
        });
    }

    pub fn gives_up(&mut self) {
        *self = Self::default();
    }

    pub fn asks(&mut self) -> Option<Arc<Plumbs>> {
        mem::take(&mut self.to_ask)
    }

    pub fn hears(
        &mut self,
        sounded: &[Sounded],
        named: impl Fn(u32) -> Option<Id>,
        slot_of: impl Fn(&Id, u32) -> Option<String>,
    ) {
        for sounded in sounded {
            let Some(waits) = self.waits.take_if(|waits| waits.number == sounded.number) else {
                continue;
            };
            let found = match sounded.met.first() {
                Some(&Met::Something {
                    thing,
                    gap,
                    facing,
                    part,
                }) => named(thing).map(|id| {
                    let met = waits.along.point(gap);
                    let metres_ahead = (met - waits.eye).dot(waits.ahead.as_dvec3()) as f32;

                    let slot = part.and_then(|part| slot_of(&id, part));

                    Pointed {
                        id,
                        metres_ahead,
                        facing,
                        slot,
                    }
                }),

                Some(Met::Nothing | Met::IsNotThere) | None => None,
            };

            self.heard = Some((waits.asked, found));
        }
    }

    pub fn takes_what_was_behind(&mut self) -> Option<(Asked, Option<Pointed>)> {
        mem::take(&mut self.heard)
    }
}

#[cfg(test)]
mod tests {
    use egui::{Rect, pos2};
    use glam::{DVec3, Vec3};
    use laurus_render::{Exposure, Grading, Lens, Met, Shutter, Sounded, View};
    use laurus_scene::Id;

    use super::{Passing, closest_named};
    use crate::camera::Camera;

    fn id(text: &str) -> Id {
        Id::new(text).expect("an id")
    }

    #[test]
    fn what_a_line_met_is_named_as_the_deepest_entity_that_holds_it() {
        let ids = [id("house"), id("door"), id("tree")];
        let things = |of: &Id| match of.as_str() {
            "house" => vec![1, 2],
            "door" => vec![2],
            _ => vec![3],
        };

        assert_eq!(closest_named(&ids, things, 2), Some(id("door")));
        assert_eq!(closest_named(&ids, things, 1), Some(id("house")));
        assert_eq!(closest_named(&ids, things, 9), None);
    }

    fn camera() -> Camera {
        Camera::of(
            &View {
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
            },
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1000.0, 700.0)),
        )
    }

    #[test]
    fn a_line_through_the_press_passes_what_is_held_and_finds_what_is_behind() {
        let mut passing = Passing::default();

        passing.looks_behind((3, "asked"), (&camera(), pos2(500.0, 350.0)), vec![4, 9]);

        let asks = passing.asks().expect("a line");

        assert_eq!(asks.things, vec![vec![4, 9]]);
        assert_eq!(asks.lines[0].passes, 0);
        assert_eq!(passing.asks(), None);

        passing.hears(
            &[Sounded {
                number: 3,
                met: vec![Met::Something {
                    thing: 7,
                    gap: 5.0,
                    facing: Vec3::Z,
                    part: Some(2),
                }],
            }],
            |thing| (thing == 7).then(|| id("behind")),
            |of, part| (of == &id("behind")).then(|| format!("slot {part}")),
        );

        let (asked, found) = passing.takes_what_was_behind().expect("an answer");
        let found = found.expect("something behind");

        assert_eq!(asked, "asked");
        assert_eq!(found.id, id("behind"));
        assert_eq!(found.slot.as_deref(), Some("slot 2"));
        assert!((found.metres_ahead - 5.0).abs() < 1e-4, "{found:?}");
    }

    #[test]
    fn an_answer_to_an_older_line_is_left_unheard() {
        let mut passing = Passing::default();

        passing.looks_behind((3, ()), (&camera(), pos2(500.0, 350.0)), Vec::new());
        passing.hears(
            &[Sounded {
                number: 2,
                met: vec![Met::Nothing],
            }],
            |_| None,
            |_, _| None,
        );

        assert!(passing.takes_what_was_behind().is_none());
        assert!(passing.waits_for().is_some());
    }
}
