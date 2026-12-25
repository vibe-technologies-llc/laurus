use egui::{
    CursorIcon, FontId, Key as Pressed, Modifiers, Pos2, Rect, Response, Role, Sense, Shape,
    Stroke, Ui, emath, pos2, vec2,
};
use laurus_scene::{Keyed, Keys, Onward};

use crate::{
    along::Scale,
    aloud::{self, End, Shown, Thing},
    bending::{self, Handle, Stretched},
    look,
    panels::timeline::{said_of_a_way, told},
};

pub const CURVES_OF_THE_VALUES: &str = "Curves of the values";
pub const ONE_BEND_FOR_ALL: &str = "One bend for all three axes";

const NEAR_A_SPOT: f32 = 7.0;
const HALF_A_KEY: f32 = 4.0;
const HALF_A_CHOSEN_KEY: f32 = 5.0;
const A_HANDLE: f32 = 3.0;
const POINTS_BETWEEN_SAMPLES: f32 = 2.0;
const POINTS_BETWEEN_VALUES: f32 = 30.0;
const ROOM_ABOVE_AND_BELOW: f64 = 0.1;
const LEAST_ACROSS_THE_VALUES: f64 = 1e-3;
const MOST_ACROSS_THE_VALUES: f64 = 1e8;
const WIDE_WHEN_LEVEL: f64 = 1.0;
const PIECES_OF_A_RANGE: f64 = 20.0;
const PIECES_SNAPPED_TO: f64 = 100.0;
const ZOOMED_A_PRESS: f64 = 1.25;
const A_STEP_OF_TIME: f64 = 0.1;
const A_STEP_OF_A_HANDLE: f64 = 0.05;
const FINER: f64 = 10.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Named {
    Moves,
    Bends,
    Adds,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Asked {
    Chooses(f64),
    Writes {
        named: Named,
        keys: Keys,
        chosen: Option<f64>,
    },
    Releases,
    GivesUp,
    Opens(f64),
    Pans(f64),
    ZoomsAbout(f32),
    ZoomsTime {
        about: f64,
        times: f64,
    },
}

pub struct Plotted<'a> {
    pub keys: &'a Keys,
    pub turns: bool,
    pub axes: &'a [&'a str],
    pub sample: &'a dyn Fn(f64) -> Option<[f64; 3]>,
    pub chosen: Option<usize>,
    pub scale: Scale,
    pub snaps: bool,
    pub settle: &'a dyn Fn(f64, f64, bool) -> f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Before,
    After,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Range {
    low: f64,
    high: f64,
}

#[derive(Clone, Debug, PartialEq)]
enum Grip {
    Key {
        keys: Keys,
        key: usize,
        axis: usize,
        from: [f64; 2],
    },
    Handle {
        keys: Keys,
        stretch: usize,
        handle: Handle,
        axis: usize,
        from: [f64; 2],
    },
    Pans,
}

#[derive(Clone, Debug, PartialEq)]
struct Held {
    grip: Grip,
    range: Range,
    was: Option<Range>,
}

#[derive(Default)]
pub struct Graph {
    values: Option<Range>,
    axis: usize,
    stood: Option<(Side, Handle)>,
    stood_at: Option<f64>,
    held: Option<Held>,
}

#[derive(Clone, Copy)]
struct Laid {
    plot: Rect,
    range: Range,
    scale: Scale,
}

impl Laid {
    fn height_of(&self, value: f64) -> f32 {
        let share = (value - self.range.low) / (self.range.high - self.range.low);

        self.plot.bottom() - share as f32 * self.plot.height()
    }

    fn value_at(&self, y: f32) -> f64 {
        let share = f64::from((self.plot.bottom() - y) / self.plot.height().max(1.0));

        self.range.low + share * (self.range.high - self.range.low)
    }

    fn spot(&self, [time, value]: [f64; 2]) -> Pos2 {
        pos2(self.scale.at(time), self.height_of(value))
    }

    fn there(&self, at: Pos2) -> [f64; 2] {
        [self.scale.seconds(at.x), self.value_at(at.y)]
    }
}

