use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    sync::Arc,
};

use parking_lot::Mutex;
use rhai::{Engine, debugger::DebuggerCommand};

use crate::{
    running::Program,
    runs::{Address, Runs, address_of},
    tongue::{Taken, engine},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinesOfAFile {
    pub text: Arc<str>,
    pub may_run: BTreeSet<usize>,
    pub reached: BTreeSet<usize>,
}

#[derive(Default)]
struct Reaching {
    programs: Vec<Arc<Program>>,
    places: HashMap<Address, (Arc<str>, usize)>,
    files: BTreeMap<Arc<str>, LinesOfAFile>,
}

#[derive(Clone, Default)]
pub struct Reach(Arc<Mutex<Reaching>>);

impl Reaching {
    fn knows(&mut self, program: &Arc<Program>) {
        if self
            .programs
            .iter()
            .any(|known| Arc::ptr_eq(known, program))
        {
            return;
        }

        for (file, text, runs) in program.texts_and_runs() {
            let named: Arc<str> = file.into();
            let lines = self
                .files
                .entry(Arc::clone(&named))
                .or_insert_with(|| LinesOfAFile::none_of(Arc::clone(text)));

            if lines.text != *text {
                *lines = LinesOfAFile::none_of(Arc::clone(text));
            }

            for (address, place) in runs.places() {
                lines.may_run.insert(place.line);
                self.places
                    .insert(address, (Arc::clone(&named), place.line));
            }
        }

        self.programs.push(Arc::clone(program));
    }

    fn marks(&mut self, address: Address) {
        if let Some((file, line)) = self.places.get(&address)
            && let Some(lines) = self.files.get_mut(file)
        {
            lines.reached.insert(*line);
        }
    }
}

impl LinesOfAFile {
    const fn none_of(text: Arc<str>) -> Self {
        Self {
            text,
            may_run: BTreeSet::new(),
            reached: BTreeSet::new(),
        }
    }
}

impl Reach {
    pub(crate) fn knows(&self, program: &Arc<Program>) {
        self.0.lock().knows(program);
    }

    pub fn files(&self) -> BTreeMap<String, LinesOfAFile> {
        self.0
            .lock()
            .files
            .iter()
            .map(|(file, lines)| (file.to_string(), lines.clone()))
            .collect()
    }

    #[expect(
        deprecated,
        reason = "rhai marks what may change between its versions so"
    )]
    pub(crate) fn is_counted_by(&self, engine: &mut Engine) {
        let reach = self.clone();

        engine.register_debugger(
            |_, debugger| debugger,
            move |_, _, node, _, _| {
                if let Some(address) = address_of(node) {
                    reach.0.lock().marks(address);
                }

                Ok(DebuggerCommand::StepInto)
            },
        );
    }
}

pub fn lines_that_may_run(text: &str) -> Option<BTreeSet<usize>> {
    let tree = engine(&Arc::default(), &Taken::default(), [])
        .compile(text)
        .ok()?;

    Some(
        Runs::of(&tree)
            .places()
            .map(|(_, place)| place.line)
            .collect(),
    )
}
