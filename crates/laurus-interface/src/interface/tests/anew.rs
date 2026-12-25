use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
    time::Duration,
};

use bevy_ecs::{
    bundle::Bundle, component::Component, entity::Entity, hierarchy::ChildOf, resource::Resource,
    world::World,
};
use laurus_core::Asks;
use laurus_scene::{Id, Known, MadeFrom, Order, OutOfPlay, Spelt, Standing};

use super::ink;
use crate::{
    easing::Eased,
    emphasis::{Emphasis, Emphasised},
    interface::{Interface, Seen, Stroke, Taken, Toward, Way},
    laid::Rect,
    parts::{
        Alternative, Aside, Bar, Button, Choice, Drags, Eyepiece, Field, Followed, Label, Panel,
        Picture, Scrolls, Slider, Style, TakesIn, Tick, Wears, Words,
    },
    speech::{
        Speech, Tongue, Vocabulary,
        given::Given,
        keys::{Around, Keys, Shows},
    },
    worn::Sees,
};

const IN_ENGLISH: &str = r#"
laurus = "words"
version = 1
door = "<c warn>Press</c> {open}, <b>{who}</b>"
gold = { one = "{coins} coin", other = "{coins} coins" }
"#;
const IN_ARABIC: &str = r#"
laurus = "words"
version = 1
door = "اضغط {open}، {who}"
gold = { one = "عملة", other = "{coins} عملة" }
"#;
const FEW_ARABIC: &[u8] = include_bytes!("../../speech/fonts/few-arabic.ttf");

const MOST_ENTITIES: usize = 110;
const BEGUN_WITH: usize = 15;
const STEPS: usize = 300;
const RUNS: u64 = 8;
const STYLES: [&str; 3] = ["plain", "bright", "parted"];
const WAYS: [Way; 4] = [Way::Left, Way::Right, Way::Up, Way::Down];

