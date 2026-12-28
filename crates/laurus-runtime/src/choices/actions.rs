use std::{borrow::Cow, collections::BTreeSet, mem, time::Duration};

use bevy_ecs::{entity::Entity, resource::Resource, world::World};
use laurus_input::{Binding, Controls, Picking, Source};
use laurus_interface::Speech;
use laurus_platform::Event;
use laurus_scene::{Id, Known};
use laurus_script::{
    Call, Gives, Refusal, Refuses, Said, Takes, Telling, Told, Verb, running_file,
};

use super::{BoundAnew, answers_a_press, nearest, settings::AsSet};
use crate::{
    game::Bound,
    interface::{
        Gesture, Gestures, Pointing, called, is_of_a_press,
        menu::{
            CROUCHES, LISTENS_FOR, UNBOUND, are_heard_together, may_be_pressed_once,
            title_of_a_context,
        },
    },
    person::ON_FOOT,
    settings::{CROUCH, MOTION_AIM, gives_up, how_motion_acts, title_in},
    sketches::MAKING,
    talkover::TALKING,
    walk::AIM,
};

const HOLD: &str = "hold";
const ONCE: &str = "once";
const TAKE: &str = "take";
const SHARE: &str = "share";
const LEAVE: &str = "leave";
const BOUND: &str = "bound";
const CLASHES: &str = "binding clashes";
const GIVEN_UP: &str = "binding given up";

const ACTION: Gives = Gives::Table(&[
    ("id", Gives::Text),
    ("context", Gives::Text),
    ("context_title", Gives::Text),
    ("title", Gives::Text),
    ("keyboard", Gives::Text),
    ("pad", Gives::Text),
    ("held", Gives::OrNothing(&Gives::Text)),
    ("clashes", Gives::List(&Gives::Text)),
    ("is_listening", Gives::Flag),
]);

#[derive(Clone, Debug)]
struct Waits {
    by: Entity,
    file: String,
    binding: Binding,
}

#[derive(Clone, Debug)]
struct Listener {
    waits: Waits,
    picking: Picking,
    left: Duration,
}

#[derive(Clone, Debug)]
struct Clash {
    waits: Waits,
    source: Source,
}

#[derive(Clone, Debug, Default, Resource)]
pub struct Listens {
    listener: Option<Listener>,
    clash: Option<Clash>,
}

#[derive(Clone, Debug)]
pub(crate) struct KeptListening {
    by: Id,
    listens: Listens,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ends {
    Picks(Source),
    GivesUp,
}

impl Listens {
    fn waits(&self) -> Option<&Waits> {
        self.listener
            .as_ref()
            .map(|listener| &listener.waits)
            .or_else(|| self.clash.as_ref().map(|clash| &clash.waits))
    }

