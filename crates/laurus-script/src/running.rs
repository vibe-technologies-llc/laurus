mod slate;

use std::{
    collections::{BTreeMap, BTreeSet, HashMap, VecDeque},
    mem,
    path::PathBuf,
    sync::{Arc, OnceLock},
};

use bevy_ecs::{
    change_detection::{DetectChanges, Ref, Tick},
    component::Component,
    entity::Entity,
    query::AnyOf,
    resource::Resource,
    world::{Mut, World},
};
use laurus_core::is_one_file;
use laurus_scene::{Clock, EvenAtRest, Id, Value, is_out_of_play};
use parking_lot::Mutex;
use rhai::{AST, CallFnOptions, Dynamic, Engine, EvalAltResult, Scope, ScriptFnMetadata};

pub use self::slate::{Answered, CONSOLE, Helped, Slate};
use crate::{
    error::{Error, Result},
    halting::{Attended, Halt, Halting},
    homes::Homes,
    hook::Hook,
    outline::{Outline, taken_by},
    reach::Reach,
    reading::Shared as Lent,
    runs::Runs,
    said::Said,
    script::Script,
    shown::{Showing, Shown},
    tally::{CallGuard, Tallying, script_costs_tallying},
    token::ME,
    tongue::{
        Handle, Host, Shared, Taken, counts_operations, engine, given, is_halted_by, said, weight,
    },
    verb::Verb,
    verbs::{Dice, HowPressed, Later, Telling, Told, ToldOfAPress, VERBS, Waiting},
};

const MOST_BYTES_KEPT: usize = 1 << 18;
pub const MOST_TAKEN: usize = 32;
const MOST_FAULTS_KEPT: usize = 64;

pub struct Program {
    file: Arc<str>,
    made_of: Vec<(String, Arc<Written>)>,
    tree: AST,
    homes: Homes,
    hooks: BTreeMap<Hook, usize>,
    keeps: Scope<'static>,
}

pub struct Written {
    pub text: Arc<str>,
    pub tree: AST,
    takes: Vec<String>,
    runs: OnceLock<Runs>,
    lends: OnceLock<Vec<Lent>>,
}

enum Lacking {
    NotAskedFor,
    NotThere(String),
    TooMany,
}

pub struct Tools {
    pub engine: Engine,
    counted: OnceLock<Engine>,
    verbs: Vec<Verb>,
    halting: Option<Arc<Halting>>,
    reach: Option<Reach>,
    pub host: Shared,
    taken: Taken,
}

#[derive(Resource)]
pub struct Scripts {
    verbs: Vec<Verb>,
    tools: Arc<Tools>,
    files: HashMap<String, Option<Arc<Written>>>,
    programs: HashMap<String, Arc<Program>>,
    reach: Option<Reach>,
}

#[derive(Component)]
struct Running {
    program: Arc<Program>,
    keeps: Scope<'static>,
    heeded: Tick,
    variables: BTreeMap<String, Value>,
    is_off: bool,
    refusals_told: BTreeSet<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Component)]
pub struct Resumes(pub BTreeMap<String, Said>);

#[derive(Debug, Default, Resource)]
pub struct Faults(pub Vec<(Entity, Error)>);

struct Wanted {
    of: Entity,
    hook: Hook,
    with: Vec<Said>,
}

fn bytes_kept_in(keeps: &Scope<'_>) -> usize {
    keeps
        .iter_raw()
        .map(|(name, _, held)| name.len() + weight(held).unwrap_or(0))
        .sum()
}

pub fn bytes_scripts_keep(world: &World) -> usize {
    let begun_with = world
        .get_resource::<Scripts>()
        .into_iter()
        .flat_map(|scripts| scripts.programs.values())
        .map(|program| bytes_kept_in(&program.keeps));
    let of_each = world
        .try_query_filtered::<&Running, EvenAtRest>()
        .into_iter()
        .flat_map(|mut running| {
            running
                .iter(world)
                .map(|running| bytes_kept_in(&running.keeps))
                .collect::<Vec<_>>()
        });

    begun_with.chain(of_each).sum()
}