struct Chance(u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Reached {
    AHint,
    AnOpenedAside,
    Carrying,
    Typing,
    Pages,
    Mirrored,
    KeptToItself,
    Scrolled,
    RowsThatTurn,
    Faded,
    HeldAtTheEdge,
    Unworn,
    NothingShown,
    LaidNothingOut,
}

#[derive(Resource)]
struct HandHeld(u64);

impl Reached {
    const ALL: [Self; 14] = [
        Self::AHint,
        Self::AnOpenedAside,
        Self::Carrying,
        Self::Typing,
        Self::Pages,
        Self::Mirrored,
        Self::KeptToItself,
        Self::Scrolled,
        Self::RowsThatTurn,
        Self::Faded,
        Self::HeldAtTheEdge,
        Self::Unworn,
        Self::NothingShown,
        Self::LaidNothingOut,
    ];
}

struct Side {
    world: World,
    interface: Interface,
    all: Vec<Entity>,
    named: u64,
    size: [u32; 2],
    eye_at: f64,
    speech: Speech,
}

impl Chance {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);

        let mixed = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);

        mixed ^ (mixed >> 31)
    }

    fn below(&mut self, most: usize) -> usize {
        (self.next() % most as u64) as usize
    }

    fn once_in(&mut self, times: usize) -> bool {
        self.below(times) == 0
    }

    fn of<T: Clone>(&mut self, among: &[T]) -> T {
        among[self.below(among.len())].clone()
    }

    fn named(&mut self, among: &[&str]) -> String {
        self.of(among).to_owned()
    }

    fn up_to(&mut self, most: f32) -> f32 {
        self.below(1000) as f32 / 1000.0 * most
    }

    fn may_be(&mut self, most: f32) -> Option<f32> {
        self.once_in(3).then(|| self.up_to(most))
    }

    fn at(&mut self) -> [f32; 2] {
        [self.up_to(1400.0), self.up_to(900.0)]
    }

    fn eased(&mut self) -> Eased {
        Eased {
            opacity: self.of(&[0.0, 0.5, 1.0]),
            offset: [self.up_to(50.0), self.up_to(50.0)],
            grows: self.of(&[0.5, 1.0, 1.3]),
        }
    }

    fn panel(&mut self) -> Panel {
        Panel {
            shown: !self.once_in(8),
            keeps_to_itself: self.once_in(80),
            rank: self.below(4) as i32,
            stands: self.named(&["middle", "top-left", "bottom"]),
            holds: self.named(&["down", "down", "across", "over", "wraps", "grid"]),
            columns: 1 + self.below(3) as i32,
            gathers: self.named(&["stretched", "start", "middle", "end"]),
            wide: self.may_be(600.0),
            high: self.may_be(400.0),
            share: self.once_in(6).then(|| self.up_to(1.0)),
            fills: self.once_in(4),
            gap: self.up_to(10.0),
            within: self.up_to(10.0),
            apart: self.up_to(5.0),
            rows_stand: self.named(&["start", "middle", "end"]),
            within_across: self.may_be(10.0),
            apart_across: self.may_be(10.0),
            opacity: self.up_to(1.0),
            mirrors: !self.once_in(5),
            called: self.named(&["", "", "called", "press {open}"]),
            called_key: self.named(&["", "", "", "gold"]),
            speaks_up: self.once_in(10),
            round: self.of(&[0.0, 6.0, 40.0]),
            edge: self.of(&[0.0, 0.0, 0.5, 3.0]),
            edge_colour: self.of(&[[0.6; 3], [1.0, 0.0, 0.0]]),
            edge_opacity: self.of(&[0.0, 0.5, 1.0]),
            shadow: self.of(&[0.0, 0.0, 4.0, 20.0]),
            shadow_across: self.of(&[0.0, -8.0, 12.0]),
            shadow_down: self.of(&[0.0, 6.0]),
            shadow_colour: self.of(&[[0.0; 3], [0.0, 1.0, 0.0]]),
            shadow_opacity: self.of(&[0.0, 0.5, 1.0]),
            ..Panel::default()
        }
    }

    fn changes_one_thing_of(&mut self, panel: &mut Panel) {
        let other = self.panel();

        match self.below(18) {
            0 => panel.shown = !panel.shown,
            1 => panel.rank = other.rank,
            2 => panel.stands = other.stands,
            3 | 4 => panel.holds = other.holds,
            5 | 6 => panel.gathers = other.gathers,
            7 => panel.wide = other.wide,
            8 => panel.high = other.high,
            9 => panel.fills = !panel.fills,
            10 => panel.apart = other.apart,
            11 => panel.edge = other.edge,
            12 => panel.edge_colour = other.edge_colour,
            13 => panel.edge_opacity = other.edge_opacity,
            14 => panel.shadow = other.shadow,

            15 => {
                (panel.shadow_across, panel.shadow_down) = (other.shadow_across, other.shadow_down)
            }

            16 => {
                (panel.shadow_colour, panel.shadow_opacity) =
                    (other.shadow_colour, other.shadow_opacity)
            }

            _ => panel.opacity = other.opacity,
        }
    }

    fn words(&mut self) -> Words {
        Words {
            says: self.named(&[
                "",
                "one",
                "several words that may turn over where there is no room",
                "press {open} now",
                "a\nb",
                "a <b>heavy</b> and <c warn>red</c> one",
                "<u><i>under <c nowhere>it</c></u> <<",
            ]),
            marked: self.once_in(2),
            colours: self.named(&["", "warn = [1, 0, 0]", "warn = [0, 1, 0]", "warn = 3"]),
            size: self.of(&[16.0, 24.0, 40.0]),
            wraps: !self.once_in(3),
            stands: self.named(&["left", "middle", "right"]),
            key: self.named(&["", "", "door", "gold", "missing"]),
            given: self.named(&["", "coins = 3\nwho = \"you\"", "coins = 1"]),
            ..Words::default()
        }
    }

    fn style(&mut self) -> Style {
        Style {
            rests_on: self.named(&["", "", "plain", "bright", "nowhere"]),
            otherwise: self.named(&["", "parted"]),
        }
    }
}

fn shows(world: &World, action: &str) -> Option<Vec<Shows>> {
    let HandHeld(hand) = world.get_resource::<HandHeld>()?;

    (action == "open").then(|| {
        vec![Shows {
            letters: ["E", "Left Shift", "A"][*hand as usize % 3].to_owned(),
            around: Around::Cap,
            called: "that key".to_owned(),
        }]
    })
}

fn speech() -> Speech {
    let tongue = |language, text| Tongue {
        language,
        of_the_game: vec![Arc::new(Vocabulary::read(text).expect("words"))],
        of_the_engine: None,
    };

    Speech::of(
        vec![tongue("en", IN_ENGLISH), tongue("ar", IN_ARABIC)],
        None,
        [("arabic".to_owned(), "arabic.ttf".to_owned())].into(),
    )
}

