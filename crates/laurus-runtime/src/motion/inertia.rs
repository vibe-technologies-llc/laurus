use glam::{Quat, Vec3};
use laurus_asset::Nudge;

const SMALLEST: f32 = 1e-6;
const QUICKEST: f32 = 1e-4;
const FARTHEST: f32 = 1e4;
const FASTEST: f32 = 1e6;
const LONGEST: f32 = 60.0;
const TOWARD: usize = 0;
const PLACED: usize = 3;
const ABOUT: usize = 6;
const TURNED: usize = 9;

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

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Eased {
    toward: Vec3,
    placed: Decay,
    about: Vec3,
    turned: Decay,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Weighed {
    is_below: bool,
    decays: Decay,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Inertia {
    joints: Vec<Eased>,
    weights: Vec<Weighed>,
    since: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Posed {
    pub joints: Vec<(Vec3, Quat)>,
    pub weights: Vec<f32>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Nudges {
    pub joints: Vec<Nudge>,
    pub weights: Vec<f32>,
}

pub(super) type Joint = [f32; 12];

pub(super) type Weight = [f32; 3];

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

    const fn said(&self) -> [f32; 3] {
        [self.from, self.speed, self.lasts]
    }

    fn again([from, speed, lasts]: [f32; 3]) -> Self {
        Self::of(
            from.min(FARTHEST),
            speed.max(-FASTEST),
            lasts.clamp(0.0, LONGEST),
        )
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

fn a_way(said: [f32; 3]) -> Vec3 {
    let said = Vec3::from_array(said);

    if said.is_normalized() {
        said
    } else {
        said.normalize_or_zero()
    }
}

impl Eased {
    fn said(&self) -> Option<Joint> {
        let still = Decay::default();

        if self.placed == still && self.turned == still {
            return None;
        }

        let mut said = [0.0; 12];

        for (at, three) in [
            (TOWARD, self.toward.to_array()),
            (PLACED, self.placed.said()),
            (ABOUT, self.about.to_array()),
            (TURNED, self.turned.said()),
        ] {
            said[at..at + 3].copy_from_slice(&three);
        }

        Some(said)
    }

    fn again(said: Option<Joint>) -> Self {
        let Some(said) = said.filter(|said| said.iter().all(|number| number.is_finite())) else {
            return Self::default();
        };

        let three = |at: usize| [said[at], said[at + 1], said[at + 2]];
        let about = a_way(three(ABOUT));

        Self {
            toward: a_way(three(TOWARD)),
            placed: Decay::again(three(PLACED)),
            about,
            turned: if about == Vec3::ZERO {
                Decay::default()
            } else {
                Decay::again(three(TURNED))
            },
        }
    }
}

impl Weighed {
    fn between(was: f32, before: f32, is: f32, passed: f32, over: f32) -> Self {
        let apart = was - is;
        let is_below = apart < 0.0;
        let far = |weight: f32| {
            if is_below { is - weight } else { weight - is }
        };
        let speed = if passed == 0.0 {
            0.0
        } else {
            (far(was) - far(before)) / passed
        };

        let decays = Decay::of(far(was), speed, over);

        Self {
            is_below: is_below && decays != Decay::default(),
            decays,
        }
    }

    fn said(&self) -> Option<Weight> {
        let [from, speed, lasts] = self.decays.said();

        (self.decays != Decay::default()).then_some([
            if self.is_below { -from } else { from },
            speed,
            lasts,
        ])
    }

    fn again(said: Option<Weight>) -> Self {
        let Some([from, speed, lasts]) =
            said.filter(|said| said.iter().all(|number| number.is_finite()))
        else {
            return Self::default();
        };

        Self {
            is_below: from < 0.0,
            decays: Decay::again([from.abs(), speed, lasts]),
        }
    }

    fn at(&self, since: f32) -> f32 {
        let far = self.decays.at(since);

        if self.is_below { -far } else { far }
    }
}

impl Nudges {
    pub(super) const fn is_empty(&self) -> bool {
        self.joints.is_empty() && self.weights.is_empty()
    }
}

impl Posed {
    pub(super) fn nudged(&mut self, nudges: &Nudges) {
        for ((place, turn), nudge) in self.joints.iter_mut().zip(&nudges.joints) {
            *place += nudge.place;
            *turn = (nudge.turn * *turn).normalize();
        }

        for (weight, nudge) in self.weights.iter_mut().zip(&nudges.weights) {
            *weight += nudge;
        }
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
        if passed == 0.0 {
            0.0
        } else {
            (now - then) / passed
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
        was: &Posed,
        before: &Posed,
        is: &Posed,
        passed: f32,
        over: f32,
    ) -> Option<Self> {
        let joints = was
            .joints
            .iter()
            .zip(&before.joints)
            .zip(&is.joints)
            .map(|((was, before), is)| eased(*was, *before, *is, passed, over))
            .collect();
        let weights = was
            .weights
            .iter()
            .zip(&before.weights)
            .zip(&is.weights)
            .map(|((was, before), is)| Weighed::between(*was, *before, *is, passed, over))
            .collect();

        let inertia = Self {
            joints,
            weights,
            since: 0.0,
        };

        (!inertia.is_over()).then_some(inertia)
    }

    pub(super) fn again(
        since: f32,
        joints: impl IntoIterator<Item = Option<Joint>>,
        weights: impl IntoIterator<Item = Option<Weight>>,
    ) -> Option<Self> {
        let inertia = Self {
            joints: joints.into_iter().map(Eased::again).collect(),
            weights: weights.into_iter().map(Weighed::again).collect(),
            since: if since.is_finite() {
                since.clamp(0.0, LONGEST)
            } else {
                0.0
            },
        };

        (!inertia.is_over()).then_some(inertia)
    }

    pub(super) const fn since(&self) -> f32 {
        self.since
    }

    pub(super) fn joints(&self) -> impl Iterator<Item = Option<Joint>> {
        self.joints.iter().map(Eased::said)
    }

    pub(super) fn weights(&self) -> impl Iterator<Item = Option<Weight>> {
        self.weights.iter().map(Weighed::said)
    }

    pub(super) fn eases(&self) -> usize {
        self.joints.len()
    }

    pub(super) const fn stands_at(&mut self, since: f32) {
        self.since = since;
    }

    pub(super) fn of_a_model_with(mut self, morphs: usize) -> Self {
        if self.weights.len() != morphs {
            self.weights.clear();
        }

        self
    }

    pub(super) fn goes_on(&mut self, passed: f32) {
        self.since += passed.max(0.0);
    }

    pub(super) fn is_over(&self) -> bool {
        self.joints
            .iter()
            .all(|joint| self.since >= joint.placed.lasts && self.since >= joint.turned.lasts)
            && self
                .weights
                .iter()
                .all(|weight| self.since >= weight.decays.lasts)
    }

    pub(super) fn nudges(&self) -> Nudges {
        let joints = self
            .joints
            .iter()
            .map(|joint| Nudge {
                place: joint.toward * joint.placed.at(self.since),
                turn: if joint.about == Vec3::ZERO {
                    Quat::IDENTITY
                } else {
                    Quat::from_axis_angle(joint.about, joint.turned.at(self.since))
                },
            })
            .collect();
        let weights = self
            .weights
            .iter()
            .map(|weight| weight.at(self.since))
            .collect();

        Nudges { joints, weights }
    }
}

#[cfg(test)]
mod tests {
    use glam::{Quat, Vec3};

    use super::{Decay, Inertia, Posed};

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
    fn a_joint_sets_off_as_fast_as_it_went_told_by_where_it_was_or_by_where_it_would_have_been() {
        let posed = |along: f32, turned: f32| Posed {
            joints: vec![(Vec3::X * along, Quat::from_rotation_z(turned))],
            weights: vec![along],
        };
        let [was, a_little_before, a_little_after] =
            [(1.0, 0.8), (1.1, 0.9), (0.9, 0.7)].map(|(along, turned)| posed(along, turned));

        let is = posed(0.0, 0.0);

        let set_off = |other: &Posed, passed: f32| {
            let mut inertia = Inertia::between(&was, other, &is, passed, 0.5).expect("an offset");

            inertia.goes_on(0.01);

            let nudges = inertia.nudges();
            let (_, turned) = nudges.joints[0].turn.to_axis_angle();

            [nudges.joints[0].place.x, turned, nudges.weights[0]]
        };

        let by_before = set_off(&a_little_before, 0.1);
        let by_after = set_off(&a_little_after, -0.1);

        for ((one, other), from) in by_before.iter().zip(by_after).zip([1.0, 0.8, 1.0]) {
            assert!((one - other).abs() < 1e-4, "{by_before:?} {by_after:?}");
            assert!((from - one - 0.01).abs() < 1e-3, "{by_before:?}");
        }
    }

    #[test]
    fn a_pose_eased_from_another_is_that_one_at_the_switch_and_its_own_once_eased() {
        let posed = |place: Vec3, turn: Quat, weights: [f32; 3]| Posed {
            joints: vec![(place, turn)],
            weights: weights.to_vec(),
        };

        let was = posed(
            Vec3::new(1.0, 2.0, 0.0),
            Quat::from_rotation_z(1.0),
            [1.0, 0.0, 0.5],
        );
        let before = posed(
            Vec3::new(0.9, 2.0, 0.0),
            Quat::from_rotation_z(0.9),
            [0.9, 0.0, 0.5],
        );
        let is = posed(
            Vec3::new(-1.0, 0.0, 0.5),
            Quat::from_rotation_x(0.5),
            [0.25, 0.75, 0.5],
        );

        let mut inertia = Inertia::between(&was, &before, &is, 0.1, 0.3).expect("an offset");

        let mut at_once = is.clone();

        at_once.nudged(&inertia.nudges());

        assert!(at_once.joints[0].0.distance(was.joints[0].0) < 1e-5);
        assert!(at_once.joints[0].1.angle_between(was.joints[0].1) < 1e-4);
        assert_eq!(at_once.weights, was.weights);

        inertia.goes_on(0.1);

        let [falls, rises, rests] = inertia.nudges().weights[..] else {
            panic!("a nudge for each weight");
        };

        assert!(falls > 0.0 && falls < 0.75, "{falls}");
        assert!(rises < 0.0 && rises > -0.75, "{rises}");
        assert_eq!(rests, 0.0);

        inertia.goes_on(0.2);

        let mut eased = is.clone();

        eased.nudged(&inertia.nudges());

        assert!(inertia.is_over());
        assert_eq!(eased, is);
        assert!(Inertia::between(&is, &is, &is, 0.1, 0.3).is_none());
    }
}
