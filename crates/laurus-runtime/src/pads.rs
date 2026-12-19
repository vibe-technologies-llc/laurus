use std::{
    io,
    path::{Path, PathBuf},
};

use laurus_asset::write_whole;
use laurus_input::{NamedPad, NamedPads};
use laurus_platform::{PadModel, WiredPad, Wirings};

use crate::{
    error::{Error, Result},
    settings,
};

const FILE: &str = "pads.toml";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PadThere {
    pub pad: WiredPad,
    pub is_named: bool,
}

#[derive(Debug, Default)]
pub struct Pads {
    kept_at: Option<PathBuf>,
    named: NamedPads,
    there: Vec<WiredPad>,
    has_news: bool,
}

fn read(path: &Path) -> Result<NamedPads> {
    let text = match settings::read(path) {
        Ok(text) => text,

        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(NamedPads::default());
        }

        Err(source) => {
            return Err(Error::ReadingPads {
                path: path.to_owned(),
                source,
            });
        }
    };

    NamedPads::read(&text).map_err(|source| Error::Pads {
        path: path.to_owned(),
        source,
    })
}

impl Pads {
    pub fn of_this_person(settings: &Path) -> Self {
        let path = settings.join(FILE);

        match read(&path) {
            Ok(named) => Self {
                kept_at: Some(path),
                named,
                there: Vec::new(),
                has_news: true,
            },

            Err(error) => {
                tracing::warn!(
                    error = &error as &dyn std::error::Error,
                    "the pads a person named are left out"
                );

                Self::default()
            }
        }
    }

    pub fn are_there(&mut self, there: &[WiredPad]) -> bool {
        if self.there == there {
            return false;
        }

        self.there = there.to_vec();

        true
    }

    pub fn there(&self) -> Vec<PadThere> {
        self.there
            .iter()
            .map(|pad| PadThere {
                pad: pad.clone(),
                is_named: self.named.0.contains_key(&pad.model),
            })
            .collect()
    }

    pub fn take_news(&mut self) -> Option<Wirings> {
        std::mem::take(&mut self.has_news).then(|| self.named.wirings())
    }

    pub fn name(&mut self, model: PadModel, named: Option<NamedPad>) {
        match named {
            Some(named) => self.named.0.insert(model, named),
            None => self.named.0.remove(&model),
        };

        self.has_news = true;

        let Some(path) = &self.kept_at else {
            return;
        };

        if let Err(error) = write_whole(path, &[self.named.written().as_bytes()]) {
            tracing::warn!(
                error = &error as &dyn std::error::Error,
                "what a pad's buttons were named is not remembered"
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{env, fs, process};

    use laurus_input::NamedPad;
    use laurus_platform::{PadButton, PadModel, PadPart, Wire};

    use super::Pads;

    #[test]
    fn a_pad_is_named_once_and_a_file_that_makes_no_sense_is_left_alone() {
        let settings = env::temp_dir().join(format!("laurus-pads-{}", process::id()));
        let path = settings.join("pads.toml");
        let model = PadModel {
            vendor: 1,
            product: 2,
            version: 3,
        };
        let named = NamedPad {
            name: "A pad".to_owned(),
            wiring: [(
                PadPart::Button(PadButton::South),
                Wire::Button { number: 290 },
            )]
            .into(),
        };

        let mut pads = Pads::of_this_person(&settings);

        assert_eq!(pads.take_news(), Some([].into()));
        assert_eq!(pads.take_news(), None);

        pads.name(model, Some(named.clone()));

        assert_eq!(
            pads.take_news(),
            Some([(model, named.wiring.clone())].into())
        );
        assert_eq!(
            Pads::of_this_person(&settings).take_news(),
            Some([(model, named.wiring.clone())].into())
        );

        fs::write(&path, "pads = [").expect("a broken file");

        let mut broken = Pads::of_this_person(&settings);

        broken.name(model, Some(named));

        assert_eq!(fs::read_to_string(&path).ok().as_deref(), Some("pads = ["));

        fs::remove_dir_all(&settings).ok();
    }
}
