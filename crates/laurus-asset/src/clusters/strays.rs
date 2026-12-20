use glam::{Vec2, Vec3};

use crate::clusters::surface::Surface;

const TRIANGLES_A_LEAF: usize = 4;
const MOST_BOUGHS_WAITING: usize = 64;
const A_TURN_IS_WORTH: f32 = 0.5;

#[derive(Clone, Copy)]
struct Bough {
    least: Vec3,
    most: Vec3,
    first: u32,
    leaves: u32,
}

struct Leaf {
    corners: [u32; 3],
    places: [Vec3; 3],
    across: f32,
    number: u32,
}

pub struct Tree<'a> {
    surface: &'a Surface,
    boughs: Vec<Bough>,
    leaves: Vec<Leaf>,
}

pub struct Search<'a> {
    tree: &'a Tree<'a>,
    found: usize,
}

#[derive(Clone, Copy)]
pub struct Found {
    pub strays: f32,
    pub triangle: u32,
}

fn shares_nearest(to: Vec3, [a, b, c]: [Vec3; 3]) -> [f32; 3] {
    let [right, up] = [b - a, c - a];

    let [right_of_a, up_of_a] = [right.dot(to - a), up.dot(to - a)];

    if right_of_a <= 0.0 && up_of_a <= 0.0 {
        return [1.0, 0.0, 0.0];
    }

    let [right_of_b, up_of_b] = [right.dot(to - b), up.dot(to - b)];

    if right_of_b >= 0.0 && up_of_b <= right_of_b {
        return [0.0, 1.0, 0.0];
    }

    let toward_c = right_of_a * up_of_b - right_of_b * up_of_a;

    if toward_c <= 0.0 && right_of_a >= 0.0 && right_of_b <= 0.0 {
        let along = right_of_a / (right_of_a - right_of_b);

        return [1.0 - along, along, 0.0];
    }

    let [right_of_c, up_of_c] = [right.dot(to - c), up.dot(to - c)];

    if up_of_c >= 0.0 && right_of_c <= up_of_c {
        return [0.0, 0.0, 1.0];
    }

    let toward_b = right_of_c * up_of_a - right_of_a * up_of_c;

    if toward_b <= 0.0 && up_of_a >= 0.0 && up_of_c <= 0.0 {
        let along = up_of_a / (up_of_a - up_of_c);

        return [1.0 - along, 0.0, along];
    }

    let toward_a = right_of_b * up_of_c - right_of_c * up_of_b;
    let [past_b, past_c] = [up_of_b - right_of_b, right_of_c - up_of_c];

    if toward_a <= 0.0 && past_b >= 0.0 && past_c >= 0.0 {
        let along = past_b / (past_b + past_c);

        return [0.0, 1.0 - along, along];
    }

    let whole = toward_a + toward_b + toward_c;

    [toward_a / whole, toward_b / whole, toward_c / whole]
}

fn mixed([a, b, c]: [Vec3; 3], shares: [f32; 3]) -> Vec3 {
    a * shares[0] + b * shares[1] + c * shares[2]
}

impl Bough {
    fn around(leaves: &[Leaf], first: usize) -> Self {
        let places = leaves.iter().flat_map(|leaf| leaf.places);
        let [least, most] = places.fold(
            [Vec3::INFINITY, Vec3::NEG_INFINITY],
            |[least, most], place| [least.min(place), most.max(place)],
        );

        Self {
            least,
            most,
            first: first as u32,
            leaves: leaves.len() as u32,
        }
    }

    fn squared_off(&self, place: Vec3) -> f32 {
        (self.least - place)
            .max(place - self.most)
            .max(Vec3::ZERO)
            .length_squared()
    }
}

impl Leaf {
    fn squared_off(&self, place: Vec3) -> f32 {
        mixed(self.places, shares_nearest(place, self.places)).distance_squared(place)
    }

    fn strays_squared(&self, surface: &Surface, corner: u32, least: f32) -> f32 {
        let place = surface.places[corner as usize];
        let shares = shares_nearest(place, self.places);

        let off = mixed(self.places, shares).distance_squared(place);

        if off >= least {
            return off;
        }

        let normals = self.corners.map(|corner| surface.normals[corner as usize]);
        let turned = mixed(normals, shares)
            .normalize_or_zero()
            .distance(surface.normals[corner as usize])
            * self.across
            * A_TURN_IS_WORTH;

        let spots = self.corners.map(|corner| surface.spots_of(corner));
        let slid = surface
            .spots_of(corner)
            .iter()
            .zip(surface.steps_a_texture_takes_at(corner))
            .enumerate()
            .map(|(set, (spot, steps))| {
                let lies_at: Vec2 = spots
                    .iter()
                    .zip(shares)
                    .map(|(spots, share)| spots[set] * share)
                    .sum();

                lies_at.distance(*spot) * steps
            })
            .fold(0.0, f32::max);

        let looks_moved = turned
            .hypot(slid)
            .min(surface.reach_of_its_piece[corner as usize]);

        off + looks_moved * looks_moved
    }
}

