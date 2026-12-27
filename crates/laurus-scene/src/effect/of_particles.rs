use std::fmt;

use glam::Vec3;
use laurus_core::steps::{LIGHT, along, divided};

use super::{EffectFile, Gives};
use crate::{
    id::Id,
    nodes::{
        A_BALL, A_BOX, A_POINT, ALREADY_GOING, CARRIED, COLUMNS, DOES, FILE, MOST_STOPS, Node,
        Nodes, ROWS, SHAPE, STOPS, Said, Sort, Wire,
    },
    parts::{OnStriking, Particles},
    value::as_it_is_said,
};

const EMITTER: &str = "puffs";
const GOES: &str = "goes";
const FLIES: &str = "flies";
const LOOKS: &str = "looks";
const MEETS: &str = "meets";
const GROWS: &str = "grows";
const COLOURS: &str = "colours";
const FADES: &str = "fades";
const GLOWS: &str = "glows";
const FARTHEST_APART_THEY_START: f64 = 1e4;
const STOPS_TO_SPARE: usize = MOST_STOPS - 4;
const JUST_BEFORE_IT_IS_DARK: f32 = 1e-3;
const AGES_LOOKED_AT: usize = 64;
const HARDLY_SEEN: f32 = 0.01;
const METRES_HARDLY_SEEN: f32 = 0.05;
const HALF_OF_A_LIFE: f32 = 0.5;

#[derive(Clone, Debug, PartialEq)]
pub enum Unsaid {
    Splash { of: String },
    ItsBurstWasLongAgo { burst: u32 },
    IsLarger { across: f32, most: f32 },
    StartFartherApart { across: f64, most: f64 },
    GlowsOtherwise { share: f32 },
    IsSolidOtherwise { metres: f32 },
}

#[derive(Clone, Copy)]
struct Shining {
    colour: Vec3,
    nits: f32,
}

#[derive(Clone, Copy)]
struct Stretch {
    ends: [Shining; 2],
    begins: f32,
    is_over: f32,
}

struct Glow {
    ages: [Shining; 3],
    ripe: f32,
}

struct Made {
    nodes: Nodes,
}

impl fmt::Display for Unsaid {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Splash { of } => write!(
                formatter,
                "Where one strikes, the particles of {of} are no longer let go; an emitter let go by a strike does the same"
            ),

            Self::ItsBurstWasLongAgo { burst } => write!(
                formatter,
                "The {burst} let go at once are taken to have gone long ago; the effect lets them go as it begins"
            ),

            Self::IsLarger { across, most } => write!(
                formatter,
                "One grows {across} m across, and in an effect no more than {most} m"
            ),

            Self::StartFartherApart { across, most } => write!(
                formatter,
                "They start in {across} m, and in an effect in no more than {most} m"
            ),

            Self::GlowsOtherwise { share } => write!(
                formatter,
                "It changes its colour and its glow at once, which an effect goes between a little differently: by up to {:.0}% of its brightest",
                (share * 100.0).ceil()
            ),

            Self::IsSolidOtherwise { metres } => write!(
                formatter,
                "It strikes as large as it is young, half through its life and old, and in a straight line between them: by up to {metres:.2} m otherwise"
            ),
        }
    }
}

impl Shining {
    fn gives(self) -> Vec3 {
        self.colour * self.nits
    }
}

impl Stretch {
    fn bends(&self) -> bool {
        let [from, to] = self.ends;

        from.colour != to.colour && from.nits.to_bits() != to.nits.to_bits()
    }

    fn at(&self, share: f32) -> f32 {
        self.begins + (self.is_over - self.begins) * share
    }

    fn colour(&self, share: f32) -> Vec3 {
        let [from, to] = self.ends;

        from.colour.lerp(to.colour, share)
    }

    fn gives(&self, share: f32) -> Vec3 {
        let [from, to] = self.ends;

        from.gives().lerp(to.gives(), share)
    }

