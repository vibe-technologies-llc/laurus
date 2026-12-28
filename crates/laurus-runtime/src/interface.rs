pub(crate) mod console;
mod eased;
mod followed;
mod gestures;
mod handling;
mod keyboard;
mod keys_shown;
pub(crate) mod menu;
pub(crate) mod pictures;
mod pointer;
pub(crate) mod rows;
mod strokes;
mod unshown;

use std::{
    collections::BTreeSet,
    mem,
    path::{Path, PathBuf},
    sync::{Arc, mpsc::Receiver},
    time::Duration,
};

use bevy_ecs::{
    entity::Entity,
    resource::Resource,
    world::{Mut, World},
};
use laurus_asset::files;
use laurus_color::{Matrix, Primaries, Transfer};
use laurus_core::Asks;
use laurus_input::{Context, Input, Reads, Source};
use laurus_interface::{
    Button, Eye as Eyes, Field, Inked, Interface, LeftOut, PictureId, Pointer, Run, Seen, Sees,
    Slider, Source as From, Speech, Stroke, Unwritten, Way, Words, WritesAt,
};
use laurus_platform::{
    Button as PointerButton, Caps, Event, Key, PadButton, PointerPicture, Position, Press, Scale,
    Side, Size, Surrounding, Way as Leaning, Writing,
};
use laurus_render::{
    Area, Corner, EyeId, Gpu, Overlay, Piece, Seeable, SheetId, Sheets, Shows, Sight, Standing,
    View,
};
use laurus_scene::{Clock, Id, Known};
use laurus_script::HowPressed;

pub use self::{
    eased::{Easing, VERBS, the_interface_eases},
    followed::{Following, the_interface_follows},
    gestures::{Gesture, Gestures, LONGEST_SAID, MOST_GESTURES_IN_A_MOMENT},
    handling::{
        CARRIES, OPENED, PAGES, VERBS as VERBS_OF_HANDLING, Wishes, among_pages, itself_and_above,
        over_what_drags, while_something_is_open,
    },
    keyboard::{KEYBOARD, Keyboard, LastPress, on_the_keyboard},
    keys_shown::{Pads, called, is_of_a_press, is_used_by_a_pad, keys_of},
    strokes::Strokes,
};
pub(crate) use self::{
    gestures::{chord_of, notes_a_pick},
    unshown::is_measured_without_a_screen,
};
use self::{
    gestures::{notes_a_press, notes_a_press_of_a_story, notes_a_second_press, notes_a_stroke},
    pictures::{Bringing, Come, Held},
    pointer::PointerDrawn,
};
use crate::{
    error::{Error, Result},
    game::{Asked, Bound},
    roots::Roots,
    saves::picture_meant,
    stage::watched,
    subtitles::{Captions, TypedWith},
    verbs::{tells_a_press_and_all_above, tells_it_and_all_above},
    watch::{Eye, Watcher},
};

pub const INTERFACE: &str = "interface";

pub(crate) const CHOOSE: &str = "choose";
pub(crate) const CLICK: &str = "click";
const LOOK: &str = "look-at-nothing";
const WHEEL: &str = "wheel-at-nothing";
const WAYS: [(&str, Way); 4] = [
    ("go-left", Way::Left),
    ("go-right", Way::Right),
    ("go-up", Way::Up),
    ("go-down", Way::Down),
];
const GOES_ON_AFTER: Duration = Duration::from_millis(400);
const GOES_ON_EVERY: Duration = Duration::from_millis(90);
const MOST_GONE_IN_A_FRAME: usize = 4;
const SCROLLED_BY_A_NOTCH: f32 = 90.0;
const HIDDEN_BELOW: f32 = 0.25;
const SEEN_AGAIN_FROM: f32 = 0.5;
const MOST_BYTES_OF_A_FONT: u64 = 1 << 26;
const ITS_SHEET: SheetId = SheetId(0);
const THE_KEYBOARDS_SHEET: SheetId = SheetId(u64::MAX);
const THE_SUBTITLES_SHEET: SheetId = SheetId(u64::MAX - 1);

const fn sheet_of(picture: PictureId) -> SheetId {
    SheetId(1 + picture.0 as u64)
}

