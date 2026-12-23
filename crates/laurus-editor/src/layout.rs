use std::{collections::BTreeSet, mem};

use egui_tiles::{Container, Linear, LinearDir, Tabs, Tile, TileId, Tiles, Tree};
use toml::{Table, Value};

use crate::dock::{
    Pane,
    workspaces::{Workspace, dock_of},
    writing::{SHARES_OF_BOTH, put_at_the_right},
};

const TABS: &str = "tabs";
const ACROSS: &str = "across";
const DOWN: &str = "down";
const SHARES: &str = "shares";
const FRONT: &str = "front";
const DEEPEST: usize = 16;
const LARGEST_SHARE: f32 = 1e3;
const MIND: &str = Pane::Mind.word();
const CLIPS: &str = Pane::Clips.word();
const MOTION: &str = Pane::Motion.word();
const TIMELINE: &str = Pane::Timeline.word();
const FILES: &str = Pane::Files.word();
const IN_ANOTHER_WORKSPACE: [&str; 5] = ["costs", "graph", "profiler", "motion", "timeline"];
const ADDED_LATER: [(&str, &str); 3] = [("git", "files"), ("packs", "files"), ("free", "packs")];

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

fn part_within(tile: &mut Value, depth: usize) {
    let Some(depth) = depth.checked_sub(1) else {
        return;
    };
    let Some(table) = tile.as_table_mut() else {
        return;
    };

    for way in [ACROSS, DOWN, TABS] {
        for child in table
            .get_mut(way)
            .and_then(Value::as_array_mut)
            .into_iter()
            .flatten()
        {
            part_within(child, depth);
        }
    }

    let front = table.get(FRONT).and_then(Value::as_integer);
    let Some(tabs) = table.get_mut(TABS).and_then(Value::as_array_mut) else {
        return;
    };

    let place_of = |tabs: &[Value], pane: Pane| {
        tabs.iter()
            .position(|tab| tab.as_str() == Some(pane.word()))
    };
    let Some(scripts) = place_of(tabs, Pane::Scripts) else {
        return;
    };

    if place_of(tabs, Pane::View).is_none() {
        return;
    }

    let typed = tabs.remove(scripts);
    let view = place_of(tabs, Pane::View).unwrap_or_default();
    let front = match front.and_then(|front| usize::try_from(front).ok()) {
        Some(front) if front < scripts => front,
        Some(front) if front > scripts => front - 1,
        _ => view,
    };

    table.insert(FRONT.to_owned(), Value::Integer(front as i64));

    let beside = Table::from_iter([
        (TABS.to_owned(), Value::Array(vec![typed])),
        (FRONT.to_owned(), Value::Integer(0)),
    ]);
    let seen = mem::replace(tile, Value::Boolean(false));

    *tile = Value::Table(Table::from_iter([
        (
            ACROSS.to_owned(),
            Value::Array(vec![seen, Value::Table(beside)]),
        ),
        (
            SHARES.to_owned(),
            Value::Array(
                SHARES_OF_BOTH
                    .map(|share| Value::Float(share.into()))
                    .to_vec(),
            ),
        ),
    ]));
}

pub fn part_the_scripts_from_the_view(written: &mut Value) {
    part_within(written, DEEPEST);
}

fn holds(tile: &Value, pane: &str, depth: usize) -> bool {
    let Some(depth) = depth.checked_sub(1) else {
        return false;
    };

    tile.as_str() == Some(pane)
        || [ACROSS, DOWN, TABS]
            .into_iter()
            .filter_map(|way| tile.get(way)?.as_array())
            .flatten()
            .any(|child| holds(child, pane, depth))
}

fn takes_out(tile: &mut Value, panes: &[&str], depth: usize) -> bool {
    let Some(depth) = depth.checked_sub(1) else {
        return true;
    };

    if let Some(word) = tile.as_str() {
        return !panes.contains(&word);
    }

    let Some(table) = tile.as_table_mut() else {
        return true;
    };
    let mut is_left = true;

    for way in [ACROSS, DOWN, TABS] {
        let Some(Value::Array(children)) = table.remove(way) else {
            continue;
        };
        let mut kept = Vec::new();
        let mut places = Vec::new();

        for (at, mut child) in children.into_iter().enumerate() {
            if takes_out(&mut child, panes, depth) {
                kept.push(child);
                places.push(at);
            }
        }

        is_left = !kept.is_empty();

        if let Some(Value::Array(shares)) = table.get_mut(SHARES) {
            *shares = places
                .iter()
                .filter_map(|at| shares.get(*at).cloned())
                .collect();
        }

        if let Some(Value::Integer(front)) = table.get_mut(FRONT) {
            let stood = usize::try_from(*front).unwrap_or_default();

            *front = places
                .iter()
                .position(|place| *place == stood)
                .unwrap_or_default() as i64;
        }

        table.insert(way.to_owned(), Value::Array(kept));
    }

    is_left
}

