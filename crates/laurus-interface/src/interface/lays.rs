use std::{
    collections::{BTreeMap, BTreeSet},
    mem,
    sync::Arc,
};

use bevy_ecs::{
    entity::{Entity, EntityHashMap},
    world::World,
};
use laurus_scene::{DEEPEST, Standing};

use super::{
    ABOVE_WHAT_TAKES_ROOM, AIR_AROUND_WORDS, Does, Eye, Interface, Laid, Lettered, Ordered,
    SEEN_THROUGH_WHILE_CARRIED, Scale, Shown, Stands, StandsAt, TimesLarger, Top,
    UNITS_DOWN_THE_SCREEN, Within,
    beside::{Raised, Raises},
    carried::Carried,
    gathered::{Changed, Differs, Gathered, Knows, Tree},
    mirrored::{Mirrored, those_that_mirror},
    moved::Moved,
};
use crate::{
    easing::Eased,
    laid::{Block, Grows, Laying, Letters, Rect, Scrolled, Shape, Sizes, settles_widths},
    pictures::{size_in, size_of_an_eye},
    speech::Speech,
};

const ON_THE_SCREEN: Stands = Stands {
    ahead: None,
    opacity: 1.0,
    share_of_its_size: 1.0,
    must_be_seen: false,
    held_toward: None,
};
const NOT_SCALED_YET: Scale = Scale {
    a_unit: f32::NAN,
    letters: f32::NAN,
};

#[derive(Default)]
pub(super) struct Before {
    places: EntityHashMap<usize>,
    parents: Vec<Option<usize>>,
    tops: Vec<usize>,
    has_labels: bool,
    stood: Vec<Top>,
    before_any_is_raised: Vec<Ordered>,
    of_the_raised: Vec<Vec<Ordered>>,
    scales: Vec<Scale>,
    sizes: Vec<Sizes>,
    laying: u32,
    lifts: Option<usize>,
    went_by: Option<GoesBy>,
    looked_at: BTreeSet<Entity>,
    opened: Vec<Entity>,
    was_carrying: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct GoesBy {
    screen: [u32; 2],
    runs_left: bool,
    larger: TimesLarger,
    fonts: u64,
    pictures: u64,
    eased: BTreeMap<Entity, Eased>,
    carried: Option<(Carried, Option<Entity>)>,
    clears: Option<(Option<Entity>, f32)>,
}

#[derive(Clone, Copy, Debug, Default)]
struct Taken {
    is_another_tree: bool,
    is_any: bool,
    is_another_shape: bool,
}

impl GoesBy {
    fn of(interface: &Interface, screen: [u32; 2], runs_left: bool) -> Self {
        let Interface {
            pen,
            pictures,
            over,
            typing,
            eased,
            carried,
            larger,
            room_taken_below,

            unseen: _,
            followed: _,
            has_its_values: _,
            sees: _,
            gathered: _,

            looked_at: _,
            opened: _,
            rests: _,
            dragging: _,
            barred: _,

            backs_its_words: _,
            stands: _,
            held: _,
            kept: _,

            laid: _,
            drawn: _,
            buttons: _,
            lists: _,
            pressed: _,
            told_stood_on: _,
            writes_at: _,
            rows_begun: _,
            breaks_off: _,
            copied: _,
            unworn: _,
            amiss: _,
            sought: _,
            handled: _,
            choices_made: _,
            unsaid: _,
            newly_unsaid: _,
            newly_left_out: _,
        } = interface;

        Self {
            screen,
            runs_left,
            larger: *larger,
            fonts: pen.as_ref().map_or(0, |pen| pen.faces.revision()),
            pictures: pictures.revision(),
            eased: eased.clone(),
            carried: carried.map(|carried| (carried, *over)),
            clears: (*room_taken_below > 0.0).then(|| {
                let typed_in = typing.as_ref().map(|typing| typing.of);

                (typed_in, *room_taken_below)
            }),
        }
    }

    fn whole(&self) -> Scale {
        let TimesLarger(letters) = self.larger;

        Scale {
            a_unit: self.screen[1] as f32 / UNITS_DOWN_THE_SCREEN,
            letters,
        }
    }

    fn grows(&self) -> Option<Grows> {
        let TimesLarger(letters) = self.larger;

        (letters > 1.0).then(|| Grows {
            to: self.room(),
            air: self.whole().pixels(AIR_AROUND_WORDS),
        })
    }

