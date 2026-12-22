use glam::DVec2;
use laurus_scene::{Cut, FlatShape, Tilemap, Tiles};
use rapier3d_f64::prelude::{Pose, SharedShape};

use crate::{
    form::vector,
    parts::Solid,
    plane::{extruded, prism},
    sorting::Fitted,
};

pub struct Outline {
    sides: Vec<[DVec2; 2]>,
    boxes: Vec<[DVec2; 2]>,
    triangles: Vec<[DVec2; 3]>,
}

impl Outline {
    pub fn of_tiles(tilemap: &Tilemap) -> Option<Self> {
        let tiles = Tiles::of(tilemap)
            .inspect_err(|error| {
                tracing::warn!(
                    error = error as &dyn std::error::Error,
                    "a tilemap that makes no sense is solid as nothing"
                );
            })
            .ok()?;
        let metres = f64::from(tilemap.metres);
        let corner = |[column, row]: [usize; 2]| DVec2::new(column as f64, -(row as f64)) * metres;

        Some(Self {
            sides: tiles
                .sides_of_what_is_filled()
                .into_iter()
                .map(|side| side.map(corner))
                .collect(),
            boxes: tiles
                .boxes_of_what_is_filled()
                .into_iter()
                .map(|ends| ends.map(corner))
                .collect(),
            triangles: Vec::new(),
        })
    }

    pub fn of_a_shape(shape: &FlatShape) -> Option<Self> {
        let cut: Cut = shape
            .cut()
            .inspect_err(|error| {
                tracing::warn!(
                    error = error as &dyn std::error::Error,
                    "a shape that makes no sense is solid as nothing"
                );
            })
            .ok()?;
        let corner = |corner: u32| cut.points[corner as usize].as_dvec2();

        Some(Self {
            sides: cut
                .sides()
                .map(|side| side.map(|corner| corner.as_dvec2()))
                .collect(),
            boxes: Vec::new(),
            triangles: cut
                .triangles
                .iter()
                .map(|corners| corners.map(corner))
                .collect(),
        })
    }

    pub fn bounds(&self) -> [DVec2; 2] {
        self.sides.iter().flatten().fold(
            [DVec2::INFINITY, DVec2::NEG_INFINITY],
            |[least, most], corner| [least.min(*corner), most.max(*corner)],
        )
    }

    pub fn sides(&self, scale: f64) -> impl Iterator<Item = [DVec2; 2]> {
        self.sides
            .iter()
            .map(move |side| side.map(|corner| corner * scale))
    }

    pub fn shapes(
        &self,
        solid: &Solid,
        scale: f64,
        is_in_a_plane: bool,
        is_filled: bool,
    ) -> Vec<Fitted> {
        if self.sides.is_empty() {
            return Vec::new();
        }

        let written = solid.size[2] * scale / 2.0;
        let [least, most] = self.bounds();

        let half = if is_in_a_plane {
            written.max((most - least).max_element() * scale / 2.0)
        } else {
            written
        };
        let fitted = |at: Pose, shape: SharedShape| Fitted {
            at,
            shape,
            share: written / half,
        };

        if solid.is_hollow() && !is_filled {
            let sides: Vec<_> = self.sides(scale).collect();

            return extruded(&sides, half)
                .map(|shape| fitted(Pose::IDENTITY, shape))
                .into_iter()
                .collect();
        }

        if !solid.is_hollow() {
            let corners: Vec<DVec2> = self.sides(scale).map(|[from, _]| from).collect();

            return prism(&corners, half)
                .map(|shape| fitted(Pose::IDENTITY, shape))
                .into_iter()
                .collect();
        }

        let boxes = self.boxes.iter().map(|ends| {
            let [from, to] = ends.map(|corner| corner * scale);

            let across = (to - from).abs() / 2.0;

            fitted(
                Pose::from_translation(vector(from.midpoint(to).extend(0.0))),
                SharedShape::cuboid(across.x, across.y, half),
            )
        });
        let triangles = self.triangles.iter().filter_map(|corners| {
            let shape = prism(&corners.map(|corner| corner * scale), half)?;

            Some(fitted(Pose::IDENTITY, shape))
        });

        boxes.chain(triangles).collect()
    }
}
