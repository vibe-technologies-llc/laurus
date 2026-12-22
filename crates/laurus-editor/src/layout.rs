use std::collections::BTreeSet;

use egui_tiles::{Container, Linear, LinearDir, Tabs, Tile, TileId, Tiles, Tree};
use toml::{Table, Value};

use crate::dock::{Pane, dock_of};

const TABS: &str = "tabs";
const ACROSS: &str = "across";
const DOWN: &str = "down";
const SHARES: &str = "shares";
const FRONT: &str = "front";
const DEEPEST: usize = 16;
const LARGEST_SHARE: f32 = 1e3;
const ADDED_LATER: [(Pane, Pane); 9] = [
    (Pane::Costs, Pane::Messages),
    (Pane::Graph, Pane::Costs),
    (Pane::Profiler, Pane::Graph),
    (Pane::Git, Pane::Files),
    (Pane::Packs, Pane::Graph),
    (Pane::Free, Pane::Packs),
    (Pane::Scripts, Pane::View),
    (Pane::Motion, Pane::Parts),
    (Pane::Timeline, Pane::Free),
];

fn written_tile(tiles: &Tiles<Pane>, id: TileId, depth: usize) -> Option<Value> {
    let depth = depth.checked_sub(1)?;
    let container = match tiles.get(id)? {
        Tile::Pane(pane) => return Some(Value::String(pane.word().to_owned())),
        Tile::Container(container) => container,
    };
    let all = |children: &[TileId]| {
        children
            .iter()
            .map(|child| written_tile(tiles, *child, depth))
            .collect::<Option<Vec<_>>>()
            .map(Value::Array)
    };

    Some(Value::Table(match container {
        Container::Tabs(tabs) => {
            let front = tabs
                .children
                .iter()
                .position(|child| Some(*child) == tabs.active)
                .unwrap_or_default();

            Table::from_iter([
                (TABS.to_owned(), all(&tabs.children)?),
                (FRONT.to_owned(), Value::Integer(front as i64)),
            ])
        }

        Container::Linear(line) => {
            let way = match line.dir {
                LinearDir::Horizontal => ACROSS,
                LinearDir::Vertical => DOWN,
            };
            let shares = line
                .children
                .iter()
                .map(|child| Value::Float(line.shares[*child].into()))
                .collect();

            Table::from_iter([
                (way.to_owned(), all(&line.children)?),
                (SHARES.to_owned(), Value::Array(shares)),
            ])
        }

        Container::Grid(_) => return None,
    }))
}

pub fn written(dock: &Tree<Pane>) -> Option<Value> {
    written_tile(&dock.tiles, dock.root()?, DEEPEST)
}

struct Reading {
    tiles: Tiles<Pane>,
    seen: BTreeSet<&'static str>,
}

impl Reading {
    fn all(&mut self, written: &Value, depth: usize) -> Option<Vec<TileId>> {
        written
            .as_array()?
            .iter()
            .map(|tile| self.tile(tile, depth))
            .collect::<Option<Vec<_>>>()
            .filter(|tiles| !tiles.is_empty())
    }

    fn tile(&mut self, written: &Value, depth: usize) -> Option<TileId> {
        let depth = depth.checked_sub(1)?;

        if let Some(word) = written.as_str() {
            let pane = Pane::named(word)?;

            return self
                .seen
                .insert(pane.word())
                .then(|| self.tiles.insert_pane(pane));
        }

        let table = written.as_table()?;

        if let Some(children) = table.get(TABS) {
            let children = self.all(children, depth)?;
            let front = table
                .get(FRONT)
                .and_then(Value::as_integer)
                .and_then(|front| usize::try_from(front).ok())
                .and_then(|front| children.get(front).copied());
            let mut tabs = Tabs::new(children);

            if let Some(front) = front {
                tabs.set_active(front);
            }

            return Some(self.tiles.insert_container(tabs));
        }

        let (direction, children) = [(LinearDir::Horizontal, ACROSS), (LinearDir::Vertical, DOWN)]
            .into_iter()
            .find_map(|(direction, word)| Some((direction, table.get(word)?)))?;

        let children = self.all(children, depth)?;
        let shares = table.get(SHARES).and_then(Value::as_array);
        let mut line = Linear::new(direction, children.clone());

        for (child, share) in children.iter().zip(shares.into_iter().flatten()) {
            let share = share.as_float()? as f32;

            if !(share > 0.0 && share <= LARGEST_SHARE) {
                return None;
            }

            line.shares.set_share(*child, share);
        }

        Some(self.tiles.insert_container(line))
    }
}

fn put_beside(tiles: &mut Tiles<Pane>, root: TileId, pane: Pane, beside: Pane) -> Option<TileId> {
    let stood = tiles.find_pane(&beside)?;
    let parent = tiles.parent_of(stood);
    let added = tiles.insert_pane(pane);

    if let Some(Tile::Container(Container::Tabs(tabs))) =
        parent.and_then(|parent| tiles.get_mut(parent))
    {
        tabs.add_child(added);

        return Some(root);
    }

    let mut tabs = Tabs::new(vec![stood, added]);

    tabs.set_active(stood);

    let both = tiles.insert_container(tabs);

    let Some(parent) = parent else {
        return Some(both);
    };
    let Some(Tile::Container(container)) = tiles.get_mut(parent) else {
        return None;
    };

    container.replace_child(stood, both).map(|_| root)
}