    fn nits(&self, share: f32) -> f32 {
        let [from, to] = self.ends;

        if !self.bends() {
            return from.nits + (to.nits - from.nits) * share;
        }

        let share = share.clamp(JUST_BEFORE_IT_IS_DARK, 1.0 - JUST_BEFORE_IT_IS_DARK);

        divided(self.gives(share).dot(LIGHT), self.colour(share).dot(LIGHT))
    }
}

impl Glow {
    fn of(particles: &Particles) -> Self {
        let shining = |colour: [f32; 3], nits: f32| Shining {
            colour: colour.into(),
            nits,
        };

        Self {
            ages: [
                shining(particles.young_colour, particles.young_nits),
                shining(particles.ripe_colour, particles.ripe_nits),
                shining(particles.old_colour, particles.old_nits),
            ],
            ripe: particles.ripe,
        }
    }

    fn stretches(&self) -> impl Iterator<Item = Stretch> {
        let [young, ripe, old] = self.ages;

        [
            Stretch {
                ends: [young, ripe],
                begins: 0.0,
                is_over: self.ripe,
            },
            Stretch {
                ends: [ripe, old],
                begins: self.ripe,
                is_over: 1.0,
            },
        ]
        .into_iter()
        .filter(|stretch| stretch.is_over > stretch.begins)
    }

    fn bends(&self) -> bool {
        self.stretches().any(|stretch| stretch.bends())
    }

    fn stops(&self) -> Vec<[f32; 2]> {
        let bent = self.stretches().filter(Stretch::bends).count();
        let mut stops: Vec<[f32; 2]> = Vec::with_capacity(MOST_STOPS);

        for stretch in self.stretches() {
            let parts = if stretch.bends() {
                1 + STOPS_TO_SPARE / bent
            } else {
                1
            };

            for part in 0..=parts {
                let share = part as f32 / parts as f32;
                let stop = [stretch.at(share), stretch.nits(share)];

                if stops.last() != Some(&stop) {
                    stops.push(stop);
                }
            }
        }

        stops
    }

    fn is_off_by(&self) -> f32 {
        let stops = self.stops();
        let brightest = self
            .ages
            .iter()
            .map(|age| age.gives().max_element())
            .fold(0.0, f32::max);
        let nits_at = |at: f32| {
            let stops = stops.iter().map(|[at, high]| [*at, *high, 0.0, 0.0]);

            along(at, false, stops).x
        };
        let off_by = |stretch: Stretch| {
            (1..AGES_LOOKED_AT)
                .map(|age| {
                    let share = age as f32 / AGES_LOOKED_AT as f32;
                    let glows = stretch.colour(share) * nits_at(stretch.at(share));

                    (glows - stretch.gives(share)).abs().max_element()
                })
                .fold(0.0, f32::max)
        };

        if brightest <= 0.0 {
            return 0.0;
        }

        self.stretches()
            .filter(Stretch::bends)
            .map(off_by)
            .fold(0.0, f32::max)
            / brightest
    }
}

impl Made {
    fn puts(&mut self, name: &str, node: Node) {
        if let Some(id) = Id::new(name) {
            self.nodes.each.insert(id, node);
        }
    }

    fn along_its_life(
        &mut self,
        name: &str,
        [young, ripe, old]: [f32; 3],
        ripe_at: f32,
    ) -> Option<Said> {
        if young.to_bits() == ripe.to_bits() && ripe.to_bits() == old.to_bits() {
            return Some(as_it_is_said(young).into());
        }

        self.goes_by_stops(name, &[[0.0, young], [ripe_at, ripe], [1.0, old]])
    }

    fn goes_by_stops(&mut self, name: &str, stops: &[[f32; 2]]) -> Option<Said> {
        let stops = stops
            .iter()
            .map(|[at, high]| [as_it_is_said(*at), as_it_is_said(*high), 0.0, 0.0])
            .collect();

        self.puts(
            name,
            Node::new(Sort::LifeCurve).saying(STOPS, Said::Stops(stops)),
        );

        Id::new(name).map(|id| Wire::first_of(id).into())
    }

