#[cfg(test)]
mod tests;

use bevy_ecs::{entity::Entity, hierarchy::ChildOf, world::World as Entities};
use glam::{DVec3, Vec3};
use laurus_scene::{
    Kinds, Lattice, Painted, Part, Place, Standing, Tile, Tilemap, Tiles, truly_standing,
};
use laurus_script::{Call, Gives, Refusal, Refuses, Said, Takes, Verb, a_script_wrote};

const TILEMAP: (&str, Takes) = ("tilemap", Takes::Entity);
const COLUMN: (&str, Takes) = ("column", Takes::Number);
const ROW: (&str, Takes) = ("row", Takes::Number);

pub const VERBS: &[Verb] = &[
    Verb {
        name: "paint_tiles",
        takes: &[
            TILEMAP,
            COLUMN,
            ROW,
            ("wide", Takes::Number),
            ("high", Takes::Number),
            ("what", Takes::Anything),
        ],
        gives: Gives::Nothing,
        refuses: &[
            Refuses::Gone,
            Refuses::Without,
            Refuses::NoTiles,
            Refuses::NoSuchKindOfTile,
        ],
        says: "Paints a rectangle of a tilemap's cells, counted from its top left, with a tile by its number, with a tile and how it lies as a text, \"12r\" being tile 12 turned a quarter right and \"12m\" mirrored, with a kind of its kinds, each tile chosen by its neighbours, or with () to clear them. A kind's name is read as the kind first. What lies past the map is left.",
        example: "let ground = make();\n\nground.tilemap = #{ tiles: \". . .\\n. . .\", kinds: \"grass edges 0 4\" };\npaint_tiles(ground, 0, 0, 3, 2, \"grass\");\npaint_tiles(ground, 1, 0, 1, 1, ());\npaint_tiles(ground, 1, 1, 1, 1, \"3mr\");",
        does: paint_tiles,
    },
    Verb {
        name: "tile_at",
        takes: &[TILEMAP, COLUMN, ROW],
        gives: Gives::OrNothing(&Gives::Count),
        refuses: &[Refuses::Gone, Refuses::Without, Refuses::NoTiles],
        says: "The number of the tile in a cell of a tilemap, or () where there is none.",
        example: "let ground = make();\n\nground.tilemap = #{ tiles: \"3 .\" };\nprint(tile_at(ground, 0, 0));",
        does: tile_at,
    },
    Verb {
        name: "tile_laid",
        takes: &[TILEMAP, COLUMN, ROW],
        gives: Gives::OrNothing(&Gives::Text),
        refuses: &[Refuses::Gone, Refuses::Without, Refuses::NoTiles],
        says: "The tile in a cell of a tilemap with how it lies, as a text that paint_tiles takes: its number, then m where it is mirrored left to right and r, rr or l where it is turned, or () where there is none.",
        example: "let ground = make();\n\nground.tilemap = #{ tiles: \"3r .\" };\npaint_tiles(ground, 1, 0, 1, 1, tile_laid(ground, 0, 0));",
        does: tile_laid,
    },
    Verb {
        name: "cell_at",
        takes: &[TILEMAP, ("place", Takes::Vector)],
        gives: Gives::Table(&[("column", Gives::Count), ("row", Gives::Count)]),
        refuses: &[Refuses::Gone, Refuses::Without],
        says: "The cell of a tilemap a place of the world lies in, whether the map reaches so far or not.",
        example: "let ground = make();\n\nground.tilemap = #{ tiles: \"3 .\" };\nlet cell = cell_at(ground, vec(0.5, -0.5, 0));\nprint(tile_at(ground, cell.column, cell.row));",
        does: cell_at,
    },
    Verb {
        name: "place_of_cell",
        takes: &[TILEMAP, COLUMN, ROW],
        gives: Gives::Vector,
        refuses: &[Refuses::Gone, Refuses::Without],
        says: "The middle of a cell of a tilemap in the world, whatever its grid and whether the map reaches so far or not.",
        example: "let ground = make();\n\nground.tilemap = #{ tiles: \"3 3\", grid: \"hexagons\" };\nprint(place_of_cell(ground, 1, 0));",
        does: place_of_cell,
    },
];

fn a_tilemap<'w>(world: &'w Entities, call: &Call<'_>) -> Result<(Entity, &'w Tilemap), Refusal> {
    let entity = call.entity(0)?;

    if world.get_entity(entity).is_err() {
        return Err(Refusal::Gone);
    }

    world
        .get::<Tilemap>(entity)
        .map(|tilemap| (entity, tilemap))
        .ok_or(Refusal::Without {
            part: Tilemap::NAME,
        })
}

fn tiles_of(tilemap: &Tilemap) -> Result<Tiles, Refusal> {
    Tiles::of(tilemap).map_err(|error| {
        tracing::warn!(
            error = &error as &dyn std::error::Error,
            "the tiles of a tilemap a script asked for make no sense"
        );

        Refusal::NoTiles
    })
}

