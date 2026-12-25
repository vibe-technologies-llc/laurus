use bevy_ecs::entity::Entity;
use rhai::{Dynamic, Engine, EvalAltResult, EvalContext, Expression, NativeCallContext, Position};

use super::{
    Asks, Claimed, Joiner, Noted, OnScreenAsked, Played, Plays, VERBS_OF_TESTS,
    told::{cut_short, told},
};
use crate::{
    said::Said,
    tongue::{Shared, refused, said},
    verb::{Refusal, Takes},
};

const SECONDS_OF_A_TAP: f64 = 0.1;
const WAIT_UNTIL: &str = "wait_until";
const AN_EXPRESSION: &str = "$expr$";

type Heard<T> = Result<T, Box<EvalAltResult>>;

#[derive(Clone)]
struct Hearing {
    host: Shared,
    playing: Played,
}

fn are_the_same(one: &Said, other: &Said) -> bool {
    match (one, other) {
        (Said::Count(count), Said::Number(number)) | (Said::Number(number), Said::Count(count)) => {
            *count as f64 == *number
        }

        (Said::List(one), Said::List(other)) => {
            one.len() == other.len()
                && one
                    .iter()
                    .zip(other)
                    .all(|(one, other)| are_the_same(one, other))
        }

        (Said::Table(one), Said::Table(other)) => {
            one.len() == other.len()
                && one.iter().all(|(key, held)| {
                    other
                        .get(key)
                        .is_some_and(|other| are_the_same(held, other))
                })
        }

        (one, other) => one == other,
    }
}

fn apart(one: &Said, other: &Said) -> Option<f64> {
    let number = |said: &Said| match said {
        Said::Count(count) => Some(*count as f64),
        Said::Number(number) => Some(*number),
        _ => None,
    };

    match (one, other) {
        (Said::Vector(one), Said::Vector(other)) => Some(one.distance(*other)),
        (one, other) => Some((number(one)? - number(other)?).abs()),
    }
}

fn of_another_kind(what: &'static str, takes: Takes) -> Box<EvalAltResult> {
    refused(Refusal::OfAnotherKind { what, takes })
}

fn number(what: &'static str, given: &Dynamic) -> Heard<f64> {
    match said(given) {
        Some(Said::Count(count)) => Ok(count as f64),
        Some(Said::Number(number)) if number.is_finite() => Ok(number),
        _ => Err(of_another_kind(what, Takes::Number)),
    }
}

fn text(what: &'static str, given: &Dynamic) -> Heard<String> {
    match said(given) {
        Some(Said::Text(text)) => Ok(text),
        _ => Err(of_another_kind(what, Takes::Text)),
    }
}

impl Hearing {
    fn plays<T>(
        &self,
        does: impl FnOnce(&mut dyn Plays) -> Result<T, Refusal>,
    ) -> Result<T, Refusal> {
        let mut playing = self.playing.lock();

        let plays = playing.plays()?;
        let mut host = self.host.lock();

        host.change_places(plays.world());

        let done = does(plays.as_mut());

        host.change_places(plays.world());
        host.may_do_as_much_again();

        done
    }

    fn heard<T>(&self, does: impl FnOnce(&mut dyn Plays) -> Result<T, Refusal>) -> Heard<T> {
        self.plays(does).map_err(refused)
    }

    fn holds(&self, action: &Dynamic, asks: Asks) -> Heard<()> {
        let action = text("action", action)?;

        self.heard(|plays| plays.holds(&action, asks))
    }

    fn misses(&self, at: Position, claimed: Claimed) -> Box<EvalAltResult> {
        let mut playing = self.playing.lock();

        let seconds = match playing.plays() {
            Ok(plays) => plays.seconds(),
            Err(refusal) => return refused(refusal),
        };

        playing.noted.get_or_insert(Noted::Missed {
            claimed,
            seconds,
            at: at.into(),
        });

        let mut missed = refused(Refusal::DidNotHold);

        missed.set_position(at);
        missed
    }