fn seen_by(view: Option<View>, screen: [u32; 2]) -> impl Fn([f64; 3]) -> Option<Seen> {
    let [width, height] = screen;

    move |at| {
        let view = view?;
        let on_screen = view.on_screen(at.into(), Size { width, height });
        let aside = view.aside(at.into());

        Some(Seen {
            at: on_screen.map(|on_screen| on_screen.at),
            toward: aside.toward,
            metres_ahead: aside.metres_ahead,
            metres_away: aside.metres_away,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Resource)]
pub struct Pointing {
    pub at: Option<[f32; 2]>,
    pub has_moved: bool,
    pub has_pressed: bool,
    pub has_pressed_second: bool,
    pub chooses_as_far_as_there: bool,
    pub screen: [u32; 2],
    pub words_are_larger_by: f32,
    pub moves_less: bool,
    pub sees: Sees,
    pub is_by_a_pad: bool,
    pub pads: Pads,
    pub caps: Caps,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Resource)]
pub struct Unseen(pub BTreeSet<Id>);

#[derive(Debug, Default, Resource)]
pub struct Going(Option<(Way, Duration)>);

#[derive(Clone, Debug, Default, PartialEq, Eq, Resource)]
pub struct Chosen(pub Vec<Entity>);

impl Default for Pointing {
    fn default() -> Self {
        Self {
            at: None,
            has_moved: false,
            has_pressed: false,
            has_pressed_second: false,
            chooses_as_far_as_there: false,
            screen: [1920, 1080],
            words_are_larger_by: 1.0,
            moves_less: false,
            sees: Sees::AsItIsMade,
            is_by_a_pad: false,
            pads: Pads::default(),
            caps: Caps::default(),
        }
    }
}

impl Pointing {
    pub fn hears(&mut self, events: &[Event], world_in: Area) {
        self.screen = [world_in.size.width, world_in.size.height];

        for event in events {
            self.is_by_a_pad = is_used_by_a_pad(event).unwrap_or(self.is_by_a_pad);
            self.has_pressed |= is_of_a_press(event);

            match event {
                Event::PointerEntered { at } | Event::PointerMoved { to: at } => {
                    let [left, top] = world_in.at;

                    self.at = Some([at.x as f32 - left as f32, at.y as f32 - top as f32]);
                    self.has_moved = true;
                }

                Event::PointerLeft | Event::PointerHeld(true) => {
                    self.at = None;
                    self.has_moved = true;
                }

                Event::PointerButton {
                    button: PointerButton::Right,
                    press: Press::Pressed,
                } => self.has_pressed_second = true,

                Event::Modified(held) => self.chooses_as_far_as_there = held.shift,
                Event::Focused(false) => self.chooses_as_far_as_there = false,

                _ => {}
            }
        }
    }
}

pub fn among_buttons() -> Context {
    let leans = |way| Source::Stick {
        side: Side::Left,
        way,
    };
    let goes =
        |key: Key, button: PadButton, way| Reads::button([key.into(), button.into(), leans(way)]);

    let [(left, _), (right, _), (up, _), (down, _)] = WAYS;

    Context::default()
        .with(
            CHOOSE,
            Reads::button([
                Source::from(Key::Enter),
                Key::Space.into(),
                PadButton::South.into(),
            ]),
        )
        .with(CLICK, Reads::button([PointerButton::Left]))
        .with(left, goes(Key::ArrowLeft, PadButton::Left, Leaning::Left))
        .with(
            right,
            goes(Key::ArrowRight, PadButton::Right, Leaning::Right),
        )
        .with(up, goes(Key::ArrowUp, PadButton::Up, Leaning::Up))
        .with(down, goes(Key::ArrowDown, PadButton::Down, Leaning::Down))
        .with(LOOK, Reads::Push { times: 1.0 })
        .with(WHEEL, Reads::wheel(1.0))
}

fn goes(going: &mut Going, asked: &Input, passed: Duration) -> Vec<Way> {
    goes_by(going, asked, passed, WAYS)
}

fn goes_by(going: &mut Going, asked: &Input, passed: Duration, ways: [(&str, Way); 4]) -> Vec<Way> {
    let mut goes = Vec::new();
    let mut still_held = None;

    for (action, way) in ways {
        if asked.pressed(action) {
            goes.push(way);
            still_held = Some((way, GOES_ON_AFTER));
        } else if asked.held(action)
            && let Some((held, left)) = going.0
            && held == way
        {
            let mut left = left.checked_sub(passed);

            while left.is_none() && goes.len() < MOST_GONE_IN_A_FRAME {
                goes.push(way);
                left = GOES_ON_EVERY.checked_sub(passed);
            }

            still_held = still_held.or(Some((way, left.unwrap_or(GOES_ON_EVERY))));
        }
    }

    going.0 = still_held;

    goes
}

struct Hearing<'a> {
    interface: &'a mut Interface,
    world: &'a mut World,
    chosen: Vec<Entity>,
    pressed_twice: Vec<usize>,
    pressed_second: Vec<(usize, Entity)>,
}

