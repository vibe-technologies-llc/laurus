use std::collections::BTreeSet;

use pipewire::spa::utils::dict::DictRef;

const FROM_NODE: &str = "link.output.node";
const TO_NODE: &str = "link.input.node";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Link {
    pub from: u32,
    pub to: u32,
}

#[derive(Debug, Default)]
pub struct Ways {
    oldest_first: Vec<(u32, Link)>,
}

impl Link {
    pub fn of(props: Option<&DictRef>) -> Option<Self> {
        let props = props?;

        Some(Self {
            from: props.get(FROM_NODE)?.parse().ok()?,
            to: props.get(TO_NODE)?.parse().ok()?,
        })
    }
}

impl Ways {
    pub fn opens(&mut self, id: u32, link: Link) {
        self.closes(id);
        self.oldest_first.push((id, link));
    }

    pub fn closes(&mut self, id: u32) {
        self.oldest_first.retain(|(known, _)| *known != id);
    }

    pub fn newest_from(&self, node: u32, is_an_end: impl Fn(u32) -> bool) -> Option<u32> {
        self.oldest_first
            .iter()
            .rev()
            .map(|(_, link)| link)
            .find(|link| link.from == node && is_an_end(link.to))
            .map(|link| link.to)
    }

    pub fn onward_from(&self, node: u32) -> Vec<u32> {
        let mut met = BTreeSet::from([node]);
        let mut reached = vec![node];
        let mut next = 0;

        while let Some(from) = reached.get(next).copied() {
            let onward = self
                .oldest_first
                .iter()
                .map(|(_, link)| link)
                .filter(|link| link.from == from && met.insert(link.to))
                .map(|link| link.to);

            reached.extend(onward);
            next += 1;
        }

        reached
    }
}

#[cfg(test)]
mod tests {
    use pipewire::properties::properties;

    use super::{Link, Ways};

    #[test]
    fn a_link_is_known_by_the_nodes_it_says_it_joins() {
        let whole = properties! { "link.output.node" => "76", "link.input.node" => "52" };
        let half = properties! { "link.output.node" => "76" };

        assert_eq!(
            Link::of(Some(whole.dict())),
            Some(Link { from: 76, to: 52 })
        );
        assert_eq!(Link::of(Some(half.dict())), None);
        assert_eq!(Link::of(None), None);
    }

    #[test]
    fn what_plays_is_heard_where_its_newest_link_leads() {
        let mut ways = Ways::default();

        ways.opens(9, Link { from: 1, to: 2 });
        ways.opens(4, Link { from: 1, to: 3 });
        ways.opens(5, Link { from: 1, to: 8 });

        assert_eq!(ways.newest_from(1, |node| node != 8), Some(3));

        ways.closes(4);

        assert_eq!(ways.newest_from(1, |node| node != 8), Some(2));
        assert_eq!(ways.newest_from(7, |_| true), None);
    }

    #[test]
    fn a_way_that_closes_on_itself_ends() {
        let mut ways = Ways::default();

        ways.opens(1, Link { from: 1, to: 2 });
        ways.opens(2, Link { from: 2, to: 3 });
        ways.opens(3, Link { from: 3, to: 1 });
        ways.opens(4, Link { from: 5, to: 6 });

        assert_eq!(ways.onward_from(1), [1, 2, 3]);
        assert_eq!(ways.onward_from(6), [6]);
    }
}
