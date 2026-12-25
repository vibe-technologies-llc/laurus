use egui::{Rect, Ui};
use laurus_scene::{Channel, Keyed, Keys, MOST_OF_A_WEIGHT};

use super::{Clips, goes_to};
use crate::{
    along::{Scale, zoomed},
    bench::Bench,
    bending,
    clipping::{
        ADDS_A_KEY, BENDS_KEYS, Chosen, MOVES_KEYS, Sheet, Whose, in_seconds, keys_shown,
        thousandths, value_keyed,
    },
    glyph::Icon,
    look,
    panels::{
        bending::{Asked, Named, Plotted},
        inspector::AXES,
        timeline::{LEAST_SECONDS_ACROSS, NEAR_ENOUGH_TO_SNAP, whole_of},
    },
    timing::{exact, to_a_tenth},
};

pub const CHOOSE_A_JOINT: &str = "Choose a joint or a shape to see its values as curves";
pub const HOLDS_NO_CURVE: &str = "Pieces of a figure hold and are not drawn as curves";
pub const HAS_NO_KEYS: &str = "No keys yet of this";
pub const SHOWS_THE_ROWS: &str = "Show the rows";
const WEIGHED: [&str; 1] = ["Weight"];
const CHANNELS_NAMED: [(Channel, &str); 3] = [
    (Channel::Turn, "Turned"),
    (Channel::Place, "Moved"),
    (Channel::Size, "Size"),
];

impl Clips {
    pub(super) fn channels(&mut self, ui: &mut Ui) {
        for (channel, named) in CHANNELS_NAMED {
            if ui
                .selectable_label(self.channel == channel, named)
                .clicked()
            {
                self.channel = channel;
                self.graph.lets_go();
                self.graph.fits();
            }
        }
    }

    pub(super) fn curves_of_a_clip(
        &mut self,
        ui: &mut Ui,
        bench: &mut Bench,
        sheet: &Sheet,
        (scale, labels, area): (Scale, f32, Rect),
    ) {
        let Some(whose) = bench.clipping.whose_keys_are_set() else {
            self.graph.lets_go();
            look::nothing(ui, Icon::Key, CHOOSE_A_JOINT, "Its keys are bent there");

            return;
        };

        if matches!(whose, Whose::Piece(_)) {
            self.graph.lets_go();
            ui.vertical_centered(|ui| {
                ui.add_space(look::SECTION);
                ui.label(HOLDS_NO_CURVE);

                if ui.button(SHOWS_THE_ROWS).clicked() {
                    self.curves = false;
                }
            });

            return;
        }

        let channel = matches!(whose, Whose::Joint(_)).then_some(self.channel);
        let keys = sheet
            .clip
            .as_ref()
            .and_then(|clip| keys_shown(clip, &whose, self.channel))
            .filter(|keys| keys.count() > 0)
            .cloned();

        let Some(keys) = keys else {
            self.graph.lets_go();
            look::nothing(ui, Icon::Key, HAS_NO_KEYS, "Set one at the playhead");

            return;
        };

        let chosen = match &bench.clipping.chosen {
            Some(Chosen::Keys { whose: of, at }) if *of == whose || *of == Whose::All => {
                keys.iter().position(|key| thousandths(key.at) == *at)
            }

            _ => None,
        };
        let snaps = self.snaps;
        let playhead = bench.clipping.stands.then_some(bench.clipping.at);
        let near = f64::from(NEAR_ENOUGH_TO_SNAP) * scale.seconds_a_point;
        let moments = sheet.moments();
        let lasts = sheet.lasts;

        let settle = |at: f64, except: f64, shift: bool| {
            if snaps == shift {
                return exact(at);
            }

            moments
                .iter()
                .copied()
                .filter(|moment| thousandths(*moment) != thousandths(except))
                .chain(playhead)
                .chain([0.0, lasts])
                .filter(|edge| (edge - at).abs() <= near)
                .min_by(|one, other| (one - at).abs().total_cmp(&(other - at).abs()))
                .map_or_else(|| to_a_tenth(at), exact)
        };
        let sample = |at: f64| match channel {
            Some(channel) => value_keyed(&keys, channel, at),

            None => {
                value_keyed(&keys, Channel::Place, at).map(|values| values.map(within_a_weight))
            }
        };
        let axes: &[&str] = if channel.is_some() { &AXES } else { &WEIGHED };

        let plotted = Plotted {
            keys: &keys,
            turns: channel == Some(Channel::Turn),
            axes,
            sample: &sample,
            chosen,
            scale,
            snaps,
            settle: &settle,
        };

        let asked = self.graph.show(ui, &plotted, (labels, area));

        for asked in asked {
            self.does(ui, bench, sheet, (&whose, channel), (scale, asked));
        }
    }

    fn does(
        &mut self,
        ui: &Ui,
        bench: &mut Bench,
        sheet: &Sheet,
        (whose, channel): (&Whose, Option<Channel>),
        (scale, asked): (Scale, Asked),
    ) {
        let hand = bench.hand();

        match asked {
            Asked::Chooses(at) => bench.chooses_keys(whose.clone(), at),

            Asked::Writes {
                named,
                keys,
                chosen,
            } => {
                let deed = match named {
                    Named::Moves => MOVES_KEYS,
                    Named::Bends => BENDS_KEYS,
                    Named::Adds => ADDS_A_KEY,
                };
                let keys = held_within_bounds(&keys, channel);

                if !bench.plays {
                    let at = chosen.map(|at| in_seconds(thousandths(at)));

                    bench.writes_the_keys_of(deed, (whose, channel), keys, Some(hand));

                    if let Some(at) = at {
                        bench.chooses_keys(whose.clone(), at);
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

            Asked::Opens(at) => goes_to(bench, at.clamp(0.0, sheet.lasts)),
            Asked::Pans(by) => self.pans(whole_of(sheet.lasts), by),
            Asked::ZoomsAbout(x) => self.zooms(ui, scale, whole_of(sheet.lasts), x),

            Asked::ZoomsTime { about, times } => {
                let whole = whole_of(sheet.lasts);
                let now = self.across.unwrap_or(whole);

                if let Some(across) = zoomed(now, whole, LEAST_SECONDS_ACROSS, (about, times)) {
                    self.across = Some(across);
                }
            }
        }
    }
}

fn within_a_weight(weight: f64) -> f64 {
    weight.clamp(-MOST_OF_A_WEIGHT, MOST_OF_A_WEIGHT)
}

fn held_within_bounds(keys: &Keys, channel: Option<Channel>) -> Keys {
    bending::held_to(keys, |is| match (is, channel) {
        (Keyed::Three(three), Some(channel)) => Keyed::Three(channel.held(three)),
        (Keyed::Number(weight), None) => Keyed::Number(within_a_weight(weight)),
        (other, _) => other,
    })
}
