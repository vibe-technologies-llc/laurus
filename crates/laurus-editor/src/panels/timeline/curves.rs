use egui::{Rect, Ui};
use laurus_scene::{Id, Keyed, Keys, Kind};

use super::{NEAR_ENOUGH_TO_SNAP, Timeline, whole};
use crate::{
    along::{Scale, zoomed},
    bench::Bench,
    bending,
    glyph::Icon,
    look,
    panels::bending::{Asked, Named, Plotted},
    timing::{
        self, BENDS_A_KEY, KeyOfALane, MOVES_A_KEY, SETS_A_KEY, Track, exact, kind_of, to_a_tenth,
        writes_keys,
    },
};

pub const CHOOSE_A_LANE: &str = "Choose a lane to see its values as curves";
pub const HOLDS_NO_CURVE: &str = "Text and flags are not drawn as curves";
pub const HAS_NO_KEYS: &str = "No keys yet on this lane";
pub const SHOWS_THE_ROWS: &str = "Show the rows";
const COLOURS: [&str; 3] = ["Red", "Green", "Blue"];
const PLACES: [&str; 3] = ["X", "Y", "Z"];
const ALONE: [&str; 1] = ["Value"];

fn axes_named(keys: &Keys, kind: Option<Kind>) -> &'static [&'static str] {
    match (keys.get(0).map(|key| &key.is), kind) {
        (Some(Keyed::Three(_)), Some(Kind::Colour | Kind::Channels { .. })) => &COLOURS,
        (Some(Keyed::Three(_)), _) => &PLACES,
        _ => &ALONE,
    }
}

impl Timeline {
    pub(super) fn curves_of_a_lane(
        &mut self,
        ui: &mut Ui,
        bench: &mut Bench,
        timeline: &timing::Timeline,
        (scale, labels, area): (Scale, f32, Rect),
    ) {
        let lane = bench.key.as_ref().map(|key| key.lane.clone()).or_else(|| {
            bench.foremost.clone().filter(|id| {
                timeline
                    .rows
                    .iter()
                    .any(|row| row.track == Track::Lane(id.clone()))
            })
        });
        let held = lane.and_then(|lane| {
            timeline
                .rows
                .iter()
                .find(|row| row.track == Track::Lane(lane.clone()))
                .map(|row| (lane, row.keys.clone()))
        });

        let Some((lane, keys)) = held else {
            self.graph.lets_go();
            look::nothing(ui, Icon::Key, CHOOSE_A_LANE, "Its keys are bent there");

            return;
        };
        let keys = match keys {
            Ok(keys) => keys,

            Err(why) => {
                look::nothing(
                    ui,
                    Icon::Warning,
                    "Its keys cannot be read",
                    &why.to_string(),
                );

                return;
            }
        };

        if keys.count() == 0 {
            look::nothing(ui, Icon::Key, HAS_NO_KEYS, "Set one at the playhead");

            return;
        }

        if !bending::is_drawn(&keys) {
            self.offers_the_rows(ui);

            return;
        }

        let kind = bench.document.as_ref().and_then(|document| {
            let said = document
                .scene()
                .entities
                .get(&lane)?
                .part::<laurus_runtime::Lane>()?;

            kind_of(document, &said.sets)
        });
        let chosen = bench
            .key
            .as_ref()
            .filter(|key| key.lane == lane)
            .and_then(|key| key.within(&keys));
        let snaps = self.snaps;
        let playhead = self.stands.then_some(self.at);
        let near = f64::from(NEAR_ENOUGH_TO_SNAP) * scale.seconds_a_point;

        let settle = |at: f64, except: f64, shift: bool| {
            if snaps == shift {
                return exact(at);
            }

            timeline
                .edge_near(at, near, playhead, |id, key| *id == lane && key == except)
                .map_or_else(|| to_a_tenth(at), exact)
        };
        let sample = |at: f64| keys.held_at(at, kind).map(|is| bending::numbers_of(&is));

        let plotted = Plotted {
            keys: &keys,
            turns: false,
            axes: axes_named(&keys, kind),
            sample: &sample,
            chosen,
            scale,
            snaps,
            settle: &settle,
        };

        let asked = self.graph.show(ui, &plotted, (labels, area));

        for asked in asked {
            self.does(ui, bench, timeline, (&lane, kind), (scale, asked));
        }
    }

    fn offers_the_rows(&mut self, ui: &mut Ui) {
        ui.vertical_centered(|ui| {
            ui.add_space(look::SECTION);
            ui.label(HOLDS_NO_CURVE);

            if ui.button(SHOWS_THE_ROWS).clicked() {
                self.curves = false;
            }
        });
    }

    fn does(
        &mut self,
        ui: &Ui,
        bench: &mut Bench,
        timeline: &timing::Timeline,
        (lane, kind): (&Id, Option<Kind>),
        (scale, asked): (Scale, Asked),
    ) {
        let hand = bench.hand();

        match asked {
            Asked::Chooses(at) => bench.chooses_a_key(KeyOfALane::new(lane, at)),

            Asked::Writes {
                named,
                keys,
                chosen,
            } => {
                let deed = match named {
                    Named::Moves => MOVES_A_KEY,
                    Named::Bends => BENDS_A_KEY,
                    Named::Adds => SETS_A_KEY,
                };
                let keys = bending::held_to(&keys, |is| {
                    kind.and_then(|kind| Keyed::of(&kind.held(&is.value())))
                        .unwrap_or(is)
                });

                if let Some(document) = &mut bench.document
                    && !bench.plays
                {
                    writes_keys(document, deed, lane, &keys, Some(hand));

                    if let Some(at) = chosen {
                        bench.key = Some(KeyOfALane::new(lane, at));
                    }
                }
            }

            Asked::Releases => {
                if let Some(document) = &mut bench.document {
                    document.lets_go();
                }
            }

            Asked::GivesUp => {
                if let Some(document) = &mut bench.document {
                    document.takes_back(hand);
                }
            }

            Asked::Opens(at) => {
                self.stands = true;
                self.plays = false;
                self.at = exact(at.clamp(0.0, timeline.lasts));
            }

            Asked::Pans(by) => self.pans(whole(timeline), by),
            Asked::ZoomsAbout(x) => self.zooms(ui, scale, whole(timeline), x),

            Asked::ZoomsTime { about, times } => {
                let whole = whole(timeline);
                let now = self.across.unwrap_or(whole);

                if let Some(across) =
                    zoomed(now, whole, super::LEAST_SECONDS_ACROSS, (about, times))
                {
                    self.across = Some(across);
                }
            }
        }
    }
}
