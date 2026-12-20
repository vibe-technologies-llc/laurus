use bevy_ecs::entity::Entity;
use glam::{DQuat, DVec3, Vec3};
use laurus_physics::{Body, Moving, Socket};
use laurus_scene::Place;

use crate::yard::{A_SECOND, Yard, at, slab};

const A_HAIR: f64 = 0.1;
const DEGREES_PAST_A_LIMIT: f64 = 1.5;
const DEGREES_PAST_A_LIMIT_IN_A_CHAIN: f64 = 2.5;

struct Limb {
    yard: Yard,
    bone: Entity,
}

#[derive(Clone, Copy, Debug, Default)]
struct Swung {
    leans: f64,
    twists: f64,
}

fn swung(place: &Place) -> Swung {
    let turned = DQuat::from_mat3(&place.turned().as_dmat3());
    let twists = 2.0 * turned.y.atan2(turned.w).to_degrees();

    Swung {
        leans: (turned * DVec3::Y).angle_between(DVec3::Y).to_degrees(),
        twists: twists - 360.0 * (twists / 360.0).round(),
    }
}

fn no_further_than(leans: f32, twists: f32) -> Socket {
    Socket {
        leans: Some(leans),
        twists: Some(twists),
        ..Socket::default()
    }
}

fn bone(gravity: f32) -> Body {
    Body {
        kilograms: Some(10.0),
        gravity,
        ..Body::default()
    }
}

impl Limb {
    fn of(socket: Socket, stands: Place, body: Body) -> Self {
        let mut yard = Yard::empty();

        let socket = yard.put((at([0.0, 5.0, 0.0]), socket));
        let bone = yard.put_in(socket, (stands, slab([0.2, 1.0, 0.2]), body));

        yard.steps(1);

        Self { yard, bone }
    }

    fn hanging(socket: Socket, gravity: f32) -> Self {
        Self::of(socket, at([0.0, -0.5, 0.0]), bone(gravity))
    }

    fn standing(socket: Socket) -> Self {
        Self::of(socket, at([0.0, 0.5, 0.0]), bone(1.0))
    }

    fn pushed(self, spin: Vec3) -> Self {
        let velocity = spin.cross(self.yard.at(self.bone).as_vec3());

        self.moving_as(Moving { velocity, spin })
    }

    fn moving_as(mut self, moves: Moving) -> Self {
        *self
            .yard
            .world
            .get_mut::<Moving>(self.bone)
            .expect("moving") = moves;
        self
    }

    fn farthest_in(&mut self, steps: usize) -> Swung {
        let mut farthest = Swung::default();

        for _ in 0..steps {
            self.yard.steps(1);

            let now = self.swung();

            farthest.leans = farthest.leans.max(now.leans);
            farthest.twists = farthest.twists.max(now.twists.abs());
        }

        farthest
    }

    fn swung(&self) -> Swung {
        swung(self.yard.place(self.bone))
    }
}

fn all_around() -> impl Iterator<Item = Vec3> {
    (0..12).map(|hour| {
        let (z, x) = (hour as f32 * 30.0).to_radians().sin_cos();

        Vec3::new(x, 0.0, z)
    })
}

#[test]
fn a_socket_leans_as_far_to_every_side_and_no_further() {
    for leans in [10.0, 45.0, 120.0] {
        let reaches = f64::from(leans) - A_HAIR..f64::from(leans) + DEGREES_PAST_A_LIMIT;

        for side in all_around() {
            let mut falls = Limb::standing(no_further_than(leans, 20.0)).pushed(side * 0.3);
            let mut is_pushed = Limb::hanging(no_further_than(leans, 20.0), 0.0).pushed(side * 5.0);

            let fell = falls.farthest_in(A_SECOND * 6);
            let went = is_pushed.farthest_in(A_SECOND * 6);

            assert!(reaches.contains(&fell.leans), "{leans} to {side}: {fell:?}");
            assert!(reaches.contains(&went.leans), "{leans} to {side}: {went:?}");
            assert!(
                (falls.swung().leans - f64::from(leans)).abs() < A_HAIR,
                "{:?}",
                falls.swung()
            );
        }
    }
}

