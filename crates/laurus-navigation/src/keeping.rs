use std::collections::BTreeSet;

use glam::{DVec2, DVec3};

use crate::{
    link::Able,
    mesh::{Mesh, Spot},
};

const CELLS_WITHIN_WHICH_A_BORDER_IS_TOUCHED: f64 = 1.0;
const MOST_POLYGONS_AROUND_A_CORNER: usize = 32;
const MIDDLE_OF_A_PORTAL: f64 = 0.5;
const FARTHEST_A_CORNER_IS_GONE_ROUND_IN_RADII: f64 = 2.0;

fn flat(point: DVec3) -> DVec2 {
    DVec2::new(point.x, point.z)
}

fn passes_within([one, other]: [DVec3; 2], point: DVec3, within: f64, level: f64) -> bool {
    let along = flat(other) - flat(one);
    let share = ((flat(point) - flat(one)).dot(along)
        / along.length_squared().max(f64::MIN_POSITIVE))
    .clamp(0.0, 1.0);

    let nearest = one.lerp(other, share);

    flat(nearest).distance(flat(point)) <= within && (nearest.y - point.y).abs() <= level
}

impl Mesh {
    pub(crate) fn drawn_in(
        &self,
        able: &Able,
        walked: &BTreeSet<Spot>,
        from: Spot,
        portal: [DVec3; 2],
    ) -> [DVec3; 2] {
        let [one, other] = portal;

        [(one, other), (other, one)].map(|(end, far)| {
            let share = self.share_drawn_in(able, walked, from, end, far);

            end.lerp(far, share)
        })
    }

    fn share_drawn_in(
        &self,
        able: &Able,
        walked: &BTreeSet<Spot>,
        from: Spot,
        end: DVec3,
        far: DVec3,
    ) -> f64 {
        let around = self.around(from, end);

        let dearest_walked = around
            .iter()
            .filter(|spot| walked.contains(spot))
            .map(|spot| self.times(able, *spot))
            .fold(self.times(able, from), f64::max);
        let is_dearer = |spot: Spot| self.times(able, spot) > dearest_walked;

        if !around.iter().any(|spot| is_dearer(*spot)) {
            return 0.0;
        }

        let along = flat(far) - flat(end);
        let length = along.length();

        if length <= f64::EPSILON {
            return 0.0;
        }

        let radius = self.stride().radius;
        let square_on = self
            .borders_at(&around, end, is_dearer)
            .into_iter()
            .map(|border| border.perp_dot(along / length).abs())
            .fold(1.0, f64::min);

        let farthest = radius * FARTHEST_A_CORNER_IS_GONE_ROUND_IN_RADII;
        let drawn_in = (radius / square_on).min(farthest);

        (drawn_in / length).min(MIDDLE_OF_A_PORTAL)
    }

    fn borders_at(
        &self,
        around: &[Spot],
        corner: DVec3,
        is_dearer: impl Fn(Spot) -> bool,
    ) -> Vec<DVec2> {
        let (within, level) = self.touches_within();

        around
            .iter()
            .filter(|spot| !is_dearer(**spot))
            .flat_map(|spot| self.next_to(*spot))
            .filter(|(next, between)| {
                is_dearer(*next) && passes_within(*between, corner, within, level)
            })
            .map(|(_, [one, other])| (flat(other) - flat(one)).normalize_or_zero())
            .filter(|border| *border != DVec2::ZERO)
            .collect()
    }

    fn touches_within(&self) -> (f64, f64) {
        let cells = self.stride().cells();

        (
            CELLS_WITHIN_WHICH_A_BORDER_IS_TOUCHED * cells.across,
            self.stride().step + cells.rise,
        )
    }

    fn around(&self, from: Spot, corner: DVec3) -> Vec<Spot> {
        let (within, level) = self.touches_within();

        let mut around = vec![from];
        let mut looked = 0;

        while looked < around.len() && around.len() < MOST_POLYGONS_AROUND_A_CORNER {
            for (next, between) in self.next_to(around[looked]) {
                if passes_within(between, corner, within, level) && !around.contains(&next) {
                    around.push(next);
                }
            }

            looked += 1;
        }

        around
    }
}