fn cell(call: &Call<'_>, at: usize) -> Result<i64, Refusal> {
    call.number(at).map(|number| number.floor() as i64)
}

fn what_is_painted(kinds: &Kinds, call: &Call<'_>, at: usize) -> Result<Painted, Refusal> {
    match call.said(at) {
        Said::Nothing => Ok(Painted::Tile(None)),

        Said::Count(number) => u32::try_from(*number)
            .ok()
            .and_then(Tile::plain)
            .map(|tile| Painted::Tile(Some(tile)))
            .ok_or_else(|| Refusal::NoSuchKindOfTile {
                name: number.to_string(),
            }),

        Said::Text(name) => kinds
            .named(name)
            .map(Painted::Kind)
            .or_else(|| Tile::read(name).map(|tile| Painted::Tile(Some(tile))))
            .ok_or_else(|| Refusal::NoSuchKindOfTile { name: name.clone() }),

        _ => Err(call.refusal(at, Takes::Text)),
    }
}

fn within(from: i64, along: i64, size: usize) -> std::ops::Range<usize> {
    let size = i64::try_from(size).unwrap_or(i64::MAX);
    let [from, to] = [from, from.saturating_add(along)]
        .map(|at| usize::try_from(at.clamp(0, size)).unwrap_or(0));

    from..to.max(from)
}

fn paint_tiles(world: &mut Entities, call: &Call<'_>) -> Result<Said, Refusal> {
    let (entity, tilemap) = a_tilemap(world, call)?;
    let before = tiles_of(tilemap)?;
    let mut tiles = before.clone();

    let kinds = Kinds::of(tilemap).unwrap_or_default();
    let what = what_is_painted(&kinds, call, 5)?;
    let [column, row, wide, high] = [
        cell(call, 1)?,
        cell(call, 2)?,
        cell(call, 3)?,
        cell(call, 4)?,
    ];

    let painted: Vec<_> = within(row, high, tiles.high())
        .flat_map(|row| within(column, wide, tiles.wide()).map(move |column| ([column, row], what)))
        .collect();

    kinds.paints(&mut tiles, &painted);

    if tiles != before
        && let Some(mut tilemap) = world.get_mut::<Tilemap>(entity)
    {
        tilemap.tiles = tiles.into();
        a_script_wrote(world, entity, Tilemap::NAME, &["tiles"]);
    }

    Ok(Said::Nothing)
}

fn tile_at(world: &mut Entities, call: &Call<'_>) -> Result<Said, Refusal> {
    let tile = tile_in(world, call)?;

    Ok(tile.map_or(Said::Nothing, |tile| Said::Count(i64::from(tile.number()))))
}

fn tile_laid(world: &mut Entities, call: &Call<'_>) -> Result<Said, Refusal> {
    let tile = tile_in(world, call)?;

    Ok(tile.map_or(Said::Nothing, |tile| Said::Text(tile.to_string())))
}

fn tile_in(world: &Entities, call: &Call<'_>) -> Result<Option<Tile>, Refusal> {
    let (_, tilemap) = a_tilemap(world, call)?;
    let tiles = tiles_of(tilemap)?;

    let at = [cell(call, 1)?, cell(call, 2)?];
    let tile = tiles
        .holds(at)
        .then(|| at.map(|side| usize::try_from(side).unwrap_or(0)))
        .and_then(|[column, row]| tiles.at(column, row));

    Ok(tile)
}

fn cell_at(world: &mut Entities, call: &Call<'_>) -> Result<Said, Refusal> {
    let (entity, tilemap) = a_tilemap(world, call)?;
    let standing = where_it_stands(world, entity);

    let away = (call.vector(1)? - standing.at).as_vec3();
    let within: Vec3 = standing.turned.inverse() * away / tilemap.metres;
    let [column, row] = Lattice::of(tilemap).cell_at(within.as_dvec3().truncate());

    Ok(Said::Table(
        [
            ("column".to_owned(), Said::Count(column)),
            ("row".to_owned(), Said::Count(row)),
        ]
        .into(),
    ))
}

fn place_of_cell(world: &mut Entities, call: &Call<'_>) -> Result<Said, Refusal> {
    let (entity, tilemap) = a_tilemap(world, call)?;
    let cell = [cell(call, 1)?, cell(call, 2)?];

    let within = Lattice::of(tilemap).middle(cell) * f64::from(tilemap.metres);
    let standing = where_it_stands(world, entity);

    Ok(Said::Vector(
        standing.at + standing.turned.as_dmat3() * DVec3::from((within, 0.0)),
    ))
}

fn where_it_stands(world: &Entities, entity: Entity) -> Standing {
    truly_standing(
        entity,
        |entity| world.get::<Place>(entity).cloned(),
        |entity| world.get::<ChildOf>(entity).map(ChildOf::parent),
    )
}
