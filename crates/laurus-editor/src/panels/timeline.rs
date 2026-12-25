pub mod curves;
mod lanes;
mod laying;
mod stepping;

use std::{collections::BTreeSet, time::Duration};

use egui::{
    Align, Color32, FontId, Key as Pressed, Layout, Rect, Role, ScrollArea, Sense, Ui, pos2, vec2,
};
use laurus_render::View;
use laurus_runtime::{Moment, Stage};
use laurus_scene::{FARTHEST_SWING, Id, Keys};

pub use self::lanes::{PITCH, diamond, past_the_end, said_of_a_way};
use self::laying::adds;
use crate::{
    along::{Scale, ZOOM_A_POINT_SCROLLED, held_within, zoomed},
    aloud,
    bench::{Ask, Bench},
    glyph::Icon,
    look::{self, Blank},
    panels::{bending::Graph, viewport::Sight},
    timing::{
        self, Bar, Edge, KeyOfALane, Recordings, Track, cuts_in_a_key, cutscene_of, cutscenes,
        exact, lays, makes_a_cutscene, to_a_tenth, value_at,
    },
};

pub const PLAYS: &str = "Play it in the view (Space)";
pub const PAUSES: &str = "Pause (Space)";
pub const STANDS_AT_THE_MOMENT: &str = "Show the scene as it is at the playhead";
pub const LOOKS_THROUGH: &str = "Look through the shots";
pub const SNAPS: &str = "Snap to edges and tenths of a second (Shift turns it round)";
pub const GOES_BACK: &str = "Go back to the story";
pub const FITS: &str = "Fit it in the view";
pub const ADDS: &str = "Add at the playhead";
pub const SETS_A_KEY: &str = "Set a key of the selected lane at the playhead";
pub const MAKES_A_CUTSCENE: &str = "Make a cutscene";
pub const CURVES_VIEW: &str = "Show the values of the chosen lane as curves";
pub const SMOOTHS: &str = "Smooth the value through the chosen key";
pub const FILMS_IT: &str = "Film it into a file…";
pub const STOPS_FILMING: &str = "Stop filming and leave nothing of it";
pub const RULER: &str = "Moments of the cutscene";
pub const RULER_HIGH: f32 = 20.0;
pub const HANDLES_NAMED: [&str; 4] = ["x1", "y1", "x2", "y2"];
pub const LEAST_SECONDS_ACROSS: f64 = 0.1;
const PAST_THE_END: f64 = 1.04;
const BEFORE_THE_START: f64 = 0.01;
const LABEL_SHARE: f32 = 0.22;
const LABEL_LEAST: f32 = 96.0;
const LABEL_MOST: f32 = 208.0;
pub const NEAR_ENOUGH_TO_SNAP: f32 = 6.0;
const NEAR_AN_EDGE: f32 = 5.0;

#[derive(Clone, Debug, PartialEq)]
enum Held {
    Pans,
    Scrubs,
    End,
    Bars {
        grabbed: f64,
        from: f64,
        stood: Vec<(Id, f64)>,
    },
    Edge {
        bar: Bar,
        edge: Edge,
        from: f64,
    },
    Key {
        lane: Id,
        keys: Keys,
        key: usize,
        from: f64,
    },
}

pub struct Timeline {
    pub is_shown: bool,
    read: Option<(Id, u64, timing::Timeline)>,
    across: Option<[f64; 2]>,
    held: Option<Held>,
    is_gone_through: bool,
    at: f64,
    stands: bool,
    plays: bool,
    looks: bool,
    snaps: bool,
    stood: Option<View>,
    recordings: Recordings,
    is_reading: bool,
    curves: bool,
    graph: Graph,
    has_heard_anew: bool,
}

impl Default for Timeline {
    fn default() -> Self {
        Self {
            is_shown: false,
            read: None,
            across: None,
            held: None,
            is_gone_through: false,
            at: 0.0,
            stands: false,
            plays: false,
            looks: true,
            snaps: true,
            stood: None,
            recordings: Recordings::new(),
            is_reading: false,
            curves: false,
            graph: Graph::default(),
            has_heard_anew: false,
        }
    }
}

