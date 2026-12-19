mod hands;

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use bevy_ecs::{
    entity::Entity,
    hierarchy::ChildOf,
    query::{Or, With},
    resource::Resource,
    world::World,
};
use laurus_scene::{DEEPEST, Id, Standing};

pub use self::hands::Stroke;
use crate::{
    drawn::Drawn,
    faces::{Faces, Line, Shaped},
    laid::{Block, Gathers, Holds, Laying, Rect, Scrolled, Shape},
    parts::{
        ACROSS, Button, END, Field, LEFT, Label, MIDDLE, OVER, Panel, Picture, START, STRETCHED,
        Scrolls, Slider, Tick, Words, shares_of,
    },
    pictures::{Lacking, PictureId, Pictures, cut, size_in},
    sheet::{Form, Full, Sheet},
};

const UNITS_DOWN_THE_SCREEN: f32 = 1080.0;
const MOST_BLOCKS: usize = 1 << 14;
const MOST_STARTS_OVER: usize = 4;
const FADES_OVER: f32 = 0.2;
const BESIDE_A_TICK: f32 = 12.0;
const WITHIN_A_TICK: f32 = 0.22;
const ROUND_OF_A_TICK: f32 = 0.2;
const A_PLAIN_SLIDER: [f32; 2] = [200.0, 28.0];
const KNOB_TO_THICKNESS: f32 = 2.4;
const A_PLAIN_FIELD: f32 = 240.0;
const OPACITY_OF_A_HINT: f32 = 0.45;
const WIDTH_OF_A_CARET: f32 = 2.0;
const WIDTH_OF_A_BAR: f32 = 6.0;
const ROOM_FOR_ONE_LINE: f32 = 1e6;
const A_SECRET: &str = "•";

pub type Ink<'a> = &'a dyn Fn([f32; 3], f32) -> [u8; 4];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Left,
    Right,
    Up,
    Down,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seen {
    pub at: [f32; 2],
    pub metres_ahead: f32,
}

pub type Eye<'a> = &'a dyn Fn([f64; 3]) -> Option<Seen>;

#[derive(Default, Resource)]
pub struct Interface {
    pen: Option<Box<Pen>>,
    pictures: Pictures,
    laid: Laid,
    drawn: Drawn,
    buttons: Vec<Reachable>,
    over: Option<Entity>,
    typing: Option<Typing>,
    dragging: Option<Entity>,
}

#[derive(Clone, Copy, Debug)]
struct Reachable {
    of: Entity,
    block: usize,
    rect: Rect,
    cut: Option<Rect>,
    list: Option<usize>,
}

#[derive(Clone, Debug)]
struct Typing {
    of: Entity,
    caret: usize,
    before: String,
}

#[derive(Default)]
struct Pen {
    faces: Faces,
    sheet: Sheet,
}

#[derive(Default)]
struct Laid {
    scale: Scale,
    shown: Vec<Shown>,
    rects: Vec<Rect>,
    order: Vec<Ordered>,
    scrolled: BTreeMap<usize, Scrolled>,
    within: Vec<Within>,
}

#[derive(Clone, Copy, Default)]
struct Within {
    cut: Option<Rect>,
    list: Option<usize>,
}

#[derive(Clone, Copy)]
struct Ordered {
    block: usize,
    under: Stands,
    closes: bool,
}

#[derive(Clone, Copy)]
struct Stands {
    ahead: Option<f32>,
    opacity: f32,
}

struct Top {
    block: usize,
    seen: Option<Seen>,
    stands: Stands,
}

struct Shown {
    of: Entity,
    panel: Panel,
    words: Option<Words>,
    button: Option<Button>,
    picture: Option<Picture>,
    label: Option<(Label, [f64; 3])>,
    does: Does,
    scrolls: Option<Scrolls>,
}

enum Does {
    Nothing,
    Tick(Tick),
    Slide(Slider),
    Type(Typed),
}

#[derive(Clone, Copy)]
struct Typed {
    letters: usize,
}

struct LineOfAField {
    from: f32,
    carets: Vec<f32>,
}

struct Track {
    bar: Rect,
    lit: Rect,
    knob: Rect,
}

#[derive(Clone, Copy, Default)]
struct Scale(f32);