fn stepped(across: f64, pieces: f64) -> f64 {
    let least = (across / pieces).max(f64::MIN_POSITIVE);
    let ten = 10.0_f64.powf(least.log10().floor());

    [1.0, 2.0, 5.0, 10.0]
        .map(|times| times * ten)
        .into_iter()
        .find(|step| *step >= least)
        .unwrap_or(10.0 * ten)
}

fn snapped(value: f64, range: Range, snaps: bool) -> f64 {
    if !snaps {
        return value;
    }

    let step = stepped(range.high - range.low, PIECES_SNAPPED_TO);

    (value / step).round() * step
}

pub fn said_of_a_value(value: f64) -> String {
    emath::format_with_decimals_in_range(value, 0..=3)
}

fn fitted(plotted: &Plotted<'_>) -> Range {
    let axes = plotted.axes.len();
    let mut low = f64::INFINITY;
    let mut high = f64::NEG_INFINITY;

    let mut takes = |value: f64| {
        if value.is_finite() {
            low = low.min(value);
            high = high.max(value);
        }
    };

    for key in plotted.keys.iter() {
        let numbers = bending::numbers_of(&key.is);

        numbers[..axes].iter().copied().for_each(&mut takes);
    }

    if let Some((first, last)) = plotted
        .keys
        .get(0)
        .zip(plotted.keys.get(plotted.keys.count().saturating_sub(1)))
    {
        let samples = 200;

        for sample in 0..=samples {
            let at = first.at + (last.at - first.at) * f64::from(sample) / f64::from(samples);

            if let Some(numbers) = (plotted.sample)(at) {
                numbers[..axes].iter().copied().for_each(&mut takes);
            }
        }
    }

    if let Some(chosen) = plotted.chosen {
        for stretch in [chosen.checked_sub(1), Some(chosen)].into_iter().flatten() {
            for axis in 0..axes {
                if let Some(stretched) =
                    bending::stretched(plotted.keys, stretch, axis, plotted.turns)
                {
                    for handle in Handle::ALL {
                        takes(stretched.spot(handle)[1]);
                    }
                }
            }
        }
    }

    if !low.is_finite() {
        low = 0.0;
        high = 0.0;
    }

    if high - low < LEAST_ACROSS_THE_VALUES {
        low -= WIDE_WHEN_LEVEL;
        high += WIDE_WHEN_LEVEL;
    }

    let room = (high - low) * ROOM_ABOVE_AND_BELOW;

    Range {
        low: low - room,
        high: high + room,
    }
}

impl Range {
    fn zoomed(self, about: f64, times: f64) -> Self {
        let low = about + (self.low - about) / times;
        let high = about + (self.high - about) / times;

        if (LEAST_ACROSS_THE_VALUES..=MOST_ACROSS_THE_VALUES).contains(&(high - low)) {
            Self { low, high }
        } else {
            self
        }
    }

    fn panned(self, by: f64) -> Self {
        Self {
            low: self.low + by,
            high: self.high + by,
        }
    }
}

fn beside(
    plotted: &Plotted<'_>,
    key: usize,
    side: Side,
    axis: usize,
) -> Option<(usize, Stretched)> {
    let stretch = match side {
        Side::Before => key.checked_sub(1)?,
        Side::After => key,
    };

    bending::stretched(plotted.keys, stretch, axis, plotted.turns)
        .map(|stretched| (stretch, stretched))
}

fn handles_beside(plotted: &Plotted<'_>, axis: usize) -> Vec<(Side, Handle, usize, Stretched)> {
    let Some(key) = plotted.chosen else {
        return Vec::new();
    };

    [Side::Before, Side::After]
        .into_iter()
        .flat_map(|side| {
            beside(plotted, key, side, axis)
                .into_iter()
                .flat_map(move |(stretch, stretched)| {
                    Handle::ALL.map(|handle| (side, handle, stretch, stretched))
                })
        })
        .collect()
}

fn value_of_a_key(plotted: &Plotted<'_>, key: usize, axis: usize) -> Option<f64> {
    plotted
        .keys
        .get(key)
        .map(|held| bending::numbers_of(&held.is)[axis])
}

