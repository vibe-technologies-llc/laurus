use std::fmt;

use crate::manifests::Workspace;

pub type Allowed<'a> = &'a [(&'a str, &'a [&'a str])];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stray {
    Edge { from: String, to: String },
    Shipped { from: String, to: String },
    Unplanned { member: String },
    Unbuilt { planned: String },
}

impl fmt::Display for Stray {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Edge { from, to } => write!(
                formatter,
                "{from} reaches {to}, which the graph does not allow it"
            ),

            Self::Shipped { from, to } => write!(
                formatter,
                "{from} ships with {to}, which is for its tests alone"
            ),

            Self::Unplanned { member } => {
                write!(formatter, "{member} is a member the graph does not place")
            }

            Self::Unbuilt { planned } => {
                write!(formatter, "the graph places {planned}, which is no member")
            }
        }
    }
}

pub fn strays(workspace: &Workspace, allowed: Allowed<'_>) -> Vec<Stray> {
    let names = workspace.member_names();
    let mut found = Vec::new();

    for member in &workspace.members {
        let Some(from) = member.name() else {
            continue;
        };
        let Some((_, reachable)) = allowed.iter().find(|(placed, _)| *placed == from) else {
            found.push(Stray::Unplanned {
                member: from.to_owned(),
            });
            continue;
        };

        for (to, _) in member.dependencies() {
            if names.contains(to) && !reachable.contains(&to) {
                found.push(Stray::Edge {
                    from: from.to_owned(),
                    to: to.to_owned(),
                });
            }
        }
    }

    for (placed, _) in allowed {
        if !names.contains(placed) {
            found.push(Stray::Unbuilt {
                planned: (*placed).to_owned(),
            });
        }
    }

    found
}

pub fn shipped_though_for_tests(workspace: &Workspace, for_tests: &[&str]) -> Vec<Stray> {
    workspace
        .members
        .iter()
        .flat_map(|member| {
            let from = member.name().unwrap_or_default();

            member
                .ships_with()
                .into_iter()
                .filter(|(to, _)| for_tests.contains(to))
                .map(move |(to, _)| Stray::Shipped {
                    from: from.to_owned(),
                    to: to.to_owned(),
                })
        })
        .collect()
}
