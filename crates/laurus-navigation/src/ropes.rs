use glam::{DVec2, DVec3};

use crate::{
    ledges::LEAPT_ACROSS_AT_MOST,
    link::{By, Link, LinkId},
    mesh::{Mesh, Spot},
    seen::Seen,
    tile::TileAt,
};

const LEAPT_UP_TO_A_ROPE_AT_MOST: f64 = 1.5;
const RIGHT_UNDER_IT_WITHIN: f64 = 0.05;
const SHARE_OF_A_HEIGHT_THAT_IS_HIGHER_UP: f64 = 0.5;
const MOST_LEDGES_OF_A_ROPE: usize = 8;
const MOST_LEDGES_TRIED: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hanging {
    pub from: DVec3,
    pub metres: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grip {
    pub hands: f64,
    pub reach: f64,
    pub under_its_end: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Climbed {
    pub rope: Hanging,
    pub low: DVec3,
    pub high: DVec3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Free {
    BothWays,
    OnlyUp,
    No,
}

#[derive(Clone, Copy, Debug)]
struct Ground {
    spot: Spot,
    at: DVec3,
    aside: f64,
}

impl Hanging {
    pub fn lowest(&self) -> DVec3 {
        self.from - DVec3::Y * self.metres
    }

    pub fn aside(&self, at: DVec3) -> DVec2 {
        DVec2::new(at.x - self.from.x, at.z - self.from.z)
    }

    pub fn highest_feet(&self, grip: &Grip) -> f64 {
        self.from.y - grip.under_its_end - grip.hands
    }

    fn is_out_of_reach_by(&self, feet: DVec3, grip: &Grip) -> f64 {
        (self.lowest().y - feet.y - grip.hands - grip.reach).max(0.0)
    }

    fn may_reach(&self, tile: TileAt) -> bool {
        tile.distance_to(self.from) <= LEAPT_ACROSS_AT_MOST
    }
}

impl Mesh {
    pub fn hangs(&mut self, rope: u64, hanging: Hanging) {
        self.lets_go_of_the_rope(rope);
        self.ropes.insert(rope, hanging);
        self.ropes_anew.insert(rope);
    }

    pub fn takes_down(&mut self, rope: u64) {
        self.lets_go_of_the_rope(rope);
        self.ropes.remove(&rope);
        self.ropes_anew.remove(&rope);
    }

    pub(crate) fn ropes_are_sought_anew_about(&mut self, tile: TileAt) {
        let about: Vec<u64> = self
            .ropes
            .iter()
            .filter(|(_, hanging)| hanging.may_reach(tile))
            .map(|(rope, _)| *rope)
            .collect();

        for rope in about {
            self.lets_go_of_the_rope(rope);
            self.ropes_anew.insert(rope);
        }
    }

    pub fn ropes_are_linked(&mut self, grip: &Grip, is_free: &dyn Fn(&Climbed) -> Free) {
        if self.stride().seen != Seen::InDepth {
            return;
        }

        for rope in std::mem::take(&mut self.ropes_anew) {
            let Some(hanging) = self.ropes.get(&rope).copied() else {
                continue;
            };

            for (number, (ends, link, goes_back)) in
                (0..).zip(self.climbs_of(&hanging, grip, is_free))
            {
                let id = LinkId::Hung { rope, number };

                self.holds_by_a_rope(ends, Link { id, ..link }.costing(0.0), goes_back);
            }
        }
    }

    fn climbs_of(
        &self,
        hanging: &Hanging,
        grip: &Grip,
        is_free: &dyn Fn(&Climbed) -> Free,
    ) -> Vec<([Spot; 2], Link, bool)> {
        let grounds = self.grounds_about(hanging, grip);
        let lowest = hanging.lowest().y;

        let is_about_its_end = |ground: &&Ground| {
            ground.at.y <= lowest + grip.hands || ground.aside <= RIGHT_UNDER_IT_WITHIN
        };
        let Some(low) = grounds.iter().find(is_about_its_end).copied() else {
            return Vec::new();
        };

        let higher = low.at.y + self.stride().height * SHARE_OF_A_HEIGHT_THAT_IS_HIGHER_UP;
        let mut ledges: Vec<([Spot; 2], Link, bool)> = Vec::new();

        for ledge in grounds
            .iter()
            .filter(|ground| ground.at.y > higher && ground.aside > RIGHT_UNDER_IT_WITHIN)
            .take(MOST_LEDGES_TRIED)
        {
            let is_known = ledges.iter().any(|(_, link, _)| {
                (link.to.y - ledge.at.y).abs() <= self.stride().step
                    && hanging.aside(link.to).dot(hanging.aside(ledge.at)) > 0.0
            });

            if is_known {
                continue;
            }

            let climbed = Climbed {
                rope: *hanging,
                low: low.at,
                high: ledge.at,
            };
            let free = is_free(&climbed);

            if free == Free::No {
                continue;
            }

            let link = Link {
                id: LinkId::Hung { rope: 0, number: 0 },
                from: low.at,
                to: ledge.at,
                by: By::Rope,
                over: hanging.is_out_of_reach_by(low.at, grip),
                costs: 0.0,
                in_front_at: None,
                hangs: Some(*hanging),
            };

            ledges.push(([low.spot, ledge.spot], link, free == Free::BothWays));

            if ledges.len() == MOST_LEDGES_OF_A_ROPE {
                break;
            }
        }

        ledges
    }

    fn grounds_about(&self, hanging: &Hanging, grip: &Grip) -> Vec<Ground> {
        let under = DVec2::new(hanging.from.x, hanging.from.z);
        let highest = hanging.highest_feet(grip);
        let mut grounds: Vec<Ground> = Vec::new();

        for tile in TileAt::within(hanging.from, LEAPT_ACROSS_AT_MOST) {
            let Some(laid) = self.tile(tile) else {
                continue;
            };

            grounds.extend((0..laid.polygons.len() as u32).map(|polygon| {
                let at = laid.nearest_within(polygon, under);

                Ground {
                    spot: Spot { tile, polygon },
                    at,
                    aside: hanging.aside(at).length(),
                }
            }));
        }

        grounds.retain(|ground| {
            ground.aside <= LEAPT_ACROSS_AT_MOST
                && ground.at.y <= highest
                && hanging.is_out_of_reach_by(ground.at, grip) <= LEAPT_UP_TO_A_ROPE_AT_MOST
        });
        grounds.sort_by(|one, other| {
            one.aside
                .total_cmp(&other.aside)
                .then(other.at.y.total_cmp(&one.at.y))
                .then(one.spot.cmp(&other.spot))
        });
        grounds
    }

    pub fn links_of_the_rope(&self, rope: u64) -> impl Iterator<Item = &Link> {
        self.links()
            .filter(move |link| matches!(link.id, LinkId::Hung { rope: of, .. } if of == rope))
    }
}