pub fn read(written: &Value) -> Option<Tree<Pane>> {
    let mut reading = Reading {
        tiles: Tiles::default(),
        seen: BTreeSet::new(),
    };

    let mut root = reading.tile(written, DEEPEST)?;

    for (pane, beside) in ADDED_LATER {
        if reading.seen.insert(pane.word()) {
            root = put_beside(&mut reading.tiles, root, pane, beside)?;
        }
    }

    let are_all_there = reading.seen.len() == Pane::ALL.len();

    are_all_there.then(|| dock_of(root, reading.tiles))
}

#[cfg(test)]
mod fuzzed;

#[cfg(test)]
mod tests {
    use toml::Value;

    use super::{read, written};
    use crate::dock::laid_out;

    #[test]
    fn panes_are_put_back_where_they_were() {
        for size in [egui::vec2(1280.0, 720.0), egui::vec2(2560.0, 1440.0)] {
            let value = written(&laid_out(size)).expect("a layout");
            let text = toml::to_string(&toml::Table::from_iter([("panes".to_owned(), value)]))
                .expect("text");
            let again: toml::Table = text.parse().expect("a table");

            let tree = read(&again["panes"]).expect("a tree");

            assert_eq!(written(&tree), Some(again["panes"].clone()));
        }
    }

    #[test]
    fn a_layout_that_lacks_a_pane_or_has_one_twice_is_passed_over() {
        let of = |text: &str| {
            let table: toml::Table = text.parse().expect("a table");

            read(&table["panes"])
        };
        let deep = (0..64).fold(Value::String("view".to_owned()), |inside, _| {
            Value::Table(toml::Table::from_iter([(
                "tabs".to_owned(),
                Value::Array(vec![inside]),
            )]))
        });

        assert!(of("panes = \"view\"").is_none());
        assert!(
            of("panes.tabs = [\"view\", \"view\", \"parts\", \"files\", \"messages\"]").is_none()
        );
        assert!(
            of("panes.tabs = [\"view\", \"entities\", \"parts\", \"files\", \"messages\"]")
                .is_some()
        );
        assert!(
            of("panes = { across = [\"view\", \"entities\", \"parts\", \"files\", \"messages\"], shares = [-1.0] }")
                .is_none()
        );
        assert!(read(&deep).is_none());
    }

    #[test]
    fn a_layout_stored_before_a_pane_was_added_keeps_all_it_says_and_has_the_pane_beside_another() {
        let before = "[panes]
shares = [0.5, 2.0, 0.5]
[[panes.across]]
tabs = [\"parts\"]
front = 0
[[panes.across]]
down = [\"view\", { tabs = [\"files\", \"messages\"], front = 1 }]
shares = [1.5, 0.5]
[[panes.across]]
tabs = [\"entities\"]
front = 0
";
        let in_tabs = before.replace(
            "\"messages\"]",
            "\"messages\", \"costs\", \"graph\", \"profiler\", \"packs\", \"free\", \"timeline\"]",
        );
        let in_a_line = before.replace(
            "{ tabs = [\"files\", \"messages\"], front = 1 }]",
            "{ down = [\"files\", \"messages\"], shares = [1.0, 3.0] }]",
        );
        let tabbed = in_a_line.replace(
            "\"messages\"]",
            "{ tabs = [\"messages\", \"costs\", \"graph\", \"profiler\", \"packs\", \"free\", \"timeline\"], front = 0 }]",
        );

        let before_the_last = in_tabs.replace(
            ", \"graph\", \"profiler\", \"packs\", \"free\", \"timeline\"",
            "",
        );
        let every = before.replace(
            "\"messages\"]",
            "\"messages\", \"costs\", \"graph\", \"profiler\", \"git\", \"packs\", \"free\", \"timeline\"]",
        );
        let with_git = in_tabs.replace("\"timeline\"]", "\"timeline\", \"git\"]");
        let tabbed_with_git = tabbed.replace(
            "down = [\"files\",",
            "down = [{ tabs = [\"files\", \"git\"], front = 0 },",
        );

        let with_scripts = |text: &str| {
            text.replace(
                "down = [\"view\",",
                "down = [{ tabs = [\"view\", \"scripts\"], front = 0 },",
            )
        };
        let every_with_scripts = with_scripts(&every);
        let with_all = with_scripts(&with_git);
        let tabbed_with_all = with_scripts(&tabbed_with_git);

        for (stored, becomes) in [
            (before, &every_with_scripts),
            (&before_the_last, &every_with_scripts),
            (&every, &every_with_scripts),
            (&in_tabs, &with_all),
            (&with_git, &with_all),
            (&in_a_line, &tabbed_with_all),
        ] {
            let becomes = becomes.replace("tabs = [\"parts\"]", "tabs = [\"parts\", \"motion\"]");
            let [stored, becomes]: [toml::Table; 2] =
                [stored, becomes.as_str()].map(|text| text.parse().expect("a table"));

            let tree = read(&stored["panes"]).expect("a tree");

            assert_eq!(written(&tree), Some(becomes["panes"].clone()));
        }
    }
}
