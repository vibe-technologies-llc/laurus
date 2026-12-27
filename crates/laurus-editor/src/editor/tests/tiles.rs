use std::{fs, path::Path};

use egui::{Pos2, Vec2, accesskit::Action};
use glam::DVec3;
use laurus_platform::{Button, Event, Key, Modifiers, Press};
use laurus_scene::{Lie, Part as _, Tile, Tilemap, Tiles, Weave};

use super::{CONTROL, Driven, aloud::SHIFT, button, id, key_event, looks::WINDOWS, moved};
use crate::{
    handles::Tool,
    tiling::{Lay, Stamp, Turn},
};

const A_THIRD_OF_A_TILE: f32 = 13.0;
const BEGINS_AS: &str = "1 1 2 .\n1 2 2 .\n2 . . 1\n";
const CORNER: [f64; 3] = [0.0, 1.0, 0.0];
const ALT: Modifiers = Modifiers {
    control: false,
    shift: false,
    alt: true,
    logo: false,
};

const CONTROL_AND_SHIFT: Modifiers = Modifiers {
    control: true,
    shift: true,
    alt: false,
    logo: false,
};

const FLAT_TILES: &str = "laurus = \"scene\"
version = 1

[flat]
high = 8.0

[entities.ground]
place.at = [0.0, 1.0, 0.0]
tilemap = { tileset = \"tiles.png\", pixels = 128, nearest = true, tiles = \"\"\"
1 1 2 .
1 2 2 .
2 . . 1
\"\"\" }

[entities.view]
place.at = [0.0, 0.0, 0.0]
view = {}
";

impl Driven {
    fn over_tiles(named: &str) -> Option<Self> {
        let set = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenes/yard/tiles.png");

        let mut driven = Self::with(named, |folder| {
            fs::copy(&set, folder.join("tiles.png")).expect("a tileset");
            fs::write(folder.join("scene.toml"), FLAT_TILES).expect("a scene");
        })?;

        driven.editor.choose("ground").expect("a tilemap");
        driven.editor.bench.tool = Tool::Shape;
        driven.stage.wait_for_what_is_coming();
        driven.frame(&[]);
        Some(driven)
    }

    fn lays(&mut self, does: Lay, stamp: Stamp) {
        self.editor.bench.tiling.does = does;
        self.editor.bench.tiling.stamp = stamp;
    }

    fn over_the_cell(&self, column: i64, row: i64) -> Pos2 {
        let [x, y, z] = CORNER;

        self.shown(DVec3::new(x + column as f64 + 0.5, y - row as f64 - 0.5, z))
    }

    fn lays_from(&mut self, from: [i64; 2], to: [i64; 2]) {
        self.frame(&[moved(self.over_the_cell(from[0], from[1]))]);
        self.frame(&[button(Button::Left, Press::Pressed)]);
        self.frame(&[moved(self.over_the_cell(to[0], to[1]))]);
        self.frame(&[button(Button::Left, Press::Released)]);
        self.frame(&[]);
    }

    fn stands_with_the_brush_over(&mut self, column: i64, row: i64) {
        let [x, y, _] = CORNER;

        self.view.position.x = x + column as f64 + 0.5;
        self.view.position.y = y - row as f64 - 0.5;
        self.asks_of("View, ", Action::Focus);
    }

    fn keeps_pressed(&mut self, held: Modifiers, key: Key) {
        self.frame(&[Event::Modified(held), key_event(key, Press::Pressed)]);
    }

    fn lets_go_of(&mut self, key: Key) {
        self.frame(&[
            key_event(key, Press::Released),
            Event::Modified(Modifiers::default()),
        ]);
    }

    fn tilemap(&self) -> Tilemap {
        self.document().scene().entities[&id("ground")]
            .part::<Tilemap>()
            .expect("a tilemap")
    }

    fn tiles(&self) -> String {
        Tiles::of(&self.tilemap()).expect("tiles").written()
    }

    fn says_how_its_tiles_feel(&mut self, feels: &str) {
        self.says_of_its_tiles("feels", feels);
    }

    fn says_of_its_tiles(&mut self, field: &str, text: &str) {
        let text = toml::Value::from(text);

        self.editor
            .bench
            .document
            .as_mut()
            .expect("a document")
            .edit("tiles", None, |editing| {
                if let Some(written) = editing.entity(&id("ground"))
                    && let Some(table) = written.parts.get_mut(Tilemap::NAME)
                {
                    table.insert(field.to_owned(), text);
                }
            });
        self.frame(&[]);
        self.frame(&[]);
    }

    fn over_the_tile(&self, tile: u32, away: [f32; 2]) -> Pos2 {
        let middle = self.finds(&format!("Tile {tile}")).expect("a tile");

        middle + Vec2::from(away) * A_THIRD_OF_A_TILE
    }
}

#[test]
fn a_stroke_paints_every_tile_it_crosses_and_is_undone_as_one() {
    let Some(mut driven) = Driven::over_tiles("tiles-stroke") else {
        return;
    };

    driven.lays(Lay::Pencil, Stamp::one(Some(5)));
    driven.lays_from([0, 2], [3, 2]);

    assert_eq!(driven.tiles(), "1 1 2 .\n1 2 2 .\n5 5 5 5\n");
    assert_eq!(driven.document().can_undo(), Some("paint tiles"));
    assert_eq!(driven.editor.bench.foremost, Some(id("ground")));

    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.tiles(), BEGINS_AS);
    assert_eq!(driven.document().can_undo(), None);
    assert!(!driven.document().is_unsaved());

    driven.frame(&[moved(driven.over_the_cell(3, 0))]);
    driven.frame(&[button(Button::Left, Press::Pressed)]);
    driven.frame(&[moved(driven.over_the_cell(3, 1))]);

    assert_eq!(driven.tiles(), "1 1 2 5\n1 2 2 5\n2 . . 1\n");

    driven.press(Key::Escape);
    driven.frame(&[button(Button::Left, Press::Released)]);

    assert_eq!(driven.tiles(), BEGINS_AS);
    assert_eq!(driven.document().can_redo(), None);
}

