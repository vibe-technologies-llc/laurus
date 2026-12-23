use std::{fmt::Write as _, sync::Arc};

use bevy_ecs::{entity::Entity, world::World};
use rhai::{AST, Dynamic, Scope};

use super::{MOST_BYTES_KEPT, Program, Running, Scripts, Tools, Written, weighs_too_much};
use crate::{
    error::{Error, Result},
    homes::Homes,
    offered::{Hint, Offers, hint_at, offered},
    reading::{Lexed, Read, Shared},
    scripting::Scripting,
    shown::{Showing, Shown},
    token::{ME, Sort},
    tongue::{Handle, Vector},
};

pub const CONSOLE: &str = "console";
const OPENS_THE_LINE: &str = "fn a_line() {\n";
const CLOSES_THE_LINE: &str = "\n}";

#[derive(Clone, Default)]
pub struct Slate {
    keeps: Scope<'static>,
}

#[derive(Debug)]
pub struct Answered {
    pub printed: Vec<String>,
    pub gives: Result<Option<Shown>>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Helped {
    pub offers: Offers,
    pub hint: Option<Hint>,
}

struct Reads {
    tree: AST,
    homes: Homes,
}

fn read(tools: &Tools, program: Option<&Program>, line: &str) -> Result<Reads> {
    let mut written = Written::read(tools, CONSOLE, line)?;

    if let Some(taken) = written.takes.pop() {
        return Err(Error::TakesAFileOnALine {
            file: CONSOLE.to_owned(),
            taken,
        });
    }

    let mut homes = program.map_or_else(Homes::default, |program| program.homes.clone());

    homes.takes_in(CONSOLE, &written);

    let tree = match program {
        Some(program) => program.functions_with(&written.tree),
        None => written.tree,
    };

    Ok(Reads { tree, homes })
}

fn oldest_first(keeps: &Scope<'_>) -> Vec<(String, Dynamic)> {
    let mut held: Vec<_> = keeps
        .iter_raw()
        .map(|(name, _, held)| (name.to_owned(), held.clone()))
        .collect();

    held.reverse();
    held
}

fn holding(held: impl IntoIterator<Item = (String, Dynamic)>) -> Scope<'static> {
    let mut keeps = Scope::new();

    for (name, held) in held {
        keeps.push_dynamic(name, held);
    }

    keeps
}

fn of_the_kind_of(held: &Dynamic) -> &'static str {
    if held.is::<Handle>() {
        ME
    } else if held.is::<Vector>() {
        "vec(0, 0, 0)"
    } else {
        "()"
    }
}

fn written_around(keeps: [&Scope<'_>; 2]) -> String {
    let mut around = String::new();

    for (name, held) in keeps.into_iter().flat_map(oldest_first) {
        writeln!(around, "let {name} = {};", of_the_kind_of(&held)).ok();
    }

    around.push_str(OPENS_THE_LINE);
    around
}

impl Slate {
    pub fn helps(
        &self,
        (world, scripting): (&World, &Scripting),
        (line, caret): (&str, usize),
        me: Entity,
    ) -> Helped {
        let running = world.get::<Running>(me);
        let nothing = Scope::new();
        let its_own = running.map_or(&nothing, |running| &running.keeps);

        let mut text = written_around([&self.keeps, its_own]);

        let before = text.len();

        text.push_str(line);
        text.push_str(CLOSES_THE_LINE);

        let lent: Vec<Shared> = running
            .into_iter()
            .flat_map(|running| &running.program.made_of)
            .flat_map(|(file, written)| written.lends(file))
            .cloned()
            .collect();
        let lexed = Lexed::of(scripting, &text);

        let read = Read::of(scripting, &text, &lexed, &lent);
        let caret = before + line.floor_char_boundary(caret);

        let mut offers = offered(&read, caret);

        offers.from = offers.from.saturating_sub(before);
        offers.offers.retain(|offer| offer.sort != Sort::Hook);

        Helped {
            offers,
            hint: hint_at(&read, caret),
        }
    }

    pub fn names(&self) -> Vec<String> {
        oldest_first(&self.keeps)
            .into_iter()
            .map(|(name, _)| name)
            .collect()
    }

    pub fn runs(&mut self, world: &mut World, line: &str, me: Entity) -> Answered {
        let tools = Tools::knowing(world.resource::<Scripts>().verbs());

        let script = world
            .get::<Running>(me)
            .map(|running| (Arc::clone(&running.program), running.keeps.clone()));
        let (program, its_own) = script.unzip();

        let read = match read(&tools, program.as_deref(), line) {
            Ok(read) => read,

            Err(error) => {
                return Answered {
                    printed: Vec::new(),
                    gives: Err(error),
                };
            }
        };

        let kept_here = oldest_first(&self.keeps);
        let kept_by_it = oldest_first(&its_own.unwrap_or_default());

        let (count_here, count_by_it) = (kept_here.len(), kept_by_it.len());

        let mut scope = holding(kept_here.into_iter().chain(kept_by_it));

        scope.push(ME, Handle(me));

        {
            let mut host = tools.host.lock();

            host.change_places(world);
            host.is_about(me);
            host.hears_what_is_printed();
        }

        let gave = tools
            .engine
            .eval_ast_with_scope::<Dynamic>(&mut scope, &read.tree);
        let mut host = tools.host.lock();

        let shown = gave
            .map(|gave| (!gave.is_unit()).then(|| Showing::over(host.world()).shows("", &gave)));

        let printed = host.what_was_heard();

        host.change_places(world);

        let mut left = oldest_first(&scope).into_iter();

        let mut here: Vec<_> = left.by_ref().take(count_here).collect();
        let by_it = holding(left.by_ref().take(count_by_it));

        for (name, held) in left.skip(1) {
            here.retain(|(known, _)| *known != name);
            here.push((name, held));
        }

        let here = holding(here);

        if weighs_too_much(&here) || weighs_too_much(&by_it) {
            return Answered {
                printed,
                gives: Err(Error::KeepsTooMuch {
                    file: CONSOLE.to_owned(),
                    most: MOST_BYTES_KEPT,
                }),
            };
        }

        self.keeps = here;

        if let Some(program) = program
            && let Some(mut running) = world
                .get_mut::<Running>(me)
                .filter(|running| Arc::ptr_eq(&running.program, &program))
        {
            running.keeps = by_it;
        }

        let gives = shown.map_err(|source| {
            let (file, at) = read.homes.innermost(CONSOLE, &source);

            Error::WentWrong {
                file: file.to_owned(),
                hook: None,
                at,
                source,
            }
        });

        Answered { printed, gives }
    }
}