    fn waits_mut(&mut self) -> Option<&mut Waits> {
        match &mut self.listener {
            Some(listener) => Some(&mut listener.waits),
            None => self.clash.as_mut().map(|clash| &mut clash.waits),
        }
    }
}

fn is_listened_for(world: &World) -> bool {
    world.resource::<Listens>().listener.is_some()
}

fn id_of(binding: &Binding) -> String {
    let mut id = format!("{}/{}", binding.context, binding.action);

    if !binding.side.is_empty() {
        id.push('/');
        id.push_str(binding.side);
    }

    id
}

fn is_of_a_pad(source: Source) -> bool {
    source.parts().any(|part| {
        matches!(
            part,
            Source::Pad(_) | Source::Stick { .. } | Source::Trigger(_)
        )
    })
}

fn all_bindings(world: &World) -> Vec<Binding> {
    let controls = &world.resource::<Bound>().0;
    let is_being_made = controls.is_in(MAKING);
    let mut bindings = controls.bindings();

    bindings.retain(|binding| {
        binding.context != TALKING && (is_being_made || binding.context != MAKING)
    });

    bindings
}

fn listed(world: &World) -> Vec<Binding> {
    let aim = world.resource::<AsSet>().value_of(MOTION_AIM);
    let heeds_what_is_held =
        how_motion_acts(aim.unwrap_or(MOTION_AIM.default)).heeds_what_is_held();
    let mut bindings = all_bindings(world);

    bindings.retain(|binding| heeds_what_is_held || binding.action != AIM);

    bindings
}

fn found(world: &World, id: &str) -> Result<Binding, Refusal> {
    let bindings = listed(world);

    bindings
        .iter()
        .find(|binding| id_of(binding) == id)
        .cloned()
        .ok_or_else(|| Refusal::NoSuchBinding {
            id: id.to_owned(),
            nearest: nearest(id, bindings.iter().map(id_of)),
        })
}

fn others_of(binding: &Binding, source: Source, all: &[Binding]) -> Vec<Binding> {
    binding
        .is_shared_with(source, all, are_heard_together)
        .cloned()
        .collect()
}

enum Holding {
    Crouch,
    Binding,
}

fn holding_of(binding: &Binding) -> Option<Holding> {
    if (binding.context, binding.action.as_ref()) == (ON_FOOT, CROUCHES) {
        Some(Holding::Crouch)
    } else if may_be_pressed_once(binding) {
        Some(Holding::Binding)
    } else {
        None
    }
}

fn how_it_is_held(world: &World, binding: &Binding) -> Said {
    let stays = match holding_of(binding) {
        Some(Holding::Crouch) => world.resource::<AsSet>().value_of(CROUCH) == Some(1.0),
        Some(Holding::Binding) => binding.stays,
        None => return Said::Nothing,
    };

    Said::Text(if stays { ONCE } else { HOLD }.to_owned())
}

fn described(world: &World, binding: &Binding, all: &[Binding]) -> Said {
    let speech = world.resource::<Speech>();
    let caps = &world.resource::<Pointing>().caps;
    let listens = world.resource::<Listens>();

    let said = |of_a_pad: bool| {
        let names: Vec<String> = binding
            .sources
            .iter()
            .filter(|source| is_of_a_pad(**source) == of_a_pad)
            .map(|source| called(speech, caps, *source))
            .collect();

        Said::Text(if names.is_empty() {
            UNBOUND.said_by(speech)
        } else {
            names.join(",  ")
        })
    };
    let clashes: BTreeSet<String> = binding
        .sources
        .iter()
        .flat_map(|source| others_of(binding, *source, all))
        .map(|other| id_of(&other))
        .collect();
    let is_listening = listens
        .listener
        .as_ref()
        .is_some_and(|listener| listener.waits.binding.is_of_the_same(binding));

    Said::Table(
        [
            ("id", Said::Text(id_of(binding))),
            ("context", Said::Text(binding.context.to_owned())),
            (
                "context_title",
                Said::Text(title_of_a_context(binding.context, speech)),
            ),
            ("title", Said::Text(title_in(speech, binding))),
            ("keyboard", said(false)),
            ("pad", said(true)),
            ("held", how_it_is_held(world, binding)),
            (
                "clashes",
                Said::List(clashes.into_iter().map(Said::Text).collect()),
            ),
            ("is_listening", Said::Flag(is_listening)),
        ]
        .into_iter()
        .map(|(name, said)| (name.to_owned(), said))
        .collect(),
    )
}

fn tells(world: &mut World, to: Entity, what: &str, with_it: Vec<(&str, Said)>) {
    world.resource_mut::<Told>().0.push(Telling {
        to,
        what: what.to_owned(),
        with_it: Said::Table(
            with_it
                .into_iter()
                .map(|(name, said)| (name.to_owned(), said))
                .collect(),
        ),
    });
}

fn about(binding: &Binding) -> (&'static str, Said) {
    ("id", Said::Text(id_of(binding)))
}

pub fn gives_up_listening(world: &mut World) {
    let listens = mem::take(&mut *world.resource_mut::<Listens>());
    let waited = listens
        .listener
        .map(|listener| listener.waits)
        .into_iter()
        .chain(listens.clash.map(|clash| clash.waits));

    for waits in waited {
        tells(world, waits.by, GIVEN_UP, vec![about(&waits.binding)]);
    }
}

pub(super) fn listening_passes(world: &mut World, passed: Duration) {
    let listens = world.resource::<Listens>();
    let is_gone = |waits: &Waits| running_file(world, waits.by) != Some(waits.file.as_str());

    let has_lost_its_script = listens.waits().is_some_and(is_gone);

    if has_lost_its_script {
        *world.resource_mut::<Listens>() = Listens::default();

        return;
    }

    let mut listens = world.resource_mut::<Listens>();

    let Some(listener) = &mut listens.listener else {
        return;
    };

    listener.left = listener.left.saturating_sub(passed);

    if listener.left.is_zero() {
        gives_up_listening(world);
    }
}

fn is_of_a_hand(event: &Event) -> bool {
    matches!(
        event,
        Event::Key { .. }
            | Event::KeyRepeated { .. }
            | Event::Typed { .. }
            | Event::Written { .. }
            | Event::Composing { .. }
            | Event::TakenBack { .. }
            | Event::PointerButton { .. }
            | Event::Scrolled(_)
            | Event::PadButton { .. }
            | Event::PadStick { .. }
            | Event::PadTrigger { .. }
            | Event::PenMoved { .. }
            | Event::PenButton { .. }
            | Event::TabletButton { .. }
    )
}

fn replaced(sources: &[Source], source: Source) -> Vec<Source> {
    let of_a_pad = is_of_a_pad(source);
    let at = sources
        .iter()
        .position(|one| is_of_a_pad(*one) == of_a_pad)
        .unwrap_or(sources.len());
    let mut left: Vec<Source> = sources
        .iter()
        .copied()
        .filter(|one| is_of_a_pad(*one) != of_a_pad && *one != source)
        .collect();

    left.insert(at.min(left.len()), source);

    left
}

fn binds(world: &mut World, binding: &Binding, sources: Option<&[Source]>) {
    let controls: &mut Controls = &mut world.resource_mut::<Bound>().0;

    controls.rebind(binding, sources);

    if sources.is_none() {
        controls.is_pressed_once_as_every_game_says(binding);
    }

    world.resource_mut::<BoundAnew>().0 = true;
}

fn picks(world: &mut World, waits: Waits, source: Source) {
    let all = listed(world);
    let Some(binding) = all
        .iter()
        .find(|one| one.is_of_the_same(&waits.binding))
        .cloned()
    else {
        tells(world, waits.by, GIVEN_UP, vec![about(&waits.binding)]);

        return;
    };

    let others = if binding.sources.contains(&source) {
        Vec::new()
    } else {
        others_of(&binding, source, &all)
    };

    if others.is_empty() {
        binds(world, &binding, Some(&replaced(&binding.sources, source)));
        tells(world, waits.by, BOUND, vec![about(&binding)]);

        return;
    }

    let speech = world.resource::<Speech>();
    let name = called(speech, &world.resource::<Pointing>().caps, source);
    let with_it = vec![
        about(&binding),
        ("source", Said::Text(name)),
        (
            "others",
            Said::List(others.iter().map(|one| Said::Text(id_of(one))).collect()),
        ),
    ];

    tells(world, waits.by, CLASHES, with_it);
    world.resource_mut::<Listens>().clash = Some(Clash {
        waits: Waits { binding, ..waits },
        source,
    });
}

pub(crate) fn ends_a_listening(world: &mut World, ends: Ends) -> bool {
    if !is_listened_for(world) {
        return false;
    }

    let gesture = match ends {
        Ends::GivesUp => {
            gives_up_listening(world);

            Gesture::GivesUpBinding
        }

        Ends::Picks(source) => {
            if let Some(listener) = world.resource_mut::<Listens>().listener.take() {
                picks(world, listener.waits, source);
            }

            Gesture::Binds(source)
        }
    };

    world.get_resource_or_init::<Gestures>().notes(gesture);

    true
}

pub(crate) fn listening_kept(world: &World) -> Option<KeptListening> {
    let listens = world.resource::<Listens>();
    let by = world.get::<Id>(listens.waits()?.by)?.clone();

    Some(KeptListening {
        by,
        listens: listens.clone(),
    })
}

pub(crate) fn listens_again(world: &mut World, kept: &KeptListening) {
    let Some(by) = world.resource::<Known>().entity(&kept.by) else {
        return;
    };
    let mut listens = kept.listens.clone();

    if let Some(waits) = listens.waits_mut() {
        waits.by = by;
    }

    world.insert_resource(listens);
}

pub fn listens_on<'a>(world: &mut World, events: &'a [Event]) -> Cow<'a, [Event]> {
    if !is_listened_for(world) {
        return Cow::Borrowed(events);
    }

    let mut passed_on = Vec::new();
    let mut events = events.iter();

    for event in events.by_ref() {
        if matches!(event, Event::Focused(false)) || gives_up(event) {
            ends_a_listening(world, Ends::GivesUp);

            if matches!(event, Event::Focused(false)) {
                passed_on.push(event.clone());
            }

            break;
        }

        let mut listens = world.resource_mut::<Listens>();

        let picked = listens
            .listener
            .as_mut()
            .and_then(|listener| listener.picking.hears(event));

        if !is_of_a_hand(event) {
            passed_on.push(event.clone());
        }

        if is_of_a_press(event) {
            world.resource_mut::<Pointing>().has_pressed = true;
        }

        if let Some(source) = picked {
            ends_a_listening(world, Ends::Picks(source));

            break;
        }
    }

    passed_on.extend(events.cloned());

    Cow::Owned(passed_on)
}