fn said_of_a_key(plotted: &Plotted<'_>, key: usize, axis: usize) -> String {
    let Some(held) = plotted.keys.get(key) else {
        return String::new();
    };

    format!(
        "{} at {}: {}, {}",
        plotted.axes[axis],
        told(held.at),
        said_of_a_value(bending::numbers_of(&held.is)[axis]),
        said_of_a_way(held.goes).to_lowercase()
    )
}

fn said_of_a_handle(
    plotted: &Plotted<'_>,
    (side, handle, stretched): (Side, Handle, &Stretched),
    axis: usize,
) -> String {
    let [x, y] = {
        let handles = stretched.bend.handles();
        let at = handle.times();

        [handles[at], handles[at + 1]]
    };
    let which = match handle {
        Handle::First => "First",
        Handle::Second => "Second",
    };
    let side = match side {
        Side::Before => "before",
        Side::After => "after",
    };

    format!(
        "{which} handle of the stretch {side} the chosen key on {}: time {}, value {}",
        plotted.axes[axis],
        said_of_a_value(x),
        said_of_a_value(y)
    )
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Under {
    Handle(Side, Handle, usize),
    Key(usize, usize),
    Nothing,
}

fn under(plotted: &Plotted<'_>, laid: Laid, axis: usize, pointer: Pos2) -> Under {
    let near = |spot: Pos2| {
        let away = spot.distance(pointer);

        (away <= NEAR_A_SPOT).then_some(away)
    };
    let handle = handles_beside(plotted, axis)
        .into_iter()
        .filter_map(|(side, handle, stretch, stretched)| {
            let away = near(laid.spot(stretched.spot(handle)))?;

            Some((away, Under::Handle(side, handle, stretch)))
        })
        .min_by(|(one, _), (other, _)| one.total_cmp(other));

    if let Some((_, handle)) = handle {
        return handle;
    }

    let axes = [axis]
        .into_iter()
        .chain((0..plotted.axes.len()).filter(|other| *other != axis));

    for axis in axes {
        let key = plotted
            .keys
            .iter()
            .enumerate()
            .filter_map(|(at, key)| {
                let spot = laid.spot([key.at, bending::numbers_of(&key.is)[axis]]);

                Some((near(spot)?, at))
            })
            .min_by(|(one, _), (other, _)| one.total_cmp(other));

        if let Some((_, key)) = key {
            return Under::Key(key, axis);
        }
    }

    Under::Nothing
}

impl Graph {
    pub fn fits(&mut self) {
        self.values = None;
    }

    pub fn lets_go(&mut self) {
        self.held = None;
        self.stood = None;
    }

    fn range(&self, plotted: &Plotted<'_>) -> Range {
        self.held
            .as_ref()
            .map(|held| held.range)
            .or(self.values)
            .unwrap_or_else(|| fitted(plotted))
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        plotted: &Plotted<'_>,
        (labels, area): (f32, Rect),
    ) -> Vec<Asked> {
        let mut asked = Vec::new();

        self.axis = self.axis.min(plotted.axes.len().saturating_sub(1));

        let chosen_at = plotted
            .chosen
            .and_then(|key| plotted.keys.get(key))
            .map(|key| key.at);

        if chosen_at != self.stood_at {
            self.stood = None;
            self.stood_at = chosen_at;
        }

        ui.allocate_rect(area, Sense::hover());

        let (said_in, drawn_in) = area.split_left_right_at_x(area.left() + labels);
        let laid = Laid {
            plot: drawn_in,
            range: self.range(plotted),
            scale: plotted.scale,
        };
        let stop = aloud::stop(ui, drawn_in, "curves", CURVES_OF_THE_VALUES);
        let scaled = ui.interact(said_in, ui.scope_id().with("values"), Sense::DRAG);
        let drawn = ui.interact(
            drawn_in,
            ui.scope_id().with("curves drawn"),
            Sense::CLICK | Sense::DRAG,
        );

        if drawn.clicked() || drawn.drag_started() {
            aloud::is_pressed_into(&stop);
        }

        self.takes_the_values(ui, &scaled, laid);
        self.takes_a_press(ui, plotted, laid, &drawn, &mut asked);
        self.goes_on_with_what_is_held(ui, plotted, laid, &mut asked);
        self.steps(ui, plotted, laid, &stop, &mut asked);

        let laid = Laid {
            range: self.range(plotted),
            ..laid
        };

        self.painted(ui, plotted, laid, (said_in, &drawn));
        aloud::ring(ui, &stop, drawn_in);

        asked
    }

    fn takes_the_values(&mut self, ui: &Ui, scaled: &Response, laid: Laid) {
        if scaled.contains_pointer()
            && let Some(at) = ui.input(|input| input.pointer.hover_pos())
        {
            let (scrolled, pinched) =
                ui.input(|input| (input.smooth_scroll_delta(), input.zoom_delta()));

            let times =
                f64::from((scrolled.y * crate::along::ZOOM_A_POINT_SCROLLED).exp() * pinched);

            if times != 1.0 {
                self.values = Some(laid.range.zoomed(laid.value_at(at.y), times));
            }
        }

        if scaled.dragged() {
            let by = f64::from(scaled.drag_delta().y / laid.plot.height().max(1.0))
                * (laid.range.high - laid.range.low);

            self.values = Some(laid.range.panned(by));
        }
    }

    fn takes_a_press(
        &mut self,
        ui: &Ui,
        plotted: &Plotted<'_>,
        laid: Laid,
        drawn: &Response,
        asked: &mut Vec<Asked>,
    ) {
        let Some(pointer) = ui.input(|input| input.pointer.interact_pos()) else {
            return;
        };
        let pointed = if drawn.contains_pointer() {
            under(plotted, laid, self.axis, pointer)
        } else {
            Under::Nothing
        };

        if pointed != Under::Nothing && self.held.is_none() {
            ui.set_cursor_icon(CursorIcon::Grab);
        }

        if drawn.contains_pointer() && self.held.is_none() {
            asked.push(Asked::ZoomsAbout(pointer.x));
        }

        if drawn.double_clicked() {
            self.held = None;

            if pointed == Under::Nothing {
                let shift = ui.input(|input| input.modifiers.shift);
                let at = (plotted.settle)(plotted.scale.seconds(pointer.x), f64::NAN, shift);

                adds(plotted, at, asked);
            }

            return;
        }

        let pressed = ui.input(|input| input.pointer.primary_pressed());

        if !pressed || !drawn.is_pointer_button_down_on() {
            return;
        }

        let from = laid.there(pointer);
        let grip = match pointed {
            Under::Handle(side, handle, stretch) => {
                self.stood = Some((side, handle));

                Grip::Handle {
                    keys: plotted.keys.clone(),
                    stretch,
                    handle,
                    axis: self.axis,
                    from,
                }
            }

            Under::Key(key, axis) => {
                self.axis = axis;
                self.stood = None;

                if let Some(held) = plotted.keys.get(key) {
                    asked.push(Asked::Chooses(held.at));
                }

                Grip::Key {
                    keys: plotted.keys.clone(),
                    key,
                    axis,
                    from,
                }
            }

            Under::Nothing => Grip::Pans,
        };

        self.held = Some(Held {
            grip,
            range: laid.range,
            was: self.values,
        });
    }

    fn goes_on_with_what_is_held(
        &mut self,
        ui: &Ui,
        plotted: &Plotted<'_>,
        laid: Laid,
        asked: &mut Vec<Asked>,
    ) {
        let Some(held) = self.held.clone() else {
            return;
        };
        let (pointer, delta, down, gives_up, is_moved, shift) = ui.input(|input| {
            (
                input.pointer.interact_pos(),
                input.pointer.delta(),
                input.pointer.primary_down(),
                input.key_pressed(Pressed::Escape),
                input.pointer.is_decidedly_dragging(),
                input.modifiers.shift,
            )
        });

        if gives_up {
            self.held = None;
            self.values = held.was;
            asked.push(Asked::GivesUp);

            return;
        }

        if let Some(pointer) = pointer {
            let [time, value] = laid.there(pointer);

            match &held.grip {
                Grip::Pans => {
                    let by = f64::from(delta.y / laid.plot.height().max(1.0))
                        * (held.range.high - held.range.low);
                    let range = held.range.panned(by);

                    if delta != egui::Vec2::ZERO {
                        self.values = Some(range);

                        if let Some(holding) = &mut self.held {
                            holding.range = range;
                            holding.was = Some(range);
                        }

                        asked.push(Asked::Pans(
                            -f64::from(delta.x) * plotted.scale.seconds_a_point,
                        ));
                    }
                }

                Grip::Key {
                    keys,
                    key,
                    axis,
                    from,
                } if is_moved => {
                    if let Some(stood) = keys.get(*key) {
                        let to = (plotted.settle)(stood.at + time - from[0], stood.at, shift);
                        let is_snapped = plotted.snaps != shift;
                        let original = bending::numbers_of(&stood.is)[*axis];

                        let wanted = snapped(original + value - from[1], held.range, is_snapped);

                        if let Some((moved, at)) =
                            bending::moved(keys, *key, to, Some((*axis, wanted)))
                        {
                            asked.push(Asked::Writes {
                                named: Named::Moves,
                                keys: moved,
                                chosen: Some(at),
                            });
                        }
                    }
                }

                Grip::Handle {
                    keys,
                    stretch,
                    handle,
                    axis,
                    from,
                } if is_moved => {
                    if let Some(stretched) =
                        bending::stretched(keys, *stretch, *axis, plotted.turns)
                    {
                        let spot = stretched.spot(*handle);
                        let to = [spot[0] + time - from[0], spot[1] + value - from[1]];
                        let bend = stretched.bent_to(*handle, to);

                        if let Some(bent) = bending::bent(keys, *stretch, bend) {
                            asked.push(Asked::Writes {
                                named: Named::Bends,
                                keys: bent,
                                chosen: None,
                            });
                        }
                    }
                }

                Grip::Key { .. } | Grip::Handle { .. } => {}
            }
        }

        if !down {
            if !matches!(held.grip, Grip::Pans) {
                self.values = held.was;
            }

            self.held = None;
            asked.push(Asked::Releases);
        }
    }

    fn steps(
        &mut self,
        ui: &Ui,
        plotted: &Plotted<'_>,
        laid: Laid,
        stop: &Response,
        asked: &mut Vec<Asked>,
    ) {
        let things = self.things(ui, plotted, laid, stop);

        if let Some(thing) = things {
            match thing {
                Under::Key(key, axis) => {
                    self.axis = axis;
                    self.stood = None;
                    chooses(plotted, key, asked);
                }

                Under::Handle(side, handle, _) => self.stood = Some((side, handle)),
                Under::Nothing => {}
            }
        }

        let pressed = aloud::pressed(ui, stop);

        if !stop.has_focus() {
            return;
        }

        let [adds_one, fits] = ui.input_mut(|input| {
            [Pressed::A, Pressed::F].map(|key| input.consume_key(Modifiers::NONE, key))
        });

        if fits {
            self.fits();
        }

        let count = plotted.keys.count();
        let axes = plotted.axes.len();

        if pressed.goes.down != 0 {
            self.axis = self
                .axis
                .saturating_add_signed(pressed.goes.down as isize)
                .min(axes.saturating_sub(1));
            self.stood = None;
        }

        let to_a_key = match (pressed.ends_at, plotted.chosen) {
            (Some(End::First), _) => Some(0),
            (Some(End::Last), _) => count.checked_sub(1),

            (None, Some(chosen)) if pressed.goes.right != 0 => {
                aloud::after(count, Some(chosen), pressed.goes.right)
            }

            (None, None) if pressed.goes.are_any() => Some(0),
            _ => None,
        };

        if let Some(key) = to_a_key {
            self.stood = None;
            chooses(plotted, key, asked);
        }

        if pressed.adds.right != 0 {
            self.stands_beside(plotted, pressed.adds.right);
        }

        if let Some(held) = plotted.chosen.and_then(|key| plotted.keys.get(key)) {
            if pressed.opens {
                asked.push(Asked::Opens(held.at));
            }

            if pressed.zooms != 0 {
                asked.push(Asked::ZoomsTime {
                    about: held.at,
                    times: ZOOMED_A_PRESS.powi(pressed.zooms),
                });
            }
        }

        if pressed.pages != 0 {
            let about = 0.5 * (laid.range.low + laid.range.high);

            self.values = Some(
                laid.range
                    .zoomed(about, ZOOMED_A_PRESS.powi(-pressed.pages)),
            );
        }

        if adds_one {
            self.adds_at_the_middle(plotted, asked);
        }

        for (steps, finer) in [(pressed.moves, 1.0), (pressed.stretches, FINER)] {
            if steps.are_any() {
                self.moves(plotted, laid, (steps.right, -steps.down), finer, asked);
            }
        }
    }

    fn things(
        &mut self,
        ui: &Ui,
        plotted: &Plotted<'_>,
        laid: Laid,
        stop: &Response,
    ) -> Option<Under> {
        let mut spots: Vec<(Under, Pos2, String)> = Vec::new();

        for (axis, _) in plotted.axes.iter().enumerate() {
            spots.extend(plotted.keys.iter().enumerate().map(|(at, key)| {
                let spot = laid.spot([key.at, bending::numbers_of(&key.is)[axis]]);

                (Under::Key(at, axis), spot, said_of_a_key(plotted, at, axis))
            }));
        }

        for (side, handle, stretch, stretched) in handles_beside(plotted, self.axis) {
            spots.push((
                Under::Handle(side, handle, stretch),
                laid.spot(stretched.spot(handle)),
                said_of_a_handle(plotted, (side, handle, &stretched), self.axis),
            ));
        }

        let stands = spots.iter().position(|(under, ..)| match *under {
            Under::Key(key, axis) => {
                self.stood.is_none() && plotted.chosen == Some(key) && axis == self.axis
            }

            Under::Handle(side, handle, _) => self.stood == Some((side, handle)),
            Under::Nothing => false,
        });

        let asked = aloud::things(
            ui,
            stop,
            stands.as_ref(),
            spots.iter().enumerate().map(|(at, (_, spot, name))| Thing {
                of: at,
                shown: Shown::At(
                    Rect::from_center_size(*spot, vec2(2.0 * NEAR_A_SPOT, 2.0 * NEAR_A_SPOT))
                        .intersect(stop.rect),
                ),
                is: Role::Button,
                name: name.clone(),
                is_chosen: Some(at) == stands,
            }),
        );

        aloud::stands_at(
            ui,
            stop,
            stands.map(|at| Rect::from_center_size(spots[at].1, vec2(1.0, 1.0))),
        );

        let value = stands.map_or_else(|| "No key chosen".to_owned(), |at| spots[at].2.clone());

        aloud::told(ui, stop, |node| node.set_value(value));

        asked.map(|at| spots[at].0)
    }

    fn stands_beside(&mut self, plotted: &Plotted<'_>, by: i32) {
        let handles = handles_beside(plotted, self.axis);
        let mut order: Vec<Option<(Side, Handle)>> = handles
            .iter()
            .filter(|(side, ..)| *side == Side::Before)
            .map(|(side, handle, ..)| Some((*side, *handle)))
            .collect();

        order.push(None);
        order.extend(
            handles
                .iter()
                .filter(|(side, ..)| *side == Side::After)
                .map(|(side, handle, ..)| Some((*side, *handle))),
        );

        let now = order.iter().position(|one| *one == self.stood);

        if let Some(to) = aloud::after(order.len(), now, by) {
            self.stood = order[to];
        }
    }

    fn adds_at_the_middle(&self, plotted: &Plotted<'_>, asked: &mut Vec<Asked>) {
        let Some(chosen) = plotted.chosen else {
            return;
        };
        let Some(held) = plotted.keys.get(chosen) else {
            return;
        };

        let at = plotted
            .keys
            .get(chosen + 1)
            .map_or(held.at + A_STEP_OF_TIME, |next| 0.5 * (held.at + next.at));

        adds(plotted, at, asked);
    }

    fn moves(
        &mut self,
        plotted: &Plotted<'_>,
        laid: Laid,
        (right, up): (i32, i32),
        finer: f64,
        asked: &mut Vec<Asked>,
    ) {
        let Some(chosen) = plotted.chosen else {
            return;
        };

        match self.stood {
            None => {
                let Some(held) = plotted.keys.get(chosen) else {
                    return;
                };
                let step = stepped(laid.range.high - laid.range.low, PIECES_OF_A_RANGE) / finer;
                let to = held.at + f64::from(right) * A_STEP_OF_TIME / finer;
                let value = value_of_a_key(plotted, chosen, self.axis)
                    .map(|value| (self.axis, value + f64::from(up) * step));

                if let Some((keys, at)) = bending::moved(plotted.keys, chosen, to, value) {
                    self.stood_at = Some(at);
                    asked.push(Asked::Writes {
                        named: Named::Moves,
                        keys,
                        chosen: Some(at),
                    });
                }
            }

            Some((side, handle)) => {
                let Some((stretch, stretched)) = beside(plotted, chosen, side, self.axis) else {
                    return;
                };
                let by = A_STEP_OF_A_HANDLE / finer;
                let mut handles = stretched.bend.handles();
                let at = handle.times();

                handles[at] += f64::from(right) * by;

                if !stretched.is_level() {
                    handles[at + 1] += f64::from(up) * by;
                }

                let bend = laurus_scene::Bend::held(handles);

                if let Some(keys) = bending::bent(plotted.keys, stretch, bend) {
                    asked.push(Asked::Writes {
                        named: Named::Bends,
                        keys,
                        chosen: None,
                    });
                }
            }
        }
    }

    fn painted(
        &self,
        ui: &Ui,
        plotted: &Plotted<'_>,
        laid: Laid,
        (said_in, drawn): (Rect, &Response),
    ) {
        let paint = ui
            .painter()
            .with_clip_rect(laid.plot.intersect(ui.clip_rect()));
        let step = stepped(
            laid.range.high - laid.range.low,
            f64::from((laid.plot.height() / POINTS_BETWEEN_VALUES).max(1.0)),
        );
        let first = (laid.range.low / step).ceil() as i64;
        let last = (laid.range.high / step).floor() as i64;
        let hair = look::hairline(ui.ctx(), look::UNDER_ALL);

        for line in first..=last {
            let value = line as f64 * step;
            let y = laid.height_of(value);

            paint.hline(laid.plot.x_range(), y, hair);
            look::figure(
                ui,
                Rect::from_center_size(
                    pos2(said_in.center().x, y),
                    vec2(said_in.width() - 2.0 * look::PAD, look::SPACE),
                )
                .intersect(said_in),
                &said_of_a_value(value),
                look::DIM,
            );
        }

        let many = plotted.axes.len() > 1;

        for axis in 0..plotted.axes.len() {
            let colour = if many { look::AXES[axis] } else { look::ACCENT };

            drawn_curve(&paint, plotted, laid, axis, colour);
        }

        for (axis, name) in plotted.axes.iter().enumerate() {
            let colour = if many { look::AXES[axis] } else { look::ACCENT };
            let row = Rect::from_min_size(
                said_in.min + vec2(look::PAD, axis as f32 * look::SPACE + look::SMALL),
                vec2(said_in.width() - look::PAD, look::SPACE),
            );
            let said = if axis == self.axis && many {
                format!("{name} (chosen)")
            } else {
                (*name).to_owned()
            };

            look::said_in(
                ui,
                row,
                &said,
                colour,
                FontId::proportional(look::SMALL_TYPE),
            );
        }

        if many {
            let row = Rect::from_min_size(
                laid.plot.min + vec2(look::PAD, look::SMALL),
                vec2(laid.plot.width() - 2.0 * look::PAD, look::SPACE),
            );
            let told_as = ui.interact(row, ui.scope_id().with("one bend"), Sense::hover());

            aloud::line(ui, &told_as, ONE_BEND_FOR_ALL);
            look::said_in(
                ui,
                row,
                ONE_BEND_FOR_ALL,
                look::DIM,
                FontId::proportional(look::SMALL_TYPE),
            );
        }

        for (side, handle, _, stretched) in handles_beside(plotted, self.axis) {
            let spot = laid.spot(stretched.spot(handle));
            let end = match handle {
                Handle::First => laid.spot([stretched.from, stretched.values[0]]),
                Handle::Second => laid.spot([stretched.to, stretched.values[1]]),
            };
            let colour = if self.stood == Some((side, handle)) {
                look::ACCENT
            } else {
                look::QUIET
            };

            paint.line_segment([end, spot], Stroke::new(1.0, colour));
            paint.circle_filled(spot, A_HANDLE, colour);
        }

        for axis in 0..plotted.axes.len() {
            let colour = if many { look::AXES[axis] } else { look::QUIET };

            for (at, key) in plotted.keys.iter().enumerate() {
                let spot = laid.spot([key.at, bending::numbers_of(&key.is)[axis]]);
                let is_chosen = plotted.chosen == Some(at) && axis == self.axis;
                let half = if is_chosen {
                    HALF_A_CHOSEN_KEY
                } else {
                    HALF_A_KEY
                };

                paint.add(Shape::convex_polygon(
                    vec![
                        spot - vec2(0.0, half),
                        spot + vec2(half, 0.0),
                        spot + vec2(0.0, half),
                        spot - vec2(half, 0.0),
                    ],
                    if is_chosen { look::BRIGHT } else { colour },
                    look::hairline(ui.ctx(), look::PANEL),
                ));
            }
        }

        if let Some(at) = drawn.hover_pos()
            && let Under::Key(key, axis) = under(plotted, laid, self.axis, at)
            && self.held.is_none()
        {
            drawn
                .clone()
                .on_hover_text_at_pointer(said_of_a_key(plotted, key, axis));
        }
    }
}

fn chooses(plotted: &Plotted<'_>, key: usize, asked: &mut Vec<Asked>) {
    if let Some(held) = plotted.keys.get(key) {
        asked.push(Asked::Chooses(held.at));
    }
}

fn adds(plotted: &Plotted<'_>, at: f64, asked: &mut Vec<Asked>) {
    let numbers = (plotted.sample)(at).or_else(|| {
        plotted
            .keys
            .get(0)
            .map(|first| bending::numbers_of(&first.is))
    });

    if let Some(numbers) = numbers
        && let Some((keys, at)) = bending::added(plotted.keys, at, numbers)
    {
        asked.push(Asked::Writes {
            named: Named::Adds,
            keys,
            chosen: Some(at),
        });
    }
}

fn drawn_curve(
    paint: &egui::Painter,
    plotted: &Plotted<'_>,
    laid: Laid,
    axis: usize,
    colour: egui::Color32,
) {
    let count = plotted.keys.count();
    let Some((first, last)) = plotted
        .keys
        .get(0)
        .zip(plotted.keys.get(count.saturating_sub(1)))
    else {
        return;
    };
    let from = laid.scale.at(first.at).max(laid.plot.left());
    let to = laid.scale.at(last.at).min(laid.plot.right());
    let stroke = Stroke::new(1.5, colour);

    let samples = ((to - from) / POINTS_BETWEEN_SAMPLES).max(0.0) as usize;
    let mut before = match &first.is {
        Keyed::Number(number) => *number,
        Keyed::Three(three) => three[axis],
        Keyed::Flag(_) | Keyed::Text(_) => return,
    };
    let mut line = Vec::new();
    let mut held_from = first.goes == Onward::Holds;
    let mut key = 0;

    for x in (0..=samples)
        .map(|sample| (from + sample as f32 * POINTS_BETWEEN_SAMPLES).min(to))
        .chain([to])
    {
        let at = laid.scale.seconds(x);

        while key + 1 < count && plotted.keys.get(key + 1).is_some_and(|next| next.at <= at) {
            key += 1;

            if held_from && let Some(next) = plotted.keys.get(key) {
                line.push(pos2(laid.scale.at(next.at), laid.height_of(before)));
            }

            held_from = plotted
                .keys
                .get(key)
                .is_some_and(|held| held.goes == Onward::Holds);
        }

        let Some(numbers) = (plotted.sample)(at) else {
            continue;
        };
        let value = before + bending::apart(before, numbers[axis], plotted.turns);

        before = value;
        line.push(pos2(x, laid.height_of(value)));
    }

    paint.add(Shape::line(line, stroke));
}

#[cfg(test)]
mod tests;
