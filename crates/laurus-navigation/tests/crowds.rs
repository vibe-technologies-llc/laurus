use glam::{DVec2, DVec3};
use laurus_navigation::{Crowd, Mover, Oncoming};

const STEP: f64 = 1.0 / 60.0;
const RADIUS: f64 = 0.3;
const SPEED: f64 = 1.4;
const IN_EACH: usize = 8;

#[test]
fn two_crowds_crossing_keep_apart_and_all_arrive() {
    let crowd = Crowd::default();
    let mut movers = Vec::new();
    let mut goals = Vec::new();

    for one in 0..IN_EACH {
        let across = (one as f64 - IN_EACH as f64 / 2.0) * 1.0;

        movers.push(DVec3::new(-10.0, 0.0, across));
        goals.push(DVec2::new(10.0, across));
        movers.push(DVec3::new(across, 0.0, -10.0));
        goals.push(DVec2::new(across, 10.0));
    }

    let mut velocities = vec![DVec2::ZERO; movers.len()];
    let mut closest = f64::INFINITY;

    for _ in 0..(60 * 60) {
        let asked: Vec<Mover> = movers
            .iter()
            .zip(&goals)
            .zip(&velocities)
            .map(|((at, goal), velocity)| {
                let left = *goal - DVec2::new(at.x, at.z);

                Mover {
                    at: *at,
                    velocity: *velocity,
                    wanted: left.clamp_length_max(SPEED * left.length().min(1.0)),
                    radius: RADIUS,
                    height: 1.8,
                    fastest: SPEED,
                    gives_way: true,
                }
            })
            .collect();

        velocities = crowd.steered(&asked, STEP);

        for (at, velocity) in movers.iter_mut().zip(&velocities) {
            *at += DVec3::new(velocity.x, 0.0, velocity.y) * STEP;
        }

        for (index, one) in movers.iter().enumerate() {
            for other in &movers[index + 1..] {
                closest = closest.min(one.distance(*other));
            }
        }
    }

    let furthest = movers
        .iter()
        .zip(&goals)
        .map(|(at, goal)| DVec2::new(at.x, at.z).distance(*goal))
        .fold(0.0, f64::max);

    assert!(closest > 2.0 * RADIUS * 0.9, "{closest}");
    assert!(furthest < 0.1, "{furthest}");
}

#[test]
fn one_who_does_not_give_way_is_gone_around_by_one_who_does() {
    let crowd = Crowd::default();
    let mut walker = DVec3::new(-5.0, 0.0, 0.0);
    let mut standing = DVec3::new(0.0, 0.0, 0.0);
    let mut velocity = DVec2::ZERO;
    let mut closest = f64::INFINITY;

    for _ in 0..(60 * 20) {
        let left = DVec2::new(5.0 - walker.x, -walker.z);
        let asked = [
            Mover {
                at: walker,
                velocity,
                wanted: left.clamp_length_max(SPEED * left.length().min(1.0)),
                radius: RADIUS,
                height: 1.8,
                fastest: SPEED,
                gives_way: true,
            },
            Mover {
                at: standing,
                velocity: DVec2::ZERO,
                wanted: DVec2::ZERO,
                radius: RADIUS,
                height: 1.8,
                fastest: 0.0,
                gives_way: false,
            },
        ];

        let steered = crowd.steered(&asked, STEP);

        velocity = steered[0];
        walker += DVec3::new(velocity.x, 0.0, velocity.y) * STEP;
        standing += DVec3::new(steered[1].x, 0.0, steered[1].y) * STEP;
        closest = closest.min(walker.distance(standing));
    }

    assert!(closest > 2.0 * RADIUS * 0.95, "{closest}");
    assert!(walker.distance(DVec3::new(5.0, 0.0, 0.0)) < 0.1, "{walker}");
}

#[test]
fn what_comes_faster_than_one_walks_is_stepped_aside_of_and_never_walked_ahead_of() {
    const ROUND: f64 = 0.4;

    let crowd = Crowd::default();
    let mut walker = DVec3::new(-5.0, 0.0, 0.0);
    let mut velocity = DVec2::ZERO;
    let mut thing = [-0.3, 0.3].map(|across| DVec3::new(6.0, 0.0, across));
    let mut closest = f64::INFINITY;

    for _ in 0..60 * 12 {
        let left = DVec2::new(5.0 - walker.x, -walker.z);
        let one = Mover {
            at: walker,
            velocity,
            wanted: left.clamp_length_max(SPEED * left.length().min(1.0)),
            radius: RADIUS,
            height: 1.8,
            fastest: SPEED,
            gives_way: true,
        };
        let rounds = thing
            .map(|at| Mover {
                at,
                velocity: DVec2::new(-3.0, 0.0),
                wanted: DVec2::new(-3.0, 0.0),
                radius: ROUND,
                height: 1.0,
                fastest: 3.0,
                gives_way: false,
            })
            .to_vec();

        velocity = crowd.steered_past(&[one], &[vec![Oncoming { rounds }]], STEP)[0];
        walker += DVec3::new(velocity.x, 0.0, velocity.y) * STEP;

        for at in &mut thing {
            at.x -= 3.0 * STEP;
            closest = closest.min(walker.distance(*at));
        }

        assert!(velocity.length() <= SPEED + 1e-9, "{velocity}");
        assert!(walker.x > -5.1, "{walker}");
    }

    assert!(closest > (ROUND + RADIUS) * 0.95, "{closest}");
    assert!(walker.distance(DVec3::new(5.0, 0.0, 0.0)) < 0.1, "{walker}");
}
