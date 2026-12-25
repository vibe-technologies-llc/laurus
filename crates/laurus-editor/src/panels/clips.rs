pub mod curves;
pub mod rows;
pub mod side;
mod stepping;

use std::{slice, sync::Arc};

use egui::{Align, Button, Key as Pressed, Layout, RichText, Role, ScrollArea, Sense, Ui, vec2};
use laurus_runtime::Stage;
use laurus_scene::{Channel, MadeClip};

use crate::{
    along::{Scale, ZOOM_A_POINT_SCROLLED, held_within, zoomed},
    aloud,
    bench::Bench,
    clipping::{
        Chosen, MARKS_A_CLIP, MOVES_KEYS, SETS_KEYS, Sheet, Whose, adds_a_mark, changes_a_mark,
        in_seconds, moves_keys, moves_to, names_made_of, sets_a_weight, stands_kept, thousandths,
        wears_on, weight_shown,
    },
    document::Hand,
    glyph::Icon,
    log::with_its_causes,
    look::{self, Blank},
    panels::{
        bending::Graph,
        canvas::side::drawn_and_its_side,
        timeline::{
            FITS, LEAST_SECONDS_ACROSS, NEAR_ENOUGH_TO_SNAP, PAUSES, PLAYS, RULER_HIGH, SMOOTHS,
            SNAPS, headed, ruled, told, whole_of, width_of_the_labels,
        },
        viewport::Sight,
    },
    timing::{exact, to_a_tenth},
};

pub const STANDS: &str = "Show the model as it is at the playhead";
pub const SETS_A_KEY: &str = "Set a key of the selected joint, piece or shape at the playhead";
pub const ADDS_A_MARK: &str = "Add a mark at the playhead";
pub const ONLY_KEYED: &str = "Show only what has keys";
pub const MAKES_ONE_FROM_NOTHING: &str = "Make a clip from nothing";
pub const MAKES_ONE_FROM: &str = "Make one from";
pub const COPIES_IT: &str = "Make a copy of it";
pub const REMOVES_IT: &str = "Remove it";
pub const RULER: &str = "Moments of the clip";
pub const CURVES_VIEW: &str = "Show the values of the chosen joint or shape as curves";

#[derive(Clone, Debug, PartialEq)]
enum Held {
    Pans,
    Scrubs,

    Keys { whose: Whose, at: u32, from: f64 },

    Mark { mark: usize, stood: f64, from: f64 },
}

pub struct Clips {
    across: Option<[f64; 2]>,
    of: Option<(String, String)>,
    held: Option<Held>,
    nudged: Option<(Hand, u32)>,
    is_gone_through: bool,
    snaps: bool,
    only_keyed: bool,
    curves: bool,
    channel: Channel,
    graph: Graph,
}

impl Default for Clips {
    fn default() -> Self {
        Self {
            across: None,
            of: None,
            held: None,
            nudged: None,
            is_gone_through: false,
            snaps: true,
            only_keyed: false,
            curves: false,
            channel: Channel::Turn,
            graph: Graph::default(),
        }
    }
}

fn makes_one_from(ui: &mut Ui, bench: &mut Bench, stage: &Stage) {
    let clips = stage
        .clips_of(&bench.clipping.model)
        .map(|clips| Arc::clone(clips.as_it_came()));

    look::long_menu(ui, |ui| {
        for clip in clips.iter().flat_map(|came| &came.clips) {
            if ui.button(&clip.name).clicked() {
                bench.makes_a_clip(stage, Some(&clip.name), MadeClip::from_a_clip(&clip.name));
            }
        }
    });
}

impl Clips {
    #[cfg(test)]
    pub const fn shows_curves(&self) -> bool {
        self.curves
    }