    fn glows(&mut self, particles: &Particles) -> Option<Said> {
        let glow = Glow::of(particles);

        if glow.bends() {
            return self.goes_by_stops(GLOWS, &glow.stops());
        }

        self.along_its_life(GLOWS, glow.ages.map(|age| age.nits), particles.ripe)
    }

    fn colours_along_its_life(
        &mut self,
        name: &str,
        [young, ripe, old]: [[f32; 3]; 3],
        ripe_at: f32,
    ) -> Option<Said> {
        if young == ripe && ripe == old {
            return Some(young.map(as_it_is_said).into());
        }

        let stops =
            [(0.0, young), (as_it_is_said(ripe_at), ripe), (1.0, old)].map(|(at, colour)| {
                let [red, green, blue] = colour.map(as_it_is_said);

                [at, red, green, blue]
            });

        self.puts(
            name,
            Node::new(Sort::LifeColours).saying(STOPS, Said::Stops(stops.to_vec())),
        );

        Id::new(name).map(|id| Wire::first_of(id).into())
    }

    fn looks(&mut self, particles: &Particles) {
        let ripe = particles.ripe;
        let along = [
            (
                "size",
                self.along_its_life(
                    GROWS,
                    [
                        particles.young_size,
                        particles.ripe_size,
                        particles.old_size,
                    ],
                    ripe,
                ),
            ),
            (
                "colour",
                self.colours_along_its_life(
                    COLOURS,
                    [
                        particles.young_colour,
                        particles.ripe_colour,
                        particles.old_colour,
                    ],
                    ripe,
                ),
            ),
            (
                "opacity",
                self.along_its_life(
                    FADES,
                    [
                        particles.young_opacity,
                        particles.ripe_opacity,
                        particles.old_opacity,
                    ],
                    ripe,
                ),
            ),
            ("nits", self.glows(particles)),
        ];

        let looks = along
            .into_iter()
            .filter_map(|(socket, said)| Some((socket, said?)))
            .fold(Node::new(Sort::Looks), |looks, (socket, said)| {
                looks.saying(socket, said)
            })
            .saying("ragged", as_it_is_said(particles.ragged))
            .saying("streaks", as_it_is_said(particles.streaks));
        let looks = if particles.picture.is_empty() {
            looks
        } else {
            looks
                .saying(FILE, particles.picture.as_str())
                .saying(COLUMNS, f64::from(particles.columns))
                .saying(ROWS, f64::from(particles.rows))
        };

        self.puts(LOOKS, looks);
    }

    fn meets(&mut self, particles: &Particles) -> bool {
        let does = match particles.on_striking() {
            OnStriking::Passes => return false,
            OnStriking::Bounces => "bounces",
            OnStriking::Slides => "slides",
            OnStriking::Stays => "stays",
            OnStriking::Goes => "goes",
        };

        self.puts(
            MEETS,
            Node::new(Sort::Strikes)
                .saying(DOES, does)
                .saying("keeps_along", as_it_is_said(particles.keeps_along))
                .saying("keeps_against", as_it_is_said(particles.keeps_against))
                .saying("solid", as_it_is_said(particles.solid))
                .saying("at_most", f64::from(particles.most_strikes)),
        );

        true
    }
}

fn size_at(particles: &Particles, share: f32) -> f32 {
    let stops = [
        [0.0, particles.young_size],
        [particles.ripe, particles.ripe_size],
        [1.0, particles.old_size],
    ];

    along(share, false, stops.map(|[at, high]| [at, high, 0.0, 0.0])).x
}