    fn room(&self) -> [f32; 2] {
        self.screen.map(|part| part as f32)
    }

    fn sizes_alike(&self, other: &Self) -> bool {
        self.fonts == other.fonts
            && self.pictures == other.pictures
            && self.grows() == other.grows()
    }
}

impl Before {
    fn forgets(&mut self, block: usize) {
        let mut below = block;

        self.sizes[block].forget();

        while let Some(above) = self.parents[below] {
            self.sizes[above].forget_one_of_its_children(below);
            below = above;
        }
    }
}

impl Laid {
    #[cfg(test)]
    pub(super) const fn layings(&self) -> u32 {
        self.before.laying
    }

    pub(super) fn bytes(&self) -> usize {
        size_of_val(&self.blocks[..])
            + size_of_val(&self.rects[..])
            + size_of_val(&self.scales[..])
            + size_of_val(&self.order[..])
            + size_of_val(&self.rows[..])
            + size_of_val(&self.within[..])
            + size_of_val(&self.before.sizes[..])
            + size_of_val(&self.before.scales[..])
            + size_of_val(&self.before.parents[..])
            + size_of_val(&self.before.before_any_is_raised[..])
    }

    fn is_empty(&self) -> bool {
        self.order.is_empty()
    }

    fn is_emptied(&mut self) {
        self.order.clear();
        self.tops.clear();
        self.raised.clear();
        self.keeping.clear();
        self.scrolled.clear();
        self.lifted = None;
        self.screen = [0.0; 2];
        self.backs_its_words = false;
        self.before.stood.clear();
        self.before.went_by = None;
    }

    fn shapes(&mut self, block: usize) -> bool {
        let before = self.blocks[block].shape;
        let shape = Shape {
            is_given_a_width: before.is_given_a_width,
            holds_rows_that_turn: before.holds_rows_that_turn,
            heeds_the_room_down: before.heeds_the_room_down,
            ..self.before.scales[block].shape(&self.shown[block])
        };

        let is_another = !shape.is_sized_as(&before);

        self.blocks[block].shape = shape;

        if is_another {
            self.before.forgets(block);
        }

        is_another
    }

    fn is_in_an_option(&self, block: usize) -> bool {
        let mut next = Some(block);

        while let Some(block) = next {
            if self.shown[block].option.is_some() {
                return true;
            }

            next = self.before.parents[block];
        }

        false
    }

    fn takes(&mut self, changed: Vec<Changed>) -> Taken {
        let mut taken = Taken {
            is_any: !changed.is_empty(),
            ..Taken::default()
        };

        for Changed {
            of,
            was,
            now,
            differs,
        } in changed
        {
            let there = self
                .before
                .places
                .get(&of)
                .copied()
                .filter(|block| Arc::ptr_eq(&self.shown[*block], &was));

            let Some(block) = there.filter(|_| differs < Differs::InTheTree) else {
                taken.is_another_tree = true;

                continue;
            };

            taken.is_another_tree |= differs == Differs::InItsSize
                && !self.offered.is_empty()
                && self.is_in_an_option(block);

            self.briefly[block] = now.briefly();
            self.shown[block] = now;
            taken.is_another_shape |= self.shapes(block);

            if differs == Differs::InItsSize {
                self.before.forgets(block);
            }
        }

        taken
    }

