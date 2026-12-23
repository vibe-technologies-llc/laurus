mod hands;
mod mirrored;
mod moved;
mod read;

use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    iter, mem,
    sync::Arc,
    time::Duration,
};

use bevy_ecs::{
    entity::Entity,
    hierarchy::ChildOf,
    query::{Or, With, Without},
    resource::Resource,
    world::{EntityRef, World},
};
use laurus_scene::{DEEPEST, Id, MadeFrom, Order, Part, Parts, Standing};

pub use self::{
    hands::{Stroke, Taken, Toward},
    read::read_as,
};
use self::{
    mirrored::{Mirrored, those_that_mirror},
    moved::Moved,
};
use crate::{
    drawn::{Drawn, Source},
    easing::Eased,
    emphasis::{Emphasised, UNEMPHASISED},
    faces::{Faces, Inked, Line, Shaped, Unwritten},
    filled::{Fill, Filled, Ring},
    laid::{Aim, Block, Gathers, Grows, Holds, Laying, Letters, Rect, Scrolled, Shape},
    parts::{
        ACROSS, Bar, Button, END, Eyepiece, Field, Followed, Label, MIDDLE, OVER, Panel, Picture,
        START, STRETCHED, Scrolls, Slider, Style, Tick, Words, shares_of,
    },
    pictures::{Cut, Lacking, PictureId, Pictures, all_of_it, cut, size_in, size_of_an_eye},
    sheet::{Form, Full, Sheet},
    speech::{
        Lack, Speech, Unsaid,
        given::{Values, values_read},
        keys::{Keys, KeysOf, Named, named_within},
    },
    typed::{Caret, Composed, Line as LineOfAField, Written},
    worn::{SaidUnworn, Sees, Unworn, Worn},
};

const AROUND_BACKED_WORDS: f32 = 6.0;
const OPACITY_OF_A_BACKING: f32 = 0.66;
const OPACITY_OF_A_CAP: f32 = 0.22;
const ENOUGH_OF_A_GROUND: f32 = 0.6;
const MIDDLE_OF_THE_LIGHT: f32 = 0.18;
pub const UNITS_DOWN_THE_SCREEN: f32 = 1080.0;
const MOST_BLOCKS: usize = 1 << 14;
const MOST_STARTS_OVER: usize = 4;
const FADES_OVER: f32 = 0.2;
const BESIDE_A_TICK: f32 = 12.0;
const WITHIN_A_TICK: f32 = 0.22;
const ROUND_OF_A_TICK: f32 = 0.2;
const A_PLAIN_SLIDER: [f32; 2] = [200.0, 28.0];
const KNOB_TO_THICKNESS: f32 = 2.4;
const A_PLAIN_FIELD: f32 = 240.0;
const A_PLAIN_BAR: f32 = 200.0;
const A_PLAIN_RING: f32 = 64.0;
const WIDTH_OF_A_CARET: f32 = 2.0;
const THICKNESS_OF_AN_UNDERLINE: f32 = 1.5;
const BELOW_THE_LETTERS: f32 = 0.58;
const HEIGHT_OF_WHAT_IS_CHOSEN: f32 = 1.2;
const WIDTH_OF_A_BAR: f32 = 6.0;
const WIDER_WHERE_IT_IS_GONE_THROUGH: f32 = 2.0;
const SIZES_AN_OCTAVE: f32 = 24.0;
const ROOM_FOR_ONE_LINE: f32 = 1e6;
const MOST_TIMES_LARGER: f32 = 4.0;
const AIR_AROUND_WORDS: f32 = 32.0;
const ABOVE_WHAT_TAKES_ROOM: f32 = 16.0;

pub type Ink<'a> = &'a dyn Fn([f32; 3], f32) -> [f32; 4];

