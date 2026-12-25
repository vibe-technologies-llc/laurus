use std::fmt;

use super::{Does, Node, StoryFile};
use crate::id::Id;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    BeginsNowhere,
    BeginsAtNothing { id: Id },
    LeadsToNothing { node: Id, to: Id },
    SaysNothing { node: Id },
    AsksNothing { node: Id },
    SetsNothing { node: Id },
    TellsNothing { node: Id },
    StagesNothing { node: Id },
    JumpsNowhere { node: Id },
    ChancesNothing { node: Id },
    WeighsNothing { node: Id, way: Id },
    OnceOnNothing { node: Id, answer: Id },
}

impl Fault {
    pub const fn node(&self) -> Option<&Id> {
        match self {
            Self::BeginsNowhere | Self::BeginsAtNothing { .. } => None,

            Self::LeadsToNothing { node, .. }
            | Self::SaysNothing { node }
            | Self::AsksNothing { node }
            | Self::SetsNothing { node }
            | Self::TellsNothing { node }
            | Self::StagesNothing { node }
            | Self::JumpsNowhere { node }
            | Self::ChancesNothing { node }
            | Self::WeighsNothing { node, .. }
            | Self::OnceOnNothing { node, .. } => Some(node),
        }
    }
}

impl fmt::Display for Fault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BeginsNowhere => formatter.write_str("the story does not say where it begins"),

            Self::BeginsAtNothing { id } => {
                write!(formatter, "the story begins at {id}, which is not in it")
            }

            Self::LeadsToNothing { node, to } => {
                write!(formatter, "{node} leads to {to}, which is not in the story")
            }

            Self::SaysNothing { node } => write!(formatter, "{node} is a talk with no lines"),
            Self::AsksNothing { node } => write!(formatter, "{node} is a question with no answers"),
            Self::SetsNothing { node } => write!(formatter, "{node} sets no variable"),
            Self::TellsNothing { node } => write!(formatter, "{node} tells no word"),
            Self::StagesNothing { node } => write!(formatter, "{node} plays no cutscene"),
            Self::JumpsNowhere { node } => write!(formatter, "{node} jumps to no story"),
            Self::ChancesNothing { node } => write!(formatter, "{node} is a chance with no ways"),

            Self::WeighsNothing { node, way } => {
                write!(
                    formatter,
                    "{way} of {node} has a weight that is not above nothing"
                )
            }

            Self::OnceOnNothing { node, answer } => write!(
                formatter,
                "{answer} of {node} is given once and says nothing"
            ),
        }
    }
}

fn is_empty_of(id: &Id, node: &Node) -> Option<Fault> {
    let node_of = || id.clone();

    match &node.does {
        Does::Talk { lines, .. } if lines.is_empty() => {
            Some(Fault::SaysNothing { node: node_of() })
        }

        Does::Question { answers, .. } if answers.is_empty() => {
            Some(Fault::AsksNothing { node: node_of() })
        }

        Does::Set { name, .. } if name.is_empty() => Some(Fault::SetsNothing { node: node_of() }),
        Does::Told { word, .. } if word.is_empty() => Some(Fault::TellsNothing { node: node_of() }),
        Does::Staged { cutscene: None, .. } => Some(Fault::StagesNothing { node: node_of() }),
        Does::Jump { file } if file.is_empty() => Some(Fault::JumpsNowhere { node: node_of() }),

        Does::Chance { ways, .. } if ways.is_empty() => {
            Some(Fault::ChancesNothing { node: node_of() })
        }

        _ => None,
    }
}

fn is_amiss_in(id: &Id, node: &Node) -> Vec<Fault> {
    match &node.does {
        Does::Question { answers, .. } => answers
            .iter()
            .filter(|answer| answer.once && answer.key.is_empty() && answer.says.is_empty())
            .map(|answer| Fault::OnceOnNothing {
                node: id.clone(),
                answer: answer.id.clone(),
            })
            .collect(),

        Does::Chance { ways, .. } => ways
            .iter()
            .filter(|way| way.weighs() <= 0.0)
            .map(|way| Fault::WeighsNothing {
                node: id.clone(),
                way: way.id.clone(),
            })
            .collect(),

        _ => Vec::new(),
    }
}

pub fn faults_of(story: &StoryFile) -> Vec<Fault> {
    let begins = match &story.begins {
        None => Some(Fault::BeginsNowhere),

        Some(id) => {
            (!story.nodes.contains_key(id)).then(|| Fault::BeginsAtNothing { id: id.clone() })
        }
    };
    let of_nodes = story.nodes.iter().flat_map(|(id, node)| {
        let lost = node
            .does
            .leads_to()
            .into_iter()
            .filter(|to| !story.nodes.contains_key(*to))
            .map(|to| Fault::LeadsToNothing {
                node: id.clone(),
                to: to.clone(),
            });

        is_empty_of(id, node)
            .into_iter()
            .chain(is_amiss_in(id, node))
            .chain(lost)
    });

    begins.into_iter().chain(of_nodes).collect()
}
