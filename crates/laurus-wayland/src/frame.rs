pub mod painted;

use std::{num::NonZeroU32, os::fd::AsFd as _};

use laurus_platform::{
    Button, Control, Cursor, Decorations, Edge, Event, Extent, Framing, Grip, Lettering, Letters,
    Press, Scale, Steer,
    frame::{A_CONTROL_IS_WIDE, LETTERS_ARE_HIGH},
};
use wayland_client::{
    Connection, Dispatch, QueueHandle, delegate_noop,
    protocol::{
        wl_buffer::{self, WlBuffer},
        wl_compositor::WlCompositor,
        wl_region::WlRegion,
        wl_shm::{Format, WlShm},
        wl_subcompositor::WlSubcompositor,
        wl_subsurface::WlSubsurface,
        wl_surface::{self, WlSurface},
    },
};
use wayland_protocols::wp::viewporter::client::{
    wp_viewport::WpViewport, wp_viewporter::WpViewporter,
};

use self::painted::{ABOVE, AROUND, Lies, Lit, Look, Painted, Part, painted};
use crate::{
    memory::{BYTES_OF_A_PIXEL, NotShared, Shared, shared},
    seats::{SeatName, Seated},
    state::{Scaling, State, points},
};

const HELD_FROM_OUTSIDE: Grip = Grip {
    inside: 0.0,
    outside: 8.0,
    along_a_corner: 16.0,
};
const REACH: i32 = HELD_FROM_OUTSIDE.outside as i32;
const CARRIED_BEFORE_IT_MOVES: f32 = 3.0;
const TWO_PRESSES_ARE_ONE_WITHIN: u32 = 400;
const TWO_PRESSES_ARE_ONE_NEARER_THAN: f32 = 5.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Spot {
    Bar,
    Control(Control),
    Edge(Edge),
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Over {
    part: Part,
    at: [f32; 2],
    spot: Option<Spot>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Pressed {
    spot: Spot,
    at: [f32; 2],
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Tapped {
    at: [f32; 2],
    time: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Deed {
    Steers(Steer),
    Offers { at: [f32; 2] },
    Closes,
}

#[derive(Clone, Copy, Debug)]
pub struct Stroke {
    pub button: Button,
    pub press: Press,
    pub time: u32,
}

#[derive(Debug, Default)]
pub struct Hand {
    over: Option<Over>,
    pressed: Option<Pressed>,
    tapped: Option<Tapped>,
}

pub struct Means {
    pub compositor: WlCompositor,
    pub parts: WlSubcompositor,
    pub memory: WlShm,
    pub viewporter: Option<WpViewporter>,
}

struct Piece {
    part: Part,
    surface: WlSurface,
    within: WlSubsurface,
    viewport: Option<WpViewport>,
    shows: Option<Look>,
}

pub struct Lent;

pub struct Frame {
    means: Means,
    letters: Option<Letters>,
    says: String,
    least: Option<Extent>,
    title: Option<(Scale, Lettering)>,
    pieces: Vec<Piece>,
    is_around: Option<bool>,
}

fn apart([x, y]: [f32; 2], [from_x, from_y]: [f32; 2]) -> f32 {
    (x - from_x).hypot(y - from_y)
}

fn spot_at(at: [f32; 2], look: &Look) -> Option<Spot> {
    let [width, height] = [look.extent.width, look.extent.height].map(|side| side.get() as f32);
    let above = ABOVE as f32;

    if look.framing.lies_free()
        && let Some(edge) = Edge::held_at(at, [width, height + above], HELD_FROM_OUTSIDE)
    {
        return Some(Spot::Edge(edge));
    }

    let [x, y] = at;

    if !(0.0..width).contains(&x) || !(0.0..above).contains(&y) {
        return None;
    }

    let before_the_end = ((width - x) / A_CONTROL_IS_WIDE) as usize;
    let control = look
        .framing
        .controls()
        .into_iter()
        .flatten()
        .rev()
        .nth(before_the_end);

    Some(control.map_or(Spot::Bar, Spot::Control))
}

impl Hand {
    pub const fn is_over_the_frame(&self) -> bool {
        self.over.is_some()
    }

    pub fn cursor(&self) -> Option<Cursor> {
        self.over.map(|over| match over.spot {
            Some(Spot::Edge(edge)) => edge.cursor(),
            _ => Cursor::Arrow,
        })
    }

    fn lights(&self) -> Option<Lit> {
        let Some(Spot::Control(control)) = self.over?.spot else {
            return None;
        };

        match self.pressed.map(|pressed| pressed.spot) {
            None => Some(Lit {
                control,
                is_pressed: false,
            }),

            Some(spot) => (spot == Spot::Control(control)).then_some(Lit {
                control,
                is_pressed: true,
            }),
        }
    }

    fn lets_go(&mut self) {
        self.pressed = None;
        self.tapped = None;
    }

    fn moves(&mut self, part: Part, at: [f32; 2], look: &Look) -> Option<Deed> {
        self.over = Some(Over {
            part,
            at,
            spot: spot_at(at, look),
        });

        let is_carried = self.pressed.is_some_and(|pressed| {
            pressed.spot == Spot::Bar && apart(at, pressed.at) > CARRIED_BEFORE_IT_MOVES
        });

        is_carried.then(|| {
            self.lets_go();

            Deed::Steers(Steer::Move)
        })
    }

    fn strikes(&mut self, stroke: Stroke, look: &Look) -> Option<Deed> {
        let Over { at, spot, .. } = self.over?;

        match (stroke.button, stroke.press) {
            (Button::Left, Press::Pressed) => self.presses(spot?, at, stroke.time, look),

            (Button::Left, Press::Released) => {
                let pressed = self.pressed.take()?;
                let Spot::Control(control) = pressed.spot else {
                    return None;
                };

                (spot == Some(pressed.spot))
                    .then(|| control.steers().map_or(Deed::Closes, Deed::Steers))
            }

            (Button::Right, Press::Pressed) if spot == Some(Spot::Bar) => {
                self.lets_go();

                Some(Deed::Offers { at })
            }

            _ => None,
        }
    }

    fn presses(&mut self, spot: Spot, at: [f32; 2], time: u32, look: &Look) -> Option<Deed> {
        let before = self.tapped.take();

        match spot {
            Spot::Edge(edge) => {
                self.lets_go();

                Some(Deed::Steers(Steer::Resize(edge)))
            }

            Spot::Control(_) => {
                self.pressed = Some(Pressed { spot, at });

                None
            }

            Spot::Bar => {
                let is_the_second = before.is_some_and(|before| {
                    time.wrapping_sub(before.time) <= TWO_PRESSES_ARE_ONE_WITHIN
                        && apart(at, before.at) <= TWO_PRESSES_ARE_ONE_NEARER_THAN
                });

                if is_the_second {
                    self.lets_go();

                    return look.framing.turned_over().map(Deed::Steers);
                }

                self.pressed = Some(Pressed { spot, at });
                self.tapped = Some(Tapped { at, time });

                None
            }
        }
    }
}

impl Piece {
    fn of(part: Part, means: &Means, whole: &WlSurface, queue: &QueueHandle<State>) -> Self {
        let surface = means.compositor.create_surface(queue, part);

        Self {
            part,
            within: means.parts.get_subsurface(&surface, whole, queue, ()),
            viewport: means
                .viewporter
                .as_ref()
                .map(|viewporter| viewporter.get_viewport(&surface, queue, ())),
            surface,
            shows: None,
        }
    }

    fn is_put_away(&mut self) {
        if self.shows.take().is_some() {
            self.surface.attach(None, 0, 0);
            self.surface.commit();
        }
    }

    fn is_pressed_within(&self, lies: Lies, lies_free: bool) -> Lies {
        let inset = AROUND - REACH;
        let [width, height] = lies.size;

        let (at, size) = match (lies_free, self.part) {
            (false, _) => ([0, 0], [width, height]),
            (true, Part::Top) => ([inset, inset], [width - 2 * inset, height - inset]),
            (true, Part::Left) => ([inset, 0], [REACH, height]),
            (true, Part::Right) => ([0, 0], [REACH, height]),
            (true, Part::Bottom) => ([inset, 0], [width - 2 * inset, REACH]),
        };

        Lies { at, size }
    }

    fn shows(
        &mut self,
        look: Look,
        title: &Lettering,
        (means, scaling, queue): (&Means, Scaling, &QueueHandle<State>),
    ) -> Result<(), NotShared> {
        if self.shows == Some(look) {
            return Ok(());
        }

        let lies_free = look.framing.lies_free();
        let lies = self.part.lies_around(look.extent, lies_free);

        let Some((lies, Painted { size, pixels })) = lies.zip(painted(self.part, &look, title))
        else {
            self.is_put_away();

            return Ok(());
        };

        let Shared { file, bytes } = shared(pixels.iter())?;
        let [wide, high] = size.map(u32::cast_signed);

        let pool = means.memory.create_pool(file.as_fd(), bytes, queue, ());
        let buffer = pool.create_buffer(
            0,
            wide,
            high,
            wide * BYTES_OF_A_PIXEL,
            Format::Argb8888,
            queue,
            Lent,
        );
        let heard_within = means.compositor.create_region(queue, ());
        let pressed = self.is_pressed_within(lies, lies_free);

        pool.destroy();
        heard_within.add(
            pressed.at[0],
            pressed.at[1],
            pressed.size[0],
            pressed.size[1],
        );

        self.within.set_position(lies.at[0], lies.at[1]);
        self.surface.set_input_region(Some(&heard_within));
        heard_within.destroy();

        match (&self.viewport, scaling) {
            (Some(viewport), _) => viewport.set_destination(lies.size[0], lies.size[1]),
            (None, _) => self.surface.set_buffer_scale(whole_times(look.scale)),
        }

        self.surface.attach(Some(&buffer), 0, 0);
        self.surface.damage_buffer(0, 0, wide, high);
        self.surface.commit();
        self.shows = Some(look);

        Ok(())
    }
}

fn whole_times(scale: Scale) -> i32 {
    (scale.parts() / Scale::PARTS_OF_ONE).max(1).cast_signed()
}

fn of_this_part(part: Part, look: Look) -> Look {
    match part {
        Part::Top => look,

        Part::Left | Part::Right | Part::Bottom => Look { lit: None, ..look },
    }
}

impl Frame {
    pub const fn of(
        means: Means,
        letters: Option<Letters>,
        says: String,
        least: Option<Extent>,
    ) -> Self {
        Self {
            means,
            letters,
            says,
            least,
            title: None,
            pieces: Vec::new(),
            is_around: None,
        }
    }

    pub fn part_of(&self, surface: &WlSurface) -> Option<Part> {
        self.pieces
            .iter()
            .find(|piece| piece.surface == *surface)
            .map(|piece| piece.part)
    }

    fn letters_at(&mut self, scale: Scale) {
        if self.title.as_ref().is_some_and(|(at, _)| *at == scale) {
            return;
        }

        let size = LETTERS_ARE_HIGH * scale.factor() as f32;
        let lettering = self
            .letters
            .map(|Letters(written)| written(&self.says, size))
            .unwrap_or_default();

        self.title = Some((scale, lettering));
    }

    fn is_shown_around(
        &mut self,
        whole: &WlSurface,
        look: Look,
        (scaling, queue): (Scaling, &QueueHandle<State>),
    ) {
        if self.pieces.is_empty() {
            self.pieces = Part::ALL
                .map(|part| Piece::of(part, &self.means, whole, queue))
                .into();
        }

        self.letters_at(look.scale);

        let nothing = Lettering::default();
        let title = self
            .title
            .as_ref()
            .map_or(&nothing, |(_, lettering)| lettering);

        for piece in &mut self.pieces {
            let look = of_this_part(piece.part, look);

            if let Err(error) = piece.shows(look, title, (&self.means, scaling, queue)) {
                tracing::warn!(
                    error = &error as &dyn std::error::Error,
                    "a side of the window's frame is not drawn"
                );
            }
        }
    }

    fn is_put_away(&mut self) {
        for piece in &mut self.pieces {
            piece.is_put_away();
        }
    }
}

impl State {
    pub const fn has_a_frame(&self) -> bool {
        self.frame.is_some()
            && matches!(self.framing.decorations, Decorations::ByTheBackend)
            && !self.fills_the_screen
    }

    pub fn within_the_frame(&self, whole: Extent) -> Extent {
        if !self.has_a_frame() {
            return whole;
        }

        let left = whole.height.get().saturating_sub(ABOVE.unsigned_abs());

        Extent::new(
            whole.width,
            NonZeroU32::new(left).unwrap_or(NonZeroU32::MIN),
        )
    }

    fn look(&self) -> Look {
        Look {
            extent: self.extent,
            scale: self.scale,
            framing: Framing {
                fills_the_screen: self.fills_the_screen,
                ..self.framing
            },
            is_active: self.is_active,
            lit: self.seats.iter().find_map(|seated| seated.hand.lights()),
        }
    }

    pub fn follow_the_frame(&mut self) {
        let is_shown = self.has_a_frame();
        let look = self.look();

        let Some(frame) = &mut self.frame else {
            return;
        };

        if is_shown || frame.is_around == Some(true) {
            let above = if is_shown { ABOVE } else { 0 };
            let [width, height] = [look.extent.width, look.extent.height].map(points);

            self.shell_surface
                .set_window_geometry(0, -above, width, height.saturating_add(above));

            if frame.is_around != Some(is_shown)
                && let Some(least) = frame.least
            {
                self.toplevel.set_min_size(
                    points(least.width),
                    points(least.height).saturating_add(above),
                );
            }
        }

        frame.is_around = Some(is_shown);

        if is_shown {
            frame.is_shown_around(&self.surface, look, (self.scaling, &self.queue));
        } else {
            frame.is_put_away();

            for seated in self.seats.iter_mut() {
                seated.hand = Hand::default();
            }
        }
    }

    pub fn part_pointed_at(&self, surface: &WlSurface) -> Option<Part> {
        self.frame.as_ref()?.part_of(surface)
    }

    fn does(&mut self, name: SeatName, deed: Option<Deed>) {
        match deed {
            None => {}
            Some(Deed::Steers(steer)) => self.is_steered_by(name, steer),
            Some(Deed::Closes) => self.events.push(Event::CloseRequested),

            Some(Deed::Offers { at }) => {
                let [x, y] = at.map(|along| along as i32);

                if let Some(seated) = self.seats.known(name)
                    && let Some(serial) = seated.pressed
                {
                    self.toplevel.show_window_menu(&seated.seat, serial, x, y);
                }
            }
        }
    }

    fn frame_changes(&mut self, look: Look) {
        let now = self.look();

        if now != look {
            self.follow_the_frame();
            self.paint_blank();
        }
    }

    pub fn moves_over_the_frame(&mut self, name: SeatName, part: Part, [x, y]: [f64; 2]) {
        let look = self.look();
        let Some(Lies {
            at: [left, top], ..
        }) = part.lies_around(look.extent, look.framing.lies_free())
        else {
            return;
        };
        let Some(Seated { hand, .. }) = self.seats.known(name) else {
            return;
        };

        let before = hand.cursor();
        let at = [x as f32 + left as f32, y as f32 + top as f32 + ABOVE as f32];
        let deed = hand.moves(part, at, &look);

        if hand.cursor() != before {
            self.show_the_cursor(name);
        }

        self.does(name, deed);
        self.frame_changes(look);
    }

    pub fn goes_on_over_the_frame(&mut self, name: SeatName, at: [f64; 2]) -> bool {
        let over = self.seats.known(name).and_then(|seated| seated.hand.over);

        if let Some(Over { part, .. }) = over {
            self.moves_over_the_frame(name, part, at);
        }

        over.is_some()
    }

    fn hand_over_the_frame(&mut self, name: SeatName) -> Option<&mut Hand> {
        self.seats
            .known(name)
            .map(|seated| &mut seated.hand)
            .filter(|hand| hand.is_over_the_frame())
    }

    pub fn leaves_the_frame(&mut self, name: SeatName) -> bool {
        let look = self.look();
        let Some(hand) = self.hand_over_the_frame(name) else {
            return false;
        };

        hand.over = None;
        hand.pressed = None;
        self.frame_changes(look);

        true
    }

    pub fn strikes_the_frame(&mut self, name: SeatName, stroke: Stroke) -> bool {
        let look = self.look();
        let Some(hand) = self.hand_over_the_frame(name) else {
            return false;
        };

        let deed = hand.strikes(stroke, &look);

        self.does(name, deed);
        self.frame_changes(look);

        true
    }
}

impl Dispatch<WlSurface, Part> for State {
    fn event(
        _: &mut Self,
        _: &WlSurface,
        _: wl_surface::Event,
        _: &Part,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<WlBuffer, Lent> for State {
    fn event(
        _: &mut Self,
        buffer: &WlBuffer,
        event: wl_buffer::Event,
        _: &Lent,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if matches!(event, wl_buffer::Event::Release) {
            buffer.destroy();
        }
    }
}

delegate_noop!(State: WlSubcompositor);
delegate_noop!(State: WlSubsurface);
delegate_noop!(State: WlRegion);

#[cfg(test)]
mod tests {
    use std::num::NonZeroU32;

    use laurus_platform::{
        Button, Control, Cursor, Decorations, Edge, Extent, Framing, Press, Scale, Steer,
    };

    use super::{Deed, Hand, Look, Part, Spot, Stroke, spot_at};

    const ON_THE_BAR: [f32; 2] = [100.0, 20.0];
    const ON_CLOSE: [f32; 2] = [390.0, 20.0];
    const ON_MAXIMIZE: [f32; 2] = [340.0, 20.0];

    fn look() -> Look {
        Look {
            extent: Extent::new(
                NonZeroU32::new(400).expect("a width"),
                NonZeroU32::new(300).expect("a height"),
            ),
            scale: Scale::ONE,
            framing: Framing {
                decorations: Decorations::ByTheBackend,
                ..Framing::default()
            },
            is_active: true,
            lit: None,
        }
    }

    fn maximized() -> Look {
        Look {
            framing: Framing {
                is_maximized: true,
                ..look().framing
            },
            ..look()
        }
    }

    impl Hand {
        fn at(at: [f32; 2]) -> Self {
            let mut hand = Self::default();

            hand.moves(Part::Top, at, &look());

            hand
        }

        fn does(&mut self, press: Press, time: u32) -> Option<Deed> {
            self.strikes(
                Stroke {
                    button: Button::Left,
                    press,
                    time,
                },
                &look(),
            )
        }

        fn clicks(&mut self, time: u32) -> Vec<Deed> {
            [
                self.does(Press::Pressed, time),
                self.does(Press::Released, time + 50),
            ]
            .into_iter()
            .flatten()
            .collect()
        }
    }

    #[test]
    fn what_lies_where_in_the_frame_is_told_by_the_point() {
        let at = |x, y| spot_at([x, y], &look());

        assert_eq!(at(100.0, 20.0), Some(Spot::Bar));
        assert_eq!(at(399.0, 0.0), Some(Spot::Control(Control::Close)));
        assert_eq!(at(355.0, 20.0), Some(Spot::Control(Control::Maximize)));
        assert_eq!(at(300.0, 20.0), Some(Spot::Control(Control::Minimize)));
        assert_eq!(at(267.0, 20.0), Some(Spot::Bar));
        assert_eq!(at(-2.0, 200.0), Some(Spot::Edge(Edge::Left)));
        assert_eq!(at(200.0, 342.0), Some(Spot::Edge(Edge::Bottom)));
        assert_eq!(at(402.0, -3.0), Some(Spot::Edge(Edge::TopRight)));
        assert_eq!(at(200.0, 100.0), None);
        assert_eq!(at(f32::NAN, 10.0), None);

        assert_eq!(spot_at([-2.0, 200.0], &maximized()), None);
        assert_eq!(spot_at([0.0, 0.0], &maximized()), Some(Spot::Bar));
    }

    #[test]
    fn a_press_on_the_bar_moves_the_window_once_it_is_carried() {
        let mut hand = Hand::at(ON_THE_BAR);

        assert_eq!(hand.does(Press::Pressed, 0), None);
        assert_eq!(hand.moves(Part::Top, [101.0, 21.0], &look()), None);
        assert_eq!(
            hand.moves(Part::Top, [110.0, 21.0], &look()),
            Some(Deed::Steers(Steer::Move))
        );
        assert_eq!(hand.moves(Part::Top, [130.0, 21.0], &look()), None);
    }

    #[test]
    fn two_quick_clicks_on_the_bar_maximize_and_two_slow_ones_do_nothing() {
        let mut quick = Hand::at(ON_THE_BAR);
        let mut slow = Hand::at(ON_THE_BAR);
        let mut over_the_turn = Hand::at(ON_THE_BAR);

        quick.clicks(1000);
        slow.clicks(1000);
        over_the_turn.clicks(u32::MAX - 60);

        let maximizes = [Deed::Steers(Steer::Maximize)];

        assert_eq!(quick.clicks(1200), maximizes);
        assert_eq!(quick.clicks(1400), []);
        assert_eq!(slow.clicks(1500), []);
        assert_eq!(over_the_turn.clicks(100), maximizes);
    }

    #[test]
    fn a_control_acts_as_it_is_let_go_and_not_where_the_pointer_has_left_it() {
        let mut closes = Hand::at(ON_CLOSE);
        let mut thinks_again = Hand::at(ON_CLOSE);

        assert_eq!(closes.clicks(0), [Deed::Closes]);

        thinks_again.does(Press::Pressed, 0);
        thinks_again.moves(Part::Top, ON_MAXIMIZE, &look());

        assert_eq!(thinks_again.lights(), None);
        assert_eq!(thinks_again.does(Press::Released, 40), None);
    }

    #[test]
    fn an_edge_is_held_at_once_and_the_pointer_says_which_way_it_goes() {
        let mut hand = Hand::at([-3.0, 200.0]);

        assert_eq!(hand.cursor(), Some(Cursor::ResizeAcross));
        assert_eq!(
            hand.does(Press::Pressed, 0),
            Some(Deed::Steers(Steer::Resize(Edge::Left)))
        );
        assert_eq!(Hand::at(ON_THE_BAR).cursor(), Some(Cursor::Arrow));
        assert_eq!(Hand::default().cursor(), None);
    }
}
