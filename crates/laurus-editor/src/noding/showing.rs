use std::path::Path;

use laurus_asset::Library;
use laurus_runtime::{CodeDrafts, Message, Roots, SharedValues, Texts, Workshop};
use laurus_scene::{
    MaterialFile, Value, Values,
    nodes::{As, Nodes, NotUntold, ReadAsNodes, Written},
};

use crate::bench::CODE;

pub struct Read {
    pub text: String,
    pub read: ReadAsNodes,
}

#[derive(Debug)]
pub enum Shown {
    Anew,
    WentBack,
}

#[derive(Debug, thiserror::Error)]
pub enum NotShown {
    #[error("no scene is open to find it from")]
    HasNoScene,
    #[error("it does not compile{}", first_said(.0))]
    DoesNotCompile(Option<Box<Message>>),
    #[error("its texts are not all there: {0}")]
    NotGathered(#[source] Box<laurus_runtime::Error>),
    #[error("{0}")]
    NotRead(#[source] NotUntold),
}

fn first_said(message: &Option<Box<Message>>) -> String {
    message
        .as_ref()
        .map_or_else(String::new, |message| format!(": {}", message.says))
}

pub fn read_as_nodes(
    code: &str,
    values: &Values,
    (roots, shared): (&Roots, &SharedValues),
    library: &Path,
) -> Result<Read, NotShown> {
    let drafts = CodeDrafts::new();
    let texts = Texts {
        roots,
        drafts: &drafts,
        shared,
    };

    let looked = Workshop::of_this_process().tries(code, texts, &Library::in_folder(library));

    if looked.found.is_err() {
        return Err(NotShown::DoesNotCompile(
            looked.messages.into_iter().next().map(Box::new),
        ));
    }

    let (_, sources) = texts.gathered(code);
    let sources = sources.map_err(|source| NotShown::NotGathered(Box::new(source)))?;

    let main = sources
        .files
        .get(&sources.main)
        .ok_or(NotShown::HasNoScene)?;
    let main_name = sources.main.to_string_lossy();
    let others: Vec<(String, &str)> = sources
        .files
        .iter()
        .filter(|(path, _)| **path != sources.main)
        .map(|(path, says)| (path.to_string_lossy().into_owned(), says.as_str()))
        .collect();

    let written: Vec<Written> = std::iter::once(Written {
        name: &main_name,
        says: main,
    })
    .chain(others.iter().map(|(name, says)| Written { name, says }))
    .collect();

    let read = Nodes::untold(&written, values).map_err(NotShown::NotRead)?;

    Ok(Read {
        text: main.clone(),
        read,
    })
}

impl Read {
    pub fn is_what_its_nodes_tell(&self, material: &MaterialFile) -> bool {
        material
            .nodes()
            .and_then(|nodes| nodes.told(As::Read).ok())
            .is_some_and(|told| told.text == self.text)
    }

    pub fn writes_into(&self, material: &mut MaterialFile) {
        let renamed: Vec<(&str, Option<Value>)> = self
            .read
            .report
            .renamed
            .iter()
            .map(|(was, is)| (is.as_str(), material.values().get(was).cloned()))
            .collect();

        for (was, _) in &self.read.report.renamed {
            material.leaves_a_value_unsaid(was);
        }

        for (is, value) in renamed {
            if let Some(value) = value {
                material.sets_a_value(is, value).ok();
            }
        }

        material.is_made_of(Some(self.read.nodes.clone()));
        material.leaves_unsaid(CODE);
    }
}

pub fn goes_by_its_nodes(material: &mut MaterialFile) {
    let given = material
        .nodes()
        .and_then(|nodes| nodes.told(As::Read).ok())
        .map(|told| told.values)
        .unwrap_or_default();

    for (name, value) in &given {
        if material.values().get(name) == Some(value) {
            material.leaves_a_value_unsaid(name);
        }
    }

    material.leaves_unsaid(CODE);
}