fn actions(world: &mut World, _: &Call<'_>) -> Result<Said, Refusal> {
    let all = listed(world);

    Ok(Said::List(
        all.iter()
            .map(|binding| described(world, binding, &all))
            .collect(),
    ))
}

fn bind(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    answers_a_press(world)?;

    let binding = found(world, call.text(0)?)?;
    let file = running_file(world, call.me)
        .ok_or(Refusal::Gone)?
        .to_owned();

    gives_up_listening(world);
    world.resource_mut::<Bound>().0.let_go();
    world.resource_mut::<Listens>().listener = Some(Listener {
        waits: Waits {
            by: call.me,
            file,
            binding,
        },
        picking: Picking::default(),
        left: LISTENS_FOR,
    });

    Ok(Said::Nothing)
}

fn give_up_binding(world: &mut World, _: &Call<'_>) -> Result<Said, Refusal> {
    gives_up_listening(world);

    Ok(Said::Nothing)
}

fn settle_clash(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    answers_a_press(world)?;

    let how = call.text(0)?;

    if ![TAKE, SHARE, LEAVE].contains(&how) {
        return Err(Refusal::NoSuchSettling {
            how: how.to_owned(),
        });
    }

    let Clash { waits, source } = world
        .resource_mut::<Listens>()
        .clash
        .take()
        .ok_or(Refusal::NothingToSettle)?;

    if how == LEAVE {
        tells(world, waits.by, GIVEN_UP, vec![about(&waits.binding)]);

        return Ok(Said::Nothing);
    }

    let all = listed(world);
    let binding = found(world, &id_of(&waits.binding))?;

    if how == TAKE {
        for other in others_of(&binding, source, &all) {
            let left: Vec<Source> = other
                .sources
                .iter()
                .copied()
                .filter(|one| *one != source)
                .collect();

            binds(world, &other, Some(&left));
        }
    }

    binds(world, &binding, Some(&replaced(&binding.sources, source)));
    tells(world, waits.by, BOUND, vec![about(&binding)]);

    Ok(Said::Nothing)
}

