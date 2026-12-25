use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use bevy_ecs::{
    entity::{Entity, EntityHashMap},
    hierarchy::ChildOf,
    world::World,
};
use laurus_scene::{DEEPEST, Id, Known};

use super::Shown;
use crate::{
    amiss::Amiss,
    emphasis::Emphasised,
    parts::{Alternative, Choice},
    worn::Wearer,
};

#[derive(Clone, Debug, Default)]
pub(super) struct Offered {
    pub options: Vec<Offer>,
    pub chosen: Option<usize>,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Offer {
    pub of: Entity,
    pub block: usize,
    pub page: Option<usize>,
}

impl Offered {
    pub fn turns_pages(&self) -> bool {
        self.options.iter().any(|offer| offer.page.is_some())
    }

    fn chosen(&self) -> Option<&Offer> {
        self.options.get(self.chosen?)
    }
}

pub(super) fn choice_above(world: &World, of: Entity) -> Option<Entity> {
    let mut below = of;

    for _ in 0..DEEPEST {
        below = world.get::<ChildOf>(below)?.parent();

        if world.get::<Choice>(below).is_some() {
            return Some(below);
        }
    }

    None
}

fn page_of(
    world: &World,
    (of, option): (Entity, &Alternative),
    places: &EntityHashMap<usize>,
    amiss: &mut BTreeSet<Amiss>,
) -> Option<usize> {
    if option.opens.is_empty() {
        return None;
    }

    let page = Id::new(&option.opens)
        .and_then(|id| {
            world
                .get_resource::<Known>()?
                .found_from(world.get::<Id>(of), &id)
        })
        .and_then(|page| places.get(&page).copied());

    if page.is_none() {
        amiss.insert(Amiss::OpensNothing {
            option: Wearer::of(world, of),
            opens: option.opens.clone(),
        });
    }

    page
}

fn settled(
    world: &World,
    choice: Entity,
    offered: &mut Offered,
    shown: &[Arc<Shown>],
) -> Option<Amiss> {
    let chosen = world.get::<Choice>(choice)?.chosen.clone();
    let means_it = |offer: &Offer| {
        shown[offer.block]
            .option
            .as_ref()
            .is_some_and(|option| !chosen.is_empty() && option.means == chosen)
    };

    let mut meant = offered
        .options
        .iter()
        .enumerate()
        .filter(|(_, offer)| means_it(offer))
        .map(|(index, _)| index);

    offered.chosen = meant.next();

    let choice = || Wearer::of(world, choice);

    if meant.next().is_some() {
        return Some(Amiss::SeveralMeanIt {
            choice: choice(),
            chosen,
        });
    }

    if offered.chosen.is_some() {
        return None;
    }

    offered.chosen = offered
        .options
        .iter()
        .position(|offer| offer.page.is_some() && shown[offer.block].panel.shown);

    (!chosen.is_empty()).then(|| Amiss::NoneMeansIt {
        choice: choice(),
        chosen,
    })
}

fn first_words(
    block: usize,
    shown: &[Arc<Shown>],
    children: &[Vec<usize>],
) -> Option<(String, Emphasised, Option<String>)> {
    let mut left = vec![block];

    while let Some(block) = left.pop() {
        let one = &shown[block];

        if let Some(words) = one.words.as_ref().filter(|words| !words.says.is_empty()) {
            return Some((
                words.says.clone(),
                one.emphasised.clone(),
                one.aloud.clone(),
            ));
        }

        left.extend(children[block].iter().rev());
    }

    None
}

pub(super) fn offered(
    (world, looked_at): (&World, &BTreeSet<Entity>),
    walk: &[usize],
    children: &[Vec<usize>],
    places: &EntityHashMap<usize>,
    shown: &mut [Arc<Shown>],
) -> (BTreeMap<Entity, Offered>, BTreeSet<Amiss>) {
    let mut offered: BTreeMap<Entity, Offered> = shown
        .iter()
        .filter(|one| one.is_a_choice)
        .map(|one| (one.of, Offered::default()))
        .collect();
    let mut amiss = BTreeSet::new();

    for block in walk {
        let one = &shown[*block];

        let Some(option) = one.option.as_ref().filter(|_| one.button.is_some()) else {
            continue;
        };
        let Some(choice) = choice_above(world, one.of) else {
            continue;
        };
        let page = page_of(world, (one.of, option), places, &mut amiss);

        offered.entry(choice).or_default().options.push(Offer {
            of: one.of,
            block: *block,
            page,
        });
    }

    for (choice, offered) in &mut offered {
        amiss.extend(settled(world, *choice, offered, shown));

        let looked_into = offered.options.iter().position(|offer| {
            offer
                .page
                .is_some_and(|page| looked_at.contains(&shown[page].of))
        });

        offered.chosen = looked_into.or(offered.chosen);
    }

    is_shown_as_chosen(&offered, children, places, shown);

    (offered, amiss)
}

fn is_shown_as_chosen(
    offered: &BTreeMap<Entity, Offered>,
    children: &[Vec<usize>],
    places: &EntityHashMap<usize>,
    shown: &mut [Arc<Shown>],
) {
    let pages = offered
        .values()
        .flat_map(|offered| offered.options.iter().filter_map(|offer| offer.page));
    let open: BTreeSet<usize> = offered
        .values()
        .filter_map(|offered| offered.chosen()?.page)
        .collect();

    for page in pages.filter(|page| !open.contains(page)) {
        Arc::make_mut(&mut shown[page]).panel.shown = false;
    }

    for (choice, offered) in offered {
        let Some(chosen) = offered.chosen().map(|offer| offer.block) else {
            continue;
        };

        Arc::make_mut(&mut shown[chosen]).is_chosen = true;

        let Some(said) = places
            .get(choice)
            .copied()
            .filter(|choice| shown[*choice].button.is_some() && shown[*choice].words.is_some())
        else {
            continue;
        };

        if let Some((says, emphasised, aloud)) = first_words(chosen, shown, children) {
            let said = Arc::make_mut(&mut shown[said]);

            said.emphasised = emphasised;
            said.aloud = aloud;

            if let Some(words) = &mut said.words {
                words.says = says;
            }
        }
    }
}
