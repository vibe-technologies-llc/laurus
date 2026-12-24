use glam::DVec2;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Eased {
    pub at: DVec2,
    pub goes: DVec2,
    pub to: DVec2,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stands {
    pub places: [DVec2; 2],
    pub held: DVec2,
    pub middle: Eased,
    pub ahead: Eased,
    pub apart: Eased,
}

fn eased_along([at, goes]: [f64; 2], [from, to]: [f64; 2], after: f64, seconds: f64) -> [f64; 2] {
    let moves = (to - from) / seconds;

    if after <= 0.0 {
        return [to, moves];
    }

    let rate = 2.0 / after;
    let behind = moves * after;
    let off = at - (from - behind);

    let turns = goes - moves + rate * off;
    let left = (-rate * seconds).exp();
    let off = off + turns * seconds;

    [
        to - behind + off * left,
        moves + (turns - rate * off) * left,
    ]
}

impl Eased {
    pub fn at_rest(to: DVec2) -> Self {
        Self {
            at: to,
            goes: DVec2::ZERO,
            to,
        }
    }

    pub fn toward(&self, to: DVec2, after: [f64; 2], seconds: f64) -> Self {
        let [across, up] = [0, 1].map(|axis| {
            eased_along(
                [self.at[axis], self.goes[axis]],
                [self.to[axis], to[axis]],
                after[axis],
                seconds,
            )
        });

        Self {
            at: DVec2::new(across[0], up[0]),
            goes: DVec2::new(across[1], up[1]),
            to,
        }
    }
}

impl Stands {
    pub fn begun(places: [DVec2; 2], offset: DVec2) -> Self {
        let middle = middle_of(places);

        Self {
            places,
            held: middle,
            middle: Eased::at_rest(middle + offset),
            ahead: Eased::default(),
            apart: Eased::at_rest(places[1] - places[0]),
        }
    }

    pub fn toward(&self, other: &Self, share: f64) -> Self {
        let between = |one: Eased, other: Eased| Eased {
            at: one.at.lerp(other.at, share),
            ..other
        };

        Self {
            places: [0, 1].map(|end| self.places[end].lerp(other.places[end], share)),
            held: self.held.lerp(other.held, share),
            middle: between(self.middle, other.middle),
            ahead: between(self.ahead, other.ahead),
            apart: between(self.apart, other.apart),
        }
    }
}

pub fn middle_of([least, most]: [DVec2; 2]) -> DVec2 {
    least.midpoint(most)
}

#[cfg(test)]
mod tests {
    use glam::DVec2;

    use super::Eased;

    const A_SECOND: usize = 60;

    fn gone(steps: usize, each: f64, to: impl Fn(f64) -> f64) -> Eased {
        (1..=steps).fold(Eased::at_rest(DVec2::splat(to(0.0))), |eased, step| {
            eased.toward(DVec2::splat(to(step as f64 * each)), [0.4; 2], each)
        })
    }

    #[test]
    fn what_goes_evenly_is_followed_so_many_seconds_behind() {
        let eased = gone(5 * A_SECOND, 1.0 / 60.0, |seconds| seconds * 3.0);

        assert!((eased.at.x - (15.0 - 3.0 * 0.4)).abs() < 1e-6, "{eased:?}");
        assert!((eased.goes.x - 3.0).abs() < 1e-6, "{eased:?}");
    }

    #[test]
    fn an_even_way_is_followed_alike_in_steps_of_any_length() {
        let [fine, coarse] =
            [(600, 1e-3), (6, 0.1)].map(|(steps, each)| gone(steps, each, |seconds| seconds * 3.0));

        assert!(
            (fine.at.x - coarse.at.x).abs() < 1e-9,
            "{fine:?} {coarse:?}"
        );
        assert!((fine.goes.x - coarse.goes.x).abs() < 1e-9);
    }

    #[test]
    fn what_stops_is_come_up_to_and_never_overshot() {
        let mut eased = gone(A_SECOND, 1.0 / 60.0, |seconds| seconds * 3.0);

        let mut last = eased.at.x;

        for _ in 0..5 * A_SECOND {
            eased = eased.toward(DVec2::splat(3.0), [0.4; 2], 1.0 / 60.0);

            assert!(eased.at.x >= last && eased.at.x <= 3.0, "{eased:?}");

            last = eased.at.x;
        }

        assert!((last - 3.0).abs() < 1e-6, "{last}");
    }
}
