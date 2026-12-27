use std::{collections::BTreeMap, rc::Rc};

use glam::Vec3;
use laurus_core::steps::{MOST_STEPS, Operand, Own, Steps};

use super::{
    Given,
    steps::Reach,
    woven::{Fallible, Scope, Settled, Stands, Thread, Woven, fault},
};
use crate::{
    id::Id,
    nodes::{
        A_BOX, A_POINT, A_RING, ALONG_ITS_WAY, ALREADY_GOING, AS_IT_STRIKES, AT_ITS_BIRTH, CARRIED,
        COLUMNS, DOES, FILE, Fault, Making, Node, Nodes, ROWS, SEED, SHAPE, Sort, WHEN, What,
    },
};

pub const MOST_FLOWS: usize = 16;
pub const DEEPEST_LET_GO: usize = 3;
const DEEPEST_FILE: usize = 4;
pub const MOST_EACH: f32 = 4096.0;
pub const GIVEN_AT_ITS_BIRTH: usize = 7;
const FALLS_A_SECOND_SQUARED: f32 = 9.81;
const SWIRLS_AT_MOST: f32 = 1000.0;
const USUAL_BIRTHS: &str = "births";
const USUAL_MOVES: &str = "moves";
const USUAL_LOOKS: &str = "looks";

