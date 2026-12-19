use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    mem,
    sync::Arc,
};

use bevy_ecs::{
    change_detection::{DetectChanges, Ref, Tick},
    component::Component,
    entity::Entity,
    resource::Resource,
    world::World,
};
use laurus_scene::{Clock, Value};
use parking_lot::Mutex;
use rhai::{AST, CallFnOptions, Dynamic, Engine, EvalAltResult, Position, Scope};

use crate::{
    error::{Error, Result},
    hook::Hook,
    said::Said,
    script::Script,
    tongue::{Handle, Host, Shared, engine, given, said, weight},
    verb::Verb,
    verbs::{Dice, Later, Telling, Told, VERBS},
};

const ME: &str = "me";
const MOST_BYTES_KEPT: usize = 1 << 18;
const MOST_FAULTS_KEPT: usize = 64;

struct Program {
    file: String,
    tree: AST,
    hooks: BTreeSet<Hook>,
    keeps: Scope<'static>,
}

enum Held {
    Good(Arc<Program>),
    Bad,
}

struct Tools {
    engine: Engine,
    host: Shared,
}

#[derive(Resource)]
pub struct Scripts {
    verbs: Vec<Verb>,
    tools: Arc<Tools>,
    programs: HashMap<String, Held>,
}

#[derive(Component)]
struct Running {
    program: Arc<Program>,
    keeps: Scope<'static>,
    heeded: Tick,
    variables: BTreeMap<String, Value>,
    is_off: bool,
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

fn weighs_too_much(keeps: &Scope<'_>) -> bool {
    keeps
        .iter_raw()
        .try_fold(0, |so_far, (name, _, held)| {
            Some(so_far + name.len() + weight(held)?)
        })
        .is_none_or(|weight| weight > MOST_BYTES_KEPT)
}

impl Program {
    fn read(tools: &Tools, file: &str, text: &str) -> Result<Self> {
        let tree = tools
            .engine
            .compile(text)
            .map_err(|source| Error::NotAScript {
                file: file.to_owned(),
                at: source.position().into(),
                source: Box::new(source),
            })?;
        let mut hooks = BTreeSet::new();

        for written in tree.iter_functions() {
            let Some(hook) = Hook::named(written.name) else {
                continue;
            };

            if written.params.len() != hook.takes().len() {
                return Err(Error::AnotherShape {
                    file: file.to_owned(),
                    hook,
                    written: written.params.len(),
                });
            }

            hooks.insert(hook);
        }

        let mut keeps = Scope::new();

        tools
            .engine
            .run_ast_with_scope(&mut keeps, &tree)
            .map_err(|source| went_wrong(file, None, source))?;

        Ok(Self {
            file: file.to_owned(),
            tree,
            hooks,
            keeps,
        })
    }
}

fn went_wrong(file: &str, hook: Option<Hook>, source: Box<EvalAltResult>) -> Error {
    Error::WentWrong {
        file: file.to_owned(),
        hook,
        at: innermost(&source).into(),
        source,
    }
}

fn innermost(error: &EvalAltResult) -> Position {
    match error {
        EvalAltResult::ErrorInFunctionCall(_, _, within, at) => {
            let within = innermost(within);

            if within.is_none() { *at } else { within }
        }

        error => error.position(),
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
                    file = self.program.file,
                    name,
                    "a script has no such variable, or it is of another kind"
                ),
            }
        }

        self.variables.clone_from(&script.variables);
        self.heeded = heeded;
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
            programs: HashMap::new(),
        }
    }
}

impl Scripts {
    pub fn also_know(&mut self, verbs: &[Verb]) {
        self.verbs.extend(verbs);
        self.tools = Arc::new(Tools::knowing(&self.verbs));
    }

    pub fn verbs(&self) -> &[Verb] {
        &self.verbs
    }

    pub fn read(&mut self, file: &str, text: &str) -> Result<()> {
        match Program::read(&self.tools, file, text) {
            Ok(program) => {
                self.programs
                    .insert(file.to_owned(), Held::Good(Arc::new(program)));

                Ok(())
            }

            Err(error) => {
                self.is_missing(file);

                Err(error)
            }
        }
    }

    pub fn is_missing(&mut self, file: &str) {
        self.programs.entry(file.to_owned()).or_insert(Held::Bad);
    }

    pub fn not_read(&self, world: &mut World) -> BTreeSet<String> {
        let mut scripts = world.query::<&Script>();

        scripts
            .iter(world)
            .filter(|script| !script.file.is_empty() && !self.programs.contains_key(&script.file))
            .map(|script| script.file.clone())
            .collect()
    }