    pub fn show(&mut self, ui: &mut Ui, bench: &mut Bench, sight: Option<&Sight<'_>>) {
        bench.clipping.is_looked_at();
        ui.spacing_mut().item_spacing.y = 0.0;

        let Some(stage) = sight.map(|sight| sight.stage) else {
            look::nothing(
                ui,
                Icon::Pose,
                "No scene open",
                "Clips of the models in a scene are made here",
            );

            return;
        };

        if bench.clipping.of.is_none() {
            look::nothing(
                ui,
                Icon::Pose,
                "Choose a model with joints",
                "Clips are made for it here, from its own or from nothing",
            );

            return;
        }

        let Some(sheet) = Sheet::of(bench, stage) else {
            self.offers_a_clip(ui, bench, stage);

            return;
        };

        let of = Some((sheet.opened.model.clone(), sheet.opened.clip.clone()));

        if self.of != of {
            self.of = of;
            self.across = None;
            self.held = None;
            self.graph.lets_go();
            self.graph.fits();
        }

        self.head(ui, bench, stage, &sheet);
        look::rule(ui);

        bench.clipping.channel_shown = self.curves.then_some(self.channel);

        if sheet.clip.is_none() {
            let why = sheet.refused.as_ref().map_or_else(
                || "It is being read".to_owned(),
                |why| with_its_causes(why.as_ref()),
            );

            look::nothing(ui, Icon::Warning, "This clip cannot be opened", &why);

            return;
        }

        let [mut drawn, mut beside] = drawn_and_its_side(ui);

        self.body(&mut drawn, bench, stage, &sheet);

        let shown = self.curves.then_some(self.channel);

        side::show(&mut beside, bench, stage, (&sheet, shown));
    }

    fn offers_a_clip(&self, ui: &mut Ui, bench: &mut Bench, stage: &Stage) {
        let told = Blank {
            icon: Some(Icon::Pose),
            title: "No clip made for this model yet",
            line: "One is cut, looped, mirrored and posed over a clip of the model, or begun from nothing",
        };

        look::blank(ui, told, |ui| {
            ui.horizontal(|ui| {
                if look::primary(ui, true, Button::new(MAKES_ONE_FROM_NOTHING)).clicked() {
                    bench.makes_a_clip_from_nothing(stage);
                }

                ui.menu_button(MAKES_ONE_FROM, |ui| makes_one_from(ui, bench, stage));
            });
        });
    }

