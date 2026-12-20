use std::f32::consts::{PI, TAU};

pub const BYTES_OF_A_CORNER: usize = 20;

const MOST: f32 = i16::MAX as f32;
const SMALLEST_HALF: f32 = 1e-6;
const ROUNDINGS_OF_A_PLACE: f32 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Corner {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub tangent: [f32; 4],
    pub at: [f32; 2],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    pub centre: [f32; 3],
    pub half: f32,
}

type Vector = [f32; 3];

fn dot(a: Vector, b: Vector) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn unit(of: Vector) -> Option<Vector> {
    let length = dot(of, of).sqrt();

    (length.is_finite() && length > 0.0).then(|| of.map(|part| part / length))
}

pub fn across(normal: [f32; 3]) -> [[f32; 3]; 2] {
    let sign = if normal[2] < 0.0 { -1.0 } else { 1.0 };
    let a = -1.0 / (sign + normal[2]);
    let b = normal[0] * normal[1] * a;

    [
        [
            1.0 + sign * normal[0] * normal[0] * a,
            sign * b,
            -sign * normal[0],
        ],
        [b, sign + normal[1] * normal[1] * a, -normal[1]],
    ]
}

fn signed(part: f32) -> f32 {
    if part < 0.0 { -1.0 } else { 1.0 }
}

fn folded(normal: Vector) -> [f32; 2] {
    let sum = normal[0].abs() + normal[1].abs() + normal[2].abs();
    let [x, y] = [normal[0] / sum, normal[1] / sum];

    if normal[2] < 0.0 {
        [(1.0 - y.abs()) * signed(x), (1.0 - x.abs()) * signed(y)]
    } else {
        [x, y]
    }
}

fn unfolded([x, y]: [f32; 2]) -> Vector {
    let z = 1.0 - x.abs() - y.abs();
    let under = (-z).max(0.0);

    unit([x - signed(x) * under, y - signed(y) * under, z]).unwrap_or([0.0, 0.0, 1.0])
}

fn stepped(part: f32) -> i16 {
    (part.clamp(-1.0, 1.0) * MOST).round() as i16
}

fn unstepped(part: i16) -> f32 {
    (f32::from(part) / MOST).max(-1.0)
}

fn turned(normal: Vector, tangent: [f32; 4]) -> i16 {
    let [first, second] = across(normal);
    let along = [tangent[0], tangent[1], tangent[2]];

    let angle = dot(along, second).atan2(dot(along, first));
    let angle = if angle.is_finite() { angle } else { 0.0 };
    let turn = 1.0 + ((angle + PI) / TAU).clamp(0.0, 1.0) * (MOST - 1.0);

    (turn.round() * signed(tangent[3])) as i16
}

fn unturned(normal: Vector, turn: i16) -> [f32; 4] {
    let [first, second] = across(normal);
    let angle = (f32::from(turn).abs() - 1.0) / (MOST - 1.0) * TAU - PI;
    let (sine, cosine) = angle.sin_cos();

    let along = [0, 1, 2].map(|axis| first[axis] * cosine + second[axis] * sine);

    [along[0], along[1], along[2], signed(f32::from(turn))]
}

pub fn spot_of_a_corner(bytes: &[u8; BYTES_OF_A_CORNER]) -> [f32; 2] {
    [12, 16].map(|at| f32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]))
}

impl Grid {
    pub fn around(positions: impl IntoIterator<Item = [f32; 3]>) -> Option<Self> {
        let mut least = [f32::INFINITY; 3];
        let mut most = [f32::NEG_INFINITY; 3];

        for position in positions {
            for axis in 0..3 {
                if !position[axis].is_finite() {
                    return None;
                }

                least[axis] = least[axis].min(position[axis]);
                most[axis] = most[axis].max(position[axis]);
            }
        }

        let centre = [0, 1, 2].map(|axis| least[axis] * 0.5 + most[axis] * 0.5);
        let half = (0..3)
            .map(|axis| (most[axis] - centre[axis]).max(centre[axis] - least[axis]))
            .fold(SMALLEST_HALF, f32::max);

        (centre.iter().all(|part| part.is_finite()) && half.is_finite())
            .then_some(Self { centre, half })
    }

    pub fn is_finite(&self) -> bool {
        self.centre
            .iter()
            .all(|part| (part.abs() + self.half.abs()).is_finite())
    }

    pub fn moves_a_place_at_most(&self) -> f32 {
        let farthest = self
            .centre
            .iter()
            .fold(0.0, |farthest: f32, part| farthest.max(part.abs()))
            + self.half;
        let along_an_axis = self.half / MOST * 0.5 + farthest * f32::EPSILON * ROUNDINGS_OF_A_PLACE;

        along_an_axis * 3.0_f32.sqrt()
    }

