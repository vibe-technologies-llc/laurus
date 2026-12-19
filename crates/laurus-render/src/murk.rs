use glam::{DVec3, Mat3, Vec3};

use crate::{eye::in_columns, shaders};

const MOST_MURKS: usize = shaders::Frame::ZEROED.murk.len();
const LEAST_HALF: f32 = 1e-4;
const LEAST_EDGE: f32 = 1e-6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    Box,
    Ball,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Murk {
    pub form: Form,
    pub at: DVec3,
    pub turned: Mat3,
    pub half: Vec3,
    pub lost_a_metre: f32,
    pub reflects: Vec3,
    pub forward: f32,
    pub thins_over: f32,
}

impl Murk {
    const fn is_there(&self) -> bool {
        self.lost_a_metre > 0.0
    }

    fn metres_from(&self, eye: DVec3) -> f32 {
        ((self.at - eye).as_vec3().length() - self.half.length()).max(0.0)
    }

    fn edges(&self, half: Vec3) -> Vec3 {
        let across = match self.form {
            Form::Box => half,
            Form::Ball => Vec3::splat(half.min_element()),
        };

        (self.thins_over / across).clamp(Vec3::splat(LEAST_EDGE), Vec3::ONE)
    }

    fn written(&self, eye: DVec3) -> shaders::Murk {
        let half = self.half.max(Vec3::splat(LEAST_HALF));
        let within = Mat3::from_diagonal(half.recip()) * self.turned.transpose();
        let at = within * (eye - self.at).as_vec3();

        let rows = [0, 1, 2].map(|row| within.row(row).extend(at[row]).to_array());

        shaders::Murk {
            within_from_world: in_columns(&rows),
            colour: self.reflects.to_array(),
            thickness: self.lost_a_metre,
            edges: self.edges(half).to_array(),
            forward: self.forward,
            is_round: (self.form == Form::Ball).into(),
        }
    }
}

pub(crate) fn nearest(murks: &[Murk], eye: DVec3) -> (u32, [shaders::Murk; MOST_MURKS]) {
    let mut there: Vec<&Murk> = murks.iter().filter(|murk| murk.is_there()).collect();

    if there.len() > MOST_MURKS {
        there.sort_by(|one, other| one.metres_from(eye).total_cmp(&other.metres_from(eye)));
        there.truncate(MOST_MURKS);
    }

    let mut written = [shaders::Murk::ZEROED; MOST_MURKS];

    for (into, murk) in written.iter_mut().zip(&there) {
        *into = murk.written(eye);
    }

    (there.len() as u32, written)
}

#[cfg(test)]
mod tests {
    use glam::{DVec3, Mat3, Vec3, Vec4};

    use super::{Form, MOST_MURKS, Murk, nearest};

    fn mist(at: DVec3) -> Murk {
        Murk {
            form: Form::Box,
            at,
            turned: Mat3::IDENTITY,
            half: Vec3::new(2.0, 1.0, 4.0),
            lost_a_metre: 0.1,
            reflects: Vec3::ONE,
            forward: 0.0,
            thins_over: 0.5,
        }
    }

    #[test]
    fn what_a_murk_fills_is_found_in_it_from_minus_one_to_one_however_it_is_turned() {
        let eye = DVec3::new(1e6, 5.0, -3.0);

        let murk = Murk {
            turned: Mat3::from_rotation_y(0.7),
            ..mist(eye + DVec3::new(3.0, 1.0, -2.0))
        };
        let (_, written) = nearest(&[murk], eye);
        let rows = [0, 1, 2].map(|row| {
            Vec4::from([0, 1, 2, 3].map(|column| written[0].within_from_world[column][row]))
        });

        for corner in [Vec3::ONE, Vec3::new(-1.0, 1.0, -1.0), Vec3::ZERO] {
            let place = (murk.at - eye).as_vec3() + murk.turned * (corner * murk.half);
            let found = Vec3::from(rows.map(|row| row.dot(place.extend(1.0))));

            assert!((found - corner).length() < 1e-5, "{found} for {corner}");
        }

        assert!((Vec3::from(written[0].edges) - Vec3::new(0.25, 0.5, 0.125)).length() < 1e-6);
    }

    #[test]
    fn of_more_than_can_be_held_the_nearest_are_kept_and_what_takes_nothing_is_none() {
        let murks: Vec<Murk> = (0..40)
            .rev()
            .map(|index| mist(DVec3::X * 100.0 * f64::from(index)))
            .collect();
        let (count, written) = nearest(&murks, DVec3::ZERO);
        let nothing = Murk {
            lost_a_metre: 0.0,
            ..mist(DVec3::ZERO)
        };

        assert_eq!(count as usize, MOST_MURKS);
        assert!(
            written
                .iter()
                .any(|murk| murk.within_from_world[3][0] == 0.0)
        );
        assert!(
            written
                .iter()
                .all(|murk| murk.within_from_world[3][0].abs() * 2.0 < 1600.0)
        );
        assert_eq!(nearest(&[nothing], DVec3::ZERO).0, 0);
    }
}
