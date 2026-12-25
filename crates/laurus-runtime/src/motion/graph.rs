use std::borrow::Cow;

use bevy_ecs::entity::Entity;

use super::{
    condition::{Clause, Heeded, Values},
    parts::{
        ACROSS, ALONG, Gait, Landing, Mark, NUMBER, Repertoire, Space, State, TRIGGER, Value, Way,
    },
};

pub const MOST_NESTED: usize = 8;
pub const WITHIN: char = '/';
pub const GOING_ALONG: &str = "going_along";
pub const GOING_ACROSS: &str = "going_across";
pub const ON_FOOT: &str = "on_foot";
pub const IN_THE_AIR: &str = "in_the_air";
pub const CLIMBING: &str = "climbing";
pub const SWIMMING: &str = "swimming";
pub const ON_THE_GROUND: &str = "on_the_ground";
pub const GOING_UP: &str = "going_up";
pub const SLIDING: &str = "sliding";
pub const VAULTING: &str = "vaulting";
pub const HANGING: &str = "hanging";
pub const PULLED_UP: &str = "pulled_up";
pub const RUNNING_ON_A_WALL: &str = "running_on_a_wall";
pub const WALL_AT_THE_LEFT: &str = "wall_at_the_left";
pub const CROUCHED: &str = "crouched";
pub const ON_A_ROPE: &str = "on_a_rope";

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Walked {
    pub along: f32,
    pub across: f32,
    pub on_foot: bool,
    pub in_the_air: bool,
    pub climbing: bool,
    pub swimming: bool,
    pub on_the_ground: bool,
    pub up: f32,
    pub sliding: bool,
    pub vaulting: bool,
    pub hanging: bool,
    pub pulled_up: bool,
    pub running_on_a_wall: bool,
    pub wall_at_the_left: bool,
    pub crouched: bool,
    pub on_a_rope: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Below<'a> {
    pub gaits: Vec<&'a Gait>,
    pub spaces: Vec<&'a Space>,
    pub repertoires: Vec<&'a Repertoire>,
    pub states: Vec<&'a State>,
    pub ways: Vec<&'a Way>,
    pub values: Vec<(Entity, &'a Value)>,
    pub marks: Vec<&'a Mark>,
    pub landings: Vec<&'a Landing>,
    pub walked: Option<Walked>,
}

#[derive(Clone, Copy, Debug)]
pub struct Steering<'a> {
    pub below: &'a Below<'a>,
    pub along: f32,
    pub across: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Moment<'a> {
    Begun,
    Moved { ended: bool, come_by: &'a [&'a str] },
}

#[derive(Clone, Debug)]
pub struct Taken<'a> {
    pub path: Vec<&'a State>,
    pub way: &'a Way,
    pub fired: Vec<Entity>,
}

impl Below<'_> {
    pub fn puts_marks_in_order(&mut self) {
        self.marks.sort_by(|one, other| {
            (&one.clip, &one.tells)
                .cmp(&(&other.clip, &other.tells))
                .then(one.seconds.total_cmp(&other.seconds))
        });
    }

    pub fn with_marks<'b>(&'b self, marks: &'b [Mark]) -> Cow<'b, Below<'b>> {
        if marks.is_empty() {
            return Cow::Borrowed(self);
        }

        let mut below = self.clone();

        below.marks.extend(marks);
        below.puts_marks_in_order();

        Cow::Owned(below)
    }
}

fn as_a_number(set: bool) -> f32 {
    if set { 1.0 } else { 0.0 }
}

impl Value {
    pub(super) fn as_a_number(&self) -> f32 {
        if self.is == NUMBER {
            self.number
        } else {
            as_a_number(self.set)
        }
    }

    pub(super) fn as_a_flag(&self) -> bool {
        if self.is == NUMBER {
            self.number != 0.0
        } else {
            self.set
        }
    }
}

impl Walked {
    pub(super) fn number(&self, name: &str) -> Option<f32> {
        match name {
            GOING_ALONG => Some(self.along),
            GOING_ACROSS => Some(self.across),
            GOING_UP => Some(self.up),
            _ => self.is_set(name).map(as_a_number),
        }
    }

    pub(super) fn is_set(&self, name: &str) -> Option<bool> {
        match name {
            ON_FOOT => Some(self.on_foot),
            IN_THE_AIR => Some(self.in_the_air),
            CLIMBING => Some(self.climbing),
            SWIMMING => Some(self.swimming),
            ON_THE_GROUND => Some(self.on_the_ground),
            SLIDING => Some(self.sliding),
            VAULTING => Some(self.vaulting),
            HANGING => Some(self.hanging),
            PULLED_UP => Some(self.pulled_up),
            RUNNING_ON_A_WALL => Some(self.running_on_a_wall),
            WALL_AT_THE_LEFT => Some(self.wall_at_the_left),
            CROUCHED => Some(self.crouched),
            ON_A_ROPE => Some(self.on_a_rope),
            GOING_UP => Some(self.up != 0.0),
            GOING_ALONG => Some(self.along != 0.0),
            GOING_ACROSS => Some(self.across != 0.0),
            _ => None,
        }
    }
}

