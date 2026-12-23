use std::{borrow::Cow, iter::repeat_n};

use glam::{DVec2, DVec3, Mat3, Vec2, Vec3};
use laurus_core::{
    Corner, Grid,
    river::rapids::Whitened,
    sea::{
        Phased, Sea,
        coast::{Coast, METRES_OF_A_TILE, Tile},
        shore::Shore,
        smoothly,
        surf::Rolling,
    },
};

use crate::{
    bodies::{Reach, or_nothing},
    crowd::Wind,
    rings::{HIGHEST_RING, Shown},
    shaders,
};

const METRES_BETWEEN_THE_FINEST_LINES: f64 = 0.25;
const LINES_AS_FINE: f64 = 40.0;
const METRES_BETWEEN_LINES_NO_WAVE_IS_LEFT_BETWEEN: f64 = 32.0;
const STEPS_OF_A_CORNER: f64 = 32767.0;
const STEPS_BETWEEN_TWO_LINES: f64 = 2.0;
const LEAST_HIGH: f64 = 0.05;
const NO_LINE: [u8; 4] = [0; 4];
const NO_TRAIN: [u8; 16] = [0; 16];
const SECONDS_OF_A_ROUND: f64 = 4096.0;
const STEPS_OF_A_SPEED: f32 = 64.0;
const METRES_RUFFLES_COME_ROUND_AFTER: f64 = 4096.0;
const GUSTS_GO_AT_A_SHARE_OF_THE_WIND: f64 = 0.8;
const GUSTY_BELOW: f64 = 5.0;
const STEADY_FROM: f64 = 15.0;
const EVENS_OUT_AT_MOST: f64 = 0.7;
const NOWHERE: u32 = u32::MAX;
const WHOLE: f32 = 65535.0;
const DEEP_AND_NEAR_WITHIN: [f32; 2] = [-3.0, 61.0];
const LEANS_WITHIN: [f32; 2] = [-2.0, 2.0];
pub(crate) const NO_SHORE: u32 = u32::MAX;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Swell {
    pub half: Vec2,
    pub strength: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tide {
    pub wind: Option<Wind>,
    pub eye: DVec3,
    pub rings: Option<Shown>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Heaving {
    pub swell: Swell,
    pub shore: u32,
    pub turned: Mat3,
    pub at: DVec3,
    pub tide: Tide,
}

#[derive(Default)]
pub struct Swelling {
    swells: Vec<u8>,
    lines: Vec<u8>,
    trains: Vec<u8>,
}

fn sea_of(wind: Option<&Wind>) -> (Sea, f64) {
    wind.map_or((Sea::CALM, 0.0), |wind| {
        (
            Sea::raised_by(wind.toward, wind.metres_a_second),
            wind.seconds,
        )
    })
}

pub fn part_of_the_round(wind: Option<&Wind>) -> f32 {
    wind.map_or(0.0, |wind| {
        (wind.seconds / SECONDS_OF_A_ROUND).rem_euclid(1.0) as f32
    })
}

pub struct Gusting {
    pub aside: [f32; 2],
    pub gusty: f32,
}

pub fn gusting(wind: Option<&Wind>, eye: DVec3) -> Gusting {
    let Some(wind) = wind.filter(|wind| wind.metres_a_second > 0.0) else {
        return Gusting {
            aside: [0.0; 2],
            gusty: 0.0,
        };
    };

    let aside = DVec2::new(eye.x, eye.z) - wind.blown * GUSTS_GO_AT_A_SHARE_OF_THE_WIND;
    let evens_out = smoothly(GUSTY_BELOW, STEADY_FROM, f64::from(wind.metres_a_second));

    Gusting {
        aside: aside
            .rem_euclid(DVec2::splat(METRES_RUFFLES_COME_ROUND_AFTER))
            .as_vec2()
            .to_array(),
        gusty: 1.0 - (evens_out * EVENS_OUT_AT_MOST) as f32,
    }
}

pub fn steps_of(metres_a_second: f32) -> u32 {
    (metres_a_second * STEPS_OF_A_SPEED).round() as u32
}

pub struct Raised {
    pub waves: Phased,
    pub rollers: Rolling,
    pub blows: [f32; 3],
}

pub fn raised_over(wind: Option<&Wind>, eye: DVec3) -> Raised {
    let (sea, seconds) = sea_of(wind);

    let surf = sea.surf_at(seconds);

    Raised {
        waves: sea.phased(seconds, DVec2::new(eye.x, eye.z)),
        rollers: surf.rolling(),
        blows: surf.blows(),
    }
}

impl Raised {
    fn trains(self) -> impl Iterator<Item = [f32; 4]> {
        let [x, z, gusts] = self.blows;

        self.waves
            .into_iter()
            .chain(self.rollers)
            .chain([[x, z, gusts, 0.0]])
    }
}

const IS_IN_TILES: u32 = 0;
const NO_TILE: u32 = 0;
const WORDS_BEFORE_THE_TILES: usize = 6;

pub fn bytes_of_a_shore(shore: &Shore) -> Vec<u8> {
    let two = |[one, other]: [f32; 2], [least, most]: [f32; 2]| {
        let [one, other] = [one, other].map(|part| {
            let share = ((part - least) / (most - least)).clamp(0.0, 1.0);

            (share * WHOLE).round() as u32
        });

        one | (other << u16::BITS)
    };

    [
        shore.across as u32,
        shore.along as u32,
        (shore.apart as f32).to_bits(),
        (shore.from.x as f32).to_bits(),
        (shore.from.y as f32).to_bits(),
    ]
    .into_iter()
    .chain(shore.places.iter().flat_map(|place| {
        [
            place.arrives.to_bits(),
            two([place.deep, place.near], DEEP_AND_NEAR_WITHIN),
            two(place.leans, LEANS_WITHIN),
        ]
    }))
    .flat_map(u32::to_ne_bytes)
    .collect()
}

pub fn bytes_of_a_coast(coast: &Coast) -> Vec<u8> {
    let whole = coast.tiles.keys().fold(None, |whole, tile| {
        let [least, most] = whole.unwrap_or([*tile; 2]);

        Some([0, 1].map(|end| {
            [0, 1].map(|axis| {
                if end == 0 {
                    least[axis].min(tile[axis])
                } else {
                    most[axis].max(tile[axis])
                }
            })
        }))
    });
    let [least, most]: [Tile; 2] = whole.unwrap_or_default();

    let [across, along] = [0, 1].map(|axis| (most[axis] - least[axis]) as usize + 1);
    let from = least.map(|part| (f64::from(part) * METRES_OF_A_TILE) as f32);

    let mut lies_at = vec![NO_TILE; across * along];
    let mut lies = Vec::new();

    for (tile, shore) in &coast.tiles {
        let [over, down] = [0, 1].map(|axis| (tile[axis] - least[axis]) as usize);

        lies_at[down * across + over] =
            (WORDS_BEFORE_THE_TILES + lies_at.len() + lies.len() / size_of::<u32>()) as u32;
        lies.extend(bytes_of_a_shore(shore));
    }

    [
        IS_IN_TILES,
        across as u32,
        along as u32,
        from[0].to_bits(),
        from[1].to_bits(),
        (METRES_OF_A_TILE as f32).to_bits(),
    ]
    .into_iter()
    .chain(lies_at)
    .flat_map(u32::to_ne_bytes)
    .chain(lies)
    .collect()
}

pub fn bytes_of_a_reach(steps_of_the_speed: u32, whitened: &Whitened) -> Vec<u8> {
    let mut places = whitened.places.clone();

    places.resize(places.len().next_multiple_of(size_of::<u32>()), 0);

    [
        steps_of_the_speed,
        (whitened.from.x as f32).to_bits(),
        (whitened.from.y as f32).to_bits(),
        (whitened.apart as f32).to_bits(),
        whitened.across as u32,
        whitened.along as u32,
    ]
    .into_iter()
    .flat_map(u32::to_ne_bytes)
    .chain(places)
    .collect()
}

fn finest_on(half: f64) -> f64 {
    METRES_BETWEEN_THE_FINEST_LINES.max(half / STEPS_OF_A_CORNER * STEPS_BETWEEN_TWO_LINES)
}

fn doublings_that_show(finest: f64) -> f64 {
    (METRES_BETWEEN_LINES_NO_WAVE_IS_LEFT_BETWEEN / finest)
        .log2()
        .ceil()
}

fn lines_across(half: f64, finest: f64) -> usize {
    let doublings = (2.0 * half / finest / LINES_AS_FINE)
        .log2()
        .ceil()
        .clamp(0.0, doublings_that_show(finest));
    let to_one_side = LINES_AS_FINE + doublings * (LINES_AS_FINE / 2.0 + 2.0) + 2.0;
    let all_as_fine = 2.0 * half / finest + 3.0;

    (2.0 * to_one_side).min(all_as_fine).ceil() as usize
}

fn lines_about(eye: f64, half: f64, finest: f64) -> Vec<f32> {
    let count = lines_across(half, finest);
    let eye = eye.clamp(-half, half) / finest;
    let edge = half / finest;
    let farthest = LINES_AS_FINE * doublings_that_show(finest).exp2();
    let middle = eye.floor() as i64;

    let onward = |way: i64| {
        let mut at = middle;
        let mut lines = Vec::new();

        while ((way * at) as f64) < edge.min(way as f64 * eye + farthest) {
            if (at as f64).abs() < edge {
                lines.push(at);
            }

            let coarsest = ((at as f64 - eye).abs() / LINES_AS_FINE)
                .max(1.0)
                .log2()
                .ceil()
                .exp2() as i64;
            let aligned = if at == 0 {
                coarsest
            } else {
                1 << at.trailing_zeros()
            };

            at += way * coarsest.min(aligned);
        }

        lines
    };
    let mut before = onward(-1);

    before.retain(|line| *line != middle);
    before.reverse();

    let mut lines: Vec<f32> = [-half as f32]
        .into_iter()
        .chain(
            before
                .into_iter()
                .chain(onward(1))
                .map(|line| (line as f64 * finest) as f32),
        )
        .take(count - 1)
        .collect();

    lines.extend(repeat_n(half as f32, count - lines.len()));

    lines
}

fn halves(half: Vec2) -> (DVec2, f64) {
    let half = half.as_dvec2();

    (half, half.max_element())
}

pub fn lattice_of(half: Vec2) -> (Grid, Vec<u8>, Vec<u32>) {
    let (sides, longest) = halves(half);
    let finest = finest_on(longest);

    let [across, along] = sides.to_array().map(|side| lines_about(0.0, side, finest));
    let grid = Grid {
        centre: [0.0; 3],
        half: longest as f32,
    };

    let corners = along
        .iter()
        .flat_map(|z| across.iter().map(move |x| [*x, *z]))
        .flat_map(|[x, z]| {
            grid.packed(&Corner {
                position: [x, 0.0, z],
                normal: Vec3::Y.to_array(),
                tangent: [1.0, 0.0, 0.0, 1.0],
                at: [x, z],
            })
        })
        .collect();
    let row = across.len() as u32;
    let indices = (0..along.len() as u32 - 1)
        .flat_map(|down| (0..row - 1).map(move |right| down * row + right))
        .flat_map(|first| {
            [
                first + row,
                first + row + 1,
                first + 1,
                first + row,
                first + 1,
                first,
            ]
        })
        .collect();

    (grid, corners, indices)
}

impl Heaving {
    pub fn high(&self) -> f32 {
        let (sea, seconds) = sea_of(self.tide.wind.as_ref());

        let surf = if self.shore == NO_SHORE {
            0.0
        } else {
            sea.surf_at(seconds).highest()
        };
        let rings = self.tide.rings.map_or(0.0, |_| HIGHEST_RING);

        ((sea.highest() + surf) * f64::from(self.swell.strength) + rings).max(LEAST_HIGH) as f32
    }

    pub fn over(&self) -> Reach {
        let half = self.swell.half / self.swell.half.max_element();

        Reach {
            centre: Vec3::ZERO,
            half: Vec3::new(half.x, 1.0, half.y),
        }
    }

    pub fn half(&self) -> f32 {
        self.swell.half.max_element()
    }
}

impl Swelling {
    pub fn swells_or_nothing(&self) -> Cow<'_, [u8]> {
        or_nothing(&self.swells, &shaders::Swell::ZEROED.bytes())
    }

    pub fn lines_or_nothing(&self) -> Cow<'_, [u8]> {
        or_nothing(&self.lines, &NO_LINE)
    }

    pub fn trains_or_nothing(&self) -> Cow<'_, [u8]> {
        or_nothing(&self.trains, &NO_TRAIN)
    }

    pub fn goes(&mut self, now: &Heaving, before: Option<(&Heaving, u32)>) -> u32 {
        let number = (self.swells.len() / size_of::<shaders::Swell>()) as u32;
        let first_line = (self.lines.len() / size_of::<f32>()) as u32;
        let (sides, longest) = halves(now.swell.half);
        let finest = finest_on(longest);

        let from_the_eye = now.at - now.tide.eye;
        let [right, down] = [now.turned.x_axis, now.turned.z_axis].map(|axis| axis.as_dvec3());

        let eye_at = DVec2::new((-from_the_eye).dot(right), (-from_the_eye).dot(down));
        let [across, along] = [(eye_at.x, sides.x), (eye_at.y, sides.y)]
            .map(|(eye, half)| lines_about(eye, half, finest));

        let swell = shaders::Swell {
            right: [right.x as f32, right.z as f32],
            down: [down.x as f32, down.z as f32],
            from_the_eye: [from_the_eye.x as f32, from_the_eye.z as f32],
            eye_at: eye_at.clamp(-sides, sides).as_vec2().to_array(),
            half: longest as f32,
            high: now.high(),
            high_before: before.map_or(1.0, |(was, _)| was.high()),
            strength: now.swell.strength,
            strength_before: before.map_or(0.0, |(was, _)| was.swell.strength),
            finest: finest as f32,
            apart_by_distance: (2.0 / LINES_AS_FINE) as f32,
            into_before: before.map_or(NOWHERE, |(_, into)| into),
            lines_across: across.len() as u32,
            first_line,
            shore: now.shore,
        };

        self.swells.extend(swell.bytes());
        self.lines.extend(
            across
                .iter()
                .chain(&along)
                .flat_map(|line| line.to_ne_bytes()),
        );

        if self.trains.is_empty() {
            let winds = [
                now.tide.wind.as_ref(),
                before.map_or(now.tide.wind.as_ref(), |(was, _)| was.tide.wind.as_ref()),
            ];

            self.trains.extend(
                winds
                    .into_iter()
                    .flat_map(|wind| raised_over(wind, now.tide.eye).trains())
                    .flatten()
                    .flat_map(f32::to_ne_bytes),
            );
        }

        number
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec2;

    use super::{
        LINES_AS_FINE, METRES_BETWEEN_LINES_NO_WAVE_IS_LEFT_BETWEEN, finest_on, lattice_of,
        lines_about, lines_across,
    };

    #[test]
    fn lines_lie_close_about_the_eye_and_wide_far_from_it_from_edge_to_edge() {
        for half in [3.0_f64, 60.0, 360.0, 5000.0, 50_000.0] {
            let finest = finest_on(half);

            for eye in [0.0, 1.3, -half, half * 0.61, half * 4.0] {
                let lines = lines_about(eye, half, finest);
                let within = eye.clamp(-half, half);

                assert_eq!(lines.len(), lines_across(half, finest));
                assert!((f64::from(lines[0]) + half).abs() < 1e-2);
                assert!((f64::from(lines[lines.len() - 1]) - half).abs() < 1e-2);
                assert!(lines.is_sorted());

                let waved = 0.9 * LINES_AS_FINE * METRES_BETWEEN_LINES_NO_WAVE_IS_LEFT_BETWEEN;

                for pair in lines.windows(2) {
                    let apart = f64::from(pair[1] - pair[0]);
                    let away = f64::from(pair[0]) - within;
                    let away = away.abs().min((f64::from(pair[1]) - within).abs());

                    assert!(
                        away > waved || apart <= finest.max(0.11 * away) * 1.001 + 1e-3,
                        "{apart} at {away} of {half}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_line_stays_where_it_is_as_the_eye_goes_by() {
        let [here, there] = [100.1, 100.4].map(|eye| lines_about(eye, 300.0, 0.25));

        let stays = here
            .iter()
            .filter(|line| there.iter().any(|other| (*line - other).abs() < 1e-4))
            .count();

        assert!(stays * 20 > here.len() * 19, "{stays} of {}", here.len());
    }

    #[test]
    fn a_lattice_has_two_triangles_between_any_four_corners() {
        let (_, corners, indices) = lattice_of(Vec2::new(40.0, 25.0));
        let [across, along] = [40.0, 25.0].map(|half| lines_across(half, 0.25));

        assert_eq!(corners.len(), across * along * 20);
        assert_eq!(indices.len(), (across - 1) * (along - 1) * 6);
        assert!(indices.iter().all(|at| (*at as usize) < across * along));
    }
}