impl Hearing<'_> {
    fn notes_a_second_press_in_a_row(&mut self, of: Entity) -> bool {
        let is_twice = self.interface.is_pressed_twice(of);

        if is_twice {
            self.pressed_twice.push(self.chosen.len());
        }

        is_twice
    }

    fn hears_the_second_button(&mut self, pointing: &Pointing) {
        let Some(of) = self.pressed_by_the_second_button(pointing) else {
            return;
        };

        notes_a_second_press(self.world, of);
        self.pressed_second.push((self.chosen.len(), of));
    }

    fn pressed_by_the_second_button(&self, pointing: &Pointing) -> Option<Entity> {
        let at = pointing.at.filter(|_| pointing.has_pressed_second)?;

        self.interface.presses_by_the_second_button(at)
    }

    fn no_longer_types_elsewhere(&mut self) {
        if self.interface.typed_in() != self.interface.over() {
            self.chosen.extend(self.interface.is_done_typing());
        }
    }

    fn is_made(&mut self, stroke: Stroke) {
        notes_a_stroke(self.world, self.interface, &stroke);

        match stroke {
            Stroke::AsksOf { id, asks } => {
                self.is_asked_of(&id, &asks);
            }

            Stroke::PressesTwice { id } => {
                let before = self.chosen.len();

                if let Some(of) = self.is_asked_of(&id, &Asks::ChoosesIt) {
                    let twice = (before..self.chosen.len()).filter(|at| self.chosen[*at] == of);

                    self.pressed_twice.extend(twice);
                }
            }

            Stroke::PressesSecond { id } => {
                let heard = self
                    .world
                    .resource::<Known>()
                    .entity(&id)
                    .filter(|of| self.interface.hears_the_second_button_of(*of));

                if let Some(of) = heard {
                    self.pressed_second.push((self.chosen.len(), of));
                }
            }

            stroke => self.chosen.extend(self.interface.types(self.world, stroke)),
        }
    }

    fn is_asked_of(&mut self, id: &Id, asks: &Asks) -> Option<Entity> {
        let of = self.world.resource::<Known>().entity(id)?;

        self.chosen
            .extend(self.interface.is_asked(self.world, of, asks));

        Some(of)
    }

    fn the_pointer(&mut self, asked: &Input, pointing: &Pointing) {
        if !asked.held(CLICK) {
            let chosen = self.interface.lets_go(self.world);

            if let Some(of) = chosen {
                let is_twice = self.notes_a_second_press_in_a_row(of);

                notes_a_press(self.world, of, is_twice);
            }

            self.chosen.extend(chosen);
        }

        if !asked.held(CHOOSE) {
            self.interface.lets_the_keys_go();
        }

        let Some(at) = pointing.at else {
            if pointing.has_moved {
                self.interface.points_at(None);
            }

            return;
        };

        if asked.pressed(CLICK) && self.interface.keeps_from(at) {
            return;
        }

        if asked.pressed(CLICK) && self.interface.presses_a_bar(self.world, at) {
            return;
        }

        if asked.pressed(CLICK) && self.interface.carries().is_some() {
            self.interface.points_at(Some(at));
            self.interface.chooses(self.world);
        } else if asked.pressed(CLICK) {
            self.interface.points_at(Some(at));
            self.no_longer_types_elsewhere();

            let typed_before = self.interface.typed_in();
            let pressed = self
                .interface
                .presses(self.world, at, pointing.chooses_as_far_as_there);
            let begun_typing = self
                .interface
                .typed_in()
                .filter(|of| Some(*of) != typed_before);

            let is_twice = pressed.is_some_and(|of| self.notes_a_second_press_in_a_row(of));

            if let Some(of) = pressed
                .filter(|of| self.world.get::<Slider>(*of).is_none())
                .or(begun_typing)
            {
                notes_a_press(self.world, of, is_twice);
            }

            self.chosen.extend(pressed);
        } else if self.interface.is_dragged() {
            self.chosen.extend(self.interface.drags(self.world, at));
        } else if pointing.has_moved {
            self.interface.points_at(Some(at));
        }
    }

    fn the_keyboard_hears(&mut self, asked: &Input, passed: Duration, pointing: &Pointing) {
        let typed_in = self.interface.typed_in();
        let says = typed_in
            .and_then(|of| self.world.get::<Words>(of))
            .map(|words| words.says.clone())
            .unwrap_or_default();

        let strokes = self
            .world
            .resource_scope(|_, mut keyboard: Mut<'_, Keyboard>| {
                keyboard.hears(asked, passed, &says, pointing)
            });

        for stroke in strokes {
            self.world.resource_mut::<Strokes>().makes(stroke.clone());
            notes_a_stroke(self.world, self.interface, &stroke);

            let chosen = self.interface.types(self.world, stroke);

            self.chosen.extend(chosen);
        }
    }

    fn the_keyboard_follows(&mut self, pointing: &Pointing) {
        let typed_in = self.interface.typed_in();
        let is_of_lines = typed_in
            .and_then(|of| self.world.get::<Field>(of))
            .is_some_and(|field| field.shows_lines() > 1);
        let by_a_pad = *self.world.resource::<LastPress>() == LastPress::Pad;
        let speech = self.world.get_resource_or_init::<Speech>().clone();

        let room = self
            .world
            .resource_scope(|_, mut keyboard: Mut<'_, Keyboard>| {
                keyboard.follows(typed_in, is_of_lines, by_a_pad, pointing, &speech);
                keyboard.room_below(pointing.screen)
            });
        let bound = &mut self.world.resource_mut::<Bound>().0;

        if room.is_some() {
            bound.enter_above_all(KEYBOARD);
        } else {
            bound.leave(KEYBOARD);
        }

        self.interface.makes_room_below(room.unwrap_or_default());
    }

    fn the_wheel(&mut self, asked: &Input, pointing: &Pointing, eye: Eyes<'_>) {
        let notches = asked.along(WHEEL);

        if notches != 0.0
            && let Some(at) = pointing.at
            && self
                .interface
                .scrolls(self.world, at, -notches * SCROLLED_BY_A_NOTCH)
        {
            self.interface.lays_out(self.world, pointing.screen, eye);
            self.interface.points_at(Some(at));
        }
    }

    fn the_keys(&mut self, asked: &Input, goes: Vec<Way>) {
        for way in goes {
            self.chosen.extend(self.interface.moves(self.world, way));
            self.no_longer_types_elsewhere();
        }

        if !asked.pressed(CHOOSE) {
            return;
        }

        match self.interface.over() {
            None => {
                self.interface.moves(self.world, Way::Down);
            }

            Some(over) => {
                self.interface.holds_down_by_the_keys(over);
                self.chosen.extend(self.interface.chooses(self.world));
            }
        }
    }
}