    fn grows_anew(&mut self, tree: Tree) {
        let Tree {
            shown,
            places,
            parents,
            children,
            tops,
            hung,
            offered,
            amiss: _,
        } = tree;
        let count = shown.len();

        let was = mem::take(self);
        let Before {
            places: places_before,
            scales: mut scales_before,
            sizes: mut sizes_before,
            laying,
            went_by,
            looked_at,
            opened,
            was_carrying,
            stood,
            ..
        } = was.before;

        *self = Self {
            blocks: children
                .into_iter()
                .map(|children| Block {
                    shape: Shape::default(),
                    children,
                })
                .collect(),
            mirrors: vec![false; count],
            hung,
            offered,
            before: Before {
                has_labels: tops.iter().any(|top| shown[*top].label.is_some()),
                places,
                parents,
                tops,
                stood,
                scales: vec![NOT_SCALED_YET; count],
                sizes: vec![Sizes::default(); count],
                laying,
                went_by,
                looked_at,
                opened,
                was_carrying,
                ..Before::default()
            },
            briefly: shown.iter().map(|shown| shown.briefly()).collect(),
            shown,
            ..Self::default()
        };

        let mut changed = Vec::new();

        for block in 0..count {
            let now = &self.shown[block];
            let Some(before) = places_before.get(&now.of).copied() else {
                changed.push(block);

                continue;
            };

            self.mirrors[block] = was.mirrors.get(before).copied().unwrap_or_default();
            self.blocks[block].shape = was.blocks[before].shape;
            self.before.scales[block] = mem::replace(&mut scales_before[before], NOT_SCALED_YET);
            self.before.sizes[block] =
                mem::take(&mut sizes_before[before]).with_children_numbered_anew();

            let is_shown_alike =
                Arc::ptr_eq(now, &was.shown[before]) || **now == *was.shown[before];
            let holds_alike = was.blocks[before]
                .children
                .iter()
                .map(|child| was.shown[*child].of)
                .eq(self.blocks[block]
                    .children
                    .iter()
                    .map(|child| self.shown[*child].of));

            if !is_shown_alike || !holds_alike {
                changed.push(block);
            }
        }

        for block in changed {
            self.shapes(block);
            self.before.forgets(block);
        }
    }

    fn is_rearranged(&mut self, raised: Vec<Raised>, lifted: Option<Ordered>, runs_left: bool) {
        let first = self.before.stood.len() + usize::from(lifted.is_some());

        self.before.of_the_raised = raised
            .iter()
            .zip(first..)
            .map(|(raised, top)| {
                let top = Ordered {
                    block: raised.block,
                    top,
                    closes: false,
                };

                in_order(&self.blocks, &self.shown, [top].into_iter(), lifted)
            })
            .collect();
        self.raised = raised;
        self.order = in_drawn_order(
            &self.before.before_any_is_raised,
            &self.before.of_the_raised,
            lifted.map(|lifted| lifted.top),
        );

        let mirrors = those_that_mirror(runs_left, &self.blocks, &self.shown, &self.order);

        for block in 0..mirrors.len() {
            if mirrors[block] != self.mirrors[block] {
                self.before.forgets(block);
            }
        }

        self.mirrors = mirrors;
    }

    fn is_scaled(&mut self, whole: Scale) -> bool {
        let mut scales = vec![whole; self.blocks.len()];
        let mut is_another_shape = false;

        for Ordered { block, top, .. } in &self.before.before_any_is_raised {
            if let Some(top) = self.before.stood.get(*top) {
                scales[*block] = whole.times(top.stands.share_of_its_size);
            }
        }

        for (block, scale) in scales.into_iter().enumerate() {
            if self.before.scales[block] != scale {
                self.before.scales[block] = scale;
                self.before.forgets(block);
                self.shapes(block);
                is_another_shape = true;
            }
        }

        is_another_shape
    }

    fn settles_its_widths(&mut self) {
        let on_the_screen: Vec<usize> = self
            .before
            .stood
            .iter()
            .filter(|top| matches!(top.at, StandsAt::TheScreen))
            .map(|top| top.block)
            .collect();
        let parents_first: Vec<usize> = self.opened().map(|ordered| ordered.block).collect();
        let before: Vec<Shape> = self.blocks.iter().map(|block| block.shape).collect();

        for block in &mut self.blocks {
            block.shape.is_given_a_width = false;
            block.shape.holds_rows_that_turn = false;
            block.shape.heeds_the_room_down = false;
        }

        settles_widths(&mut self.blocks, on_the_screen, &parents_first);

        for (block, before) in before.iter().enumerate() {
            if !self.blocks[block].shape.is_sized_as(before) {
                self.before.forgets(block);
            }
        }
    }
}

impl Interface {
    #[cfg(test)]
    pub(super) fn forgets_what_it_kept(&mut self) {
        self.gathered = None;
    }

    #[cfg(test)]
    pub(super) fn holds_at_most(&mut self, world: &mut World, most: usize) {
        let mut gathered = Box::new(Gathered::new(world));

        gathered.holds_at_most(most);

        self.gathered = Some(gathered);
        self.laid = Laid::default();
    }