impl Scale {
    fn pixels(&self, units: f32) -> f32 {
        units * self.0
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
            Does::Type(_) => [self.pixels(A_PLAIN_FIELD), 0.0],
        }
    }

    fn track(&self, slider: &Slider, inside: &Rect) -> Track {
        let thick = self.pixels(slider.thick).min(inside.size[1]);
        let across = (thick * KNOB_TO_THICKNESS)
            .min(inside.size[1])
            .min(inside.size[0]);

        let [_, middle] = inside.middle();
        let goes = inside.size[0] - across;
        let knob_at = inside.at[0] + goes * slider.share();

        let bar = Rect {
            at: [inside.at[0], middle - thick / 2.0],
            size: [inside.size[0], thick],
        };

        Track {
            bar,
            lit: Rect {
                at: bar.at,
                size: [knob_at + across / 2.0 - bar.at[0], thick],
            },
            knob: Rect {
                at: [knob_at, middle - across / 2.0],
                size: [across; 2],
            },
        }
    }

    fn shaped(&self, faces: &mut Faces, words: &Words, room: f32) -> Arc<Shaped> {
        faces.shaped(&Line {
            says: &words.says,
            font: &words.font,
            size: self.pixels(words.size),
            within: words.wraps.then_some(room),
            across: shares_of(&words.stands)[0],
        })
    }
}

type OfTheInterface = Or<(With<Panel>, With<Words>, With<Picture>)>;

const ON_THE_SCREEN: Stands = Stands {
    ahead: None,
    opacity: 1.0,
};

impl Shown {
    fn room_for_words(&self, scale: Scale, inside: &Rect) -> Rect {
        let beside = scale.beside_the_words(&self.does).min(inside.size[0]);

        Rect {
            at: inside.at,
            size: [inside.size[0] - beside, inside.size[1]],
        }
    }
}

fn as_typed(field: &Field, words: Option<Words>) -> Words {
    let mut words = words.unwrap_or_default();

    words.wraps = false;
    LEFT.clone_into(&mut words.stands);

    if words.says.is_empty() {
        field.hint.clone_into(&mut words.says);
        words.opacity *= OPACITY_OF_A_HINT;
    } else if field.is_secret {
        words.says = A_SECRET.repeat(words.says.chars().count());
    }

    words
}

fn gathered(world: &mut World) -> (Vec<Shown>, Vec<Block>, Vec<usize>) {
    let mut held = world.query_filtered::<(
        Entity,
        Option<&Id>,
        Option<&Panel>,
        Option<&Words>,
        Option<&Button>,
        (Option<&Picture>, Option<&Label>, Option<&Standing>),
        (
            Option<&Tick>,
            Option<&Slider>,
            Option<&Field>,
            Option<&Scrolls>,
        ),
        Option<&ChildOf>,
    ), OfTheInterface>();

    let mut all: Vec<_> = held
        .iter(world)
        .take(MOST_BLOCKS)
        .map(
            |(
                of,
                id,
                panel,
                words,
                button,
                (picture, label, standing),
                (tick, slider, field, scrolls),
                above,
            )| {
                let does = match (tick, slider, field) {
                    (Some(tick), ..) => Does::Tick(tick.clone()),
                    (_, Some(slider), _) => Does::Slide(slider.clone()),
                    (.., Some(_)) => Does::Type(Typed {
                        letters: words.map_or(0, |words| words.says.chars().count()),
                    }),
                    _ => Does::Nothing,
                };
                let words = match (&does, field) {
                    (Does::Type(_), Some(field)) => Some(as_typed(field, words.cloned())),
                    _ => words.filter(|words| !words.says.is_empty()).cloned(),
                };

                let shown = Shown {
                    of,
                    panel: panel.cloned().unwrap_or_default(),
                    words,
                    does,
                    scrolls: scrolls.cloned(),
                    button: button.cloned(),
                    picture: picture.filter(|picture| !picture.file.is_empty()).cloned(),
                    label: label
                        .cloned()
                        .zip(standing.map(|standing| standing.at.to_array())),
                };

                (id, shown, above.map(ChildOf::parent))
            },
        )
        .collect();

    all.sort_by(|(one_id, one, _), (other_id, other, _)| {
        one.panel
            .rank
            .cmp(&other.panel.rank)
            .then_with(|| one_id.cmp(other_id))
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
        match above.and_then(|above| places.get(&above)) {
            Some(above) => children[*above].push(index),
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

    (shown, blocks, tops)
}

impl Label {
    fn stands(&self, seen: &Seen) -> Option<Stands> {
        let opacity = self.reaches.map_or(1.0, |reaches| {
            ((reaches - seen.metres_ahead) / (reaches * FADES_OVER).max(f32::MIN_POSITIVE))
                .clamp(0.0, 1.0)
        });

        (opacity > 0.0).then_some(Stands {
            ahead: self.hides.then_some(seen.metres_ahead),
            opacity,
        })
    }
}

fn standing(shown: &[Shown], tops: &[usize], eye: Eye<'_>) -> Vec<Top> {
    let mut labels = Vec::new();
    let mut on_the_screen = Vec::new();

    for block in tops {
        let Some((label, at)) = &shown[*block].label else {
            on_the_screen.push(Top {
                block: *block,
                seen: None,
                stands: ON_THE_SCREEN,
            });

            continue;
        };
        let Some(seen) = eye(*at) else {
            continue;
        };

        labels.extend(label.stands(&seen).map(|stands| Top {
            block: *block,
            seen: Some(seen),
            stands,
        }));
    }

    let ahead = |top: &Top| top.seen.map_or(0.0, |seen| seen.metres_ahead);

    labels.sort_by(|one, other| ahead(other).total_cmp(&ahead(one)));
    labels.extend(on_the_screen);

    labels
}

fn in_order(blocks: &[Block], shown: &[Shown], tops: &[Top]) -> Vec<Ordered> {
    let mut order = Vec::new();
    let mut left: Vec<(Ordered, usize)> = tops
        .iter()
        .rev()
        .map(|top| {
            let ordered = Ordered {
                block: top.block,
                under: top.stands,
                closes: false,
            };

            (ordered, 0)
        })
        .collect();

    while let Some((ordered, depth)) = left.pop() {
        let Ordered { block, under, .. } = ordered;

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
                    under,
                    closes: false,
                };

                (ordered, depth + 1)
            }));
        }
    }

    order
}