impl<'a> Tree<'a> {
    pub fn over(surface: &'a Surface, triangles: &[[u32; 3]]) -> Self {
        let mut leaves: Vec<Leaf> = triangles
            .iter()
            .zip(0..)
            .map(|(corners, number)| {
                let places = corners.map(|corner| surface.places[corner as usize]);
                let [a, b, c] = places;

                Leaf {
                    corners: *corners,
                    places,
                    across: a.distance(b).max(b.distance(c)).max(c.distance(a)),
                    number,
                }
            })
            .collect();

        let mut boughs = vec![Bough::around(&leaves, 0)];
        let mut parted = 0;

        while parted < boughs.len() {
            let bough = boughs[parted];
            let first = bough.first as usize;

            let own = &mut leaves[first..][..bough.leaves as usize];

            if own.len() > TRIANGLES_A_LEAF {
                let axis = (bough.most - bough.least).max_position();
                let along = |leaf: &Leaf| leaf.places.iter().map(|place| place[axis]).sum::<f32>();
                let half = own.len() / 2;

                own.select_nth_unstable_by(half, |one, other| {
                    along(one)
                        .total_cmp(&along(other))
                        .then(one.number.cmp(&other.number))
                });

                let (under, above) = own.split_at(half);

                let parts = [
                    Bough::around(under, first),
                    Bough::around(above, first + half),
                ];

                boughs[parted] = Bough {
                    first: boughs.len() as u32,
                    leaves: 0,
                    ..bough
                };
                boughs.extend(parts);
            }

            parted += 1;
        }

        Self {
            surface,
            boughs,
            leaves,
        }
    }

    pub const fn search(&'a self) -> Search<'a> {
        Search {
            tree: self,
            found: 0,
        }
    }
}

impl Search<'_> {
    pub fn off(&mut self, place: Vec3) -> f32 {
        self.least_of(place, |leaf, _| leaf.squared_off(place))
            .strays
    }

    pub fn strays(&mut self, corner: u32) -> Found {
        let surface = self.tree.surface;

        self.least_of(surface.places[corner as usize], |leaf, least| {
            leaf.strays_squared(surface, corner, least)
        })
    }

    fn least_of(&mut self, place: Vec3, strays_squared: impl Fn(&Leaf, f32) -> f32) -> Found {
        let Tree { boughs, leaves, .. } = self.tree;
        let mut waiting = [(0.0, 0); MOST_BOUGHS_WAITING];
        let mut how_many_wait = 1;
        let mut least = strays_squared(&leaves[self.found], f32::INFINITY);

        while how_many_wait > 0 {
            how_many_wait -= 1;

            let (off, bough) = waiting[how_many_wait];

            if off >= least {
                continue;
            }

            let Bough {
                first, leaves: own, ..
            } = boughs[bough];
            let first = first as usize;

            if own > 0 {
                for (leaf, number) in leaves[first..][..own as usize].iter().zip(first..) {
                    let strays = strays_squared(leaf, least);

                    if strays < least {
                        least = strays;
                        self.found = number;
                    }
                }

                continue;
            }

            let mut under = [first, first + 1].map(|part| (boughs[part].squared_off(place), part));

            if under[0].0 < under[1].0 {
                under.swap(0, 1);
            }

            for part in under.into_iter().filter(|(off, _)| *off < least) {
                waiting[how_many_wait] = part;
                how_many_wait += 1;
            }
        }

        Found {
            strays: least.sqrt(),
            triangle: leaves[self.found].number,
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::{mixed, shares_nearest};

    #[test]
    fn the_nearest_place_of_a_triangle_is_nearer_than_any_other_tried() {
        let triangle = [
            Vec3::ZERO,
            Vec3::new(4.0, 0.0, 0.0),
            Vec3::new(1.0, 3.0, 1.0),
        ];
        let steps = || (-4..=12).map(|step| step as f32 * 0.5);

        for place in steps()
            .flat_map(|x| steps().map(move |y| Vec3::new(x, y, 0.5 * x - y * 0.25)))
            .chain(triangle)
        {
            let nearest = mixed(triangle, shares_nearest(place, triangle)).distance(place);

            for b in 0..=20 {
                for c in 0..=20 - b {
                    let [b, c] = [b, c].map(|share| share as f32 / 20.0);

                    let tried = mixed(triangle, [1.0 - b - c, b, c]).distance(place);

                    assert!(nearest <= tried + 1e-4, "{place} {nearest} {tried}");
                }
            }
        }
    }

    #[test]
    fn a_triangle_that_is_a_line_or_a_place_has_a_nearest_place_too() {
        let line = [0.0, 2.0, 1.0].map(|along| Vec3::X * along);

        for place in [Vec3::ZERO, Vec3::Y, Vec3::X * 3.0, Vec3::new(1.5, 1.0, 0.0)] {
            let on_the_line = mixed(line, shares_nearest(place, line));
            let on_the_place = mixed([Vec3::X; 3], shares_nearest(place, [Vec3::X; 3]));

            assert_eq!(on_the_line, Vec3::X * place.x.clamp(0.0, 2.0));
            assert_eq!(on_the_place, Vec3::X);
        }
    }
}