    pub(super) fn lays_all_out(&mut self, world: &mut World, size: [u32; 2], eye: Eye<'_>) {
        let gathered = self
            .gathered
            .take()
            .filter(|gathered| gathered.is_of(world));
        let mut gathered = gathered.unwrap_or_else(|| {
            self.laid = Laid::default();

            Box::new(Gathered::new(world))
        });

        let speech = world
            .get_resource::<Speech>()
            .unwrap_or_else(|| gathered.unspoken())
            .clone();
        let news = gathered.gathers(
            world,
            &Knows {
                speech: &speech,
                typing: self.typing.as_ref(),
                unseen: &self.unseen,
                followed: &self.followed,
                sees: self.sees,
                has_its_values: self.has_its_values,
            },
        );

        if news.is_any {
            self.unworn.knows(world, gathered.unworn());
        }

        self.knows_what_is_unsaid(news.unsaid);
        self.newly_left_out = news.left_out.or(self.newly_left_out);
        self.writes_at = None;

        let mut laid = mem::take(&mut self.laid);

        let mut taken = laid.takes(news.changed);

        let is_another_tree = taken.is_another_tree
            || news.is_another_tree
            || laid.before.looked_at != self.looked_at && !laid.offered.is_empty();

        if is_another_tree {
            let mut tree = gathered.tree(world, &self.looked_at);

            self.amiss.knows(mem::take(&mut tree.amiss));
            laid.grows_anew(tree);
        }

        self.gathered = Some(gathered);
        laid.before.looked_at.clone_from(&self.looked_at);

        let stands_otherwise = is_another_tree || laid.before.has_labels;
        let tops = stands_otherwise.then(|| standing(world, &laid.shown, &laid.before.tops, eye));
        let is_another_order = is_another_tree
            || laid.is_empty()
            || tops.as_ref().is_some_and(|tops| {
                let blocks =
                    |tops: &[Top]| -> Vec<usize> { tops.iter().map(|top| top.block).collect() };

                blocks(tops) != blocks(&laid.before.stood)
            });
        let is_moved = tops.as_ref().is_some_and(|tops| *tops != laid.before.stood);

        if let Some(tops) = tops {
            laid.before.stood = tops;
        }

        if laid.before.stood.is_empty() {
            laid.is_emptied();
            self.laid = laid;
            self.buttons.clear();
            self.lists.clear();
            self.kept.clear();
            self.lets_go_of_what_is_gone();

            return;
        }

        let faces = &mut self.pen.get_or_insert_default().faces;

        faces.another_frame();
        faces.follow_the_fonts_of(speech.fonts());
        self.rests.comes_to(self.over);

        let goes_by = GoesBy::of(self, size, speech.runs_left());
        let went_by = laid.before.went_by.take();
        let lifts = self
            .carried
            .as_ref()
            .and_then(|carried| laid.before.places.get(&carried.of).copied());
        let lifted = lifts.map(|block| Ordered {
            block,
            top: laid.before.stood.len(),
            closes: false,
        });
        let is_another_order = is_another_order || lifts != laid.before.lifts;

        laid.before.lifts = lifts;

        if is_another_order {
            let tops = laid
                .before
                .stood
                .iter()
                .enumerate()
                .map(|(index, top)| Ordered {
                    block: top.block,
                    top: index,
                    closes: false,
                });

            laid.before.before_any_is_raised = in_order(&laid.blocks, &laid.shown, tops, lifted);
        }

        let raised = Raises {
            opened: &self.opened,
            looked_at: &self.looked_at,
            rests: self.rests.while_nothing_is_done(
                self.carried.is_some()
                    || self.dragging.is_some()
                    || self.barred.is_some()
                    || self.typing.is_some(),
            ),
        }
        .raised(
            &laid.hung,
            (&laid.blocks, &laid.shown),
            &laid.before.before_any_is_raised,
        );
        let is_rearranged = is_another_order
            || raised != laid.raised
            || went_by
                .as_ref()
                .is_none_or(|went_by| went_by.runs_left != goes_by.runs_left);

        if is_rearranged {
            laid.is_rearranged(raised, lifted, goes_by.runs_left);
        }

        let is_scaled_alike = went_by
            .as_ref()
            .is_some_and(|went_by| went_by.whole() == goes_by.whole());

        if is_rearranged || is_moved || !is_scaled_alike {
            taken.is_another_shape |= laid.is_scaled(goes_by.whole());
        }

        if is_rearranged || taken.is_another_shape {
            laid.settles_its_widths();
        }

        if is_rearranged
            || went_by
                .as_ref()
                .is_none_or(|went_by| went_by.pictures != goes_by.pictures)
        {
            self.asks_for_the_pictures_of(&laid);
        }

        if went_by
            .as_ref()
            .is_none_or(|went_by| !went_by.sizes_alike(&goes_by))
        {
            laid.before.sizes.iter_mut().for_each(Sizes::forget);
        }

        let is_laid_anew =
            is_rearranged || is_moved || taken.is_any || went_by.as_ref() != Some(&goes_by);

        if is_laid_anew {
            self.lays(&mut laid, &goes_by, lifted);
            laid.keeping = laid.keepers();
        }

        laid.before.went_by = Some(goes_by);
        laid.backs_its_words = self.backs_its_words;
        self.laid = laid;

        self.lets_go_of_what_is_closed();

        if self.carried.as_ref().is_some_and(|carried| {
            self.laid
                .block_of(carried.of)
                .is_some_and(|block| !self.laid.is_left_to_reach(block))
        }) {
            self.gives_up_what_is_carried();
        }

        self.laid.leads_as_worked_out &= !is_laid_anew
            && self.laid.before.opened == self.opened
            && self.laid.before.was_carrying == self.carried.is_some();

        if !self.laid.leads_as_worked_out {
            self.works_out_what_it_leads_to();
        }

        self.settles_who_keeps();
        self.lets_go_of_what_is_gone();
        self.keeps_the_caret_in_sight();
        self.finds_where_its_rows_begin();
    }

