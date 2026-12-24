use std::collections::{BTreeMap, BTreeSet};

use toml::{Table, Value};

use crate::{
    Binding, Word,
    binding::{shared, used_twice},
    controls::{Context, Controls, HELD, Reads},
    error::{Error, Result},
    input::is_a_word,
    source::Source,
    written::list,
};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Making {
    declared: BTreeMap<&'static str, Context>,
    adds_to: &'static str,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Made {
    pub context: &'static str,
    pub action: Word,
    pub reads: Reads,
    pub is_said: bool,
    pub is_its_own: bool,
    pub conflicts: BTreeSet<Source>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MadeOf {
    pub actions: Vec<Made>,
    pub bound_to_nothing: Vec<(String, String)>,
}

impl Made {
    pub fn bindings(&self) -> Vec<Binding> {
        let one = |side, sources: &[Source]| Binding {
            context: self.context,
            action: self.action.clone(),
            side,
            sources: sources.to_vec(),
            stays: false,
            conflicts: shared(sources, |source| self.conflicts.contains(&source)),
        };

        self.reads
            .sides()
            .into_iter()
            .map(|(side, sources)| one(side, sources))
            .collect()
    }
}

impl Reads {
    #[must_use]
    pub fn with_side(&self, side: &str, sources: &[Source]) -> Self {
        let held = |name: &str, held: &Vec<Source>| {
            if name == side {
                sources.to_vec()
            } else {
                held.clone()
            }
        };

        match self {
            Self::Button(all) => Self::Button(held("", all)),

            Self::Between { less, more } => Self::Between {
                less: held("less", less),
                more: held("more", more),
            },

            Self::Way {
                left,
                right,
                back,
                forward,
            } => Self::Way {
                left: held("left", left),
                right: held("right", right),
                back: held("back", back),
                forward: held("forward", forward),
            },

            Self::Wheel { times, less, more } => Self::Wheel {
                times: *times,
                less: held("less", less),
                more: held("more", more),
            },

            Self::Turn {
                times,
                acts,
                held: all,
            } => Self::Turn {
                times: *times,
                acts: *acts,
                held: held(HELD, all),
            },

            Self::Push { .. } => self.clone(),
        }
    }

    fn said_beside(&self, engine: &Self) -> Option<Value> {
        if self == engine {
            return None;
        }

        match self {
            Self::Between { .. } | Self::Way { .. } => Some(Value::Table(
                self.sides()
                    .into_iter()
                    .zip(engine.sides())
                    .filter(|((_, sources), (_, unsaid))| sources != unsaid)
                    .map(|((side, sources), _)| (side.to_owned(), list(sources)))
                    .collect(),
            )),

            _ => Some(self.as_said()),
        }
    }
}

impl Making {
    pub fn of(controls: &Controls, adds_to: &'static str) -> Self {
        Self {
            declared: controls.defaults.clone(),
            adds_to,
        }
    }

    pub(crate) fn read(
        &self,
        context: &str,
        action: &str,
        written: &Value,
    ) -> Result<(&'static str, Reads)> {
        let nothing = || Error::NothingToBind {
            context: context.to_owned(),
            action: action.to_owned(),
        };
        let (name, declared) = self.declared.get_key_value(context).ok_or_else(nothing)?;

        let made = match declared.reads(action) {
            Some(reads) => Some(reads.clone()),
            None if *name == self.adds_to && is_a_word(action) => Reads::of_the_kind_of(written),
            None => None,
        };
        let made = made.ok_or_else(nothing)?;
        let reads = made.read(&made, written)?.ok_or_else(nothing)?;

        Ok((*name, reads))
    }

    pub fn made_of(&self, bindings: &Table) -> MadeOf {
        let mut made = MadeOf::default();
        let mut contexts = self.declared.clone();

        for (context, written) in bindings {
            let Some(actions) = written.as_table() else {
                made.bound_to_nothing.push((context.clone(), String::new()));

                continue;
            };

            for (action, written) in actions {
                match self.read(context, action, written) {
                    Ok((name, reads)) => {
                        contexts
                            .entry(name)
                            .or_default()
                            .actions
                            .insert(action.clone().into(), reads);
                    }

                    Err(_) => made
                        .bound_to_nothing
                        .push((context.clone(), action.clone())),
                }
            }
        }

        for (context, asked) in contexts {
            let conflicts = used_twice(&asked);

            for (action, reads) in asked.actions {
                let engine = self.declared[context].reads(&action);

                made.actions.push(Made {
                    context,
                    is_said: engine != Some(&reads),
                    is_its_own: engine.is_none(),
                    conflicts: conflicts.clone(),
                    action,
                    reads,
                });
            }
        }

        made
    }

    pub const fn adds_to(&self) -> &'static str {
        self.adds_to
    }

    pub fn may_add(&self, bindings: &Table, action: &str) -> bool {
        let is_said = bindings
            .get(self.adds_to)
            .and_then(Value::as_table)
            .is_some_and(|actions| actions.contains_key(action));
        let is_the_engines = self
            .declared
            .get(self.adds_to)
            .is_some_and(|context| context.reads(action).is_some());

        is_a_word(action) && !is_said && !is_the_engines
    }

    pub fn adds(&self, bindings: &mut Table, action: &str, reads: &Reads) {
        self.says(bindings, self.adds_to, action, reads);
    }

    pub fn says(&self, bindings: &mut Table, context: &str, action: &str, reads: &Reads) {
        let engine = self
            .declared
            .get(context)
            .and_then(|declared| declared.reads(action));

        let said = match engine {
            Some(engine) => reads.said_beside(engine),
            None => Some(reads.as_said()),
        };

        let Some(said) = said else {
            Self::leaves(bindings, context, action);

            return;
        };

        if let Some(actions) = bindings
            .entry(context)
            .or_insert_with(|| Value::Table(Table::new()))
            .as_table_mut()
        {
            actions.insert(action.to_owned(), said);
        }
    }

    pub fn leaves(bindings: &mut Table, context: &str, action: &str) {
        let is_empty = match bindings.get_mut(context).and_then(Value::as_table_mut) {
            Some(actions) => {
                actions.remove(action);
                actions.is_empty()
            }

            None => true,
        };

        if is_empty {
            bindings.remove(context);
        }
    }
}

