mod eased;
mod followed;
pub(crate) mod menu;
pub(crate) mod pictures;
mod strokes;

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
use laurus_input::{Context, Input, Reads, Source};
use laurus_interface::{
    Button, Eye as Eyes, Interface, PictureId, Run, Seen, Source as From, Way, WritesAt,
};
use laurus_platform::{
    Button as PointerButton, Event, Key, PadButton, Position, Side, Size, Way as Leaning, Writing,
};
use laurus_render::{
    Area, Corner, Gpu, Overlay, Piece, Seeable, SheetId, Sheets, Sight, Standing, View,
};
use laurus_scene::{Clock, Id};

use self::pictures::{Bringing, Come};
pub use self::{
    eased::{Easing, VERBS, the_interface_eases},
    followed::{Following, the_interface_follows},
    strokes::Strokes,
};
use crate::{
    error::{Error, Result},
    game::{Asked, Bound},
    roots::Roots,
    saves::picture_meant,
    stage::watched,
    verbs::tells_it_and_all_above,
    watch::{Eye, Watcher},
};

pub const INTERFACE: &str = "interface";

const CHOOSE: &str = "choose";
const CLICK: &str = "click";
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

#[derive(Clone, Copy, Debug, PartialEq, Resource)]
pub struct Pointing {
    pub at: Option<[f32; 2]>,
    pub has_moved: bool,
    pub chooses_as_far_as_there: bool,
    pub screen: [u32; 2],
    pub words_are_larger_by: f32,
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
            chooses_as_far_as_there: false,
            screen: [1920, 1080],
            words_are_larger_by: 1.0,
        }
    }
}

