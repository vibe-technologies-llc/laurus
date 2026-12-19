use std::{path::PathBuf, sync::mpsc::Receiver};

use bevy_ecs::{
    entity::Entity,
    hierarchy::ChildOf,
    resource::Resource,
    world::{Mut, World},
};
use laurus_asset::files;
use laurus_color::{Matrix, Primaries, Transfer};
use laurus_input::{Context, Input, Reads, Source, Way as Leaning};
use laurus_interface::{Button, Interface, Way};
use laurus_platform::{Button as PointerButton, Event, Key, PadButton, Side, Size};
use laurus_render::{Area, Corner, Gpu, Overlay, Piece, SheetId, Sheets};
use laurus_script::{Said, Telling, Told};

use crate::{
    error::{Error, Result},
    game::{Asked, Bound},
    roots::Roots,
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
const MOST_BYTES_OF_A_FONT: u64 = 1 << 26;
const ITS_SHEET: SheetId = SheetId(0);

#[derive(Clone, Copy, Debug, PartialEq, Resource)]
pub struct Pointing {
    pub at: Option<[f32; 2]>,
    pub has_moved: bool,
    pub screen: [u32; 2],
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Resource)]
pub struct Chosen(pub Vec<Entity>);

impl Default for Pointing {
    fn default() -> Self {
        Self {
            at: None,
            has_moved: false,
            screen: [1920, 1080],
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

fn heard(interface: &mut Interface, asked: &Input, pointing: &Pointing) -> Option<Entity> {
    if pointing.has_moved {
        interface.points_at(pointing.at);
    }

    if asked.pressed(CLICK)
        && let Some(clicked) = interface.points_at(pointing.at)
    {
        return Some(clicked);
    }

    for (action, way) in WAYS {
        if asked.pressed(action) {
            interface.moves(way);
        }
    }

    if !asked.pressed(CHOOSE) {
        return None;
    }

    let over = interface.over();

    if over.is_none() {
        interface.moves(Way::Down);
    }

    over
}

fn is_told(world: &mut World, button: Entity) {
    let Some(what) = world
        .get::<Button>(button)
        .map(|button| button.tells.clone())
        .filter(|tells| !tells.is_empty())
    else {
        return;
    };

    let mut to = Some(button);

    while let Some(one) = to {
        world.resource_mut::<Told>().0.push(Telling {
            to: one,
            what: what.clone(),
            with_it: Said::Entity(button),
        });
        to = world.get::<ChildOf>(one).map(ChildOf::parent);
    }
}

pub fn the_interface_hears(world: &mut World) {
    let pointing = *world.resource::<Pointing>();
    let asked = world.resource::<Asked>().0.clone();

    let chosen = world.resource_scope(|world, mut interface: Mut<'_, Interface>| {
        interface.lays_out(world, pointing.screen);

        let controls = &mut world.resource_mut::<Bound>().0;

        if interface.has_buttons() {
            controls.enter_above_all(INTERFACE);

            heard(&mut interface, &asked, &pointing)
        } else {
            controls.leave(INTERFACE);

            None
        }
    });

    world.resource_mut::<Chosen>().0 = chosen.into_iter().collect();

    if let Some(button) = chosen {
        is_told(world, button);
    }
}

fn ink(to_bt709: Option<Matrix>, colour: [f32; 3], opacity: f32) -> [u8; 4] {
    let colour = colour.map(f64::from);
    let opacity = f64::from(opacity.clamp(0.0, 1.0));
    let byte = |part: f64| (part * 255.0).round() as u8;

    let [red, green, blue] = to_bt709
        .map_or(colour, |to| to * colour)
        .map(|part| byte(Transfer::Srgb.encoded(part.clamp(0.0, 1.0)) * opacity));

    [red, green, blue, byte(opacity)]
}

pub struct Screen {
    roots: Roots,
    sheets: Sheets,
    corners: Vec<Corner>,
    indices: Vec<u32>,
    pieces: Vec<Piece>,
    sheet_shown: Option<u64>,
    eye: Eye,
    written_again: Receiver<String>,
    pub is_hidden: bool,
}

impl Screen {
    pub fn new(gpu: &Gpu, roots: Roots, watcher: &Watcher) -> Self {
        let (eye, written_again) = watcher.eye();

        Self {
            eye,
            written_again,
            roots,
            sheets: Sheets::new(gpu),
            corners: Vec::new(),
            indices: Vec::new(),
            pieces: Vec::new(),
            sheet_shown: None,
            is_hidden: false,
        }
    }

    pub const fn shows_another_game(&mut self) {
        self.sheet_shown = None;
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

    pub fn shows(&mut self, world: &mut World, world_in: Area) -> Result<()> {
        self.corners.clear();
        self.indices.clear();
        self.pieces.clear();

        if self.is_hidden || world_in.is_empty() {
            return Ok(());
        }

        world.resource_scope(|world, mut interface: Mut<'_, Interface>| {
            let size = [world_in.size.width, world_in.size.height];

            for file in self.written_again.try_iter() {
                self.brings_a_font(&file, &mut interface);
            }

            interface.lays_out(world, size);

            let lacking = interface.fonts_lacking();

            if !lacking.is_empty() {
                for file in &lacking {
                    self.brings_a_font(file, &mut interface);
                }

                interface.lays_out(world, size);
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
        self.pieces.push(Piece {
            first_index: 0,
            indices: drawn.indices.len() as u32,
            sheet: ITS_SHEET,
            within: world_in,
        });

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
mod tests {
    use std::time::Duration;

    use laurus_interface::{Interface, Panel};
    use laurus_platform::{Button, Event, Key, Position, Press, Size};
    use laurus_render::Area;
    use laurus_scene::{Id, Known, Scene};
    use laurus_script::{Faults, Scripts};

    use super::{Chosen, INTERFACE, Pointing};
    use crate::{
        game::{Bound, Game},
        preferences::Volumes,
    };

    const A_SIXTIETH: Duration = Duration::from_nanos(1_000_000_000 / 60 + 1);

    fn with_the_sample_menu() -> Game {
        let mut game = Game::default();

        let menu: Scene = Scene::read(include_str!("../../../scenes/menu.toml"), game.registry())
            .expect("a menu");

        game.world
            .resource_mut::<Scripts>()
            .read(
                "scripts/menu.rhai",
                include_str!("../../../scenes/scripts/menu.rhai"),
            )
            .expect("a script");
        game.begin(&menu).expect("it begins");

        game
    }

    fn tap(game: &mut Game, key: Key) {
        for press in [Press::Pressed, Press::Released] {
            game.world
                .resource_mut::<Bound>()
                .0
                .hear(&Event::Key { key, press });
            game.advance(A_SIXTIETH);
        }

        let faults = &game.world.resource::<Faults>().0;

        assert!(faults.is_empty(), "{faults:?}");
    }

    fn is_open(game: &Game) -> bool {
        let panel = game
            .world
            .resource::<Known>()
            .entity(&Id::new("panel").expect("an id"))
            .expect("it is known");

        game.world.get::<Panel>(panel).expect("a panel").shown
    }

    #[test]
    fn the_sample_menu_is_gone_through_by_its_keys() {
        let mut game = with_the_sample_menu();

        assert!(!is_open(&game));

        tap(&mut game, Key::Escape);

        assert!(is_open(&game));
        assert!(game.world.resource::<Bound>().0.is_in(INTERFACE));

        for key in [Key::ArrowDown, Key::ArrowDown, Key::Enter, Key::Enter] {
            tap(&mut game, key);
        }

        let music = game
            .world
            .resource::<Volumes>()
            .of("music")
            .expect("a group");

        assert!((music - 0.8).abs() < 1e-5, "{music}");

        for key in [Key::ArrowUp, Key::Enter, Key::ArrowUp] {
            tap(&mut game, key);
        }

        assert!(!is_open(&game));
        assert!(!game.world.resource::<Bound>().0.is_in(INTERFACE));
    }

    #[test]
    fn a_button_is_chosen_where_the_pointer_presses_and_the_same_way_when_played_again() {
        let world_in = Area {
            at: [300, 100],
            size: Size {
                width: 1280,
                height: 720,
            },
        };
        let mut game = with_the_sample_menu();

        game.record();
        tap(&mut game, Key::Escape);
        game.world.resource_mut::<Pointing>().hears(
            &[Event::PointerMoved {
                to: Position { x: 940.0, y: 346.0 },
            }],
            world_in,
        );
        game.world
            .resource_mut::<Bound>()
            .0
            .hear(&Event::PointerButton {
                button: Button::Left,
                press: Press::Pressed,
            });
        game.advance(A_SIXTIETH);

        let chosen = game.world.resource::<Chosen>().clone();
        let over = game.world.resource::<Interface>().over();

        assert_eq!(chosen.0.len(), 1);
        assert_eq!(chosen.0.first().copied(), over);
        assert!(!is_open(&game));

        let mut again = with_the_sample_menu();

        for taped in game.recorded() {
            again.replay(&taped);
        }

        assert_eq!(*again.world.resource::<Chosen>(), chosen);
        assert!(!is_open(&again));
    }
}