#[test]
fn erasing_writes_a_dot_and_control_turns_the_pencil_into_an_eraser() {
    let Some(mut driven) = Driven::over_tiles("tiles-erased") else {
        return;
    };

    driven.lays(Lay::Erase, Stamp::one(Some(5)));
    driven.lays_from([0, 0], [1, 0]);

    assert_eq!(driven.tiles(), ". . 2 .\n1 2 2 .\n2 . . 1\n");
    assert_eq!(driven.document().can_undo(), Some("erase tiles"));

    driven.lays_from([5, 5], [6, 6]);

    assert_eq!(driven.tiles(), ". . 2 .\n1 2 2 .\n2 . . 1\n");

    driven.lays(Lay::Pencil, Stamp::one(Some(5)));
    driven.frame(&[Event::Modified(CONTROL)]);
    driven.lays_from([3, 2], [3, 2]);
    driven.frame(&[Event::Modified(Modifiers::default())]);

    assert_eq!(driven.tiles(), ". . 2 .\n1 2 2 .\n2 . . .\n");
}

#[test]
fn a_bucket_fills_what_is_alike_up_to_other_tiles_and_the_edges_and_a_rectangle_fills_its_own() {
    let Some(mut driven) = Driven::over_tiles("tiles-filled") else {
        return;
    };

    driven.lays(Lay::Fill, Stamp::one(Some(7)));
    driven.lays_from([0, 0], [0, 0]);

    assert_eq!(driven.tiles(), "7 7 2 .\n7 2 2 .\n2 . . 1\n");
    assert_eq!(driven.document().can_undo(), Some("fill tiles"));

    driven.lays(Lay::Fill, Stamp::one(Some(4)));
    driven.lays_from([3, 0], [2, 2]);

    assert_eq!(driven.tiles(), "7 7 2 4\n7 2 2 4\n2 . . 1\n");

    driven.lays(Lay::Rectangle, Stamp::one(Some(5)));
    driven.lays_from([1, 2], [2, 1]);

    assert_eq!(driven.tiles(), "7 7 2 4\n7 5 5 4\n2 5 5 1\n");
    assert_eq!(driven.document().can_undo(), Some("fill a rectangle"));

    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.tiles(), "7 7 2 4\n7 2 2 4\n2 . . 1\n");
}