impl Interface {
    pub fn sheet(&self) -> Option<&Sheet> {
        self.pen.as_ref().map(|pen| &pen.sheet)
    }

    pub const fn drawn(&self) -> &Drawn {
        &self.drawn
    }

    pub fn give_font(&mut self, name: &str, bytes: Vec<u8>) -> bool {
        self.pen.get_or_insert_default().faces.give(name, bytes)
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

    pub const fn has_buttons(&self) -> bool {
        !self.buttons.is_empty()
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

    pub fn lays_out(&mut self, world: &mut World, size: [u32; 2], eye: Eye<'_>) {
        let (shown, mut blocks, tops) = gathered(world);

        let tops = standing(&shown, &tops, eye);

        self.buttons.clear();
        self.laid = Laid::default();

        if tops.is_empty() {
            self.over = None;
            self.typing = None;
            self.dragging = None;

            return;
        }

        let scale = Scale(size[1] as f32 / UNITS_DOWN_THE_SCREEN);
        let order = in_order(&blocks, &shown, &tops);

        for (block, shown) in blocks.iter_mut().zip(&shown) {
            block.shape = scale.shape(shown);
        }

        for ordered in &order {
            if let Some(picture) = &shown[ordered.block].picture {
                self.pictures.asks_for(&picture.file);
            }
        }

        let pictures = &self.pictures;
        let faces = &mut self.pen.get_or_insert_default().faces;

        faces.another_frame();

        let mut laying = Laying {
            blocks: &blocks,
            words: |block: usize, room: f32| {
                let shown = &shown[block];
                let beside = scale.beside_the_words(&shown.does);
                let does = scale.size_of_what_it_does(&shown.does);

                let words = shown.words.as_ref().map_or([0.0; 2], |words| {
                    let [wide, high] = scale.shaped(faces, words, (room - beside).max(0.0)).size;

                    [wide + beside, high]
                });
                let picture = shown
                    .picture
                    .as_ref()
                    .and_then(|picture| {
                        let (_, size) = pictures.of(&picture.file)?;

                        Some(size_in(picture, size, scale.0, room))
                    })
                    .unwrap_or_default();

                let words = match &shown.does {
                    Does::Type(_) => [0.0, words[1]],
                    _ => words,
                };

                [0, 1].map(|axis| words[axis].max(picture[axis]).max(does[axis]))
            },
            rects: vec![Rect::default(); blocks.len()],
            scrolled: BTreeMap::new(),
        };

        for top in &tops {
            let size = size.map(|part| part as f32);

            match &top.seen {
                None => laying.lay_over(top.block, Rect { at: [0.0; 2], size }),
                Some(seen) => laying.lay_at(top.block, seen.at, size),
            }
        }

        let Laying {
            rects, scrolled, ..
        } = laying;

        self.laid = Laid {
            scale,
            within: within(&blocks, &order, &scrolled),
            rects,
            scrolled,
            shown,
            order,
        };
        self.buttons = self.laid.buttons();

        let is_there = |one: Entity| self.buttons.iter().any(|button| button.of == one);

        self.over = self.over.filter(|over| is_there(*over));
        self.dragging = self.dragging.filter(|dragged| is_there(*dragged));
        self.typing = self.typing.take().filter(|typing| is_there(typing.of));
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
            },
            None => own,
        };

        for child in &blocks[*block].children {
            within[*child] = of_children;
        }
    }