fn seen(eye_at: f64, at: [f64; 3]) -> Option<Seen> {
    let across = at[0] - eye_at;

    (across.abs() < 12.0).then(|| Seen {
        at: (across.abs() < 9.0).then_some([(across * 60.0 + 600.0) as f32, 300.0]),
        toward: [across.signum() as f32, 0.0],
        metres_ahead: (10.0 + across) as f32,
        metres_away: (10.0 + across.abs()) as f32,
    })
}

impl Side {
    fn new(speech: Speech, begins: bool) -> Self {
        let mut world = World::new();

        world.init_resource::<Known>();
        world.insert_resource(speech.clone());
        world.insert_resource(Keys(shows));
        world.insert_resource(HandHeld(0));

        for style in STYLES {
            world.spawn((Id::new(style).expect("an id"), Style::default()));
        }

        let mut side = Self {
            world,
            interface: Interface::default(),
            all: Vec::new(),
            named: 0,
            size: [1280, 720],
            eye_at: 0.0,
            speech,
        };

        if begins {
            side.begins();
        }

        side
    }

    fn one(&self, chance: &mut Chance) -> Option<Entity> {
        (!self.all.is_empty()).then(|| chance.of(&self.all))
    }

    fn may_hang_from(&self, of: Entity, above: Entity) -> bool {
        let mut next = Some(above);

        while let Some(one) = next {
            if one == of {
                return false;
            }

            next = self.world.get::<ChildOf>(one).map(ChildOf::parent);
        }

        true
    }

    fn puts_or_takes<T: Component>(&mut self, chance: &mut Chance, of: Entity, part: T) {
        if chance.once_in(3) {
            self.world.entity_mut(of).remove::<T>();
        } else {
            self.world.entity_mut(of).insert(part);
        }
    }

    fn an_id(&mut self) -> Id {
        self.named += 1;

        Id::new(&format!("one-{}", self.named)).expect("an id")
    }

    fn some_id(&self, chance: &mut Chance) -> String {
        self.one(chance)
            .and_then(|of| self.world.get::<Id>(of))
            .map_or_else(String::new, |id| id.as_str().to_owned())
    }

    fn stands(&mut self, above: Option<Entity>, parts: impl Bundle) -> Entity {
        let id = self.an_id();
        let mut one = self.world.spawn((id, parts));

        if let Some(above) = above {
            one.insert(ChildOf(above));
        }

        let one = one.id();

        self.all.push(one);

        one
    }

    fn stands_a_copy(&mut self, menu: Entity) {
        let id = |text: &str| Id::new(text).expect("an id");
        let says_one = || Words {
            says: "one".to_owned(),
            ..Words::default()
        };

        let copy = self
            .world
            .spawn((
                id("copy"),
                MadeFrom("one.prefab".to_owned()),
                Panel::default(),
                ChildOf(menu),
            ))
            .id();
        let wearing = self
            .world
            .spawn((
                id("copy/wearing"),
                Panel::default(),
                says_one(),
                Wears {
                    style: "nowhere".to_owned(),
                },
                ChildOf(copy),
            ))
            .id();
        let choice = self
            .world
            .spawn((
                id("copy/choice"),
                Panel::default(),
                Choice::default(),
                ChildOf(copy),
            ))
            .id();
        let option = self
            .world
            .spawn((
                id("copy/option"),
                Panel::default(),
                Button::default(),
                Alternative {
                    opens: "page".to_owned(),
                    ..Alternative::default()
                },
                ChildOf(choice),
            ))
            .id();
        let page = self
            .world
            .spawn((id("page"), Panel::default(), says_one(), ChildOf(menu)))
            .id();

        self.all.extend([copy, wearing, choice, option, page]);
    }

