use std::sync::Arc;

use glam::{DAffine3, DVec3, Mat3, Quat, Vec3};
use rapier3d_f64::prelude::{Pose, SharedShape, TriMeshFlags};

use super::innards::Innards;
use crate::form::vector;

const PASCALS_OF_THE_SOFTEST: f32 = 1e3;
const TIMES_AS_STIFF_IS_THE_STIFFEST: f32 = 1e3;
const TIMES_AS_HARD_TO_PRESS_TOGETHER: f32 = 25.0;
const SETTLES_A_SECOND_AT_LEAST: f32 = 0.6;
const TIMES_AS_FAST_THE_DEADEST_SETTLES: f32 = 100.0;
const SHARE_A_SWING_LOSES_OF_WHAT_A_WOBBLE_DOES: f32 = 0.2;
const FASTEST: f32 = 60.0;
const FASTEST_ONE_PLACE_IS_PUSHED: f32 = 8.0;
const FASTEST_AT_REST: f32 = 0.01;
const FASTEST_ONE_NODE_FLUTTERS_AT_REST: f32 = 0.2;
const STEPS_STILL_BEFORE_IT_RESTS: u32 = 45;
const TIMES_AS_FIRM_AS_ONE: f32 = 3.0;
const SHARE_DRAWN_BACK_TO_ITS_SHAPE: f32 = 0.06;
const METRES_A_SECOND_IT_IS_DRAWN_BACK: f32 = 1.0;
const TURNS_TO_FIND_HOW_IT_LIES: usize = 8;
const METRES_FROM_ITS_ORIGIN_IT_MAY_GO: f32 = 32.0;
const SHARE_OF_WHAT_PRESSES_IT_THAT_KEEPS_IT_FROM_ROLLING: f32 = 0.02;
const SHARE_OF_ITS_SIZE_THAT_IS_ROUNDING: f32 = 1e-4;
const LEAST_LONG: f32 = 1e-9;
const LEAST_TURNED: f32 = 1e-6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Feel {
    pub stiff: f32,
    pub weighs: f32,
    pub settles: f32,
    pub friction: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Crumpled {
    pub from: DVec3,
    pub at: Vec<Vec3>,
    pub speeds: Vec<Vec3>,
    pub turned: Quat,
    pub scale: f32,
    pub still_for: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Pinned {
    pub node: u32,
    pub by: u32,
    pub within: DVec3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Going {
    pub middle: Vec3,
    pub velocity: Vec3,
    pub spin: Vec3,
}

#[derive(Clone, Copy, Debug)]
struct Spring {
    between: [u32; 2],
    length: f32,
    gives: f32,
}

#[derive(Clone, Copy, Debug)]
struct Room {
    nodes: [u32; 4],
    six_times: f32,
    gives: f32,
}

pub(super) struct Lump {
    pub innards: Arc<Innards>,
    pub feel: Feel,
    pub scale: f32,
    pub origin: DVec3,
    pub at: Vec<Vec3>,
    pub was: Vec<Vec3>,
    pub before: Vec<Vec3>,
    pub speeds: Vec<Vec3>,
    pub lightness: Vec<f32>,
    pub pins: Vec<Pinned>,
    pub turned: Quat,
    pub still_for: u32,
    pub rests: bool,
    pub masses: Vec<f32>,
    springs: Vec<Spring>,
    rooms: Vec<Room>,
    pub is_inside_out: bool,
    holds_its_shape: f32,
}

pub(super) fn near(at: DVec3, origin: DVec3) -> Vec3 {
    (at - origin).as_vec3()
}

fn inverse_of(inertia: Mat3) -> Mat3 {
    let least = inertia.to_cols_array().into_iter().fold(0.0, f32::max) * 1e-6;
    let firm = inertia + Mat3::from_diagonal(Vec3::splat(least));

    if firm.determinant() > 0.0 {
        firm.inverse()
    } else {
        Mat3::ZERO
    }
}

impl Feel {
    fn pascals(&self) -> f32 {
        PASCALS_OF_THE_SOFTEST * TIMES_AS_STIFF_IS_THE_STIFFEST.powf(self.stiff.clamp(0.0, 1.0))
    }

    fn share_lost_in(&self, seconds: f32) -> f32 {
        let a_second = SETTLES_A_SECOND_AT_LEAST
            * TIMES_AS_FAST_THE_DEADEST_SETTLES.powf(self.settles.clamp(0.0, 1.0));

        1.0 - (-a_second * seconds).exp()
    }
}

impl Going {
    fn goes_at(&self, at: Vec3) -> Vec3 {
        self.velocity + self.spin.cross(at - self.middle)
    }
}

impl Lump {
    pub fn new(innards: Arc<Innards>, feel: Feel, stands: &DAffine3) -> Self {
        let origin = stands.translation.round();
        let scale = stands.matrix3.x_axis.length() as f32;

        let at: Vec<Vec3> = innards
            .rest
            .iter()
            .map(|rest| near(stands.transform_point3(rest.as_dvec3()), origin))
            .collect();
        let turned = (stands.matrix3 * (1.0 / f64::from(scale))).as_mat3();

        let mut lump = Self {
            speeds: vec![Vec3::ZERO; at.len()],
            was: at.clone(),
            before: at.clone(),
            lightness: vec![0.0; at.len()],
            masses: vec![0.0; at.len()],
            at,
            innards,
            feel,
            scale,
            origin,
            pins: Vec::new(),
            turned: Quat::from_mat3(&turned).normalize(),
            still_for: 0,
            rests: false,
            springs: Vec::new(),
            rooms: Vec::new(),
            is_inside_out: false,
            holds_its_shape: 0.0,
        };

        lump.feels_as(feel);
        lump
    }

    pub fn feels_as(&mut self, feel: Feel) {
        let scale = self.scale;
        let cubed = scale * scale * scale;
        let stretches = feel.pascals();
        let presses = stretches * TIMES_AS_HARD_TO_PRESS_TOGETHER;

        let long = self.innards.room().cbrt() * scale;

        self.feel = feel;
        self.holds_its_shape = TIMES_AS_FIRM_AS_ONE * stretches / (feel.weighs * long * long);
        self.masses = self
            .innards
            .rooms
            .iter()
            .map(|room| (room * cubed * feel.weighs).max(f32::MIN_POSITIVE))
            .collect();
        self.lightness = self.masses.iter().map(|mass| 1.0 / mass).collect();
        self.springs = self
            .innards
            .edges
            .iter()
            .map(|edge| {
                let length = edge.length * scale;

                Spring {
                    between: edge.between,
                    length,
                    gives: length * length / (stretches * edge.room * cubed),
                }
            })
            .collect();
        self.rooms = self
            .innards
            .tets
            .iter()
            .map(|tet| Room {
                nodes: tet.nodes,
                six_times: tet.room * cubed * 6.0,
                gives: tet.room * cubed * 36.0 / presses,
            })
            .collect();
    }

    pub fn lies_as(&mut self, how: &Crumpled) -> bool {
        let fits = how.at.len() == self.at.len() && how.speeds.len() == self.at.len();

        if fits {
            if self.is_of_the_size(how.scale) {
                self.scale = how.scale;
                self.feels_as(self.feel);
            }

            self.origin = how.from;
            self.at.clone_from(&how.at);
            self.was.clone_from(&how.at);
            self.speeds.clone_from(&how.speeds);
            self.turned = how.turned;
            self.still_for = how.still_for;
            self.rests = self.still_for >= STEPS_STILL_BEFORE_IT_RESTS
                && self.speeds.iter().all(|speed| *speed == Vec3::ZERO);
        }

        fits
    }

    pub fn how_it_lies(&self) -> Crumpled {
        Crumpled {
            from: self.origin,
            at: self.at.clone(),
            speeds: self.speeds.clone(),
            turned: self.turned,
            scale: self.scale,
            still_for: self.still_for,
        }
    }

    pub fn is_of_the_size(&self, scale: f32) -> bool {
        (self.scale - scale).abs() <= scale * SHARE_OF_ITS_SIZE_THAT_IS_ROUNDING
    }

    pub fn weighs(&self) -> f32 {
        self.masses.iter().sum()
    }

    pub fn is_held(&self) -> bool {
        !self.pins.is_empty()
    }

    pub fn bears_its_holders(&self) -> bool {
        self.pins
            .first()
            .is_some_and(|pin| self.lightness[pin.node as usize] > 0.0)
    }

    pub fn reach(&self) -> [DVec3; 2] {
        self.at
            .iter()
            .fold([Vec3::INFINITY, Vec3::NEG_INFINITY], |[least, most], at| {
                [least.min(*at), most.max(*at)]
            })
            .map(|end| self.origin + end.as_dvec3())
    }

    pub fn nodes(&self) -> impl Iterator<Item = DVec3> {
        self.at.iter().map(|at| self.origin + at.as_dvec3())
    }

    pub fn has_gone_since(&self, were: &[DVec3]) -> f64 {
        self.nodes()
            .zip(were)
            .map(|(at, was)| at.distance_squared(*was))
            .fold(0.0, f64::max)
            .sqrt()
    }

    pub fn fastest(&self) -> f32 {
        self.speeds
            .iter()
            .map(|speed| speed.length_squared())
            .fold(0.0, f32::max)
            .sqrt()
    }

    fn went_farthest(&self) -> f32 {
        self.at
            .iter()
            .zip(&self.was)
            .map(|(at, was)| at.distance_squared(*was))
            .fold(0.0, f32::max)
            .sqrt()
    }

    fn went_as_a_whole(&self) -> f32 {
        let went: f32 = self
            .at
            .iter()
            .zip(&self.was)
            .zip(&self.masses)
            .map(|((at, was), mass)| at.distance_squared(*was) * mass)
            .sum();

        (went / self.weighs()).sqrt()
    }

    fn middle(&self) -> Vec3 {
        let whole = self.weighs();

        self.at
            .iter()
            .zip(&self.masses)
            .map(|(at, mass)| *at * *mass)
            .sum::<Vec3>()
            / whole
    }

    pub fn going(&self) -> Going {
        self.going_of(|_| true)
    }

    fn its_holders_go(&self) -> Option<Going> {
        let is_held_fast = |node: usize| self.lightness[node] == 0.0;

        (0..self.at.len())
            .any(is_held_fast)
            .then(|| self.going_of(is_held_fast))
    }

    fn going_of(&self, is_among: impl Fn(usize) -> bool) -> Going {
        let parts = || {
            self.at
                .iter()
                .zip(&self.speeds)
                .zip(&self.masses)
                .enumerate()
                .filter(|(node, _)| is_among(*node))
                .map(|(_, ((at, speed), mass))| (at, speed, mass))
        };
        let whole: f32 = parts().map(|(_, _, mass)| mass).sum();

        let middle = parts().map(|(at, _, mass)| *at * *mass).sum::<Vec3>() / whole;
        let velocity = parts().map(|(_, speed, mass)| *speed * *mass).sum::<Vec3>() / whole;

        let mut turns = Vec3::ZERO;
        let mut inertia = Mat3::ZERO;

        for (at, speed, mass) in parts() {
            let arm = *at - middle;
            let across = Mat3::from_cols(arm * arm.x, arm * arm.y, arm * arm.z);

            turns += arm.cross(*speed - velocity) * *mass;
            inertia += (Mat3::from_diagonal(Vec3::splat(arm.length_squared())) - across) * *mass;
        }

        Going {
            middle,
            velocity,
            spin: inverse_of(inertia) * turns,
        }
    }

    pub fn stands(&self) -> DAffine3 {
        let middle = self.origin + self.middle().as_dvec3();
        let turned = Mat3::from_quat(self.turned).as_dmat3() * f64::from(self.scale);

        DAffine3 {
            matrix3: turned,
            translation: middle - turned * self.innards.middle.as_dvec3(),
        }
    }

    pub fn is_moved_by(&mut self, by: &DAffine3) {
        let origin = by.transform_point3(self.origin).round();
        let turns = by.matrix3.as_mat3();

        for at in self.at.iter_mut().chain(&mut self.was) {
            *at = near(by.transform_point3(self.origin + at.as_dvec3()), origin);
        }

        for speed in &mut self.speeds {
            *speed = turns * *speed;
        }

        self.origin = origin;
        self.turned = (Quat::from_mat3(&turns) * self.turned).normalize();
        self.is_woken();
    }

    pub fn goes_at(&mut self, velocity: Vec3, spin: Vec3) {
        let going = self.going();
        let [faster, turned] = [velocity - going.velocity, spin - going.spin];

        for (at, speed) in self.at.iter().zip(&mut self.speeds) {
            *speed += faster + turned.cross(*at - going.middle);
        }

        self.is_woken();
    }

    pub fn is_pushed(&mut self, impulse: Vec3) {
        let faster = impulse / self.weighs();

        for speed in &mut self.speeds {
            *speed += faster;
        }

        self.is_woken();
    }

    pub fn is_twisted(&mut self, impulse: Vec3) {
        let middle = self.middle();
        let inertia: Mat3 = self
            .at
            .iter()
            .zip(&self.masses)
            .map(|(at, mass)| {
                let arm = *at - middle;
                let across = Mat3::from_cols(arm * arm.x, arm * arm.y, arm * arm.z);

                (Mat3::from_diagonal(Vec3::splat(arm.length_squared())) - across) * *mass
            })
            .fold(Mat3::ZERO, |all, one| all + one);
        let spins = inverse_of(inertia) * impulse;

        for (at, speed) in self.at.iter().zip(&mut self.speeds) {
            *speed += spins.cross(*at - middle);
        }

        self.is_woken();
    }

    pub fn is_pushed_at(&mut self, impulse: Vec3, at: DVec3) {
        let at = near(at, self.origin);
        let reach = self.innards.longest_edge * self.scale;
        let far = |node: &u32| self.at[*node as usize].distance(at);

        let nearest = self
            .innards
            .on_the_skin
            .iter()
            .map(far)
            .fold(f32::INFINITY, f32::min);
        let felt: Vec<(usize, f32)> = self
            .innards
            .on_the_skin
            .iter()
            .map(|node| (*node as usize, 1.0 - (far(node) - nearest) / reach))
            .filter(|(_, share)| *share > 0.0)
            .collect();
        let whole: f32 = felt.iter().map(|(_, share)| share).sum();

        let fastest = felt
            .iter()
            .map(|(node, share)| impulse.length() * share / whole / self.masses[*node])
            .fold(0.0, f32::max);
        let felt_there = (FASTEST_ONE_PLACE_IS_PUSHED / fastest.max(f32::MIN_POSITIVE)).min(1.0);
        let felt_by_all = impulse * (1.0 - felt_there);
        let arm = at - self.middle();

        for (node, share) in felt {
            self.speeds[node] += impulse * (felt_there * share / whole / self.masses[node]);
        }

        self.is_pushed(felt_by_all);
        self.is_twisted(arm.cross(felt_by_all));
    }

    pub const fn is_woken(&mut self) {
        self.still_for = 0;
        self.rests = false;
    }

    pub fn gets_ready(&mut self) {
        let strays = self.at.first().map_or(Vec3::ZERO, |at| at.round());

        if strays.abs().max_element() > METRES_FROM_ITS_ORIGIN_IT_MAY_GO {
            self.origin += strays.as_dvec3();

            for at in &mut self.at {
                *at -= strays;
            }
        }

        self.was.clone_from(&self.at);
        self.before.clone_from(&self.at);
        self.turns_with_it();
        self.is_inside_out = self.is_inside_out_somewhere();
    }

    fn is_inside_out_somewhere(&self) -> bool {
        self.rooms.iter().any(|room| {
            let [a, b, c, d] = room.nodes.map(|node| self.at[node as usize]);

            (b - a).cross(c - a).dot(d - a) <= 0.0
        })
    }

    fn turns_with_it(&mut self) {
        let middle = self.middle();
        let mut leans = Mat3::ZERO;

        for ((at, rest), mass) in self.at.iter().zip(&self.innards.rest).zip(&self.masses) {
            let from = *rest - self.innards.middle;
            let to = (*at - middle) * *mass;

            leans += Mat3::from_cols(to * from.x, to * from.y, to * from.z);
        }

        self.turned = turned_most_like(leans, self.turned);
    }

    pub fn goes_freely(&mut self, seconds: f32, falls: Vec3) {
        self.before.clone_from(&self.at);

        for ((at, speed), lightness) in self
            .at
            .iter_mut()
            .zip(&mut self.speeds)
            .zip(&self.lightness)
        {
            if *lightness > 0.0 {
                *speed = (*speed + falls * seconds).clamp_length_max(FASTEST);
                *at += *speed * seconds;
            }
        }
    }

    pub fn springs_back(&mut self, seconds: f32) {
        let a_turn = 1.0 / (seconds * seconds);

        self.is_drawn_to_its_shape(seconds);

        for number in 0..self.springs.len() {
            self.is_as_long_as_it_was(number, a_turn);
        }

        for number in 0..self.rooms.len() {
            self.fills_its_room(number, a_turn);
        }
    }

    fn is_drawn_to_its_shape(&mut self, seconds: f32) {
        self.turns_with_it();

        let middle = self.middle();
        let turned = Mat3::from_quat(self.turned) * self.scale;
        let holds = self.holds_its_shape * seconds * seconds;
        let held = holds / (1.0 + holds);
        let [drawn, farthest] = if self.is_inside_out {
            [
                SHARE_DRAWN_BACK_TO_ITS_SHAPE,
                METRES_A_SECOND_IT_IS_DRAWN_BACK * seconds,
            ]
        } else {
            [0.0; 2]
        };

        for ((at, rest), lightness) in self
            .at
            .iter_mut()
            .zip(&self.innards.rest)
            .zip(&self.lightness)
        {
            if *lightness > 0.0 {
                let off = middle + turned * (*rest - self.innards.middle) - *at;

                *at += off * held + (off * drawn).clamp_length_max(farthest);
            }
        }
    }

    fn is_as_long_as_it_was(&mut self, number: usize, a_turn: f32) {
        let Spring {
            between: [one, other],
            length,
            gives,
        } = self.springs[number];

        let [one, other] = [one as usize, other as usize];

        let both = self.lightness[one] + self.lightness[other];
        let apart = self.at[other] - self.at[one];
        let long = apart.length();

        if both == 0.0 || long < LEAST_LONG {
            return;
        }

        let by = apart * ((long - length) / (long * (both + gives * a_turn)));

        self.at[one] += by * self.lightness[one];
        self.at[other] -= by * self.lightness[other];
    }

    fn fills_its_room(&mut self, number: usize, a_turn: f32) {
        let Room {
            nodes,
            six_times,
            gives,
        } = self.rooms[number];
        let nodes = nodes.map(|node| node as usize);
        let [a, b, c, d] = nodes.map(|node| self.at[node]);
        let light = nodes.map(|node| self.lightness[node]);

        let [ab, ac, ad] = [b - a, c - a, d - a];

        let toward_b = ac.cross(ad);
        let toward_c = ad.cross(ab);
        let toward_d = ab.cross(ac);

        let toward = [
            -(toward_b + toward_c + toward_d),
            toward_b,
            toward_c,
            toward_d,
        ];

        let whole: f32 = toward
            .iter()
            .zip(light)
            .map(|(toward, light)| toward.length_squared() * light)
            .sum();
        let whole = whole + gives * a_turn;

        if whole <= f32::MIN_POSITIVE {
            return;
        }

        let by = (six_times - ab.dot(toward_b)) / whole;

        for ((node, toward), light) in nodes.into_iter().zip(toward).zip(light) {
            self.at[node] += toward * (by * light);
        }
    }

    pub fn goes_as_it_went(&mut self, seconds: f32) {
        for ((at, before), speed) in self.at.iter().zip(&self.before).zip(&mut self.speeds) {
            *speed = (*at - *before) / seconds;
        }
    }

    pub fn has_gone_on(&mut self, seconds: f32, is_among_what_moves: bool) {
        let lost = self.feel.share_lost_in(seconds);
        let going = self.going();
        let held = self.its_holders_go();

        for ((at, speed), lightness) in self.at.iter().zip(&mut self.speeds).zip(&self.lightness) {
            if *lightness > 0.0 {
                let as_one = going.goes_at(*at);
                let with_its_holders = held.map_or(Vec3::ZERO, |held| {
                    (held.goes_at(*at) - as_one) * SHARE_A_SWING_LOSES_OF_WHAT_A_WOBBLE_DOES
                });

                *speed += (as_one + with_its_holders - *speed) * lost;
            }
        }

        self.turns_with_it();

        let is_still = self.went_as_a_whole() < FASTEST_AT_REST * seconds
            && self.went_farthest() < FASTEST_ONE_NODE_FLUTTERS_AT_REST * seconds;

        self.still_for = if is_still {
            self.still_for.saturating_add(1)
        } else {
            0
        };
        self.rests = self.still_for >= STEPS_STILL_BEFORE_IT_RESTS && !is_among_what_moves;

        if self.rests {
            self.speeds.fill(Vec3::ZERO);
        }
    }

    pub fn rolls_less(&mut self, pressed: f32) {
        let half_as_long = self.innards.room().cbrt() * self.scale / 2.0;
        let most = SHARE_OF_WHAT_PRESSES_IT_THAT_KEEPS_IT_FROM_ROLLING * pressed
            / (self.weighs() * half_as_long);
        let going = self.going();

        let less = going.spin.clamp_length_max(most);

        for ((at, speed), lightness) in self.at.iter().zip(&mut self.speeds).zip(&self.lightness) {
            if *lightness > 0.0 {
                *speed -= less.cross(*at - going.middle);
            }
        }
    }

    pub fn stays_as_it_is(&mut self) {
        self.was.clone_from(&self.at);
    }

    pub fn has_come_apart(&self) -> bool {
        !self
            .at
            .iter()
            .chain(&self.speeds)
            .all(|part| part.is_finite())
    }

    pub fn skin(&self) -> Option<(DVec3, SharedShape)> {
        let middle = self.middle();
        let corners = self
            .at
            .iter()
            .map(|at| vector((*at - middle).as_dvec3()))
            .collect();
        let shape = SharedShape::trimesh_with_flags(
            corners,
            self.innards.skin.clone(),
            TriMeshFlags::ORIENTED,
        )
        .ok()?;

        Some((self.origin + middle.as_dvec3(), shape))
    }

    pub fn room_now(&self) -> f32 {
        self.rooms
            .iter()
            .map(|room| {
                let [a, b, c, d] = room.nodes.map(|node| self.at[node as usize]);

                (b - a).cross(c - a).dot(d - a) / 6.0
            })
            .sum()
    }

    pub fn shown(&self, share: f32) -> Vec<[[f32; 4]; 3]> {
        let shown: Vec<Vec3> = self
            .was
            .iter()
            .zip(&self.at)
            .map(|(was, at)| was.lerp(*at, share))
            .collect();
        let rest = &self.innards.rest;

        shown
            .iter()
            .zip(&self.innards.beside)
            .enumerate()
            .map(|(node, (at, beside))| {
                let mut leans = Mat3::ZERO;

                for other in beside.iter().map(|other| *other as usize) {
                    let from = rest[other] - rest[node];
                    let to = shown[other] - *at;

                    leans += Mat3::from_cols(to * from.x, to * from.y, to * from.z);
                }

                let turned = Mat3::from_quat(turned_most_like(leans, self.turned)) * self.scale;
                let moved = *at - turned * rest[node];

                [0, 1, 2].map(|row| {
                    let across = turned.row(row);

                    [across.x, across.y, across.z, moved[row]]
                })
            })
            .collect()
    }
}

fn turned_most_like(leans: Mat3, from: Quat) -> Quat {
    let mut turned = from;

    for _ in 0..TURNS_TO_FIND_HOW_IT_LIES {
        let lies = Mat3::from_quat(turned);
        let along: f32 = (0..3).map(|axis| lies.col(axis).dot(leans.col(axis))).sum();
        let across: Vec3 = (0..3)
            .map(|axis| lies.col(axis).cross(leans.col(axis)))
            .sum();

        let turns = across / along.abs().max(f32::MIN_POSITIVE);

        if !turns.is_finite() || turns.length_squared() < LEAST_TURNED * LEAST_TURNED {
            break;
        }

        turned = (Quat::from_scaled_axis(turns.clamp_length_max(1.0)) * turned).normalize();
    }

    turned
}

pub(super) fn laid_at(middle: DVec3) -> Pose {
    Pose::from_translation(vector(middle))
}