    pub fn packed(&self, corner: &Corner) -> [u8; BYTES_OF_A_CORNER] {
        let normal = unit(corner.normal).unwrap_or([0.0, 0.0, 1.0]);
        let [x, y, z] =
            [0, 1, 2].map(|axis| stepped((corner.position[axis] - self.centre[axis]) / self.half));
        let [across, up] = folded(normal).map(stepped);
        let mut bytes = [0; BYTES_OF_A_CORNER];

        for (into, part) in bytes.as_chunks_mut::<2>().0.iter_mut().zip([
            x,
            y,
            z,
            turned(normal, corner.tangent),
            across,
            up,
        ]) {
            *into = part.to_le_bytes();
        }

        bytes[12..16].copy_from_slice(&corner.at[0].to_le_bytes());
        bytes[16..20].copy_from_slice(&corner.at[1].to_le_bytes());

        bytes
    }

    pub fn unpacked(&self, bytes: &[u8; BYTES_OF_A_CORNER]) -> Corner {
        let step = |index: usize| i16::from_le_bytes([bytes[index * 2], bytes[index * 2 + 1]]);
        let normal = unfolded([unstepped(step(4)), unstepped(step(5))]);

        Corner {
            position: [0, 1, 2].map(|axis| self.centre[axis] + self.half * unstepped(step(axis))),
            normal,
            tangent: unturned(normal, step(3)),
            at: spot_of_a_corner(bytes),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Corner, Grid, Vector, dot, unit};

    const NORMALS: [[f32; 3]; 9] = [
        [0.0, 0.0, 1.0],
        [0.0, 0.0, -1.0],
        [0.0, 1.0, 0.0],
        [0.0, -1.0, 0.0],
        [1.0, 0.0, 0.0],
        [-1.0, 0.0, 0.0],
        [0.5, -0.3, 0.8],
        [-0.6, 0.2, -0.7],
        [0.1, 0.1, -0.99],
    ];

    fn cross(a: Vector, b: Vector) -> Vector {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    }

    #[test]
    fn a_corner_comes_back_within_a_step_of_where_it_was() {
        let grid = Grid::around([[-4.0, 1.0, 0.0], [12.0, 3.0, 2.0]]).expect("a finite grid");
        let step = grid.half / f32::from(i16::MAX);

        for normal in NORMALS {
            let normal = unit(normal).expect("a direction");
            let aside = if normal[0].abs() < 0.9 {
                [1.0, 0.0, 0.0]
            } else {
                [0.0, 1.0, 0.0]
            };

            let tangent = unit(cross(normal, aside)).expect("a direction");

            for handed in [1.0, -1.0] {
                let corner = Corner {
                    position: [1.234, 2.5, 0.75],
                    normal,
                    tangent: [tangent[0], tangent[1], tangent[2], handed],
                    at: [0.25, -17.5],
                };

                let back = grid.unpacked(&grid.packed(&corner));
                let along = [back.tangent[0], back.tangent[1], back.tangent[2]];

                assert!(
                    (0..3).all(|axis| (back.position[axis] - corner.position[axis]).abs() <= step)
                );
                assert!(dot(back.normal, normal) > 0.999_999, "{normal:?}");
                assert!(dot(along, tangent) > 0.999_99, "{normal:?} {along:?}");
                assert_eq!(back.tangent[3].to_bits(), handed.to_bits());
                assert_eq!(back.at, corner.at);
            }
        }
    }

    #[test]
    fn a_grid_moves_no_place_farther_than_it_says() {
        for (about, half) in [(0.0, 1.0), (-3000.0, 0.01), (0.25, 4000.0)] {
            let along = |step: i16| about + half * (f32::from(step) / 97.0);
            let grid = Grid::around([[along(-97); 3], [along(97); 3]]).expect("a grid around them");

            for step in -97..=97 {
                let position = [along(step), along(-step), along(step / 2)];
                let corner = Corner {
                    position,
                    normal: [0.0, 1.0, 0.0],
                    tangent: [1.0, 0.0, 0.0, 1.0],
                    at: [0.0; 2],
                };

                let back = grid.unpacked(&grid.packed(&corner)).position;
                let moved = [0, 1, 2].map(|axis| back[axis] - position[axis]);

                assert!(dot(moved, moved).sqrt() <= grid.moves_a_place_at_most());
            }
        }
    }

    #[test]
    fn what_is_not_a_direction_or_a_place_is_not_passed_on() {
        let grid = Grid::around([[1.0; 3]]).expect("a point is a small grid");
        let corner = Corner {
            position: [1.0; 3],
            normal: [0.0; 3],
            tangent: [f32::NAN; 4],
            at: [0.0; 2],
        };

        let back = grid.unpacked(&grid.packed(&corner));

        assert_eq!(back.normal, [0.0, 0.0, 1.0]);
        assert!(back.tangent.iter().all(|part| part.is_finite()));
        assert!(Grid::around([[f32::NAN; 3]]).is_none());
        assert!(Grid::around([]).is_none());
    }
}