#[test]
fn a_pick_takes_the_tile_under_the_pointer_and_a_drag_takes_a_stamp() {
    let Some(mut driven) = Driven::over_tiles("tiles-picked") else {
        return;
    };

    driven.lays(Lay::Pick, Stamp::one(Some(5)));
    driven.lays_from([2, 0], [2, 0]);

    let taken = &driven.editor.bench.tiling.stamp;

    assert_eq!(taken.size(), [1, 1]);
    assert_eq!(taken.at([0, 0]), Stamp::one(Some(2)).at([0, 0]));
    assert_eq!(driven.editor.bench.tiling.does, Lay::Pencil);

    driven.lays(Lay::Pick, Stamp::one(Some(5)));
    driven.lays_from([0, 0], [1, 1]);

    let stamp = driven.editor.bench.tiling.stamp.clone();

    assert_eq!(stamp.size(), [2, 2]);
    assert_eq!(
        [[0, 0], [1, 0], [0, 1], [1, 1]].map(|at| stamp.at(at)),
        [1, 1, 1, 2].map(Tile::plain)
    );

    let at = driven.over_the_cell(3, 2);

    driven.frame(&[moved(at), Event::Modified(ALT)]);
    driven.frame(&[button(Button::Left, Press::Pressed)]);
    driven.frame(&[button(Button::Left, Press::Released)]);
    driven.frame(&[Event::Modified(Modifiers::default())]);

    let taken = &driven.editor.bench.tiling.stamp;

    assert_eq!(taken.size(), [1, 1]);
    assert_eq!(taken.at([0, 0]), Stamp::one(Some(1)).at([0, 0]));
    assert_eq!(driven.tiles(), BEGINS_AS);
    assert_eq!(driven.document().can_undo(), None);
    assert_eq!(driven.editor.bench.foremost, Some(id("ground")));
}

#[test]
fn a_stamp_chosen_from_the_palette_lands_whole() {
    let Some(mut driven) = Driven::over_tiles("tiles-stamped") else {
        return;
    };

    let (Some(first), Some(last)) = (driven.finds("Tile 0"), driven.finds("Tile 5")) else {
        panic!("the palette is not among {:?}", driven.said());
    };

    driven.lays(Lay::Erase, Stamp::one(Some(7)));
    driven.drag(first, last);

    assert_eq!(
        driven.editor.bench.tiling.stamp,
        Stamp::of_the_set(4, [0, 0], [1, 1])
    );
    assert_eq!(driven.editor.bench.tiling.does, Lay::Pencil);

    driven.lays_from([1, 1], [1, 1]);

    assert_eq!(driven.tiles(), "1 1 2 .\n1 0 1 .\n2 4 5 1\n");
    assert_eq!(driven.document().can_undo(), Some("paint tiles"));
}

#[test]
fn painting_past_the_top_and_left_grows_the_map_and_moves_its_place_so_nothing_painted_moves() {
    let Some(mut driven) = Driven::over_tiles("tiles-grown") else {
        return;
    };

    driven.lays(Lay::Pencil, Stamp::one(Some(5)));
    driven.lays_from([-1, -1], [-1, -1]);

    assert_eq!(
        driven.tiles(),
        "5 . . . .\n. 1 1 2 .\n. 1 2 2 .\n. 2 . . 1\n"
    );
    assert_eq!(driven.place("ground").at, [-1.0, 2.0, 0.0]);

    driven.frame(&[]);

    assert_eq!(
        driven
            .stage
            .standing_of(&id("ground"))
            .map(|ground| ground.at),
        Some(DVec3::new(-1.0, 2.0, 0.0))
    );

    driven.lays_from([4, 3], [4, 3]);

    assert_eq!(
        driven.tiles(),
        "5 . . . . .\n. 1 1 2 . .\n. 1 2 2 . .\n. 2 . . 1 .\n. . . . . 5\n"
    );
    assert_eq!(driven.place("ground").at, [-1.0, 2.0, 0.0]);

    driven.press_with_control(Key::KeyZ);
    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.tiles(), BEGINS_AS);
    assert_eq!(driven.place("ground").at, CORNER);
}