    fn begins(&mut self) {
        let words = |says: &str| Words {
            says: says.to_owned(),
            ..Words::default()
        };
        let option = |means: &str, opens: String| Alternative {
            means: means.to_owned(),
            opens,
            ..Alternative::default()
        };

        let menu = self.stands(None, Panel::default());
        let list = Panel {
            high: Some(200.0),
            ..Panel::default()
        };

        let list = self.stands(Some(menu), (list, Scrolls::default()));

        let turning = self.stands(
            Some(menu),
            Panel {
                holds: "wraps".to_owned(),
                ..Panel::default()
            },
        );

        for _ in 0..4 {
            self.stands(
                Some(turning),
                (Panel::default(), words("a few words that turn")),
            );
        }

        for row in 0..12 {
            self.stands(
                Some(list),
                (
                    Panel::default(),
                    words(&format!("row {row}")),
                    Button::default(),
                ),
            );
        }

        let chosen = Choice {
            chosen: "a".to_owned(),
            ..Choice::default()
        };
        let choice = self.stands(
            Some(menu),
            (Panel::default(), words(""), Button::default(), chosen),
        );
        let opened = self.stands(Some(choice), (Panel::default(), Aside::default()));

        for means in ["a", "b", "c"] {
            let option = self.stands(
                Some(opened),
                (
                    Panel::default(),
                    Button::default(),
                    option(means, String::new()),
                ),
            );

            self.stands(Some(option), (Panel::default(), words(means)));
        }

        let tabs = self.stands(Some(menu), (Panel::default(), Choice::default()));

        for means in ["a", "b"] {
            let page = self.stands(Some(menu), (Panel::default(), words(means)));
            let page = self.world.get::<Id>(page).expect("an id").to_string();

            self.stands(
                Some(tabs),
                (
                    Panel::default(),
                    words(means),
                    Button::default(),
                    option(means, page),
                ),
            );
        }

        self.stands_a_copy(menu);

        for _ in 0..2 {
            self.stands(
                Some(menu),
                (
                    Panel::default(),
                    words("typed"),
                    Button::default(),
                    Field::default(),
                ),
            );
            self.stands(
                Some(menu),
                (
                    Panel::default(),
                    words("carried"),
                    Button::default(),
                    Drags::default(),
                    TakesIn::default(),
                ),
            );
        }
    }

    fn comes(&mut self, chance: &mut Chance) {
        if self.all.len() >= MOST_ENTITIES {
            return;
        }

        let above = self.one(chance).filter(|_| !chance.once_in(8));
        let mut one = self.world.spawn_empty();

        if !chance.once_in(10) {
            one.insert(chance.panel());
        }

        if let Some(above) = above {
            one.insert(ChildOf(above));
        }

        let one = one.id();

        self.all.push(one);

        if !chance.once_in(6) {
            let id = self.an_id();

            self.world.entity_mut(one).insert(id);
        }

        for _ in 0..3 {
            self.is_dressed(chance, one);
        }
    }

    fn goes(&mut self, of: Entity) {
        self.world.entity_mut(of).despawn();
        self.all.retain(|one| self.world.get_entity(*one).is_ok());
    }