fn typed_with(world: &World, screen: [u32; 2]) -> Option<TypedWith> {
    let room_below = world.get_resource::<Keyboard>()?.room_below(screen)?;
    let interface = world.get_resource::<Interface>()?;

    Some(TypedWith {
        room_below,
        into: interface
            .typed_in()
            .and_then(|field| interface.is_laid_in(field)),
    })
}

fn says_what_is_unworn(interface: &mut Interface) {
    for unworn in interface.take_what_is_newly_unworn() {
        tracing::warn!(%unworn, "a style is left out, and what wears it is shown as it is written");
    }
}

pub(crate) fn says_what_is_not_said(interface: &mut Interface) {
    if let Some(LeftOut { blocks, most }) = interface.take_what_is_newly_left_out() {
        tracing::warn!(
            blocks,
            most,
            "more is of the interface than is laid out; the last rows of the longest lists are left out"
        );
    }

    for amiss in interface.take_what_is_newly_amiss() {
        tracing::warn!("{amiss}");
    }

    for unsaid in interface.take_what_is_newly_unsaid() {
        tracing::warn!("{unsaid}");
    }

    for Unwritten { letter, script } in interface.take_what_no_font_writes() {
        tracing::warn!(
            %letter,
            script,
            "no font has a letter that is shown; a project names one for a script under fonts"
        );
    }
}

fn what_it_tells(world: &World, button: Entity) -> String {
    world
        .get::<Button>(button)
        .map(|button| button.tells.clone())
        .unwrap_or_default()
}

fn is_told(world: &mut World, button: Entity) {
    let what = what_it_tells(world, button);

    tells_it_and_all_above(world, button, &what);
}

fn is_told_of_a_press(world: &mut World, button: Entity, how: HowPressed) {
    let what = what_it_tells(world, button);

    tells_a_press_and_all_above(world, button, &what, how);
}

#[derive(Default)]
struct Heard {
    chosen: Vec<Entity>,
    pressed_twice: Vec<usize>,
    pressed_second: Vec<(usize, Entity)>,
}