    fn passes_over(&self, why: String) -> Box<EvalAltResult> {
        self.playing
            .lock()
            .noted
            .get_or_insert(Noted::PassedOver(cut_short(why)));

        refused(Refusal::PassedOver)
    }

    fn both(&self, found: &Dynamic, wanted: &Dynamic) -> [String; 2] {
        let mut host = self.host.lock();

        let world = &*host.world();

        [found, wanted].map(|held| told(world, held))
    }

    fn is_so(
        &self,
        context: &mut EvalContext<'_, '_, '_, '_, '_, '_>,
        claim: &Expression<'_>,
    ) -> Heard<bool> {
        self.host.lock().may_do_as_much_again();

        context
            .eval_expression_tree(claim)?
            .as_bool()
            .map_err(|_| of_another_kind("claim", Takes::Flag))
    }

    fn waits_until(
        &self,
        context: &mut EvalContext<'_, '_, '_, '_, '_, '_>,
        claim: &Expression<'_>,
        at_most: f64,
    ) -> Heard<f64> {
        let mut waited = 0.0;

        while !self.is_so(context, claim)? {
            if waited >= at_most {
                return Err(self.misses(claim.position(), Claimed::NeverSo { waited }));
            }

            waited += self.heard(|plays| plays.passes_a_frame_of(at_most - waited))?;
        }

        Ok(waited)
    }
}

pub fn are_for_tests_alone(engine: &mut Engine) {
    for verb in VERBS_OF_TESTS {
        let takes = vec![std::any::TypeId::of::<Dynamic>(); verb.takes.len()];

        engine.register_raw_fn(verb.name, takes, |_, _| {
            Heard::<Dynamic>::Err(refused(Refusal::ForATestAlone))
        });
    }

    reads_a_block_played_by_another(engine, |_, _| Err(refused(Refusal::ForATestAlone)));
}

fn reads_a_block_played_by_another(
    engine: &mut Engine,
    plays: impl Fn(&mut EvalContext<'_, '_, '_, '_, '_, '_>, &[Expression<'_>]) -> Heard<Dynamic>
    + Send
    + Sync
    + 'static,
) {
    engine
        .register_custom_syntax([AS_PLAYER, "(", AN_EXPRESSION, ")", A_BLOCK], false, plays)
        .expect("the words one who joins is played by are ones a script knows");
}

fn claims_are_heard(engine: &mut Engine, hearing: &Hearing) {
    let [flat, equal, near] = [(); 3].map(|()| hearing.clone());

    engine
        .register_fn(
            "claim",
            move |context: NativeCallContext<'_>, holds: Dynamic| match holds.as_bool() {
                Ok(true) => Ok(()),
                Ok(false) => Err(flat.misses(context.call_position(), Claimed::NotSo)),
                Err(_) => Err(of_another_kind("holds", Takes::Flag)),
            },
        )
        .register_fn(
            "claim_equal",
            move |context: NativeCallContext<'_>, found: Dynamic, wanted: Dynamic| {
                let are_equal = said(&found)
                    .zip(said(&wanted))
                    .is_some_and(|(found, wanted)| are_the_same(&found, &wanted));

                if are_equal {
                    return Ok(());
                }

                let [found, wanted] = equal.both(&found, &wanted);

                Err(equal.misses(context.call_position(), Claimed::Another { found, wanted }))
            },
        )
        .register_fn(
            "claim_near",
            move |context: NativeCallContext<'_>,
                  found: Dynamic,
                  wanted: Dynamic,
                  within: Dynamic| {
                let within = number("within", &within)?;
                let apart = said(&found)
                    .zip(said(&wanted))
                    .and_then(|(found, wanted)| apart(&found, &wanted));

                if apart.is_some_and(|apart| apart <= within) {
                    return Ok(());
                }

                let [found, wanted] = near.both(&found, &wanted);

                Err(near.misses(
                    context.call_position(),
                    Claimed::TooFar {
                        found,
                        wanted,
                        within,
                    },
                ))
            },
        );
}