    fn head(&mut self, ui: &mut Ui, bench: &mut Bench, stage: &Stage, sheet: &Sheet) {
        look::head(ui, |ui| {
            ui.spacing_mut().item_spacing.x = look::TIGHT;

            if !bench.plays {
                self.watching(ui, bench);
                ui.add_space(look::GAP);
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if look::icon_button(ui, Icon::Region, FITS)
                    .on_hover_text(FITS)
                    .clicked()
                {
                    self.across = None;
                    self.graph.fits();
                }

                if look::icon_toggle(ui, Icon::Slope, CURVES_VIEW, self.curves)
                    .on_hover_text(CURVES_VIEW)
                    .clicked()
                {
                    self.curves = !self.curves;
                    self.graph.lets_go();
                }

                let smooths = ui
                    .add_enabled_ui(bench.has_a_key_chosen(), |ui| {
                        look::icon_button(ui, Icon::Smooth, SMOOTHS).on_hover_text(SMOOTHS)
                    })
                    .inner
                    .clicked();

                if smooths {
                    bench.smooths_the_chosen_key();
                }

                for (icon, said, is_on) in [
                    (Icon::Grid, SNAPS, &mut self.snaps),
                    (Icon::List, ONLY_KEYED, &mut self.only_keyed),
                ] {
                    if look::icon_toggle(ui, icon, said, *is_on)
                        .on_hover_text(said)
                        .clicked()
                    {
                        *is_on = !*is_on;
                    }
                }

                let marks = look::icon_button(ui, Icon::Flag, ADDS_A_MARK)
                    .on_hover_text(ADDS_A_MARK)
                    .clicked();

                if marks {
                    marks_the_playhead(bench);
                }

                let sets = ui
                    .add_enabled_ui(bench.clipping.whose_keys_are_set().is_some(), |ui| {
                        look::icon_button(ui, Icon::Key, SETS_A_KEY).on_hover_text(SETS_A_KEY)
                    })
                    .inner
                    .clicked();

                if sets {
                    let at = bench.clipping.at;

                    sets_keys(bench, stage, at);
                }

                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    names(ui, bench, stage, sheet);

                    if self.curves && bench.clipping.joint.is_some() {
                        self.channels(ui);
                    }
                });
            });
        });
    }

    fn watching(&self, ui: &mut Ui, bench: &mut Bench) {
        let clipping = &mut bench.clipping;
        let (icon, said) = if clipping.plays {
            (Icon::Pause, PAUSES)
        } else {
            (Icon::Play, PLAYS)
        };

        let is_over = ui.rect_contains_pointer(ui.clip_rect()) || self.is_gone_through;
        let types = ui.ctx().text_edit_focused();

        let asks_by_key = is_over
            && !types
            && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, Pressed::Space));

        if look::icon_toggle(ui, icon, said, clipping.plays)
            .on_hover_text(said)
            .clicked()
            || asks_by_key
        {
            clipping.plays = !clipping.plays;
            clipping.stands |= clipping.plays;
        }

        if look::icon_toggle(ui, Icon::Pose, STANDS, clipping.stands)
            .on_hover_text(STANDS)
            .clicked()
        {
            clipping.stands = !clipping.stands;
            clipping.plays = false;
        }
    }

    fn body(&mut self, ui: &mut Ui, bench: &mut Bench, stage: &Stage, sheet: &Sheet) {
        let whole = whole_of(sheet.lasts);
        let at = bench.clipping.at;

        if bench.clipping.plays
            && let Some([from, to]) = self.across
            && !(from..=to).contains(&at)
        {
            self.across = Some(held_within(
                [at, at + to - from],
                whole,
                LEAST_SECONDS_ACROSS,
            ));
        }

        let across = self.across.unwrap_or(whole);
        let (bar, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), RULER_HIGH), Sense::hover());
        let labels = width_of_the_labels(bar.width());

        let (said_in, ruler) = bar.split_left_right_at_x(bar.left() + labels);
        let scale = Scale::of(across, ruler.with_max_x(ruler.right() - look::PAD));
        let joins_over = sheet.clip.as_ref().map_or(0.0, |clip| clip.joins_over);

        ruled(ui, ruler, scale, (sheet.lasts, joins_over));
        look::figure(
            ui,
            said_in.shrink2(vec2(look::PAD, 0.0)),
            &told(at),
            if bench.clipping.stands {
                look::TEXT
            } else {
                look::DIM
            },
        );

        let scrubbed = ui.interact(ruler, ui.scope_id().with("ruler"), Sense::click_and_drag());

        look::named_as(ui, &scrubbed, Role::Slider, RULER);
        self.is_gone_through = scrubbed.has_focus();
        self.takes_the_ruler(ui, &scrubbed, scale, whole);
        self.steps_along_the_ruler(ui, bench, (&scrubbed, ruler), sheet.lasts);
        look::rule(ui);

        let shown_in = ui.available_rect_before_wrap();

        if self.curves {
            self.curves_of_a_clip(ui, bench, sheet, (scale, labels, shown_in));
        } else {
            ScrollArea::vertical()
                .id_salt("joints")
                .auto_shrink(false)
                .scroll_source(egui::scroll_area::ScrollSource {
                    scroll_bar: true,
                    drag: egui::scroll_area::DragScroll::Never,
                    mouse_wheel: false,
                })
                .show(ui, |ui| {
                    self.rows(ui, bench, (stage, sheet), (scale, labels, shown_in));
                });
        }

        self.goes_on_with_what_is_held(ui, bench, sheet, scale);

        if bench.clipping.stands {
            headed(
                ui,
                (ruler, shown_in),
                scale.at(bench.clipping.at),
                look::BRIGHT,
            );
        }
    }

    fn takes_the_ruler(&mut self, ui: &Ui, ruler: &egui::Response, scale: Scale, whole: [f64; 2]) {
        let (pointer, pressed) = ui.input(|input| {
            (
                input.pointer.interact_pos(),
                input.pointer.primary_pressed(),
            )
        });
        let Some(pointer) = pointer.filter(|_| ruler.contains_pointer()) else {
            return;
        };

        if pressed && ruler.is_pointer_button_down_on() {
            aloud::is_pressed_into(ruler);
            self.held = Some(Held::Scrubs);
        }

        self.zooms(ui, scale, whole, pointer.x);
    }

    fn zooms(&mut self, ui: &Ui, scale: Scale, whole: [f64; 2], about: f32) {
        let now = self.across.unwrap_or(whole);
        let (scrolled, pinched) =
            ui.input(|input| (input.smooth_scroll_delta(), input.zoom_delta()));

        let times = f64::from((scrolled.y * ZOOM_A_POINT_SCROLLED).exp() * pinched);

        if times != 1.0 {
            if let Some(across) = zoomed(
                now,
                whole,
                LEAST_SECONDS_ACROSS,
                (scale.seconds(about), times),
            ) {
                self.across = Some(across);
            }
        } else if scrolled.x != 0.0 {
            self.pans(whole, -f64::from(scrolled.x) * scale.seconds_a_point);
        }
    }

    fn pans(&mut self, whole: [f64; 2], by: f64) {
        let now = self.across.unwrap_or(whole);

        self.across = Some(held_within(
            now.map(|end| end + by),
            whole,
            LEAST_SECONDS_ACROSS,
        ));
    }

    fn settled(
        &self,
        ui: &Ui,
        (sheet, playhead): (&Sheet, Option<f64>),
        (at, scale): (f64, Scale),
        but: Option<u32>,
    ) -> f64 {
        if self.snaps == ui.input(|input| input.modifiers.shift) {
            return exact(at);
        }

        let near = f64::from(NEAR_ENOUGH_TO_SNAP) * scale.seconds_a_point;
        let marks = sheet
            .clip
            .iter()
            .flat_map(|clip| clip.marks.iter().map(|mark| mark.seconds));

        sheet
            .moments()
            .into_iter()
            .chain(marks)
            .filter(|moment| Some(thousandths(*moment)) != but)
            .chain(playhead)
            .chain([0.0, sheet.lasts])
            .filter(|edge| (edge - at).abs() <= near)
            .min_by(|one, other| (one - at).abs().total_cmp(&(other - at).abs()))
            .map_or_else(|| to_a_tenth(at), exact)
    }

    fn goes_on_with_what_is_held(
        &mut self,
        ui: &Ui,
        bench: &mut Bench,
        sheet: &Sheet,
        scale: Scale,
    ) {
        let Some(held) = self.held.clone() else {
            return;
        };
        let (pointer, delta, down, gives_up, is_moved) = ui.input(|input| {
            (
                input.pointer.interact_pos(),
                input.pointer.delta(),
                input.pointer.primary_down(),
                input.key_pressed(Pressed::Escape),
                input.pointer.is_decidedly_dragging(),
            )
        });

        if gives_up {
            let hand = bench.hand();

            if let Some(document) = &mut bench.document {
                document.takes_back(hand);
            }

            self.held = None;

            return;
        }

        if let Some(pointer) = pointer {
            let at = scale.seconds(pointer.x);
            let playhead = bench.clipping.stands.then_some(bench.clipping.at);

            match held {
                Held::Pans => {
                    self.pans(
                        whole_of(sheet.lasts),
                        -f64::from(delta.x) * scale.seconds_a_point,
                    );
                }

                Held::Scrubs => {
                    let to = self.settled(ui, (sheet, None), (at, scale), None);

                    goes_to(bench, to.clamp(0.0, sheet.lasts));
                }

                Held::Keys {
                    whose,
                    at: was,
                    from,
                } if is_moved => {
                    let to = self.settled(
                        ui,
                        (sheet, playhead),
                        (in_seconds(was) + at - from, scale),
                        Some(was),
                    );

                    moves_the_keys(bench, &whose, was, to);
                }

                Held::Mark { mark, stood, from } if is_moved => {
                    let to = self.settled(
                        ui,
                        (sheet, playhead),
                        (stood + at - from, scale),
                        Some(thousandths(stood)),
                    );

                    moves_the_mark(bench, mark, to);
                }

                Held::Keys { .. } | Held::Mark { .. } => {}
            }
        }

        if !down {
            if let Some(document) = &mut bench.document {
                document.lets_go();
            }

            self.held = None;
        }
    }
}