pub fn range_of_a_handle(handle: usize) -> std::ops::RangeInclusive<f64> {
    if handle % 2 == 0 {
        0.0..=1.0
    } else {
        -FARTHEST_SWING..=FARTHEST_SWING
    }
}

pub fn whole_of(lasts: f64) -> [f64; 2] {
    let long = lasts.max(LEAST_SECONDS_ACROSS);

    [-long * BEFORE_THE_START, long * PAST_THE_END]
}

fn whole(timeline: &timing::Timeline) -> [f64; 2] {
    let last = timeline
        .bars()
        .map(|bar| bar.to)
        .fold(timeline.lasts, f64::max);

    whole_of(last)
}

pub fn width_of_the_labels(width: f32) -> f32 {
    (width * LABEL_SHARE).clamp(LABEL_LEAST, LABEL_MOST).round()
}

pub fn told(seconds: f64) -> String {
    let hundredths = (seconds * 100.0).round() as u64;
    let [minutes, seconds, hundredths] =
        [hundredths / 6000, hundredths / 100 % 60, hundredths % 100];

    if minutes == 0 {
        format!("{seconds}.{hundredths:02} s")
    } else {
        format!("{minutes}:{seconds:02}.{hundredths:02}")
    }
}

fn tick(seconds: f64, between: f64) -> String {
    let digits = if between >= 1.0 {
        0
    } else if between >= 0.1 {
        1
    } else {
        2
    };

    if seconds >= 60.0 {
        let minutes = (seconds / 60.0).floor();
        let left = seconds - minutes * 60.0;
        let wide = if digits == 0 { 2 } else { digits + 3 };

        format!("{minutes}:{left:0wide$.digits$}")
    } else {
        format!("{seconds:.digits$} s")
    }
}

fn films(ui: &mut Ui, bench: &mut Bench, cutscene: &Id) {
    let is_going = bench.filming.going_into().is_some();
    let (icon, said) = if is_going {
        (Icon::Stop, STOPS_FILMING)
    } else {
        (Icon::Picture, FILMS_IT)
    };

    let is_asked = ui
        .add_enabled_ui(!bench.filming.is_stopping(), |ui| {
            look::icon_button(ui, icon, said).on_hover_text(said)
        })
        .inner
        .clicked();

    if !is_asked {
        return;
    }

    if is_going {
        bench.filming.stops();
    } else {
        bench.asks.push(Ask::Film(cutscene.clone()));
    }
}

fn goes_back_to_the_story(ui: &mut Ui, bench: &mut Bench, cutscene: &Id) {
    if bench.storying.left_for.as_ref() != Some(cutscene) {
        return;
    }

    let Some(file) = bench.storying.open.clone() else {
        return;
    };

    if look::icon_button(ui, Icon::Talk, GOES_BACK)
        .on_hover_text(GOES_BACK)
        .clicked()
    {
        bench.storying.left_for = None;
        bench.asks.push(Ask::OpenStory(file));
    }

    ui.add_space(look::GAP);
}

impl Timeline {
    pub const fn goes_on(&mut self, passed: Duration) {
        let Some((.., timeline)) = &self.read else {
            return;
        };

        if !self.plays || !self.is_shown {
            self.plays = false;

            return;
        }

        self.at += passed.as_secs_f64();

        if self.at >= timeline.lasts {
            self.at = timeline.lasts;
            self.plays = false;
        }
    }

    pub const fn is_reading(&self) -> bool {
        self.is_shown && (self.is_reading || self.has_heard_anew)
    }

    pub fn files_played(&self) -> BTreeSet<String> {
        self.read
            .as_ref()
            .filter(|_| self.is_shown)
            .map(|(.., timeline)| timeline.files_played())
            .unwrap_or_default()
    }

    pub fn takes_what_was_read(&mut self, recordings: &Recordings, are_all_read: bool) {
        self.is_reading = !are_all_read;

        if *recordings != self.recordings {
            self.recordings.clone_from(recordings);
            self.has_heard_anew = true;
        }
    }

