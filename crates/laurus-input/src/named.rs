use std::collections::BTreeMap;

use laurus_platform::{PadModel, PadPart, Wire, Wiring, Wirings};
use toml::{Table, Value};

use crate::{
    error::{Error, Result},
    source::Source,
    written::{Step, headed, undated},
};

const KIND: &str = "pads";
const NAME: &str = "name";
const STEPS: &[Step] = &[];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NamedPad {
    pub name: String,
    pub wiring: Wiring,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NamedPads(pub BTreeMap<PadModel, NamedPad>);

fn part_of_a_pad(name: &str, wire: &Value) -> Option<(PadPart, Wire)> {
    Some((
        Source::named(name)?.on_a_pad()?,
        Wire::named(wire.as_str()?)?,
    ))
}

impl NamedPads {
    pub fn read(text: &str) -> Result<Self> {
        let table = undated(text, KIND, STEPS)?;
        let mut pads = BTreeMap::new();

        for (named, written) in table {
            let model = PadModel::named(&named).ok_or_else(|| Error::NoSuchModel {
                name: named.clone(),
            })?;

            let Value::Table(mut written) = written else {
                return Err(Error::NoSuchModel { name: named });
            };

            let name = match written.remove(NAME) {
                Some(Value::String(name)) => name,
                _ => String::new(),
            };
            let wiring = written
                .iter()
                .map(|(part, wire)| {
                    part_of_a_pad(part, wire).ok_or_else(|| Error::OnNoWire {
                        model,
                        part: part.clone(),
                    })
                })
                .collect::<Result<_>>()?;

            pads.insert(model, NamedPad { name, wiring });
        }

        Ok(Self(pads))
    }

    pub fn written(&self) -> String {
        let table: Table = self
            .0
            .iter()
            .map(|(model, pad)| {
                let parts = pad.wiring.iter().map(|(part, wire)| {
                    (
                        Source::from(*part).to_string(),
                        Value::String(wire.to_string()),
                    )
                });
                let written: Table = [(NAME.to_owned(), Value::String(pad.name.clone()))]
                    .into_iter()
                    .chain(parts)
                    .collect();

                (model.to_string(), Value::Table(written))
            })
            .collect();

        format!("{}\n{table}", headed(KIND, STEPS))
    }

    pub fn wirings(&self) -> Wirings {
        self.0
            .iter()
            .map(|(model, pad)| (*model, pad.wiring.clone()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use laurus_platform::{PadButton, PadModel, PadPart, Side, Toward, Way, Wire};

    use super::{NamedPad, NamedPads};
    use crate::error::Error;

    #[test]
    fn a_pad_a_person_named_is_read_back_as_it_was_written() {
        let model = PadModel {
            vendor: 0x0810,
            product: 0xe501,
            version: 0x0110,
        };
        let up = PadPart::Stick {
            side: Side::Left,
            way: Way::Up,
        };

        let pads = NamedPads(
            [(
                model,
                NamedPad {
                    name: "USB \"Gamepad\"".to_owned(),
                    wiring: [
                        (
                            PadPart::Button(PadButton::South),
                            Wire::Button { number: 290 },
                        ),
                        (
                            up,
                            Wire::Axis {
                                number: 1,
                                toward: Toward::Less,
                            },
                        ),
                    ]
                    .into(),
                },
            )]
            .into(),
        );
        let written = pads.written();

        assert!(written.contains("[\"0810:e501:0110\"]"), "{written}");
        assert!(written.contains("PadSouth = \"button 290\""), "{written}");
        assert!(
            written.contains("PadLeftStickUp = \"axis 1 less\""),
            "{written}"
        );
        assert_eq!(NamedPads::read(&written).ok(), Some(pads.clone()));
        assert_eq!(pads.wirings()[&model].len(), 2);
    }

    #[test]
    fn pads_that_make_no_sense_are_refused_whole() {
        let read =
            |text: &str| NamedPads::read(&format!("laurus = \"pads\"\nversion = 1\n{text}")).err();

        assert!(read("").is_none());
        assert!(matches!(
            NamedPads::read("laurus = \"bindings\"\nversion = 1"),
            Err(Error::NotOfItsKind { kind: "pads" })
        ));
        assert!(matches!(
            NamedPads::read("laurus = \"pads\"\nversion = 2"),
            Err(Error::FromTheFuture { held: 2, .. })
        ));
        assert!(matches!(
            read("[mine]\nPadSouth = \"button 1\""),
            Some(Error::NoSuchModel { .. })
        ));
        assert!(matches!(
            read("\"0810:e501:0110\" = 4"),
            Some(Error::NoSuchModel { .. })
        ));

        for wrong in ["KeyA = \"button 1\"", "PadSouth = \"KeyA\"", "PadSouth = 1"] {
            assert!(
                matches!(
                    read(&format!("[\"0810:e501:0110\"]\n{wrong}")),
                    Some(Error::OnNoWire { .. })
                ),
                "{wrong}"
            );
        }
    }
}