fn hold_action(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    answers_a_press(world)?;

    let binding = found(world, call.text(0)?)?;
    let how = call.text(1)?;
    let stays = match how {
        HOLD => false,
        ONCE => true,

        _ => {
            return Err(Refusal::NoSuchHolding {
                how: how.to_owned(),
            });
        }
    };

    match holding_of(&binding) {
        Some(Holding::Crouch) => {
            world
                .resource_mut::<AsSet>()
                .set(CROUCH, f32::from(u8::from(stays)));
        }

        Some(Holding::Binding) => {
            world
                .resource_mut::<Bound>()
                .0
                .is_pressed_once(&binding, stays);
            world.resource_mut::<BoundAnew>().0 = true;
        }

        None => {
            return Err(Refusal::CannotBePressedOnce {
                id: id_of(&binding),
            });
        }
    }

    Ok(Said::Nothing)
}

fn restore_action(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    answers_a_press(world)?;

    let binding = found(world, call.text(0)?)?;

    binds(world, &binding, None);

    Ok(Said::Nothing)
}

fn restore_actions(world: &mut World, _: &Call<'_>) -> Result<Said, Refusal> {
    answers_a_press(world)?;

    for binding in all_bindings(world) {
        binds(world, &binding, None);
    }

    Ok(Said::Nothing)
}