#[test]
fn tiles_painted_and_saved_are_read_again_as_they_were_left() {
    let Some(mut driven) = Driven::over_tiles("tiles-saved") else {
        return;
    };

    driven.lays(Lay::Pencil, Stamp::of_the_set(4, [2, 0], [3, 0]));
    driven.lays_from([-2, 0], [-1, 0]);

    let painted = driven.tiles();
    let place = driven.place("ground");

    driven.press_with_control(Key::KeyS);

    assert!(!driven.document().is_unsaved());

    driven.opens(&driven.folder.join("scene.toml"));

    assert_eq!(painted, "2 3 1 1 2 .\n. . 1 2 2 .\n. . 2 . . 1\n");
    assert_eq!(driven.tiles(), painted);
    assert_eq!(driven.place("ground"), place);
    assert_eq!(place.at, [-2.0, 1.0, 0.0]);
}

#[test]
fn the_palette_shows_the_tiles_of_the_set_and_nothing_said_is_cut_short_in_any_window_at_any_scale()
{
    let Some(mut driven) = Driven::over_tiles("tiles-cut-short") else {
        return;
    };

    driven.lays(Lay::Pencil, Stamp::one(Some(6)));

    for (size, scale) in WINDOWS {
        driven.frame_at(&[], size, scale);
        driven.frame_at(&[], size, scale);

        let cut_short = &driven.editor.face.cut_short;

        assert!(
            driven.finds("Tile 0").is_some() && driven.finds("Tile 6").is_some(),
            "{:?} at {size:?} times {scale}",
            driven.said()
        );
        assert!(
            cut_short.is_empty(),
            "{cut_short:?} at {size:?} times {scale}"
        );
    }
}

#[test]
fn a_kind_added_and_marked_in_the_palette_chooses_each_tile_by_what_lies_beside_it() {
    let Some(mut driven) = Driven::over_tiles("tiles-kinds") else {
        return;
    };

    driven.click_on("Add a kind of tile");
    driven.click_on("Tiles marked by hand");

    let begun = driven.tilemap().kinds;

    for (tile, away) in [
        (1, [-1.0, 0.0]),
        (1, [1.0, 0.0]),
        (1, [0.0, 1.0]),
        (2, [0.0, 0.0]),
        (3, [0.0, 0.0]),
        (3, [0.0, 0.0]),
    ] {
        let at = driven.over_the_tile(tile, away);

        driven.click(at);
        driven.frame(&[]);
    }

    let from = driven.over_the_tile(2, [-1.0, -1.0]);
    let to = driven.over_the_tile(2, [1.0, 1.0]);

    driven.drag(from, to);

    let marked = driven.tilemap().kinds;
    let undone = driven.document().can_undo().map(str::to_owned);

    driven.lays_from([0, 1], [3, 1]);

    let painted = driven.tiles();

    driven.lays(Lay::Rectangle, Stamp::one(Some(5)));
    driven.lays_from([0, 2], [3, 2]);

    let filled = driven.tiles();

    assert_eq!(begun, "kind\n");
    assert_eq!(marked, "kind 1:e+s+w 2:n+e+se+s+w+nw\n");
    assert_eq!(undone.as_deref(), Some("mark tiles"));
    assert_eq!(painted, "1 1 2 .\n2 2 2 1\n2 . . 2\n");
    assert_eq!(filled, "1 1 2 .\n2 2 2 1\n2 2 2 2\n");
}

#[test]
fn a_kind_is_said_to_join_another_while_its_sides_are_marked_and_undone_as_one_deed() {
    let Some(mut driven) = Driven::over_tiles("tiles-joins") else {
        return;
    };

    for _ in 0..2 {
        driven.click_on("Add a kind of tile");
        driven.click_on("Tiles marked by hand");
    }

    let apart = driven.tilemap().kinds;

    driven.click_on("+kind");

    let joined = driven.tilemap().kinds;
    let undone = driven.document().can_undo().map(str::to_owned);

    driven.click_on("+kind");

    assert_eq!(apart, "kind\nkind-2\n");
    assert_eq!(joined, "kind\nkind-2 +kind\n");
    assert_eq!(undone.as_deref(), Some("join kinds of tile"));
    assert_eq!(driven.tilemap().kinds, apart);
}

