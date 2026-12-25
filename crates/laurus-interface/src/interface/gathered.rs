use std::{
    cell::RefCell,
    cmp::Ordering,
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use bevy_ecs::{
    entity::{Entity, EntityHashMap, EntityHashSet},
    hierarchy::ChildOf,
    world::World,
};
use laurus_scene::{Id, MadeFrom, Order};

use super::{
    Does, Shown, Typing,
    beside::Hung,
    choosing::{Offered, offered},
    left_out::{Hanging, LeftOut, MOST_BLOCKS, left_out},
    noticed::{Notices, Parts},
};
use crate::{
    amiss::Amiss,
    marked::{Colours, Marking, Named as Colouring},
    parts::{Bar, Field, Followed, Panel, Picture, Words},
    speech::{
        Lack, Speech, Unsaid,
        given::{Values, values_read},
        keys::{Keys, KeysOf, Named, Shows, marked_within, named_within},
    },
    typed::{Composed, Written},
    worn::{Sees, Unworn, Worn},
};

pub(super) struct Knows<'a> {
    pub typing: Option<&'a Typing>,
    pub unseen: &'a BTreeSet<Id>,
    pub followed: &'a BTreeMap<Entity, Followed>,
    pub speech: &'a Speech,
    pub sees: Sees,
    pub has_its_values: bool,
}

