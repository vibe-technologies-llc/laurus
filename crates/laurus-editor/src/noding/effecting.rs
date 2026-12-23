use std::{
    collections::BTreeSet,
    time::{Duration, Instant},
};

use laurus_scene::{
    effect::{Flow, Given, Others, others_named_by},
    nodes::{Fault, Making, Nodes},
};

use crate::{bench::Bench, document::TimesChanged};

const LOOKS_FOR_WHAT_IS_LACKING_EVERY: Duration = Duration::from_millis(500);

#[derive(Default)]
pub struct Effecting {
    known: Option<KnownEffect>,
    times_known: u64,
}

pub struct KnownEffect {
    file: String,
    nodes: Nodes,
    changed: TimesChanged,
    lacks: BTreeSet<String>,
    looked_at: Instant,
    pub number: u64,
    pub flows: Result<Vec<Flow>, Vec<Fault>>,
}

pub fn flows_or_faults(
    file: &str,
    nodes: &Nodes,
    others: &Others,
) -> Result<Vec<Flow>, Vec<Fault>> {
    let faults = nodes.faults_of(Making::Effect);

    if !faults.is_empty() {
        return Err(faults);
    }

    nodes
        .flows(file, &Given::new(), others)
        .map_err(|fault| vec![fault])
}

impl Bench {
    pub fn effect_known(&mut self, file: &str) -> Option<&KnownEffect> {
        let document = self.document.as_ref()?;
        let changed = document.times_changed();
        let nodes = document.effect(file)?.nodes();

        let is_known = self.noding.effecting.known.as_ref().is_some_and(|known| {
            let is_to_look_again = !known.lacks.is_empty()
                && known.looked_at.elapsed() >= LOOKS_FOR_WHAT_IS_LACKING_EVERY;

            known.file == file
                && known.changed == changed
                && known.nodes == *nodes
                && !is_to_look_again
        });

        if !is_known {
            let nodes = nodes.clone();

            self.gets_to_know_an_effect(file, nodes, changed);
        }

        self.noding.effecting.known.as_ref()
    }

    fn gets_to_know_an_effect(&mut self, file: &str, nodes: Nodes, changed: TimesChanged) {
        let mut lacks = BTreeSet::new();

        let others = loop {
            let Some(document) = &self.document else {
                return;
            };
            let (others, lacking) = others_named_by(file, &nodes, |named| {
                document.effect(named).cloned().ok_or(())
            });
            let sought: Vec<String> = lacking
                .into_iter()
                .map(|(named, ())| named)
                .filter(|named| !lacks.contains(named))
                .collect();

            if sought.is_empty() {
                break others;
            }

            for named in sought {
                let stands = self.stands_of(&named);
                let is_taken_in = self
                    .document
                    .as_mut()
                    .zip(stands)
                    .is_some_and(|(document, stands)| document.takes_in_an_effect(&stands).is_ok());

                if !is_taken_in {
                    lacks.insert(named);
                }
            }
        };

        self.noding.effecting.times_known += 1;
        self.noding.effecting.known = Some(KnownEffect {
            file: file.to_owned(),
            flows: flows_or_faults(file, &nodes, &others),
            nodes,
            changed,
            lacks,
            looked_at: Instant::now(),
            number: self.noding.effecting.times_known,
        });
    }
}