fn weighs_too_much(keeps: &Scope<'_>) -> bool {
    keeps
        .iter_raw()
        .try_fold(0, |so_far, (name, _, held)| {
            Some(so_far + name.len() + weight(held)?)
        })
        .is_none_or(|weight| weight > MOST_BYTES_KEPT)
}

impl Written {
    fn read(tools: &Tools, file: &str, text: &str) -> Result<Self> {
        tools.taken.lock().clear();

        let tree = tools
            .engine
            .compile(text)
            .map_err(|source| Error::NotAScript {
                file: file.to_owned(),
                at: source.position().into(),
                source: Box::new(source),
            })?;

        for written in tree.iter_functions() {
            if let Some(hook) = Hook::named(written.name)
                && !hook.is_written_to_take(written.params.len())
            {
                return Err(Error::AnotherShape {
                    file: file.to_owned(),
                    hook,
                    written: written.params.len(),
                });
            }
        }

        Ok(Self {
            text: text.into(),
            tree,
            takes: mem::take(&mut tools.taken.lock()),
            runs: OnceLock::new(),
            lends: OnceLock::new(),
        })
    }
}

impl Written {
    fn lends(&self, file: &str) -> &[Lent] {
        self.lends.get_or_init(|| {
            let outline = Outline::of(&self.text);

            outline
                .functions()
                .map(|function| Lent {
                    file: file.to_owned(),
                    path: PathBuf::from(file),
                    name: function.name.clone(),
                    takes: taken_by(&outline.defined, function),
                    is_of_what_it_is_called_on: outline.is_of_what_it_is_called_on(function),
                })
                .collect()
        })
    }
}

pub fn files_used_by(text: &str) -> Vec<String> {
    Written::read(&Tools::knowing(VERBS), "", text)
        .map(|written| written.takes)
        .unwrap_or_default()
}

impl Program {
    fn of(
        tools: &Tools,
        file: &str,
        written: &Arc<Written>,
        taken: &[(&str, &Arc<Written>)],
    ) -> Result<Self> {
        let mut tree = AST::empty();
        let mut homes = Homes::default();

        for (from, shared) in taken.iter().rev() {
            homes.takes_in(from, shared);
            tree = tree.merge(
                &shared
                    .tree
                    .clone_functions_only_filtered(|_, _, _, name, _| Hook::named(name).is_none()),
            );
        }

        homes.takes_in(file, written);

        let tree = tree.merge(&written.tree);
        let mut hooks = BTreeMap::new();

        for function in written.tree.iter_functions() {
            if let Some(hook) = Hook::named(function.name) {
                let takes = hooks.entry(hook).or_default();

                *takes = function.params.len().max(*takes);
            }
        }

        let mut program = Self {
            file: Arc::from(file),
            made_of: taken
                .iter()
                .copied()
                .chain([(file, written)])
                .map(|(file, written)| (file.to_owned(), Arc::clone(written)))
                .collect(),
            tree,
            homes,
            hooks,
            keeps: Scope::new(),
        };
        let mut keeps = Scope::new();

        tools
            .engine
            .run_ast_with_scope(&mut keeps, &program.tree)
            .map_err(|source| program.went_wrong(None, source))?;
        program.keeps = keeps;

        Ok(program)
    }

    pub fn file(&self) -> &str {
        &self.file
    }

    pub fn runs(&self) -> impl Iterator<Item = (&str, &Runs)> {
        self.made_of.iter().map(|(file, written)| {
            let runs = written.runs.get_or_init(|| Runs::of(&written.tree));

            (file.as_str(), runs)
        })
    }

    pub fn texts_and_runs(&self) -> impl Iterator<Item = (&str, &Arc<str>, &Runs)> {
        self.made_of.iter().map(|(file, written)| {
            let runs = written.runs.get_or_init(|| Runs::of(&written.tree));

            (file.as_str(), &written.text, runs)
        })
    }

    pub const fn keeps(&self) -> &Scope<'static> {
        &self.keeps
    }

    pub const fn tree(&self) -> &AST {
        &self.tree
    }

    pub const fn uses_others(&self) -> bool {
        self.made_of.len() > 1
    }

    pub fn functions_of(&self, file: &str) -> impl Iterator<Item = ScriptFnMetadata<'_>> {
        self.made_of
            .iter()
            .filter(move |(made_of, _)| made_of == file)
            .flat_map(|(_, written)| written.tree.iter_functions())
    }

    pub fn functions_with(&self, asked: &AST) -> AST {
        self.tree.clone_functions_only().merge(asked)
    }

    pub fn went_wrong(&self, hook: Option<Hook>, source: Box<EvalAltResult>) -> Error {
        let (file, at) = self.homes.innermost(&self.file, &source);

        Error::WentWrong {
            file: file.to_owned(),
            hook,
            at,
            source,
        }
    }
}

