use std::{
    error::Error as _,
    path::PathBuf,
    sync::{
        Arc,
        mpsc::{Receiver, Sender, channel},
    },
    thread::Builder,
    time::{Duration, Instant},
};

use laurus_asset::{Library, Made};
use laurus_core::Property;
use laurus_runtime::{
    CodeDrafts, Looked, Message, Roots, Severity, SharedValues, Texts, Worked, Workshop,
};
use laurus_scene::Material;

const WORKS: &str = "laurus-code";
const LOOKS_EVERY: Duration = Duration::from_millis(500);

#[derive(Clone, Debug, PartialEq)]
pub struct Sought {
    pub file: String,
    pub roots: Roots,
    pub library: PathBuf,
    pub drafts: CodeDrafts,
    pub shared: SharedValues,
}

#[derive(Clone)]
pub struct Known {
    pub worked: Option<Arc<Worked>>,
    pub says: Vec<Message>,
    pub took: Option<Duration>,
}

struct Came {
    sought: Sought,
    looked: Looked,
    took: Option<Duration>,
}

struct Thread {
    asks: Sender<Sought>,
    came: Receiver<Came>,
}

#[derive(Default)]
pub struct Coding {
    thread: Option<Thread>,
    has_failed: bool,
    known: Option<(Sought, Known)>,
    asked: Option<Instant>,
    is_awaited: bool,
}

fn looks(asked: &Receiver<Sought>, tells: &Sender<Came>) {
    while let Ok(first) = asked.recv() {
        let sought = asked.try_iter().last().unwrap_or(first);
        let began = Instant::now();

        let texts = Texts {
            roots: &sought.roots,
            drafts: &sought.drafts,
            shared: &sought.shared,
        };

        let looked = Workshop::of_this_process().works_out(
            &sought.file,
            texts,
            &Library::in_folder(&sought.library),
        );

        let is_just_compiled = looked
            .found
            .as_ref()
            .is_ok_and(|worked| worked.made == Made::JustNow);

        let came = Came {
            took: is_just_compiled.then(|| began.elapsed()),
            sought,
            looked,
        };

        if tells.send(came).is_err() {
            return;
        }
    }
}

impl Known {
    pub fn properties(&self) -> &[Property] {
        self.worked
            .as_ref()
            .map_or(&[], |worked| &worked.properties)
    }

    pub fn is_wrong(&self) -> bool {
        self.says
            .iter()
            .any(|message| message.severity == Severity::Error)
    }
}

impl Coding {
    fn started(&mut self) -> Option<&Thread> {
        if self.thread.is_none() && !self.has_failed {
            let (asks, asked) = channel();
            let (tells, came) = channel();

            let started = Builder::new()
                .name(WORKS.to_owned())
                .spawn(move || looks(&asked, &tells));

            match started {
                Ok(_) => self.thread = Some(Thread { asks, came }),

                Err(error) => {
                    self.has_failed = true;
                    tracing::warn!(
                        error = &error as &dyn std::error::Error,
                        "what the code of a material declares is not shown"
                    );
                }
            }
        }

        self.thread.as_ref()
    }

    fn takes(
        &mut self,
        Came {
            sought,
            looked,
            took,
        }: Came,
    ) {
        self.is_awaited = false;

        let (before, took_before) = self
            .known
            .take()
            .filter(|(known, _)| known.file == sought.file)
            .map_or((None, None), |(_, known)| (known.worked, known.took));
        let mut says = looked.messages;

        if let Err(error) = &looked.found
            && says.is_empty()
        {
            let mut said = error.to_string();
            let mut cause = error.source();

            while let Some(because) = cause {
                said = format!("{said}, because {because}");
                cause = because.source();
            }

            says.push(Message {
                severity: Severity::Error,
                at: None,
                says: said,
            });
        }

        self.known = Some((
            sought,
            Known {
                worked: looked.found.ok().or(before),
                says,
                took: took.or(took_before),
            },
        ));
    }

    fn hears_what_came(&mut self) {
        let came: Vec<Came> = self
            .thread
            .as_ref()
            .map(|thread| thread.came.try_iter().collect())
            .unwrap_or_default();

        for came in came {
            self.takes(came);
        }
    }

    pub const fn is_awaited(&self) -> bool {
        self.is_awaited
    }

    pub fn is_not_even_told(&mut self, sought: Sought, says: Vec<Message>) -> Option<&Known> {
        self.hears_what_came();

        let before = self
            .known
            .take()
            .filter(|(known, _)| known.file == sought.file)
            .map(|(_, known)| known);
        let known = Known {
            says,
            ..before.unwrap_or(Known {
                worked: None,
                says: Vec::new(),
                took: None,
            })
        };

        self.known = Some((sought, known));
        self.known.as_ref().map(|(_, known)| known)
    }

    pub fn of(&mut self, sought: &Sought) -> Option<&Known> {
        self.hears_what_came();

        let is_of_this = self
            .known
            .as_ref()
            .is_some_and(|(known, _)| known == sought);
        let is_due = self
            .asked
            .is_none_or(|asked| asked.elapsed() >= LOOKS_EVERY);

        if !self.is_awaited && (is_due || !is_of_this) {
            let is_sent = self
                .started()
                .is_some_and(|thread| thread.asks.send(sought.clone()).is_ok());

            self.asked = Some(Instant::now());
            self.is_awaited = is_sent;
        }

        self.known
            .as_ref()
            .filter(|(known, _)| known.file == sought.file)
            .map(|(_, known)| known)
    }
}

fn in_few_digits(number: f32) -> f64 {
    (f64::from(number) * 1000.0).round() / 1000.0
}

pub fn begun_as(material: &Material) -> String {
    let [red, green, blue] = material.colour.map(in_few_digits);
    let [metal, roughness] = [material.metal, material.roughness].map(in_few_digits);

    format!(
        "import laurus;

struct Properties
{{
    [Colour({red:?}, {green:?}, {blue:?})]
    [Hint(\"What colour it is\")]
    float3 colour;

    [Number({roughness:?}, 0.0, 1.0)]
    [Hint(\"How rough it is\")]
    float roughness;

    [Number({metal:?}, 0.0, 1.0)]
    [Hint(\"How much of a metal it is\")]
    float metal;
}};

Surface surfaceAt(Place place, Properties my)
{{
    Surface surface = Surface(place);

    surface.colour = my.colour;
    surface.roughness = my.roughness;
    surface.metal = my.metal;

    return surface;
}}
"
    )
}