#[test]
fn a_feel_laid_by_a_click_or_a_drag_over_the_palette_is_written_as_text_and_undone_as_one() {
    let Some(mut driven) = Driven::over_tiles("tiles-felt") else {
        return;
    };
    let begun = "platform 6-7\nslope 0.2 0.7 3\n";

    driven.says_how_its_tiles_feel(begun);
    driven.click_on("Say how each tile feels");
    driven.click_on("Lay a slope from 0 at its left to 0.5 at its right");
    driven.click(driven.over_the_tile(1, [0.0, 0.0]));
    driven.frame(&[]);

    let sloped = driven.tilemap().feels;
    let undone = driven.document().can_undo().map(str::to_owned);

    driven.click_on("Lay open");
    driven.drag(
        driven.over_the_tile(5, [0.0, 0.0]),
        driven.over_the_tile(7, [0.0, 0.0]),
    );
    driven.frame(&[]);

    let opened = driven.tilemap().feels;

    driven.press_with_control(Key::KeyZ);

    let undone_once = driven.tilemap().feels;

    driven.click_on("Lay whole");
    driven.click(driven.over_the_tile(1, [0.0, 0.0]));
    driven.frame(&[]);

    assert_eq!(sloped, format!("{begun}slope 0 0.5 1\n"));
    assert_eq!(undone.as_deref(), Some("say how tiles feel"));
    assert_eq!(opened, "slope 0.2 0.7 3\nslope 0 0.5 1\nopen 5-7\n");
    assert_eq!(undone_once, sloped);
    assert_eq!(driven.tilemap().feels, begun);
    assert_eq!(driven.editor.bench.tiling.stamp, Stamp::default());
}

#[test]
fn how_tiles_feel_that_makes_no_sense_is_said_and_never_thrown_away_by_a_click() {
    let Some(mut driven) = Driven::over_tiles("tiles-felt-as-nothing") else {
        return;
    };
    let begun = "platform 6\nsoft 4\n";

    driven.says_how_its_tiles_feel(begun);
    driven.click_on("Say how each tile feels");
    driven.click(driven.over_the_tile(5, [0.0, 0.0]));
    driven.frame(&[]);

    let warned = driven
        .said()
        .iter()
        .any(|said| said.starts_with("soft in line 2 of how a tilemap feels"));

    assert!(warned, "{:?}", driven.said());
    assert_eq!(driven.tilemap().feels, begun);
}

#[test]
fn a_kind_that_is_gone_is_said_in_the_bar_and_only_its_name_is_passed_over() {
    let Some(mut driven) = Driven::over_tiles("tiles-felt-as-one-gone") else {
        return;
    };

    driven.says_how_its_tiles_feel("platform 6\nopen moss 4\n");
    driven.click_on("Say how each tile feels");
    driven.click_on("Lay a ladder");
    driven.click(driven.over_the_tile(5, [0.0, 0.0]));
    driven.frame(&[]);

    let warned = driven.said().iter().any(|said| {
        *said == "moss in line 2 of how a tilemap feels is none of its kinds and is passed over"
    });

    assert!(warned, "{:?}", driven.said());
    assert_eq!(
        driven.tilemap().feels,
        "platform 6\nopen moss 4\nladder 5\n"
    );
}

#[test]
fn a_kind_renamed_or_taken_out_in_the_palette_leaves_every_tile_feeling_as_it_did_in_one_deed() {
    let Some(mut driven) = Driven::over_tiles("tiles-felt-by-kind") else {
        return;
    };
    let kinds = "planks 4 5 6\n";
    let begun = "platform planks\nopen 5\n";

    driven.says_of_its_tiles("kinds", kinds);
    driven.says_how_its_tiles_feel(begun);
    driven.click_on("planks");
    driven.writes_over("Name of the kind", "boards");
    driven.press(Key::Enter);
    driven.frame(&[]);

    let renamed = driven.tilemap();
    let deed = driven.document().can_undo().map(str::to_owned);

    driven.press_with_control(Key::KeyZ);

    let undone = driven.tilemap();

    driven.press_with(CONTROL_AND_SHIFT, Key::KeyZ);
    driven.click_on("Take out the kind");

    let taken_out = driven.tilemap();

    driven.press_with_control(Key::KeyZ);

    let back = driven.tilemap();

    assert_eq!(renamed.kinds, "boards 4 5 6\n");
    assert_eq!(renamed.feels, "platform boards\nopen 5\n");
    assert_eq!(deed.as_deref(), Some("rename a kind of tile"));
    assert_eq!([&*undone.kinds, &*undone.feels], [kinds, begun]);
    assert_eq!(
        [&*taken_out.kinds, &*taken_out.feels],
        ["", "platform 4 6\nopen 5\n"]
    );
    assert_eq!(back, renamed);
}