pub type Others = BTreeMap<String, Nodes>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gives {
    Life,
    Speed,
    Spread,
    Toward,
    Weight,
    Swirls,
    Spin,
    Size,
    Colour,
    Opacity,
    Nits,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
    AtItsEnd,
    AtItsBirth,
    AlongItsWay,
    AsItStrikes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Starts {
    AtAPoint,
    InABall,
    InABox,
    OnARing,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Begins {
    ByItself {
        a_second: f32,
        burst: f32,
        waits: f32,
        goes_on: f32,
        already_going: bool,
    },
    LetGo {
        of: usize,
        when: When,
        how_many: f32,
        keeps_speed: f32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Struck {
    pub does: Meeting,
    pub keeps_along: f32,
    pub keeps_against: f32,
    pub solid: f32,
    pub at_most: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Meeting {
    Bounces,
    Slides,
    Stays,
    Goes,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Drawn {
    pub picture: String,
    pub columns: u32,
    pub rows: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Flow {
    pub id: Id,
    pub begins: Begins,
    pub deep: usize,
    pub starts: Starts,
    pub size: Vec3,
    pub at: Vec3,
    pub seed: u32,
    pub varies: f32,
    pub drag: f32,
    pub ragged: f32,
    pub streaks: f32,
    pub carried: bool,
    pub drawn: Drawn,
    pub struck: Option<Struck>,
    pub steps: Steps,
    pub gives: [Operand; Gives::ALL.len()],
    pub reaches: [Reach; Gives::ALL.len()],
    pub fastest: f32,
    pub heeds_what_let_it_go: bool,
}

struct Gathering<'a> {
    others: &'a Others,
    usual: Rc<Scope<'a>>,
    flows: Vec<Flow>,
    known: BTreeMap<Id, usize>,
    under_way: Vec<Id>,
    files: Vec<String>,
}

#[derive(Clone, Copy)]
struct LetGoBy {
    of: usize,
    when: When,
    how_many: f32,
    keeps_speed: f32,
}

type At<'a> = (&'a Id, &'a Node);

impl Gives {
    pub const ALL: [Self; 11] = [
        Self::Life,
        Self::Speed,
        Self::Spread,
        Self::Toward,
        Self::Weight,
        Self::Swirls,
        Self::Spin,
        Self::Size,
        Self::Colour,
        Self::Opacity,
        Self::Nits,
    ];

    pub const fn settled(self) -> Settled {
        if (self as usize) < GIVEN_AT_ITS_BIRTH {
            Settled::AtItsBirth
        } else {
            Settled::AllAlong
        }
    }

    pub const fn within(self) -> [f32; 2] {
        match self {
            Self::Life => [0.01, 600.0],
            Self::Speed => [-1000.0, 1000.0],
            Self::Spread => [0.0, 180.0],
            Self::Toward => [-1e6, 1e6],
            Self::Weight => [-100.0, 100.0],
            Self::Swirls => [0.0, SWIRLS_AT_MOST],
            Self::Spin => [0.0, 3600.0],
            Self::Size => [0.0, 1000.0],
            Self::Colour | Self::Opacity => [0.0, 1.0],
            Self::Nits => [0.0, 1e9],
        }
    }
}

impl Flow {
    pub fn reach(&self, gives: Gives) -> Reach {
        self.reaches[gives as usize]
    }

    pub const fn let_go_by(&self) -> Option<usize> {
        match self.begins {
            Begins::LetGo { of, .. } => Some(of),
            Begins::ByItself { .. } => None,
        }
    }
}

fn starts(node: &Node) -> Starts {
    match node.text(SHAPE).as_str() {
        A_POINT => Starts::AtAPoint,
        A_BOX => Starts::InABox,
        A_RING => Starts::OnARing,
        _ => Starts::InABall,
    }
}

fn when(node: &Node) -> When {
    match node.text(WHEN).as_str() {
        AT_ITS_BIRTH => When::AtItsBirth,
        ALONG_ITS_WAY => When::AlongItsWay,
        AS_IT_STRIKES => When::AsItStrikes,
        _ => When::AtItsEnd,
    }
}

fn meeting(node: &Node) -> Meeting {
    match node.text(DOES).as_str() {
        "slides" => Meeting::Slides,
        "stays" => Meeting::Stays,
        "goes" => Meeting::Goes,
        _ => Meeting::Bounces,
    }
}

fn usual() -> Nodes {
    let each = [
        (USUAL_BIRTHS, Sort::Births),
        (USUAL_MOVES, Sort::Moves),
        (USUAL_LOOKS, Sort::Looks),
    ]
    .into_iter()
    .filter_map(|(name, sort)| Some((Id::new(name)?, Node::new(sort))))
    .collect();

    Nodes { each }
}

fn within(three: Vec3, [least, most]: [f32; 2]) -> f32 {
    three.x.clamp(least, most)
}

impl<'a> Gathering<'a> {
    fn usual_one(&self, name: &str, at: &Id) -> Fallible<Stands<'a>> {
        self.usual
            .nodes
            .each
            .iter()
            .find(|(id, _)| id.as_str() == name)
            .map(|(id, node)| (Rc::clone(&self.usual), id, node))
            .ok_or_else(|| fault(at, What::HasNoEmitter))
    }

    fn all_within(
        &mut self,
        scope: &Rc<Scope<'a>>,
        given: &'a Given,
        by: Option<LetGoBy>,
    ) -> Fallible<()> {
        for (id, node) in &scope.nodes.each {
            match node.is {
                Sort::Emitter => {
                    self.flow(scope, (id, node), (given, by))?;
                }

                Sort::Effect => self.another_effect(scope, (id, node), (given, by))?,
                Sort::Group => self.all_within(&scope.within(id, node), given, by)?,
                _ => {}
            }
        }

        Ok(())
    }

    fn another_effect(
        &mut self,
        scope: &Rc<Scope<'a>>,
        (id, node): At<'a>,
        (given, by): (&'a Given, Option<LetGoBy>),
    ) -> Fallible<()> {
        let full = scope.full(id);
        let file = node.text(FILE);

        if self.files.contains(&file) || self.files.len() == DEEPEST_FILE {
            return Err(fault(&full, What::IsWithinItself { file }));
        }

        let by = match scope.whole((id, node), "births")? {
            None => by,

            Some((around, id, births)) if births.is == Sort::LetGo => {
                Some(self.let_go_by((&around, id, births), given)?)
            }

            Some(_) => return Err(fault(&full, What::IsNotLetGoByAnother)),
        };

        let Some(nodes) = self.others.get(&file) else {
            return Err(fault(&full, What::NamesNoEffect { file }));
        };

        self.files.push(file);

        let went = nodes
            .faults_of(Making::Effect)
            .into_iter()
            .next()
            .map_or(Ok(()), Err)
            .and_then(|()| self.all_within(&Scope::of(nodes, Some(full.clone())), NONE_GIVEN, by));

        self.files.pop();

        went.map_err(|within| Fault {
            at: Some(full),
            what: within.what,
        })
    }

    fn let_go_by(
        &mut self,
        (scope, id, node): (&Rc<Scope<'a>>, &'a Id, &'a Node),
        given: &'a Given,
    ) -> Fallible<LetGoBy> {
        let full = scope.full(id);
        let when = when(node);

        let Some((around, of, emitter)) = scope.whole((id, node), "of")? else {
            return Err(fault(
                &full,
                What::NothingIsWired {
                    socket: "of".to_owned(),
                },
            ));
        };

        let of = self.flow(&around, (of, emitter), (given, None))?;
        let parent = &self.flows[of];
        let was_let_go_by_a_strike = matches!(
            parent.begins,
            Begins::LetGo {
                when: When::AsItStrikes,
                ..
            }
        );

        let what = if was_let_go_by_a_strike {
            Some(What::WasLetGoByAStrike)
        } else if parent.deep == DEEPEST_LET_GO {
            Some(What::IsLetGoTooDeep {
                most: DEEPEST_LET_GO + 1,
            })
        } else if when == When::AsItStrikes && parent.struck.is_none() {
            Some(What::NothingItStrikes)
        } else if matches!(when, When::AtItsEnd | When::AlongItsWay) && parent.struck.is_some() {
            Some(What::StrikesAndKeepsNoWay)
        } else {
            None
        };

        if let Some(what) = what {
            return Err(fault(&full, what));
        }

        let mut woven = Woven::new(given);

        Ok(LetGoBy {
            of,
            when,
            how_many: within(
                woven.same_for_all(scope, (id, node), "how_many")?,
                [0.0, MOST_EACH],
            ),
            keeps_speed: within(
                woven.same_for_all(scope, (id, node), "keeps_speed")?,
                [-10.0, 10.0],
            ),
        })
    }

    fn begins(
        &mut self,
        (scope, id, node): (&Rc<Scope<'a>>, &'a Id, &'a Node),
        (given, by): (&'a Given, Option<LetGoBy>),
        woven: &mut Woven<'a>,
    ) -> Fallible<Begins> {
        if node.is == Sort::LetGo {
            let LetGoBy {
                of,
                when,
                how_many,
                keeps_speed,
            } = self.let_go_by((scope, id, node), given)?;

            return Ok(Begins::LetGo {
                of,
                when,
                how_many,
                keeps_speed,
            });
        }

        let mut number = |name: &str, most: f32| {
            woven
                .same_for_all(scope, (id, node), name)
                .map(|three| within(three, [0.0, most]))
        };

        let [a_second, burst] = [number("a_second", 1e6)?, number("burst", 65_536.0)?.round()];
        let [waits, goes_on] = [number("waits", 600.0)?, number("goes_on", 1e6)?];

        Ok(by.map_or(
            Begins::ByItself {
                a_second,
                burst,
                waits,
                goes_on,
                already_going: node.flag(ALREADY_GOING),
            },
            |by| Begins::LetGo {
                of: by.of,
                when: by.when,
                how_many: (by.how_many * burst.max(1.0)).min(MOST_EACH),
                keeps_speed: by.keeps_speed,
            },
        ))
    }

    fn flow(
        &mut self,
        scope: &Rc<Scope<'a>>,
        (id, node): At<'a>,
        (given, by): (&'a Given, Option<LetGoBy>),
    ) -> Fallible<usize> {
        let full = scope.full(id);

        if let Some(known) = self.known.get(&full) {
            return Ok(*known);
        }

        if self.under_way.contains(&full) {
            return Err(fault(&full, What::LeadsBackToItself));
        }

        self.under_way.push(full.clone());

        let flow = self.worked_out(scope, (id, node), (given, by));

        self.under_way.pop();

        let flow = flow?;

        let strikes_of = |flow: &Flow| match flow.begins {
            Begins::LetGo {
                of,
                when: When::AsItStrikes,
                ..
            } => Some(of),
            _ => None,
        };
        let is_a_second = strikes_of(&flow)
            .is_some_and(|of| self.flows.iter().any(|other| strikes_of(other) == Some(of)));

        if is_a_second {
            return Err(fault(&full, What::LetsAnotherGoAsItStrikes));
        }

        if self.flows.len() == MOST_FLOWS {
            return Err(fault(&full, What::LetsTooManyGo { most: MOST_FLOWS }));
        }

        self.flows.push(flow);
        self.known.insert(full, self.flows.len() - 1);

        Ok(self.flows.len() - 1)
    }

    fn worked_out(
        &mut self,
        scope: &Rc<Scope<'a>>,
        (id, node): At<'a>,
        (given, by): (&'a Given, Option<LetGoBy>),
    ) -> Fallible<Flow> {
        let full = scope.full(id);
        let mut woven = Woven::new(given);

        let births = scope
            .whole((id, node), "births")?
            .map_or_else(|| self.usual_one(USUAL_BIRTHS, &full), Ok)?;
        let moves = scope
            .whole((id, node), "motion")?
            .map_or_else(|| self.usual_one(USUAL_MOVES, &full), Ok)?;
        let looks = scope
            .whole((id, node), "look")?
            .map_or_else(|| self.usual_one(USUAL_LOOKS, &full), Ok)?;
        let strikes = scope.whole((id, node), "strikes")?;

        let begins = self.begins((&births.0, births.1, births.2), (given, by), &mut woven)?;
        let parent = match begins {
            Begins::LetGo { of, .. } => Some(&self.flows[of]),
            Begins::ByItself { .. } => None,
        };
        let deep = parent.map_or(0, |parent| parent.deep + 1);

        if deep > DEEPEST_LET_GO {
            return Err(fault(
                &full,
                What::IsLetGoTooDeep {
                    most: DEEPEST_LET_GO + 1,
                },
            ));
        }

        if let Some(parent) = parent {
            for (own, gives) in [
                (Own::HandedColour, Gives::Colour),
                (Own::HandedSize, Gives::Size),
                (Own::HandedOpacity, Gives::Opacity),
                (Own::HandedNits, Gives::Nits),
            ] {
                woven.is_within(own, parent.reach(gives));
            }

            woven.is_within(Own::HandedSpeed, Reach::up_to(parent.fastest));
        } else {
            for own in [
                Own::HandedColour,
                Own::HandedSize,
                Own::HandedOpacity,
                Own::HandedNits,
                Own::HandedSpeed,
                Own::HandedShare,
            ] {
                woven.is_within(own, Reach::NOTHING);
            }
        }

        let (at_births, births_scope) = ((births.1, births.2), &births.0);

        let size = woven
            .same_for_all(births_scope, at_births, "size")?
            .clamp(Vec3::ZERO, Vec3::splat(1e4));
        let at = if births.2.is == Sort::Births {
            woven
                .same_for_all(births_scope, at_births, "at")?
                .clamp(Vec3::splat(-1e4), Vec3::splat(1e4))
        } else {
            Vec3::ZERO
        };

        woven.is_within(
            Own::Place,
            Reach {
                least: size * -0.5,
                most: size * 0.5,
            },
        );

        let mut threads = [Thread::Held(Vec3::ZERO); Gives::ALL.len()];

        for gives in Gives::ALL {
            let ((around, id, node), socket) = match gives {
                Gives::Life => ((scope, id, node), "life"),
                Gives::Speed => ((&moves.0, moves.1, moves.2), "speed"),
                Gives::Spread => ((&moves.0, moves.1, moves.2), "spread"),
                Gives::Toward => ((&moves.0, moves.1, moves.2), "toward"),
                Gives::Weight => ((&moves.0, moves.1, moves.2), "weight"),
                Gives::Swirls => ((&moves.0, moves.1, moves.2), "swirls"),
                Gives::Spin => ((&moves.0, moves.1, moves.2), "spin"),
                Gives::Size => ((&looks.0, looks.1, looks.2), "size"),
                Gives::Colour => ((&looks.0, looks.1, looks.2), "colour"),
                Gives::Opacity => ((&looks.0, looks.1, looks.2), "opacity"),
                Gives::Nits => ((&looks.0, looks.1, looks.2), "nits"),
            };

            threads[gives as usize] =
                woven.socket_settled(around, (id, node), (socket, gives.settled()))?;

            if gives == Gives::Life {
                let lives = woven
                    .reach(threads[gives as usize])
                    .within(Gives::Life.within());

                woven.is_within(Own::Lasts, lives);
                woven.is_within(Own::Age, Reach::up_to(lives.most.x));
            }
        }

        let reaches =
            Gives::ALL.map(|gives| woven.reach(threads[gives as usize]).within(gives.within()));
        let farthest = |gives: Gives| reaches[gives as usize].farthest();
        let handed = parent.map_or(0.0, |parent| match begins {
            Begins::LetGo { keeps_speed, .. } => parent.fastest * keeps_speed.abs(),
            Begins::ByItself { .. } => 0.0,
        });

        let fastest = farthest(Gives::Speed)
            + farthest(Gives::Weight) * FALLS_A_SECOND_SQUARED * farthest(Gives::Life)
            + handed;
        let wanted: Vec<(Thread, Settled)> = Gives::ALL
            .into_iter()
            .map(|gives| (threads[gives as usize], gives.settled()))
            .collect();
        let too_long = || fault(&full, What::GoesOnTooLong { most: MOST_STEPS });

        let (steps, gives) = woven.finished(&wanted).ok_or_else(too_long)?;
        let gives = gives.try_into().map_err(|_| too_long())?;

        let mut alike = |(scope, id, node): &Stands<'a>, name: &str, reach: [f32; 2]| {
            woven
                .same_for_all(scope, (*id, *node), name)
                .map(|three| within(three, reach))
        };

        let varies = alike(&(Rc::clone(scope), id, node), "varies", [0.0, 0.99])?;
        let drag = alike(&moves, "drag", [0.0, 1000.0])?;
        let ragged = alike(&looks, "ragged", [0.0, 1.0])?;
        let streaks = alike(&looks, "streaks", [0.0, 10.0])?;

        let struck = strikes
            .map(|strikes| {
                Ok(Struck {
                    does: meeting(strikes.2),
                    keeps_along: alike(&strikes, "keeps_along", [0.0, 1.0])?,
                    keeps_against: alike(&strikes, "keeps_against", [0.0, 1.0])?,
                    solid: alike(&strikes, "solid", [0.0, 1.0])?,
                    at_most: alike(&strikes, "at_most", [0.0, 1000.0])?.round() as u32,
                })
            })
            .transpose()?;

        Ok(Flow {
            heeds_what_let_it_go: steps
                .each
                .iter()
                .flat_map(|step| step.from)
                .chain(gives)
                .any(Operand::is_handed),
            id: full,
            begins,
            deep,
            starts: starts(births.2),
            size,
            at,
            seed: births.2.number(SEED) as u32,
            varies,
            drag,
            ragged,
            streaks,
            carried: node.flag(CARRIED),
            drawn: Drawn {
                picture: looks.2.text(FILE),
                columns: looks.2.number(COLUMNS) as u32,
                rows: looks.2.number(ROWS) as u32,
            },
            struck,
            steps,
            gives,
            reaches,
            fastest,
        })
    }
}

static NONE_GIVEN: &Given = &Given::new();

impl Nodes {
    pub fn flows(
        &self,
        file: &str,
        given: &Given,
        others: &Others,
    ) -> std::result::Result<Vec<Flow>, Fault> {
        if let Some(fault) = self.faults_of(Making::Effect).into_iter().next() {
            return Err(fault);
        }

        let usual = usual();
        let mut gathering = Gathering {
            others,
            usual: Scope::of(&usual, None),
            flows: Vec::new(),
            known: BTreeMap::new(),
            under_way: Vec::new(),
            files: vec![file.to_owned()],
        };

        gathering.all_within(&Scope::of(self, None), given, None)?;

        Ok(gathering.flows)
    }
}