    fn is_dressed(&mut self, chance: &mut Chance, of: Entity) {
        match chance.below(24) {
            0..=3 => {
                let words = chance.words();

                self.puts_or_takes(chance, of, words);
            }

            4..=7 => {
                let button = Button {
                    is_on: !chance.once_in(5),
                    ..Button::default()
                };

                self.puts_or_takes(chance, of, button);
            }

            8 => {
                let scrolls = Scrolls {
                    at: chance.up_to(200.0),
                    ..Scrolls::default()
                };

                self.puts_or_takes(chance, of, scrolls);
            }

            9 => {
                let picture = Picture {
                    file: chance.named(&["one.png", "other.png", ""]),
                    share: chance.up_to(1.0),
                    ..Picture::default()
                };

                self.puts_or_takes(chance, of, picture);
            }

            10 => {
                let bar = Bar {
                    share: chance.up_to(1.0),
                    way: chance.named(&["across", "up", "around"]),
                    ..Bar::default()
                };

                self.puts_or_takes(chance, of, bar);
            }

            11 => {
                let eye = Eyepiece {
                    of: chance.named(&["", "somewhere"]),
                    ..Eyepiece::default()
                };

                self.puts_or_takes(chance, of, eye);
            }

            12 => {
                let tick = Tick {
                    is_ticked: chance.once_in(2),
                    size: chance.of(&[20.0, 40.0]),
                    ..Tick::default()
                };

                self.puts_or_takes(chance, of, tick);
            }

            13 => {
                let slider = Slider {
                    at: chance.up_to(1.0),
                    ..Slider::default()
                };

                self.puts_or_takes(chance, of, slider);
            }

            14 => {
                let field = Field {
                    hint: chance.named(&["", "a hint", "{open}"]),
                    lines: chance.of(&[1, 3]),
                    is_secret: chance.once_in(4),
                    ..Field::default()
                };

                self.puts_or_takes(chance, of, field);
            }

            15..=16 => {
                let aside = Aside {
                    comes: chance.named(&["chosen", "pointed-at"]),
                    stands: chance.named(&["below", "above", "left", "right"]),
                    after: chance.of(&[0.0, 0.2]),
                    ..Aside::default()
                };

                self.puts_or_takes(chance, of, aside);
            }

            17 => {
                let choice = Choice {
                    chosen: chance.named(&["", "a", "b"]),
                    ..Choice::default()
                };

                self.puts_or_takes(chance, of, choice);
            }

            18..=19 => {
                let opens = if chance.once_in(2) {
                    self.some_id(chance)
                } else {
                    String::new()
                };
                let option = Alternative {
                    means: chance.named(&["a", "b", "c"]),
                    opens,
                    ..Alternative::default()
                };

                self.puts_or_takes(chance, of, option);
            }

            20 => {
                let drags = Drags {
                    kind: chance.named(&["", "gem"]),
                    ..Drags::default()
                };

                self.puts_or_takes(chance, of, drags);
            }

            21 => {
                let takes = TakesIn {
                    kinds: chance.named(&["", "gem"]),
                    ..TakesIn::default()
                };

                self.puts_or_takes(chance, of, takes);
            }

            22 => {
                let label = Label {
                    reaches: chance.may_be(20.0),
                    shrinks_from: chance.may_be(12.0),
                    stays_on_screen: chance.once_in(2),
                    must_be_seen: chance.once_in(2),
                    ..Label::default()
                };
                let standing = Standing {
                    at: [f64::from(chance.up_to(20.0)) - 10.0, 0.0, 0.0].into(),
                    ..Standing::default()
                };

                self.puts_or_takes(chance, of, label);
                self.puts_or_takes(chance, of, standing);
            }

            _ => {
                let (says, emphasised) = Emphasised::read([(
                    "one",
                    Emphasis {
                        is_heavy: chance.once_in(2),
                        leans: true,
                        ..Emphasis::default()
                    },
                )]);

                self.world.entity_mut(of).insert((
                    Words {
                        says,
                        ..Words::default()
                    },
                    emphasised,
                ));
            }
        }
    }

    fn is_placed_otherwise(&mut self, chance: &mut Chance, of: Entity) {
        match chance.below(8) {
            0..=2 => {
                let above = self
                    .one(chance)
                    .filter(|above| !chance.once_in(6) && self.may_hang_from(of, *above));

                match above {
                    Some(above) => self.world.entity_mut(of).insert(ChildOf(above)),
                    None => self.world.entity_mut(of).remove::<ChildOf>(),
                };
            }

            3 => {
                let id = self.an_id();

                self.puts_or_takes(chance, of, id);
            }

            4 => {
                let id = Id::new(&format!("one-{}", 1 + chance.below(40))).expect("an id");

                self.puts_or_takes(chance, of, Order(id));
            }

            5 => {
                let from = MadeFrom(chance.named(&["one.prefab", "other.prefab"]));

                self.puts_or_takes(chance, of, from);
            }

            6 => {
                let since = self.world.change_tick();

                self.puts_or_takes(chance, of, OutOfPlay { since });
            }

            _ => self.goes(of),
        }
    }

    fn is_worn_otherwise(&mut self, chance: &mut Chance, of: Entity) {
        match chance.below(6) {
            4 => {
                let name = Id::new(chance.of(&["nowhere", "copy/page"])).expect("an id");

                match self.world.resource::<Known>().entity(&name) {
                    Some(there) => {
                        self.world.despawn(there);
                    }

                    None => {
                        self.world.spawn(name);
                    }
                }
            }

            0 | 1 => {
                let wears = Wears {
                    style: chance.named(&["plain", "bright", "parted", "nowhere"]),
                };

                self.puts_or_takes(chance, of, wears);
            }

            2 => self.puts_or_takes(chance, of, Spelt::default()),

            3 => {
                let name = Id::new(chance.of(&STYLES)).expect("an id");
                let known = self.world.resource::<Known>().entity(&name);

                match known {
                    Some(style) if chance.once_in(4) => {
                        self.world.entity_mut(style).despawn();
                    }

                    Some(style) => {
                        let (said, panel, words) = (chance.style(), chance.panel(), chance.words());

                        self.puts_or_takes(chance, style, panel);
                        self.puts_or_takes(chance, style, words);
                        self.world.entity_mut(style).insert(said);
                    }

                    None => {
                        self.world.spawn((name, chance.style(), chance.words()));
                    }
                }
            }

            _ => {
                let style = chance.style();

                self.puts_or_takes(chance, of, style);
            }
        }
    }