impl Pointing {
    pub fn hears(&mut self, events: &[Event], world_in: Area) {
        self.screen = [world_in.size.width, world_in.size.height];

        for event in events {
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
        .with(WHEEL, Reads::Wheel { times: 1.0 })
}

fn goes(going: &mut Going, asked: &Input, passed: Duration) -> Vec<Way> {
    let mut goes = Vec::new();
    let mut still_held = None;

    for (action, way) in WAYS {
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
}

impl Hearing<'_> {
    fn no_longer_types_elsewhere(&mut self) {
        if self.interface.typed_in() != self.interface.over() {
            self.chosen.extend(self.interface.is_done_typing());
        }
    }

    fn the_pointer(&mut self, asked: &Input, pointing: &Pointing) {
        if !asked.held(CLICK) {
            self.interface.lets_go();
        }

        let Some(at) = pointing.at else {
            if pointing.has_moved {
                self.interface.points_at(None);
            }

            return;
        };

        if asked.pressed(CLICK) {
            self.interface.points_at(Some(at));
            self.no_longer_types_elsewhere();
            self.chosen.extend(self.interface.presses(
                self.world,
                at,
                pointing.chooses_as_far_as_there,
            ));
        } else if self.interface.is_dragged() {
            self.chosen.extend(self.interface.drags(self.world, at));
        } else if pointing.has_moved {
            self.interface.points_at(Some(at));
        }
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

        if self.interface.over().is_none() {
            self.interface.moves(self.world, Way::Down);
        } else {
            self.chosen.extend(self.interface.chooses(self.world));
        }
    }
}

fn is_told(world: &mut World, button: Entity) {
    let what = world
        .get::<Button>(button)
        .map(|button| button.tells.clone())
        .unwrap_or_default();

    tells_it_and_all_above(world, button, &what);
}

pub fn the_interface_hears(world: &mut World) {
    let pointing = *world.resource::<Pointing>();
    let asked = world.resource::<Asked>().0.clone();
    let strokes = world.resource::<Strokes>().made().to_vec();
    let unseen = world.resource::<Unseen>().0.clone();
    let passed = world.resource::<Clock>().passed_outside;
    let eye = seen_by(watched(world), pointing.screen);

    let chosen = world.resource_scope(|world, mut interface: Mut<'_, Interface>| {
        interface.knows_what_is_unseen(&unseen);
        interface.time_passes(passed);
        interface.writes_larger(pointing.words_are_larger_by);
        interface.lays_out(world, pointing.screen, &eye);

        if !interface.takes_the_keys() {
            world.resource_mut::<Bound>().0.leave(INTERFACE);
            *world.resource_mut::<Going>() = Going::default();

            return Vec::new();
        }

        world.resource_mut::<Bound>().0.enter_above_all(INTERFACE);

        let goes = goes(&mut world.resource_mut::<Going>(), &asked, passed);
        let mut hearing = Hearing {
            interface: &mut interface,
            world,
            chosen: Vec::new(),
        };

        for stroke in strokes {
            let chosen = hearing.interface.types(hearing.world, stroke);

            hearing.chosen.extend(chosen);
        }

        hearing.the_pointer(&asked, &pointing);
        hearing.the_keys(&asked, goes);
        hearing.the_wheel(&asked, &pointing, &eye);

        hearing.chosen
    });

    let is_typed_in = world.resource::<Interface>().typed_in().is_some();

    world
        .resource_mut::<Bound>()
        .0
        .keys_are_typed_with(is_typed_in);

    for button in &chosen {
        is_told(world, *button);
    }

    world.resource_mut::<Chosen>().0 = chosen;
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
    let WritesAt { caret, is_secret } = world.resource_mut::<Interface>().writes_at()?;
    let [x, y] = [0, 1].map(|axis| f64::from(caret.at[axis]) + f64::from(world_in.at[axis]));

    Some(Writing {
        caret: Position { x, y },
        high: f64::from(caret.size[1]),
        is_secret,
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

pub struct Screen {
    roots: Arc<Roots>,
    bringing: Bringing,
    pictures_held: Vec<SheetId>,
    sheets: Sheets,
    corners: Vec<Corner>,
    indices: Vec<u32>,
    pieces: Vec<Piece>,
    sheet_shown: Option<u64>,
    eye: Eye,
    written_again: Receiver<String>,
    saves: PathBuf,
    saved_again: Vec<String>,
    is_of_another_game: bool,
    pub is_hidden: bool,
}

impl Screen {
    pub fn new(gpu: &Gpu, roots: Roots, watcher: &Watcher) -> Self {
        let (eye, written_again) = watcher.eye();

        Self {
            eye,
            written_again,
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
            is_of_another_game: false,
            is_hidden: false,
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
        self.is_of_another_game = true;
        self.bringing.starts_over();

        for sheet in self.pictures_held.drain(..) {
            self.sheets.let_go(sheet);
        }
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
        let levels: Vec<&[u8]> = picture
            .levels
            .iter()
            .map(|level| level.as_flattened())
            .collect();

        self.sheets
            .put_with_levels(sheet, picture.size, &levels)
            .map_err(|source| Error::Render { source })?;
        self.pictures_held.push(sheet);
        interface.give_picture(&come.file, [picture.size.width, picture.size.height]);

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

    fn font(&self, file: &str) -> Result<Vec<u8>> {
        let path: PathBuf = self.roots.found(file)?;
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

    fn brings_a_font(&self, file: &str, interface: &mut Interface) {
        self.eye.on(file);

        let read = self.font(file).and_then(|bytes| {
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
            }

            let to_bt709 = Primaries::WORKING.to(Primaries::BT709);

            interface.draws(&|colour, opacity| ink(to_bt709, colour, opacity));
            self.takes(&interface, world_in)
        })
    }

    fn takes(&mut self, interface: &Interface, world_in: Area) -> Result<()> {
        let drawn = interface.drawn();
        let Some(sheet) = interface.sheet().filter(|_| !drawn.indices.is_empty()) else {
            return Ok(());
        };

        if self.sheet_shown != Some(sheet.revision()) {
            let size = Size {
                width: sheet.across(),
                height: sheet.across(),
            };

            self.sheets
                .put(ITS_SHEET, size, sheet.pixels())
                .map_err(|source| Error::Render { source })?;
            self.sheet_shown = Some(sheet.revision());
        }

        let [left, top] = world_in.at.map(|side| side as f32);

        self.corners
            .extend(drawn.corners.iter().map(|corner| Corner {
                at: [corner.at[0] + left, corner.at[1] + top],
                within: corner.within,
                colour: corner.colour,
            }));
        self.indices.extend(&drawn.indices);
        self.pieces.extend(drawn.runs.iter().map(|run: &Run| Piece {
            first_index: run.first_index,
            indices: run.indices,
            sheet: match run.from {
                From::Sheet => ITS_SHEET,
                From::Picture(picture) => sheet_of(picture),
            },
            within: world_in,
            stands: run.ahead.map(|ahead| Standing {
                ahead,
                left_behind: 0.0,
            }),
        }));

        Ok(())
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