fn solid_off_by(particles: &Particles) -> f32 {
    let stops = [0.0, HALF_OF_A_LIFE, 1.0].map(|at| [at, size_at(particles, at), 0.0, 0.0]);
    let struck_as = along(particles.ripe, false, stops).x;

    (particles.ripe_size - struck_as).abs() * 0.5 * particles.solid
}

fn births(particles: &Particles) -> Node {
    let from = if particles.begin_in_a_ball() {
        A_BALL
    } else if particles.begin_in_a_box() {
        A_BOX
    } else {
        A_POINT
    };

    let births = Node::new(Sort::Births)
        .saying(SHAPE, from)
        .saying(ALREADY_GOING, particles.already_going)
        .saying("a_second", as_it_is_said(particles.a_second))
        .saying("burst", f64::from(particles.burst));

    if from == A_POINT {
        births
    } else {
        births.saying("size", particles.size)
    }
}

fn flies(particles: &Particles) -> Node {
    [
        ("speed", particles.speed),
        ("spread", particles.spread),
        ("weight", particles.weight),
        ("drag", particles.drag),
        ("swirls", particles.swirls),
        ("spin", particles.spin),
    ]
    .into_iter()
    .fold(Node::new(Sort::Moves), |moves, (socket, number)| {
        moves.saying(socket, as_it_is_said(number))
    })
}

impl EffectFile {
    pub fn of_particles(particles: &Particles) -> Self {
        let mut made = Made {
            nodes: Nodes::default(),
        };

        made.puts(GOES, births(particles));
        made.puts(FLIES, flies(particles));
        made.looks(particles);

        let strikes = made.meets(particles).then_some(("strikes", MEETS));
        let emitter = [("births", GOES), ("motion", FLIES), ("look", LOOKS)]
            .into_iter()
            .chain(strikes)
            .filter_map(|(socket, from)| Some((socket, Wire::first_of(Id::new(from)?))))
            .fold(Node::new(Sort::Emitter), |emitter, (socket, wire)| {
                emitter.saying(socket, wire)
            })
            .saying("life", as_it_is_said(particles.life))
            .saying("varies", as_it_is_said(particles.varies));
        let emitter = if particles.carried {
            emitter.saying(CARRIED, true)
        } else {
            emitter
        };

        made.puts(EMITTER, emitter);

        Self::of(made.nodes)
    }

    pub fn leaves_unsaid(particles: &Particles) -> Vec<Unsaid> {
        let [_, largest] = Gives::Size.within();
        let across = particles
            .young_size
            .max(particles.ripe_size)
            .max(particles.old_size);
        let apart = particles.size.into_iter().fold(0.0, f64::max);

        let starts_somewhere = particles.begin_in_a_ball() || particles.begin_in_a_box();
        let lets_go_only_at_once =
            particles.already_going && particles.a_second <= 0.0 && particles.burst > 0;
        let glows_off_by = Glow::of(particles).is_off_by();
        let strikes = particles.on_striking() != OnStriking::Passes;
        let solid_off_by = solid_off_by(particles);

        [
            (strikes && !particles.splashes.is_empty()).then(|| Unsaid::Splash {
                of: particles.splashes.clone(),
            }),
            lets_go_only_at_once.then_some(Unsaid::ItsBurstWasLongAgo {
                burst: particles.burst,
            }),
            (glows_off_by > HARDLY_SEEN).then_some(Unsaid::GlowsOtherwise {
                share: glows_off_by,
            }),
            (strikes && solid_off_by > METRES_HARDLY_SEEN).then_some(Unsaid::IsSolidOtherwise {
                metres: solid_off_by,
            }),
            (across > largest).then_some(Unsaid::IsLarger {
                across,
                most: largest,
            }),
            (starts_somewhere && apart > FARTHEST_APART_THEY_START).then_some(
                Unsaid::StartFartherApart {
                    across: apart,
                    most: FARTHEST_APART_THEY_START,
                },
            ),
        ]
        .into_iter()
        .flatten()
        .collect()
    }
}