#[cfg(test)]
mod tests {
    use laurus_platform::{Button, Key};
    use toml::Table;

    use super::{Made, Making};
    use crate::{Context, Controls, Reads, Source};

    fn controls() -> Controls {
        let mut controls = Controls::default();

        controls
            .declare(
                "on-foot",
                Context::default()
                    .with("leap", Reads::button([Key::Space]))
                    .with("look", Reads::Push { times: 1.0 })
                    .with(
                        "walk",
                        Reads::way([Key::KeyA], [Key::KeyD], [Key::KeyS], [Key::KeyW]),
                    ),
            )
            .declare("scripted", Context::default());

        controls
    }

    fn made<'a>(all: &'a [Made], action: &str) -> &'a Made {
        all.iter()
            .find(|made| made.action.as_ref() == action)
            .expect("an action")
    }

    #[test]
    fn what_a_game_binds_is_shown_beside_the_engines_own_and_written_only_where_it_differs() {
        let making = Making::of(&controls(), "scripted");
        let mut bindings: Table = "[on-foot]\nleap = [\"KeyJ\", \"KeyA\"]\n\
             [scripted]\nlift = { less = [\"KeyQ\"], more = [\"KeyE\"] }\nturns = { wheel = 2.0 }\n"
            .parse()
            .expect("a table");

        let shown = making.made_of(&bindings).actions;
        let leap = made(&shown, "leap");
        let lift = made(&shown, "lift");

        assert!(leap.is_said && !leap.is_its_own);
        assert_eq!(leap.bindings()[0].conflicts, [Source::Key(Key::KeyA)]);
        assert!(!made(&shown, "walk").is_said);
        assert!(lift.is_said && lift.is_its_own);
        assert_eq!(lift.bindings().len(), 2);
        assert_eq!(made(&shown, "turns").reads, Reads::wheel(2.0));

        let walk = made(&shown, "walk")
            .reads
            .with_side("left", &[Button::Left.into()]);

        making.says(&mut bindings, "on-foot", "walk", &walk);
        making.says(
            &mut bindings,
            "on-foot",
            "leap",
            &Reads::button([Key::Space]),
        );
        making.adds(&mut bindings, "opens", &Reads::button([Key::KeyO]));
        Making::leaves(&mut bindings, "scripted", "turns");

        let expected: Table = "[on-foot]\nwalk = { left = [\"MouseLeft\"] }\n\
             [scripted]\nlift = { less = [\"KeyQ\"], more = [\"KeyE\"] }\nopens = [\"KeyO\"]\n"
            .parse()
            .expect("a table");

        assert_eq!(bindings, expected);
        assert_eq!(made(&making.made_of(&bindings).actions, "walk").reads, walk);
        assert!(
            controls()
                .bind_as_the_game_is_made(&bindings, "scripted")
                .is_ok()
        );

        making.says(
            &mut bindings,
            "on-foot",
            "walk",
            &Reads::way([Key::KeyA], [Key::KeyD], [Key::KeyS], [Key::KeyW]),
        );

        assert!(!bindings.contains_key("on-foot"));
    }

    #[test]
    fn what_is_bound_to_nothing_is_told_and_can_be_taken_away() {
        let making = Making::of(&controls(), "scripted");
        let mut bindings: Table = "driving = 3\n[flying]\nup = [\"KeyE\"]\n\
             [on-foot]\nleap = [\"Nowhere\"]\nsings = [\"KeyS\"]\n[scripted]\nodd = 4\nlift = [\"KeyQ\"]\n"
            .parse()
            .expect("a table");

        let nothing = making.made_of(&bindings).bound_to_nothing;
        let said: Vec<(&str, &str)> = nothing
            .iter()
            .map(|(context, action)| (context.as_str(), action.as_str()))
            .collect();

        assert_eq!(
            said,
            [
                ("driving", ""),
                ("flying", "up"),
                ("on-foot", "leap"),
                ("on-foot", "sings"),
                ("scripted", "odd"),
            ]
        );
        assert!(
            controls()
                .bind_as_the_game_is_made(&bindings, "scripted")
                .is_err()
        );

        for (context, action) in &nothing {
            Making::leaves(&mut bindings, context, action);
        }

        assert_eq!(making.made_of(&bindings).bound_to_nothing, []);
        assert_eq!(bindings.len(), 1);
        assert!(
            controls()
                .bind_as_the_game_is_made(&bindings, "scripted")
                .is_ok()
        );
    }

    #[test]
    fn an_action_is_added_under_a_word_nothing_else_has() {
        let making = Making::of(&controls(), "scripted");
        let bindings: Table = "[scripted]\nlift = [\"KeyQ\"]\n".parse().expect("a table");

        assert!(making.may_add(&bindings, "opens-a-door"));
        assert!(
            ["", "Opens", "two words", "lift"]
                .iter()
                .all(|word| !making.may_add(&bindings, word))
        );
    }
}
