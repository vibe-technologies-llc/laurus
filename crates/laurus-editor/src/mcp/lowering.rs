use std::{
    collections::{BTreeMap, BTreeSet},
    mem,
    path::Path,
};

use glam::{DVec3, Vec3};
use laurus_platform::Size;
use laurus_render::{Plumbs, View};
use laurus_runtime::{Folders, Game, InThePlane, Leadsman, Reach, Scenario, SolidAsWritten, Stage};
use laurus_scene::{Id, Place, Standing};

use super::{
    held::{Halt, Open},
    refusal::{Refusal, Result},
    seeing::Seeing,
};
use crate::{
    document::{Document, Hand, Stood},
    in_the_plane::{Flatness, Shaped, flatness_of, gathered, let_down},
    moving::names_a_joint,
    panels::{
        settling::{CameDown, SETS_DOWN, came_down, falling},
        viewport::{where_it_stands, written_where_it_stands},
    },
    setting_down::{Falling, Fell, Leans, Sounding},
};

const METRES_LET_DOWN_FROM_ONE_PLACE: f64 = 30.0;
const METRES_TOO_FAR_TO_HAVE_SEEN_WELL: f64 = 20.0;
const MOST_TIMES_LET_DOWN: usize = 4;
const LOOKS_FROM_ABOVE_BY: f64 = 2.0;
const LEAST_LOOKED_AT_ACROSS: f64 = 0.5;
const FIELD: f32 = 0.35;
const ITS_OWN_HAND: Hand = Hand(0);
const SIZE: Size = Size {
    width: 1024,
    height: 1024,
};

#[derive(Debug, Default)]
pub struct Lowered {
    pub from_and_to: BTreeMap<Id, [Standing; 2]>,
    pub on_nothing: BTreeSet<Id>,
    pub without_a_place: BTreeSet<Id>,
}

#[derive(Default)]
pub struct StillSolid(Option<(u64, SolidAsWritten)>);

struct Unstaged<'a> {
    scenario: Scenario,
    path: &'a Path,
    folders: &'a Folders,
}

impl Shaped for Unstaged<'_> {
    fn outline(&self, id: &Id) -> Option<InThePlane> {
        self.scenario.in_the_plane(id)
    }

    fn reach(&self, id: &Id) -> Option<Reach> {
        self.scenario
            .reach_of_a_picture(id, self.path, self.folders)
    }
}

fn lowers_in_the_plane(
    document: &mut Document,
    folders: &Folders,
    (ids, leans): (&BTreeSet<Id>, Leans),
) -> Result<Lowered> {
    let mut lowered = Lowered::default();
    let path = document.path().to_owned();
    let mut scenario = Scenario::of_what_is_edited(
        &path,
        document.scene(),
        document.prefabs(),
        folders,
        Game::default(),
    )?;

    scenario.brings_the_shapes_of_models(&path, folders)?;

    let shaped = Unstaged {
        scenario,
        path: &path,
        folders,
    };
    let mut stood = Vec::new();

    for id in document.outermost(ids) {
        match written_where_it_stands(document, id.clone()) {
            Some(stands) => stood.push(stands),
            None => _ = lowered.without_a_place.insert(id),
        }
    }

    let gathered = gathered(document, &stood, &shaped);
    let fell = let_down(&gathered.cuts, &gathered.bearers, leans);
    let CameDown { to, lie_on_nothing } = came_down(&stood, &fell);

    for id in lie_on_nothing {
        lowered.lies_on_nothing(id);
    }

    for (from, fell) in stood.iter().zip(&fell) {
        if let Fell::ToWhereItStands(to) = *fell {
            lowered.goes(from, to);
        }
    }

    document.stand(SETS_DOWN, ITS_OWN_HAND, &to);

    Ok(lowered)
}

fn lowers_onto_what_is_solid(
    document: &mut Document,
    folders: &Folders,
    (still, ids): (&mut StillSolid, &BTreeSet<Id>),
) -> Result<Lowered> {
    let mut lowered = Lowered::default();
    let mut stood = Vec::new();

    for id in document.outermost(ids) {
        let stands = written_where_it_stands(document, id.clone())
            .filter(|_| !names_a_joint(&document.scene().entities[&id]));

        match stands {
            Some(stands) => stood.push(stands),
            None => _ = lowered.without_a_place.insert(id),
        }
    }

    if stood.is_empty() {
        return Ok(lowered);
    }

    let solid = still.of(document, folders)?;
    let falling: Vec<Falling> = stood
        .iter()
        .map(|stood| Falling {
            stands: stood.at,
            things: solid.things_with_all_below([&stood.id]),
            corners: solid.corners_of_what_is_solid([&stood.id]),
        })
        .collect();

    let sounding = Sounding::under(&falling, None, 0.0);
    let plumbs = Plumbs {
        number: 0,
        things: falling.iter().map(|one| one.things.clone()).collect(),
        lines: sounding.lines.clone(),
    };

    let fell = sounding.fell(&falling, &solid.sounds(&plumbs).met);
    let CameDown { to, lie_on_nothing } = came_down(&stood, &fell);

    for id in lie_on_nothing {
        lowered.lies_on_nothing(id);
    }

    for (from, fell) in stood.iter().zip(&fell) {
        if let Fell::ToWhereItStands(to) = *fell {
            lowered.goes(from, to);
        }
    }

    document.stand(SETS_DOWN, ITS_OWN_HAND, &to);
    still.follows(document, lowered.from_and_to.keys());

    Ok(lowered)
}