fn kept(scope: &Scope<'_>, name: &str) -> Option<Said> {
    said(scope.get(name)?)
}

impl Running {
    fn of(program: &Arc<Program>, script: &Script, heeded: Tick) -> Self {
        let mut running = Self {
            program: program.clone(),
            keeps: program.keeps.clone(),
            heeded,
            variables: BTreeMap::new(),
            is_off: false,
            refusals_told: BTreeSet::new(),
        };

        running.heeds(script, heeded);
        running
    }

    fn heeds(&mut self, script: &Script, heeded: Tick) {
        for name in self.variables.keys() {
            if !script.variables.contains_key(name)
                && let Some(unsaid) = self.program.keeps.get(name)
            {
                self.keeps.set_value(name.clone(), unsaid.clone());
            }
        }

        for (name, value) in &script.variables {
            if self.variables.get(name) == Some(value) {
                continue;
            }

            let wanted = Said::from(value.clone());

            match kept(&self.program.keeps, name) {
                Some(unsaid) if unsaid == Said::Nothing || wanted.is_of_the_kind_of(&unsaid) => {
                    self.keeps
                        .set_value(name.clone(), given(wanted.in_the_kind_of(&unsaid)));
                }

                _ => tracing::warn!(
                    file = &*self.program.file,
                    name,
                    "a script has no such variable, or it is of another kind"
                ),
            }
        }

        self.variables.clone_from(&script.variables);
        self.heeded = heeded;
    }

    fn hears_all_of(&self, hook: Hook) -> bool {
        !self.is_off && self.program.hooks.get(&hook) == Some(&hook.takes().len())
    }

    fn takes_up(&mut self, kept_then: BTreeMap<String, Said>) {
        for (name, was) in kept_then {
            let Some(unsaid) = kept(&self.program.keeps, &name) else {
                continue;
            };

            if unsaid == Said::Nothing || was == Said::Nothing || was.is_of_the_kind_of(&unsaid) {
                self.keeps.set_value(name, given(was));
            }
        }
    }

    fn variables(&self) -> BTreeMap<String, Said> {
        self.keeps
            .iter_raw()
            .filter(|(_, is_constant, _)| !is_constant)
            .filter_map(|(name, _, held)| Some((name.to_owned(), said(held)?)))
            .collect()
    }

    fn goes_on_as(&mut self, program: &Arc<Program>) {
        let mut keeps = program.keeps.clone();

        for (name, _, unsaid) in program.keeps.iter_raw() {
            let (was, is) = (kept(&self.program.keeps, name), kept(&self.keeps, name));

            if let (Some(was), Some(is), Some(unsaid)) = (was, is, said(unsaid))
                && was != is
                && is.is_of_the_kind_of(&unsaid)
            {
                keeps.set_value(name.to_owned(), given(is));
            }
        }

        self.program = program.clone();
        self.keeps = keeps;
        self.is_off = false;
    }
}

impl Default for Scripts {
    fn default() -> Self {
        Self {
            verbs: VERBS.to_vec(),
            tools: Arc::new(Tools::knowing(VERBS)),
            files: HashMap::new(),
            programs: HashMap::new(),
            reach: None,
        }
    }
}

impl Scripts {
    pub fn also_know(&mut self, verbs: &[Verb]) {
        self.verbs.extend(verbs);
        self.tools = Arc::new(self.equipped());
    }

    fn equipped(&self) -> Tools {
        let mut tools = Tools::knowing(&self.verbs);

        if let Some(reach) = &self.reach {
            tools = tools.with_reach(reach);
        }

        tools
    }

    pub fn counts_into(&mut self, reach: &Reach) {
        self.reach = Some(reach.clone());
        self.tools = Arc::new(self.equipped());

        for program in self.programs.values() {
            reach.knows(program);
        }
    }

