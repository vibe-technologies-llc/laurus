use laurus_core::{Property, PropertyKind};

use crate::{
    id::Id,
    nodes::{HINT, Node, Nodes, Said, Sort, USUAL},
    value::Value,
};

const LEAST: &str = "least";
const MOST: &str = "most";

fn kind_of(node: &Node) -> Option<PropertyKind> {
    match node.is {
        Sort::Number => {
            let [least, most] = [LEAST, MOST].map(|end| node.number(end) as f32);

            Some(PropertyKind::Number {
                usual: node.number(USUAL) as f32,
                least: least.min(most),
                most: most.max(least),
            })
        }

        Sort::Switch => Some(PropertyKind::Switch {
            usual: node.flag(USUAL),
        }),

        Sort::Colour => match node.setting(USUAL).as_deref() {
            Some(Said::Value(Value::Three(usual))) => Some(PropertyKind::Colour {
                usual: usual.map(|part| part as f32),
            }),

            _ => None,
        },

        _ => None,
    }
}

fn gathers(nodes: &Nodes, around: Option<&Id>, offered: &mut Vec<Property>) {
    for (id, node) in &nodes.each {
        let full = around
            .and_then(|around| id.within(around))
            .unwrap_or_else(|| id.clone());

        if let Some(kind) = kind_of(node).filter(|_| node.is_offered()) {
            offered.push(Property {
                name: full.to_string(),
                hint: node.text(HINT),
                kind,
                word: 0,
                shared: None,
            });
        }

        gathers(&node.within, Some(&full), offered);
    }
}

impl Nodes {
    pub fn offers_an_effect(&self) -> Vec<Property> {
        let mut offered = Vec::new();

        gathers(self, None, &mut offered);
        offered
    }
}