pub fn lets_down_as_written(
    (scene, document): (&str, &mut Document),
    folders: &Folders,
    (still, ids): (&mut StillSolid, &BTreeSet<Id>),
) -> Result<Lowered> {
    match flatness_of(document) {
        Flatness::FromAbove => Err(Refusal::NothingLiesUnderSeenFromAbove {
            scene: scene.to_owned(),
        }),

        Flatness::FromTheSide => document
            .as_one(|document| lowers_in_the_plane(document, folders, (ids, Leans::AsItStands))),

        Flatness::InSpace => lowers_onto_what_is_solid(document, folders, (still, ids)),
    }
}

impl StillSolid {
    fn of(&mut self, document: &Document, folders: &Folders) -> Result<&mut SolidAsWritten> {
        let revision = document.revision();
        let kept = self.0.take().filter(|(of, _)| *of == revision);
        let solid = match kept {
            Some((_, solid)) => solid,
            None => SolidAsWritten::of(document.path(), document.scene(), folders)?,
        };

        Ok(&mut self.0.insert((revision, solid)).1)
    }

    fn follows<'a>(&mut self, document: &Document, moved: impl Iterator<Item = &'a Id>) {
        let entities = &document.scene().entities;

        if let Some((revision, solid)) = &mut self.0 {
            solid.moves(moved.filter_map(|id| Some((id, entities.get(id)?.part::<Place>()?))));
            *revision = document.revision();
        }
    }
}

fn neighbourhoods(mut stand: Vec<(Id, DVec3)>) -> Vec<Vec<Id>> {
    let mut apart = Vec::new();

    stand.sort_by(|(one, a), (other, b)| a.y.total_cmp(&b.y).then_with(|| one.cmp(other)));

    while let Some((_, lowest)) = stand.first() {
        let lowest = lowest.with_y(0.0);
        let (near, farther) =
            mem::take(&mut stand)
                .into_iter()
                .partition::<Vec<_>, _>(|(_, at)| {
                    at.with_y(0.0).distance(lowest) <= METRES_LET_DOWN_FROM_ONE_PLACE
                });

        apart.push(near.into_iter().map(|(id, _)| id).collect());
        stand = farther;
    }

    apart
}

fn looks_down(stage: &mut Stage, position: DVec3) -> Result<View> {
    Ok(View {
        position,
        toward: Vec3::NEG_Y,
        up: Vec3::NEG_Z,
        vertical_field: FIELD,
        ..stage.view(None)?
    })
}

fn above_all_of(falling: &Falling) -> DVec3 {
    let stands = falling.stands.at;
    let [least, most] = falling
        .corners
        .iter()
        .fold([stands; 2], |[least, most], corner| {
            [least.min(*corner), most.max(*corner)]
        });

    let middle = (least + most) * 0.5;
    let across = (most - least).max_element().max(LEAST_LOOKED_AT_ACROSS);

    middle.with_y(most.y + across * 0.5 / f64::from(FIELD * 0.5).tan())
}

fn heard(
    leadsman: &mut Leadsman,
    stage: &mut Stage,
    (view, looks): (View, &[View]),
    (falling, leans): (&[Falling], Leans),
) -> Result<Vec<Fell>> {
    let mut sounds = |sounding: &Sounding| {
        let plumbs = Plumbs {
            number: 0,
            things: falling.iter().map(|one| one.things.clone()).collect(),
            lines: sounding.lines.clone(),
        };

        leadsman.sounds_once_all_is_here(stage, (view, looks), SIZE, &plumbs)
    };

    let sounding = Sounding::under(falling, None, 0.0);
    let met = sounds(&sounding)?.met;

    if leans == Leans::AsItStands {
        return Ok(sounding.fell(falling, &met));
    }

    let turns = sounding.turned_with_the_slope(falling, &met);
    let turned = Sounding::under(falling, Some(turns), 0.0);
    let met = sounds(&turned)?.met;

    Ok(turned.fell(falling, &met))
}

impl Lowered {
    fn goes(&mut self, from: &Stood, to: Standing) {
        self.from_and_to
            .entry(from.id.clone())
            .and_modify(|[_, last]| *last = to)
            .or_insert([from.at, to]);
    }