impl Knows<'_> {
    fn composed(&self) -> Option<(Entity, usize, Composed)> {
        let typing = self.typing?;

        Some((typing.of, typing.caret.at, typing.composed.clone()?))
    }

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
        (marking, unsaid): (Option<&mut Marking<'_>>, &mut Vec<Unsaid>),
    ) -> (String, Named) {
        let mut marking = marking;

        let answer = self
            .speech
            .says_marked(key, values, keys, marking.as_deref_mut());

        unsaid.extend(answer.lacks.into_iter().map(|lacks| Unsaid {
            key: key.to_owned(),
            lacks,
        }));

        answer.says.map_or_else(
            || {
                let says = if otherwise.is_empty() { key } else { otherwise };

                as_written(says.to_owned(), keys, marking)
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
        if !words.marked {
            return self.words_said(of, words, keys, (None, unsaid));
        }

        let colours = Colours::read(&words.colours).unwrap_or_else(|| {
            unsaid.push(Unsaid {
                key: words.key.clone(),
                lacks: Lack::NoColours,
            });

            Colours::default()
        });
        let mut marking = Marking::over(Colouring::These(&colours));
        let key = words.key.clone();

        let said = self.words_said(of, words, keys, (Some(&mut marking), unsaid));

        unsaid.extend(marking.wrong.into_iter().map(|mark| Unsaid {
            key: key.clone(),
            lacks: Lack::Mark { mark },
        }));

        said
    }

    fn words_said(
        &self,
        of: Entity,
        words: Words,
        keys: KeysOf<'_>,
        (marking, unsaid): (Option<&mut Marking<'_>>, &mut Vec<Unsaid>),
    ) -> (Words, Named) {
        let followed = self.followed.get(&of);
        let writes = followed.and_then(|followed| followed.says.as_deref());
        let given = followed.and_then(|followed| followed.given.clone());

        if words.key.is_empty() {
            let says = writes.map_or_else(|| words.says.clone(), str::to_owned);
            let (says, named) = as_written(says, keys, marking);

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

        let (says, named) =
            self.looked_up(&words.key, (&values, keys), &words.says, (marking, unsaid));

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
            as_written(otherwise.to_owned(), keys, None)
        } else {
            self.looked_up(key, (&Values::new(), keys), otherwise, (None, unsaid))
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

fn as_written(
    says: String,
    keys: KeysOf<'_>,
    marking: Option<&mut Marking<'_>>,
) -> (String, Named) {
    match marking {
        Some(marking) => marked_within(&says, keys, marking),
        None => named_within(&says, keys).unwrap_or((says, Named::default())),
    }
}

type StandsBy = Option<[Id; 2]>;
type Answers = BTreeMap<String, Option<Vec<Shows>>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Differs {
    Nowhere,
    WhereItLies,
    InItsSize,
    InTheTree,
}

pub(super) struct OneRead {
    shown: Arc<Shown>,
    id: Option<Id>,
    stands_by: StandsBy,
    above: Option<Entity>,
    made_from: Option<String>,
    styles: Option<Vec<Entity>>,
    keys: Vec<String>,
    unworn: Option<Unworn>,
}

#[derive(PartialEq, Eq)]
struct Climbed {
    above: Option<Entity>,
    made_from: Option<String>,
    id: Option<Id>,
}

struct ReadBy {
    speech: Speech,
    sees: Sees,
    unseen: BTreeSet<Id>,
    followed: BTreeMap<Entity, Followed>,
    composed: Option<(Entity, usize, Composed)>,
    has_its_values: bool,
}

pub(super) struct Gathered {
    notices: Notices,
    reads: EntityHashMap<OneRead>,
    climbed: EntityHashMap<Climbed>,
    heard: Answers,
    read_by: Option<ReadBy>,
    left_out: EntityHashSet,
    most: usize,
    unworn: BTreeSet<Unworn>,
    unspoken: Speech,
}

pub(super) struct Changed {
    pub of: Entity,
    pub was: Arc<Shown>,
    pub now: Arc<Shown>,
    pub differs: Differs,
}

#[derive(Default)]
pub(super) struct News {
    pub is_another_tree: bool,
    pub changed: Vec<Changed>,
    pub unsaid: Vec<Unsaid>,
    pub left_out: Option<LeftOut>,
    pub is_any: bool,
}

pub(super) struct Tree {
    pub shown: Vec<Arc<Shown>>,
    pub places: EntityHashMap<usize>,
    pub parents: Vec<Option<usize>>,
    pub children: Vec<Vec<usize>>,
    pub tops: Vec<usize>,
    pub hung: Vec<Hung>,
    pub offered: BTreeMap<Entity, Offered>,
    pub amiss: BTreeSet<Amiss>,
}

pub(super) fn stands_before(
    (rank, stands_by, of): (i32, &StandsBy, Entity),
    (other_rank, other_stands_by, other): (i32, &StandsBy, Entity),
) -> Ordering {
    rank.cmp(&other_rank)
        .then_with(|| stands_by.cmp(other_stands_by))
        .then_with(|| of.cmp(&other))
}

pub(super) fn gone_through<'a>(
    tops: &[usize],
    children: impl Fn(usize) -> &'a [usize],
) -> Vec<usize> {
    let mut left: Vec<usize> = tops.iter().rev().copied().collect();
    let mut walk = Vec::new();

    while let Some(block) = left.pop() {
        walk.push(block);
        left.extend(children(block).iter().rev());
    }

    walk
}

fn stands_by(world: &World, of: Entity) -> StandsBy {
    world
        .get::<Id>(of)
        .map(|id| Order::stands_by(world.get(of), id).map(Clone::clone))
}

fn parent_of(world: &World, of: Entity) -> Option<Entity> {
    world.get::<ChildOf>(of).map(ChildOf::parent)
}

fn file_made_from(world: &World, of: Entity) -> Option<String> {
    world.get::<MadeFrom>(of).map(|MadeFrom(file)| file.clone())
}

impl Climbed {
    fn of(world: &World, entity: Entity) -> Self {
        Self {
            above: parent_of(world, entity),
            made_from: file_made_from(world, entity),
            id: world.get::<Id>(entity).cloned(),
        }
    }
}

fn differing<'a, K: Ord + Copy, V: PartialEq>(
    one: &'a BTreeMap<K, V>,
    other: &'a BTreeMap<K, V>,
) -> impl Iterator<Item = K> + 'a {
    let gone = one.keys().filter(|key| !other.contains_key(key));
    let changed = other
        .iter()
        .filter(|(key, value)| one.get(key) != Some(value))
        .map(|(key, _)| key);

    gone.chain(changed).copied()
}

impl Shown {
    fn differs_from(&self, before: &Self) -> Differs {
        let Self {
            of: _,
            panel,
            words,
            emphasised,
            aloud,
            button,
            picture,
            eye,
            bar,
            label,
            does,
            scrolls,
            option,
            aside,
            drags,
            takes,
            is_a_choice,
            is_chosen,
            is_unseen,
        } = self;

        let is_the_file = |picture: &Option<Picture>, other: &Option<Picture>| {
            picture.as_ref().map(|picture| &picture.file)
                == other.as_ref().map(|picture| &picture.file)
        };

        let is_another_tree = button.is_some() != before.button.is_some()
            || words.is_some() != before.words.is_some()
            || !is_the_file(picture, &before.picture)
            || eye.is_some() != before.eye.is_some()
            || *label != before.label
            || std::mem::discriminant(does) != std::mem::discriminant(&before.does)
            || scrolls.is_some() != before.scrolls.is_some()
            || *option != before.option
            || *aside != before.aside
            || *is_a_choice != before.is_a_choice
            || *is_chosen != before.is_chosen;
        let is_another_size = *words != before.words
            || *emphasised != before.emphasised
            || *picture != before.picture
            || *eye != before.eye
            || *bar != before.bar
            || *does != before.does;
        let is_otherwise = *aloud != before.aloud
            || *button != before.button
            || *scrolls != before.scrolls
            || *drags != before.drags
            || *takes != before.takes
            || *is_unseen != before.is_unseen;

        let differs = if is_another_tree {
            Differs::InTheTree
        } else if is_another_size {
            Differs::InItsSize
        } else if is_otherwise {
            Differs::WhereItLies
        } else {
            Differs::Nowhere
        };

        differs.max(panel_differs(panel, &before.panel))
    }
}

fn panel_differs(panel: &Panel, before: &Panel) -> Differs {
    if panel == before {
        Differs::Nowhere
    } else if [panel.shown, panel.mirrors] != [before.shown, before.mirrors]
        || panel.rank != before.rank
    {
        Differs::InTheTree
    } else {
        Differs::WhereItLies
    }
}

impl OneRead {
    fn of(
        world: &World,
        knows: &Knows<'_>,
        parts: &Parts<'_, '_>,
        told: &dyn Fn(&str) -> Option<Vec<Shows>>,
    ) -> (Self, Vec<Unsaid>) {
        let (of, shown, of_the_scene, beside) = parts;
        let (panel, words, picture, eye, bar, _, choice) = shown;
        let (id, order, made_from, above, wears, _, emphasised) = of_the_scene;
        let (button, label, tick, slider, field, scrolls, option, aside, drags, takes) = beside;

        let of = *of;
        let id = id.as_deref();
        let authored = words.as_deref();
        let is_a_choice = choice.is_some();
        let asked = RefCell::new(Vec::new());
        let keys = |name: &str| {
            asked.borrow_mut().push(name.to_owned());

            told(name)
        };
        let mut unsaid = Vec::new();

        let (worn, unworn) = Worn::by(world, of, knows.sees);
        let button = worn.over_any(button.as_deref());

        let option = worn.over_any(option.as_deref());
        let says_what_is_chosen = is_a_choice && button.is_some();
        let words = worn.over_any(authored);
        let does = if let Some(tick) = tick.as_deref() {
            Does::Tick(worn.over(tick))
        } else if let Some(slider) = slider.as_deref() {
            Does::Slide(worn.over(slider))
        } else if let Some(field) = field.as_deref() {
            let field = knows.field(worn.over(field), &keys, &mut unsaid);

            Does::Type(knows.written(of, &field, words.as_ref()))
        } else {
            option
                .as_ref()
                .filter(|option| button.is_some() && option.size > 0.0)
                .map_or(Does::Nothing, |option| Does::Offers(option.size))
        };

        let (words, named) = match &does {
            Does::Type(written) => (Some(written.words.clone()), Named::default()),
            _ => words
                .map(|words| knows.words(of, words, &keys, &mut unsaid))
                .filter(|(words, _)| says_what_is_chosen || !words.says.is_empty())
                .map(|(words, named)| (Some(words), named))
                .unwrap_or_default(),
        };

        let emphasised = emphasised
            .as_deref()
            .filter(|_| {
                let is_as_written =
                    |shown: &Words| authored.is_some_and(|authored| authored.says == shown.says);

                words.as_ref().is_some_and(is_as_written)
            })
            .cloned()
            .unwrap_or(named.emphasised);

        let eye = worn
            .over_any(eye.as_deref())
            .filter(|eye| !eye.of.is_empty());
        let picture = worn
            .over_any(picture.as_deref())
            .or_else(|| eye.as_ref().map(|_| Picture::default()))
            .filter(|picture| eye.is_some() || !picture.file.is_empty())
            .map(|picture| knows.picture(of, picture));
        let panel = panel
            .as_deref()
            .map_or_else(|| worn.over(&Panel::default()), |panel| worn.over(panel));

        let shown = Shown {
            of,
            emphasised,
            aloud: named.aloud,
            panel: knows.panel(panel, &keys, &mut unsaid),
            words,
            does,
            scrolls: worn.over_any(scrolls.as_deref()),
            option,
            aside: worn.over_any(aside.as_deref()),
            drags: worn.over_any(drags.as_deref()),
            takes: worn.over_any(takes.as_deref()),
            is_a_choice,
            is_chosen: false,
            is_unseen: id.is_some_and(|id| knows.unseen.contains(id)),
            button,
            picture,
            eye,
            bar: worn.over_any(bar.as_deref()).map(|bar| knows.bar(of, bar)),
            label: worn.over_any(label.as_deref()),
        };

        let read = Self {
            shown: Arc::new(shown),
            id: id.cloned(),
            stands_by: id.map(|id| Order::stands_by(order.as_deref(), id).map(Clone::clone)),
            above: above.as_deref().map(ChildOf::parent),
            made_from: made_from.as_deref().map(|MadeFrom(file)| file.clone()),
            styles: wears.as_ref().map(|_| worn.styles().collect()),
            unworn,
            keys: asked.into_inner(),
        };

        (read, unsaid)
    }

    fn differs_from(&self, before: &Self) -> Differs {
        let Self {
            shown,
            id,
            stands_by,
            above,
            made_from,
            styles: _,
            keys: _,
            unworn: _,
        } = self;

        let stands_otherwise = *id != before.id
            || *stands_by != before.stands_by
            || *above != before.above
            || *made_from != before.made_from;

        if stands_otherwise {
            Differs::InTheTree
        } else {
            shown.differs_from(&before.shown)
        }
    }

    fn wears_otherwise(&self, world: &World, sees: Sees) -> bool {
        self.styles.as_ref().is_some_and(|styles| {
            let (worn, unworn) = Worn::by(world, self.shown.of, sees);

            unworn != self.unworn || !worn.styles().eq(styles.iter().copied())
        })
    }
}

impl ReadBy {
    fn of(knows: &Knows<'_>) -> Self {
        let Knows {
            typing: _,
            unseen,
            followed,
            speech,
            sees,
            has_its_values,
        } = knows;

        Self {
            speech: (*speech).clone(),
            sees: *sees,
            unseen: (*unseen).clone(),
            followed: (*followed).clone(),
            composed: knows.composed(),
            has_its_values: *has_its_values,
        }
    }

    fn is_as_read_by(&mut self, knows: &Knows<'_>) {
        let Self {
            speech,
            sees,
            unseen,
            followed,
            composed,
            has_its_values,
        } = self;

        *has_its_values = knows.has_its_values;
        speech.clone_from(knows.speech);
        *sees = knows.sees;
        *composed = knows.composed();

        if unseen != knows.unseen {
            unseen.clone_from(knows.unseen);
        }

        if followed != knows.followed {
            followed.clone_from(knows.followed);
        }
    }
}

impl Gathered {
    pub fn new(world: &mut World) -> Self {
        Self {
            notices: Notices::new(world),
            reads: EntityHashMap::default(),
            climbed: EntityHashMap::default(),
            heard: Answers::new(),
            read_by: None,
            left_out: EntityHashSet::default(),
            most: MOST_BLOCKS,
            unworn: BTreeSet::new(),
            unspoken: Speech::default(),
        }
    }

    #[cfg(test)]
    pub const fn holds_at_most(&mut self, most: usize) {
        self.most = most;
    }

    pub fn is_of(&self, world: &World) -> bool {
        self.notices.is_of(world)
    }

    pub const fn unspoken(&self) -> &Speech {
        &self.unspoken
    }

    pub const fn unworn(&self) -> &BTreeSet<Unworn> {
        &self.unworn
    }

    pub fn bytes(&self) -> usize {
        self.notices.bytes()
            + self.reads.len() * (size_of::<OneRead>() + size_of::<Shown>())
            + self.climbed.len() * size_of::<Climbed>()
    }

    fn worn_otherwise(&self, world: &World, sees: Sees) -> impl Iterator<Item = Entity> {
        self.reads
            .iter()
            .filter(move |(_, read)| read.wears_otherwise(world, sees))
            .map(|(of, _)| *of)
    }

    fn told_otherwise(&self, knows: &Knows<'_>, stale: &mut EntityHashSet) {
        let Some(before) = &self.read_by else {
            return;
        };

        if before.unseen != *knows.unseen {
            stale.extend(self.reads.iter().filter_map(|(of, read)| {
                let is_unseen = read.id.as_ref().is_some_and(|id| knows.unseen.contains(id));

                (is_unseen != read.shown.is_unseen).then_some(*of)
            }));
        }

        if before.followed != *knows.followed {
            stale.extend(differing(&before.followed, knows.followed));
        }

        let composed = knows.composed();

        if before.composed != composed {
            stale.extend(
                [&before.composed, &composed]
                    .into_iter()
                    .flatten()
                    .map(|one| one.0),
            );
        }
    }

    fn named_otherwise(
        &mut self,
        told: impl Fn(&str) -> Option<Vec<Shows>>,
        stale: &mut EntityHashSet,
    ) {
        let mut names = BTreeSet::new();

        for (name, answer) in &mut self.heard {
            let now = told(name);

            if *answer != now {
                *answer = now;
                names.insert(name.as_str());
            }
        }

        if !names.is_empty() {
            stale.extend(
                self.reads
                    .iter()
                    .filter(|(_, read)| read.keys.iter().any(|key| names.contains(key.as_str())))
                    .map(|(of, _)| *of),
            );
        }
    }

    fn leaves_out(&mut self, world: &World) -> Option<LeftOut> {
        let all: Vec<Hanging> = self
            .notices
            .blocks()
            .map(|of| Hanging {
                of,
                rank: world.get::<Panel>(of).map_or(0, |panel| panel.rank),
                stands_by: stands_by(world, of),
            })
            .collect();
        let left = left_out(
            all,
            |of, places| held_by(world, parent_of(world, of), places),
            self.most,
        );
        let is_new = self.left_out.is_empty() && !left.is_empty();

        self.left_out = left;

        is_new.then(|| LeftOut {
            blocks: self.left_out.len(),
            most: self.most,
        })
    }

    pub fn gathers(&mut self, world: &World, knows: &Knows<'_>) -> News {
        let noticed = self.notices.looks(world);
        let told = world.get_resource::<Keys>().copied();
        let told = |name: &str| told.and_then(|Keys(told)| told(world, name));

        let climbs_otherwise = self
            .climbed
            .iter()
            .any(|(of, climbed)| Climbed::of(world, *of) != *climbed);
        let stands_otherwise =
            climbs_otherwise || !noticed.changed.is_empty() || !noticed.gone.is_empty();
        let is_read_anew = self.read_by.as_ref().is_none_or(|before| {
            before.speech != *knows.speech
                || before.sees != knows.sees
                || before.has_its_values != knows.has_its_values
        });

        let mut news = News {
            is_another_tree: climbs_otherwise
                || noticed.a_choice
                || self.read_by.is_none()
                || noticed.who_is_known && self.reads.values().any(|read| read.is_an_option()),
            ..News::default()
        };
        let mut gone = noticed.gone;
        let mut stale: EntityHashSet = noticed.changed.into_iter().collect();

        self.named_otherwise(told, &mut stale);

        if is_read_anew {
            stale.extend(self.notices.blocks());
        } else {
            self.told_otherwise(knows, &mut stale);

            if noticed.a_style {
                stale.extend(
                    self.reads
                        .iter()
                        .filter(|(_, read)| read.styles.is_some())
                        .map(|(of, _)| *of),
                );
            } else if noticed.who_is_known {
                stale.extend(self.worn_otherwise(world, knows.sees));
            }

            if stands_otherwise && !self.unworn.is_empty() {
                stale.extend(
                    self.reads
                        .iter()
                        .filter(|(_, read)| read.unworn.is_some())
                        .map(|(of, _)| *of),
                );
            }
        }

        if stands_otherwise || self.read_by.is_none() {
            let some_were_left_out = !self.left_out.is_empty();

            if self.notices.count_of_blocks() > self.most {
                news.left_out = self.leaves_out(world);
            } else {
                self.left_out.clear();
            }

            if some_were_left_out || !self.left_out.is_empty() {
                stale.extend(
                    self.notices
                        .blocks()
                        .filter(|of| !self.reads.contains_key(of)),
                );
            }

            gone.extend(&self.left_out);
        }

        match &mut self.read_by {
            Some(before) => before.is_as_read_by(knows),
            None => self.read_by = Some(ReadBy::of(knows)),
        }

        let mut has_unworn = false;
        let mut names_keys = false;

        for of in &gone {
            if let Some(read) = self.reads.remove(of) {
                has_unworn |= read.unworn.is_some();
                names_keys |= !read.keys.is_empty();
                news.is_another_tree = true;
            }
        }

        stale.retain(|of| !self.left_out.contains(of));

        for of in stale {
            let Some(parts) = self.notices.parts_of(world, of) else {
                continue;
            };
            let (mut now, unsaid) = OneRead::of(world, knows, &parts, &told);

            for key in &now.keys {
                if !self.heard.contains_key(key) {
                    self.heard.insert(key.clone(), told(key));
                }
            }

            news.unsaid.extend(unsaid);
            has_unworn |= now.unworn.is_some();

            let Some(before) = self.reads.get(&of) else {
                news.is_another_tree = true;
                self.reads.insert(of, now);

                continue;
            };
            let differs = now.differs_from(before);

            has_unworn |= before.unworn.is_some();
            names_keys |= before.keys != now.keys;

            match differs {
                Differs::Nowhere => now.shown = before.shown.clone(),
                Differs::InTheTree => news.is_another_tree = true,
                Differs::WhereItLies | Differs::InItsSize => {}
            }

            if differs != Differs::Nowhere {
                news.changed.push(Changed {
                    of,
                    was: before.shown.clone(),
                    now: now.shown.clone(),
                    differs,
                });
            }

            self.reads.insert(of, now);
        }

        if has_unworn {
            self.unworn = self
                .reads
                .values()
                .filter_map(|read| read.unworn.clone())
                .collect();
        }

        if names_keys {
            let named: BTreeSet<&str> = self
                .reads
                .values()
                .flat_map(|read| read.keys.iter().map(String::as_str))
                .collect();

            self.heard.retain(|name, _| named.contains(name.as_str()));
        }

        if news.is_another_tree {
            self.climbs(world);
        }

        news.is_any = stands_otherwise || has_unworn || is_read_anew;

        news
    }

    fn climbs(&mut self, world: &World) {
        self.climbed.clear();

        for read in self.reads.values() {
            let mut next = read.above;

            while let Some(above) = next.filter(|above| {
                !self.reads.contains_key(above) && !self.climbed.contains_key(above)
            }) {
                let climbed = Climbed::of(world, above);

                next = climbed.above;
                self.climbed.insert(above, climbed);
            }
        }
    }

    pub fn tree(&self, world: &World, looked_at: &BTreeSet<Entity>) -> Tree {
        let mut all: Vec<&OneRead> = self.reads.values().collect();

        all.sort_unstable_by(|one, other| {
            stands_before(
                (one.shown.panel.rank, &one.stands_by, one.shown.of),
                (other.shown.panel.rank, &other.stands_by, other.shown.of),
            )
        });

        let mut shown: Vec<Arc<Shown>> = all.iter().map(|read| read.shown.clone()).collect();
        let places: EntityHashMap<usize> = shown
            .iter()
            .enumerate()
            .map(|(block, shown)| (shown.of, block))
            .collect();
        let parents: Vec<Option<usize>> = all
            .iter()
            .map(|read| held_by(world, read.above, &places))
            .collect();

        let mut children = vec![Vec::new(); shown.len()];
        let mut tops = Vec::new();

        for (block, above) in parents.iter().enumerate() {
            match above {
                Some(above) => children[*above].push(block),
                None => tops.push(block),
            }
        }

        let has_choices = shown
            .iter()
            .any(|one| one.is_a_choice || one.option.is_some());

        let (offered, amiss) = if has_choices {
            let walk = gone_through(&tops, |block| &children[block]);

            offered((world, looked_at), &walk, &children, &places, &mut shown)
        } else {
            Default::default()
        };

        let hung = hung(&mut children, &mut shown);

        for children in &mut children {
            children.retain(|child| shown[*child].panel.shown);
        }

        tops.retain(|top| shown[*top].panel.shown);

        Tree {
            shown,
            places,
            parents,
            children,
            tops,
            hung,
            offered,
            amiss,
        }
    }
}

impl OneRead {
    fn is_an_option(&self) -> bool {
        self.shown.option.is_some()
    }
}

fn held_by(
    world: &World,
    mut above: Option<Entity>,
    places: &EntityHashMap<usize>,
) -> Option<usize> {
    loop {
        let entity = above?;

        if let Some(place) = places.get(&entity) {
            return Some(*place);
        }

        above = world
            .get::<MadeFrom>(entity)
            .and_then(|_| parent_of(world, entity));
    }
}

fn hung(children: &mut [Vec<usize>], shown: &mut [Arc<Shown>]) -> Vec<Hung> {
    let mut hung = Vec::new();

    for (from, children) in children.iter_mut().enumerate() {
        if shown[from].button.is_none() {
            continue;
        }

        children.retain(|block| {
            let Some(aside) = &shown[*block].aside else {
                return true;
            };

            let sign = aside.sign;

            if aside.comes_once_chosen() && sign > 0.0 && matches!(shown[from].does, Does::Nothing)
            {
                Arc::make_mut(&mut shown[from]).does = Does::Opens(sign);
            }

            hung.push(Hung {
                from,
                block: *block,
            });

            false
        });
    }

    hung
}
