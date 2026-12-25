use bevy_ecs::{entity::Entity, hierarchy::ChildOf, world::World};
use glam::{DVec3, Vec3};
use laurus_interface::{Given, Speech, Values};
use laurus_physics::{Moves, Past, Physics, Walker, Weighed, weighed_of};
use laurus_render::Sightline;
use laurus_scene::{Id, Known, KnownAs, MadeFrom, Model, Name, Registry, Wears};
use laurus_script::{Script, script_keeps};

use crate::{
    game::Seat,
    sketches::{shortened, written},
    speech::engine::EngineWords,
};

const FARTHEST_MET: f64 = 1000.0;
const ABOUT_A_POINT_OF_THE_PLANE: f64 = 0.05;
const MOST_KEPT_TOLD: usize = 12;
const DEEPEST_KEPT: usize = 2;
const MOST_ABOVE: usize = 16;

const NOTHING: EngineWords = EngineWords::by("engine.making.what-is.nothing");
const BY_WHAT_IS_DRAWN: EngineWords = EngineWords::by("engine.making.what-is.by-what-is-drawn");
const BY_WHAT_IS_SOLID: EngineWords = EngineWords::by("engine.making.what-is.by-what-is-solid");
const BY_NAME: EngineWords = EngineWords::by("engine.making.what-is.by-name");
const AWAY: EngineWords = EngineWords::by("engine.making.what-is.away");
const ID: EngineWords = EngineWords::by("engine.making.what-is.id");
const NAMES: EngineWords = EngineWords::by("engine.making.what-is.names");
const PREFAB: EngineWords = EngineWords::by("engine.making.what-is.prefab");
const PARTS: EngineWords = EngineWords::by("engine.making.what-is.parts");
const MODEL: EngineWords = EngineWords::by("engine.making.what-is.model");
const MATERIAL: EngineWords = EngineWords::by("engine.making.what-is.material");
const WORN: EngineWords = EngineWords::by("engine.making.what-is.worn");
const NOT_SOLID: EngineWords = EngineWords::by("engine.making.what-is.not-solid");
const SOLID: EngineWords = EngineWords::by("engine.making.what-is.solid");
const WEIGHS: EngineWords = EngineWords::by("engine.making.what-is.weighs");
const WALKER: EngineWords = EngineWords::by("engine.making.what-is.walker");
const NEVER: EngineWords = EngineWords::by("engine.making.what-is.never");
const LED: EngineWords = EngineWords::by("engine.making.what-is.led");
const LOOSE: EngineWords = EngineWords::by("engine.making.what-is.loose");
const ASLEEP: EngineWords = EngineWords::by("engine.making.what-is.asleep");
const LETS_THROUGH: EngineWords = EngineWords::by("engine.making.what-is.lets-through");
const SCRIPT: EngineWords = EngineWords::by("engine.making.what-is.script");
const KEEPS: EngineWords = EngineWords::by("engine.making.what-is.keeps");
const LEFT_OUT: EngineWords = EngineWords::by("engine.making.what-is.left-out");
const HANGS: EngineWords = EngineWords::by("engine.making.what-is.hangs");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    ByWhatIsDrawn,
    ByWhatIsSolid,
    ByName,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Met {
    pub id: Id,
    pub how: How,
    pub away: Option<f64>,
    pub slot: Option<String>,
}

fn says(words: EngineWords, speech: &Speech, values: &[(&str, String)]) -> String {
    let values: Values = values
        .iter()
        .map(|(name, said)| ((*name).to_owned(), Given::Text(said.clone())))
        .collect();

    words.said_with(speech, &values)
}

pub fn named_itself_or_above(world: &World, entity: Entity) -> Option<Id> {
    let mut at = Some(entity);

    while let Some(entity) = at {
        if let Some(id) = world.get::<Id>(entity) {
            return Some(id.clone());
        }

        at = world.get::<ChildOf>(entity).map(ChildOf::parent);
    }

    None
}

fn on_the_plane(sightline: Sightline) -> Option<DVec3> {
    let toward = sightline.toward.as_dvec3();
    let along = -sightline.from.z / toward.z;

    (along.is_finite() && along >= 0.0).then(|| sightline.from + toward * along)
}

pub fn met_by_solids(world: &World, sightline: Sightline, is_flat: bool) -> Option<Met> {
    let physics = world.get_resource::<Physics>()?;
    let past = Past {
        one: world.get_resource::<Seat>().and_then(|seat| seat.watches),
        others: &[],
        layers: "",
    };

    let (entity, away) = if is_flat || physics.plane().is_some() {
        let at = on_the_plane(sightline)?;
        let (entity, _) = *physics
            .within(at, ABOUT_A_POINT_OF_THE_PLANE, past)
            .first()?;

        (entity, None)
    } else {
        let toward: Vec3 = sightline.toward;
        let met = physics.ray(sightline.from, toward, FARTHEST_MET, past)?;

        (met.entity, Some(met.distance))
    };

    Some(Met {
        id: named_itself_or_above(world, entity)?,
        how: How::ByWhatIsSolid,
        away,
        slot: None,
    })
}

fn how_it_was_found(speech: &Speech, met: &Met) -> String {
    let how = match met.how {
        How::ByWhatIsDrawn => BY_WHAT_IS_DRAWN,
        How::ByWhatIsSolid => BY_WHAT_IS_SOLID,
        How::ByName => BY_NAME,
    }
    .said_by(speech);

    met.away.map_or(how.clone(), |away| {
        says(
            AWAY,
            speech,
            &[("how", how), ("metres", format!("{away:.2}"))],
        )
    })
}

