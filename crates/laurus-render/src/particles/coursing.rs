use std::sync::Arc;

use glam::Vec3;
use laurus_core::steps::{Operand, Step, Steps};
use laurus_vk::Shared;

use crate::{
    particles::Emitter,
    shaders::{self, Effecting, Emitted, Stepping},
};

pub const GIVEN_BY_STEPS: usize = 11;
pub const DEEPEST_CHAIN: usize = 4;
pub const NO_COURSE: u32 = u32::MAX;
const PAIRS_GIVEN: usize = GIVEN_BY_STEPS.div_ceil(2);
const BITS_OF_AN_OPERAND: u32 = 14;
const MOST_AT_ONCE: f64 = 65_536.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum LetsGo {
    AtItsEnd,
    AtItsBirth,
    AlongItsWay,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LetGo {
    pub by: Box<Emitter>,
    pub when: LetsGo,
    pub how_many: f32,
    pub keeps_speed: f32,
    pub is_heeded: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Course {
    pub steps: Arc<Steps>,
    pub gives: [Operand; GIVEN_BY_STEPS],
    pub at: Vec3,
    pub scale: f32,
    pub is_a_ring: bool,
    pub least_life: f32,
    pub let_go: Option<LetGo>,
}

#[derive(Default)]
pub struct Coursing {
    courses: Vec<u8>,
    steps: Vec<u8>,
    held: Vec<u8>,
    count: u32,
    steps_so_far: u32,
    held_so_far: u32,
    known: Vec<(Arc<Steps>, [u32; 2])>,
}

pub struct Coursed {
    pub courses: Shared,
    pub steps: Shared,
    pub held: Shared,
    pub flying_freely: Effecting,
}

const fn packed(operand: Operand) -> u32 {
    match operand {
        Operand::Kept(at) => at as u32,
        Operand::Held(at) => (1 << BITS_OF_AN_OPERAND) | at as u32,
        Operand::Own(own) => (2 << BITS_OF_AN_OPERAND) | own as u32,
    }
}

fn stepping(step: &Step) -> Stepping {
    let [first, second, third] = step.from.map(packed);

    Stepping {
        does_into: step.does as u32 | (u32::from(step.into) << 16),
        first,
        second,
        third,
    }
}

impl LetGo {
    pub fn each(&self, lasts: f32) -> u32 {
        let how_many = f64::from(self.how_many.max(0.0));

        let each = match self.when {
            LetsGo::AlongItsWay if how_many > 0.0 => {
                (how_many * f64::from(lasts)).ceil().max(0.0) + 1.0
            }

            LetsGo::AlongItsWay => 0.0,
            LetsGo::AtItsEnd | LetsGo::AtItsBirth => how_many.round(),
        };

        each.min(MOST_AT_ONCE) as u32
    }

    pub const fn latest(&self) -> f32 {
        match self.when {
            LetsGo::AtItsBirth => 0.0,
            LetsGo::AtItsEnd | LetsGo::AlongItsWay => self.by.puffs.life,
        }
    }

    pub fn soonest(&self) -> f32 {
        let least = self
            .by
            .course
            .as_ref()
            .map_or(self.by.puffs.life, |course| course.least_life);

        match self.when {
            LetsGo::AtItsEnd => least * (1.0 - self.by.puffs.varies.clamp(0.0, 0.99)),
            LetsGo::AtItsBirth | LetsGo::AlongItsWay => 0.0,
        }
    }
}

impl Coursing {
    pub const fn is_empty(&self) -> bool {
        self.count == 0
    }

    fn told(&mut self, steps: &Arc<Steps>) -> [u32; 2] {
        if let Some((_, at)) = self
            .known
            .iter()
            .find(|(known, _)| Arc::ptr_eq(known, steps))
        {
            return *at;
        }

        let at = [self.steps_so_far, self.held_so_far];

        self.steps
            .extend(steps.each.iter().flat_map(|step| stepping(step).bytes()));
        self.held.extend(
            steps
                .held
                .iter()
                .flatten()
                .flat_map(|part| part.to_ne_bytes()),
        );
        self.steps_so_far += steps.each.len() as u32;
        self.held_so_far += steps.held.len() as u32;
        self.known.push((Arc::clone(steps), at));

        at
    }

    pub fn takes(
        &mut self,
        (course, lasts): (&Course, f32),
        emitted: Emitted,
        exposure: f32,
        has_a_parent: bool,
    ) -> u32 {
        let [first_step, first_held] = self.told(&course.steps);
        let gives: [u32; PAIRS_GIVEN] = std::array::from_fn(|pair| {
            let of = |at: usize| course.gives.get(at).map_or(0, |gives| packed(*gives));

            of(pair * 2) | (of(pair * 2 + 1) << 16)
        });
        let let_go = course.let_go.as_ref();

        self.courses.extend(
            shaders::Course {
                emitted,
                at: course.at.to_array(),
                parent: if has_a_parent {
                    self.count + 1
                } else {
                    NO_COURSE
                },
                first_step,
                steps_at_birth: course.steps.at_its_birth as u32,
                steps: course.steps.each.len() as u32,
                first_held,
                gives,
                is_a_ring: course.is_a_ring.into(),
                exposure,
                when: let_go.map_or(0, |let_go| let_go.when as u32),
                each: let_go.map_or(0, |let_go| let_go.each(lasts)),
                how_many: let_go.map_or(0.0, |let_go| let_go.how_many),
                keeps_speed: let_go.map_or(0.0, |let_go| let_go.keeps_speed),
                most: lasts,
                scale: course.scale,
                is_heeded: let_go.is_some_and(|let_go| let_go.is_heeded).into(),
            }
            .bytes(),
        );
        self.count += 1;

        self.count - 1
    }

    pub fn finished(mut self, flying_freely: Effecting) -> Option<Coursed> {
        if self.is_empty() {
            return None;
        }

        if self.steps.is_empty() {
            self.steps.extend(Stepping::ZEROED.bytes());
        }

        if self.held.is_empty() {
            self.held.extend([0; size_of::<[f32; 4]>()]);
        }

        Some(Coursed {
            courses: Shared::of(&self.courses),
            steps: Shared::of(&self.steps),
            held: Shared::of(&self.held),
            flying_freely,
        })
    }
}
