#[cfg(test)]
mod tests;

use std::slice;

use glam::DVec3;
use laurus_runtime::{Cable, Dolly};
use laurus_scene::{
    Id, Moulding, Part, Place, Point, Profile, River, Road, Row, Standing, Written,
};

use crate::{
    document::{Among, Document},
    graphing::hung_from,
    timing::adds_a_point,
};

pub const ADDS_A_CURVE: &str = "add something along a curve";
const GO_ALONG_A_CURVE: [&str; 7] = [
    Dolly::NAME,
    River::NAME,
    Road::NAME,
    Row::NAME,
    Profile::NAME,
    Moulding::NAME,
    Cable::NAME,
];
const FIRST_POINTS: [f32; 2] = [-2.0, 2.0];
const METRES_TO_ANOTHER_POINT: f64 = 4.0;

pub fn goes_along_a_curve(part: &str) -> bool {
    GO_ALONG_A_CURVE.contains(&part)
}

fn goes_along_one(written: &Written) -> bool {
    written.parts.keys().any(|part| goes_along_a_curve(part))
}

pub fn curve_of(document: &Document, id: &Id) -> Option<Id> {
    let entities = &document.scene().entities;
    let written = entities.get(id)?;

    if goes_along_one(written) {
        return Some(id.clone());
    }

    let parent = written
        .parent
        .as_ref()
        .filter(|_| written.parts.contains_key(Point::NAME))?;

    goes_along_one(entities.get(parent)?).then(|| parent.clone())
}

pub fn points_of(document: &Document, curve: &Id) -> Vec<(Id, DVec3)> {
    let entities = &document.scene().entities;
    let children = document.children();

    let mut points: Vec<(i32, Id)> = children
        .get(&Some(curve))
        .into_iter()
        .flatten()
        .filter_map(|id| {
            let point = entities.get(*id)?.part::<Point>()?;

            Some((point.rank, (*id).clone()))
        })
        .collect();

    points.sort();

    points
        .into_iter()
        .map(|(_, id)| {
            let at = document.standing(&id).at;

            (id, at)
        })
        .collect()
}

pub fn lays_a_curve(document: &mut Document, like: &str, written: Written) -> Option<Id> {
    let id = document.unused(like)?;
    let points: Vec<(Id, Written)> = FIRST_POINTS
        .into_iter()
        .zip(1..)
        .map(|(across, rank)| {
            let place = Place {
                at: [f64::from(across), 0.0, 0.0],
                ..Place::default()
            };
            let point = hung_from(&id, Point::NAME, &Point { rank }).with(&place);

            Some((document.unused(&format!("{id}-{rank}"))?, point))
        })
        .collect::<Option<_>>()?;

    document.edit(ADDS_A_CURVE, None, |editing| {
        editing.put(&id, written);
        editing.stands_among(slice::from_ref(&id), None, &Among::ByItsId);

        for (point, written) in points {
            editing.put(&point, written);
        }
    });

    Some(id)
}

fn where_another_stands(points: &[(Id, DVec3)], after: usize) -> DVec3 {
    let at = points[after].1;

    if let Some((_, next)) = points.get(after + 1) {
        return at.midpoint(*next);
    }

    let leads = after
        .checked_sub(1)
        .map(|before| at - points[before].1)
        .and_then(DVec3::try_normalize)
        .unwrap_or(DVec3::X);

    at + leads * METRES_TO_ANOTHER_POINT
}

pub fn goes_on_after(document: &mut Document, chosen: &Id) -> Option<Id> {
    let curve = curve_of(document, chosen)?;
    let points = points_of(document, &curve);

    let after = points
        .iter()
        .position(|(point, _)| point == chosen)
        .or(points.len().checked_sub(1));
    let stands = Standing {
        at: after.map_or_else(
            || document.standing(&curve).at,
            |after| where_another_stands(&points, after),
        ),
        ..Standing::default()
    };
    let after = after.map(|after| points[after].0.clone());

    adds_a_point(document, &curve, after.as_ref(), &stands)
}