    fn lies_on_nothing(&mut self, id: &Id) {
        if !self.from_and_to.contains_key(id) {
            self.on_nothing.insert(id.clone());
        }
    }
}

impl Seeing {
    pub fn sets_down(
        &mut self,
        open: &mut Open,
        folders: &Folders,
        (ids, leans): (&BTreeSet<Id>, Leans),
        halt: &Halt,
    ) -> Result<Lowered> {
        let Open {
            scene, document, ..
        } = open;

        match flatness_of(document) {
            Flatness::FromAbove => {
                return Err(Refusal::NothingLiesUnderSeenFromAbove {
                    scene: scene.clone(),
                });
            }

            Flatness::FromTheSide => {
                return document
                    .as_one(|document| lowers_in_the_plane(document, folders, (ids, leans)));
            }

            Flatness::InSpace => {}
        }

        let went = document
            .as_one(|document| self.lowers_all((scene, document), folders, (ids, leans), halt));

        self.starts_over_after(went)
    }

    fn lowers_all(
        &mut self,
        (scene, document): (&str, &mut Document),
        folders: &Folders,
        (ids, leans): (&BTreeSet<Id>, Leans),
        halt: &Halt,
    ) -> Result<Lowered> {
        let mut lowered = Lowered::default();
        let mut leadsman = None;
        let stand = document
            .outermost(ids)
            .into_iter()
            .map(|id| {
                let at = document.standing(&id).at;

                (id, at)
            })
            .collect();

        for mut near in neighbourhoods(stand) {
            for _ in 0..MOST_TIMES_LET_DOWN {
                halt.goes_on()?;
                near = self.lowers(
                    (scene, document),
                    folders,
                    (&near, leans),
                    (&mut lowered, &mut leadsman),
                )?;

                if near.is_empty() {
                    break;
                }
            }
        }

        Ok(lowered)
    }

    fn lowers(
        &mut self,
        (scene, document): (&str, &mut Document),
        folders: &Folders,
        (near, leans): (&[Id], Leans),
        (lowered, leadsman): (&mut Lowered, &mut Option<Leadsman>),
    ) -> Result<Vec<Id>> {
        let above = near
            .iter()
            .map(|id| document.standing(id).at)
            .reduce(|above, at| above.with_y(above.y.max(at.y)))
            .unwrap_or_default();

        let (gpu, stage) = self.stage_of((scene, document), (document.scene(), None), folders)?;
        let view = looks_down(stage, above + DVec3::Y * LOOKS_FROM_ABOVE_BY)?;

        stage.waits_for_all_in_sight_of(&view, SIZE);

        let mut stood = Vec::new();

        for id in near {
            match where_it_stands(document, stage, id.clone()) {
                Some(stands) => stood.push(stands),
                None => _ = lowered.without_a_place.insert(id.clone()),
            }
        }

        if stood.is_empty() {
            return Ok(Vec::new());
        }

        let falling = falling(document, stage, &stood);
        let looks = falling
            .iter()
            .map(|one| looks_down(stage, above_all_of(one)))
            .collect::<Result<Vec<View>>>()?;

        let leadsman = match leadsman {
            Some(leadsman) => leadsman,
            None => leadsman.insert(Leadsman::new(gpu)?),
        };

        let fell = heard(leadsman, stage, (view, &looks), (&falling, leans))?;
        let CameDown { to, lie_on_nothing } = came_down(&stood, &fell);

        for id in lie_on_nothing {
            lowered.lies_on_nothing(id);
        }

        let mut fell_far = Vec::new();

        for (from, fell) in stood.iter().zip(&fell) {
            let Fell::ToWhereItStands(to) = *fell else {
                continue;
            };

            lowered.goes(from, to);

            if (from.at.at.y - to.at.y).abs() > METRES_TOO_FAR_TO_HAVE_SEEN_WELL {
                fell_far.push(from.id.clone());
            }
        }

        document.stand(SETS_DOWN, ITS_OWN_HAND, &to);

        Ok(fell_far)
    }
}

#[cfg(test)]
mod tests {
    use glam::DVec3;
    use laurus_scene::Id;

    use super::neighbourhoods;

    fn id(text: &str) -> Id {
        Id::new(text).expect("an id")
    }

    #[test]
    fn what_stands_apart_is_let_down_apart_and_the_lowest_of_all_first() {
        let stand = [
            ("roof", [3.0, 80.0, 0.0]),
            ("far", [90.0, 5.0, 0.0]),
            ("floor", [0.0, 0.0, 0.0]),
            ("near", [0.0, 9.0, 29.0]),
        ]
        .map(|(word, at)| (id(word), DVec3::from(at)));

        assert_eq!(
            neighbourhoods(stand.into()),
            [vec![id("floor"), id("near"), id("roof")], vec![id("far")],]
        );
        assert!(neighbourhoods(Vec::new()).is_empty());
    }
}