    fn is_told_otherwise(&mut self, chance: &mut Chance) {
        match chance.below(13) {
            0 => {
                let language = chance.of(&["en", "ar"]);
                let speech = self.speech.speaking(Some(language));

                self.world.insert_resource(speech);
            }

            1 => {
                let hand = chance.next();

                self.world.insert_resource(HandHeld(hand));
            }

            2 => self
                .interface
                .writes_larger(chance.of(&[1.0, 1.0, 1.5, 2.0])),
            3 => self
                .interface
                .is_seen(chance.of(&[Sees::AsItIsMade, Sees::Otherwise])),
            4 => self.size = chance.of(&[[1280, 720], [1000, 720], [1920, 1080], [720, 1280]]),
            5 => self.interface.makes_room_below(chance.of(&[0.0, 300.0])),
            6 => self.interface.backs_its_words(chance.once_in(2)),
            7 => self.eye_at = f64::from(chance.up_to(16.0)) - 8.0,

            8 => {
                let unseen: BTreeSet<Id> = self
                    .all
                    .iter()
                    .filter(|_| chance.once_in(3))
                    .filter_map(|of| self.world.get::<Id>(*of).cloned())
                    .collect();

                self.interface.knows_what_is_unseen(&unseen);
            }

            9 => {
                let eased: BTreeMap<Entity, Eased> = (0..chance.below(3))
                    .filter_map(|_| Some((self.one(chance)?, chance.eased())))
                    .collect();

                self.interface.eases(eased);
            }

            10 => {
                let followed: BTreeMap<Entity, Followed> = (0..chance.below(4))
                    .filter_map(|_| {
                        let followed = Followed {
                            share: chance.up_to(1.0),
                            says: chance.once_in(2).then(|| "followed".to_owned()),
                            given: chance
                                .once_in(2)
                                .then(|| ("coins".to_owned(), Given::Text("2".to_owned()))),
                        };

                        Some((self.one(chance)?, followed))
                    })
                    .collect();

                self.interface.follows(followed);
            }

            11 => {
                let looked_at = self
                    .one(chance)
                    .filter(|_| chance.once_in(2))
                    .into_iter()
                    .collect();

                self.interface.looks_into(looked_at);
            }

            _ => match chance.below(4) {
                0 => {
                    self.interface.give_font("arabic.ttf", FEW_ARABIC.to_vec());
                }

                1 => self.interface.forgets_its_pictures(),

                _ => {
                    let side = 16 + chance.below(200) as u32;

                    self.interface
                        .give_picture(&chance.named(&["one.png", "other.png"]), [side, 64]);
                }
            },
        }
    }

    fn is_handled(&mut self, chance: &mut Chance) {
        let Self {
            world, interface, ..
        } = self;

        let kind = if interface.typing.is_some() && chance.once_in(2) {
            14
        } else {
            chance.below(16)
        };

        match kind {
            0 | 1 => {
                interface.points_at(Some(chance.at()));
            }

            2 | 3 => {
                interface.moves(world, chance.of(&WAYS));
            }

            4 | 5 => {
                let buttons: Vec<Entity> = interface.buttons.iter().map(|one| one.of).collect();

                if !buttons.is_empty() {
                    interface.stands_on(Some(chance.of(&buttons)));
                }

                interface.chooses(world);
            }

            6 => {
                interface.presses(world, chance.at(), chance.once_in(2));
            }

            7 => {
                interface.drags(world, chance.at());
            }

            8 => {
                interface.lets_go(world);
            }

            9 => {
                let over = interface.over();
                let at = over
                    .and_then(|over| interface.is_laid_in(over))
                    .map_or_else(|| chance.at(), |rect: Rect| rect.middle());

                interface.scrolls(world, at, chance.up_to(200.0) - 100.0);
            }

            10 => interface.goes_back(),
            11 => interface.picks_up_what_is_over(world),
            12 => interface.time_passes(Duration::from_millis(300)),

            13 => {
                interface.turns_the_page(world, chance.once_in(2));
            }

            14 => {
                let stroke = match chance.below(6) {
                    0 => Stroke::Letter('w'),
                    1 => Stroke::Writes("written words".to_owned()),
                    2 => Stroke::Composes {
                        says: chance.named(&["", "composed"]),
                        caret: Some([2, 2]),
                    },
                    3 => Stroke::Goes {
                        toward: chance.of(&[Toward::Left, Toward::Up, Toward::Last]),
                        chooses: chance.once_in(2),
                    },
                    4 => Stroke::Takes(Taken::Back),
                    _ => Stroke::Done,
                };

                interface.types(world, stroke);
            }

            _ => {
                if let Some(of) = interface.over() {
                    interface.is_asked(world, of, &Asks::ChoosesIt);
                }
            }
        }
    }