pub const VERBS: &[Verb] = &[
    Verb {
        name: "actions",
        takes: &[],
        gives: Gives::List(&ACTION),
        refuses: &[],
        says: "Every action that can be bound, context by context: its id, context and title, what it is bound to on the keyboard and on the pad as the engine's settings show it, hold or once where that is a choice, the ids it clashes with, and whether it is listened for.",
        example: "for one in actions() {\n    print(`${one.context_title} ${one.title}: ${one.keyboard}, ${one.pad}`);\n}",
        does: actions,
    },
    Verb {
        name: "bind",
        takes: &[("id", Takes::Text)],
        gives: Gives::Nothing,
        refuses: &[
            Refuses::NothingWasPressed,
            Refuses::NoSuchBinding,
            Refuses::Gone,
        ],
        says: "Listens for the next press and binds the action to it in place of what it has of that kind, keyboard and pointer or pad; only in answer to a press. Told how it ends: \"bound\", \"binding clashes\" (with source and others) or \"binding given up\", which Escape, F10, Guide, ten seconds or give_up_binding() do.",
        example: "if pressed(\"rebind\") {\n    bind(actions()[0].id);\n}",
        does: bind,
    },
    Verb {
        name: "give_up_binding",
        takes: &[],
        gives: Gives::Nothing,
        refuses: &[],
        says: "Stops listening for a press, or drops a clash that waits to be settled.",
        example: "give_up_binding();",
        does: give_up_binding,
    },
    Verb {
        name: "settle_clash",
        takes: &[("how", Takes::Text)],
        gives: Gives::Nothing,
        refuses: &[
            Refuses::NothingWasPressed,
            Refuses::NoSuchSettling,
            Refuses::NothingToSettle,
            Refuses::NoSuchBinding,
        ],
        says: "Ends a clash: take binds it here and nowhere else, share binds it beside the others, leave binds nothing; only in answer to a press.",
        example: "if pressed(\"take\") {\n    settle_clash(\"take\");\n}",
        does: settle_clash,
    },
    Verb {
        name: "hold_action",
        takes: &[("id", Takes::Text), ("how", Takes::Text)],
        gives: Gives::Nothing,
        refuses: &[
            Refuses::NothingWasPressed,
            Refuses::NoSuchBinding,
            Refuses::NoSuchHolding,
            Refuses::CannotBePressedOnce,
        ],
        says: "Sets whether an action is held or pressed once (\"hold\" or \"once\") where that is a choice; only in answer to a press.",
        example: "if pressed(\"hold\") {\n    hold_action(actions()[0].id, \"once\");\n}",
        does: hold_action,
    },
    Verb {
        name: "restore_action",
        takes: &[("id", Takes::Text)],
        gives: Gives::Nothing,
        refuses: &[Refuses::NothingWasPressed, Refuses::NoSuchBinding],
        says: "Puts an action back to what the game binds it to; only in answer to a press.",
        example: "if pressed(\"restore\") {\n    restore_action(actions()[0].id);\n}",
        does: restore_action,
    },
    Verb {
        name: "restore_actions",
        takes: &[],
        gives: Gives::Nothing,
        refuses: &[Refuses::NothingWasPressed],
        says: "Puts every action back to what the game binds it to; only in answer to a press.",
        example: "if pressed(\"restore\") {\n    restore_actions();\n}",
        does: restore_actions,
    },
];