#[test]
fn every_feel_fits_beside_the_palette_in_any_window_at_any_scale() {
    let Some(mut driven) = Driven::over_tiles("tiles-felt-cut-short") else {
        return;
    };

    driven.says_how_its_tiles_feel("ladder 2\nceiling 1 0 3\n");
    driven.click_on("Say how each tile feels");

    for (size, scale) in WINDOWS {
        driven.frame_at(&[], size, scale);
        driven.frame_at(&[], size, scale);

        let cut_short = &driven.editor.face.cut_short;

        assert!(
            driven.finds("Tile 0").is_some()
                && driven
                    .finds("Lay a ceiling down by 0.5 at its left and 1 at its right")
                    .is_some(),
            "{:?} at {size:?} times {scale}",
            driven.said()
        );
        assert!(
            cut_short.is_empty(),
            "{cut_short:?} at {size:?} times {scale}"
        );
    }
}

#[test]
fn a_stroke_held_by_a_key_and_led_by_arrows_paints_as_a_drag_does_and_is_undone_as_one() {
    let Some(mut driven) = Driven::over_tiles("tiles-by-keys") else {
        return;
    };
    let nothing_held = Modifiers::default();

    driven.lays(Lay::Pencil, Stamp::one(Some(5)));
    driven.stands_with_the_brush_over(1, 1);

    assert_eq!(
        driven.stands_on(),
        "View, ground selected, the brush at column 2, row 2, tile 2"
    );

    driven.press(Key::ArrowLeft);
    driven.press(Key::ArrowDown);

    assert_eq!(driven.tiles(), BEGINS_AS);
    assert_eq!(
        driven.stands_on(),
        "View, ground selected, the brush at column 1, row 3, tile 2"
    );

    driven.keeps_pressed(nothing_held, Key::Space);
    driven.press(Key::ArrowRight);
    driven.press(Key::ArrowRight);
    driven.keeps_pressed(nothing_held, Key::Space);
    driven.press(Key::ArrowUp);

    assert_eq!(
        driven.stands_on(),
        "View, ground selected, the brush down at column 3, row 2, tile 5"
    );

    driven.lets_go_of(Key::Space);
    driven.press(Key::ArrowUp);

    assert_eq!(driven.tiles(), "1 1 2 .\n1 2 5 .\n5 5 5 1\n");
    assert_eq!(driven.document().can_undo(), Some("paint tiles"));

    driven.press(Key::Space);

    assert_eq!(driven.tiles(), "1 1 5 .\n1 2 5 .\n5 5 5 1\n");

    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.tiles(), "1 1 2 .\n1 2 5 .\n5 5 5 1\n");

    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.tiles(), BEGINS_AS);
    assert_eq!(driven.document().can_undo(), None);
}

