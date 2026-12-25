use glam::{DAffine3, DVec3, Vec3};

use super::{Around, Hung, Strung, near};
use crate::cloth::Catenary;

const LEAST_SHARE_OF_A_STRAND_BESIDE_THE_HANDS: f64 = 0.25;
const METRES_A_SECOND_A_ROPE_COMES_TO_THE_HANDS: f64 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grasp {
    pub share: f64,
    pub at: DVec3,
    pub goes: DVec3,
}

struct Corner {
    at: DVec3,
    speed: Vec3,
}

impl Hung {
    fn corner_at(&self, share: f64) -> Corner {
        let shares: Vec<f64> = self.shares().collect();
        let next = shares
            .partition_point(|one| *one < share)
            .clamp(1, shares.len() - 1);

        let within = (share - shares[next - 1]) / (shares[next] - shares[next - 1]);
        let within = within.clamp(0.0, 1.0) as f32;

        Corner {
            at: self.origin + self.at[next - 1].lerp(self.at[next], within).as_dvec3(),
            speed: self.speeds[next - 1].lerp(self.speeds[next], within),
        }
    }

    pub fn at_share(&self, share: f64) -> DVec3 {
        self.corner_at(share.clamp(0.0, 1.0)).at
    }

    pub fn ends_were(&self) -> Vec<DAffine3> {
        self.holders.clone()
    }

    fn hangs_below(&self, share: f64, from: DVec3) -> Option<Self> {
        let left = 1.0 - share;
        let aside = LEAST_SHARE_OF_A_STRAND_BESIDE_THE_HANDS / (self.at.len() - 1) as f64;

        if left <= aside {
            return None;
        }

        let below: Vec<f64> = [share]
            .into_iter()
            .chain(self.shares().filter(|one| *one > share + aside))
            .collect();
        let at: Vec<DVec3> = below.iter().map(|one| self.corner_at(*one).at).collect();
        let within: Vec<f32> = below
            .iter()
            .map(|one| ((one - share) / left) as f32)
            .collect();

        let mut piece = Self::strung(&Strung {
            at: &at,
            metres: (f64::from(self.scale) * left) as f32,
            wears: self.wears,
            holders: &[DAffine3::from_translation(from)],
            is_held_at: [true, false],
            shares: Some(&within),
            plane: self.plane,
        })?;

        piece.goes_on_from(self, [share, 1.0]);

        Some(piece)
    }

    pub fn goes_on_held(&mut self, around: &Around<'_>, grasp: &Grasp) -> DVec3 {
        let Some(end) = around.holders.first().map(|holder| holder.translation) else {
            return grasp.at;
        };

        let share = grasp.share.clamp(0.0, 1.0);
        let had = self.corner_at(share).at;

        let comes = METRES_A_SECOND_A_ROPE_COMES_TO_THE_HANDS + grasp.goes.length();
        let hands = had + (grasp.at - had).clamp_length_max(comes * around.seconds);

        let metres_above = f64::from(self.scale) * share;
        let above = Catenary::between([end, hands], metres_above, DVec3::NEG_Y);
        let end_goes = self
            .holders
            .first()
            .map_or(DVec3::ZERO, |was| (end - was.translation) / around.seconds);

        let below = self.hangs_below(share, had).map(|mut piece| {
            piece.goes_on(&Around {
                holders: &[DAffine3::from_translation(hands)],
                ..*around
            });

            piece
        });

        self.gets_ready(around);

        let shares: Vec<f64> = self.shares().collect();

        for (corner, own) in shares.into_iter().enumerate() {
            let laid = match &below {
                Some(piece) if own > share => piece.corner_at((own - share) / (1.0 - share)),

                _ => {
                    let along = (own / share.max(f64::EPSILON)).min(1.0);

                    Corner {
                        at: above.at(along),
                        speed: end_goes.lerp(grasp.goes, along).as_vec3(),
                    }
                }
            };

            self.at[corner] = near(laid.at, self.origin);
            self.speeds[corner] = laid.speed;
        }

        self.has_gone_on(around);
        self.still_for = 0;

        hands
    }
}
