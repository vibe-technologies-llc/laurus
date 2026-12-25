use glam::{DAffine3, DVec3, Vec3};

use super::{Around, Hung, RopePiece, Strung, near};
use crate::cloth::Catenary;

const LEAST_SHARE_OF_A_STRAND_BESIDE_THE_HANDS: f64 = 0.25;
const METRES_A_SECOND_A_ROPE_COMES_TO_THE_HANDS: f64 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grasp {
    pub share: f64,
    pub at: DVec3,
    pub goes: DVec3,
}

pub struct HeldByHands {
    share: f64,
    hands: DVec3,
    goes: DVec3,
    end_goes: DVec3,
    way_above: Catenary,
    above: Option<Hung>,
    below: Option<Hung>,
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

    fn is_led_above(&self, share: f64, way: &Catenary) -> Option<Self> {
        let aside = LEAST_SHARE_OF_A_STRAND_BESIDE_THE_HANDS / (self.at.len() - 1) as f64;

        if share <= aside {
            return None;
        }

        let above: Vec<f64> = self
            .shares()
            .filter(|one| *one < share - aside)
            .chain([share])
            .collect();
        let from: Vec<DVec3> = above.iter().map(|one| self.corner_at(*one).at).collect();
        let within: Vec<f32> = above.iter().map(|one| (one / share) as f32).collect();

        let mut piece = Self::strung(&Strung {
            at: &from,
            metres: (f64::from(self.scale) * share) as f32,
            wears: self.wears,
            holders: &[],
            is_held_at: [false; 2],
            shares: Some(&within),
            plane: self.plane,
        })?;

        let stood = piece.at.clone();
        let leads = above
            .iter()
            .map(|one| near(way.at(one / share), piece.origin))
            .collect();

        piece.is_led_from(stood, leads);

        Some(piece)
    }

    pub fn is_taken_hold_of(&self, around: &Around<'_>, grasp: &Grasp) -> Option<HeldByHands> {
        let end = around.holders.first()?.translation;
        let share = grasp.share.clamp(0.0, 1.0);
        let had = self.corner_at(share).at;

        let comes = METRES_A_SECOND_A_ROPE_COMES_TO_THE_HANDS + grasp.goes.length();
        let hands = had + (grasp.at - had).clamp_length_max(comes * around.seconds);

        let metres_above = f64::from(self.scale) * share;
        let way_above = Catenary::between([end, hands], metres_above, DVec3::NEG_Y);
        let end_goes = self
            .holders
            .first()
            .map_or(DVec3::ZERO, |was| (end - was.translation) / around.seconds);

        let mut above = self
            .piece
            .and_then(|_| self.is_led_above(share, &way_above));
        let mut below = self.hangs_below(share, had);

        if let Some(piece) = self.piece {
            for (part, begins) in [(&mut above, 0.0), (&mut below, metres_above as f32)] {
                if let Some(part) = part {
                    part.is_a_piece_of(RopePiece {
                        begins: piece.begins + begins,
                        ..piece
                    });
                }
            }
        }

        Some(HeldByHands {
            share,
            hands,
            goes: grasp.goes,
            end_goes,
            way_above,
            above,
            below,
        })
    }

    pub fn lies_in_the_hands(&mut self, around: &Around<'_>, held: &HeldByHands) {
        self.gets_ready(around);

        let shares: Vec<f64> = self.shares().collect();
        let share = held.share;

        for (corner, own) in shares.into_iter().enumerate() {
            let laid = match &held.below {
                Some(piece) if own > share => piece.corner_at((own - share) / (1.0 - share)),

                _ => {
                    let along = (own / share.max(f64::EPSILON)).min(1.0);

                    Corner {
                        at: held.way_above.at(along),
                        speed: held.end_goes.lerp(held.goes, along).as_vec3(),
                    }
                }
            };

            self.at[corner] = near(laid.at, self.origin);
            self.speeds[corner] = laid.speed;
        }

        self.has_gone_on(around);
        self.still_for = 0;
    }
}

impl HeldByHands {
    pub fn goes_on_by_itself(&mut self, around: &Around<'_>) {
        let holders = [self.holds_what_is_below()];

        if let Some(piece) = &mut self.below {
            piece.goes_on(&Around {
                holders: &holders,
                ..*around
            });
        }
    }

    pub const fn hands(&self) -> DVec3 {
        self.hands
    }

    pub fn holds_what_is_below(&self) -> DAffine3 {
        DAffine3::from_translation(self.hands)
    }

    pub fn above_and_below(&mut self) -> [Option<&mut Hung>; 2] {
        [self.above.as_mut(), self.below.as_mut()]
    }
}