    pub fn verbs(&self) -> &[Verb] {
        &self.verbs
    }

    pub fn halt_at(&mut self, halts: Vec<Halt>, attended: &Attended) {
        if self.tools.halting.is_none() {
            self.tools = Arc::new(Tools::knowing(&self.verbs).attended(attended));
        }

        if let Some(halting) = &self.tools.halting {
            halting.is_told_of(halts);
        }
    }

    pub fn text_of(&self, file: &str) -> Option<Arc<str>> {
        let written = self.files.get(file).and_then(Option::as_ref).or_else(|| {
            self.files
                .iter()
                .filter(|(named, _)| is_one_file(named, file))
                .find_map(|(_, written)| written.as_ref())
        })?;

        Some(Arc::clone(&written.text))
    }

    pub fn texts(&self) -> BTreeMap<String, Arc<str>> {
        self.files
            .iter()
            .filter_map(|(file, written)| Some((file.clone(), Arc::clone(&written.as_ref()?.text))))
            .collect()
    }

    pub fn halts_in_vain(&self) -> Vec<(Halt, String)> {
        self.tools
            .halting
            .as_ref()
            .map(|halting| halting.in_vain())
            .unwrap_or_default()
    }

    pub fn read(&mut self, file: &str, text: &str) -> Result<()> {
        match Written::read(&self.tools, file, text) {
            Ok(written) => {
                self.files.insert(file.to_owned(), Some(Arc::new(written)));
                self.are_put_together_with(file)
            }

            Err(error) => {
                self.is_missing(file);

                Err(error)
            }
        }
    }

    pub fn is_missing(&mut self, file: &str) {
        self.files.entry(file.to_owned()).or_insert(None);

        if let Err(error) = self.are_put_together_with(file) {
            tracing::error!(
                error = &error as &dyn std::error::Error,
                "a script is left out until what it uses is there"
            );
        }
    }

    fn taken_by(&self, file: &str) -> std::result::Result<Vec<(&str, &Arc<Written>)>, Lacking> {
        let mut taken: Vec<(&str, &Arc<Written>)> = Vec::new();
        let mut wanted: VecDeque<&str> = VecDeque::from([file]);

        while let Some(next) = wanted.pop_front() {
            if taken.iter().any(|(had, _)| *had == next) {
                continue;
            }

            let (name, written) = self.files.get_key_value(next).ok_or(Lacking::NotAskedFor)?;
            let written = written
                .as_ref()
                .ok_or_else(|| Lacking::NotThere(next.to_owned()))?;

            if taken.len() > MOST_TAKEN {
                return Err(Lacking::TooMany);
            }

            taken.push((name, written));
            wanted.extend(written.takes.iter().map(String::as_str));
        }

        Ok(taken)
    }

    pub fn is_written(&mut self, tools: &Tools, file: &str, text: &str) -> Result<()> {
        let written = Written::read(tools, file, text)?;

        self.files.insert(file.to_owned(), Some(Arc::new(written)));

        Ok(())
    }

    pub fn put_together_by(&mut self, tools: &Tools, file: &str) -> Result<Program> {
        let lacking: BTreeSet<String> = self
            .files
            .values()
            .flatten()
            .flat_map(|written| &written.takes)
            .filter(|taken| !self.files.contains_key(*taken))
            .cloned()
            .collect();

        self.files
            .extend(lacking.into_iter().map(|lacking| (lacking, None)));

        self.is_put_together(tools, file)?
            .ok_or_else(|| Error::TakesWhatIsNotThere {
                file: file.to_owned(),
                taken: file.to_owned(),
            })
    }

    fn is_put_together(&self, tools: &Tools, file: &str) -> Result<Option<Program>> {
        match self.taken_by(file) {
            Ok(taken) => match taken.split_first() {
                Some(((_, written), taken)) => Program::of(tools, file, written, taken).map(Some),

                None => Ok(None),
            },

            Err(Lacking::NotAskedFor) => Ok(None),
            Err(Lacking::NotThere(taken)) if taken == file => Ok(None),

            Err(Lacking::NotThere(taken)) => Err(Error::TakesWhatIsNotThere {
                file: file.to_owned(),
                taken,
            }),

            Err(Lacking::TooMany) => Err(Error::TakesTooMany {
                file: file.to_owned(),
                most: MOST_TAKEN,
            }),
        }
    }

