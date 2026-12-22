use glam::DVec3;

use crate::{ledges::LEAPT_ACROSS_AT_MOST, seen::Seen};

pub const METRES_OF_A_TILE: f64 = 16.0;

const CELLS_ACROSS_A_RADIUS: f64 = 2.0;
const FEWEST_CELLS_OF_A_TILE: f64 = 16.0;
const MOST_CELLS_OF_A_TILE: f64 = 512.0;
const RISES_IN_A_STEP: f64 = 10.0;
const RISES_LOST_TO_ROUNDING: u16 = 1;
const LEAST_RISE: f64 = 0.02;
const MOST_RISE: f64 = 0.1;
const CELLS_OF_THE_BORDER_PAST_THE_RADIUS: u16 = 3;
const LEAST_REGION_ACROSS: f64 = 0.75;
const REGIONS_MERGED_UP_TO_ACROSS: f64 = 2.5;
const EDGE_IN_RADII: u16 = 8;
const WANDERS_IN_CELLS: f32 = 1.3;
const CORNERS_OF_A_POLYGON: u16 = 6;
const BESIDE_A_LANDING_IN_RADII: f64 = 6.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stride {
    pub radius: f64,
    pub height: f64,
    pub step: f64,
    pub slope: f64,
    pub leaves_the_ground: bool,
    pub seen: Seen,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Cells {
    pub across: f64,
    pub rise: f64,
    pub in_a_tile: u16,
    pub border: u16,
    pub radius: u16,
    pub height: u16,
    pub climb: u16,
    pub least_region: u16,
    pub merged_region: u16,
    pub longest_edge: u16,
    pub wanders: f32,
    pub corners: u16,
}

impl Default for Stride {
    fn default() -> Self {
        Self {
            radius: 0.25,
            height: 1.8,
            step: 0.35,
            slope: 50.0,
            leaves_the_ground: false,
            seen: Seen::InDepth,
        }
    }
}

impl Stride {
    pub(crate) fn cells(&self) -> Cells {
        let wanted = (self.radius / CELLS_ACROSS_A_RADIUS).max(f64::EPSILON);
        let in_a_tile = (METRES_OF_A_TILE / wanted)
            .round()
            .clamp(FEWEST_CELLS_OF_A_TILE, MOST_CELLS_OF_A_TILE);
        let across = METRES_OF_A_TILE / in_a_tile;
        let rise = (self.step / RISES_IN_A_STEP).clamp(LEAST_RISE, MOST_RISE);
        let radius = (self.radius / across).ceil() as u16;
        let felt_past_a_ledge = if self.leaves_the_ground {
            (LEAPT_ACROSS_AT_MOST / across).ceil() as u16
        } else {
            0
        };
        let in_cells = |metres: f64| (metres / across).round().max(1.0) as u16;

        Cells {
            across,
            rise,
            in_a_tile: in_a_tile as u16,
            border: radius + CELLS_OF_THE_BORDER_PAST_THE_RADIUS + felt_past_a_ledge,
            radius,
            height: (self.height / rise).ceil() as u16,
            climb: ((self.step / rise).floor() as u16).saturating_sub(RISES_LOST_TO_ROUNDING),
            least_region: in_cells(LEAST_REGION_ACROSS).pow(2),
            merged_region: in_cells(REGIONS_MERGED_UP_TO_ACROSS).pow(2),
            longest_edge: radius.max(1) * EDGE_IN_RADII,
            wanders: WANDERS_IN_CELLS,
            corners: CORNERS_OF_A_POLYGON,
        }
    }

    pub(crate) fn lift_over(&self, far: f64) -> f64 {
        self.step.max(far * self.slope.to_radians().tan())
    }

    pub fn reach_past_a_tile(&self) -> f64 {
        if self.seen == Seen::FromTheSide {
            return LEAPT_ACROSS_AT_MOST + BESIDE_A_LANDING_IN_RADII * self.radius;
        }

        let cells = self.cells();

        f64::from(cells.border) * cells.across
    }

    pub fn rise(&self) -> f64 {
        self.cells().rise
    }

    pub(crate) fn is_flat_enough(&self, [a, b, c]: [DVec3; 3]) -> bool {
        let facing = (b - a).cross(c - a);
        let length = facing.length();

        length > 0.0 && facing.y.abs() / length >= self.slope.to_radians().cos()
    }
}