fn puts_beside(tile: &mut Value, pane: &str, beside: &str, depth: usize) -> bool {
    let Some(depth) = depth.checked_sub(1) else {
        return false;
    };

    if tile.as_str() == Some(beside) {
        let both = [beside, pane].map(|pane| Value::String(pane.to_owned()));

        *tile = Value::Table(Table::from_iter([
            (TABS.to_owned(), Value::Array(both.to_vec())),
            (FRONT.to_owned(), Value::Integer(0)),
        ]));

        return true;
    }

    let Some(table) = tile.as_table_mut() else {
        return false;
    };

    if let Some(Value::Array(tabs)) = table.get_mut(TABS)
        && tabs.iter().any(|tab| tab.as_str() == Some(beside))
    {
        tabs.push(Value::String(pane.to_owned()));

        return true;
    }

    [ACROSS, DOWN, TABS].into_iter().any(|way| {
        table
            .get_mut(way)
            .and_then(Value::as_array_mut)
            .into_iter()
            .flatten()
            .any(|child| puts_beside(child, pane, beside, depth))
    })
}

pub fn leave_to_build_what_is_built_with(written: &mut Value) {
    takes_out(written, &IN_ANOTHER_WORKSPACE, DEEPEST);

    for (pane, beside) in ADDED_LATER {
        if !holds(written, pane, DEEPEST) {
            puts_beside(written, pane, beside, DEEPEST);
        }
    }
}

fn puts_beside_the_motion(written: &mut Value, pane: &str) {
    if holds(written, pane, DEEPEST) {
        return;
    }

    let _ = [MOTION, TIMELINE, FILES]
        .into_iter()
        .any(|beside| puts_beside(written, pane, beside, DEEPEST));
}

pub fn puts_the_mind_beside_the_motion(written: &mut Value) {
    puts_beside_the_motion(written, MIND);
}

pub fn puts_the_clips_beside_the_motion(written: &mut Value) {
    puts_beside_the_motion(written, CLIPS);
}

pub fn read(stored: &Value, workspace: Workspace) -> Option<Tree<Pane>> {
    let mut reading = Reading {
        tiles: Tiles::default(),
        seen: BTreeSet::new(),
    };

    let mut root = reading.tile(stored, DEEPEST)?;

    if !reading.seen.contains(Pane::View.word()) {
        return None;
    }

    if reading.seen.insert(Pane::Scripts.word()) {
        let scripts = reading.tiles.insert_pane(Pane::Scripts);
        let alone = reading.tiles.insert_tab_tile(vec![scripts]);

        root = put_at_the_right(&mut reading.tiles, root, alone, Pane::View)?;
    }

    Some(dock_of(workspace, root, reading.tiles)).filter(|dock| written(dock).is_some())
}

#[cfg(test)]
mod fuzzed;

#[cfg(test)]
mod tests {
    use toml::Value;

    use super::{leave_to_build_what_is_built_with, part_the_scripts_from_the_view, read, written};
    use crate::dock::workspaces::{Workspace, laid_out};

    #[test]
    fn panes_are_put_back_where_they_were() {
        for (size, workspace) in [egui::vec2(1280.0, 720.0), egui::vec2(2560.0, 1440.0)]
            .into_iter()
            .flat_map(|size| Workspace::ALL.map(|workspace| (size, workspace)))
        {
            let value = written(&laid_out(workspace, size)).expect("a layout");
            let text = toml::to_string(&toml::Table::from_iter([("panes".to_owned(), value)]))
                .expect("text");
            let again: toml::Table = text.parse().expect("a table");

            let tree = read(&again["panes"], workspace).expect("a tree");

            assert_eq!(written(&tree), Some(again["panes"].clone()));
        }
    }