    pub fn stands_on(&mut self, stage: &mut Stage) {
        let moment = self
            .read
            .as_ref()
            .filter(|_| self.is_shown && self.stands)
            .map(|(cutscene, ..)| Moment {
                cutscene: cutscene.clone(),
                seconds: self.at,
                goes: self.plays,
                is_looked_through: self.looks,
            });

        stage.stands_at_a_moment(moment);
    }

    pub const fn holds_still(&mut self) {
        self.plays = false;
    }

    pub fn stood_before(&self, view: View) -> View {
        self.stood.unwrap_or(view)
    }

    pub fn looks_through(
        &mut self,
        (stage, plays): (&Stage, bool),
        view: View,
        (stands_at, is_flying): (Option<View>, bool),
    ) -> Option<View> {
        if plays {
            self.stood = None;

            return stands_at;
        }

        let moved = stands_at.or(is_flying.then_some(view));

        if let (Some(before), Some(moved)) = (self.stood, moved) {
            self.stood = None;
            self.looks = false;

            return Some(if moved.vertical_field == view.vertical_field {
                View {
                    vertical_field: before.vertical_field,
                    exposure: before.exposure,
                    white: before.white,
                    grade: before.grade,
                    ..moved.without_a_lens()
                }
            } else {
                moved
            });
        }

        let stood = self.stood.or(stands_at).unwrap_or(view);
        let filmed = (self.is_shown && self.stands && self.looks)
            .then(|| stage.filmed_at_the_moment(stood))
            .flatten();

        if filmed.is_some() {
            self.stood = Some(stood);

            return filmed;
        }

        self.stood.take().or(stands_at)
    }

    #[cfg(test)]
    pub const fn at(&self) -> Option<f64> {
        if self.stands { Some(self.at) } else { None }
    }

    #[cfg(test)]
    pub fn bar(&self, id: &Id) -> Option<[f64; 2]> {
        let (.., timeline) = self.read.as_ref()?;

        timeline.bar(id).map(|bar| [bar.from, bar.to])
    }

    #[cfg(test)]
    pub const fn shows_curves(&self) -> bool {
        self.curves
    }

    #[cfg(test)]
    pub const fn looks(&self) -> bool {
        self.looks && self.stood.is_some()
    }

    fn follows(&mut self, bench: &Bench) -> Option<timing::Timeline> {
        let document = bench.document.as_ref()?;
        let shown = self.read.as_ref().map(|(cutscene, ..)| cutscene);

        let cutscene = bench
            .foremost
            .as_ref()
            .and_then(|foremost| cutscene_of(document, foremost))
            .or_else(|| cutscene_of(document, shown?))
            .or_else(|| cutscenes(document).next().map(|(id, _)| id.clone()));

        let Some(cutscene) = cutscene else {
            self.read = None;
            self.lets_go();

            return None;
        };

        if shown != Some(&cutscene) {
            self.lets_go();
            self.across = None;
            self.at = 0.0;
        }

        let revision = document.revision();

        let has_heard_anew = std::mem::take(&mut self.has_heard_anew);

        if let Some((of, read_at, timeline)) = self.read.take()
            && !has_heard_anew
            && of == cutscene
            && read_at == revision
        {
            return Some(timeline);
        }

        timing::Timeline::of(document, &cutscene, &self.recordings)
    }

    fn lets_go(&mut self) {
        self.held = None;
        self.graph.lets_go();
        self.plays = false;
        self.stands = false;
    }