#[test]
fn a_stroke_by_keys_is_given_up_by_escape_and_turned_round_by_control() {
    let Some(mut driven) = Driven::over_tiles("tiles-by-keys-given-up") else {
        return;
    };

    driven.lays(Lay::Pencil, Stamp::one(Some(6)));
    driven.stands_with_the_brush_over(3, 0);
    driven.press(Key::Space);

    assert_eq!(driven.tiles(), "1 1 2 6\n1 2 2 .\n2 . . 1\n");

    driven.lays(Lay::Rectangle, Stamp::one(Some(5)));
    driven.stands_with_the_brush_over(0, 0);

    for _ in 0..3 {
        driven.press(Key::ArrowLeft);
    }

    driven.keeps_pressed(Modifiers::default(), Key::Space);
    driven.press(Key::ArrowRight);
    driven.press(Key::ArrowDown);

    assert_eq!(driven.tiles(), "5 5 2 6\n5 5 2 .\n2 . . 1\n");

    driven.press(Key::Escape);
    driven.press(Key::ArrowDown);
    driven.lets_go_of(Key::Space);

    assert_eq!(driven.tiles(), "1 1 2 6\n1 2 2 .\n2 . . 1\n");
    assert_eq!(driven.document().can_redo(), None);
    assert_eq!(
        driven.stands_on(),
        "View, ground selected, the brush at column 2, row 3, no tile"
    );

    driven.press(Key::ArrowUp);
    driven.press(Key::ArrowUp);
    driven.keeps_pressed(CONTROL, Key::Space);
    driven.keeps_pressed(CONTROL, Key::ArrowLeft);
    driven.lets_go_of(Key::ArrowLeft);
    driven.lets_go_of(Key::Space);

    assert_eq!(driven.tiles(), ". . 2 6\n1 2 2 .\n2 . . 1\n");
    assert_eq!(driven.document().can_undo(), Some("clear a rectangle"));
}

#[test]
fn the_eye_goes_along_with_a_brush_led_out_of_sight_and_is_moved_by_control_while_one_is_held() {
    let Some(mut driven) = Driven::over_tiles("eye-with-the-brush") else {
        return;
    };

    driven.stands_with_the_brush_over(1, 1);

    let before = driven.view.position;

    driven.press(Key::ArrowRight);

    assert_eq!(driven.view.position, before);

    driven.press_with(CONTROL, Key::ArrowLeft);

    let panned = driven.view.position;

    assert!(panned.x < before.x);

    driven.press_with(SHIFT, Key::ArrowRight);

    assert_eq!(driven.view.position, before);

    for _ in 0..20 {
        driven.press(Key::ArrowRight);
    }

    assert!(driven.view.position.x > before.x + 5.0);
    assert_eq!(driven.view.position.y, before.y);
    assert_eq!(
        driven.stands_on(),
        "View, ground selected, the brush at column 23, row 2, past the edge of the map"
    );
}

#[test]
fn a_tile_taken_by_keys_in_the_palette_is_painted_with_once_enter_goes_to_the_view() {
    let Some(mut driven) = Driven::over_tiles("palette-to-view") else {
        return;
    };

    driven.view.position = DVec3::new(1.5, 0.5, 0.0);
    driven.asks_of("Tiles of the set", Action::Focus);
    driven.press(Key::Home);
    driven.press(Key::ArrowDown);
    driven.press(Key::ArrowRight);
    driven.press(Key::Enter);

    assert_eq!(
        driven.stands_on(),
        "View, ground selected, the brush at column 2, row 1, tile 1"
    );

    driven.press(Key::Space);

    assert_eq!(driven.tiles(), "1 5 2 .\n1 2 2 .\n2 . . 1\n");
}

#[test]
fn the_pointer_leads_the_brush_again_as_soon_as_it_moves_over_the_view() {
    let Some(mut driven) = Driven::over_tiles("pointer-leads-again") else {
        return;
    };

    driven.lays(Lay::Pencil, Stamp::one(Some(5)));
    driven.stands_with_the_brush_over(1, 1);
    driven.press(Key::ArrowRight);
    driven.lays_from([0, 0], [1, 0]);

    assert_eq!(driven.tiles(), "5 5 2 .\n1 2 2 .\n2 . . 1\n");
    assert_eq!(driven.document().can_undo(), Some("paint tiles"));

    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.tiles(), BEGINS_AS);
}

#[test]
fn a_feel_is_laid_by_a_key_where_one_stands_and_each_press_is_a_step_of_its_own() {
    let Some(mut driven) = Driven::over_tiles("feels-by-keys") else {
        return;
    };

    driven.click_on("Say how each tile feels");
    driven.click_on("Lay open");
    driven.asks_of("Tiles of the set", Action::Focus);
    driven.press(Key::Home);
    driven.press(Key::Space);
    driven.press(Key::ArrowRight);
    driven.press(Key::ArrowRight);
    driven.press(Key::Space);

    assert_eq!(driven.tilemap().feels, "open 0 2\n");
    assert_eq!(driven.stands_on(), "Tile 2, open");

    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.tilemap().feels, "open 0\n");

    driven.press(Key::Space);
    driven.press_with(SHIFT, Key::ArrowRight);

    assert_eq!(driven.tilemap().feels, "open 0 2-3\n");
}