fn is_waited_for(engine: &mut Engine, hearing: Hearing) {
    engine
        .register_custom_syntax(
            [WAIT_UNTIL, "(", AN_EXPRESSION, ",", AN_EXPRESSION, ")"],
            true,
            move |context, given| {
                let [claim, at_most] = given else {
                    return Err(refused(Refusal::NothingIsPlayed));
                };
                let at_most = number("at_most", &context.eval_expression_tree(at_most)?)?;

                hearing
                    .waits_until(context, claim, at_most)
                    .map(Dynamic::from)
            },
        )
        .expect("the words a wait is written in are ones a script knows");
}

fn time_is_let_pass(engine: &mut Engine, hearing: &Hearing) {
    let [waits, left] = [(); 2].map(|()| hearing.clone());

    engine
        .register_fn("wait", move |seconds: Dynamic| {
            let seconds = number("seconds", &seconds)?;

            waits.heard(|plays| plays.passes(seconds))
        })
        .register_fn("has_left", move || left.heard(|plays| Ok(plays.has_left())));

    is_waited_for(engine, hearing.clone());
}

fn entity(what: &'static str, given: &Dynamic) -> Heard<Entity> {
    match said(given) {
        Some(Said::Entity(entity)) => Ok(entity),
        _ => Err(of_another_kind(what, Takes::Entity)),
    }
}

fn the_screen_is_asked(engine: &mut Engine, hearing: &Hearing) {
    let [clicks, points, turns, drags, writes, strikes] = [(); 6].map(|()| hearing.clone());

    engine
        .register_fn("click", move |of: Dynamic| {
            let of = entity("entity", &of)?;

            clicks.heard(|plays| plays.on_screen(OnScreenAsked::Clicks(of)))
        })
        .register_fn("point", move |across: Dynamic, down: Dynamic| {
            let at = [number("across", &across)?, number("down", &down)?];

            points.heard(|plays| plays.on_screen(OnScreenAsked::Points(at)))
        })
        .register_fn("wheel", move |notches: Dynamic| {
            let notches = number("notches", &notches)?;

            turns.heard(|plays| plays.on_screen(OnScreenAsked::Turns(notches)))
        })
        .register_fn("drag", move |from: Dynamic, to: Dynamic| {
            let asked = OnScreenAsked::Drags {
                from: entity("from", &from)?,
                to: entity("to", &to)?,
            };

            drags.heard(|plays| plays.on_screen(asked))
        })
        .register_fn("write", move |text_typed: Dynamic| {
            let typed = text("text", &text_typed)?;

            writes.heard(|plays| plays.on_screen(OnScreenAsked::Writes(typed)))
        })
        .register_fn("key", move |name: Dynamic| {
            let name = text("name", &name)?;

            strikes.heard(|plays| plays.on_screen(OnScreenAsked::Strikes(name)))
        });
}

const AS_PLAYER: &str = "as_player";
const A_BLOCK: &str = "$block$";

fn joiner(given: &Dynamic) -> Heard<Joiner> {
    given
        .clone()
        .try_cast::<Joiner>()
        .ok_or_else(|| of_another_kind("who", Takes::Anything))
}

impl Hearing {
    fn plays_as(
        &self,
        context: &mut EvalContext<'_, '_, '_, '_, '_, '_>,
        who: Joiner,
        body: &Expression<'_>,
    ) -> Heard<Dynamic> {
        let before = self.heard(|plays| plays.turns_to(Some(who)))?;
        let done = context.eval_expression_tree(body);

        self.heard(|plays| plays.turns_to(before))?;

        done
    }
}