    pub fn show(&mut self, ui: &mut Ui, bench: &mut Bench, sight: Option<&Sight<'_>>) {
        self.is_shown = true;
        ui.spacing_mut().item_spacing.y = 0.0;

        let read_at = bench.document.as_ref().map(|document| document.revision());
        let Some(read_at) = read_at else {
            self.read = None;
            self.lets_go();
            look::nothing(
                ui,
                Icon::Timeline,
                "No scene open",
                "A cutscene of a scene is laid out here",
            );

            return;
        };

        let Some(timeline) = self.follows(bench) else {
            let told = Blank {
                icon: Some(Icon::Timeline),
                title: "No cutscene in the scene yet",
                line: "Shots, acts, cues, lines and prompts are laid along the time of one",
            };
            let is_asked = look::blank(ui, told, |ui| {
                look::primary(ui, true, egui::Button::new(MAKES_A_CUTSCENE)).clicked()
            });

            if is_asked && let Some(id) = bench.document.as_mut().and_then(makes_a_cutscene) {
                bench.choose(&id, false);
            }

            return;
        };

        if bench.plays {
            self.lets_go();
        }

        let live = sight
            .filter(|_| bench.plays)
            .and_then(|sight| sight.stage.rolls_at(&timeline.cutscene));

        self.head(ui, bench, &timeline, sight);
        look::rule(ui);
        self.body(ui, bench, &timeline, (sight, live));

        self.read = Some((timeline.cutscene.clone(), read_at, timeline));
    }