    pub fn variables(&self, file: &str) -> Vec<(String, Said)> {
        let Some(Held::Good(program)) = self.programs.get(file) else {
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

    fn program(&self, file: &str) -> Option<&Arc<Program>> {
        match self.programs.get(file)? {
            Held::Good(program) => Some(program),
            Held::Bad => None,
        }
    }
}

impl Tools {
    fn knowing(verbs: &[Verb]) -> Self {
        let host = Arc::new(Mutex::new(Host::default()));

        Self {
            engine: engine(&host, verbs),
            host,
        }
    }

    fn called(&self, program: &Program, keeps: &mut Scope<'static>, wanted: Wanted) -> Result<()> {
        let hook = wanted.hook;
        let options = CallFnOptions::new().eval_ast(false).rewind_scope(true);
        let before = keeps.len();
        let with: Vec<Dynamic> = wanted.with.into_iter().map(given).collect();

        self.host.lock().is_about(wanted.of);
        keeps.push(ME, Handle(wanted.of));

        let outcome = self.engine.call_fn_with_options::<Dynamic>(
            options,
            keeps,
            &program.tree,
            hook.name(),
            with,
        );

        keeps.rewind(before);

        if let Err(source) = outcome {
            return Err(went_wrong(&program.file, Some(hook), source));
        }

        if weighs_too_much(keeps) {
            return Err(Error::KeepsTooMuch {
                file: program.file.clone(),
                most: MOST_BYTES_KEPT,
            });
        }

        Ok(())
    }

    fn answer(&self, wanted: Wanted) {
        let of = wanted.of;

        let Some((program, mut keeps)) = self
            .host
            .lock()
            .world()
            .get_mut::<Running>(of)
            .filter(|running| !running.is_off && running.program.hooks.contains(&wanted.hook))
            .map(|mut running| (running.program.clone(), mem::take(&mut running.keeps)))
        else {
            return;
        };

        let outcome = self.called(&program, &mut keeps, wanted);
        let mut host = self.host.lock();

        if let Some(mut running) = host.world().get_mut::<Running>(of) {
            running.keeps = keeps;
            running.is_off = outcome.is_err();
        }

        if let Err(error) = outcome {
            tracing::error!(
                error = &error as &dyn std::error::Error,
                "a script is switched off until it is written again"
            );

            let faults = &mut host.world().resource_mut::<Faults>().0;

            if faults.len() < MOST_FAULTS_KEPT {
                faults.push((of, error));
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
        .filter(|(_, running)| !running.is_off && running.program.hooks.contains(&hook))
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

pub fn scripts_begin(world: &mut World) {
    let mut written = world.query::<(Entity, Ref<'_, Script>, Option<&Running>)>();
    let mut running = world.query::<(Entity, &Running, Option<&Script>)>();
    let scripts = world.resource::<Scripts>();

    let mut to_take_up: Vec<(Entity, Script, Tick, Arc<Program>)> = written
        .iter(world)
        .filter_map(|(of, script, running)| {
            let program = scripts.program(&script.file)?;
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
            script.is_none_or(|script| script.file != running.program.file)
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

    answers(world, Hook::ComesBack, comes_back);
    answers(world, Hook::Begins, begins);
}

pub fn scripts_keep(world: &mut World) -> Vec<(Entity, BTreeMap<String, Said>)> {
    let mut running = world.query::<(Entity, &Running)>();

    running
        .iter(world)
        .map(|(of, running)| (of, running.variables()))
        .collect()
}

fn seconds_of(world: &World) -> Said {
    Said::Number(world.resource::<Clock>().passed.as_secs_f64())
}

fn everyone(world: &mut World, hook: Hook) {
    let seconds = seconds_of(world);
    let all = everyone_with(world, hook, &[seconds]);
    let tools = world.resource::<Scripts>().tools.clone();

    tools.answer_all(world, all);
}

pub fn scripts_each_frame(world: &mut World) {
    everyone(world, Hook::EachFrame);
}

pub fn scripts_each_step(world: &mut World) {
    everyone(world, Hook::EachStep);
}

pub fn scripts_hear(world: &mut World) {
    let now = world.resource::<Clock>().since_the_start.as_secs_f64();
    let mut due: Vec<(f64, Telling)> = world
        .resource_mut::<Later>()
        .0
        .extract_if(.., |(when, _)| *when <= now)
        .collect();

    due.sort_by(|(one, _), (other, _)| one.total_cmp(other));

    let told = mem::take(&mut world.resource_mut::<Told>().0);
    let all = due
        .into_iter()
        .map(|(_, telling)| telling)
        .chain(told)
        .map(|telling| (telling.to, vec![Said::Text(telling.what), telling.with_it]))
        .collect();

    answers(world, Hook::Told, all);
}

pub fn scripts_touch(world: &mut World, hook: Hook, pairs: &[[Entity; 2]]) {
    let both = pairs
        .iter()
        .flat_map(|[one, other]| [(*one, *other), (*other, *one)])
        .map(|(of, other)| (of, vec![Said::Entity(other)]))
        .collect();

    answers(world, hook, both);
}

pub fn scripts_are_known(world: &mut World) {
    world.init_resource::<Scripts>();
    world.init_resource::<Faults>();
    world.init_resource::<Told>();
    world.init_resource::<Later>();
    world.init_resource::<Dice>();
}