    fn works_out_what_it_leads_to(&mut self) {
        let is_carrying = self.carried.is_some();

        if is_carrying {
            self.buttons = self.laid.places().collect();
            self.lists.clear();
        } else {
            let innermost = self.laid.innermost_that_keeps(&self.opened);

            self.buttons.clear();
            self.buttons.extend(self.laid.buttons().filter(|button| {
                !self.laid.is_hidden(button)
                    && self.laid.faded[button.block] > 0.0
                    && self.laid.is_reached(button.block, innermost)
            }));
            self.lists = self
                .laid
                .lists_without(&self.buttons)
                .into_iter()
                .filter(|list| self.laid.is_reached(list.block, innermost))
                .collect();
        }

        self.laid.before.was_carrying = is_carrying;
        self.laid.before.opened.clone_from(&self.opened);
        self.laid.leads_as_worked_out = true;
    }

    fn asks_for_the_pictures_of(&mut self, laid: &Laid) {
        for ordered in &laid.order {
            let shown = &laid.shown[ordered.block];

            if let Some(picture) = shown.picture.as_ref().filter(|_| shown.eye.is_none()) {
                self.pictures.asks_for(&picture.file);
            }
        }
    }

    fn lays(&mut self, laid: &mut Laid, goes_by: &GoesBy, lifted: Option<Ordered>) {
        let (whole, room) = (goes_by.whole(), goes_by.room());
        let grows = goes_by.grows();
        let is_larger = grows.is_some();
        let count = laid.blocks.len();

        let Laid {
            blocks,
            shown,
            mirrors,
            raised,
            order,
            before,
            rects,
            rows,
            scales,
            faded,
            ..
        } = laid;
        let as_laid = &before.scales;
        let pictures = &self.pictures;
        let faces = &mut self.pen.get_or_insert_default().faces;

        before.laying = before.laying.wrapping_add(1);

        let mut faded = filled_anew(mem::take(faded), 1.0, count);
        let mut scales = mem::take(scales);

        scales.clone_from(as_laid);

        let mut tops = before.stood.clone();
        let mut laying = Laying {
            blocks,
            grows,
            sizes: &mut before.sizes,
            laying: before.laying,
            words: |block: usize, room: f32, letters: Letters| {
                let shown = &shown[block];
                let scale = match letters {
                    Letters::AsAuthored => as_laid[block].as_authored(),
                    Letters::Larger => as_laid[block],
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
                    Does::Type(written) if written.is_of_lines() => [0.0; 2],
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
            rects: filled_anew(mem::take(rects), Rect::default(), count),
            scrolled: BTreeMap::new(),
            rows: filled_anew(mem::take(rows), None, count),
        };

        for top in &mut tops {
            match &top.at {
                StandsAt::TheScreen => laying.lay_over(
                    top.block,
                    Rect {
                        at: [0.0; 2],
                        size: room,
                    },
                ),
                StandsAt::APoint(at) => laying.lay_at(top.block, *at, room),

                StandsAt::ItsEdge(aim) => {
                    top.stands.held_toward = laying.lay_on_screen(top.block, aim, room);

                    if top.stands.held_toward.is_some() {
                        top.stands.ahead = None;
                    }
                }

                StandsAt::AButton => {}
            }
        }

        let mut settles = Settles {
            blocks,
            shown,
            mirrors,
            eased: &self.eased,
            faded: &mut faded,
            screen: room,
        };
        let lifts = goes_by.clears.and_then(|(typed_in, taken_below)| {
            let (field, root) = typed_in_at(&before.before_any_is_raised, shown, &tops, typed_in)?;

            Some(Lifts {
                field,
                root,
                clear_to: room[1] - taken_below - whole.pixels(ABOVE_WHAT_TAKES_ROOM),
            })
        });

        settles.all_of(
            (&before.before_any_is_raised, &tops),
            lifts,
            (&mut laying.rects, &mut scales, &mut laying.scrolled),
        );

        let mut stands: Vec<Stands> = tops.iter().map(|top| top.stands).collect();

        if lifted.is_some() {
            stands.push(Stands {
                opacity: SEEN_THROUGH_WHILE_CARRIED,
                ..ON_THE_SCREEN
            });
        }

        let mut top_of = vec![None; if raised.is_empty() { 0 } else { count }];

        if !raised.is_empty() {
            for ordered in order.iter() {
                top_of[ordered.block] = Some(ordered.top);
            }
        }

        for (raised, order) in raised.iter().zip(&before.of_the_raised) {
            let Raised { from, block, .. } = *raised;
            let of = laying.rects[from];

            laying.lay_beside(block, &of, raised.leans(shown, mirrors[from]), room);

            let top = Top {
                block,
                at: StandsAt::AButton,
                metres: 0.0,
                stands: Stands {
                    opacity: top_of[from]
                        .and_then(|top: usize| stands.get(top))
                        .map_or(1.0, |stands| stands.opacity)
                        * settles.faded[from],
                    ..ON_THE_SCREEN
                },
            };

            stands.push(top.stands);
            settles.all_of(
                (order, &[top]),
                None,
                (&mut laying.rects, &mut scales, &mut laying.scrolled),
            );
        }

        let Laying {
            mut rects,
            mut scrolled,
            rows,
            ..
        } = laying;

        if let Some((lifted, carried)) = lifted.zip(self.carried.as_ref()) {
            let over = self
                .over
                .and_then(|over| before.places.get(&over))
                .map(|over| rects[*over]);
            let by = carried.moves(&rects[lifted.block], over.as_ref(), whole.a_unit);

            Moved {
                blocks,
                rects: &mut rects,
                scales: &mut scales,
                scrolled: &mut scrolled,
            }
            .moves_by_pixels(lifted.block, by);
        }

        let lifted = lifted.map(|lifted| lifted.block);

        within(
            &mut laid.within,
            (blocks, order),
            &scrolled,
            (raised, &rects, lifted),
        );

        laid.scales = scales;
        laid.rects = rects;
        laid.scrolled = scrolled;
        laid.rows = rows;
        laid.tops = stands;
        laid.faded = faded;
        laid.lifted = lifted;
        laid.screen = room;
    }
}

fn standing(world: &World, shown: &[Arc<Shown>], tops: &[usize], eye: Eye<'_>) -> Vec<Top> {
    let mut labels = Vec::new();
    let mut on_the_screen = Vec::new();

    for block in tops {
        let shown = &shown[*block];
        let labelled = shown.label.as_ref().zip(world.get::<Standing>(shown.of));

        let Some((label, standing)) = labelled else {
            on_the_screen.push(Top {
                block: *block,
                at: StandsAt::TheScreen,
                metres: 0.0,
                stands: ON_THE_SCREEN,
            });

            continue;
        };
        let Some(seen) = eye(standing.at.to_array()) else {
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
    shown: &[Arc<Shown>],
    tops: &[Top],
    typed_in: Option<Entity>,
) -> Option<(usize, usize)> {
    let typed_in = typed_in?;

    order
        .iter()
        .find(|ordered| !ordered.closes && shown[ordered.block].of == typed_in)
        .map(|ordered| (ordered.block, tops[ordered.top].block))
}

fn in_order(
    blocks: &[Block],
    shown: &[Arc<Shown>],
    tops: impl DoubleEndedIterator<Item = Ordered>,
    lifted: Option<Ordered>,
) -> Vec<Ordered> {
    let mut order = Vec::new();
    let mut left: Vec<(Ordered, usize)> = tops.rev().map(|ordered| (ordered, 0)).collect();
    let mut lifted = lifted;
    let mut is_lifted = false;

    loop {
        let Some((ordered, depth)) = left.pop() else {
            let Some(lifted) = lifted.take_if(|_| is_lifted) else {
                break;
            };

            left.push((lifted, 0));

            continue;
        };
        let Ordered { block, top, .. } = ordered;

        if lifted.is_some_and(|lifted| lifted.block == block) && !is_lifted {
            is_lifted = true;

            continue;
        }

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

fn in_drawn_order(
    order: &[Ordered],
    of_the_raised: &[Vec<Ordered>],
    the_lifted: Option<usize>,
) -> Vec<Ordered> {
    let is_lifted = |ordered: &&Ordered| Some(ordered.top) == the_lifted;
    let all = || order.iter().chain(of_the_raised.iter().flatten());

    all()
        .filter(|ordered| !is_lifted(ordered))
        .chain(all().filter(is_lifted))
        .copied()
        .collect()
}

fn filled_anew<T: Clone>(mut all: Vec<T>, with: T, count: usize) -> Vec<T> {
    all.clear();
    all.resize(count, with);

    all
}

struct Lifts {
    field: usize,
    root: usize,
    clear_to: f32,
}

struct Settles<'a> {
    blocks: &'a [Block],
    shown: &'a [Arc<Shown>],
    mirrors: &'a [bool],
    eased: &'a BTreeMap<Entity, Eased>,
    faded: &'a mut [f32],
    screen: [f32; 2],
}

type WhereItLies<'a> = (
    &'a mut Vec<Rect>,
    &'a mut Vec<Scale>,
    &'a mut BTreeMap<usize, Scrolled>,
);

impl Settles<'_> {
    fn all_of(
        &mut self,
        (order, tops): (&[Ordered], &[Top]),
        lifts: Option<Lifts>,
        (rects, scales, scrolled): WhereItLies<'_>,
    ) {
        let mut moved = Moved {
            blocks: self.blocks,
            rects,
            scales,
            scrolled,
        };

        let faded = moved.eased(self.shown, order, self.eased);

        for Ordered { block, .. } in order {
            self.faded[*block] = faded[*block];
        }

        if let Some(Lifts {
            field,
            root,
            clear_to,
        }) = lifts
        {
            moved.lifts(field, root, clear_to);
        }

        Mirrored {
            blocks: self.blocks,
            mirrors: self.mirrors,
            rects,
            scrolled,
        }
        .lays(order, tops, self.screen);
    }
}

fn within(
    within: &mut Vec<Within>,
    (blocks, order): (&[Block], &[Ordered]),
    scrolled: &BTreeMap<usize, Scrolled>,
    (raised, rects, lifted): (&[Raised], &[Rect], Option<usize>),
) {
    within.clear();
    within.resize(blocks.len(), Within::default());

    let raised: BTreeSet<usize> = raised.iter().map(|raised| raised.block).collect();

    for Ordered { block, .. } in order.iter().filter(|ordered| !ordered.closes) {
        if lifted == Some(*block) {
            within[*block].cut = None;
            within[*block].list = None;
            within[*block].rounded_by = None;
        }

        let own = within[*block];

        let of_children = match scrolled.get(block) {
            Some(scrolled) => Within {
                cut: Some(scrolled.inside.cut_to(own.cut.as_ref())),
                list: Some(*block),
                above: Some(*block),
                rounded_by: Some(*block),
            },
            None if raised.contains(block) => Within {
                cut: Some(rects[*block]),
                list: None,
                above: Some(*block),
                rounded_by: None,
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
}
