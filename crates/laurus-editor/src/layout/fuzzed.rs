use egui::{Context, RawInput, Rect, Ui, WidgetText, pos2, vec2};
use egui_tiles::{Behavior, Container, Tile, TileId, Tiles, Tree, UiResponse};
use laurus_fuzz::{Fuzzer, Verdict};
use toml::Table;

use super::{DEEPEST, LARGEST_SHARE, leave_to_build_what_is_built_with, read, written};
use crate::dock::{
    Pane,
    workspaces::{Workspace, laid_out},
};

const PANES: &str = "panes";
const BEFORE_COSTS_AND_GRAPH: &str = r#"[panes]
shares = [0.5, 2.0, 0.5]

[[panes.across]]
tabs = ["parts"]
front = 0

[[panes.across]]
down = ["view", { tabs = ["files", "messages"], front = 1 }]
shares = [1.5, 0.5]

[[panes.across]]
tabs = ["entities"]
front = 0
"#;
const ONLY_TABS: &str =
    "panes.tabs = [\"view\", \"entities\", \"parts\", \"files\", \"messages\"]\n";
const WORDS: [&str; 38] = [
    "panes",
    "[panes]",
    "[[panes.across]]",
    "tabs",
    "across",
    "down",
    "shares",
    "front",
    "\"entities\"",
    "\"view\"",
    "\"parts\"",
    "\"files\"",
    "\"messages\"",
    "\"costs\"",
    "\"graph\"",
    "\"scripts\"",
    "\"grid\"",
    "[]",
    "{}",
    "[\"view\"]",
    "{ tabs = [\"view\"] }",
    "{ across = [\"view\", \"parts\"], shares = [1.0] }",
    "{ down = [\"costs\"] }",
    "shares = [0.0, 1.0, 1.0]\n",
    "shares = [-1.0, 1.0, 1.0]\n",
    "shares = [1e39, 1.0, 1.0]\n",
    "shares = [1.0, 1.0, nan]\n",
    "0.0",
    "-1.0",
    "1e3",
    "1e39",
    "1e-46",
    "nan",
    "inf",
    "1",
    "18446744073709551615",
    "-9223372036854775808",
    "3.5",
];

struct Plain;

impl Behavior<Pane> for Plain {
    fn pane_ui(&mut self, _: &mut Ui, _: TileId, _: &mut Pane) -> UiResponse {
        UiResponse::None
    }

    fn tab_title_for_pane(&mut self, pane: &Pane) -> WidgetText {
        pane.word().into()
    }
}

fn as_deep_as_it_may_be() -> String {
    let all = Pane::ALL
        .map(|pane| format!("\"{}\"", pane.word()))
        .join(", ");
    let wrappers = DEEPEST - 2;

    format!(
        "panes = {}{{ tabs = [{all}] }}{}\n",
        "{ tabs = [".repeat(wrappers),
        "] }".repeat(wrappers)
    )
}

fn seed_of(workspace: Workspace, size: egui::Vec2) -> String {
    let value = written(&laid_out(workspace, size)).expect("a layout");

    Table::from_iter([(PANES.to_owned(), value)]).to_string()
}

fn depth_of(tiles: &Tiles<Pane>, id: TileId) -> usize {
    match tiles.get(id) {
        Some(Tile::Container(container)) => {
            1 + container
                .children()
                .map(|child| depth_of(tiles, *child))
                .max()
                .unwrap_or_default()
        }

        _ => 1,
    }
}

fn is_whole(tree: &Tree<Pane>) -> bool {
    let panes: Vec<&Pane> = tree
        .tiles
        .tiles()
        .filter_map(|tile| match tile {
            Tile::Pane(pane) => Some(pane),
            Tile::Container(_) => None,
        })
        .collect();
    let is_there_once = |pane: &Pane| panes.iter().filter(|there| **there == pane).count() == 1;
    let shares_are_sound = tree.tiles.iter().all(|(_, tile)| match tile {
        Tile::Container(Container::Linear(line)) => line.children.iter().all(|child| {
            let share = line.shares[*child];

            share > 0.0 && share <= LARGEST_SHARE
        }),
        Tile::Container(Container::Grid(_)) => false,
        _ => true,
    });
    let is_within = tree
        .root()
        .is_some_and(|root| depth_of(&tree.tiles, root) <= DEEPEST + 1);

    panes.iter().all(|pane| is_there_once(pane))
        && [Pane::View, Pane::Scripts].iter().all(is_there_once)
        && shares_are_sound
        && is_within
}

fn draws(context: &Context, mut tree: Tree<Pane>) {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 720.0))),
        ..RawInput::default()
    };

    let mut output = context.run_ui(input, |ui| tree.ui(&mut Plain, ui));

    output.textures_delta.clear();
}

#[test]
fn a_layout_of_any_text_is_a_dock_of_each_pane_at_most_once_and_the_view_or_is_passed_over() {
    let context = Context::default();
    let seeds = [
        seed_of(Workspace::Build, vec2(1280.0, 720.0)),
        seed_of(Workspace::Measure, vec2(2560.0, 1440.0)),
        BEFORE_COSTS_AND_GRAPH.to_owned(),
        ONLY_TABS.to_owned(),
        as_deep_as_it_may_be(),
    ];

    Fuzzer::of_text(seeds, WORDS).texts(|text| {
        let Ok(table) = text.parse::<Table>() else {
            return Verdict::REFUSED;
        };

        let stored = table.get(PANES);

        if let Some(mut older) = stored.cloned() {
            leave_to_build_what_is_built_with(&mut older);

            if let Some(tree) = read(&older, Workspace::Build) {
                assert!(is_whole(&tree));
            }
        }

        let read = stored
            .and_then(|stored| read(stored, Workspace::Build))
            .ok_or("passed over");

        if let Ok(tree) = &read {
            assert!(is_whole(tree));

            let again = written(tree).expect("a layout");
            let tree_again =
                self::read(&again, Workspace::Build).expect("what was written is read");

            assert!(is_whole(&tree_again));
            assert_eq!(written(&tree_again), Some(again));

            draws(&context, tree_again);
        }

        Verdict::of(&read)
    });
}
