use bevy_ecs::entity::Entity;
use glam::{DAffine3, DVec3, Vec3};
use laurus_physics::{
    Around, Blowing, Body, Catenary, Hung, Moving, Nearby, Past, Physics, Solid, Strung, Wears,
};

use crate::yard::{A_SECOND, Yard, at, slab};

const STEP: f64 = 1.0 / A_SECOND as f64;
const THICK: f32 = 0.01;

const WEARS: Wears = Wears {
    weighs: 0.3,
    stiff: 0.1,
    drag: 0.02,
    thick: THICK,
    friction: 0.6,
    meets_itself: false,
    meets_cloths: false,
    meets_cables: false,
};

struct Rope {
    hung: Hung,
    holders: Vec<DAffine3>,
}

impl Rope {
    fn between(ends: [DVec3; 2], metres: f64, strands: u32) -> Self {
        Self::held_as(
            Catenary::between(ends, metres, DVec3::NEG_Y),
            &ends,
            metres,
            strands,
        )
    }

    fn held_as(hangs: Catenary, ends: &[DVec3], metres: f64, strands: u32) -> Self {
        let at = (0..=strands)
            .map(|corner| hangs.at(f64::from(corner) / f64::from(strands)))
            .collect::<Vec<_>>();
        let holders = ends
            .iter()
            .map(|end| DAffine3::from_translation(*end))
            .collect::<Vec<_>>();

        let hung = Hung::strung(&Strung {
            at: &at,
            metres: metres as f32,
            wears: WEARS,
            holders: &holders,
            is_held_at: [true, true],
            shares: None,
            plane: None,
        })
        .expect("it has two corners and more");

        Self { hung, holders }
    }

    fn goes_on(&mut self, nearby: &[Nearby], blowing: Blowing) {
        self.hung.goes_on(&Around {
            seconds: STEP,
            holders: &self.holders,
            limbs: &[],
            nearby,
            blowing,
        });
    }

    fn hangs(&mut self, seconds: usize) {
        for _ in 0..seconds * A_SECOND {
            self.goes_on(&[], Blowing::default());
        }
    }

    fn hangs_among(&mut self, yard: &mut Yard, seconds: usize, past: Option<Entity>) {
        for _ in 0..seconds * A_SECOND {
            self.takes_a_step_among(yard, past);
        }
    }

    fn takes_a_step_among(&mut self, yard: &mut Yard, past: Option<Entity>) {
        yard.steps(1);

        let [least, most] = self.hung.reach();

        let nearby = yard.world.resource::<Physics>().nearby(
            [least - DVec3::ONE, most + DVec3::ONE],
            Past::default(),
            |entity| Some(entity) == past,
        );

        self.goes_on(&nearby, Blowing::default());
    }

    fn corners(&self) -> Vec<DVec3> {
        self.hung.how_it_hangs().corners().collect()
    }

    fn metres(&self) -> f64 {
        self.corners()
            .windows(2)
            .map(|ends| ends[0].distance(ends[1]))
            .sum()
    }

    fn lowest(&self) -> f64 {
        self.corners()
            .iter()
            .map(|at| at.y)
            .fold(f64::INFINITY, f64::min)
    }
}

fn wind(along: DVec3) -> Blowing {
    Blowing {
        velocity: along,
        blown: DVec3::ZERO,
    }
}

#[test]
fn a_rope_let_hang_sags_as_far_as_a_catenary_of_its_length() {
    let ends = [DVec3::new(-3.0, 4.0, 0.0), DVec3::new(3.0, 5.0, 0.0)];

    for metres in [6.4, 7.5, 12.0] {
        let hangs = Catenary::between(ends, metres, DVec3::NEG_Y);
        let lowest = (0..=400)
            .map(|place| hangs.at(f64::from(place) / 400.0).y)
            .fold(f64::INFINITY, f64::min);

        let mut rope = Rope::between(ends, metres, 48);

        rope.hangs(12);

        let sags = 4.5 - lowest;
        let off = (rope.lowest() - lowest).abs() / sags;

        assert!(off < 0.03, "{metres}: {} for {lowest}", rope.lowest());
        assert!((rope.metres() / metres - 1.0).abs() < 0.01);
        assert!(rope.hung.is_at_rest(), "{metres}: {}", rope.hung.fastest());
    }
}

#[test]
fn a_rope_keeps_its_length_however_its_end_is_swung() {
    let ends = [DVec3::new(-2.0, 5.0, 0.0), DVec3::new(2.0, 5.0, 0.0)];
    let mut rope = Rope::between(ends, 5.0, 40);
    let mut most = 0.0_f64;

    for step in 0..6 * A_SECOND {
        let turned = step as f64 * STEP * 4.0;

        rope.holders[1].translation =
            DVec3::new(2.0 * turned.cos(), 5.0 + turned.sin(), 1.5 * turned.sin());
        rope.goes_on(&[], Blowing::default());

        most = most.max((rope.metres() / 5.0 - 1.0).abs());
    }

    assert!(most < 0.02, "{most}");
}

#[test]
fn a_rope_pulled_taut_is_straight() {
    let ends = [DVec3::new(-2.5, 3.0, 0.0), DVec3::new(2.5, 3.0, 1.0)];
    let metres = ends[0].distance(ends[1]);

    let mut rope = Rope::between(ends, metres, 32);

    rope.hangs(3);

    let goes = (ends[1] - ends[0]).normalize();

    for at in rope.corners() {
        let aside = (at - ends[0]).reject_from_normalized(goes).length();

        assert!(aside < 0.02, "{at} is {aside} aside");
    }
}