fn others_are_let_in(engine: &mut Engine, hearing: &Hearing) {
    let [plain, over, leaves, turns] = [(); 4].map(|()| hearing.clone());

    engine
        .register_type_with_name::<Joiner>("Joiner")
        .register_fn("joins", move || {
            plain.heard(|plays| plays.joins(None)).map(Dynamic::from)
        })
        .register_fn("joins", move |network: Dynamic| {
            let network = text("network", &network)?;

            over.heard(|plays| plays.joins(Some(&network)))
                .map(Dynamic::from)
        })
        .register_fn("leaves", move |who: Dynamic| {
            let who = joiner(&who)?;

            leaves.heard(|plays| plays.leaves(who))
        });

    reads_a_block_played_by_another(engine, move |context, given| {
        let [who, body] = given else {
            return Err(refused(Refusal::NothingIsPlayed));
        };
        let who = joiner(&context.eval_expression_tree(who)?)?;

        turns.plays_as(context, who, body)
    });
}

fn goes_through(plays: &mut dyn Plays, tape: &str) -> std::result::Result<f64, Refusal> {
    let began = plays.seconds();
    let lasts = plays.begins_tape(tape)?;

    if lasts > 0.0 {
        plays.passes(lasts)?;
    }

    Ok(plays.seconds() - began)
}

fn actions_are_asked_for(engine: &mut Engine, hearing: &Hearing) {
    let [presses, releases, taps, leans, pushes, begins, plays] = [(); 7].map(|()| hearing.clone());

    engine
        .register_fn("press", move |action: Dynamic| {
            presses.holds(&action, Asks::Pressed)
        })
        .register_fn("release", move |action: Dynamic| {
            releases.holds(&action, Asks::LetGo)
        })
        .register_fn("tap", move |action: Dynamic| {
            taps.holds(&action, Asks::Pressed)?;
            taps.heard(|plays| plays.passes(SECONDS_OF_A_TAP))?;
            taps.holds(&action, Asks::LetGo)
        })
        .register_fn(
            "stick",
            move |action: Dynamic, across: Dynamic, forward: Dynamic| {
                let by = [number("across", &across)?, number("forward", &forward)?];

                leans.holds(&action, Asks::Leant(by.map(|by| by as f32)))
            },
        )
        .register_fn(
            "push",
            move |action: Dynamic, across: Dynamic, down: Dynamic| {
                let by = [number("across", &across)?, number("down", &down)?];

                pushes.holds(&action, Asks::Pushed(by.map(|by| by as f32)))
            },
        )
        .register_fn("plays", move |tape: Dynamic| {
            let tape = text("tape", &tape)?;

            plays.heard(|plays| goes_through(plays, &tape))
        })
        .register_fn("begin_tape", move |tape: Dynamic| {
            let tape = text("tape", &tape)?;

            begins.heard(|plays| plays.begins_tape(&tape))
        });
}

fn the_case_is_said_to_be_so(engine: &mut Engine, hearing: &Hearing) {
    let [passes, lasts, chances] = [(); 3].map(|()| hearing.clone());

    engine
        .register_fn("pass_over", move |why: Dynamic| -> Heard<()> {
            let why = text("why", &why)?;

            Err(passes.passes_over(why))
        })
        .register_fn("may_last", move |seconds: Dynamic| {
            let seconds = number("seconds", &seconds)?;

            lasts.heard(|plays| plays.may_last(seconds))
        })
        .register_fn("begin_chance", move |with: Dynamic| {
            let with = number("number", &with)?;

            chances.heard(|plays| {
                plays.begins_chance(with.to_bits());

                Ok(())
            })
        });
}

pub fn is_heard_by(engine: &mut Engine, host: &Shared, playing: &Played) {
    let hearing = Hearing {
        host: host.clone(),
        playing: playing.clone(),
    };

    claims_are_heard(engine, &hearing);
    time_is_let_pass(engine, &hearing);
    actions_are_asked_for(engine, &hearing);
    the_screen_is_asked(engine, &hearing);
    others_are_let_in(engine, &hearing);
    the_case_is_said_to_be_so(engine, &hearing);
}
