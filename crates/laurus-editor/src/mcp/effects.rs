use laurus_core::{Property, PropertyKind};
use laurus_platform::Size;
use laurus_runtime::{EffectAlone, Roots};
use laurus_scene::{
    EffectFile,
    effect::{Begins, Flow, When, others_named_by},
};
use serde_json::{Value, json};

use super::{
    held::{Halt, Held},
    refusal::Result,
    tools::Answer,
};
use crate::{
    document::OwnFile, files::Kind, noding::flows_or_faults, panels::nodes::playing::Orbit,
};

const HALF_OF_ITS_TIME: f64 = 0.5;

pub struct Look {
    pub at_seconds: Option<f64>,
    pub toward: Option<[f64; 3]>,
    pub metres_down: Option<f64>,
    pub size: Size,
}

fn offered(
    Property {
        name, kind, hint, ..
    }: &Property,
) -> Value {
    let mut told = match kind {
        PropertyKind::Number { usual, least, most } => {
            json!({ "is": "number", "usual": usual, "least": least, "most": most })
        }

        PropertyKind::Colour { usual } => json!({ "is": "colour", "usual": usual }),
        PropertyKind::Switch { usual } => json!({ "is": "flag", "usual": usual }),
        PropertyKind::Picture { .. } => json!({ "is": "picture" }),
    };

    told["name"] = json!(name);

    if !hint.is_empty() {
        told["says"] = json!(hint);
    }

    told
}

impl Look {
    fn orbits(&self, alone: &EffectAlone) -> Orbit {
        let mut orbit = Orbit::around_all_of(alone);

        if let Some(toward) = self.toward {
            orbit.about = toward.into();
        }

        if let Some(metres) = self.metres_down {
            orbit.sees_metres_down(metres);
        }

        orbit
    }
}

fn hundredths(number: f64) -> Value {
    json!((number * 100.0).round() / 100.0)
}

const fn moment(when: When) -> &'static str {
    match when {
        When::AtItsEnd => "at the end of each of",
        When::AtItsBirth => "as it lets go each of",
        When::AlongItsWay => "all along the way of each of",
        When::AsItStrikes => "as it strikes, each of",
    }
}

fn emitter(flow: &Flow, all: &[Flow]) -> Value {
    let lets_go = match flow.begins {
        Begins::ByItself {
            a_second,
            burst,
            waits,
            goes_on,
            ..
        } => json!({
            "a_second": a_second,
            "at_once": burst,
            "waits_seconds": waits,
            "goes_on_seconds": goes_on,
        }),

        Begins::LetGo {
            of, when, how_many, ..
        } => json!({
            "when": format!("{} {}", moment(when), all[of].id),
            "how_many": how_many,
        }),
    };

    json!({ "node": flow.id.as_str(), "lets_go": lets_go })
}

impl Held {
    pub fn shows_an_effect(&mut self, file: &str, look: &Look, halt: &Halt) -> Result<Answer> {
        let (name, path) = self.ground().file(file, Kind::Effect)?;
        let effect = <EffectFile as OwnFile>::read(&path)?;
        let nodes = effect.nodes();

        let roots = Roots::of(&path, Some(&self.project), &self.folders.sources);
        let (others, lacks) = others_named_by(&name, nodes, |named| {
            let path = roots.found(named)?;

            Ok::<_, super::refusal::Refusal>(<EffectFile as OwnFile>::read(&path)?)
        });

        let offers: Vec<Value> = nodes.offers_an_effect().iter().map(offered).collect();
        let mut told = json!({ "file": name, "offers": offers });

        if !lacks.is_empty() {
            told["effects_it_names_that_could_not_be_read"] = lacks
                .iter()
                .map(|(file, why)| json!({ "file": file, "says": super::telling::said(why) }))
                .collect();
        }

        let flows = match flows_or_faults(&name, nodes, &others) {
            Ok(flows) => flows,

            Err(faults) => {
                told["is_right"] = json!(false);
                told["faults"] = faults
                    .iter()
                    .map(|fault| {
                        json!({
                            "node": fault.at.as_ref().map(|at| at.as_str()),
                            "says": fault.what.to_string(),
                        })
                    })
                    .collect();

                return Ok(told.into());
            }
        };

        told["is_right"] = json!(true);
        told["emitters"] = flows.iter().map(|flow| emitter(flow, &flows)).collect();

        let mut alone = EffectAlone::default();

        alone.is_of(flows);

        let lasts = alone.is_told_for();
        let at = look
            .at_seconds
            .unwrap_or(lasts * HALF_OF_ITS_TIME)
            .min(lasts);

        told["ends_by_itself"] = json!(alone.ends());
        told["plays_for_seconds"] = hundredths(lasts);

        if alone.is_nothing() {
            return Ok(told.into());
        }

        alone.stands_at(at);
        halt.goes_on()?;

        let orbit = look.orbits(&alone);
        let pictured = self
            .seeing
            .pictures_an_effect((&self.folders, &roots), (&alone, orbit.sees_in(look.size)))?;

        let Some(pictured) = pictured else {
            told["picture"] = json!("none, as there is no graphics card to draw it");

            return Ok(told.into());
        };

        told["at_seconds"] = hundredths(at);
        told["looked_at"] = orbit.about.to_array().map(hundredths).to_vec().into();
        told["metres_down"] = hundredths(orbit.metres_seen_down());
        told["width"] = json!(look.size.width);
        told["height"] = json!(look.size.height);

        if !pictured.missing.is_empty() {
            told["files_that_could_not_be_brought"] = json!(pictured.missing);
        }

        Ok(Answer {
            told,
            pictures: vec![pictured.png],
        })
    }
}