    fn head(
        &mut self,
        ui: &mut Ui,
        bench: &mut Bench,
        timeline: &timing::Timeline,
        sight: Option<&Sight<'_>>,
    ) {
        look::head(ui, |ui| {
            ui.spacing_mut().item_spacing.x = look::TIGHT;

            goes_back_to_the_story(ui, bench, &timeline.cutscene);

            if !bench.plays {
                self.watching(ui, timeline);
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
                    .add_enabled_ui(bench.key.is_some(), |ui| {
                        look::icon_button(ui, Icon::Smooth, SMOOTHS).on_hover_text(SMOOTHS)
                    })
                    .inner
                    .clicked();

                if smooths {
                    bench.smooths_the_chosen_key();
                }

                films(ui, bench, &timeline.cutscene);

                if look::icon_toggle(ui, Icon::Grid, SNAPS, self.snaps)
                    .on_hover_text(SNAPS)
                    .clicked()
                {
                    self.snaps = !self.snaps;
                }

                let lane = bench
                    .foremost
                    .clone()
                    .filter(|id| timeline.keys_of(id).is_some());
                let sets = ui
                    .add_enabled_ui(lane.is_some(), |ui| {
                        look::icon_button(ui, Icon::Key, SETS_A_KEY).on_hover_text(SETS_A_KEY)
                    })
                    .inner
                    .clicked();

                if let Some(lane) = lane.filter(|_| sets) {
                    sets_a_key(bench, timeline, &lane, self.at);
                }

                look::icon_menu(ui, Icon::Add, ADDS, |ui| {
                    if let Some(add) = look::long_menu(ui, |ui| adds(ui, bench, timeline, sight)) {
                        add.does(bench, timeline, self.at);
                    }
                })
                .on_hover_text(ADDS);

                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    names(ui, bench, timeline);
                });
            });
        });
    }

    fn watching(&mut self, ui: &mut Ui, timeline: &timing::Timeline) {
        let (icon, said) = if self.plays {
            (Icon::Pause, PAUSES)
        } else {
            (Icon::Play, PLAYS)
        };
        let is_over = ui.rect_contains_pointer(ui.clip_rect()) || self.is_gone_through;
        let types = ui.ctx().text_edit_focused();

        let asks_by_key = is_over
            && !types
            && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, Pressed::Space));

        if look::icon_toggle(ui, icon, said, self.plays)
            .on_hover_text(said)
            .clicked()
            || asks_by_key
        {
            self.plays = !self.plays;
            self.stands |= self.plays;

            if self.plays && self.at >= timeline.lasts {
                self.at = 0.0;
            }
        }

        if look::icon_toggle(ui, Icon::Film, STANDS_AT_THE_MOMENT, self.stands)
            .on_hover_text(STANDS_AT_THE_MOMENT)
            .clicked()
        {
            self.stands = !self.stands;
            self.plays = false;
        }

        if look::icon_toggle(ui, Icon::Camera, LOOKS_THROUGH, self.looks)
            .on_hover_text(LOOKS_THROUGH)
            .clicked()
        {
            self.looks = !self.looks;
            self.stands |= self.looks;
        }
    }

    fn body(
        &mut self,
        ui: &mut Ui,
        bench: &mut Bench,
        timeline: &timing::Timeline,
        (sight, live): (Option<&Sight<'_>>, Option<f64>),
    ) {
        let whole = whole(timeline);

        if self.plays
            && let Some([from, to]) = self.across
            && !(from..=to).contains(&self.at)
        {
            self.across = Some(held_within(
                [self.at, self.at + to - from],
                whole,
                LEAST_SECONDS_ACROSS,
            ));
        }

        let across = self.across.unwrap_or(whole);

        let (bar, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), RULER_HIGH), Sense::hover());
        let labels = width_of_the_labels(bar.width());
        let split = |rect: Rect| rect.split_left_right_at_x(rect.left() + labels);

        let (said_in, ruler) = split(bar);
        let scale = Scale::of(across, ruler.with_max_x(ruler.right() - look::PAD));
        let playhead = live.or_else(|| self.stands.then_some(self.at));

        ruled(ui, ruler, scale, (timeline.lasts, timeline.comes_back_over));
        look::figure(
            ui,
            said_in.shrink2(vec2(look::PAD, 0.0)),
            &told(playhead.unwrap_or(self.at)),
            if playhead.is_some() {
                look::TEXT
            } else {
                look::DIM
            },
        );

        let scrubbed = ui.interact(ruler, ui.scope_id().with("ruler"), Sense::click_and_drag());

        look::named_as(ui, &scrubbed, Role::Slider, RULER);
        self.is_gone_through = scrubbed.has_focus();
        self.takes_the_ruler(ui, &scrubbed, scale, timeline);
        self.steps_along_the_ruler(ui, bench, (&scrubbed, ruler), timeline);
        look::rule(ui);

        let shown_in = ui.available_rect_before_wrap();

        if self.curves {
            self.curves_of_a_lane(ui, bench, timeline, (scale, labels, shown_in));
        } else {
            ScrollArea::vertical()
                .id_salt("tracks")
                .auto_shrink(false)
                .scroll_source(egui::scroll_area::ScrollSource {
                    scroll_bar: true,
                    drag: egui::scroll_area::DragScroll::Never,
                    mouse_wheel: false,
                })
                .show(ui, |ui| {
                    self.tracks(ui, bench, timeline, (scale, labels, shown_in), sight);
                });
        }

        self.goes_on_with_what_is_held(ui, bench, timeline, scale);

        if let Some(at) = playhead {
            let colour = if live.is_some() {
                look::SUCCESS
            } else {
                look::BRIGHT
            };

            headed(ui, (ruler, shown_in), scale.at(at), colour);
        }
    }

    fn takes_the_ruler(
        &mut self,
        ui: &Ui,
        ruler: &egui::Response,
        scale: Scale,
        timeline: &timing::Timeline,
    ) {
        let (pointer, pressed) = ui.input(|input| {
            (
                input.pointer.interact_pos(),
                input.pointer.primary_pressed(),
            )
        });
        let Some(pointer) = pointer.filter(|_| ruler.contains_pointer()) else {
            return;
        };
        let is_at_the_end = (scale.at(timeline.lasts) - pointer.x).abs() <= NEAR_AN_EDGE;

        if is_at_the_end {
            ui.set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }

        if pressed && ruler.is_pointer_button_down_on() {
            aloud::is_pressed_into(ruler);
            self.held = Some(if is_at_the_end {
                Held::End
            } else {
                Held::Scrubs
            });
        }

        self.zooms(ui, scale, whole(timeline), pointer.x);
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

    fn snaps_now(&self, ui: &Ui) -> bool {
        self.snaps != ui.input(|input| input.modifiers.shift)
    }

    fn settled(
        &self,
        ui: &Ui,
        timeline: &timing::Timeline,
        (at, scale): (f64, Scale),
        but: impl Fn(&Id, f64) -> bool,
    ) -> f64 {
        if !self.snaps_now(ui) {
            return exact(at);
        }

        let near = f64::from(NEAR_ENOUGH_TO_SNAP) * scale.seconds_a_point;
        let playhead = self.stands.then_some(self.at);

        timeline
            .edge_near(at, near, playhead, but)
            .map_or_else(|| to_a_tenth(at), exact)
    }

    fn goes_on_with_what_is_held(
        &mut self,
        ui: &Ui,
        bench: &mut Bench,
        timeline: &timing::Timeline,
        scale: Scale,
    ) {
        let Some(held) = self.held.clone() else {
            return;
        };
        let hand = bench.hand();
        let (pointer, delta, down, gives_up, is_moved) = ui.input(|input| {
            (
                input.pointer.interact_pos(),
                input.pointer.delta(),
                input.pointer.primary_down(),
                input.key_pressed(Pressed::Escape),
                input.pointer.is_decidedly_dragging(),
            )
        });
        let Some(document) = &mut bench.document else {
            self.held = None;

            return;
        };

        if gives_up {
            document.takes_back(hand);
            self.held = None;

            return;
        }

        if let Some(pointer) = pointer {
            let at = scale.seconds(pointer.x);

            match held {
                Held::Pans => {
                    self.pans(whole(timeline), -f64::from(delta.x) * scale.seconds_a_point);
                }

                Held::Scrubs => {
                    let near = f64::from(NEAR_ENOUGH_TO_SNAP) * scale.seconds_a_point;
                    let edge = self
                        .snaps_now(ui)
                        .then(|| timeline.edge_near(at, near, None, |_, _| false))
                        .flatten();

                    self.stands = true;
                    self.plays = false;
                    self.at = exact(edge.unwrap_or(at).clamp(0.0, timeline.lasts));
                }

                Held::End if is_moved => {
                    let to = self.settled(ui, timeline, (at, scale), |_, _| false);

                    timing::ends_at(document, &timeline.cutscene, to, hand);
                }

                Held::Bars {
                    grabbed,
                    from,
                    stood,
                } if is_moved => {
                    let is_moved = |id: &Id, _| stood.iter().any(|(moved, _)| moved == id);
                    let to = self.settled(ui, timeline, (grabbed + at - from, scale), is_moved);

                    timing::moves(document, &stood, to - grabbed, hand);
                }

                Held::Edge { bar, edge, from } if is_moved => {
                    let stood = match edge {
                        Edge::Begins => bar.from,
                        Edge::Ends => bar.to,
                    };
                    let is_its_own = |id: &Id, _| {
                        *id == bar.id || bar.ends == timing::Ends::WithTheNext(id.clone())
                    };

                    let to = self.settled(ui, timeline, (stood + at - from, scale), is_its_own);

                    timing::trims(document, &bar, edge, to, hand);
                }

                Held::Key {
                    lane,
                    keys,
                    key,
                    from,
                } if is_moved => {
                    let stood = keys.get(key).map_or(from, |key| key.at);
                    let chosen = bench.key.clone();
                    let is_its_own = |id: &Id, at: f64| {
                        chosen
                            .as_ref()
                            .is_some_and(|key| key.lane == *id && key.is_at(at))
                    };

                    let to = self.settled(ui, timeline, (stood + at - from, scale), is_its_own);

                    if let Some(at) = timing::moves_a_key(document, &lane, &keys, key, to, hand) {
                        bench.key = Some(KeyOfALane::new(&lane, at));
                    }
                }

                Held::End | Held::Bars { .. } | Held::Edge { .. } | Held::Key { .. } => {}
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

fn sets_a_key(bench: &mut Bench, timeline: &timing::Timeline, lane: &Id, at: f64) {
    let (Some(keys), Some(document)) = (timeline.keys_of(lane), &mut bench.document) else {
        return;
    };
    let at = exact(at);

    if let Some(is) = value_at(document, lane, keys, at)
        && cuts_in_a_key(document, lane, keys, at, is)
    {
        bench.chooses_a_key(KeyOfALane::new(lane, at));
    }
}

fn names(ui: &mut Ui, bench: &mut Bench, timeline: &timing::Timeline) {
    let Some(document) = &bench.document else {
        return;
    };
    let all: Vec<(Id, String)> = timing::holders_of(document, &["cutscene"]);
    let name = all
        .iter()
        .find(|(id, _)| *id == timeline.cutscene)
        .map_or_else(String::new, |(_, name)| name.clone());
    let mut chosen = None;

    look::flat(ui, |ui| {
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);

        ui.menu_button(name, |ui| {
            look::long_menu(ui, |ui| {
                for (id, name) in &all {
                    if ui
                        .selectable_label(*id == timeline.cutscene, name)
                        .clicked()
                    {
                        chosen = Some(id.clone());
                    }
                }

                ui.separator();

                if ui.button(MAKES_A_CUTSCENE).clicked() {
                    chosen = bench.document.as_mut().and_then(makes_a_cutscene);
                }
            });
        });
    });

    if let Some(id) = chosen {
        bench.choose(&id, false);
    }
}

pub fn ruled(ui: &Ui, ruler: Rect, scale: Scale, (lasts, comes_back_over): (f64, f64)) {
    let paint = ui.painter_at(ruler);
    let between = scale.seconds_between_ticks();
    let first = (scale.from.max(0.0) / between).ceil() as i64;
    let last = (scale.seconds(ruler.right()) / between).floor() as i64;
    let end = scale.at(lasts);

    paint.rect_filled(ruler, 0.0, look::WINDOW);
    paint.rect_filled(
        Rect::from_x_y_ranges(scale.at(0.0).max(ruler.left())..=end, ruler.y_range()),
        0.0,
        look::RAISED,
    );

    for at in first..=last {
        let seconds = at as f64 * between;
        let x = scale.at(seconds);
        let words = Rect::from_min_max(
            pos2(x + look::SMALL, ruler.top()),
            pos2(x + crate::along::POINTS_BETWEEN_TICKS, ruler.bottom()),
        );

        paint.vline(x, ruler.y_range(), look::hairline(ui.ctx(), look::BORDER));

        if ruler.contains_rect(words) {
            look::said_in(
                ui,
                words,
                &tick(seconds, between),
                look::DIM,
                FontId::proportional(look::SMALL_TYPE),
            );
        }
    }

    if comes_back_over > 0.0 {
        let back = Rect::from_x_y_ranges(
            scale.at(lasts - comes_back_over)..=end,
            ruler.bottom() - look::RULE..=ruler.bottom(),
        );

        paint.rect_filled(back, 0.0, look::QUIET);
    }

    paint.rect_filled(
        Rect::from_center_size(
            pos2(end, ruler.center().y),
            vec2(look::RULE, ruler.height()),
        ),
        0.0,
        look::QUIET,
    );
}

pub fn headed(ui: &Ui, (ruler, rows): (Rect, Rect), x: f32, colour: Color32) {
    if !ruler.x_range().contains(x) {
        return;
    }

    let paint = ui.painter();
    let half = look::SMALL;
    let bottom = ruler.bottom();

    paint.vline(
        x,
        ruler.top()..=rows.bottom(),
        look::hairline(ui.ctx(), colour),
    );
    paint.add(egui::Shape::convex_polygon(
        vec![
            pos2(x - half, bottom - 2.0 * half),
            pos2(x + half, bottom - 2.0 * half),
            pos2(x, bottom),
        ],
        colour,
        egui::Stroke::NONE,
    ));
}

const fn icon_of(track: &Track) -> Icon {
    match track {
        Track::Shots => Icon::Camera,
        Track::Lines => Icon::Words,
        Track::Acts(_) => Icon::Motion,
        Track::Cues(_) => Icon::Sound,
        Track::Prompts => Icon::Messages,
        Track::Lane(_) => Icon::Key,
    }
}

fn lies(bench: &mut Bench, timeline: &timing::Timeline, what: &timing::Lays, at: f64) {
    if let Some(document) = &mut bench.document
        && let Some(id) = lays(document, timeline, what, at)
    {
        bench.choose(&id, false);
    }
}