    fn changes(&mut self, mut chance: Chance) {
        match chance.below(20) {
            0 => {}
            1 | 2 => self.comes(&mut chance),
            3..=6 => self.is_handled(&mut chance),
            7 | 8 => self.is_told_otherwise(&mut chance),

            kind => {
                let Some(of) = self.one(&mut chance) else {
                    return;
                };

                match kind {
                    9..=13 => self.is_dressed(&mut chance, of),
                    14 | 15 => self.is_placed_otherwise(&mut chance, of),
                    16 => self.is_worn_otherwise(&mut chance, of),

                    17 => {
                        if let Some(mut scrolls) = self.world.get_mut::<Scrolls>(of) {
                            scrolls.at = chance.up_to(300.0);
                        }
                    }

                    18 => {
                        if let Some(mut panel) = self.world.get_mut::<Panel>(of) {
                            chance.changes_one_thing_of(&mut panel);
                        }
                    }

                    _ => {
                        let panel = chance.panel();

                        self.puts_or_takes(&mut chance, of, panel);
                    }
                }
            }
        }
    }

    fn is_laid_out(&mut self) {
        let eye_at = self.eye_at;

        self.interface
            .lays_out(&mut self.world, self.size, &|at| seen(eye_at, at));
    }
}

fn reached(side: &Side) -> impl Iterator<Item = Reached> {
    let interface = &side.interface;
    let laid = &interface.laid;

    [
        (
            laid.raised.iter().any(|raised| raised.is_a_hint),
            Reached::AHint,
        ),
        (
            laid.raised.iter().any(|raised| !raised.is_a_hint),
            Reached::AnOpenedAside,
        ),
        (interface.carried.is_some(), Reached::Carrying),
        (interface.typing.is_some(), Reached::Typing),
        (
            laid.offered.values().any(|one| one.turns_pages()),
            Reached::Pages,
        ),
        (laid.mirrors.contains(&true), Reached::Mirrored),
        (laid.holder().is_some(), Reached::KeptToItself),
        (
            laid.scrolled.values().any(|one| one.at > 0.0),
            Reached::Scrolled,
        ),
        (
            laid.rows.iter().any(|row| *row > Some(0)),
            Reached::RowsThatTurn,
        ),
        (laid.faded.iter().any(|faded| *faded < 1.0), Reached::Faded),
        (
            laid.tops.iter().any(|top| top.held_toward.is_some()),
            Reached::HeldAtTheEdge,
        ),
        (interface.unworn.has_any(), Reached::Unworn),
        (laid.order.is_empty(), Reached::NothingShown),
    ]
    .into_iter()
    .filter_map(|(is_reached, what)| is_reached.then_some(what))
}