    #[test]
    fn a_layout_that_lacks_the_view_or_has_a_pane_twice_is_passed_over() {
        let of = |text: &str| {
            let table: toml::Table = text.parse().expect("a table");

            read(&table["panes"], Workspace::Build)
        };
        let deep = (0..64).fold(Value::String("view".to_owned()), |inside, _| {
            Value::Table(toml::Table::from_iter([(
                "tabs".to_owned(),
                Value::Array(vec![inside]),
            )]))
        });

        assert!(of("panes = \"view\"").is_some());
        assert!(of("panes = \"files\"").is_none());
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
        assert!(read(&deep, Workspace::Build).is_none());
    }

    #[test]
    fn a_layout_stored_before_a_pane_was_added_keeps_all_it_says_and_has_the_pane_beside_another() {
        let of = |below: &str, front: usize| {
            format!(
                "[panes]
shares = [0.5, 2.0, 0.5]
[[panes.across]]
tabs = [\"parts\"]
front = 0
[[panes.across]]
down = [\"view\", {{ tabs = [{below}], front = {front} }}]
shares = [1.5, 0.5]
[[panes.across]]
tabs = [\"entities\"]
front = 0
"
            )
        };
        let with_scripts = |text: String| {
            text.replace(
                "down = [\"view\",",
                "down = [{ across = [\"view\", { tabs = [\"scripts\"], front = 0 }], \
                 shares = [1.125, 0.875] },",
            )
        };
        let every = "\"files\", \"messages\", \"git\", \"packs\", \"free\"";

        for (stored, becomes) in [
            (of("\"files\", \"messages\"", 1), of(every, 1)),
            (of("\"files\", \"messages\", \"costs\"", 2), of(every, 0)),
            (
                of("\"graph\", \"files\", \"messages\", \"timeline\"", 2),
                of(every, 1),
            ),
            (of("\"files\", \"git\"", 1), {
                of("\"files\", \"git\", \"packs\", \"free\"", 1)
            }),
        ] {
            let [mut stored, becomes]: [toml::Table; 2] =
                [stored, with_scripts(becomes)].map(|text| text.parse().expect("a table"));

            leave_to_build_what_is_built_with(&mut stored["panes"]);

            let tree = read(&stored["panes"], Workspace::Build).expect("a tree");

            assert_eq!(written(&tree), Some(becomes["panes"].clone()));
        }
    }

    #[test]
    fn a_pane_that_stands_alone_shares_its_place_with_one_added_beside_it() {
        let [mut stored, becomes]: [toml::Table; 2] = [
            "panes = { down = [\"view\", \"files\", { tabs = [\"costs\"], front = 0 }], \
             shares = [2.0, 1.0, 0.5] }",
            "panes = { down = [\"view\", { tabs = [\"files\", \"git\", \"packs\", \"free\"], \
             front = 0 }], shares = [2.0, 1.0] }",
        ]
        .map(|text| text.parse().expect("a table"));

        leave_to_build_what_is_built_with(&mut stored["panes"]);

        assert_eq!(stored, becomes);
    }

    #[test]
    fn the_scripts_are_parted_from_the_tabs_of_the_view_and_stand_at_its_right() {
        let of = |tabs: &str, front: usize| {
            format!(
                "down = [{{ tabs = [{tabs}], front = {front} }}, {{ tabs = [\"files\"], front = 0 }}]"
            )
        };
        let parted = |tabs: &str, front: usize| {
            format!(
                "down = [{{ across = [{{ tabs = [{tabs}], front = {front} }}, \
                 {{ tabs = [\"scripts\"], front = 0 }}], shares = [1.125, 0.875] }}, \
                 {{ tabs = [\"files\"], front = 0 }}]"
            )
        };
        let only_scripts_elsewhere = of("\"scripts\", \"costs\"", 1);

        for (stored, becomes) in [
            (of("\"view\", \"scripts\"", 0), parted("\"view\"", 0)),
            (of("\"view\", \"scripts\"", 1), parted("\"view\"", 0)),
            (
                of("\"scripts\", \"costs\", \"view\"", 0),
                parted("\"costs\", \"view\"", 1),
            ),
            (
                of("\"scripts\", \"costs\", \"view\"", 1),
                parted("\"costs\", \"view\"", 0),
            ),
            (only_scripts_elsewhere.clone(), only_scripts_elsewhere),
        ] {
            let [stored, becomes]: [toml::Table; 2] =
                [stored, becomes].map(|text| text.parse().expect("a table"));
            let mut value = Value::Table(stored);

            part_the_scripts_from_the_view(&mut value);

            assert_eq!(value, Value::Table(becomes));
        }
    }
}
