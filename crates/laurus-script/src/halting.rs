use std::{
    borrow::Cow,
    collections::{BTreeMap, HashMap},
    sync::Arc,
};

use bevy_ecs::{entity::Entity, world::World};
use laurus_core::is_one_file;
use parking_lot::Mutex;
use rhai::{
    AST, ASTNode, CallFnOptions, Dynamic, Engine, EvalAltResult, EvalContext, Expr, Position, Stmt,
    debugger::{DebuggerCommand, DebuggerEvent},
};

use crate::{
    changing::{Settable, Simple},
    error::{Where, words_of},
    hook::Hook,
    running::Program,
    runs::{Address, Place, address_of},
    shown::{AsItWas, Showing, Shown},
    tally::ConditionGuard,
    token::ME,
    tongue::{Handle, Shared, Taken, engine},
};

const ASKS: &str = "what_a_mark_asks";
const THIS: &str = "this";

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Halt {
    pub file: String,
    pub line: usize,
    pub only_if: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Onward {
    Sets { name: Cow<'static, str>, to: Simple },
    RunsOn,
    ToTheNextLine,
    IntoACall,
    OutOfTheCall,
    GivenUp,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Level {
    pub function: String,
    pub file: String,
    pub line: usize,
    pub holds: Vec<Shown>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Standstill {
    pub of: Entity,
    pub hook: Hook,
    pub made_of: Vec<String>,
    pub levels: Vec<Level>,
    pub me: Shown,
    pub is_lent: bool,
}

pub type Attends = Arc<dyn Fn(&mut World, Standstill) -> Onward + Send + Sync>;

#[derive(Clone)]
pub struct Attended {
    pub by: Attends,
    pub only_ask: &'static [&'static str],
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Spot {
    file: Arc<str>,
    place: Place,
}

struct Reached {
    program: Arc<Program>,
    places: HashMap<Address, Spot>,
    halts: HashMap<Address, Vec<Halt>>,
    of_the_halts: u64,
}

#[derive(Clone, Copy)]
enum Seeks {
    TheNextLine,
    ACall,
    TheEndOfTheCall,
}

struct Sought {
    seeks: Seeks,
    from: Spot,
    begun_at: Option<Address>,
    level: usize,
}

struct Frame {
    level: usize,
    spot: Spot,
    held: Vec<(String, AsItWas)>,
}

struct Calling {
    of: Entity,
    hook: Hook,
    reached: Arc<Reached>,
    frames: Vec<Frame>,
    sought: Option<Sought>,
    is_asked_about: bool,
    is_given_up: bool,
}

#[derive(Default)]
struct State {
    halts: Vec<Halt>,
    of_the_halts: u64,
    reached: BTreeMap<String, Arc<Reached>>,
    calling: Option<Calling>,
    in_vain: BTreeMap<Halt, String>,
}

pub struct Halting {
    state: Mutex<State>,
    host: Shared,
    attends: Attends,
}

impl Reached {
    fn by(program: &Arc<Program>, halts: &[Halt], of_the_halts: u64) -> Self {
        let mut places = HashMap::new();
        let mut halted: HashMap<Address, Vec<Halt>> = HashMap::new();

        for (file, runs) in program.runs() {
            let named: Arc<str> = file.into();

            places.extend(runs.places().map(|(address, place)| {
                (
                    address,
                    Spot {
                        file: Arc::clone(&named),
                        place: place.clone(),
                    },
                )
            }));

            for halt in halts.iter().filter(|halt| is_one_file(&halt.file, file)) {
                if let Some((_, address)) = runs.first_from(halt.line) {
                    halted.entry(address).or_default().push(halt.clone());
                }
            }
        }

        Self {
            program: Arc::clone(program),
            places,
            halts: halted,
            of_the_halts,
        }
    }
}

impl Sought {
    fn is_at(&self, address: Address, spot: &Spot, level: usize) -> bool {
        let is_another_line = || {
            let is_another = spot.place.line != self.from.place.line || spot.file != self.from.file;

            is_another || Some(address) == self.begun_at
        };

        match self.seeks {
            Seeks::TheEndOfTheCall => level < self.level,
            Seeks::ACall if level > self.level => true,

            Seeks::ACall | Seeks::TheNextLine => {
                level < self.level || level == self.level && is_another_line()
            }
        }
    }
}

impl State {
    fn reached_by(&mut self, program: &Arc<Program>) -> Arc<Reached> {
        if let Some(reached) = self.reached.get(program.file())
            && Arc::ptr_eq(&reached.program, program)
            && reached.of_the_halts == self.of_the_halts
        {
            return Arc::clone(reached);
        }

        let reached = Arc::new(Reached::by(program, &self.halts, self.of_the_halts));

        self.reached
            .insert(program.file().to_owned(), Arc::clone(&reached));

        reached
    }
}

fn calls_by_a_dot(expression: &Expr) -> bool {
    match expression {
        Expr::MethodCall(..) => true,

        Expr::Dot(both, ..) | Expr::Index(both, ..) => {
            calls_by_a_dot(&both.lhs) || calls_by_a_dot(&both.rhs)
        }

        _ => false,
    }
}

fn is_about_to_call(node: ASTNode<'_>) -> bool {
    match node {
        ASTNode::Expr(Expr::FnCall(call, _)) | ASTNode::Stmt(Stmt::FnCall(call, _)) => {
            !call.is_operator_call()
        }

        ASTNode::Expr(expression @ (Expr::Dot(..) | Expr::Index(..))) => calls_by_a_dot(expression),
        _ => false,
    }
}

fn line_called_from(node: ASTNode<'_>) -> Option<usize> {
    let at = match node {
        ASTNode::Expr(Expr::FnCall(call, at) | Expr::MethodCall(call, at))
        | ASTNode::Stmt(Stmt::FnCall(call, at)) => (!call.is_operator_call()).then_some(at),
        _ => None,
    };

    at.and_then(|at| at.line())
}

fn held_in(context: &EvalContext<'_, '_, '_, '_, '_, '_>) -> Vec<(String, Dynamic)> {
    let mut held: Vec<(String, Dynamic)> = Vec::new();

    for (name, _, value) in context.scope().iter_raw() {
        if name != ME && held.iter().all(|(known, _)| known != name) {
            held.push((name.to_owned(), value.clone()));
        }
    }

    held.extend(
        context
            .this_ptr()
            .map(|this| (THIS.to_owned(), this.clone())),
    );
    held.reverse();
    held
}

fn sets(context: &mut EvalContext<'_, '_, '_, '_, '_, '_>, name: &str, to: &Simple) {
    if name == THIS {
        if let Some(this) = context.this_ptr_mut() {
            to.is_put_into(this);
        }
    } else if name != ME
        && let Some(held) = context.scope_mut().get_mut(name)
    {
        to.is_put_into(held);
    }
}

fn asking(engine: &Engine, condition: &str) -> Result<AST, String> {
    engine
        .compile(format!("fn {ASKS}() {{ (\n{condition}\n) }}"))
        .map_err(|error| error.err_type().to_string())
}

pub fn what_is_wrong_with_a_condition(condition: &str) -> Option<String> {
    asking(&engine(&Arc::default(), &Taken::default(), []), condition).err()
}

impl Halting {
    pub fn new(host: Shared, attended: &Attended) -> Self {
        host.lock().may_be_asked(attended.only_ask);

        Self {
            state: Mutex::default(),
            host,
            attends: Arc::clone(&attended.by),
        }
    }

    pub fn is_told_of(&self, halts: Vec<Halt>) {
        let mut state = self.state.lock();

        if state.halts == halts {
            return;
        }

        state.in_vain = halts
            .iter()
            .filter_map(|halt| {
                let wrong = what_is_wrong_with_a_condition(halt.only_if.as_ref()?)?;

                Some((halt.clone(), wrong))
            })
            .collect();
        state.halts = halts;
        state.of_the_halts += 1;
    }

    pub fn in_vain(&self) -> Vec<(Halt, String)> {
        self.state
            .lock()
            .in_vain
            .iter()
            .map(|(halt, why)| (halt.clone(), why.clone()))
            .collect()
    }

    pub fn begins(&self, program: &Arc<Program>, of: Entity, hook: Hook) {
        let mut state = self.state.lock();

        let reached = state.reached_by(program);

        state.calling = Some(Calling {
            of,
            hook,
            reached,
            frames: Vec::new(),
            sought: None,
            is_asked_about: false,
            is_given_up: false,
        });
    }

    pub fn was_given_up(&self) -> bool {
        self.state
            .lock()
            .calling
            .take()
            .is_some_and(|calling| calling.is_given_up)
    }

    fn holds(
        &self,
        halt: &Halt,
        (program, of): (&Program, Entity),
        context: &EvalContext<'_, '_, '_, '_, '_, '_>,
    ) -> Result<bool, String> {
        let Some(condition) = &halt.only_if else {
            return Ok(true);
        };

        let engine = context.engine();
        let asks = program.functions_with(&asking(engine, condition)?);
        let mut scope = context.scope().clone();
        let mut this = context.this_ptr().cloned();
        let mut options = CallFnOptions::new().eval_ast(false).rewind_scope(true);

        if !scope.contains(ME) {
            scope.push(ME, Handle(of));
        }

        if let Some(this) = &mut this {
            options = options.bind_this_ptr(this);
        }

        self.host.lock().is_only_asked();

        let _condition = ConditionGuard::begin();
        let answer = engine.call_fn_with_options::<Dynamic>(options, &mut scope, &asks, ASKS, ());

        drop(_condition);
        self.host.lock().is_asked_no_more();

        let answer = answer.map_err(|error| words_of(&error))?;

        answer
            .as_bool()
            .map_err(|kind| format!("it gives {kind} and not true or false"))
    }

    fn is_wanted(
        &self,
        halts: &[Halt],
        whose: (&Program, Entity),
        context: &EvalContext<'_, '_, '_, '_, '_, '_>,
    ) -> bool {
        halts
            .iter()
            .any(|halt| match self.holds(halt, whose, context) {
                Ok(holds) => holds,

                Err(why) => {
                    self.state.lock().in_vain.insert(halt.clone(), why);

                    false
                }
            })
    }

    fn standstill(
        &self,
        context: Option<&EvalContext<'_, '_, '_, '_, '_, '_>>,
    ) -> Option<Standstill> {
        let mut state = self.state.lock();

        let calling = state.calling.as_mut()?;
        let mut host = self.host.lock();

        let mut showing = Showing::over(host.world());

        let me = showing.entity(calling.of);
        let mut levels: Vec<Level> = calling
            .frames
            .iter()
            .rev()
            .map(|frame| Level {
                function: frame.spot.place.function.to_string(),
                file: frame.spot.file.to_string(),
                line: frame.spot.place.line,
                holds: frame
                    .held
                    .iter()
                    .map(|(name, held)| showing.as_it_was(name, held))
                    .collect(),
            })
            .collect();

        if let Some(context) = context
            && let Some(innermost) = levels.first_mut()
        {
            innermost.holds = held_in(context)
                .iter()
                .map(|(name, held)| {
                    let mut shown = showing.shows(name, held);
                    let may_change =
                        name == THIS || context.scope().is_constant(name) == Some(false);

                    if may_change {
                        shown.takes = Settable::of(held);
                    }

                    shown
                })
                .collect();
        }

        Some(Standstill {
            of: calling.of,
            hook: calling.hook,
            made_of: calling
                .reached
                .program
                .runs()
                .map(|(file, _)| file.to_owned())
                .collect(),
            levels,
            me,
            is_lent: context.is_some(),
        })
    }

    fn waits(&self, standstill: Standstill) -> Onward {
        let mut world = std::mem::take(self.host.lock().world());

        let onward = (self.attends)(&mut world, standstill);

        *self.host.lock().world() = world;

        onward
    }

    fn goes_on(&self, onward: Onward, from: Sought) -> Result<DebuggerCommand, Box<EvalAltResult>> {
        let mut state = self.state.lock();

        let Some(program) = state
            .calling
            .as_ref()
            .map(|calling| Arc::clone(&calling.reached.program))
        else {
            return Ok(DebuggerCommand::Continue);
        };

        let reached = state.reached_by(&program);

        let Some(calling) = &mut state.calling else {
            return Ok(DebuggerCommand::Continue);
        };

        let seeks = match onward {
            Onward::RunsOn | Onward::Sets { .. } => None,
            Onward::ToTheNextLine => Some(Seeks::TheNextLine),
            Onward::IntoACall => Some(Seeks::ACall),
            Onward::OutOfTheCall => Some(Seeks::TheEndOfTheCall),

            Onward::GivenUp => {
                calling.is_given_up = true;

                return Err(Box::new(EvalAltResult::ErrorTerminated(
                    Dynamic::UNIT,
                    Position::NONE,
                )));
            }
        };

        calling.reached = reached;
        calling.sought = seeks.map(|seeks| Sought { seeks, ..from });

        Ok(calling.looks_out())
    }

    pub fn heeds(
        &self,
        context: &mut EvalContext<'_, '_, '_, '_, '_, '_>,
        event: DebuggerEvent<'_>,
        node: ASTNode<'_>,
    ) -> Result<DebuggerCommand, Box<EvalAltResult>> {
        let mut state = self.state.lock();

        let Some(calling) = state
            .calling
            .as_mut()
            .filter(|calling| !calling.is_asked_about)
        else {
            return Ok(DebuggerCommand::Continue);
        };
        let looks_out = calling.looks_out();

        if looks_out == DebuggerCommand::Continue {
            return Ok(looks_out);
        }

        let level = context.call_level();

        match event {
            DebuggerEvent::Start | DebuggerEvent::Step => {}

            DebuggerEvent::FunctionExitWithValue(_)
                if calling.comes_back(level, node.position().into()) =>
            {
                drop(state);

                return self.stands_with_who_called();
            }

            _ => return Ok(looks_out),
        }

        while calling
            .frames
            .last()
            .is_some_and(|frame| frame.level > level)
        {
            calling.frames.pop();
        }

        let address = address_of(node);
        let spot = address.and_then(|address| calling.reached.places.get(&address).cloned());

        if let Some(spot) = &spot {
            match calling
                .frames
                .last_mut()
                .filter(|frame| frame.level == level)
            {
                Some(frame) => {
                    frame.spot = spot.clone();
                    frame.held.clear();
                }

                None => calling.frames.push(Frame {
                    level,
                    spot: spot.clone(),
                    held: Vec::new(),
                }),
            }
        }

        if let Some(frame) = calling
            .frames
            .last_mut()
            .filter(|frame| frame.level == level)
        {
            if let Some(line) = line_called_from(node) {
                frame.spot.place.line = line;
            }

            if is_about_to_call(node) && !context.scope().is_empty() {
                let mut host = self.host.lock();

                frame.held = held_in(context)
                    .into_iter()
                    .map(|(name, held)| {
                        let was = AsItWas::of(&name, held, host.world());

                        (name, was)
                    })
                    .collect();
            }
        }

        let Some((address, spot)) = address.zip(spot) else {
            return Ok(looks_out);
        };

        let is_sought = calling
            .sought
            .as_ref()
            .is_some_and(|sought| sought.is_at(address, &spot, level));
        let reached = Arc::clone(&calling.reached);
        let halts = reached.halts.get(&address);

        if !is_sought {
            let Some(halts) = halts else {
                return Ok(looks_out);
            };
            let of = calling.of;

            calling.is_asked_about = true;
            drop(state);

            let is_wanted = self.is_wanted(halts, (&reached.program, of), context);

            state = self.state.lock();

            if let Some(calling) = &mut state.calling {
                calling.is_asked_about = false;
            }

            if !is_wanted {
                return Ok(looks_out);
            }
        }

        drop(state);

        let Some(mut standstill) = self.standstill(Some(context)) else {
            return Ok(looks_out);
        };

        let onward = loop {
            match self.waits(standstill) {
                Onward::Sets { name, to } => sets(context, &name, &to),
                onward => break onward,
            }

            let Some(again) = self.standstill(Some(context)) else {
                return Ok(looks_out);
            };

            standstill = again;
        };

        self.goes_on(
            onward,
            Sought {
                seeks: Seeks::TheNextLine,
                from: spot,
                begun_at: Some(address),
                level,
            },
        )
    }

    fn stands_with_who_called(&self) -> Result<DebuggerCommand, Box<EvalAltResult>> {
        let from = self.state.lock().calling.as_mut().and_then(|calling| {
            calling.frames.pop();

            let caller = calling.frames.last()?;

            Some(Sought {
                seeks: Seeks::TheNextLine,
                from: caller.spot.clone(),
                begun_at: None,
                level: caller.level,
            })
        });

        let Some(from) = from else {
            return Ok(DebuggerCommand::StepInto);
        };

        loop {
            let Some(standstill) = self.standstill(None) else {
                return Ok(DebuggerCommand::StepInto);
            };

            match self.waits(standstill) {
                Onward::Sets { .. } => {}
                onward => return self.goes_on(onward, from),
            }
        }
    }
}

impl Calling {
    fn comes_back(&self, level: usize, at: Where) -> bool {
        let is_the_end = |frame: &Frame| frame.level == level && frame.spot.place.ends == at;
        let is_sought = |sought: &Sought| sought.level == level;

        self.frames.len() > 1
            && self.frames.last().is_some_and(is_the_end)
            && self.sought.as_ref().is_some_and(is_sought)
    }

    fn looks_out(&self) -> DebuggerCommand {
        if self.is_given_up || self.sought.is_none() && self.reached.halts.is_empty() {
            DebuggerCommand::Continue
        } else {
            DebuggerCommand::StepInto
        }
    }
}