fn say_the_same(kept: &mut Side, anew: &mut Side, when: &str) {
    let [one, other] = [&kept.interface, &anew.interface];

    assert_eq!(
        one.laid.order.is_empty(),
        other.laid.order.is_empty(),
        "anything, {when}"
    );

    if !one.laid.order.is_empty() {
        assert_eq!(one.laid.rects, other.laid.rects, "places, {when}");
        assert_eq!(one.laid.scrolled, other.laid.scrolled, "scrolled, {when}");
        assert_eq!(one.laid.rows, other.laid.rows, "rows, {when}");
        assert_eq!(one.laid.tops, other.laid.tops, "tops, {when}");
        assert_eq!(one.laid.faded, other.laid.faded, "faded, {when}");
        assert_eq!(one.laid.mirrors, other.laid.mirrors, "mirrors, {when}");
    }

    assert_eq!(one.laid.shown, other.laid.shown, "shown, {when}");
    assert_eq!(one.laid.raised, other.laid.raised, "raised, {when}");
    assert_eq!(one.laid.keeping, other.laid.keeping, "keeping, {when}");
    assert_eq!(one.buttons, other.buttons, "buttons, {when}");
    assert_eq!(one.lists, other.lists, "lists, {when}");
    assert_eq!(one.over(), other.over(), "over, {when}");
    assert_eq!(one.opened, other.opened, "opened, {when}");
    assert_eq!(one.carries(), other.carries(), "carried, {when}");
    assert_eq!(one.typed_in(), other.typed_in(), "typed in, {when}");
    assert_eq!(one.writes_at, other.writes_at, "caret, {when}");
    assert_eq!(one.eyes(), other.eyes(), "eyes, {when}");
    assert_eq!(one.sights(), other.sights(), "sights, {when}");
    assert_eq!(
        one.reads(&kept.world, String::new()),
        other.reads(&anew.world, String::new()),
        "read, {when}"
    );

    for side in [&mut *kept, &mut *anew] {
        side.interface.draws(&ink);
    }

    let [one, other] = [&mut kept.interface, &mut anew.interface];

    assert_eq!(one.drawn(), other.drawn(), "drawn, {when}");
    assert_eq!(
        one.take_what_is_newly_unworn(),
        other.take_what_is_newly_unworn(),
        "unworn, {when}"
    );
    assert_eq!(
        one.take_what_is_newly_amiss(),
        other.take_what_is_newly_amiss(),
        "amiss, {when}"
    );
    assert_eq!(
        BTreeSet::from_iter(one.take_what_is_newly_unsaid()),
        BTreeSet::from_iter(other.take_what_is_newly_unsaid()),
        "unsaid, {when}"
    );
    assert_eq!(
        one.pictures_lacking(),
        other.pictures_lacking(),
        "pictures, {when}"
    );
    assert_eq!(one.unworn, other.unworn, "said to be unworn, {when}");
}

fn goes_the_same_kept_as_anew(seed: u64, steps: usize) -> BTreeMap<Reached, usize> {
    let mut times: BTreeMap<Reached, usize> = BTreeMap::new();
    let mut chance = Chance(seed);
    let speech = speech();
    let begins = seed.is_multiple_of(2);
    let [mut kept, mut anew] = [speech.clone(), speech].map(|speech| Side::new(speech, begins));

    for step in 0..steps + BEGUN_WITH {
        for _ in 0..=chance.below(3) {
            let change = chance.next();

            for side in [&mut kept, &mut anew] {
                if step < BEGUN_WITH {
                    side.comes(&mut Chance(change));
                } else {
                    side.changes(Chance(change));
                }
            }
        }

        let when = format!("seed {seed}, step {step}");

        for _ in 0..=chance.below(2) {
            let layings = kept.interface.laid.layings();

            kept.is_laid_out();

            if layings == kept.interface.laid.layings() {
                *times.entry(Reached::LaidNothingOut).or_default() += 1;
            }

            anew.interface.forgets_what_it_kept();
            anew.is_laid_out();
        }

        say_the_same(&mut kept, &mut anew, &when);

        for what in reached(&kept) {
            *times.entry(what).or_default() += 1;
        }
    }

    times
}

#[test]
fn what_is_kept_is_bit_for_bit_what_laying_all_out_anew_gives() {
    let mut times: BTreeMap<Reached, usize> = BTreeMap::new();

    for seed in 0..RUNS {
        for (what, often) in goes_the_same_kept_as_anew(seed, STEPS) {
            *times.entry(what).or_default() += often;
        }
    }

    assert_eq!(
        times.keys().copied().collect::<Vec<_>>(),
        Reached::ALL,
        "{times:?}"
    );
}

#[test]
#[ignore = "it goes on for as many seeds as SEEDS says"]
fn what_is_kept_is_what_laying_all_out_anew_gives_over_many_more_runs() {
    let seeds = std::env::var("SEEDS")
        .ok()
        .and_then(|seeds| seeds.parse().ok())
        .unwrap_or(200);

    for seed in 100..100 + seeds {
        goes_the_same_kept_as_anew(seed, STEPS);
    }
}
