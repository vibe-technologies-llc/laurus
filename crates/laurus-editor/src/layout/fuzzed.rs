use egui::{Context, RawInput, Rect, Ui, WidgetText, pos2, vec2};
use egui_tiles::{Behavior, Container, Tile, TileId, Tiles, Tree, UiResponse};
use laurus_fuzz::{Fuzzer, Verdict};
use toml::Table;

use super::{DEEPEST, LARGEST_SHARE, read, written};
use crate::{
    dock::{Pane, laid_out},
    memory::PANES,
};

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

fn seed_of(size: egui::Vec2) -> String {
    let value = written(&laid_out(size)).expect("a layout");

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
    let panes = tree
        .tiles
        .iter()
        .filter(|(_, tile)| matches!(tile, Tile::Pane(_)))
        .count();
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

    panes == Pane::ALL.len()
        && Pane::ALL
            .iter()
            .all(|pane| tree.tiles.find_pane(pane).is_some())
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
fn a_layout_of_any_text_is_a_dock_of_every_pane_once_or_is_passed_over() {
    let context = Context::default();
    let seeds = [
        seed_of(vec2(1280.0, 720.0)),
        seed_of(vec2(2560.0, 1440.0)),
        BEFORE_COSTS_AND_GRAPH.to_owned(),
        ONLY_TABS.to_owned(),
        as_deep_as_it_may_be(),
    ];

    Fuzzer::of_text(seeds, WORDS).texts(|text| {
        let Ok(table) = text.parse::<Table>() else {
            return Verdict::REFUSED;
        };

        let read = table.get(PANES).and_then(read).ok_or("passed over");

        if let Ok(tree) = &read {
            assert!(is_whole(tree));

            let again = written(tree).expect("a layout");
            let tree_again = self::read(&again).expect("what was written is read");

            assert!(is_whole(&tree_again));
            assert_eq!(written(&tree_again), Some(again));

            draws(&context, tree_again);
        }

        Verdict::of(&read)
    });
}
