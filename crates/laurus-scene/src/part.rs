use bevy_ecs::component::{Component, Mutable};
use toml::Table;

use crate::{
    showing::Group,
    spelt::Spelling,
    value::{Field, Refused, Step, Value},
};

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum Wrong {
    #[error("there is no {field} in it")]
    NoSuchField { field: String },
    #[error("its {field} is no number there is")]
    NotFinite { field: String },
    #[error("its {field} {refused}")]
    Field {
        field: &'static str,
        refused: Refused,
    },
}

pub trait Part: Component<Mutability = Mutable> + Clone + Default + PartialEq {
    const NAME: &'static str;
    const SAYS: &'static str;
    const FIELDS: &'static [Field];
    const LOOKS: &'static [&'static str] = &[];
    const SHOWN: &'static [Group] = &[];
    const STEPS: &'static [Step];

    fn get(&self, field: &str) -> Option<Value>;
    fn set(&mut self, field: &str, value: &Value) -> Result<(), Wrong>;

    fn read(table: &Table) -> Result<Self, Wrong> {
        let mut part = Self::default();

        for (name, written) in table {
            let value = Value::read(written).ok_or_else(|| {
                Self::FIELDS
                    .iter()
                    .find(|field| field.name == name)
                    .map_or_else(
                        || Wrong::NoSuchField {
                            field: name.clone(),
                        },
                        |field| Wrong::Field {
                            field: field.name,
                            refused: Refused::OfAnotherKind,
                        },
                    )
            })?;

            part.set(name, &value)?;
        }

        Ok(part)
    }

    fn written(&self) -> Table {
        let unsaid = Self::default();

        Self::FIELDS
            .iter()
            .filter(|field| self.get(field.name) != unsaid.get(field.name))
            .filter_map(|field| {
                let written = self.get(field.name)?.written()?;

                Some((field.name.to_owned(), written))
            })
            .collect()
    }
}

pub trait Look: Part {
    #[must_use]
    fn worn_over(&self, spelt: Spelling<'_>, styles: &[(&Self, Spelling<'_>)]) -> Self;
}

pub fn refusal(fields: &'static [Field], field: &str, value: &Value) -> Result<(), Wrong> {
    let field = fields
        .iter()
        .find(|known| known.name == field)
        .ok_or_else(|| Wrong::NoSuchField {
            field: field.to_owned(),
        })?;

    field.refuses(value).map_or(Ok(()), |refused| {
        Err(Wrong::Field {
            field: field.name,
            refused,
        })
    })
}

#[macro_export]
macro_rules! part {
    (
        $name:literal => $part:ident says $says:literal {
            $($field:ident: $held:ty = $unsaid:expr, $kind:expr, $field_says:literal;)*
        }
        $(, looks: [$($look:ident),* $(,)?])?
        $(, shown: {$(
            $title:literal $($folded:ident)? [$(
                $of:ident $(as $label:literal)? $(in $low:literal .. $high:literal)?
            ),* $(,)?]
        )*})?
        $(, steps: $steps:expr)?
    ) => {
        #[derive(Clone, Debug, PartialEq)]
        pub struct $part {
            $(pub $field: $held,)*
        }

        impl Default for $part {
            fn default() -> Self {
                Self {
                    $($field: $unsaid,)*
                }
            }
        }

        impl $crate::ecs::component::Component for $part {
            const STORAGE_TYPE: $crate::ecs::component::StorageType =
                $crate::ecs::component::StorageType::Table;
            const HAS_SUMMARY_TICK: bool = true;

            type Mutability = $crate::ecs::component::Mutable;
        }

        impl $crate::Part for $part {
            const NAME: &'static str = $name;
            const SAYS: &'static str = $says;
            const FIELDS: &'static [$crate::Field] = &[
                $($crate::Field {
                    name: stringify!($field),
                    kind: $kind,
                    says: $field_says,
                    may_be_nothing: <$held as $crate::Holds>::MAY_BE_NOTHING,
                },)*
            ];
            $(const LOOKS: &'static [&'static str] = &[$(stringify!($look),)*];)?
            $(const SHOWN: &'static [$crate::Group] = {
                const _: fn(&$part) = |part| {
                    $($(let _ = &part.$of;)*)*
                };

                &[$($crate::Group {
                    title: $title,
                    is_folded: !<[&str]>::is_empty(&[$(stringify!($folded))?]),
                    fields: &[$($crate::Shown {
                        field: stringify!($of),
                        label: {
                            let _label: Option<&'static str> = None;
                            $(let _label: Option<&'static str> = Some($label);)?

                            _label
                        },
                        usual: {
                            let _usual: Option<[f64; 2]> = None;
                            $(let _usual: Option<[f64; 2]> = Some([$low, $high]);)?

                            _usual
                        },
                    },)*],
                },)*]
            };)?
            const STEPS: &'static [$crate::Step] = {
                let _steps: &'static [$crate::Step] = &[];
                $(let _steps: &'static [$crate::Step] = $steps;)?

                _steps
            };

            fn get(&self, field: &str) -> Option<$crate::Value> {
                match field {
                    $(stringify!($field) => Some($crate::Holds::shown(&self.$field)),)*
                    _ => None,
                }
            }

            fn set(
                &mut self,
                field: &str,
                value: &$crate::Value,
            ) -> ::std::result::Result<(), $crate::Wrong> {
                $crate::refusal(Self::FIELDS, field, value)?;

                match field {
                    $(stringify!($field) => {
                        self.$field = $crate::Holds::taken(value).ok_or($crate::Wrong::Field {
                            field: stringify!($field),
                            refused: $crate::Refused::OfAnotherKind,
                        })?;
                    })*
                    _ => {}
                }

                Ok(())
            }
        }

        $(impl $crate::Look for $part {
            fn worn_over(
                &self,
                spelt: $crate::Spelling<'_>,
                styles: &[(&Self, $crate::Spelling<'_>)],
            ) -> Self {
                let unsaid = Self::default();
                let mut worn = self.clone();

                $(if self.$look == unsaid.$look
                    && !spelt.has(stringify!($look))
                    && let Some((style, _)) = styles.iter().find(|(style, spelt)| {
                        style.$look != unsaid.$look || spelt.has(stringify!($look))
                    })
                {
                    worn.$look = style.$look.clone();
                })*

                worn
            }
        })?
    };
}