#[test]
fn keys_turn_and_mirror_the_tile_in_hand_and_what_is_painted_is_undone_as_one() {
    let Some(mut driven) = Driven::over_tiles("tiles-turned") else {
        return;
    };

    driven.lays(Lay::Pencil, Stamp::one(Some(5)));
    driven.press(Key::BracketRight);
    driven.lays_from([0, 2], [0, 2]);

    assert_eq!(driven.tiles(), "1 1 2 .\n1 2 2 .\n5r . . 1\n");

    driven.press(Key::KeyM);
    driven.lays_from([1, 2], [1, 2]);
    driven.press(Key::BracketLeft);
    driven.press(Key::BracketLeft);
    driven.lays_from([2, 2], [2, 2]);

    assert_eq!(driven.tiles(), "1 1 2 .\n1 2 2 .\n5r 5ml 5mr 1\n");

    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.tiles(), "1 1 2 .\n1 2 2 .\n5r 5ml . 1\n");
}

#[test]
fn a_stamp_of_several_tiles_turns_as_a_whole() {
    let stamp = Stamp::of_the_set(8, [0, 0], [1, 0]).turned(Weave::Square, Turn::Right);

    assert_eq!(stamp.size(), [1, 2]);
    assert_eq!(
        [stamp.at([0, 0]), stamp.at([0, 1])],
        [0, 1].map(|number| Tile::new(number, Lie::AS_IT_IS.turned_right()))
    );
    assert_eq!(
        stamp.turned(Weave::Square, Turn::Left),
        Stamp::of_the_set(8, [0, 0], [1, 0])
    );

    let mirrored = Stamp::of_the_set(8, [0, 0], [1, 0]).turned(Weave::Square, Turn::Mirror);

    assert_eq!(
        [mirrored.at([0, 0]), mirrored.at([1, 0])],
        [1, 0].map(|number| Tile::new(number, Lie::AS_IT_IS.mirrored()))
    );
}

#[test]
fn the_picker_brings_how_a_tile_lies_and_the_bucket_lays_it_so() {
    let Some(mut driven) = Driven::over_tiles("tiles-picked-turned") else {
        return;
    };

    driven.says_of_its_tiles("tiles", "3m . .\n. . .\n");
    driven.lays(Lay::Pick, Stamp::default());
    driven.lays_from([0, 0], [0, 0]);

    assert_eq!(
        driven.editor.bench.tiling.stamp.at([0, 0]),
        Tile::new(3, Lie::AS_IT_IS.mirrored())
    );

    driven.editor.bench.tiling.does = Lay::Fill;
    driven.lays_from([1, 0], [1, 0]);

    assert_eq!(driven.tiles(), "3m 3m 3m\n3m 3m 3m\n");
}

#[test]
fn the_brush_bar_turns_the_chosen_tile_by_buttons_that_say_what_they_do() {
    let Some(mut driven) = Driven::over_tiles("tiles-turn-buttons") else {
        return;
    };

    driven.lays(Lay::Pencil, Stamp::one(Some(5)));
    driven.asks_of(Turn::Mirror.said(), Action::Click);
    driven.frame(&[]);

    assert_eq!(
        driven.editor.bench.tiling.stamp.at([0, 0]),
        Tile::new(5, Lie::AS_IT_IS.mirrored())
    );
}

#[test]
fn a_held_tilemap_is_not_painted_and_says_why() {
    let Some(mut driven) = Driven::over_tiles("tiles-held") else {
        return;
    };

    driven
        .editor
        .bench
        .kept_back
        .turns_held(&[id("ground")].into());
    driven.lays(Lay::Pencil, Stamp::one(Some(5)));
    driven.lays_from([0, 2], [3, 2]);

    assert_eq!(driven.tiles(), BEGINS_AS);
    assert!(
        driven
            .said()
            .iter()
            .any(|said| said.contains("is held in place"))
    );
}