pub fn the_interface_hears(world: &mut World) {
    let pointing = world.resource::<Pointing>().clone();
    let asked = world.resource::<Asked>().0.clone();
    let strokes = world.resource::<Strokes>().made().to_vec();
    let unseen = world.resource::<Unseen>().0.clone();
    let passed = world.resource::<Clock>().passed_outside;
    let wishes = world.resource_mut::<Wishes>().are_taken();
    let eye = seen_by(watched(world), pointing.screen);

    let Heard {
        chosen,
        pressed_twice,
        pressed_second,
    } = world.resource_scope(|world, mut interface: Mut<'_, Interface>| {
        interface.knows_what_is_unseen(&unseen);
        interface.time_passes(passed);
        interface.writes_larger(pointing.words_are_larger_by);
        interface.is_seen(pointing.sees);
        interface.lays_out(world, pointing.screen, &eye);
        says_what_is_unworn(&mut interface);
        says_what_is_not_said(&mut interface);

        if !interface.takes_the_keys() {
            world.resource_mut::<Bound>().0.leave(INTERFACE);
            world.resource_mut::<Bound>().0.leave(KEYBOARD);
            handling::is_no_longer_heard(world);
            world.resource_mut::<Keyboard>().closes();
            interface.makes_room_below(0.0);
            *world.resource_mut::<Going>() = Going::default();

            return Heard::default();
        }

        world.resource_mut::<Bound>().0.enter_above_all(INTERFACE);

        let goes = goes(&mut world.resource_mut::<Going>(), &asked, passed);
        let mut hearing = Hearing {
            interface: &mut interface,
            world,
            chosen: Vec::new(),
            pressed_twice: Vec::new(),
            pressed_second: Vec::new(),
        };

        for (of, asks) in wishes {
            let chosen = hearing.interface.is_asked(hearing.world, of, &asks);

            for of in &chosen {
                notes_a_press_of_a_story(hearing.world, *of);
            }

            hearing.chosen.extend(chosen);

            if asks == Asks::ChoosesIt {
                hearing
                    .interface
                    .lays_out(hearing.world, pointing.screen, &eye);
            }
        }

        for stroke in strokes {
            let chooses = matches!(
                stroke,
                Stroke::AsksOf {
                    asks: Asks::ChoosesIt,
                    ..
                } | Stroke::PressesTwice { .. }
            );

            hearing.is_made(stroke);

            if chooses {
                hearing
                    .interface
                    .lays_out(hearing.world, pointing.screen, &eye);
            }
        }

        hearing.chosen.extend(handling::hears_what_goes_on_beside(
            hearing.interface,
            hearing.world,
            &asked,
        ));

        hearing.the_keyboard_hears(&asked, passed, &pointing);
        hearing.the_pointer(&asked, &pointing);
        hearing.the_keys(&asked, goes);
        hearing.the_wheel(&asked, &pointing, &eye);
        hearing.the_keyboard_follows(&pointing);
        handling::is_heard_while_it_lasts(hearing.interface, hearing.world);
        hearing.hears_the_second_button(&pointing);

        Heard {
            chosen: hearing.chosen,
            pressed_twice: hearing.pressed_twice,
            pressed_second: hearing.pressed_second,
        }
    });

    handling::scripts_hear_what_was_handled(world);
    handling::scripts_hear_what_is_stood_on(world);

    let interface = &mut *world.resource_mut::<Interface>();
    let is_typed_in = interface.typed_in().is_some() || interface.is_open();
    let choices = interface.take_choices_made();

    world
        .resource_mut::<Bound>()
        .0
        .keys_are_typed_with(is_typed_in);

    let mut pressed_second = pressed_second.into_iter().peekable();

    for (at, button) in chosen.iter().enumerate() {
        while let Some((_, second)) = pressed_second.next_if(|(before, _)| *before <= at) {
            is_told_of_a_press(world, second, HowPressed::BySecondButton);
        }

        if pressed_twice.contains(&at) {
            is_told_of_a_press(world, *button, HowPressed::Twice);
        } else {
            is_told(world, *button);
        }
    }

    for (_, second) in pressed_second {
        is_told_of_a_press(world, second, HowPressed::BySecondButton);
    }

    for choice in &choices {
        handling::is_told_of_a_choice(world, *choice);
    }

    world.resource_mut::<Chosen>().0 = chosen.into_iter().chain(choices).collect();
}

pub(crate) const fn eye_in(panel: Entity) -> EyeId {
    EyeId(panel.to_bits())
}

pub(crate) fn looked_for(world: &mut World, screen: Size) -> Vec<Sight> {
    let [wide, high] = [screen.width, screen.height].map(|side| side.max(1) as f32);

    let sights: Vec<Sight> = world
        .resource::<Interface>()
        .sights()
        .into_iter()
        .map(|sight| Sight {
            whose: sight.of.to_bits(),
            at: [sight.rect.at[0] / wide, sight.rect.at[1] / high],
            size: [sight.rect.size[0] / wide, sight.rect.size[1] / high],
            metres_ahead: sight.ahead,
        })
        .collect();

    if sights.is_empty() {
        world.resource_mut::<Unseen>().0.clear();
    }

    sights
}

