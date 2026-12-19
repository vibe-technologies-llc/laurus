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

use crate::{
    drawn::Drawn,
    faces::{Faces, Line, Shaped},
    laid::{Block, Gathers, Holds, Laying, Rect, Shape},
    parts::{
        ACROSS, Button, END, Label, MIDDLE, OVER, Panel, Picture, START, STRETCHED, Words,
        shares_of,
    },
    pictures::{Lacking, PictureId, Pictures, cut, size_in},
    sheet::{Form, Full, Sheet},
};

const UNITS_DOWN_THE_SCREEN: f32 = 1080.0;
const MOST_BLOCKS: usize = 1 << 14;
const MOST_STARTS_OVER: usize = 4;
const ASIDE_COUNTS: f32 = 3.0;
const FADES_OVER: f32 = 0.2;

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
    buttons: Vec<(Entity, Rect)>,
    over: Option<Entity>,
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
}

#[derive(Clone, Copy)]
struct Ordered {
    block: usize,
    under: Stands,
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
}

#[derive(Clone, Copy, Default)]
struct Scale(f32);

impl Scale {
    fn pixels(&self, units: f32) -> f32 {
        units * self.0
    }

    fn shape(&self, panel: &Panel) -> Shape {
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

fn gathered(world: &mut World) -> (Vec<Shown>, Vec<Block>, Vec<usize>) {
    let mut held = world.query_filtered::<(
        Entity,
        Option<&Id>,
        Option<&Panel>,
        Option<&Words>,
        Option<&Button>,
        (Option<&Picture>, Option<&Label>, Option<&Standing>),
        Option<&ChildOf>,
    ), OfTheInterface>();

    let mut all: Vec<_> = held
        .iter(world)
        .take(MOST_BLOCKS)
        .map(
            |(of, id, panel, words, button, (picture, label, standing), above)| {
                let shown = Shown {
                    of,
                    panel: panel.cloned().unwrap_or_default(),
                    words: words.filter(|words| !words.says.is_empty()).cloned(),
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

fn in_order(blocks: &[Block], tops: &[Top]) -> Vec<Ordered> {
    let mut order = Vec::new();
    let mut left: Vec<(Ordered, usize)> = tops
        .iter()
        .rev()
        .map(|top| {
            let ordered = Ordered {
                block: top.block,
                under: top.stands,
            };

            (ordered, 0)
        })
        .collect();

    while let Some((Ordered { block, under }, depth)) = left.pop() {
        order.push(Ordered { block, under });

        if depth < DEEPEST {
            left.extend(blocks[block].children.iter().rev().map(|child| {
                let ordered = Ordered {
                    block: *child,
                    under,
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

    pub const fn over(&self) -> Option<Entity> {
        self.over
    }

    pub fn points_at(&mut self, at: Option<[f32; 2]>) -> Option<Entity> {
        self.over = at.and_then(|at| {
            self.buttons
                .iter()
                .rev()
                .find(|(_, rect)| rect.holds(at))
                .map(|(of, _)| *of)
        });

        self.over
    }

    pub fn moves(&mut self, way: Way) {
        let from = self
            .buttons
            .iter()
            .find(|(of, _)| Some(*of) == self.over)
            .map(|(_, rect)| rect.middle());
        let Some(from) = from else {
            self.over = self.buttons.first().map(|(of, _)| *of);

            return;
        };

        let (along, sign) = match way {
            Way::Left => (0, -1.0),
            Way::Right => (0, 1.0),
            Way::Up => (1, -1.0),
            Way::Down => (1, 1.0),
        };

        let nearest = self
            .buttons
            .iter()
            .filter(|(of, _)| Some(*of) != self.over)
            .filter_map(|(of, rect)| {
                let to = rect.middle();
                let ahead = (to[along] - from[along]) * sign;
                let aside = (to[1 - along] - from[1 - along]).abs();

                (ahead > 0.5).then_some((*of, ahead + ASIDE_COUNTS * aside))
            })
            .min_by(|(_, one), (_, other)| one.total_cmp(other));

        if let Some((of, _)) = nearest {
            self.over = Some(of);
        }
    }

    pub fn lays_out(&mut self, world: &mut World, size: [u32; 2], eye: Eye<'_>) {
        let (shown, mut blocks, tops) = gathered(world);

        let tops = standing(&shown, &tops, eye);

        self.buttons.clear();
        self.laid = Laid::default();

        if tops.is_empty() {
            self.over = None;

            return;
        }

        let scale = Scale(size[1] as f32 / UNITS_DOWN_THE_SCREEN);
        let order = in_order(&blocks, &tops);

        for (block, shown) in blocks.iter_mut().zip(&shown) {
            block.shape = scale.shape(&shown.panel);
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
                let words = shown
                    .words
                    .as_ref()
                    .map_or([0.0; 2], |words| scale.shaped(faces, words, room).size);
                let picture = shown
                    .picture
                    .as_ref()
                    .and_then(|picture| {
                        let (_, size) = pictures.of(&picture.file)?;

                        Some(size_in(picture, size, scale.0, room))
                    })
                    .unwrap_or_default();

                [0, 1].map(|axis| words[axis].max(picture[axis]))
            },
            rects: vec![Rect::default(); blocks.len()],
        };

        for top in &tops {
            let size = size.map(|part| part as f32);

            match &top.seen {
                None => laying.lay_over(top.block, Rect { at: [0.0; 2], size }),
                Some(seen) => laying.lay_at(top.block, seen.at, size),
            }
        }

        self.laid = Laid {
            scale,
            rects: laying.rects,
            shown,
            order,
        };
        self.buttons = self.laid.buttons();

        if !self.buttons.iter().any(|(of, _)| Some(*of) == self.over) {
            self.over = None;
        }
    }

    pub fn draws(&mut self, ink: Ink<'_>) {
        self.drawn.clear();

        let Some(pen) = self.pen.as_mut().filter(|_| !self.laid.order.is_empty()) else {
            return;
        };

        for _ in 0..MOST_STARTS_OVER {
            if pen
                .draws(&self.laid, &self.pictures, self.over, ink, &mut self.drawn)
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

impl Laid {
    fn buttons(&self) -> Vec<(Entity, Rect)> {
        self.order
            .iter()
            .map(|ordered| ordered.block)
            .filter(|block| {
                self.shown[*block]
                    .button
                    .as_ref()
                    .is_some_and(|button| button.is_on)
            })
            .map(|block| (self.shown[block].of, self.rects[block]))
            .collect()
    }
}

impl Pen {
    fn draws(
        &mut self,
        laid: &Laid,
        pictures: &Pictures,
        over: Option<Entity>,
        ink: Ink<'_>,
        into: &mut Drawn,
    ) -> Result<(), Full> {
        for Ordered { block, under } in &laid.order {
            let (shown, rect) = (&laid.shown[*block], &laid.rects[*block]);
            let ink: Ink<'_> = &|colour, opacity| ink(colour, opacity * under.opacity);

            into.stands(under.ahead);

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

            if let Some(words) = &shown.words {
                self.writes(words, &inside, laid.scale, ink, into)?;
            }
        }

        Ok(())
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
mod tests {
    use bevy_ecs::{entity::Entity, hierarchy::ChildOf, world::World};
    use laurus_scene::Standing;

    use super::{Interface, Seen, Way};
    use crate::parts::{Button, Label, Panel, Words};

    const SIZE: [u32; 2] = [1920, 1080];

    fn ink(colour: [f32; 3], opacity: f32) -> [u8; 4] {
        let [red, green, blue] = colour.map(|part| (part * opacity * 255.0) as u8);

        [red, green, blue, (opacity * 255.0) as u8]
    }

    fn button(world: &mut World, above: Entity, rank: i32) -> Entity {
        world
            .spawn((
                Panel {
                    rank,
                    wide: Some(200.0),
                    high: Some(40.0),
                    ..Panel::default()
                },
                Words {
                    says: rank.to_string(),
                    ..Words::default()
                },
                Button::default(),
                ChildOf(above),
            ))
            .id()
    }

    fn with_a_menu() -> (World, Entity, [Entity; 3]) {
        let mut world = World::new();

        let menu = world
            .spawn(Panel {
                gap: 10.0,
                opacity: 0.8,
                ..Panel::default()
            })
            .id();
        let buttons = [3, 1, 2].map(|rank| button(&mut world, menu, rank));

        (world, menu, [buttons[1], buttons[2], buttons[0]])
    }

    #[test]
    fn buttons_are_gone_through_in_the_order_they_stand_in() {
        let (mut world, _, buttons) = with_a_menu();
        let mut interface = Interface::default();

        interface.lays_out(&mut world, SIZE, &|_| None);

        let mut over = Vec::new();

        for way in [
            Way::Down,
            Way::Down,
            Way::Down,
            Way::Down,
            Way::Up,
            Way::Left,
        ] {
            interface.moves(way);
            over.push(interface.over().expect("a button"));
        }

        let [first, second, third] = buttons;

        assert_eq!(over, [first, second, third, third, second, second]);
    }

    #[test]
    fn the_pointer_finds_the_button_it_is_over_and_no_hidden_one() {
        let (mut world, menu, [first, ..]) = with_a_menu();
        let mut interface = Interface::default();

        interface.lays_out(&mut world, SIZE, &|_| None);

        assert_eq!(interface.points_at(Some([960.0, 480.0])), Some(first));
        assert_eq!(interface.points_at(Some([960.0, 515.0])), None);
        assert_eq!(interface.points_at(Some([10.0, 10.0])), None);

        world.get_mut::<Panel>(menu).expect("a menu").shown = false;
        interface.lays_out(&mut world, SIZE, &|_| None);

        interface.draws(&ink);

        assert!(!interface.has_buttons());
        assert!(interface.drawn().indices.is_empty());
        assert_eq!(interface.points_at(Some([960.0, 480.0])), None);
    }

    #[test]
    fn an_interface_is_as_large_a_share_of_every_screen() {
        let (mut world, ..) = with_a_menu();
        let mut interface = Interface::default();

        let mut right = |size: [u32; 2]| {
            interface.lays_out(&mut world, size, &|_| None);
            interface.draws(&ink);

            interface
                .drawn()
                .corners
                .iter()
                .map(|corner| corner.at[0])
                .fold(0.0, f32::max)
                / size[0] as f32
        };

        assert!((right([1920, 1080]) - right([3840, 2160])).abs() < 1e-3);
    }
    #[test]
    fn a_label_stands_by_its_foot_where_its_entity_is_seen_and_the_nearest_is_drawn_last() {
        let mut world = World::new();
        let mut interface = Interface::default();
        let mut tagged = |x: f64, reaches: Option<f32>| {
            world.spawn((
                Panel {
                    stands: "bottom".to_owned(),
                    wide: Some(100.0),
                    high: Some(40.0),
                    opacity: 1.0,
                    ..Panel::default()
                },
                Label {
                    reaches,
                    ..Label::default()
                },
                Standing {
                    at: [x, 0.0, 0.0].into(),
                    ..Standing::default()
                },
            ));
        };

        tagged(2.0, None);
        tagged(9.0, Some(10.0));
        tagged(20.0, Some(10.0));
        tagged(-1.0, None);

        interface.lays_out(&mut world, SIZE, &|[x, ..]| {
            (x > 0.0).then_some(Seen {
                at: [x as f32 * 100.0, 500.0],
                metres_ahead: x as f32,
            })
        });
        interface.draws(&ink);

        let drawn = interface.drawn();
        let ahead: Vec<_> = drawn.runs.iter().map(|run| run.ahead).collect();

        assert_eq!(ahead, [Some(9.0), Some(2.0)]);
        assert_eq!(drawn.corners[0].at, [850.0, 460.0]);
        assert_eq!(drawn.corners[3].at, [950.0, 500.0]);
        assert_eq!(drawn.corners[0].colour[3], 127);
        assert_eq!(drawn.corners[4].colour[3], 255);
    }
}