    fn uses(&self, file: &str, taken: &str) -> bool {
        let mut seen = BTreeSet::new();
        let mut left = vec![file];

        while let Some(next) = left.pop() {
            if next == taken {
                return true;
            }

            if seen.insert(next)
                && let Some(Some(written)) = self.files.get(next)
            {
                left.extend(written.takes.iter().map(String::as_str));
            }
        }

        false
    }

    fn are_put_together_with(&mut self, file: &str) -> Result<()> {
        let using: BTreeSet<String> = self
            .files
            .keys()
            .filter(|other| self.uses(other, file))
            .cloned()
            .collect();
        let mut first_wrong = Ok(());

        for file in using {
            match self.is_put_together(&self.tools, &file) {
                Ok(Some(program)) => {
                    let program = Arc::new(program);

                    if let Some(reach) = &self.reach {
                        reach.knows(&program);
                    }

                    self.programs.insert(file, program);
                }

                Ok(None) => {}
                Err(error) => first_wrong = first_wrong.and(Err(error)),
            }
        }

        first_wrong
    }

    pub fn not_read(&self, world: &mut World) -> BTreeSet<String> {
        let mut scripts = world.query_filtered::<&Script, EvenAtRest>();

        let named = scripts
            .iter(world)
            .map(|script| &script.file)
            .filter(|file| !file.is_empty());
        let taken = self
            .files
            .values()
            .flatten()
            .flat_map(|written| &written.takes);

        named
            .chain(taken)
            .filter(|file| !self.files.contains_key(*file))
            .cloned()
            .collect()
    }

    pub fn variables(&self, file: &str) -> Vec<(String, Said)> {
        let Some(program) = self.programs.get(file) else {
            return Vec::new();
        };

        let mut variables: Vec<_> = program
            .keeps
            .iter_raw()
            .filter(|(_, is_constant, _)| !is_constant)
            .filter_map(|(name, _, held)| Some((name.to_owned(), said(held)?)))
            .collect();

        variables.reverse();
        variables
    }
}

impl Tools {
    pub fn knowing(verbs: &[Verb]) -> Self {
        let host = Arc::new(Mutex::new(Host::default()));
        let taken = Taken::default();

        Self {
            engine: engine(&host, &taken, verbs),
            counted: OnceLock::new(),
            verbs: verbs.to_vec(),
            halting: None,
            reach: None,
            host,
            taken,
        }
    }

    fn with_reach(mut self, reach: &Reach) -> Self {
        reach.is_counted_by(&mut self.engine);
        self.reach = Some(reach.clone());

        self
    }

    fn attended(mut self, attended: &Attended) -> Self {
        let halting = Arc::new(Halting::new(Arc::clone(&self.host), attended));

        is_halted_by(&mut self.engine, &halting);
        self.halting = Some(halting);

        self
    }

    fn counted(&self) -> &Engine {
        self.counted.get_or_init(|| {
            let mut engine = engine(&self.host, &self.taken, &self.verbs);

            if let Some(reach) = &self.reach {
                reach.is_counted_by(&mut engine);
            }

            if let Some(halting) = &self.halting {
                is_halted_by(&mut engine, halting);
            }

            counts_operations(&mut engine);
            engine
        })
    }