impl Steering<'_> {
    fn value(&self, name: &str) -> Option<&Value> {
        self.below
            .values
            .iter()
            .find(|(_, value)| value.name == name)
            .map(|(_, value)| *value)
    }

    fn own(&self, name: &str) -> Option<f32> {
        match name {
            ALONG => Some(self.along),
            ACROSS => Some(self.across),
            _ => None,
        }
    }
}

impl Values for Steering<'_> {
    fn number(&self, name: &str) -> f32 {
        if let Some(value) = self.value(name) {
            return value.as_a_number();
        }

        self.own(name)
            .or_else(|| self.below.walked.and_then(|walked| walked.number(name)))
            .unwrap_or_default()
    }

    fn is_set(&self, name: &str) -> bool {
        if let Some(value) = self.value(name) {
            return value.as_a_flag();
        }

        self.own(name)
            .map(|own| own != 0.0)
            .or_else(|| self.below.walked.and_then(|walked| walked.is_set(name)))
            .unwrap_or_default()
    }
}

impl<'a> Below<'a> {
    pub fn is_a_graph(&self, name: &str) -> bool {
        !name.is_empty() && self.states.iter().any(|state| state.of == name)
    }

    pub fn gaits_of<'s>(&'s self, name: &'s str) -> impl Iterator<Item = &'a Gait> + 's {
        self.gaits
            .iter()
            .copied()
            .filter(move |gait| !gait.of.is_empty() && gait.of == name)
    }

    pub fn space(&self, name: &str) -> Option<&'a Space> {
        self.spaces.iter().copied().find(|space| space.name == name)
    }

    fn state(&self, graph: &str, name: &str) -> Option<&'a State> {
        self.states
            .iter()
            .copied()
            .find(|state| state.of == graph && state.name == name)
    }

    fn first_of(&self, graph: &str) -> Option<&'a State> {
        let of_it = || {
            self.states
                .iter()
                .copied()
                .filter(|state| state.of == graph)
        };

        of_it()
            .find(|state| state.begins)
            .or_else(|| of_it().next())
    }

    fn descended(
        &self,
        mut path: Vec<&'a State>,
        mut names: impl Iterator<Item = &'a str>,
    ) -> Vec<&'a State> {
        while let Some(last) = path.last()
            && path.len() < MOST_NESTED
            && self.is_a_graph(&last.plays)
        {
            let graph = last.plays.as_str();
            let named = names.next().and_then(|name| self.state(graph, name));

            match named.or_else(|| self.first_of(graph)) {
                Some(state) => path.push(state),
                None => break,
            }
        }

        path
    }

    pub fn path(&self, graph: &str, written: &'a str) -> Vec<&'a State> {
        let mut names = written.split(WITHIN).filter(|name| !name.is_empty());

        let first = names
            .next()
            .and_then(|name| self.state(graph, name))
            .or_else(|| self.first_of(graph));

        self.descended(first.into_iter().collect(), names)
    }

    fn graph_at<'s>(graph: &'s str, path: &'s [&'a State], level: usize) -> &'s str {
        level
            .checked_sub(1)
            .and_then(|above| path.get(above))
            .map_or(graph, |above| above.plays.as_str())
    }

    fn switched(
        &self,
        graph: &str,
        path: &[&'a State],
        level: usize,
        to: &str,
    ) -> Option<Vec<&'a State>> {
        let of = Self::graph_at(graph, path, level);
        let to = self.state(of, to)?;

        let mut switched = path[..level].to_vec();

        switched.push(to);

        Some(self.descended(switched, std::iter::empty()))
    }

    pub fn ways_out<'s>(
        &'s self,
        graph: &'s str,
        path: &'s [&'a State],
    ) -> impl Iterator<Item = (usize, &'a Way)> + 's {
        path.iter().enumerate().flat_map(move |(level, state)| {
            let of = Self::graph_at(graph, path, level);

            self.ways
                .iter()
                .copied()
                .filter(move |way| {
                    way.of == of
                        && (way.from == state.name || (way.from.is_empty() && way.to != state.name))
                })
                .map(move |way| (level, way))
        })
    }

    pub fn way_out(
        &self,
        graph: &str,
        path: &[&'a State],
        steering: &Steering<'_>,
        moment: Moment<'_>,
        heeded: &mut Heeded,
    ) -> Option<Taken<'a>> {
        let mut ways: Vec<(usize, &'a Way)> = self.ways_out(graph, path).collect();

        ways.sort_by_key(|(level, way)| (*level, way.rank));

        ways.into_iter().find_map(|(level, way)| {
            let is_its_moment = match moment {
                Moment::Begun => !way.ended && way.marked.is_empty(),

                Moment::Moved { ended, come_by } => {
                    (way.ended || !way.marked.is_empty())
                        && (!way.ended || ended)
                        && (way.marked.is_empty() || come_by.contains(&way.marked.as_str()))
                }
            };

            if !is_its_moment {
                return None;
            }

            let condition = heeded.of(&way.when)?;

            if !condition.holds(steering) {
                return None;
            }

            let fired = condition
                .clauses()
                .iter()
                .filter_map(|clause| match clause {
                    Clause::Is { name, set: true } => self
                        .values
                        .iter()
                        .find(|(_, value)| value.name == *name && value.is == TRIGGER && value.set)
                        .map(|(entity, _)| *entity),

                    _ => None,
                })
                .collect();

            Some(Taken {
                path: self.switched(graph, path, level, &way.to)?,
                way,
                fired,
            })
        })
    }
}

pub fn written(path: &[&State]) -> String {
    let mut written = String::new();

    for (at, state) in path.iter().enumerate() {
        if at > 0 {
            written.push(WITHIN);
        }

        written.push_str(&state.name);
    }

    written
}

#[cfg(test)]
mod tests {
    use bevy_ecs::entity::Entity;

    use super::{Below, Moment, Steering, written};
    use crate::motion::{
        condition::Heeded,
        parts::{State, TRIGGER, Value, Way},
    };

    fn state(of: &str, name: &str, plays: &str) -> State {
        State {
            of: of.to_owned(),
            name: name.to_owned(),
            plays: plays.to_owned(),
            ..State::default()
        }
    }

    fn way(of: &str, from: &str, to: &str, when: &str) -> Way {
        Way {
            of: of.to_owned(),
            from: from.to_owned(),
            to: to.to_owned(),
            when: when.to_owned(),
            ..Way::default()
        }
    }

    #[test]
    fn a_graph_goes_where_its_first_way_that_holds_leads_and_fires_what_it_was_triggered_by() {
        let states = [
            state("fox", "idle", "Idle"),
            state("fox", "goes", "goes"),
            state("fox", "leaps", "Leap"),
        ];
        let ways = [
            Way {
                rank: 1,
                ..way("fox", "idle", "goes", "speed > 0.1")
            },
            way("fox", "", "leaps", "jump"),
            Way {
                ended: true,
                ..way("fox", "leaps", "idle", "")
            },
        ];
        let values = [
            Value {
                name: "speed".to_owned(),
                number: 2.0,
                ..Value::default()
            },
            Value {
                name: "jump".to_owned(),
                is: TRIGGER.to_owned(),
                ..Value::default()
            },
        ];
        let jump = Entity::from_raw_u32(7).expect("an entity");
        let mut heeded = Heeded::default();

        let mut below = Below {
            states: states.iter().collect(),
            ways: ways.iter().collect(),
            values: vec![(Entity::PLACEHOLDER, &values[0]), (jump, &values[1])],
            ..Below::default()
        };

        let path = below.path("fox", "");
        let steering = Steering {
            below: &below,
            along: 0.0,
            across: 0.0,
        };

        let taken = below
            .way_out("fox", &path, &steering, Moment::Begun, &mut heeded)
            .expect("a way out");

        assert_eq!(written(&path), "idle");
        assert_eq!(written(&taken.path), "goes");
        assert!(taken.fired.is_empty());

        let mut set = values[1].clone();

        set.set = true;
        below.values[1] = (jump, &set);

        let steering = Steering {
            below: &below,
            along: 0.0,
            across: 0.0,
        };
        let taken = below
            .way_out("fox", &path, &steering, Moment::Begun, &mut heeded)
            .expect("a way out");
        let leaping = below.path("fox", "leaps");

        let landed = below.way_out(
            "fox",
            &leaping,
            &steering,
            Moment::Moved {
                ended: true,
                come_by: &[],
            },
            &mut heeded,
        );

        assert_eq!(written(&taken.path), "leaps");
        assert_eq!(taken.fired, [jump]);
        assert!(
            below
                .way_out("fox", &leaping, &steering, Moment::Begun, &mut heeded)
                .is_none()
        );
        assert_eq!(
            landed.map(|taken| written(&taken.path)).as_deref(),
            Some("idle")
        );
    }

    #[test]
    fn a_state_that_plays_a_graph_goes_into_it_and_a_path_written_is_followed_back() {
        let states = [
            state("body", "stands", "Idle"),
            state("body", "moves", "legs"),
            state("legs", "walks", "Walk"),
            State {
                begins: true,
                ..state("legs", "runs", "Run")
            },
            state("loop", "again", "loop"),
        ];
        let below = Below {
            states: states.iter().collect(),
            ..Below::default()
        };

        assert_eq!(written(&below.path("body", "moves")), "moves/runs");
        assert_eq!(written(&below.path("body", "moves/walks")), "moves/walks");
        assert_eq!(written(&below.path("body", "nowhere/walks")), "stands");
        assert_eq!(below.path("loop", "").len(), super::MOST_NESTED);
        assert!(below.path("none", "").is_empty());
    }
}