fn shining(colour: [f32; 3], shines: f32) -> [f32; 3] {
    colour.map(|part| part * shines)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Left,
    Right,
    Up,
    Down,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seen {
    pub at: Option<[f32; 2]>,
    pub toward: [f32; 2],
    pub metres_ahead: f32,
    pub metres_away: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sight {
    pub of: Entity,
    pub rect: Rect,
    pub ahead: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lying {
    pub of: Entity,
    pub ahead: Option<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WritesAt {
    pub caret: Rect,
    pub is_secret: bool,
}

pub type Eye<'a> = &'a dyn Fn([f64; 3]) -> Option<Seen>;

#[derive(Default, Resource)]
pub struct Interface {
    pen: Option<Box<Pen>>,
    pictures: Pictures,
    laid: Laid,
    drawn: Drawn,
    buttons: Vec<Reachable>,
    lists: Vec<Reachable>,
    over: Option<Entity>,
    typing: Option<Typing>,
    dragging: Option<Entity>,
    pressed: Option<Pressed>,
    writes_at: Option<WritesAt>,
    breaks_off: bool,
    copied: Option<String>,
    unseen: BTreeSet<Id>,
    followed: BTreeMap<Entity, Followed>,
    eased: BTreeMap<Entity, Eased>,
    unworn: SaidUnworn,
    unsaid: BTreeSet<Unsaid>,
    newly_unsaid: Vec<Unsaid>,
    has_its_values: bool,
    larger: TimesLarger,
    room_taken_below: f32,
    backs_its_words: bool,
    sees: Sees,
}

#[derive(Clone, Copy, Debug)]
struct Reachable {
    of: Entity,
    block: usize,
    top: usize,
    rect: Rect,
    cut: Option<Rect>,
    list: Option<usize>,
}

#[derive(Clone, Debug)]
struct Typing {
    of: Entity,
    caret: Caret,
    before: String,
    composed: Option<Composed>,
    slid: f32,
    offered: Option<String>,
}

#[derive(Clone, Copy, Debug)]
struct Pressed {
    of: Entity,
    at: [f32; 2],
    since: Duration,
    times: u32,
    has_moved: bool,
    grips: [usize; 2],
}

#[derive(Default)]
struct Pen {
    faces: Faces,
    sheet: Sheet,
}

#[derive(Default)]
struct Laid {
    scales: Vec<Scale>,
    shown: Vec<Shown>,
    tops: Vec<Stands>,
    rects: Vec<Rect>,
    order: Vec<Ordered>,
    scrolled: BTreeMap<usize, Scrolled>,
    within: Vec<Within>,
    faded: Vec<f32>,
    mirrors: Vec<bool>,
    backs_its_words: bool,
    screen: [f32; 2],
}

#[derive(Clone, Copy, Default)]
struct Within {
    cut: Option<Rect>,
    list: Option<usize>,
    above: Option<usize>,
}

#[derive(Clone, Copy)]
struct Ordered {
    block: usize,
    top: usize,
    closes: bool,
}

#[derive(Clone, Copy)]
struct Stands {
    ahead: Option<f32>,
    opacity: f32,
    share_of_its_size: f32,
    must_be_seen: bool,
    held_toward: Option<[f32; 2]>,
}

enum StandsAt {
    TheScreen,
    APoint([f32; 2]),
    ItsEdge(Aim),
}

struct Top {
    block: usize,
    at: StandsAt,
    metres: f32,
    stands: Stands,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EyeLaid {
    pub shown_by: Entity,
    pub eye: Eyepiece,
    pub size: [f32; 2],
}

struct Shown {
    of: Entity,
    panel: Panel,
    words: Option<Words>,
    emphasised: Emphasised,
    aloud: Option<String>,
    button: Option<Button>,
    picture: Option<Picture>,
    eye: Option<Eyepiece>,
    bar: Option<Bar>,
    label: Option<(Label, [f64; 3])>,
    does: Does,
    scrolls: Option<Scrolls>,
    is_unseen: bool,
}

enum Does {
    Nothing,
    Tick(Tick),
    Slide(Slider),
    Type(Written),
}

struct Track {
    bar: Rect,
    lit: Rect,
    knob: Rect,
}

#[derive(Clone, Copy)]
struct Lettered<'a> {
    words: &'a Words,
    emphasised: &'a Emphasised,
}

#[derive(Clone, Copy)]
struct Scale {
    a_unit: f32,
    letters: f32,
}

#[derive(Clone, Copy, PartialEq)]
struct TimesLarger(f32);

impl Default for TimesLarger {
    fn default() -> Self {
        Self(1.0)
    }
}

impl<'a> Lettered<'a> {
    fn plainly(words: &'a Words) -> Self {
        Self {
            words,
            emphasised: &UNEMPHASISED,
        }
    }
}

impl Scale {
    fn times(self, share: f32) -> Self {
        Self {
            a_unit: self.a_unit * share,
            ..self
        }
    }

    fn pixels(&self, units: f32) -> f32 {
        units * self.a_unit
    }

    fn wide_of_a_caret(&self) -> f32 {
        self.pixels(WIDTH_OF_A_CARET).max(1.0)
    }

    const fn as_authored(self) -> Self {
        Self {
            letters: 1.0,
            ..self
        }
    }

    fn letters(&self, words: &Words) -> f32 {
        self.pixels(words.size) * self.letters
    }

    fn shape(&self, shown: &Shown) -> Shape {
        let panel = &shown.panel;

        Shape {
            holds: match panel.holds.as_str() {
                ACROSS => Holds::Across,
                OVER => Holds::Over,
                _ => Holds::Down,
            },
            gathers: match panel.gathers.as_str() {
                START => Gathers::At(0.0),
                MIDDLE => Gathers::At(0.5),
                END => Gathers::At(1.0),
                STRETCHED => Gathers::Stretched,
                _ => Gathers::default(),
            },
            stands: shares_of(&panel.stands),
            wide: panel.wide.map(|wide| self.pixels(wide)),
            high: panel.high.map(|high| self.pixels(high)),
            share: panel.share,
            fills: panel.fills,
            gap: self.pixels(panel.gap),
            within: self.pixels(panel.within),
            apart: self.pixels(panel.apart),
            scrolls_to: shown
                .scrolls
                .as_ref()
                .map(|scrolls| self.pixels(scrolls.at)),
        }
    }

    fn beside_the_words(&self, does: &Does) -> f32 {
        match does {
            Does::Tick(tick) => self.pixels(tick.size + BESIDE_A_TICK),
            _ => 0.0,
        }
    }

    fn size_of_what_it_does(&self, does: &Does) -> [f32; 2] {
        match does {
            Does::Nothing => [0.0; 2],
            Does::Tick(tick) => [self.pixels(tick.size); 2],
            Does::Slide(_) => A_PLAIN_SLIDER.map(|side| self.pixels(side)),
            Does::Type(_) => [self.pixels(A_PLAIN_FIELD) * self.letters, 0.0],
        }
    }

    fn size_of_a_bar(&self, bar: &Bar) -> [f32; 2] {
        let size = match Fill::named(&bar.way) {
            Fill::Across | Fill::Back => [A_PLAIN_BAR, bar.thick],
            Fill::Down | Fill::Up => [bar.thick, A_PLAIN_BAR],
            Fill::Around => [A_PLAIN_RING; 2],
        };

        size.map(|side| self.pixels(side))
    }

    fn track(&self, slider: &Slider, inside: &Rect, mirrors: bool) -> Track {
        let thick = self.pixels(slider.thick).min(inside.size[1]);
        let across = (thick * KNOB_TO_THICKNESS)
            .min(inside.size[1])
            .min(inside.size[0]);

        let [_, middle] = inside.middle();
        let goes = inside.size[0] - across;
        let along = slider.share();

        let knob_at = inside.at[0] + goes * if mirrors { 1.0 - along } else { along };
        let middle_of_the_knob = knob_at + across / 2.0;

        let bar = Rect {
            at: [inside.at[0], middle - thick / 2.0],
            size: [inside.size[0], thick],
        };

        let lit = if mirrors {
            [middle_of_the_knob, bar.at[0] + bar.size[0]]
        } else {
            [bar.at[0], middle_of_the_knob]
        };

        Track {
            bar,
            lit: Rect {
                at: [lit[0], bar.at[1]],
                size: [lit[1] - lit[0], thick],
            },
            knob: Rect {
                at: [knob_at, middle - across / 2.0],
                size: [across; 2],
            },
        }
    }

    fn shaped(
        &self,
        faces: &mut Faces,
        Lettered { words, emphasised }: Lettered<'_>,
        room: f32,
        mirrors: bool,
    ) -> Arc<Shaped> {
        faces.shaped(&Line {
            emphasised,
            says: &words.says,
            font: &words.font,
            size: self.letters(words),
            within: words.wraps.then_some(room),
            across: shares_where(&words.stands, mirrors)[0],
        })
    }

    fn longest_word(&self, faces: &mut Faces, words: &Words) -> f32 {
        words
            .says
            .split(may_be_broken_at)
            .map(|word| {
                faces
                    .shaped(&Line {
                        emphasised: &UNEMPHASISED,
                        says: word,
                        font: &words.font,
                        size: self.letters(words),
                        within: None,
                        across: 0.0,
                    })
                    .size[0]
            })
            .fold(0.0, f32::max)
    }
}

fn may_be_broken_at(letter: char) -> bool {
    letter.is_whitespace() && !matches!(letter, '\u{a0}' | '\u{2007}' | '\u{202f}')
}

fn shares_where(stands: &str, mirrors: bool) -> [f32; 2] {
    let [across, down] = shares_of(stands);

    [if mirrors { 1.0 - across } else { across }, down]
}

type OfTheInterface = (
    Or<(
        With<Panel>,
        With<Words>,
        With<Picture>,
        With<Eyepiece>,
        With<Bar>,
    )>,
    Without<Style>,
);

const MOST_TOLD_OF: usize = 1 << 12;
const ON_THE_SCREEN: Stands = Stands {
    ahead: None,
    opacity: 1.0,
    share_of_its_size: 1.0,
    must_be_seen: false,
    held_toward: None,
};

impl Shown {
    fn room_for_words(&self, scale: Scale, inside: &Rect, mirrors: bool) -> Rect {
        let beside = scale.beside_the_words(&self.does).min(inside.size[0]);
        let before = if mirrors { beside } else { 0.0 };

        Rect {
            at: [inside.at[0] + before, inside.at[1]],
            size: [inside.size[0] - beside, inside.size[1]],
        }
    }
}

struct Knows<'a> {
    typing: Option<&'a Typing>,
    unseen: &'a BTreeSet<Id>,
    followed: &'a BTreeMap<Entity, Followed>,
    speech: &'a Speech,
    sees: Sees,
}

impl Knows<'_> {
    fn written(&self, of: Entity, field: &Field, words: Option<&Words>) -> Written {
        let composed = self
            .typing
            .filter(|typing| typing.of == of)
            .and_then(|typing| Some((typing.caret.at, typing.composed.as_ref()?)));

        Written::of(field, words, composed)
    }

    fn share(&self, of: Entity) -> Option<f32> {
        self.followed.get(&of).map(|followed| followed.share)
    }

    fn bar(&self, of: Entity, bar: Bar) -> Bar {
        Bar {
            share: self.share(of).unwrap_or(bar.share),
            ..bar
        }
    }

    fn picture(&self, of: Entity, picture: Picture) -> Picture {
        Picture {
            share: self.share(of).unwrap_or(picture.share),
            ..picture
        }
    }

    fn looked_up(
        &self,
        key: &str,
        (values, keys): (&Values, KeysOf<'_>),
        otherwise: &str,
        unsaid: &mut Vec<Unsaid>,
    ) -> (String, Named) {
        let answer = self.speech.says_naming(key, values, keys);

        unsaid.extend(answer.lacks.into_iter().map(|lacks| Unsaid {
            key: key.to_owned(),
            lacks,
        }));

        answer.says.map_or_else(
            || {
                let says = if otherwise.is_empty() { key } else { otherwise };

                as_written(says.to_owned(), keys)
            },
            |says| (says, answer.named),
        )
    }

    fn words(
        &self,
        of: Entity,
        words: Words,
        keys: KeysOf<'_>,
        unsaid: &mut Vec<Unsaid>,
    ) -> (Words, Named) {
        let followed = self.followed.get(&of);
        let writes = followed.and_then(|followed| followed.says.as_deref());
        let given = followed.and_then(|followed| followed.given.clone());

        if words.key.is_empty() {
            let says = writes.map_or_else(|| words.says.clone(), str::to_owned);
            let (says, named) = as_written(says, keys);

            return (Words { says, ..words }, named);
        }

        if given.is_none() && writes.is_some() {
            let words = Words {
                says: String::new(),
                ..words
            };

            return (words, Named::default());
        }

        let mut values = values_read(&words.given).unwrap_or_else(|| {
            unsaid.push(Unsaid {
                key: words.key.clone(),
                lacks: Lack::MakesNoSense,
            });

            Values::new()
        });

        values.extend(given);

        let (says, named) = self.looked_up(&words.key, (&values, keys), &words.says, unsaid);

        (Words { says, ..words }, named)
    }

    fn said_aloud(
        &self,
        key: &str,
        otherwise: &str,
        keys: KeysOf<'_>,
        unsaid: &mut Vec<Unsaid>,
    ) -> String {
        let (says, named) = if key.is_empty() {
            as_written(otherwise.to_owned(), keys)
        } else {
            self.looked_up(key, (&Values::new(), keys), otherwise, unsaid)
        };

        named.aloud.unwrap_or(says)
    }

    fn panel(&self, panel: Panel, keys: KeysOf<'_>, unsaid: &mut Vec<Unsaid>) -> Panel {
        Panel {
            called: self.said_aloud(&panel.called_key, &panel.called, keys, unsaid),
            ..panel
        }
    }

    fn field(&self, field: Field, keys: KeysOf<'_>, unsaid: &mut Vec<Unsaid>) -> Field {
        Field {
            hint: self.said_aloud(&field.hint_key, &field.hint, keys, unsaid),
            ..field
        }
    }
}

fn as_written(says: String, keys: KeysOf<'_>) -> (String, Named) {
    named_within(&says, keys).unwrap_or((says, Named::default()))
}

struct Gathered {
    shown: Vec<Shown>,
    blocks: Vec<Block>,
    tops: Vec<usize>,
    unworn: BTreeSet<Unworn>,
    unsaid: Vec<Unsaid>,
}

pub fn is_of_the_interface(entity: EntityRef<'_>) -> bool {
    let shows = entity.contains::<Panel>()
        || entity.contains::<Words>()
        || entity.contains::<Picture>()
        || entity.contains::<Eyepiece>()
        || entity.contains::<Bar>();

    shows && !entity.contains::<Style>()
}

pub fn are_of_the_interface(parts: &Parts) -> bool {
    let shows = [
        Panel::NAME,
        Words::NAME,
        Picture::NAME,
        Eyepiece::NAME,
        Bar::NAME,
    ]
    .into_iter()
    .any(|name| parts.contains_key(name));

    shows && !parts.contains_key(Style::NAME)
}

fn held_by(
    world: &World,
    mut above: Option<Entity>,
    places: &BTreeMap<Entity, usize>,
) -> Option<usize> {
    loop {
        let entity = above?;

        if let Some(place) = places.get(&entity) {
            return Some(*place);
        }

        above = world
            .get::<MadeFrom>(entity)
            .and_then(|_| world.get::<ChildOf>(entity))
            .map(ChildOf::parent);
    }
}

fn gathered(world: &mut World, knows: &Knows<'_>) -> Gathered {
    let mut held = world.query_filtered::<(
        Entity,
        (Option<&Id>, Option<&Order>),
        Option<&Panel>,
        Option<&Words>,
        Option<&Button>,
        (
            (Option<&Picture>, Option<&Eyepiece>),
            Option<&Bar>,
            Option<&Label>,
            Option<&Standing>,
        ),
        (
            Option<&Tick>,
            Option<&Slider>,
            Option<&Field>,
            Option<&Scrolls>,
        ),
        (Option<&ChildOf>, Option<&Emphasised>),
    ), OfTheInterface>();

    let world: &World = world;
    let told = world.get_resource::<Keys>().copied();
    let keys = |name: &str| told.and_then(|Keys(told)| told(world, name));
    let plain = Panel::default();
    let mut unworn = BTreeSet::new();
    let mut unsaid = Vec::new();

    let mut all: Vec<_> = held
        .iter(world)
        .take(MOST_BLOCKS)
        .map(
            |(
                of,
                (id, order),
                panel,
                words,
                button,
                ((picture, eye), bar, label, standing),
                (tick, slider, field, scrolls),
                (above, emphasised),
            )| {
                let (worn, lacks) = Worn::by(world, of, knows.sees);

                unworn.extend(lacks);

                let authored = words;
                let words = worn.over_any(words);
                let does = match (tick, slider, field) {
                    (Some(tick), ..) => Does::Tick(worn.over(tick)),
                    (_, Some(slider), _) => Does::Slide(worn.over(slider)),

                    (.., Some(field)) => {
                        let field = knows.field(worn.over(field), &keys, &mut unsaid);

                        Does::Type(knows.written(of, &field, words.as_ref()))
                    }

                    _ => Does::Nothing,
                };
                let (words, named) = match &does {
                    Does::Type(written) => (Some(written.words.clone()), Named::default()),
                    _ => words
                        .map(|words| knows.words(of, words, &keys, &mut unsaid))
                        .filter(|(words, _)| !words.says.is_empty())
                        .map(|(words, named)| (Some(words), named))
                        .unwrap_or_default(),
                };

                let emphasised = emphasised
                    .filter(|_| {
                        let is_as_written = |shown: &Words| {
                            authored.is_some_and(|authored| authored.says == shown.says)
                        };

                        words.as_ref().is_some_and(is_as_written)
                    })
                    .cloned()
                    .unwrap_or(named.emphasised);

                let eye = worn.over_any(eye).filter(|eye| !eye.of.is_empty());
                let picture = worn
                    .over_any(picture)
                    .or_else(|| eye.as_ref().map(|_| Picture::default()))
                    .filter(|picture| eye.is_some() || !picture.file.is_empty())
                    .map(|picture| knows.picture(of, picture));

                let shown = Shown {
                    of,
                    emphasised,
                    aloud: named.aloud,
                    panel: knows.panel(worn.over(panel.unwrap_or(&plain)), &keys, &mut unsaid),
                    words,
                    does,
                    scrolls: worn.over_any(scrolls),
                    is_unseen: id.is_some_and(|id| knows.unseen.contains(id)),
                    button: worn.over_any(button),
                    picture,
                    eye,
                    bar: worn.over_any(bar).map(|bar| knows.bar(of, bar)),
                    label: worn
                        .over_any(label)
                        .zip(standing.map(|standing| standing.at.to_array())),
                };

                (
                    id.map(|id| Order::stands_by(order, id)),
                    shown,
                    above.map(ChildOf::parent),
                )
            },
        )
        .collect();

    all.sort_by(|(stands_by, one, _), (other_stands_by, other, _)| {
        one.panel
            .rank
            .cmp(&other.panel.rank)
            .then_with(|| stands_by.cmp(other_stands_by))
            .then_with(|| one.of.cmp(&other.of))
    });

    let places: BTreeMap<Entity, usize> = all
        .iter()
        .enumerate()
        .map(|(index, (_, shown, _))| (shown.of, index))
        .collect();
    let mut children = vec![Vec::new(); all.len()];
    let mut tops = Vec::new();

    for (index, (_, _, above)) in all.iter().enumerate() {
        match held_by(world, *above, &places) {
            Some(above) => children[above].push(index),
            None => tops.push(index),
        }
    }

    let shown: Vec<Shown> = all.into_iter().map(|(_, shown, _)| shown).collect();

    for children in &mut children {
        children.retain(|child| shown[*child].panel.shown);
    }

    tops.retain(|top| shown[*top].panel.shown);

    let blocks = children
        .into_iter()
        .map(|children| Block {
            shape: Shape::default(),
            children,
        })
        .collect();

    Gathered {
        shown,
        blocks,
        tops,
        unworn,
        unsaid,
    }
}

fn in_steps(times: f32) -> f32 {
    ((times.log2() * SIZES_AN_OCTAVE).round() / SIZES_AN_OCTAVE).exp2()
}

impl Label {
    fn share_of_its_size(&self, metres_away: f32) -> f32 {
        let Some(from) = self.shrinks_from.filter(|from| metres_away > *from) else {
            return 1.0;
        };

        in_steps((from / metres_away).clamp(self.smallest.max(f32::MIN_POSITIVE), 1.0))
    }

    fn metres_to(&self, seen: &Seen) -> f32 {
        if self.stays_on_screen {
            seen.metres_away
        } else {
            seen.metres_ahead
        }
    }

    fn stands(&self, seen: &Seen) -> Option<Stands> {
        let opacity = self.reaches.map_or(1.0, |reaches| {
            ((reaches - self.metres_to(seen)) / (reaches * FADES_OVER).max(f32::MIN_POSITIVE))
                .clamp(0.0, 1.0)
        });

        (opacity > 0.0).then_some(Stands {
            ahead: self.hides.then_some(seen.metres_ahead),
            opacity,
            share_of_its_size: self.share_of_its_size(seen.metres_away),
            must_be_seen: self.must_be_seen && self.hides,
            held_toward: None,
        })
    }

    fn stands_at(&self, seen: &Seen) -> Option<StandsAt> {
        if self.stays_on_screen {
            return Some(StandsAt::ItsEdge(Aim {
                at: seen.at,
                toward: seen.toward,
            }));
        }

        seen.at.map(StandsAt::APoint)
    }
}

fn standing(shown: &[Shown], tops: &[usize], eye: Eye<'_>) -> Vec<Top> {
    let mut labels = Vec::new();
    let mut on_the_screen = Vec::new();

    for block in tops {
        let Some((label, at)) = &shown[*block].label else {
            on_the_screen.push(Top {
                block: *block,
                at: StandsAt::TheScreen,
                metres: 0.0,
                stands: ON_THE_SCREEN,
            });

            continue;
        };
        let Some(seen) = eye(*at) else {
            continue;
        };

        labels.extend(
            label
                .stands(&seen)
                .zip(label.stands_at(&seen))
                .map(|(stands, at)| Top {
                    block: *block,
                    at,
                    metres: label.metres_to(&seen),
                    stands,
                }),
        );
    }

    labels.sort_by(|one, other| other.metres.total_cmp(&one.metres));
    labels.extend(on_the_screen);

    labels
}

fn typed_in_at(
    order: &[Ordered],
    shown: &[Shown],
    tops: &[Top],
    typed_in: Option<Entity>,
) -> Option<(usize, usize)> {
    let typed_in = typed_in?;

    order
        .iter()
        .find(|ordered| !ordered.closes && shown[ordered.block].of == typed_in)
        .map(|ordered| (ordered.block, tops[ordered.top].block))
}

fn in_order(blocks: &[Block], shown: &[Shown], tops: &[Top]) -> Vec<Ordered> {
    let mut order = Vec::new();
    let mut left: Vec<(Ordered, usize)> = tops
        .iter()
        .enumerate()
        .rev()
        .map(|(index, top)| {
            let ordered = Ordered {
                block: top.block,
                top: index,
                closes: false,
            };

            (ordered, 0)
        })
        .collect();

    while let Some((ordered, depth)) = left.pop() {
        let Ordered { block, top, .. } = ordered;

        order.push(ordered);

        if depth < DEEPEST && !ordered.closes {
            if shown[block].scrolls.is_some() {
                let closes = Ordered {
                    closes: true,
                    ..ordered
                };

                left.push((closes, depth));
            }

            left.extend(blocks[block].children.iter().rev().map(|child| {
                let ordered = Ordered {
                    block: *child,
                    top,
                    closes: false,
                };

                (ordered, depth + 1)
            }));
        }
    }

    order
}

impl Interface {
    pub fn bytes(&self) -> usize {
        let drawn = size_of_val(&self.drawn.corners[..]) + size_of_val(&self.drawn.indices[..]);
        let pen = self
            .pen
            .as_ref()
            .map_or(0, |pen| pen.faces.bytes() + pen.sheet.bytes());

        drawn + pen
    }

    pub fn sheet(&self) -> Option<&Sheet> {
        self.pen.as_ref().map(|pen| &pen.sheet)
    }

    pub const fn drawn(&self) -> &Drawn {
        &self.drawn
    }

    pub fn give_font(&mut self, name: &str, bytes: Vec<u8>) -> bool {
        self.pen.get_or_insert_default().faces.give(name, bytes)
    }

    pub fn inks(&mut self, says: &str, size: f32, speech: &Speech) -> Inked {
        let faces = &mut self.pen.get_or_insert_default().faces;

        faces.follow_the_fonts_of(speech.fonts());

        faces.inked(says, size)
    }

    pub fn fonts_lacking(&mut self) -> BTreeSet<String> {
        self.pen
            .as_mut()
            .map(|pen| pen.faces.take_what_is_lacking())
            .unwrap_or_default()
    }

    pub fn pictures_lacking(&mut self) -> Vec<Lacking> {
        self.pictures.take_what_is_lacking()
    }

    pub fn picture(&self, file: &str) -> Option<PictureId> {
        self.pictures.named(file)
    }

    pub fn forgets_its_pictures(&mut self) {
        self.pictures = Pictures::default();
    }

    pub fn give_picture(&mut self, file: &str, size: [u32; 2]) {
        self.pictures.give(file, size);
    }

    pub fn takes_the_keys(&self) -> bool {
        let is_gone_through_alone = |list: &Reachable| {
            self.laid.shown[list.block]
                .scrolls
                .as_ref()
                .is_some_and(|scrolls| scrolls.takes_the_keys)
        };

        !self.buttons.is_empty() || self.lists.iter().any(is_gone_through_alone)
    }

    pub fn knows_what_is_unseen(&mut self, unseen: &BTreeSet<Id>) {
        if self.unseen != *unseen {
            self.unseen.clone_from(unseen);
        }
    }

    pub fn follows(&mut self, followed: BTreeMap<Entity, Followed>) {
        self.followed = followed;
        self.has_its_values = true;
    }

    pub fn share_followed_by(&self, of: Entity) -> Option<f32> {
        self.followed.get(&of).map(|followed| followed.share)
    }

    pub fn eases(&mut self, eased: BTreeMap<Entity, Eased>) {
        self.eased = eased;
    }

    pub fn take_what_is_newly_unworn(&mut self) -> Vec<Unworn> {
        self.unworn.take_what_is_new()
    }

    pub fn knows_what_is_unsaid(&mut self, unsaid: impl IntoIterator<Item = Unsaid>) {
        for one in unsaid {
            if !self.has_its_values && matches!(one.lacks, Lack::Ungiven { .. }) {
                continue;
            }

            if self.unsaid.len() < MOST_TOLD_OF && self.unsaid.insert(one.clone()) {
                self.newly_unsaid.push(one);
            }
        }
    }

    pub fn take_what_is_newly_unsaid(&mut self) -> Vec<Unsaid> {
        mem::take(&mut self.newly_unsaid)
    }

    pub fn take_what_no_font_writes(&mut self) -> Vec<Unwritten> {
        self.pen
            .as_mut()
            .map(|pen| pen.faces.take_what_no_font_writes())
            .unwrap_or_default()
    }

    pub const fn makes_room_below(&mut self, pixels: f32) {
        self.room_taken_below = pixels;
    }

    pub const fn backs_its_words(&mut self, backs: bool) {
        self.backs_its_words = backs;
    }

    pub const fn is_seen(&mut self, sees: Sees) {
        self.sees = sees;
    }

    pub const fn writes_larger(&mut self, times: f32) {
        self.larger = TimesLarger(times.max(1.0).min(MOST_TIMES_LARGER));
    }

    pub fn sights(&self) -> Vec<Sight> {
        self.laid
            .buttons()
            .filter_map(|button| {
                let stands = self.laid.tops[button.top];
                let rect = button.rect.cut_to(button.cut.as_ref());

                Some(Sight {
                    of: button.of,
                    rect,
                    ahead: stands.ahead.filter(|_| stands.must_be_seen)?,
                })
            })
            .collect()
    }

    pub fn lies_at(&self, at: [f32; 2]) -> Vec<Lying> {
        let there: Vec<Reachable> = self
            .laid
            .opened()
            .map(|ordered| self.laid.reached(ordered))
            .filter(|one| one.is_at(at))
            .collect();

        let mut belongs_to_what_is_seen = BTreeSet::new();

        for seen in there.iter().filter(|one| self.laid.is_seen(one.block)) {
            belongs_to_what_is_seen.extend(self.laid.itself_and_above(seen.block));
        }

        there
            .iter()
            .rev()
            .filter(|one| {
                belongs_to_what_is_seen.contains(&one.block)
                    || self
                        .laid
                        .itself_and_above(one.block)
                        .any(|above| self.laid.is_seen(above))
            })
            .map(|one| Lying {
                of: one.of,
                ahead: self.laid.tops[one.top].ahead,
            })
            .collect()
    }

    pub fn eyes(&self) -> Vec<EyeLaid> {
        self.laid
            .order
            .iter()
            .filter(|ordered| !ordered.closes)
            .filter_map(|ordered| {
                let Ordered { block, top, .. } = *ordered;
                let shown = &self.laid.shown[block];
                let eye = shown.eye.as_ref()?;

                let opacity = self.laid.tops[top].opacity
                    * self.laid.faded[block]
                    * shown.picture.as_ref()?.opacity;

                let room = self.laid.inside(block);
                let seen = room.cut_to(self.laid.within[block].cut.as_ref());
                let is_seen = opacity > 0.0 && seen.size.iter().all(|side| *side > 0.0);

                is_seen.then(|| EyeLaid {
                    shown_by: shown.of,
                    eye: eye.clone(),
                    size: room.size,
                })
            })
            .collect()
    }

    pub fn is_laid_in(&self, of: Entity) -> Option<Rect> {
        self.laid
            .opened()
            .map(|ordered| self.laid.reached(ordered))
            .find(|one| one.of == of)
            .map(|one| one.rect.cut_to(one.cut.as_ref()))
    }

    pub const fn take_what_is_copied(&mut self) -> Option<String> {
        self.copied.take()
    }

    pub fn writes_at(&mut self) -> Option<WritesAt> {
        let breaks_off = mem::take(&mut self.breaks_off);

        self.writes_at.filter(|_| !breaks_off)
    }

    pub fn typed_in(&self) -> Option<Entity> {
        self.typing.as_ref().map(|typing| typing.of)
    }

    pub const fn is_dragged(&self) -> bool {
        self.dragging.is_some()
    }

    pub const fn over(&self) -> Option<Entity> {
        self.over
    }

    fn is_there(&self, of: Entity) -> bool {
        self.reachable(of).is_some()
    }

    fn lets_go_of_what_is_gone(&mut self) {
        self.over = self.over.filter(|over| self.is_there(*over));
        self.dragging = self.dragging.filter(|dragged| self.is_there(*dragged));

        if self.typed_in().is_some_and(|of| !self.is_there(of)) {
            self.is_done_typing();
        }
    }

    pub fn lays_out(&mut self, world: &mut World, size: [u32; 2], eye: Eye<'_>) {
        let speech = world.get_resource::<Speech>().cloned().unwrap_or_default();
        let knows = Knows {
            speech: &speech,
            typing: self.typing.as_ref(),
            unseen: &self.unseen,
            followed: &self.followed,
            sees: self.sees,
        };
        let Gathered {
            shown,
            mut blocks,
            tops,
            unworn,
            unsaid,
        } = gathered(world, &knows);

        self.unworn.knows(world, &unworn);
        self.knows_what_is_unsaid(unsaid);

        let mut tops = standing(&shown, &tops, eye);

        self.buttons.clear();
        self.lists.clear();
        self.laid = Laid::default();
        self.writes_at = None;

        if tops.is_empty() {
            self.lets_go_of_what_is_gone();

            return;
        }

        let TimesLarger(letters) = self.larger;
        let whole = Scale {
            a_unit: size[1] as f32 / UNITS_DOWN_THE_SCREEN,
            letters,
        };
        let order = in_order(&blocks, &shown, &tops);
        let mirrors = those_that_mirror(speech.runs_left(), &blocks, &shown, &order);
        let mut scales = vec![whole; blocks.len()];

        for Ordered { block, top, .. } in &order {
            scales[*block] = whole.times(tops[*top].stands.share_of_its_size);
        }

        for ((block, shown), scale) in blocks.iter_mut().zip(&shown).zip(&scales) {
            block.shape = scale.shape(shown);
        }

        for ordered in &order {
            let shown = &shown[ordered.block];

            if let Some(picture) = shown.picture.as_ref().filter(|_| shown.eye.is_none()) {
                self.pictures.asks_for(&picture.file);
            }
        }

        let pictures = &self.pictures;
        let faces = &mut self.pen.get_or_insert_default().faces;

        faces.another_frame();
        faces.follow_the_fonts_of(speech.fonts());

        let is_larger = letters > 1.0;
        let room = size.map(|part| part as f32);

        let mut laying = Laying {
            blocks: &blocks,
            grows: is_larger.then_some(Grows {
                to: room,
                air: whole.pixels(AIR_AROUND_WORDS),
            }),
            grown_to: HashMap::new(),
            words: |block: usize, room: f32, letters: Letters| {
                let shown = &shown[block];
                let scale = match letters {
                    Letters::AsAuthored => scales[block].as_authored(),
                    Letters::Larger => scales[block],
                };

                let beside = scale.beside_the_words(&shown.does);
                let does = scale.size_of_what_it_does(&shown.does);

                let words = shown.words.as_ref().map_or([0.0; 2], |words| {
                    let room = (room - beside).max(0.0);
                    let lettered = Lettered {
                        words,
                        emphasised: &shown.emphasised,
                    };

                    let [wide, high] = scale.shaped(faces, lettered, room, mirrors[block]).size;
                    let least = if is_larger && words.wraps {
                        scale.longest_word(faces, words)
                    } else {
                        0.0
                    };

                    [wide.max(least) + beside, high]
                });
                let picture = shown
                    .picture
                    .as_ref()
                    .and_then(|picture| {
                        if shown.eye.is_some() {
                            return Some(size_of_an_eye(picture, scale.a_unit, room));
                        }

                        let (_, size) = pictures.of(&picture.file)?;

                        Some(size_in(picture, size, scale.a_unit, room))
                    })
                    .unwrap_or_default();
                let bar = shown
                    .bar
                    .as_ref()
                    .map_or([0.0; 2], |bar| scale.size_of_a_bar(bar));

                let words = match &shown.does {
                    Does::Type(_) => [0.0, words[1]],
                    _ => words,
                };

                [0, 1].map(|axis| {
                    words[axis]
                        .max(picture[axis])
                        .max(does[axis])
                        .max(bar[axis])
                })
            },
            rects: vec![Rect::default(); blocks.len()],
            scrolled: BTreeMap::new(),
        };

        for top in &mut tops {
            let size = size.map(|part| part as f32);

            match &top.at {
                StandsAt::TheScreen => laying.lay_over(top.block, Rect { at: [0.0; 2], size }),
                StandsAt::APoint(at) => laying.lay_at(top.block, *at, size),

                StandsAt::ItsEdge(aim) => {
                    top.stands.held_toward = laying.lay_on_screen(top.block, aim, size);

                    if top.stands.held_toward.is_some() {
                        top.stands.ahead = None;
                    }
                }
            }
        }

        let Laying {
            mut rects,
            mut scrolled,
            ..
        } = laying;

        let mut moved = Moved {
            blocks: &blocks,
            rects: &mut rects,
            scales: &mut scales,
            scrolled: &mut scrolled,
        };

        let faded = moved.eased(&shown, &order, &self.eased);

        if self.room_taken_below > 0.0
            && let Some((field, root)) = typed_in_at(&order, &shown, &tops, self.typed_in())
        {
            let clear_to =
                size[1] as f32 - self.room_taken_below - whole.pixels(ABOVE_WHAT_TAKES_ROOM);

            moved.lifts(field, root, clear_to);
        }

        Mirrored {
            blocks: &blocks,
            mirrors: &mirrors,
            rects: &mut rects,
            scrolled: &mut scrolled,
        }
        .lays(&order, &tops, room);

        self.laid = Laid {
            scales,
            within: within(&blocks, &order, &scrolled),
            rects,
            scrolled,
            shown,
            tops: tops.iter().map(|top| top.stands).collect(),
            order,
            faded,
            mirrors,
            backs_its_words: self.backs_its_words,
            screen: room,
        };
        self.buttons = self
            .laid
            .buttons()
            .filter(|button| !self.laid.is_hidden(button) && self.laid.faded[button.block] > 0.0)
            .collect();
        self.lists = self.laid.lists_without(&self.buttons);

        self.lets_go_of_what_is_gone();
        self.keeps_the_caret_in_sight();
    }

    fn keeps_the_caret_in_sight(&mut self) {
        let Some(block) = self
            .typed_in()
            .and_then(|of| self.reachable(of))
            .map(|button| button.block)
        else {
            return;
        };
        let (Some(pen), Some(typing)) = (&mut self.pen, &mut self.typing) else {
            return;
        };
        let Does::Type(written) = &self.laid.shown[block].does else {
            return;
        };

        let scale = self.laid.scales[block];
        let inside = self.laid.inside(block);
        let mirrors = self.laid.mirrors[block];

        let shaped = scale.shaped(
            &mut pen.faces,
            Lettered::plainly(&written.words),
            0.0,
            mirrors,
        );

        let caret = typing.drawn(written, &shaped).x;
        let from_the_start = if mirrors {
            written.wide(&shaped) - caret
        } else {
            caret
        };
        let wide = scale.wide_of_a_caret();
        let room = (inside.size[0] - wide).max(0.0);
        let longest = if written.is_a_hint {
            0.0
        } else {
            (shaped.size[0] - room).max(0.0)
        };

        let slid = scale
            .pixels(typing.slid)
            .max(from_the_start - room)
            .min(from_the_start)
            .clamp(0.0, longest);
        let high = scale.letters(&written.words);
        let begins = self.laid.line_begins_at(block, written.wide(&shaped), slid);

        typing.slid = slid / scale.a_unit;
        self.writes_at = Some(WritesAt {
            caret: Rect {
                at: [begins + caret, inside.middle()[1] - high / 2.0],
                size: [wide, high],
            },
            is_secret: written.is_secret,
        });
    }

    pub fn draws(&mut self, ink: Ink<'_>) {
        self.drawn.clear();

        let Some(pen) = self.pen.as_mut().filter(|_| !self.laid.order.is_empty()) else {
            return;
        };

        for _ in 0..MOST_STARTS_OVER {
            if pen
                .draws(
                    &self.laid,
                    &self.pictures,
                    (self.over, self.typing.as_ref()),
                    ink,
                    &mut self.drawn,
                )
                .is_ok()
            {
                break;
            }

            if !pen.sheet.starts_over() {
                tracing::debug!("more letters are shown than a sheet holds");

                break;
            }

            self.drawn.clear();
        }
    }
}

fn covering(cuts: &[Cut]) -> Rect {
    let from = [0, 1].map(|axis| {
        cuts.iter()
            .map(|cut| cut.rect.at[axis])
            .fold(f32::MAX, f32::min)
    });
    let to = [0, 1].map(|axis| {
        cuts.iter()
            .map(|cut| cut.rect.at[axis] + cut.rect.size[axis])
            .fold(f32::MIN, f32::max)
    });

    Rect {
        at: from,
        size: [0, 1].map(|axis| (to[axis] - from[axis]).max(0.0)),
    }
}

fn within(
    blocks: &[Block],
    order: &[Ordered],
    scrolled: &BTreeMap<usize, Scrolled>,
) -> Vec<Within> {
    let mut within = vec![Within::default(); blocks.len()];

    for Ordered { block, .. } in order.iter().filter(|ordered| !ordered.closes) {
        let own = within[*block];

        let of_children = match scrolled.get(block) {
            Some(scrolled) => Within {
                cut: Some(scrolled.inside.cut_to(own.cut.as_ref())),
                list: Some(*block),
                above: Some(*block),
            },
            None => Within {
                above: Some(*block),
                ..own
            },
        };

        for child in &blocks[*block].children {
            within[*child] = of_children;
        }
    }

    within
}

struct Drawing {
    x: f32,
    is_hidden: bool,
    lit: Vec<[f32; 2]>,
    underlined: Vec<[f32; 2]>,
}

impl Typing {
    const fn begun(of: Entity, before: String) -> Self {
        Self {
            of,
            caret: Caret::standing(before.len()),
            before,
            composed: None,
            slid: 0.0,
            offered: None,
        }
    }

    fn drawn(&self, written: &Written, shaped: &Shaped) -> Drawing {
        let line = written.line(shaped, 0.0);
        let underlined = written.underlined(shaped);

        let Some(composed) = &self.composed else {
            return Drawing {
                x: line.x_of(self.caret.at),
                is_hidden: false,
                lit: written.lit(shaped, self.caret),
                underlined,
            };
        };

        let caret = written.caret_of(shaped, composed);
        let is_hidden = caret.is_none();
        let (x, lit) = caret.unwrap_or_else(|| (line.x_of(self.caret.at), Vec::new()));

        Drawing {
            x,
            is_hidden,
            lit,
            underlined,
        }
    }
}

impl Shown {
    fn pictured(
        &self,
        pictures: &Pictures,
        scale: Scale,
        [whole, inside]: [&Rect; 2],
    ) -> Option<(Source, Vec<Cut>)> {
        if let Some(eye) = &self.eye {
            return Some((Source::Eye(self.of), vec![all_of_it(*inside, eye.flips)]));
        }

        let picture = self.picture.as_ref()?;
        let (id, size) = pictures.of(&picture.file)?;

        Some((
            Source::Picture(id),
            cut(picture, size, scale.a_unit, whole, inside),
        ))
    }
}

impl Laid {
    fn is_seen(&self, block: usize) -> bool {
        let shown = &self.shown[block];

        shown.panel.opacity > 0.0
            || shown.words.is_some()
            || shown.picture.is_some()
            || shown.bar.is_some()
            || shown.button.is_some()
            || !matches!(shown.does, Does::Nothing)
    }

    fn itself_and_above(&self, block: usize) -> impl Iterator<Item = usize> {
        iter::successors(Some(block), |below| self.within[*below].above)
    }

    fn lacks_a_ground(&self, block: usize) -> bool {
        let is_seen_through: f32 = self
            .itself_and_above(block)
            .map(|block| {
                let shown = &self.shown[block];
                let of_a_picture = shown.picture.as_ref().map_or(0.0, |one| one.opacity);

                (1.0 - shown.panel.opacity) * (1.0 - of_a_picture)
            })
            .product();

        1.0 - is_seen_through < ENOUGH_OF_A_GROUND
    }

    fn inside(&self, block: usize) -> Rect {
        self.rects[block].within(self.scales[block].pixels(self.shown[block].panel.within))
    }

    fn line_begins_at(&self, block: usize, wide: f32, slid: f32) -> f32 {
        let inside = self.inside(block);

        if self.mirrors[block] {
            let room = inside.size[0] - self.scales[block].wide_of_a_caret();

            inside.at[0] + room - wide + slid
        } else {
            inside.at[0] - slid
        }
    }

    fn is_hidden(&self, button: &Reachable) -> bool {
        self.tops[button.top].must_be_seen
            && self.tops[button.top].ahead.is_some()
            && self.shown[button.block].is_unseen
    }

    fn reached(&self, ordered: &Ordered) -> Reachable {
        let Ordered { block, top, .. } = *ordered;

        Reachable {
            of: self.shown[block].of,
            block,
            top,
            rect: self.rects[block],
            cut: self.within[block].cut,
            list: self.within[block].list,
        }
    }

    fn opened(&self) -> impl Iterator<Item = &Ordered> {
        self.order.iter().filter(|ordered| !ordered.closes)
    }

    fn buttons(&self) -> impl Iterator<Item = Reachable> {
        self.opened()
            .filter(|ordered| {
                self.shown[ordered.block]
                    .button
                    .as_ref()
                    .is_some_and(|button| button.is_on)
            })
            .map(|ordered| self.reached(ordered))
    }

    fn lists_without(&self, buttons: &[Reachable]) -> Vec<Reachable> {
        let mut with_buttons = BTreeSet::new();

        for button in buttons {
            let mut above = button.list;

            while let Some(list) = above.filter(|list| with_buttons.insert(*list)) {
                above = self.within[list].list;
            }
        }

        self.opened()
            .filter(|ordered| {
                self.scrolled
                    .get(&ordered.block)
                    .is_some_and(|scrolled| scrolled.most > 0.0)
                    && !with_buttons.contains(&ordered.block)
            })
            .map(|ordered| self.reached(ordered))
            .collect()
    }
}

impl Pen {
    fn draws(
        &mut self,
        laid: &Laid,
        pictures: &Pictures,
        (over, typing): (Option<Entity>, Option<&Typing>),
        ink: Ink<'_>,
        into: &mut Drawn,
    ) -> Result<(), Full> {
        for Ordered { block, top, closes } in &laid.order {
            let (shown, rect) = (&laid.shown[*block], &laid.rects[*block]);
            let (under, scale) = (&laid.tops[*top], laid.scales[*block]);
            let faded = under.opacity * laid.faded[*block];
            let mirrors = laid.mirrors[*block];
            let ink: Ink<'_> = &|colour, opacity| ink(colour, opacity * faded);

            into.stands(under.ahead);
            into.is_cut_to(laid.within[*block].cut);

            if *closes {
                self.draws_how_far(laid, *block, Some(shown.of) == over, ink, into)?;

                continue;
            }

            let colour = match &shown.button {
                Some(button) if Some(shown.of) == over => {
                    ink(shining(button.over, button.shines), button.over_opacity)
                }

                _ => ink(
                    shining(shown.panel.colour, shown.panel.shines),
                    shown.panel.opacity,
                ),
            };

            into.rounded(
                rect,
                scale.pixels(shown.panel.round),
                colour,
                &mut self.sheet,
            )?;

            let inside = rect.within(scale.pixels(shown.panel.within));

            if let Some(picture) = &shown.picture
                && let Some((from, cuts)) = shown.pictured(pictures, scale, [rect, &inside])
            {
                let colour = ink(shining(picture.colour, picture.shines), picture.opacity);
                let regions =
                    Filled::new(Fill::where_it_mirrors(&picture.way, mirrors), picture.share)
                        .regions(&covering(&cuts));
                let regions = regions.as_deref();

                for cut in &cuts {
                    if !picture.points {
                        into.picture(from, (cut, regions), colour);
                    } else if let Some(toward) = under.held_toward {
                        into.turned_picture(
                            from,
                            (cut, regions),
                            (inside.middle(), toward),
                            colour,
                        );
                    }
                }
            }

            if let Some(bar) = &shown.bar {
                self.draws_a_bar(bar, &inside, (scale, mirrors), ink, into)?;
            }

            let typing = typing.filter(|typing| typing.of == shown.of);

            if let Does::Type(written) = &shown.does {
                self.writes_what_is_typed(laid, (*block, written), typing, ink, into)?;
            } else if let Some(words) = &shown.words {
                let room = shown.room_for_words(scale, &inside, mirrors);
                let words = Lettered {
                    words,
                    emphasised: &shown.emphasised,
                };

                if laid.backs_its_words && laid.lacks_a_ground(*block) {
                    self.backs(words, &room, (scale, mirrors), ink, into)?;
                }

                self.writes(words, &room, (scale, mirrors), ink, into)?;
            }

            self.draws_what_it_does(&shown.does, &inside, (scale, mirrors), ink, into)?;
        }

        Ok(())
    }

    fn draws_a_bar(
        &mut self,
        bar: &Bar,
        inside: &Rect,
        (scale, mirrors): (Scale, bool),
        ink: Ink<'_>,
        into: &mut Drawn,
    ) -> Result<(), Full> {
        let filled = Filled::new(Fill::where_it_mirrors(&bar.way, mirrors), bar.share);
        let ground = ink(bar.ground, bar.ground_opacity);
        let lit = ink(shining(bar.colour, bar.shines), 1.0);

        if filled.way != Fill::Around {
            let round = scale.pixels(bar.round);

            into.rounded(inside, round, ground, &mut self.sheet)?;

            return into.rounded(&filled.rect_of(inside), round, lit, &mut self.sheet);
        }

        let outer = inside.size[0].min(inside.size[1]) / 2.0;
        let ring = Ring {
            middle: inside.middle(),
            inner: outer - scale.pixels(bar.thick).min(outer),
            outer,
            turns: 1.0,
        };

        into.ring(&ring, ground, &mut self.sheet)?;
        into.ring(
            &Ring {
                turns: filled.share(),
                ..ring
            },
            lit,
            &mut self.sheet,
        )
    }

    fn draws_how_far(
        &mut self,
        laid: &Laid,
        block: usize,
        is_gone_through: bool,
        ink: Ink<'_>,
        into: &mut Drawn,
    ) -> Result<(), Full> {
        let Some((scrolled, scrolls)) = laid
            .scrolled
            .get(&block)
            .filter(|scrolled| scrolled.most > 0.0)
            .zip(laid.shown[block].scrolls.as_ref())
        else {
            return Ok(());
        };

        let Scrolled {
            inside,
            along,
            at,
            most,
        } = *scrolled;
        let across = 1 - along;
        let (wide, opacity) = if is_gone_through {
            (WIDTH_OF_A_BAR * WIDER_WHERE_IT_IS_GONE_THROUGH, 1.0)
        } else {
            (WIDTH_OF_A_BAR, scrolls.opacity)
        };
        let thick = laid.scales[block].pixels(wide).max(1.0);
        let outer = &laid.rects[block];

        let room = inside.size[along];
        let long = (room * room / (room + most)).max(thick).min(room);

        let mut bar = Rect::default();

        let gone = if along == 0 && laid.mirrors[block] {
            1.0 - at / most
        } else {
            at / most
        };

        bar.at[along] = inside.at[along] + (room - long) * gone;

        let stands_at_its_start = across == 0 && laid.mirrors[block];

        bar.at[across] = if stands_at_its_start {
            outer.at[across]
        } else {
            outer.at[across] + outer.size[across] - thick
        };
        bar.size[along] = long;
        bar.size[across] = thick;

        into.rounded(
            &bar,
            thick / 2.0,
            ink(scrolls.colour, opacity),
            &mut self.sheet,
        )
    }

    fn draws_what_it_does(
        &mut self,
        does: &Does,
        inside: &Rect,
        (scale, mirrors): (Scale, bool),
        ink: Ink<'_>,
        into: &mut Drawn,
    ) -> Result<(), Full> {
        match does {
            Does::Nothing | Does::Type(_) => Ok(()),

            Does::Tick(tick) => {
                let across = scale.pixels(tick.size).min(inside.size[0]);
                let round = across * ROUND_OF_A_TICK;
                let whole = Rect {
                    at: [
                        if mirrors {
                            inside.at[0]
                        } else {
                            inside.at[0] + inside.size[0] - across
                        },
                        inside.at[1] + (inside.size[1] - across) / 2.0,
                    ],
                    size: [across; 2],
                };

                into.rounded(&whole, round, ink(tick.ground, 1.0), &mut self.sheet)?;

                if tick.is_ticked {
                    let lit = whole.within(across * WITHIN_A_TICK);
                    let colour = ink(shining(tick.colour, tick.shines), 1.0);

                    into.rounded(&lit, round / 2.0, colour, &mut self.sheet)?;
                }

                Ok(())
            }

            Does::Slide(slider) => {
                let Track { bar, lit, knob } = scale.track(slider, inside, mirrors);
                let round = bar.size[1] / 2.0;
                let [colour, shown_knob] =
                    [slider.colour, slider.knob].map(|colour| shining(colour, slider.shines));

                for (rect, round, colour) in [
                    (bar, round, slider.ground),
                    (lit, round, colour),
                    (knob, knob.size[0] / 2.0, shown_knob),
                ] {
                    into.rounded(&rect, round, ink(colour, 1.0), &mut self.sheet)?;
                }

                Ok(())
            }
        }
    }

    fn writes_what_is_typed(
        &mut self,
        laid: &Laid,
        (block, written): (usize, &Written),
        typing: Option<&Typing>,
        ink: Ink<'_>,
        into: &mut Drawn,
    ) -> Result<(), Full> {
        let (inside, scale) = (laid.inside(block), laid.scales[block]);
        let mirrors = laid.mirrors[block];
        let words = &written.words;

        let shaped = scale.shaped(
            &mut self.faces,
            Lettered::plainly(words),
            inside.size[0],
            mirrors,
        );

        let drawing = typing.map(|typing| typing.drawn(written, &shaped));
        let slid = typing.map_or(0.0, |typing| scale.pixels(typing.slid));

        let wide = if typing.is_some() {
            written.wide(&shaped)
        } else {
            shaped.size[0]
        };
        let left = laid.line_begins_at(block, wide, slid);
        let middle = inside.middle()[1];
        let high = scale.letters(words);
        let across = |[from, to]: [f32; 2], top: f32, high: f32| Rect {
            at: [left + from, top],
            size: [to - from, high],
        };

        into.is_cut_to(Some(inside.cut_to(laid.within[block].cut.as_ref())));

        for span in drawing.iter().flat_map(|drawing| &drawing.lit) {
            let high = high * HEIGHT_OF_WHAT_IS_CHOSEN;
            let lit = across(*span, middle - high / 2.0, high);

            into.rounded(&lit, 0.0, ink(written.chosen, 1.0), &mut self.sheet)?;
        }

        if typing.is_none() || !written.is_a_hint {
            let room = Rect {
                at: [left, inside.at[1]],
                size: [ROOM_FOR_ONE_LINE, inside.size[1]],
            };

            self.writes(Lettered::plainly(words), &room, (scale, false), ink, into)?;
        }

        let Some(drawing) = drawing else {
            return Ok(());
        };

        for span in &drawing.underlined {
            let thick = scale.pixels(THICKNESS_OF_AN_UNDERLINE).max(1.0);
            let lowest = (inside.at[1] + inside.size[1]).floor() - thick.round();
            let below = (middle + high * BELOW_THE_LETTERS).round().min(lowest);

            let line = across(*span, below, thick.round());

            into.rounded(&line, 0.0, ink(words.colour, 1.0), &mut self.sheet)?;
        }

        if drawing.is_hidden {
            return Ok(());
        }

        let caret = Rect {
            at: [left + drawing.x, middle - high / 2.0],
            size: [scale.wide_of_a_caret(), high],
        };

        into.rounded(&caret, 0.0, ink(words.colour, 1.0), &mut self.sheet)
    }

    fn backs(
        &mut self,
        lettered: Lettered<'_>,
        inside: &Rect,
        (scale, mirrors): (Scale, bool),
        ink: Ink<'_>,
        into: &mut Drawn,
    ) -> Result<(), Full> {
        let shaped = scale.shaped(&mut self.faces, lettered, inside.size[0], mirrors);
        let words = lettered.words;

        if shaped.glyphs.is_empty() {
            return Ok(());
        }

        let shares = shares_where(&words.stands, mirrors);
        let around = scale.pixels(AROUND_BACKED_WORDS);
        let [red, green, blue] = words.colour;

        let ground = if 0.2126 * red + 0.7152 * green + 0.0722 * blue < MIDDLE_OF_THE_LIGHT {
            [1.0; 3]
        } else {
            [0.0; 3]
        };

        let backing = Rect {
            at: [0, 1].map(|axis| {
                inside.at[axis] + (inside.size[axis] - shaped.size[axis]) * shares[axis] - around
            }),
            size: shaped.size.map(|side| side + around * 2.0),
        };

        into.rounded(
            &backing,
            around,
            ink(ground, OPACITY_OF_A_BACKING * words.opacity),
            &mut self.sheet,
        )
    }

    fn writes(
        &mut self,
        lettered: Lettered<'_>,
        inside: &Rect,
        (scale, mirrors): (Scale, bool),
        ink: Ink<'_>,
        into: &mut Drawn,
    ) -> Result<(), Full> {
        let shaped = scale.shaped(&mut self.faces, lettered, inside.size[0], mirrors);
        let words = lettered.words;
        let shares = shares_where(&words.stands, mirrors);

        let at = [0, 1].map(|axis| {
            (inside.at[axis] + (inside.size[axis] - shaped.size[axis]) * shares[axis]).round()
                as i32
        });
        let colour = ink(shining(words.colour, words.shines), words.opacity);
        let uncoloured = ink([words.shines; 3], words.opacity);

        for cap in &shaped.caps {
            let behind = Rect {
                at: [0, 1].map(|axis| cap.rect.at[axis] + at[axis] as f32),
                ..cap.rect
            };
            let filled = ink(words.colour, OPACITY_OF_A_CAP * words.opacity);

            into.rounded(&behind, cap.radius, filled, &mut self.sheet)?;
        }

        for line in &shaped.underlines {
            let line = Rect {
                at: [0, 1].map(|axis| line.at[axis] + at[axis] as f32),
                ..*line
            };

            into.rounded(&line, 0.0, colour, &mut self.sheet)?;
        }

        for glyph in &shaped.glyphs {
            let faces = &mut self.faces;
            let spot = self
                .sheet
                .spot(Form::Glyph(glyph.form), || faces.image(glyph.form))?;

            if let Some(spot) = spot {
                into.spot(
                    &spot,
                    [at[0] + glyph.at[0], at[1] + glyph.at[1]],
                    if spot.has_its_own_colour {
                        uncoloured
                    } else {
                        colour
                    },
                    &self.sheet,
                );
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests;