pub(crate) fn hears_what_was_seen(world: &mut World, seen: &[Seeable]) {
    let before = mem::take(&mut world.resource_mut::<Unseen>().0);

    let unseen = seen
        .iter()
        .filter_map(|one| {
            let id = world.get::<Id>(Entity::try_from_bits(one.whose)?)?;
            let least = if before.contains(id) {
                SEEN_AGAIN_FROM
            } else {
                HIDDEN_BELOW
            };

            (one.share < least).then(|| id.clone())
        })
        .collect();

    world.resource_mut::<Unseen>().0 = unseen;
}

pub(crate) fn writes_at(world: &mut World, world_in: Area) -> Option<Writing> {
    let WritesAt {
        caret,
        is_of_lines,
        is_secret,
    } = world.resource_mut::<Interface>().writes_at()?;
    let around = world
        .resource::<Interface>()
        .what_is_typed(world)
        .filter(|_| !is_secret)
        .map(|(says, caret)| Surrounding::of(says, caret.at, caret.from));
    let [x, y] = [0, 1].map(|axis| f64::from(caret.at[axis]) + f64::from(world_in.at[axis]));

    Some(Writing {
        caret: Position { x, y },
        high: f64::from(caret.size[1]),
        is_of_lines,
        is_secret,
        around,
    })
}

fn ink(to_bt709: Option<Matrix>, colour: [f32; 3], opacity: f32) -> [f32; 4] {
    let colour = colour.map(f64::from);
    let opacity = f64::from(opacity.clamp(0.0, 1.0));

    let [red, green, blue] = to_bt709
        .map_or(colour, |to| to * colour)
        .map(|part| (Transfer::Srgb.encoded(part) * opacity) as f32);

    [red, green, blue, opacity as f32]
}

pub(crate) fn inked(colour: [f32; 3]) -> [f32; 4] {
    ink(Primaries::WORKING.to(Primaries::BT709), colour, 1.0)
}

pub(crate) fn font_of(roots: &Roots, file: &str) -> Result<Vec<u8>> {
    let path: PathBuf = roots.found(file)?;
    let reading = |source| Error::ReadingAFont {
        path: path.clone(),
        source,
    };

    let bytes = files::bytes_of(&path).map_err(reading)?;

    if bytes > MOST_BYTES_OF_A_FONT {
        return Err(Error::FontTooLarge { path, bytes });
    }

    files::read(&path).map_err(reading)
}

pub struct Screen {
    roots: Arc<Roots>,
    bringing: Bringing,
    pictures_held: Vec<SheetId>,
    sheets: Sheets,
    corners: Vec<Corner>,
    indices: Vec<u32>,
    pieces: Vec<Piece>,
    sheet_shown: Option<u64>,
    keyboard_sheet_shown: Option<u64>,
    subtitles_sheet_shown: Option<u64>,
    eye: Eye,
    written_again: Receiver<String>,
    fonts_written_again: Vec<String>,
    pointer_drawn: PointerDrawn,
    saves: PathBuf,
    saved_again: Vec<String>,
    is_of_another_game: bool,
    left_behind_what_hides_it: f32,
    pub is_hidden: bool,
}

impl Screen {
    pub fn new(gpu: &Gpu, roots: Roots, watcher: &Watcher) -> Self {
        let (eye, written_again) = watcher.eye();

        Self {
            eye,
            written_again,
            fonts_written_again: Vec::new(),
            pointer_drawn: PointerDrawn::new(watcher),
            saves: PathBuf::new(),
            saved_again: Vec::new(),
            roots: Arc::new(roots),
            bringing: Bringing::default(),
            pictures_held: Vec::new(),
            sheets: Sheets::new(gpu),
            corners: Vec::new(),
            indices: Vec::new(),
            pieces: Vec::new(),
            sheet_shown: None,
            keyboard_sheet_shown: None,
            subtitles_sheet_shown: None,
            is_of_another_game: false,
            left_behind_what_hides_it: 0.0,
            is_hidden: false,
        }
    }

    #[must_use]
    pub fn seen_through_what_hides_it(self, share: f32) -> Self {
        Self {
            left_behind_what_hides_it: share,
            ..self
        }
    }

    #[must_use]
    pub fn showing_the_saves_in(self, folder: &Path) -> Self {
        Self {
            saves: folder.to_owned(),
            ..self
        }
    }

    pub fn shows_again(&mut self, picture: String) {
        self.saved_again.push(picture);
    }

    fn brings(&mut self, picture: String) {
        let kept_at = picture_meant(&self.saves, &picture);

        self.bringing.brings(&self.roots, picture, kept_at);
    }

    pub fn shows_another_game(&mut self) {
        self.sheet_shown = None;
        self.keyboard_sheet_shown = None;
        self.subtitles_sheet_shown = None;
        self.is_of_another_game = true;
        self.bringing.starts_over();
        self.pointer_drawn.starts_over();

        for sheet in self.pictures_held.drain(..) {
            self.sheets.let_go(sheet);
        }
    }