    within
}

impl LineOfAField {
    fn x_of(&self, caret: usize) -> f32 {
        self.from + self.carets.get(caret).copied().unwrap_or_default()
    }

    fn nearest_to(&self, x: f32) -> usize {
        let far = |caret: &usize| (self.x_of(*caret) - x).abs();

        (0..self.carets.len())
            .min_by(|one, other| far(one).total_cmp(&far(other)))
            .unwrap_or_default()
    }
}

impl Laid {
    fn inside(&self, block: usize) -> Rect {
        self.rects[block].within(self.scale.pixels(self.shown[block].panel.within))
    }

    fn line(&self, faces: &mut Faces, block: usize, typing: Option<&Typing>) -> LineOfAField {
        let shown = &self.shown[block];
        let inside = self.inside(block);

        let (Does::Type(Typed { letters }), Some(words)) = (&shown.does, &shown.words) else {
            return LineOfAField {
                from: inside.at[0],
                carets: vec![0.0],
            };
        };
        let shaped = self.scale.shaped(faces, words, inside.size[0]);

        let x_at = |byte: usize| {
            shaped
                .carets
                .iter()
                .filter(|(at, _)| *at <= byte)
                .map(|(_, x)| *x)
                .fold(0.0, f32::max)
        };
        let carets: Vec<f32> = words
            .says
            .char_indices()
            .map(|(byte, _)| byte)
            .chain([words.says.len()])
            .take(letters + 1)
            .map(x_at)
            .collect();

        let caret = typing
            .and_then(|typing| carets.get(typing.caret))
            .copied()
            .unwrap_or_default();
        let room = inside.size[0] - self.scale.pixels(WIDTH_OF_A_CARET).max(1.0);

        LineOfAField {
            from: inside.at[0] - (caret - room).max(0.0),
            carets,
        }
    }

    fn buttons(&self) -> Vec<Reachable> {
        self.order
            .iter()
            .filter(|ordered| !ordered.closes)
            .map(|ordered| ordered.block)
            .filter(|block| {
                self.shown[*block]
                    .button
                    .as_ref()
                    .is_some_and(|button| button.is_on)
            })
            .map(|block| Reachable {
                of: self.shown[block].of,
                block,
                rect: self.rects[block],
                cut: self.within[block].cut,
                list: self.within[block].list,
            })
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
        for Ordered {
            block,
            under,
            closes,
        } in &laid.order
        {
            let (shown, rect) = (&laid.shown[*block], &laid.rects[*block]);
            let ink: Ink<'_> = &|colour, opacity| ink(colour, opacity * under.opacity);

            into.stands(under.ahead);
            into.is_cut_to(laid.within[*block].cut);

            if *closes {
                self.draws_how_far(laid, *block, ink, into)?;

                continue;
            }

            let colour = match &shown.button {
                Some(button) if Some(shown.of) == over => ink(button.over, button.over_opacity),
                _ => ink(shown.panel.colour, shown.panel.opacity),
            };

            into.rounded(
                rect,
                laid.scale.pixels(shown.panel.round),
                colour,
                &mut self.sheet,
            )?;

            let inside = rect.within(laid.scale.pixels(shown.panel.within));

            if let Some(picture) = &shown.picture
                && let Some((id, size)) = pictures.of(&picture.file)
            {
                let colour = ink(picture.colour, picture.opacity);

                for cut in cut(picture, size, laid.scale.0, rect, &inside) {
                    into.picture(id, &cut, colour);
                }
            }

            let typing = typing.filter(|typing| typing.of == shown.of);

            if matches!(shown.does, Does::Type(_)) {
                self.writes_what_is_typed(laid, *block, typing, ink, into)?;
            } else if let Some(words) = &shown.words {
                let room = shown.room_for_words(laid.scale, &inside);

                self.writes(words, &room, laid.scale, ink, into)?;
            }

            self.draws_what_it_does(&shown.does, &inside, laid.scale, ink, into)?;
        }

        Ok(())
    }

