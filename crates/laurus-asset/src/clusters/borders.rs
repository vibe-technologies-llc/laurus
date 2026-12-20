use glam::{DMat3, DVec3};
use laurus_core::Grid;
use rayon::prelude::*;

use crate::{
    clusters::surface::Surface,
    model::{Follows, Placing},
};

const MOST_PLACES_COMPARED: usize = 1 << 24;
const ROUNDINGS_OF_A_PLACING: f64 = 4.0;
const CELLS_A_REACH: f64 = 4.0;

#[derive(Clone, Copy)]
struct Stands {
    at: DVec3,
    level: i32,
    placing: u32,
    mesh: u32,
    place: u32,
}

type Cell = [i64; 3];

pub fn open_places_of(surface: &Surface) -> Vec<u32> {
    let mut edges: Vec<[u32; 2]> = surface
        .triangles
        .iter()
        .flat_map(|triangle| {
            let [a, b, c] = triangle.map(|corner| surface.stands_at[corner as usize]);

            [[a, b], [b, c], [c, a]].map(|[one, other]| [one.min(other), one.max(other)])
        })
        .collect();

    edges.sort_unstable();

    let mut open: Vec<u32> = edges
        .chunk_by(|one, other| one == other)
        .filter(|alike| alike.len() == 1)
        .flatten()
        .flatten()
        .copied()
        .collect();

    open.sort_unstable();
    open.dedup();

    open
}

fn steps_of_each_place(surface: &Surface) -> Vec<DVec3> {
    let mut places = vec![DVec3::ZERO; surface.places_met];

    for (place, at) in surface.places.iter().zip(&surface.stands_at) {
        places[*at as usize] = place.as_dvec3();
    }

    places
}

fn cells_about(stands: &Stands, across: f64) -> impl Iterator<Item = Cell> {
    let reach = across / CELLS_A_REACH;
    let [least, most] = [-reach, reach].map(|aside| {
        ((stands.at + aside) / across)
            .floor()
            .to_array()
            .map(|cell| cell as i64)
    });

    (least[0]..=most[0]).flat_map(move |x| {
        (least[1]..=most[1]).flat_map(move |y| (least[2]..=most[2]).map(move |z| [x, y, z]))
    })
}

fn that_meet(all: &[Stands], level: i32) -> Vec<(u32, u32)> {
    let across = f64::from(level).exp2() * CELLS_A_REACH;

    let mut in_cells: Vec<(Cell, u32)> = all
        .par_iter()
        .zip(0..all.len() as u32)
        .filter(|(stands, _)| stands.level <= level)
        .flat_map_iter(|(stands, number)| {
            cells_about(stands, across).map(move |cell| (cell, number))
        })
        .collect();

    in_cells.par_sort_unstable();

    in_cells
        .par_chunk_by(|(one, _), (other, _)| one == other)
        .filter(|together| {
            let of = |(_, number): &(Cell, u32)| all[*number as usize];
            let first = of(&together[0]).placing;

            together.iter().any(|one| of(one).placing != first)
                && together.iter().any(|one| of(one).level == level)
        })
        .flat_map_iter(|together| {
            together.iter().map(|(_, number)| {
                let Stands { mesh, place, .. } = all[*number as usize];

                (mesh, place)
            })
        })
        .collect()
}

pub fn that_must_stay(
    surfaces: &[Option<Surface>],
    grids: &[Grid],
    placings: &[Placing],
) -> Vec<Vec<bool>> {
    let open: Vec<Vec<u32>> = surfaces
        .par_iter()
        .map(|surface| surface.as_ref().map_or_else(Vec::new, open_places_of))
        .collect();
    let mut stays: Vec<Vec<bool>> = surfaces
        .iter()
        .map(|surface| vec![false; surface.as_ref().map_or(0, |surface| surface.places_met)])
        .collect();

    let compared: usize = placings
        .iter()
        .map(|placing| open[placing.mesh as usize].len())
        .sum();

    if compared > MOST_PLACES_COMPARED {
        for (stays, open) in stays.iter_mut().zip(&open) {
            for place in open {
                stays[*place as usize] = true;
            }
        }

        return stays;
    }

    let steps: Vec<Vec<DVec3>> = surfaces
        .par_iter()
        .map(|surface| surface.as_ref().map_or_else(Vec::new, steps_of_each_place))
        .collect();

    let all: Vec<Stands> = placings
        .par_iter()
        .zip(0..placings.len() as u32)
        .filter(|(placing, _)| !matches!(placing.follows, Follows::Skin(_)))
        .flat_map_iter(|(placing, number)| {
            let mesh = placing.mesh as usize;
            let grid = &grids[mesh];
            let column =
                |column: usize| DVec3::from(placing.rows.map(|row| f64::from(row[column])));
            let turned = DMat3::from_cols(column(0), column(1), column(2));
            let stretched = (0..3)
                .map(|column| turned.col(column).length_squared())
                .sum::<f64>()
                .sqrt();

            let moved = stretched * f64::from(grid.moves_a_place_at_most());
            let middle = DVec3::from(grid.centre.map(f64::from));
            let step = f64::from(grid.half) / f64::from(i16::MAX);
            let steps = &steps[mesh];

            open[mesh].iter().map(move |place| {
                let at = turned * (middle + steps[*place as usize] * step) + column(3);
                let rounded =
                    at.abs().max_element() * f64::from(f32::EPSILON) * ROUNDINGS_OF_A_PLACING;

                Stands {
                    at,
                    level: (moved + rounded)
                        .max(f64::from(f32::MIN_POSITIVE))
                        .log2()
                        .ceil() as i32,
                    placing: number,
                    mesh: placing.mesh,
                    place: *place,
                }
            })
        })
        .collect();

    let mut levels: Vec<i32> = all.iter().map(|stands| stands.level).collect();

    levels.par_sort_unstable();
    levels.dedup();

    for level in levels {
        for (mesh, place) in that_meet(&all, level) {
            stays[mesh as usize][place as usize] = true;
        }
    }

    stays
}