    fn called(
        &self,
        program: &Arc<Program>,
        keeps: &mut Scope<'static>,
        wanted: Wanted,
    ) -> Result<Option<Said>> {
        let hook = wanted.hook;
        let options = CallFnOptions::new().eval_ast(false).rewind_scope(true);
        let before = keeps.len();
        let takes = program.hooks.get(&hook).copied().unwrap_or_default();
        let with: Vec<Dynamic> = wanted.with.into_iter().take(takes).map(given).collect();
        let tallying = script_costs_tallying();
        let counts_operations = tallying == Tallying::Operations;

        let entity = {
            let mut host = self.host.lock();

            host.is_about(wanted.of);
            counts_operations
                .then(|| host.world().get::<Id>(wanted.of).cloned())
                .flatten()
        };

        keeps.push(ME, Handle(wanted.of));

        if let Some(halting) = &self.halting {
            halting.begins(program, wanted.of, hook);
        }

        let mut tallied = (tallying != Tallying::Nothing)
            .then(|| CallGuard::begin(&program.file, hook, entity, counts_operations));
        let runner = if counts_operations {
            self.counted()
        } else {
            &self.engine
        };
        let outcome = runner.call_fn_with_options::<Dynamic>(
            options,
            keeps,
            &program.tree,
            hook.name(),
            with,
        );

        keeps.rewind(before);

        if self
            .halting
            .as_ref()
            .is_some_and(|halting| halting.was_given_up())
        {
            if let Some(tallied) = &mut tallied {
                tallied.discard();
            }

            return Ok(None);
        }

        if let Err(source) = &outcome
            && matches!(
                source.unwrap_inner(),
                EvalAltResult::ErrorTooManyOperations(_)
            )
            && let Some(tallied) = &mut tallied
        {
            tallied.ran_out_of_budget();
        }

        drop(tallied);

        let gave = outcome.map_err(|source| program.went_wrong(Some(hook), source))?;

        if weighs_too_much(keeps) {
            return Err(Error::KeepsTooMuch {
                file: program.file.to_string(),
                most: MOST_BYTES_KEPT,
            });
        }

        Ok(said(&gave))
    }

    fn answer(&self, wanted: Wanted) -> Option<Said> {
        let of = wanted.of;

        if is_out_of_play(self.host.lock().world(), of) {
            return None;
        }

        let (program, mut keeps) = self
            .host
            .lock()
            .world()
            .get_mut::<Running>(of)
            .filter(|running| !running.is_off && running.program.hooks.contains_key(&wanted.hook))
            .map(|mut running| (running.program.clone(), mem::take(&mut running.keeps)))?;

        let outcome = self.called(&program, &mut keeps, wanted);
        let mut host = self.host.lock();
        let stays_on = outcome.as_ref().is_err_and(Error::leaves_the_script_on);
        let mut is_news = true;

        if let Some(mut running) = host.world().get_mut::<Running>(of) {
            running.keeps = keeps;
            running.is_off = outcome.is_err() && !stays_on;

            if let Err(error) = &outcome
                && stays_on
            {
                is_news = running.refusals_told.len() < MOST_FAULTS_KEPT
                    && running.refusals_told.insert(error.to_string());
            }
        }

        match outcome {
            Ok(gave) => gave,

            Err(error) => {
                if !is_news {
                    return None;
                }

                if stays_on {
                    tracing::error!(
                        error = &error as &dyn std::error::Error,
                        "a call of a script failed, and the script stays on"
                    );
                } else {
                    tracing::error!(
                        error = &error as &dyn std::error::Error,
                        "a script is switched off until it is written again"
                    );
                }

                let faults = &mut host.world().resource_mut::<Faults>().0;

                if faults.len() < MOST_FAULTS_KEPT {
                    faults.push((of, error));
                }

                None
            }
        }
    }

    fn answer_all(&self, world: &mut World, all: Vec<Wanted>) {
        if all.is_empty() {
            return;
        }

        self.host.lock().change_places(world);

        for wanted in all {
            self.answer(wanted);
        }

        self.host.lock().change_places(world);
    }
}

fn everyone_with(world: &mut World, hook: Hook, with: &[Said]) -> Vec<Wanted> {
    let mut running = world.query::<(Entity, &Running)>();

    let mut all: Vec<Wanted> = running
        .iter(world)
        .filter(|(_, running)| !running.is_off && running.program.hooks.contains_key(&hook))
        .map(|(of, _)| Wanted {
            of,
            hook,
            with: with.to_vec(),
        })
        .collect();

    all.sort_by_key(|wanted| wanted.of.index_u32());
    all
}

fn answers(world: &mut World, hook: Hook, with: Vec<(Entity, Vec<Said>)>) {
    let tools = world.resource::<Scripts>().tools.clone();

    tools.answer_all(
        world,
        with.into_iter()
            .map(|(of, with)| Wanted { of, hook, with })
            .collect(),
    );
}

pub fn running_file(world: &World, of: Entity) -> Option<&str> {
    let running = world.get::<Running>(of)?;
    let file = world.get::<Script>(of)?.file.as_str();

    (!running.is_off && &*running.program.file == file).then_some(file)
}

