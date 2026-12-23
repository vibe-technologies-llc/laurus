use glam::{DVec3, Mat3, Vec3};

use crate::{
    bodies::{Bodies, Cast, Posing},
    crowd::{Crowd, Wind},
    error::Result,
    placings::{Edition, Placings},
    scene::Placing,
    trodden::{Treading, Trod},
    world::{Stock, World},
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Ball {
    pub centre: DVec3,
    pub radius: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Disturbed {
    Everywhere,
    Within(Vec<Ball>),
}

struct Known {
    edition: Edition,
    stock: Stock,
    reshaped: u64,
    holed: u64,
    balls: Vec<Option<Ball>>,
}

#[derive(Default)]
pub(crate) struct Stood {
    known: Option<Known>,
}

pub(crate) struct Moved {
    edition: Edition,
    stock: Stock,
    reshaped: u64,
    holed: u64,
    slots: u32,
    is_all: bool,
    now: Vec<(u32, Option<Ball>)>,
}

#[derive(Clone, Copy)]
pub(crate) struct Strewing<'a> {
    pub crowds: &'a [Crowd],
    pub wind: Option<&'a Wind>,
    pub eye: DVec3,
    pub trod: &'a [Trod],
}

impl Ball {
    pub(crate) fn meets(&self, other: &Self) -> bool {
        let reach = f64::from(self.radius) + f64::from(other.radius);

        self.centre.distance_squared(other.centre) <= reach * reach
    }

    fn of(placing: &Placing, cast: &Cast) -> Self {
        let half = Vec3::new(1.0, cast.high, 1.0) * cast.grid.half;
        let centre = Vec3::from(cast.grid.centre) + cast.over.centre * half;
        let halves = placing.turned * Mat3::from_diagonal(cast.over.half * half);
        let reach = halves.x_axis.abs() + halves.y_axis.abs() + halves.z_axis.abs();

        Self {
            centre: placing.at + (placing.turned * centre).as_dvec3(),
            radius: reach.length(),
        }
    }
}

impl Disturbed {
    pub(crate) fn touches(&self, ball: &Ball) -> bool {
        match self {
            Self::Everywhere => true,
            Self::Within(balls) => balls.iter().any(|other| other.meets(ball)),
        }
    }

    pub(crate) fn is_nothing(&self) -> bool {
        matches!(self, Self::Within(balls) if balls.is_empty())
    }

    fn and(&mut self, more: Ball) {
        if let Self::Within(balls) = self {
            balls.push(more);
        }
    }

    pub(crate) fn by_what_is_strewn(
        &mut self,
        world: &World,
        now: Strewing<'_>,
        before: Strewing<'_>,
    ) {
        let is_otherwise = now.eye != before.eye || now.crowds != before.crowds;
        let is_blown = now.wind != before.wind;
        let is_trodden_otherwise = now.trod != before.trod;

        let treading = [now, before].map(|seen| Treading::seen_from(seen.trod, seen.eye));
        let is_trodden = |crowd: &Crowd| {
            crowd.yields > 0.0
                && crowd
                    .ball(world)
                    .is_none_or(|ball| treading.iter().any(|treading| treading.is_over(&ball)))
        };

        let changed = now.crowds.iter().chain(before.crowds).filter(|crowd| {
            is_otherwise
                || (is_blown && crowd.bows > 0.0)
                || (is_trodden_otherwise && is_trodden(crowd))
        });

        for crowd in changed {
            match crowd.ball(world) {
                Some(ball) => self.and(ball),
                None => *self = Self::Everywhere,
            }
        }
    }
}

impl Stood {
    pub(crate) fn follows(
        &self,
        world: &World,
        placings: &Placings,
        (bodies, posing): (&Bodies, &Posing),
    ) -> Result<(Moved, Disturbed)> {
        let stock = world.stock();
        let ball_of = |slot: u32| -> Result<Option<Ball>> {
            placings
                .get(slot)
                .map(|placing| Ok(Ball::of(placing, &bodies.cast(world, placing, posing)?)))
                .transpose()
        };
        let held = self
            .known
            .as_ref()
            .filter(|known| known.stock.is_dressed_alike(&stock))
            .and_then(|known| Some((known, placings.changed_since(&known.edition)?)));
        let moved = |is_all, now| Moved {
            edition: placings.edition(),
            stock: stock.clone(),
            reshaped: world.reshaped(),
            holed: world.holed(),
            slots: placings.slots(),
            is_all,
            now,
        };

        let Some((known, changed)) = held else {
            let all = (0..placings.slots())
                .map(|slot| Ok((slot, ball_of(slot)?)))
                .collect::<Result<_>>()?;

            return Ok((moved(true, all), Disturbed::Everywhere));
        };

        let mut changed: Vec<u32> = changed
            .chain(posing.bent_anew.iter().copied())
            .chain(world.slots_reshaped_since(placings, known.reshaped))
            .chain(world.slots_holed_since(placings, known.holed))
            .collect();

        changed.sort_unstable();
        changed.dedup();

        let now = changed
            .into_iter()
            .map(|slot| Ok((slot, ball_of(slot)?)))
            .collect::<Result<Vec<_>>>()?;
        let disturbed = now
            .iter()
            .flat_map(|(slot, ball)| {
                let before = known.balls.get(*slot as usize).copied().flatten();

                [before, *ball]
            })
            .flatten()
            .chain(
                known
                    .balls
                    .iter()
                    .skip(placings.slots() as usize)
                    .copied()
                    .flatten(),
            )
            .collect();

        Ok((moved(false, now), Disturbed::Within(disturbed)))
    }

    pub(crate) fn saw(&mut self, moved: Option<Moved>) {
        let Some(Moved {
            edition,
            stock,
            reshaped,
            holed,
            slots,
            is_all,
            now,
        }) = moved
        else {
            self.known = None;

            return;
        };

        let mut balls = self
            .known
            .take()
            .filter(|_| !is_all)
            .map_or_else(Vec::new, |known| known.balls);

        balls.resize(slots as usize, None);

        for (slot, ball) in now {
            if let Some(held) = balls.get_mut(slot as usize) {
                *held = ball;
            }
        }

        self.known = Some(Known {
            edition,
            stock,
            reshaped,
            holed,
            balls,
        });
    }
}