#[test]
fn a_socket_twists_as_far_either_way_and_no_further() {
    for twists in [10.0, 60.0] {
        let reaches = f64::from(twists) - A_HAIR..f64::from(twists) + DEGREES_PAST_A_LIMIT;

        for spin in [5.0, -5.0] {
            let mut turns =
                Limb::hanging(no_further_than(40.0, twists), 1.0).pushed(Vec3::Y * spin);
            let mut tumbles =
                Limb::hanging(no_further_than(40.0, twists), 0.0).pushed(Vec3::new(3.0, spin, 1.0));

            let turned = turns.farthest_in(A_SECOND * 3);
            let tumbled = tumbles.farthest_in(A_SECOND * 10);

            assert!(reaches.contains(&turned.twists), "{spin}: {turned:?}");
            assert!(reaches.contains(&tumbled.twists), "{spin}: {tumbled:?}");
            assert!(
                tumbled.leans < 40.0 + DEGREES_PAST_A_LIMIT,
                "{spin}: {tumbled:?}"
            );
        }
    }
}

#[test]
fn within_its_limits_a_socket_swings_as_one_without_them() {
    for side in all_around() {
        let mut limited = Limb::hanging(no_further_than(30.0, 30.0), 1.0).pushed(side);
        let mut free = Limb::hanging(Socket::default(), 1.0).pushed(side);

        for _ in 0..A_SECOND * 4 {
            limited.yard.steps(1);
            free.yard.steps(1);

            let apart = limited.yard.at(limited.bone) - free.yard.at(free.bone);

            assert!(apart.length() < 1e-6, "{side}: {apart}");
        }
    }
}

#[test]
fn a_chain_of_limbs_does_not_fold_through_itself() {
    let mut yard = Yard::empty();
    let mut bones: Vec<Entity> = Vec::new();

    for _ in 0..4 {
        let socket = no_further_than(30.0, 15.0);
        let socket = match bones.last() {
            None => yard.put((at([0.0; 3]), socket)),
            Some(above) => yard.put_in(*above, (at([0.0, -0.25, 0.0]), socket)),
        };

        bones.push(yard.put_in(
            socket,
            (at([0.0, -0.25, 0.0]), slab([0.12, 0.5, 0.12]), bone(1.0)),
        ));
    }

    yard.steps(1);

    for (bone, spin) in [(bones[0], -10.0), (bones[3], 10.0)] {
        yard.world.get_mut::<Moving>(bone).expect("moving").spin = Vec3::new(spin, spin, -spin);
    }

    for _ in 0..A_SECOND * 10 {
        yard.steps(1);

        for bone in &bones {
            let bends = swung(yard.place(*bone));

            assert!(
                bends.leans < 30.0 + DEGREES_PAST_A_LIMIT_IN_A_CHAIN,
                "{bends:?}"
            );
            assert!(
                bends.twists.abs() < 15.0 + DEGREES_PAST_A_LIMIT_IN_A_CHAIN,
                "{bends:?}"
            );
        }
    }
}

#[test]
fn a_limb_put_back_half_way_through_its_swing_goes_on_to_the_same_limits() {
    let socket = no_further_than(50.0, 20.0);
    let mut goes_on = Limb::standing(socket.clone()).pushed(Vec3::new(0.6, 2.0, 0.2));

    goes_on.yard.steps(A_SECOND / 2);

    let half_way = goes_on.swung();
    let stood = goes_on.yard.place(goes_on.bone).clone();
    let moved = *goes_on
        .yard
        .world
        .get::<Moving>(goes_on.bone)
        .expect("moving");

    let mut comes_back = Limb::of(socket, stood, bone(1.0)).moving_as(moved);

    let farthest = comes_back.farthest_in(A_SECOND * 6);

    goes_on.yard.steps(A_SECOND * 6);

    let ends = goes_on.yard.at(goes_on.bone) - comes_back.yard.at(comes_back.bone);

    assert!(
        half_way.leans > 5.0 && half_way.leans < 45.0,
        "{half_way:?}"
    );
    assert!(farthest.leans < 50.0 + DEGREES_PAST_A_LIMIT, "{farthest:?}");
    assert!(
        farthest.twists < 20.0 + DEGREES_PAST_A_LIMIT,
        "{farthest:?}"
    );
    assert!(ends.length() < 0.05, "{ends}");
}