pub fn scripts_begin(world: &mut World) {
    let [comes_back, begins] = scripts_are_taken_up(world);

    answers(world, Hook::ComesBack, comes_back);
    answers(world, Hook::Begins, begins);
}

pub fn scripts_go_on_unheard(world: &mut World) {
    scripts_are_taken_up(world);
}

fn scripts_are_taken_up(world: &mut World) -> [Vec<(Entity, Vec<Said>)>; 2] {
    let mut written = world.query::<(Entity, Ref<'_, Script>, Option<&Running>)>();
    let mut running = world.query::<(Entity, &Running, Option<&Script>)>();
    let scripts = world.resource::<Scripts>();

    let mut to_take_up: Vec<(Entity, Script, Tick, Arc<Program>)> = written
        .iter(world)
        .filter_map(|(of, script, running)| {
            let program = scripts.programs.get(&script.file)?;
            let heeded = script.last_changed();

            let is_up_to_date = running.is_some_and(|running| {
                Arc::ptr_eq(&running.program, program) && running.heeded == heeded
            });

            (!is_up_to_date).then(|| (of, Script::clone(&script), heeded, program.clone()))
        })
        .collect();

    let mut left: Vec<Entity> = running
        .iter(world)
        .filter(|(_, running, script)| {
            script.is_none_or(|script| script.file != *running.program.file)
        })
        .map(|(of, ..)| of)
        .collect();

    left.sort_unstable();
    to_take_up.sort_by_key(|(of, ..)| of.index_u32());

    for of in left {
        world.entity_mut(of).remove::<Running>();
    }

    let mut begins = Vec::new();
    let mut comes_back = Vec::new();

    for (of, script, heeded, program) in to_take_up {
        let Some(mut running) = world.get_mut::<Running>(of) else {
            let mut running = Running::of(&program, &script, heeded);
            let mut entity = world.entity_mut(of);

            if let Some(resumes) = entity.take::<Resumes>() {
                running.takes_up(resumes.0);
                comes_back.push((of, Vec::new()));
            } else {
                begins.push((of, Vec::new()));
            }

            entity.insert(running);

            continue;
        };

        let is_written_again = !Arc::ptr_eq(&running.program, &program);

        if is_written_again {
            running.goes_on_as(&program);
        }

        running.heeds(&script, heeded);

        if is_written_again {
            world
                .resource_mut::<Faults>()
                .0
                .retain(|(whose, _)| *whose != of);
        }
    }

    [comes_back, begins]
}

pub fn scripts_keep(world: &mut World) -> Vec<(Entity, BTreeMap<String, Said>)> {
    let mut kept = world.query_filtered::<(Entity, AnyOf<(&Running, &Resumes)>), EvenAtRest>();

    kept.iter(world)
        .filter_map(|(of, (running, resumes))| {
            let keeps = running
                .map(Running::variables)
                .or_else(|| Some(resumes?.0.clone()))?;

            Some((of, keeps))
        })
        .collect()
}

pub fn scripts_that_are_off(world: &mut World) -> Vec<Entity> {
    let mut running = world.query_filtered::<(Entity, &Running), EvenAtRest>();

    running
        .iter(world)
        .filter(|(_, running)| running.is_off)
        .map(|(of, _)| of)
        .collect()
}

pub fn a_script_is_off(world: &mut World, of: Entity) {
    if let Some(mut running) = world.get_mut::<Running>(of) {
        running.is_off = true;
    }
}

pub fn script_keeps(world: &World, of: Entity) -> BTreeMap<String, Said> {
    world
        .get::<Running>(of)
        .map(Running::variables)
        .unwrap_or_default()
}

pub fn script_shows(world: &World, of: Entity) -> Option<Shown> {
    let running = world.get::<Running>(of)?;

    Some(Showing::over(world).keeps(&running.keeps))
}

pub fn script_keeps_the(world: &World, of: Entity, variable: &str) -> Option<Said> {
    let held = world.get::<Running>(of)?.keeps.get(variable)?;

    Some(said(held).unwrap_or_default())
}

fn seconds_of(world: &World) -> Said {
    Said::Number(world.resource::<Clock>().passed.as_secs_f64())
}

pub fn scripts_answer(world: &mut World, hook: Hook, with: &[Said]) {
    let all = everyone_with(world, hook, with);
    let tools = world.resource::<Scripts>().tools.clone();

    tools.answer_all(world, all);
}

pub fn script_answers(world: &World, of: Entity, hook: Hook) -> bool {
    world
        .get::<Running>(of)
        .is_some_and(|running| !running.is_off && running.program.hooks.contains_key(&hook))
}

pub fn any_script_answers(world: &mut World, hook: Hook) -> bool {
    let mut running = world.query::<&Running>();

    running
        .iter(world)
        .any(|running| !running.is_off && running.program.hooks.contains_key(&hook))
}

pub fn script_hears_all_of(world: &World, of: Entity, hook: Hook) -> bool {
    world
        .get::<Running>(of)
        .is_some_and(|running| running.hears_all_of(hook))
}

pub fn any_script_hears_all_of(world: &mut World, hook: Hook) -> bool {
    let mut running = world.query::<&Running>();

    running
        .iter(world)
        .any(|running| running.hears_all_of(hook))
}

pub fn scripts_answer_each(world: &mut World, hook: Hook, each: Vec<(Entity, Vec<Said>)>) {
    answers(world, hook, each);
}

pub fn script_is_asked(world: &mut World, of: Entity, hook: Hook, with: Vec<Said>) -> Option<Said> {
    let tools = world.resource::<Scripts>().tools.clone();

    tools.host.lock().change_places(world);

    let gave = tools.answer(Wanted { of, hook, with });

    tools.host.lock().change_places(world);

    gave
}

pub fn scripts_each_frame(world: &mut World) {
    let seconds = seconds_of(world);

    scripts_answer(world, Hook::EachFrame, &[seconds]);
}

pub fn scripts_each_step(world: &mut World) {
    let seconds = seconds_of(world);

    scripts_answer(world, Hook::EachStep, &[seconds]);
}

fn what_waits_at_rest_waits_longer(world: &mut World) {
    let passed = world.resource::<Clock>().passed.as_secs_f64();

    world.resource_scope(|world, mut later: Mut<'_, Later>| {
        for waiting in &mut later.waiting {
            if is_out_of_play(world, waiting.telling.to) {
                waiting.when += passed;
            }
        }
    });
}