    fn draws_how_far(
        &mut self,
        laid: &Laid,
        block: usize,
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
        let thick = laid.scale.pixels(WIDTH_OF_A_BAR).max(1.0);
        let outer = &laid.rects[block];

        let room = inside.size[along];
        let long = (room * room / (room + most)).max(thick).min(room);

        let mut bar = Rect::default();

        bar.at[along] = inside.at[along] + (room - long) * at / most;
        bar.at[across] = outer.at[across] + outer.size[across] - thick;
        bar.size[along] = long;
        bar.size[across] = thick;

        into.rounded(
            &bar,
            thick / 2.0,
            ink(scrolls.colour, scrolls.opacity),
            &mut self.sheet,
        )
    }

    fn draws_what_it_does(
        &mut self,
        does: &Does,
        inside: &Rect,
        scale: Scale,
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
                        inside.at[0] + inside.size[0] - across,
                        inside.at[1] + (inside.size[1] - across) / 2.0,
                    ],
                    size: [across; 2],
                };

                into.rounded(&whole, round, ink(tick.ground, 1.0), &mut self.sheet)?;

                if tick.is_ticked {
                    let lit = whole.within(across * WITHIN_A_TICK);

                    into.rounded(&lit, round / 2.0, ink(tick.colour, 1.0), &mut self.sheet)?;
                }

                Ok(())
            }

            Does::Slide(slider) => {
                let Track { bar, lit, knob } = scale.track(slider, inside);
                let round = bar.size[1] / 2.0;

                for (rect, round, colour) in [
                    (bar, round, slider.ground),
                    (lit, round, slider.colour),
                    (knob, knob.size[0] / 2.0, slider.knob),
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
        block: usize,
        typing: Option<&Typing>,
        ink: Ink<'_>,
        into: &mut Drawn,
    ) -> Result<(), Full> {
        let shown = &laid.shown[block];
        let Some(words) = &shown.words else {
            return Ok(());
        };

        let inside = laid.inside(block);
        let line = laid.line(&mut self.faces, block, typing);

        into.is_cut_to(Some(inside.cut_to(laid.within[block].cut.as_ref())));

        if typing.is_none() || line.carets.len() > 1 {
            let room = Rect {
                at: [line.from, inside.at[1]],
                size: [ROOM_FOR_ONE_LINE, inside.size[1]],
            };

            self.writes(words, &room, laid.scale, ink, into)?;
        }

        let Some(typing) = typing else {
            return Ok(());
        };

        let high = laid.scale.pixels(words.size);
        let caret = Rect {
            at: [line.x_of(typing.caret), inside.middle()[1] - high / 2.0],
            size: [laid.scale.pixels(WIDTH_OF_A_CARET).max(1.0), high],
        };

        into.rounded(&caret, 0.0, ink(words.colour, 1.0), &mut self.sheet)
    }

    fn writes(
        &mut self,
        words: &Words,
        inside: &Rect,
        scale: Scale,
        ink: Ink<'_>,
        into: &mut Drawn,
    ) -> Result<(), Full> {
        let shaped = scale.shaped(&mut self.faces, words, inside.size[0]);
        let shares = shares_of(&words.stands);

        let at = [0, 1].map(|axis| {
            (inside.at[axis] + (inside.size[axis] - shaped.size[axis]) * shares[axis]).round()
                as i32
        });
        let colour = ink(words.colour, words.opacity);
        let uncoloured = ink([1.0; 3], words.opacity);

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