fn goes_to(bench: &mut Bench, at: f64) {
    bench.clipping.at = exact(at);
    bench.clipping.stands = true;
    bench.clipping.plays = false;
}

fn moves_the_keys(bench: &mut Bench, whose: &Whose, at: u32, to: f64) {
    let to = moves_to(to);

    bench.changes_the_clip_by_hand(MOVES_KEYS, |clip| moves_keys(clip, whose, at, to));
    bench.chooses_keys(whose.clone(), to);
}

fn moves_the_mark(bench: &mut Bench, mark: usize, to: f64) {
    bench.changes_the_clip_by_hand(MARKS_A_CLIP, |clip| {
        changes_a_mark(clip, mark, |mark| mark.seconds = to);
    });
    bench.clipping.chosen = Some(Chosen::Mark(mark));
}

fn marks_the_playhead(bench: &mut Bench) {
    let at = bench.clipping.at;
    let mut added = None;

    bench.changes_the_clip(MARKS_A_CLIP, |clip| added = adds_a_mark(clip, at));
    bench.clipping.chosen = added.map(Chosen::Mark);
}

fn sets_keys(bench: &mut Bench, stage: &Stage, at: f64) {
    let Some(whose) = bench.clipping.whose_keys_are_set() else {
        return;
    };

    if bench.keeps_the_posed_still() {
        return;
    }

    let beneath = bench.beneath_the_keys(stage);
    let rig = stage
        .clips_of(&bench.clipping.model)
        .map(|clips| Arc::clone(clips.as_it_came()));

    bench.changes_the_clip(SETS_KEYS, |clip| match (&whose, &rig) {
        (Whose::Joint(joint), _) => {
            stands_kept(clip, slice::from_ref(joint), at, beneath.as_ref());
        }

        (Whose::Piece(piece), Some(rig)) => wears_on(clip, rig, piece, at),

        (Whose::Shape(shape), _) => {
            let under = beneath
                .as_ref()
                .and_then(|beneath| beneath.weight(shape, at));
            let weight = weight_shown(clip, shape, at, under);

            sets_a_weight(clip, shape, at, weight);
        }

        _ => {}
    });
    bench.chooses_keys(whose, at);
    goes_to(bench, at);
}

