use std::collections::BTreeSet;

use glam::{DVec3, Vec3};
use laurus_asset::Chip;
use laurus_physics::Blow;

const FASTEST_THROWN: f64 = 60.0;
const FASTEST_SPUN: f64 = 12.0;
const SHARE_THAT_SPINS: f64 = 0.35;
const LEAST_REACH: f64 = 0.05;
const SHARE_A_BALL_HOLDS_IN_ITS_SPIN: f64 = 0.4;

#[derive(Clone, Copy, Debug)]
pub struct Piece {
    pub at: DVec3,
    pub kilograms: f64,
    pub round: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Thrown {
    pub velocity: DVec3,
    pub spin: DVec3,
}

fn metres_to(chip: &Chip, at: Vec3) -> f32 {
    let [least, most] = chip.reach.map(Vec3::from);

    at.distance(at.clamp(least, most))
}

pub fn held_below(chips: &[Chip], metres: f32) -> BTreeSet<u32> {
    let foot = chips
        .iter()
        .map(|chip| chip.reach[0][1])
        .fold(f32::INFINITY, f32::min);

    (0..)
        .zip(chips)
        .filter(|(_, chip)| chip.reach[0][1] - foot < metres)
        .map(|(number, _)| number)
        .collect()
}

pub fn is_reached(chips: &[Chip], number: u32, at: Vec3, reach: f32) -> bool {
    chips
        .get(number as usize)
        .is_some_and(|chip| metres_to(chip, at) <= reach)
}

pub fn comes_loose(
    chips: &[Chip],
    (standing, held): (&BTreeSet<u32>, &BTreeSet<u32>),
    at: Vec3,
    reach: f32,
) -> BTreeSet<u32> {
    let mut left: BTreeSet<u32> = standing
        .iter()
        .copied()
        .filter(|number| held.contains(number) || !is_reached(chips, *number, at, reach))
        .collect();

    let mut borne: Vec<u32> = left.intersection(held).copied().collect();

    for number in &borne {
        left.remove(number);
    }

    let mut stays: BTreeSet<u32> = borne.iter().copied().collect();

    while let Some(number) = borne.pop() {
        let touched = chips
            .get(number as usize)
            .into_iter()
            .flat_map(|chip| &chip.touches);

        for touch in touched {
            if left.remove(&touch.chip) {
                stays.insert(touch.chip);
                borne.push(touch.chip);
            }
        }
    }

    standing.difference(&stays).copied().collect()
}

fn shares_of(pieces: &[Piece], at: DVec3, reach: f64) -> Vec<f64> {
    let reach = reach.max(LEAST_REACH);

    pieces
        .iter()
        .map(|piece| (-(piece.at.distance(at) / reach).powi(2)).exp())
        .collect()
}

fn weighed(pieces: &[Piece], shares: &[f64]) -> f64 {
    pieces
        .iter()
        .zip(shares)
        .map(|(piece, share)| piece.kilograms * share)
        .sum()
}

pub fn kilograms_near(pieces: &[Piece], at: DVec3, reach: f64) -> f64 {
    weighed(pieces, &shares_of(pieces, at, reach))
}

pub fn thrown(pieces: &[Piece], blow: &Blow, reach: f64) -> Vec<Thrown> {
    let shares = shares_of(pieces, blow.at, reach);
    let borne = weighed(pieces, &shares);

    if borne <= 0.0 {
        return vec![Thrown::default(); pieces.len()];
    }

    pieces
        .iter()
        .zip(shares)
        .map(|(piece, share)| {
            let velocity = (blow.impulse * (share / borne)).clamp_length_max(FASTEST_THROWN);
            let arm = (blow.at - piece.at).clamp_length_max(piece.round);

            let spin = arm.cross(velocity) * (SHARE_THAT_SPINS / piece.round.powi(2));

            Thrown {
                velocity,
                spin: spin.clamp_length_max(FASTEST_SPUN),
            }
        })
        .collect()
}

fn joules_in(piece: &Piece, thrown: &Thrown) -> f64 {
    let spins = SHARE_A_BALL_HOLDS_IN_ITS_SPIN * piece.round.powi(2) * thrown.spin.length_squared();

    0.5 * piece.kilograms * (thrown.velocity.length_squared() + spins)
}

pub fn joules_of(pieces: &[Piece], thrown: &[Thrown]) -> f64 {
    pieces
        .iter()
        .zip(thrown)
        .map(|(piece, thrown)| joules_in(piece, thrown))
        .sum()
}

pub fn kept_within(
    joules: f64,
    pieces: &[Piece],
    (together, thrown): (DVec3, Vec<Thrown>),
) -> Vec<Thrown> {
    let apart: Vec<Thrown> = thrown
        .iter()
        .map(|thrown| Thrown {
            velocity: thrown.velocity - together,
            ..*thrown
        })
        .collect();
    let along: f64 = pieces
        .iter()
        .zip(&apart)
        .map(|(piece, apart)| piece.kilograms * apart.velocity.dot(together))
        .sum();
    let kilograms: f64 = pieces.iter().map(|piece| piece.kilograms).sum();

    let of_the_parts = joules_of(pieces, &apart);
    let over = 0.5 * kilograms * together.length_squared() - joules;

    if of_the_parts <= 0.0 || of_the_parts + along + over <= 0.0 {
        return thrown;
    }

    let within = along.mul_add(along, -4.0 * of_the_parts * over).max(0.0);
    let share = ((within.sqrt() - along) / (2.0 * of_the_parts)).clamp(0.0, 1.0);

    apart
        .iter()
        .map(|apart| Thrown {
            velocity: together + apart.velocity * share,
            spin: apart.spin * share,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use glam::{DVec3, Vec3};
    use laurus_asset::{Chip, Touch};
    use laurus_physics::Blow;

    use super::{Piece, Thrown, comes_loose, held_below, joules_of, kept_within, thrown};

    fn a_column_of(chips: u32) -> Vec<Chip> {
        (0..chips)
            .map(|number| {
                let foot = number as f32;
                let beside = [
                    number.checked_sub(1),
                    (number + 1 < chips).then_some(number + 1),
                ];

                Chip {
                    middle: [0.0, foot + 0.5, 0.0],
                    reach: [[-0.5, foot, -0.5], [0.5, foot + 1.0, 0.5]],
                    cubic_metres: 1.0,
                    placings: 1,
                    touches: beside
                        .into_iter()
                        .flatten()
                        .map(|chip| Touch {
                            chip,
                            square_metres: 1.0,
                        })
                        .collect(),
                    breaks_into: 0,
                }
            })
            .collect()
    }

    fn all(chips: &[Chip]) -> BTreeSet<u32> {
        (0..chips.len() as u32).collect()
    }

    #[test]
    fn what_stood_on_what_came_loose_comes_loose_with_it() {
        let column = a_column_of(6);
        let held = held_below(&column, 0.5);

        let loose = comes_loose(
            &column,
            (&all(&column), &held),
            Vec3::new(0.5, 2.5, 0.0),
            0.1,
        );

        assert_eq!(held, BTreeSet::from([0]));
        assert_eq!(loose, BTreeSet::from([2, 3, 4, 5]));
    }

    #[test]
    fn what_holds_to_the_ground_never_comes_loose_and_with_nothing_held_all_does() {
        let column = a_column_of(3);
        let standing = all(&column);
        let at_its_foot = Vec3::new(0.0, 0.5, 0.0);

        assert_eq!(
            comes_loose(
                &column,
                (&standing, &held_below(&column, 1.5)),
                at_its_foot,
                0.1
            ),
            BTreeSet::new()
        );
        assert_eq!(
            comes_loose(&column, (&standing, &BTreeSet::new()), at_its_foot, 0.0),
            standing
        );
    }

    #[test]
    fn a_blow_gives_the_pieces_all_it_brought_and_the_nearest_the_most() {
        let pieces = [0.0, 1.0, 2.0].map(|aside| Piece {
            at: DVec3::new(aside, 0.0, 0.0),
            kilograms: 4.0 + aside,
            round: 0.3,
        });
        let blow = Blow {
            at: DVec3::ZERO,
            impulse: DVec3::new(0.0, 3.0, 60.0),
        };

        let thrown = thrown(&pieces, &blow, 1.0);
        let together: DVec3 = pieces
            .iter()
            .zip(&thrown)
            .map(|(piece, thrown)| thrown.velocity * piece.kilograms)
            .sum();

        assert!((together - blow.impulse).length() < 1e-9, "{together}");
        assert!(thrown[0].velocity.z > thrown[1].velocity.z);
        assert!(thrown[1].velocity.z > thrown[2].velocity.z);
    }

    #[test]
    fn pieces_held_to_so_much_energy_keep_what_they_carry_together() {
        let pieces = [0.0, 1.0, 2.0].map(|aside| Piece {
            at: DVec3::new(aside, 0.0, 0.0),
            kilograms: 4.0 + aside,
            round: 0.3,
        });
        let falls = DVec3::Y * -4.0;
        let blow = Blow {
            at: DVec3::new(0.0, -0.2, 0.0),
            impulse: DVec3::Y * 90.0,
        };

        let thrown: Vec<Thrown> = thrown(&pieces, &blow, 0.8)
            .into_iter()
            .map(|thrown| Thrown {
                velocity: thrown.velocity + falls,
                ..thrown
            })
            .collect();
        let carried = |thrown: &[Thrown]| -> DVec3 {
            pieces
                .iter()
                .zip(thrown)
                .map(|(piece, thrown)| thrown.velocity * piece.kilograms)
                .sum()
        };

        let before = carried(&thrown);
        let together = before / 15.0;

        let held = kept_within(120.0, &pieces, (together, thrown.clone()));
        let untouched = kept_within(1e9, &pieces, (together, thrown.clone()));
        let none_at_all = kept_within(0.0, &pieces, (together, thrown.clone()));

        assert!(joules_of(&pieces, &thrown) > 200.0);
        assert!((joules_of(&pieces, &held) - 120.0).abs() < 1e-6);
        assert!((carried(&held) - before).length() < 1e-9);
        assert_eq!(untouched, thrown);
        assert!(
            none_at_all
                .iter()
                .all(|thrown| (thrown.velocity - together).length() < 1e-9)
        );
    }
}