fn heard_as(telling: Telling, how: Said) -> Vec<Said> {
    vec![Said::Text(telling.what), telling.with_it, how]
}

pub fn scripts_hear(world: &mut World) {
    what_waits_at_rest_waits_longer(world);

    let now = world.resource::<Clock>().since_the_start.as_secs_f64();
    let mut due: Vec<Waiting> = world
        .resource_mut::<Later>()
        .waiting
        .extract_if(.., |waiting| waiting.is_due_at(now))
        .collect();

    due.retain(|waiting| world.get_entity(waiting.telling.to).is_ok());
    due.sort_by(|one, other| one.when.total_cmp(&other.when));

    let again: Vec<Waiting> = due
        .iter()
        .filter_map(|waiting| waiting.told_next(now))
        .collect();

    world.resource_mut::<Later>().waiting.extend(again);

    let told = mem::take(&mut world.resource_mut::<Told>().0);
    let presses = mem::take(&mut world.resource_mut::<ToldOfAPress>().0);

    let mut all: Vec<(Entity, Vec<Said>)> = due
        .into_iter()
        .map(|waiting| waiting.telling)
        .chain(told)
        .map(|telling| (telling.to, heard_as(telling, Said::Nothing)))
        .collect();

    for (telling, how) in presses {
        if how == HowPressed::BySecondButton && !script_hears_all_of(world, telling.to, Hook::Told)
        {
            continue;
        }

        all.push((
            telling.to,
            heard_as(telling, Said::Text(how.said().to_owned())),
        ));
    }

    answers(world, Hook::Told, all);
}

pub fn scripts_are_known(world: &mut World) {
    world.init_resource::<Scripts>();
    world.init_resource::<Faults>();
    world.init_resource::<Told>();
    world.init_resource::<ToldOfAPress>();
    world.init_resource::<Later>();
    world.init_resource::<Dice>();
}