    pub fn draws_the_pointer(
        &mut self,
        pointer: Option<&Pointer>,
        scale: Scale,
    ) -> Option<Arc<PointerPicture>> {
        self.pointer_drawn.follows(&self.roots, pointer, scale)
    }

    fn takes_a_picture(&mut self, come: Come, interface: &mut Interface) -> Result<()> {
        let picture = match come.picture {
            Ok(picture) => picture,

            Err(error) => {
                tracing::warn!(
                    error = &error as &dyn std::error::Error,
                    "a picture is left out"
                );

                return Ok(());
            }
        };
        let Some(sheet) = interface.picture(&come.file).map(sheet_of) else {
            return Ok(());
        };
        let size = picture.size();

        match &picture {
            Held::Bytes(levels) => {
                let levels: Vec<&[u8]> = levels
                    .levels
                    .iter()
                    .map(|level| level.as_flattened())
                    .collect();

                self.sheets.put_with_levels(sheet, size, &levels)
            }

            Held::PastBt709(levels) => {
                let halves = levels.as_halves();
                let levels: Vec<&[u8]> = halves.iter().map(Vec::as_slice).collect();

                self.sheets.put_past_bt709(sheet, size, &levels)
            }
        }
        .map_err(|source| Error::Render { source })?;
        self.pictures_held.push(sheet);
        interface.give_picture(&come.file, [size.width, size.height]);

        Ok(())
    }

    pub fn shows_once_all_is_there(
        &mut self,
        world: &mut World,
        world_in: Area,
        view: &View,
    ) -> Result<()> {
        self.shows(world, world_in, view)?;

        while let Some(come) = self.bringing.waits_for_one() {
            world.resource_scope(|_, mut interface: Mut<'_, Interface>| {
                self.takes_a_picture(come, &mut interface)
            })?;
            self.shows(world, world_in, view)?;
        }