fn names(ui: &mut Ui, bench: &mut Bench, stage: &Stage, sheet: &Sheet) {
    let Some(document) = &bench.document else {
        return;
    };
    let all = names_made_of(document, stage, &sheet.opened.model);
    let mut opens = None;

    look::flat(ui, |ui| {
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);

        ui.menu_button(&sheet.opened.clip, |ui| {
            look::long_menu(ui, |ui| {
                for named in &all {
                    let is_chosen = named.name == sheet.opened.clip;
                    let colour = if named.is_broken {
                        look::WARNING
                    } else {
                        look::TEXT
                    };
                    let said = RichText::new(&named.name).color(colour);

                    if ui.selectable_label(is_chosen, said).clicked() {
                        opens = Some(named.name.clone());
                    }
                }
            });

            ui.separator();

            if ui.button(MAKES_ONE_FROM_NOTHING).clicked() {
                bench.makes_a_clip_from_nothing(stage);
            }

            look::submenu(ui, MAKES_ONE_FROM, |ui| makes_one_from(ui, bench, stage));

            if let Some(clip) = &sheet.clip {
                if ui.button(COPIES_IT).clicked() {
                    bench.makes_a_clip(stage, Some(&sheet.opened.clip), MadeClip::clone(clip));
                }

                if ui.button(REMOVES_IT).clicked() {
                    bench.removes_the_clip();
                }
            }
        });
    });

    if let Some(clip) = opens {
        bench.clipping.opens(&clip);
    }
}