fn known_as(world: &World, entity: Entity) -> Vec<String> {
    let name = world.get::<Name>(entity).map(|name| name.0.clone());
    let among = world
        .get::<KnownAs>(entity)
        .map(|known| known.names.clone())
        .unwrap_or_default();

    name.into_iter().chain(among).collect()
}

fn above(world: &World, entity: Entity) -> Vec<Entity> {
    let mut above = Vec::new();
    let mut at = world.get::<ChildOf>(entity).map(ChildOf::parent);

    while let Some(entity) = at.filter(|_| above.len() < MOST_ABOVE) {
        above.push(entity);
        at = world.get::<ChildOf>(entity).map(ChildOf::parent);
    }

    above
}

fn made_from(world: &World, entity: Entity) -> Option<String> {
    [entity]
        .into_iter()
        .chain(above(world, entity))
        .find_map(|entity| world.get::<MadeFrom>(entity).map(|from| from.0.clone()))
}

fn parts_of(world: &World, entity: Entity) -> Vec<&'static str> {
    let entity = world.entity(entity);

    world
        .get_resource::<Registry>()
        .into_iter()
        .flat_map(Registry::parts)
        .filter(|part| part.is_in(entity))
        .map(|part| part.name)
        .collect()
}

fn drawn_as(world: &World, entity: Entity, speech: &Speech, slot: Option<&str>) -> Vec<String> {
    let model = world.get::<Model>(entity);
    let file = model
        .filter(|model| !model.file.is_empty())
        .map(|model| says(MODEL, speech, &[("file", model.file.clone())]));

    let material = slot.map(|slot| {
        let worn = model
            .map(|model| Wears::read(&model.wears))
            .and_then(|wears| wears.on(slot).map(str::to_owned));

        match worn {
            Some(file) => says(WORN, speech, &[("slot", slot.to_owned()), ("file", file)]),
            None => says(MATERIAL, speech, &[("slot", slot.to_owned())]),
        }
    });

    file.into_iter().chain(material).collect()
}

fn solid_as(world: &World, entity: Entity, speech: &Speech) -> String {
    let Some(Weighed {
        moves,
        lets_through,
        kilograms,
    }) = weighed_of(world, entity)
    else {
        return NOT_SOLID.said_by(speech);
    };

    let sort = if world.get::<Walker>(entity).is_some() {
        WALKER
    } else if lets_through {
        LETS_THROUGH
    } else {
        match moves {
            Moves::Never => NEVER,
            Moves::Led => LED,
            Moves::Loose => LOOSE,
            Moves::Asleep => ASLEEP,
        }
    };
    let sort = ("sort", sort.said_by(speech));

    match kilograms {
        Some(kilograms) => says(
            WEIGHS,
            speech,
            &[sort, ("kilograms", format!("{kilograms:.1}"))],
        ),
        None => says(SOLID, speech, &[sort]),
    }
}

fn scripted(world: &World, entity: Entity, speech: &Speech) -> Vec<String> {
    let Some(script) = world
        .get::<Script>(entity)
        .filter(|script| !script.file.is_empty())
    else {
        return Vec::new();
    };

    let kept = script_keeps(world, entity);
    let left_out = kept.len().saturating_sub(MOST_KEPT_TOLD);

    let file = says(SCRIPT, speech, &[("file", script.file.clone())]);
    let each = kept.iter().take(MOST_KEPT_TOLD).map(|(name, value)| {
        let value = shortened(&written(world, value, DEEPEST_KEPT));

        says(KEEPS, speech, &[("name", name.clone()), ("value", value)])
    });
    let more = (left_out > 0).then(|| says(LEFT_OUT, speech, &[("count", left_out.to_string())]));

    [file].into_iter().chain(each).chain(more).collect()
}

fn hangs_from(world: &World, entity: Entity, speech: &Speech) -> Option<String> {
    let ids: Vec<String> = above(world, entity)
        .into_iter()
        .filter_map(|entity| world.get::<Id>(entity).map(ToString::to_string))
        .collect();

    (!ids.is_empty()).then(|| says(HANGS, speech, &[("ids", ids.join(", "))]))
}

pub fn told_of(world: &World, met: Option<&Met>, speech: &Speech) -> Vec<String> {
    let there = met.and_then(|met| {
        let entity = world.get_resource::<Known>()?.entity(&met.id)?;

        Some((entity, met))
    });
    let Some((entity, met)) = there else {
        return vec![NOTHING.said_by(speech)];
    };

    let names = known_as(world, entity);
    let parts = parts_of(world, entity);

    let mut told = vec![
        says(ID, speech, &[("id", met.id.to_string())]),
        how_it_was_found(speech, met),
    ];

    if !names.is_empty() {
        told.push(says(NAMES, speech, &[("names", names.join(", "))]));
    }

    if let Some(file) = made_from(world, entity) {
        told.push(says(PREFAB, speech, &[("file", file)]));
    }

    told.push(says(PARTS, speech, &[("parts", parts.join(", "))]));
    told.extend(drawn_as(world, entity, speech, met.slot.as_deref()));
    told.push(solid_as(world, entity, speech));
    told.extend(scripted(world, entity, speech));
    told.extend(hangs_from(world, entity, speech));
    told
}
