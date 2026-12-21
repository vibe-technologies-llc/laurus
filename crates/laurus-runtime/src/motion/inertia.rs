use glam::{Quat, Vec3};
use laurus_asset::Nudge;

const SMALLEST: f32 = 1e-6;
const QUICKEST: f32 = 1e-4;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Decay {
    from: f32,
    speed: f32,
    eased: f32,
    cubed: f32,
    fourth: f32,
    fifth: f32,
    lasts: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Eased {
    toward: Vec3,
    placed: Decay,
    about: Vec3,
    turned: Decay,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Inertia {
    joints: Vec<Eased>,
    since: f32,
}

pub(super) type Posed = Vec<(Vec3, Quat)>;

impl Decay {
    pub(super) fn of(from: f32, speed: f32, over: f32) -> Self {
        if from <= SMALLEST || over <= QUICKEST || !from.is_finite() {
            return Self::default();
        }

        let speed = if speed.is_finite() {
            speed.min(0.0)
        } else {
            0.0
        };
        let lasts = if speed < 0.0 {
            over.min(-5.0 * from / speed)
        } else {
            over
        };

        if lasts <= QUICKEST {
            return Self::default();
        }

        let [x, v, t] = [from, speed, lasts].map(f64::from);

        let a = ((-8.0 * v * t - 20.0 * x) / (t * t)).max(0.0);
        let squared = a * t * t;

        Self {
            from,
            speed,
            eased: (a / 2.0) as f32,
            cubed: (-(3.0 * squared + 12.0 * v * t + 20.0 * x) / (2.0 * t.powi(3))) as f32,
            fourth: ((3.0 * squared + 16.0 * v * t + 30.0 * x) / (2.0 * t.powi(4))) as f32,
            fifth: (-(squared + 6.0 * v * t + 12.0 * x) / (2.0 * t.powi(5))) as f32,
            lasts,
        }
    }

    pub(super) fn at(&self, since: f32) -> f32 {
        if since >= self.lasts {
            return 0.0;
        }

        let t = since.max(0.0);

        ((((self.fifth * t + self.fourth) * t + self.cubed) * t + self.eased) * t + self.speed) * t
            + self.from
    }
}

fn twist_about(turn: Quat, axis: Vec3) -> f32 {
    let turn = if turn.w < 0.0 { -turn } else { turn };

    2.0 * turn.xyz().dot(axis).atan2(turn.w)
}

fn eased(
    was: (Vec3, Quat),
    before: (Vec3, Quat),
    is: (Vec3, Quat),
    passed: f32,
    over: f32,
) -> Eased {
    let speed_of = |now: f32, then: f32| {
        if passed > 0.0 {
            (now - then) / passed
        } else {
            0.0
        }
    };

    let apart = was.0 - is.0;
    let far = apart.length();

    let toward = if far > SMALLEST {
        apart / far
    } else {
        Vec3::ZERO
    };

    let turn = (was.1 * is.1.inverse()).normalize();
    let turn = if turn.w < 0.0 { -turn } else { turn };
    let (about, angle) = turn.to_axis_angle();

    let about = if about.is_finite() && angle > SMALLEST {
        about
    } else {
        Vec3::ZERO
    };
    let angle = if about == Vec3::ZERO { 0.0 } else { angle };

    let before_far = (before.0 - is.0).dot(toward);
    let before_angle = twist_about((before.1 * is.1.inverse()).normalize(), about);

    Eased {
        toward,
        placed: Decay::of(far, speed_of(far, before_far), over),
        about,
        turned: Decay::of(angle, speed_of(angle, before_angle), over),
    }
}

impl Inertia {
    pub(super) fn between(
        was: &[(Vec3, Quat)],
        before: &[(Vec3, Quat)],
        is: &[(Vec3, Quat)],
        passed: f32,
        over: f32,
    ) -> Option<Self> {
        let joints: Vec<Eased> = was
            .iter()
            .zip(before)
            .zip(is)
            .map(|((was, before), is)| eased(*was, *before, *is, passed, over))
            .collect();

        let inertia = Self { joints, since: 0.0 };

        (!inertia.is_over()).then_some(inertia)
    }

    pub(super) fn goes_on(&mut self, passed: f32) {
        self.since += passed.max(0.0);
    }

    pub(super) fn is_over(&self) -> bool {
        self.joints
            .iter()
            .all(|joint| self.since >= joint.placed.lasts && self.since >= joint.turned.lasts)
    }

    pub(super) fn nudges(&self) -> Vec<Nudge> {
        self.joints
            .iter()
            .map(|joint| Nudge {
                place: joint.toward * joint.placed.at(self.since),
                turn: if joint.about == Vec3::ZERO {
                    Quat::IDENTITY
                } else {
                    Quat::from_axis_angle(joint.about, joint.turned.at(self.since))
                },
            })
            .collect()
    }
}

pub(super) fn nudged(posed: &mut Posed, nudges: &[Nudge]) {
    for ((place, turn), nudge) in posed.iter_mut().zip(nudges) {
        *place += nudge.place;
        *turn = (nudge.turn * *turn).normalize();
    }
}

#[cfg(test)]
mod tests {
    use glam::{Quat, Vec3};

    use super::{Decay, Inertia, nudged};

    const A_STEP: f32 = 1e-3;

    fn slope(decay: &Decay, at: f32) -> f32 {
        (decay.at(at + A_STEP) - decay.at(at - A_STEP)) / (2.0 * A_STEP)
    }

    #[test]
    fn an_offset_decays_from_where_it_was_as_fast_as_it_went_to_nothing_at_rest() {
        for (from, speed, over) in [
            (1.0, 0.0, 0.5),
            (2.0, -3.0, 0.4),
            (0.5, -20.0, 1.0),
            (1.0, 4.0, 0.3),
        ] {
            let decay = Decay::of(from, speed, over);
            let ends = decay.lasts;

            assert!((decay.at(0.0) - from).abs() < 1e-6);
            assert!(
                (slope(&decay, A_STEP) - f32::min(speed, 0.0)).abs() < 0.05 * (1.0 + speed.abs()),
                "{from} {speed}"
            );
            assert!(ends <= over + 1e-6);
            assert!(
                decay.at(ends - 1e-4).abs() < 1e-4,
                "{from} {speed} {}",
                decay.at(ends - 1e-4)
            );
            assert!(slope(&decay, ends - 2.0 * A_STEP).abs() < 0.05);
            assert_eq!(decay.at(ends), 0.0);
            assert_eq!(decay.at(ends + 1.0), 0.0);
        }
    }

    #[test]
    fn an_offset_that_comes_quickly_back_is_not_carried_past_nothing() {
        let decay = Decay::of(1.0, -50.0, 1.0);

        for step in 0..=1000 {
            assert!(decay.at(step as f32 * 1e-3) >= -1e-5);
        }
    }

    #[test]
    fn a_pose_eased_from_another_is_that_one_at_the_switch_and_its_own_once_eased() {
        let was = vec![(Vec3::new(1.0, 2.0, 0.0), Quat::from_rotation_z(1.0))];
        let before = vec![(Vec3::new(0.9, 2.0, 0.0), Quat::from_rotation_z(0.9))];
        let is = vec![(Vec3::new(-1.0, 0.0, 0.5), Quat::from_rotation_x(0.5))];

        let mut inertia = Inertia::between(&was, &before, &is, 0.1, 0.3).expect("an offset");

        let mut at_once = is.clone();

        nudged(&mut at_once, &inertia.nudges());

        assert!(at_once[0].0.distance(was[0].0) < 1e-5);
        assert!(at_once[0].1.angle_between(was[0].1) < 1e-4);

        inertia.goes_on(0.3);

        let mut eased = is.clone();

        nudged(&mut eased, &inertia.nudges());

        assert!(inertia.is_over());
        assert_eq!(eased, is);
        assert!(Inertia::between(&is, &is, &is, 0.1, 0.3).is_none());
    }
}