        Ok(())
    }

    fn brings_a_font(&self, file: &str, interface: &mut Interface) {
        self.eye.on(file);

        let read = font_of(&self.roots, file).and_then(|bytes| {
            interface
                .give_font(file, bytes)
                .then_some(())
                .ok_or_else(|| Error::NotAFont { path: file.into() })
        });

        if let Err(error) = read {
            interface.give_font(file, Vec::new());
            tracing::warn!(
                error = &error as &dyn std::error::Error,
                "words are shown in the font of the engine"
            );
        }
    }

    pub fn inks(&self, world: &mut World, speech: &Speech, (says, size): (&str, f32)) -> Inked {
        let mut interface = world.resource_mut::<Interface>();

        let inked = interface.inks(says, size, speech);
        let lacking = interface.fonts_lacking();

        if lacking.is_empty() {
            return inked;
        }

        for file in &lacking {
            self.brings_a_font(file, &mut interface);
        }

        interface.inks(says, size, speech)
    }

    pub fn shows(&mut self, world: &mut World, world_in: Area, view: &View) -> Result<()> {
        self.shows_seen_from(world, world_in, Some(*view))
    }

    pub fn shows_over_nothing(&mut self, world: &mut World, world_in: Area) -> Result<()> {
        self.shows_seen_from(world, world_in, None)
    }

    fn shows_seen_from(
        &mut self,
        world: &mut World,
        world_in: Area,
        view: Option<View>,
    ) -> Result<()> {
        self.corners.clear();
        self.indices.clear();
        self.pieces.clear();

        if self.is_hidden || world_in.is_empty() {
            return Ok(());
        }

        world.resource_scope(|world, mut interface: Mut<'_, Interface>| {
            let size = [world_in.size.width, world_in.size.height];

            if let Some(Unseen(unseen)) = world.get_resource() {
                interface.knows_what_is_unseen(unseen);
            }

            if let Some(pointing) = world.get_resource::<Pointing>() {
                interface.writes_larger(pointing.words_are_larger_by);
                interface.is_seen(pointing.sees);
            }

            let eye = seen_by(view, size);

            if mem::take(&mut self.is_of_another_game) {
                interface.forgets_its_pictures();
            }

            while let Ok(file) = self.written_again.try_recv() {
                if interface.picture(&file).is_some() {
                    self.brings(file);
                } else {
                    self.brings_a_font(&file, &mut interface);
                    self.fonts_written_again.push(file);
                }
            }

            for picture in mem::take(&mut self.saved_again) {
                if interface.picture(&picture).is_some() {
                    self.brings(picture);
                }
            }

            for come in self.bringing.have_come() {
                self.takes_a_picture(come, &mut interface)?;
            }

            interface.lays_out(world, size, &eye);
            says_what_is_unworn(&mut interface);
            says_what_is_not_said(&mut interface);

            for lacking in interface.pictures_lacking() {
                self.eye.on(&lacking.file);
                self.brings(lacking.file);
            }

            let lacking = interface.fonts_lacking();

            if !lacking.is_empty() {
                for file in &lacking {
                    self.brings_a_font(file, &mut interface);
                }

                interface.lays_out(world, size, &eye);
                says_what_is_not_said(&mut interface);
            }

            let to_bt709 = Primaries::WORKING.to(Primaries::BT709);

            interface.draws(&|colour, opacity| ink(to_bt709, colour, opacity));
            self.takes(&interface, world_in)?;

            let larger = world
                .get_resource::<Pointing>()
                .map_or(1.0, |pointing| pointing.words_are_larger_by);

            if let Some(mut keyboard) = world.get_resource_mut::<Keyboard>()
                && let Some(keys) = keyboard.shows(
                    size,
                    larger,
                    &|file, interface| self.brings_a_font(file, interface),
                    &|colour, opacity| ink(to_bt709, colour, opacity),
                )
            {
                self.takes_the_keyboard(keys, world_in)?;
            }

            Ok(())
        })
    }

    pub(crate) fn shows_captions(
        &mut self,
        captions: &mut Captions,
        world: &World,
        world_in: Area,
    ) -> Result<()> {
        let fonts_written_again = mem::take(&mut self.fonts_written_again);

        for file in fonts_written_again {
            captions.takes_a_font_again(&file, &|file, interface| {
                self.brings_a_font(file, interface);
            });
        }

        if self.is_hidden || world_in.is_empty() {
            return Ok(());
        }

        let to_bt709 = Primaries::WORKING.to(Primaries::BT709);
        let size = [world_in.size.width, world_in.size.height];

        let ink = |colour, opacity| ink(to_bt709, colour, opacity);
        let brings = |file: &str, interface: &mut Interface| self.brings_a_font(file, interface);

        if let Some(said) = captions.shows(size, typed_with(world, size), &ink, &brings) {
            self.subtitles_sheet_shown = self.takes_on(
                said,
                world_in,
                THE_SUBTITLES_SHEET,
                self.subtitles_sheet_shown,
            )?;
        }

        Ok(())
    }

    fn takes(&mut self, interface: &Interface, world_in: Area) -> Result<()> {
        self.sheet_shown = self.takes_on(interface, world_in, ITS_SHEET, self.sheet_shown)?;

        Ok(())
    }

    fn takes_the_keyboard(&mut self, interface: &Interface, world_in: Area) -> Result<()> {
        self.keyboard_sheet_shown = self.takes_on(
            interface,
            world_in,
            THE_KEYBOARDS_SHEET,
            self.keyboard_sheet_shown,
        )?;

        Ok(())
    }

    fn takes_on(
        &mut self,
        interface: &Interface,
        world_in: Area,
        ground: SheetId,
        shown: Option<u64>,
    ) -> Result<Option<u64>> {
        let drawn = interface.drawn();
        let Some(sheet) = interface.sheet().filter(|_| !drawn.indices.is_empty()) else {
            return Ok(shown);
        };

        let mut shown = shown;

        if shown != Some(sheet.revision()) {
            let size = Size {
                width: sheet.across(),
                height: sheet.across(),
            };

            self.sheets
                .put(ground, size, sheet.pixels())
                .map_err(|source| Error::Render { source })?;
            shown = Some(sheet.revision());
        }

        let [left, top] = world_in.at.map(|side| side as f32);
        let first_corner = self.corners.len() as u32;
        let first_index = self.indices.len() as u32;

        self.corners
            .extend(drawn.corners.iter().map(|corner| Corner {
                at: [corner.at[0] + left, corner.at[1] + top],
                within: corner.within,
                colour: corner.colour,
            }));
        self.indices
            .extend(drawn.indices.iter().map(|index| index + first_corner));
        self.pieces.extend(drawn.runs.iter().map(|run: &Run| Piece {
            first_index: run.first_index + first_index,
            indices: run.indices,
            shows: match run.from {
                From::Sheet => Shows::Sheet(ground),
                From::Picture(picture) => Shows::Sheet(sheet_of(picture)),
                From::Eye(shown_by) => Shows::Eye(eye_in(shown_by)),
            },
            within: world_in,
            stands: run.ahead.map(|ahead| Standing {
                ahead,
                left_behind: self.left_behind_what_hides_it,
            }),
        }));

        Ok(shown)
    }

    pub fn overlay(&self) -> Overlay<'_> {
        Overlay {
            corners: &self.corners,
            indices: &self.indices,
            pieces: &self.pieces,
            sheets: &self.sheets,
        }
    }
}

#[cfg(test)]
mod tests;