#[test]
fn a_taut_rope_whose_end_is_swung_stays_straight() {
    let mut rope = Rope::between([DVec3::Y * 4.0, DVec3::new(1.2, 2.8, 0.0)], 1.7, 12);
    let mut most = 0.0_f64;

    for step in 0..6 * A_SECOND {
        let turned = 0.9 * (step as f64 * STEP * 2.4).cos();
        let goes = DVec3::new(turned.sin(), -turned.cos(), 0.0);

        rope.holders[1].translation = DVec3::Y * 4.0 + goes * 1.7;
        rope.goes_on(&[], Blowing::default());

        if step > A_SECOND {
            for at in rope.corners() {
                let aside = (at - DVec3::Y * 4.0).reject_from_normalized(goes).length();

                most = most.max(aside);
            }
        }
    }

    assert!(most < 0.03, "{most}");
}

#[test]
fn a_rope_held_by_one_end_hangs_straight_down_and_rests() {
    let end = DVec3::new(0.0, 4.0, 0.0);
    let aside = Catenary::loose(end, 2.0, DVec3::new(0.6, -0.8, 0.0));

    let mut rope = Rope::held_as(aside, &[end], 2.0, 16);

    rope.hangs(40);

    assert!((rope.lowest() - 2.0).abs() < 0.02, "{}", rope.lowest());
    assert!(rope.hung.is_at_rest(), "{}", rope.hung.fastest());
}

#[test]
fn a_rope_leans_with_the_wind_and_the_more_the_harder_it_blows() {
    let ends = [DVec3::new(-3.0, 5.0, 0.0), DVec3::new(3.0, 5.0, 0.0)];
    let mut leans = Vec::new();

    for speed in [0.0, 4.0, 12.0] {
        let mut rope = Rope::between(ends, 6.6, 40);
        let mut leant = 0.0;

        for step in 0..8 * A_SECOND {
            rope.goes_on(&[], wind(DVec3::Z * speed).goes_on(step as f64 * STEP));

            if step >= 4 * A_SECOND {
                leant += rope.corners()[20].z / (4 * A_SECOND) as f64;
            }
        }

        leans.push(leant);
    }

    assert!(leans[0].abs() < 1e-3, "{leans:?}");
    assert!(leans[1] > 0.02, "{leans:?}");
    assert!(leans[2] > leans[1] * 3.0, "{leans:?}");
}

#[test]
fn a_rope_lies_over_an_edge_and_on_the_ground_and_rests() {
    let mut yard = Yard::with_ground();

    yard.put((at([0.0, 0.5, 0.0]), slab([1.0, 1.0, 1.0])));

    let end = DVec3::new(-0.3, 1.02, 0.0);
    let along = Catenary::loose(end, 2.6, DVec3::X);

    let mut rope = Rope::held_as(along, &[end], 2.6, 26);

    rope.hangs_among(&mut yard, 25, None);

    let corners = rope.corners();

    for at in &corners {
        let is_in_the_box = at.x.abs() < 0.495 && at.z.abs() < 0.495 && at.y < 0.995;

        assert!(!is_in_the_box, "{at}");
        assert!(at.y > 0.0, "{at}");
    }

    for ends in corners.windows(2) {
        let middle = ends[0].midpoint(ends[1]);

        assert!(middle.x < 0.49 || middle.y < 0.98 || middle.y > 1.0);
        assert!(
            middle.x.abs() > 0.49 || middle.y > 0.98 || middle.z.abs() > 0.49,
            "{middle}"
        );
    }

    assert!(rope.lowest() < 0.05, "{}", rope.lowest());
    assert!(rope.hung.is_at_rest(), "{}", rope.hung.fastest());
}

#[test]
fn a_ball_thrown_at_a_rope_between_its_points_pushes_it_and_never_goes_through() {
    let mut yard = Yard::empty();

    let ball = yard.put((
        at([0.05, 2.0, 1.0]),
        Solid {
            shape: "ball".to_owned(),
            size: [0.2; 3],
            ..Solid::default()
        },
        Body {
            gravity: 0.0,
            ..Body::default()
        },
    ));

    yard.steps(1);
    yard.world
        .get_mut::<Moving>(ball)
        .expect("it is a body")
        .velocity = Vec3::NEG_Z * 3.0;

    let ends = [DVec3::new(-1.0, 2.4, 0.0), DVec3::new(1.0, 2.4, 0.0)];
    let mut rope = Rope::between(ends, 2.2, 8);

    let lowest = rope.lowest();

    assert!((lowest - 2.0).abs() < 0.08, "{lowest}");

    let mut pushed = 0.0_f64;
    let mut nearest = f64::INFINITY;

    for _ in 0..A_SECOND {
        rope.takes_a_step_among(&mut yard, None);

        let middle = yard.at(ball);
        let corners = rope.corners();

        pushed = pushed.min(corners[4].z);

        for ends in corners.windows(2) {
            let along = ends[1] - ends[0];
            let share = (middle - ends[0]).dot(along) / along.length_squared();

            let on = ends[0] + along * share.clamp(0.0, 1.0);

            nearest = nearest.min(on.distance(middle));
        }
    }

    assert!(yard.at(ball).z < -0.5);
    assert!(pushed < -0.1, "{pushed}");
    assert!(nearest > 0.085, "{nearest}");
}
