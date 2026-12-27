use std::{
    fs, slice,
    sync::Arc,
    time::{Duration, Instant},
};

use egui::{Pos2, Rect, accesskit::Action, pos2, vec2};
use laurus_asset::Plain;
use laurus_platform::{Button, Event, Key, Modifiers, Press, Size};
use laurus_runtime::as_png;
use laurus_scene::{
    Id, MaterialFile, Value,
    nodes::{A_SOCKET, FILE, HEAD, HOLDS, Node, Nodes, OFFERED, Said, Sort, USUAL},
};

use super::{
    CONTROL, Driven, aloud::one_that_starts, button, dropped::dropped, id, looks::WINDOWS, moved,
};
use crate::{
    bench::{Ask, CODE},
    coding::Known,
    panels::{
        canvas::adding::SOUGHT,
        inspector::material::OPENS_ITS_NODES,
        nodes::{
            GOES_BACK, MAKES_IT_OF_NODES, SHOWS_THE_SLANG, TAKES_IT_OVER, TAKES_IT_OVER_NOW,
            side::wires_to,
        },
    },
};

const STONE: &str = "materials/stone.toml";
const PLAIN: &str = "materials/plain.toml";
const SAID_OF_PLAIN: &str =
    "laurus = \"material\"\nversion = 1\n\ncolour = [0.2, 0.4, 0.1]\nroughness = 0.3\n";
const SAID_OF_STONE: &str = r#"laurus = "material"
version = 1

[nodes.wear]
is = "number"
lies = [0.0, 0.0]
usual = 0.4
offered = true

[nodes.moss]
is = "colour"
lies = [0.0, 160.0]
usual = [0.1, 0.3, 0.05]

[nodes.look]
is = "surface"
lies = [248.0, 0.0]
colour = "moss"

[nodes.end]
is = "end"
lies = [496.0, 0.0]
surface = "look"
"#;
const A_BALL: &str = "laurus = \"scene\"
version = 1

[entities.stone]
model = { file = \"models/stone.glb\", wears = \"materials/stone.toml\" }

[entities.view]
place.at = [0.0, 1.0, 6.0]
view = {}
";
const ROUGHNESS: usize = 2;
const WIDE: f32 = 192.0;
const LONGEST_TO_COMPILE: Duration = Duration::from_secs(60);
const SHIFT: Modifiers = Modifiers {
    control: false,
    shift: true,
    alt: false,
    logo: false,
};
const CONTROL_AND_SHIFT: Modifiers = Modifiers {
    control: true,
    ..SHIFT
};

fn a_png(encoded: [f32; 3]) -> Vec<u8> {
    let [red, green, blue] = encoded;
    let size = Size {
        width: 8,
        height: 8,
    };

    as_png(&[[red, green, blue, 1.0]; 64], size, false).expect("a picture")
}

impl Driven {
    fn with_a_stone(named: &str) -> Option<Self> {
        let mut driven = Self::in_a_project(named)?;

        let game = driven.folder.join("game");
        let scene = game.join("scenes/scene.toml");

        fs::create_dir_all(game.join("materials")).expect("a folder");
        fs::create_dir_all(game.join("models")).expect("a folder");
        fs::write(game.join(STONE), SAID_OF_STONE).expect("a material");
        fs::write(game.join(PLAIN), SAID_OF_PLAIN).expect("a material");
        fs::write(game.join("models/stone.glb"), Plain::Ball.as_glb()).expect("a model");
        fs::write(&scene, A_BALL).expect("a scene");

        driven.opens(&scene);
        driven.stage.wait_for_what_is_coming();
        driven.editor.bench.files.look_again();
        driven.until("the material among the files", |driven| {
            let mut all = driven.editor.bench.files.all();

            all.any(|found| found.file == STONE)
        });
        driven.opens_the_nodes_of(STONE);

        Some(driven)
    }

    fn opens_the_nodes_of(&mut self, file: &str) {
        self.editor.bench.asks.push(Ask::OpenNodes(file.to_owned()));

        for _ in 0..4 {
            self.frame(&[]);
        }
    }

    fn takes_the_stone_over_as_slang(&mut self) {
        self.asks_of(SHOWS_THE_SLANG, Action::Click);
        self.asks_of(TAKES_IT_OVER, Action::Click);

        let goes_on = self.finds(TAKES_IT_OVER_NOW).expect("a button");

        self.click(goes_on);
        self.frame(&[]);
    }

    fn stone(&self) -> &MaterialFile {
        self.document().material(STONE).expect("a material")
    }

    fn nodes(&self) -> &Nodes {
        self.stone().nodes().expect("nodes")
    }

    fn a_node(&self, word: &str) -> &Node {
        self.nodes()
            .get(&id(word))
            .unwrap_or_else(|| panic!("{word} is not among {:?}", self.nodes().each.keys()))
    }

    fn wire(&self, word: &str, socket: &str) -> Option<String> {
        self.a_node(word).wire(socket).map(ToString::to_string)
    }

    fn boxed(&mut self, word: &str) -> Rect {
        let told = self.reads();
        let (_, node) = one_that_starts(&told, &format!("{word}, "));
        let bounds = node.bounds().expect("bounds");

        Rect::from_min_max(
            pos2(bounds.x0 as f32, bounds.y0 as f32),
            pos2(bounds.x1 as f32, bounds.y1 as f32),
        )
    }

    fn plug(&mut self, word: &str, (row, is_given): (usize, bool)) -> Pos2 {
        let boxed = self.boxed(word);
        let zoom = boxed.width() / WIDE;
        let down = (HEAD as f32 + A_SOCKET as f32 * (row as f32 + 0.5)) * zoom;

        pos2(
            if is_given {
                boxed.right()
            } else {
                boxed.left()
            },
            boxed.top() + down,
        )
    }

    fn head_of(&mut self, word: &str) -> Pos2 {
        let boxed = self.boxed(word);

        boxed.min + vec2(boxed.width() * 0.6, 12.0)
    }

    fn stands_on_the_canvas(&mut self) {
        let boxed = self.boxed("end");

        self.click(boxed.center_bottom() + vec2(0.0, 60.0));
        self.frame(&[]);

        assert!(self.editor.bench.noding.is_worked_in);
        assert!(self.editor.bench.noding.picked.chosen.is_empty());
    }

    fn undoes(&mut self) {
        self.press_with_control(Key::KeyZ);
    }

    fn until_it_compiled(&mut self) {
        let began = Instant::now();

        loop {
            self.frame(&[]);

            let is_known = self
                .editor
                .bench
                .code_of(STONE)
                .is_some_and(|known| known.worked.is_some());

            if is_known && !self.editor.bench.is_looking_at_code() {
                return;
            }

            assert!(began.elapsed() < LONGEST_TO_COMPILE, "it never compiled");
        }
    }
}

#[test]
fn a_node_is_made_joined_moved_cut_and_deleted_with_the_pointer_and_each_is_undone() {
    let Some(mut driven) = Driven::with_a_stone("nodes-pointer") else {
        return;
    };

    let before = driven.stone().clone();

    let from = driven.plug("wear", (0, true));
    let to = driven.plug("look", (ROUGHNESS, false));

    driven.drag(from, to);
    driven.frame(&[]);

    assert_eq!(driven.wire("look", "roughness").as_deref(), Some("wear"));
    assert_eq!(driven.document().can_undo(), Some("join nodes"));

    let grip = driven.head_of("wear");

    driven.drag(grip, grip + vec2(-40.0, 24.0));
    driven.frame(&[]);

    let [x, y] = driven.a_node("wear").lies.expect("a place");

    assert!(x < 0.0 && y > 0.0, "{x} {y}");
    assert_eq!([x % 8.0, y % 8.0], [0.0, 0.0], "it snaps to the grid");
    assert_eq!(driven.document().can_undo(), Some("move nodes"));

    let taken = driven.plug("look", (ROUGHNESS, false));
    let nowhere = driven.boxed("end").center_bottom() + vec2(0.0, 80.0);

    driven.drag(taken, nowhere);
    driven.frame(&[]);

    assert_eq!(driven.wire("look", "roughness"), None);
    assert_eq!(driven.document().can_undo(), Some("cut a wire"));
    assert!(driven.editor.bench.noding.adding.is_some());

    driven.press(Key::Escape);

    assert!(driven.editor.bench.noding.adding.is_none());

    let free = driven.plug("wear", (0, true));

    driven.drag(free, nowhere);
    driven.frame(&[]);
    driven.types("remap");
    driven.press(Key::Enter);
    driven.frame(&[]);

    assert_eq!(driven.a_node("remap").is, Sort::Remap);
    assert_eq!(driven.wire("remap", "value").as_deref(), Some("wear"));
    assert_eq!(driven.document().can_undo(), Some("add a node"));

    driven.frame(&[]);
    driven.press(Key::Delete);

    assert!(driven.nodes().get(&id("remap")).is_none());

    for undoes in [
        "delete nodes",
        "add a node",
        "cut a wire",
        "move nodes",
        "join nodes",
    ] {
        assert_eq!(driven.document().can_undo(), Some(undoes));

        driven.undoes();
    }

    assert_eq!(driven.stone(), &before);
}

#[test]
fn nodes_are_worked_on_by_keys_alone() {
    let Some(mut driven) = Driven::with_a_stone("nodes-keys") else {
        return;
    };

    driven.stands_on_the_canvas();

    let before = driven.stone().clone();

    driven.press(Key::KeyA);
    driven.frame(&[]);
    driven.types("cells");
    driven.press(Key::Enter);
    driven.frame(&[]);
    driven.frame(&[]);

    assert_eq!(driven.a_node("cells").is, Sort::Cells);
    assert_eq!(
        driven.editor.bench.noding.picked.foremost,
        Some(id("cells"))
    );
    assert!(
        driven.editor.bench.noding.is_worked_in,
        "the canvas is stood on again"
    );

    let lies = driven.a_node("cells").lies.expect("a place");

    driven.press_with(CONTROL, Key::ArrowRight);

    let moved = driven.a_node("cells").lies.expect("a place");

    assert!(moved[0] > lies[0], "{lies:?} {moved:?}");

    driven.press_with_control(Key::KeyD);

    assert_eq!(driven.nodes().count(), 6);
    assert_eq!(driven.editor.bench.noding.picked.chosen.len(), 1);

    driven.press_with_control(Key::KeyA);

    assert_eq!(driven.editor.bench.noding.picked.chosen.len(), 6);

    driven.editor.bench.noding.chooses(&id("wear"), false);
    driven.editor.bench.noding.chooses(&id("moss"), true);
    driven.press_with_control(Key::KeyG);

    let group = driven
        .editor
        .bench
        .noding
        .picked
        .foremost
        .clone()
        .expect("a group");

    assert_eq!(driven.a_node(group.as_str()).is, Sort::Group);
    assert_eq!(driven.nodes().count(), 8);

    driven.press(Key::Enter);
    driven.frame(&[]);

    assert_eq!(driven.editor.bench.noding.within, slice::from_ref(&group));

    driven.press(Key::Backspace);
    driven.frame(&[]);

    assert_eq!(driven.editor.bench.noding.within, []);
    assert_eq!(driven.editor.bench.noding.picked.foremost, Some(group));

    driven.press_with(CONTROL_AND_SHIFT, Key::KeyG);

    assert_eq!(
        driven.a_node("wear").text(OFFERED),
        "",
        "it is out of the group"
    );

    while driven.document().can_undo().is_some() {
        driven.undoes();
    }

    assert_eq!(driven.stone(), &before);
}

#[test]
fn a_wire_is_joined_and_cut_without_a_pointer_and_heard_by_a_screen_reader() {
    let Some(mut driven) = Driven::with_a_stone("nodes-aloud") else {
        return;
    };

    let told = driven.reads();
    let (_, look) = one_that_starts(&told, "look, Surface");
    let said = look.label().expect("a name").to_owned();

    assert!(said.contains("Colour from moss"), "{said}");
    assert!(said.contains("Roughness 0.6"), "{said}");

    let (_, wear) = one_that_starts(&told, "wear, Number");

    assert!(
        wear.label()
            .is_some_and(|said| said.ends_with("nothing worn reads it"))
    );

    driven.asks_of("look, Surface", Action::Click);

    assert_eq!(driven.editor.bench.noding.picked.foremost, Some(id("look")));

    driven.asks_of(&wires_to("Roughness"), Action::Click);
    driven.asks_of("wear, a number", Action::Click);

    assert_eq!(driven.wire("look", "roughness").as_deref(), Some("wear"));

    driven.asks_of(&wires_to("Roughness"), Action::Click);
    driven.asks_of("Nothing", Action::Click);

    assert_eq!(driven.wire("look", "roughness"), None);

    driven.asks_of("Add a node", Action::Click);

    let told = driven.reads();

    one_that_starts(&told, SOUGHT);
    driven.types("noise");

    let told = driven.reads();
    let (_, noise) = one_that_starts(&told, "Noise, ");

    assert!(
        noise
            .label()
            .is_some_and(|said| said.contains("Soft patches"))
    );
}

#[test]
fn every_stop_of_the_nodes_has_a_name() {
    let Some(mut driven) = Driven::with_a_stone("nodes-stops") else {
        return;
    };

    driven.editor.bench.noding.chooses(&id("look"), false);
    driven.stops_only_at_what_has_a_name("the nodes");
}

#[test]
fn a_ring_and_a_wrong_wire_are_refused_and_what_a_file_says_wrongly_is_told_at_its_node() {
    let Some(mut driven) = Driven::with_a_stone("nodes-faults") else {
        return;
    };

    let before = driven.stone().clone();

    let from = driven.plug("look", (0, true));
    let to = driven.plug("look", (ROUGHNESS, false));

    driven.drag(from, to);
    driven.frame(&[]);

    assert_eq!(driven.stone(), &before);

    let wrong = SAID_OF_STONE.replace("colour = \"moss\"", "colour = \"mosss\"");

    fs::write(driven.folder.join("game").join(STONE), wrong).expect("a material");
    driven.until("the file is taken in", |driven| {
        driven.wire("look", "colour").as_deref() == Some("mosss")
    });

    let told = driven.reads();
    let (_, look) = one_that_starts(&told, "look, Surface");

    assert!(
        look.label()
            .is_some_and(|said| said.contains("wrong: ") && said.contains("mosss"))
    );
}

#[test]
fn a_changed_number_is_worn_without_compiling_and_a_changed_wire_with_it() {
    let Some(mut driven) = Driven::with_a_stone("nodes-number") else {
        return;
    };

    driven.until_it_compiled();

    let came = driven.editor.bench.code_of(STONE).expect("known").clone();

    driven.editor.bench.has_a_node_say(
        &id("moss"),
        USUAL,
        Some(Value::Three([0.8, 0.1, 0.1]).into()),
        None,
    );
    driven.frame(&[]);

    assert!(!driven.editor.bench.is_looking_at_code());

    driven.frame(&[]);

    let worked = |known: &Known| known.worked.clone().expect("it is worked out");
    let goes_on = driven.editor.bench.code_of(STONE).expect("known");

    assert!(Arc::ptr_eq(&worked(goes_on), &worked(&came)));

    driven.editor.bench.joins_nodes(
        (id("wear"), "value".to_owned()),
        (&id("look"), Some("metal")),
    );
    driven.frame(&[]);

    assert!(driven.editor.bench.is_looking_at_code());

    driven.until_it_compiled();
}

#[test]
fn a_picture_dropped_or_pasted_becomes_a_node_with_what_it_holds_guessed() {
    let Some(mut driven) = Driven::with_a_stone("nodes-pictures") else {
        return;
    };

    let rough = driven.elsewhere("bark_Roughness.png", &a_png([0.2; 3]));
    let nowhere = driven.boxed("end").center_bottom() + vec2(0.0, 60.0);

    driven.frame(&[dropped(nowhere, &[&rough])]);
    driven.until("it is a node", |driven| driven.nodes().count() == 5);

    let brought = driven
        .editor
        .bench
        .noding
        .picked
        .foremost
        .clone()
        .expect("a node");
    let node = driven.a_node(brought.as_str());

    assert_eq!(node.is, Sort::Picture);
    assert_eq!(node.text(HOLDS), "data");
    assert!(node.text(FILE).ends_with("bark_Roughness.png"));

    driven.stands_on_the_canvas();
    driven.picture_pasted = Some(a_png([0.5, 0.5, 0.98]));
    driven.frame(&[]);
    driven.frame(&[]);

    let pasted = driven
        .editor
        .bench
        .noding
        .picked
        .foremost
        .clone()
        .expect("a node");
    let node = driven.a_node(pasted.as_str()).clone();

    assert_eq!(driven.nodes().count(), 6);
    assert_eq!(node.text(HOLDS), "relief");
    assert!(driven.folder.join("game").join(node.text(FILE)).is_file());

    driven
        .editor
        .bench
        .has_a_node_say(&pasted, HOLDS, Some("colour".into()), None);

    assert_eq!(driven.a_node(pasted.as_str()).text(HOLDS), "colour");

    driven.undoes();
    driven.undoes();

    assert_eq!(driven.nodes().count(), 5);

    driven.editor.bench.noding.is_worked_in = false;
    driven.picture_pasted = Some(b"no picture".to_vec());
    driven.frame(&[]);

    assert_eq!(driven.nodes().count(), 5);
}

#[test]
fn what_is_copied_among_nodes_is_pasted_among_those_of_another_material() {
    let Some(mut driven) = Driven::with_a_stone("nodes-copied") else {
        return;
    };

    driven.stands_on_the_canvas();
    driven.editor.bench.noding.chooses(&id("moss"), false);
    driven.editor.bench.noding.chooses(&id("look"), true);

    let copied = driven
        .editor
        .bench
        .copies_the_chosen_nodes()
        .expect("nodes");

    driven.pasted = Some(copied);
    driven.frame(&[]);

    assert_eq!(driven.nodes().count(), 6);
    assert_eq!(driven.wire("look-2", "colour").as_deref(), Some("moss-2"));

    driven.pasted = Some("a poem".to_owned());
    driven.frame(&[]);

    assert_eq!(driven.nodes().count(), 6);
}

#[test]
fn a_material_is_read_as_slang_taken_over_undone_and_taken_back_to_its_nodes() {
    let Some(mut driven) = Driven::with_a_stone("nodes-slang") else {
        return;
    };

    let before = driven.stone().clone();

    driven.asks_of(SHOWS_THE_SLANG, Action::Click);

    assert!(
        driven
            .said()
            .iter()
            .any(|said| said.contains("Surface surfaceAt"))
    );
    assert_eq!(driven.stone(), &before);

    driven.asks_of(TAKES_IT_OVER, Action::Click);

    assert_eq!(driven.stone(), &before, "it is asked first");

    let told = driven.reads();
    let (_, goes_on) = one_that_starts(&told, TAKES_IT_OVER_NOW);

    assert_eq!(goes_on.label(), Some(TAKES_IT_OVER_NOW));

    let asked = driven.finds("Leave it of nodes").expect("a word before");

    driven.click(asked);
    driven.frame(&[]);

    assert_eq!(driven.stone(), &before);

    driven.asks_of(TAKES_IT_OVER, Action::Click);

    let goes_on = driven.finds(TAKES_IT_OVER_NOW).expect("a button");

    driven.click(goes_on);
    driven.frame(&[]);

    let code = driven.stone().table()[CODE]
        .as_str()
        .expect("its code")
        .to_owned();
    let written =
        fs::read_to_string(driven.folder.join("game").join(&code)).expect("what is written");

    assert_eq!(code, "materials/stone.slang");
    assert!(written.contains("float wear"), "{written}");
    assert!(!driven.stone().is_of_its_nodes());
    assert_eq!(driven.stone().nodes(), before.nodes());
    assert_eq!(
        driven.document().can_undo(),
        Some("go on with a material in Slang")
    );

    driven.undoes();

    assert_eq!(driven.stone(), &before);

    driven.press_with_control(Key::KeyY);
    driven.opens_the_nodes_of(STONE);
    driven.click_on(GOES_BACK);

    assert_eq!(driven.stone(), &before);
}

#[test]
fn slang_is_shown_as_nodes_in_one_deed_and_goes_back_to_nodes_it_was_told_from() {
    let Some(mut driven) = Driven::with_a_stone("nodes-shown") else {
        return;
    };

    let before = driven.stone().clone();

    driven.takes_the_stone_over_as_slang();

    let code = driven.folder.join("game/materials/stone.slang");

    driven.opens_the_nodes_of(STONE);
    driven.editor.bench.asks_to_show_it_as_nodes(STONE);
    driven.frame(&[]);

    assert_eq!(driven.stone(), &before);

    driven.undoes();

    let in_slang = driven.stone().written();

    fs::write(
        &code,
        "import laurus;\n\nstruct Properties {};\n\nSurface surfaceAt(Place place, Properties my)\n{\n    \
         Surface surface = Surface(place);\n\n    surface.roughness = frac(place.spot.at.x);\n\n    return surface;\n}\n",
    )
    .expect("a text");
    driven.editor.bench.asks_to_show_it_as_nodes(STONE);
    driven.frame(&[]);

    assert!(!driven.stone().table().contains_key(CODE));
    assert!(
        driven
            .nodes()
            .each
            .values()
            .any(|node| node.is == Sort::Surface)
    );
    assert_ne!(driven.stone().nodes(), before.nodes());
    assert_eq!(
        driven.document().can_undo(),
        Some("show a material as nodes")
    );
    assert!(code.is_file());

    driven.undoes();

    assert_eq!(driven.stone().written(), in_slang);
}

#[test]
fn slang_that_does_not_compile_is_not_shown_as_nodes_and_is_said() {
    let Some(mut driven) = Driven::with_a_stone("nodes-broken") else {
        return;
    };

    driven.takes_the_stone_over_as_slang();

    let taken_over = driven.stone().clone();

    fs::write(
        driven.folder.join("game/materials/stone.slang"),
        "import laurus;\nstruct Properties {};\nSurface surfaceAt(Place place, Properties my) { return nothing; }\n",
    )
    .expect("a text");
    driven.opens_the_nodes_of(STONE);

    let shown = driven.editor.bench.shows_it_as_nodes(STONE);

    assert!(shown.is_none(), "{shown:?}");
    assert_eq!(driven.stone(), &taken_over);
}

#[test]
fn a_plain_material_is_made_of_nodes_that_give_what_it_said() {
    let Some(mut driven) = Driven::with_a_stone("nodes-begun") else {
        return;
    };

    driven.opens_the_nodes_of(PLAIN);
    driven.click_on(MAKES_IT_OF_NODES);

    let plain = driven.document().material(PLAIN).expect("a material");
    let nodes = plain.nodes().expect("nodes");
    let surface = nodes
        .each
        .values()
        .find(|node| node.is == Sort::Surface)
        .expect("a surface");

    assert!(plain.is_of_its_nodes());
    assert!(!plain.table().contains_key("roughness"));
    assert_eq!(
        surface.says.get("roughness"),
        Some(&Said::Value(Value::Number(0.3)))
    );
    assert_eq!(
        driven.document().can_undo(),
        Some("make a material of nodes")
    );
}

#[test]
fn what_a_node_offers_is_a_row_of_the_material_and_changes_the_node() {
    let Some(mut driven) = Driven::with_a_stone("nodes-offered") else {
        return;
    };

    driven.editor.bench.joins_nodes(
        (id("wear"), "value".to_owned()),
        (&id("look"), Some("roughness")),
    );
    driven.until_it_compiled();
    driven
        .editor
        .bench
        .asks
        .push(Ask::OpenMaterial(STONE.to_owned()));
    driven.until("what is offered", |driven| driven.said().contains(&"Wear"));

    assert!(driven.said().contains(&OPENS_ITS_NODES));
    assert!(
        !driven
            .said()
            .iter()
            .any(|said| said.to_lowercase().contains("held")),
        "{:?}",
        driven.said()
    );

    driven
        .editor
        .bench
        .has_the_code_given(STONE, "wear", Some(&Value::Number(0.9)), None);

    assert_eq!(
        driven.a_node("wear").says.get(USUAL),
        Some(&Said::Value(Value::Number(0.9)))
    );
    assert!(driven.stone().values().is_empty());
}

#[test]
fn a_node_called_anew_takes_its_wires_with_it() {
    let Some(mut driven) = Driven::with_a_stone("nodes-named") else {
        return;
    };

    driven.editor.bench.calls_a_node(&id("moss"), "lichen");

    assert_eq!(driven.wire("look", "colour").as_deref(), Some("lichen"));
    assert_eq!(
        driven.editor.bench.noding.picked.foremost,
        Some(id("lichen"))
    );

    driven.editor.bench.calls_a_node(&id("lichen"), "look");

    assert_eq!(driven.wire("look", "colour").as_deref(), Some("lichen"));
}

#[test]
fn what_is_framed_with_shift_is_chosen() {
    let Some(mut driven) = Driven::with_a_stone("nodes-framed") else {
        return;
    };

    let wear = driven.boxed("wear");
    let moss = driven.boxed("moss");
    let corner = wear.left_top() - vec2(12.0, 12.0);
    let across = moss.right_center();

    driven.frame(&[moved(corner), Event::Modified(SHIFT)]);
    driven.frame(&[button(Button::Left, Press::Pressed)]);
    driven.frame(&[moved(corner.lerp(across, 0.5))]);
    driven.frame(&[moved(across)]);
    driven.frame(&[button(Button::Left, Press::Released)]);
    driven.frame(&[Event::Modified(Modifiers::default())]);

    let chosen: Vec<&Id> = driven.editor.bench.noding.picked.chosen.iter().collect();

    assert_eq!(chosen, [&id("moss"), &id("wear")]);
}

#[test]
fn the_nodes_are_drawn_in_every_window_with_nothing_cut_short() {
    let Some(mut driven) = Driven::with_a_stone("nodes-windows") else {
        return;
    };

    driven.editor.bench.noding.chooses(&id("look"), false);

    for (size, scale) in WINDOWS {
        for _ in 0..3 {
            driven.frame_at(&[], size, scale);
        }

        let cut_short = &driven.editor.face.cut_short;

        assert!(driven.editor.panels.nodes.is_shown);
        assert!(
            cut_short.is_empty(),
            "{cut_short:?} at {size:?} times {scale}"
        );
    }
}

#[test]
fn nothing_of_the_world_shows_between_the_panes_while_a_tab_is_before_the_view() {
    let Some(mut driven) = Driven::with_a_stone("nodes-gaps") else {
        return;
    };
    let (size, scale) = WINDOWS[0];

    driven.frame_at(&[], size, scale);
    driven.frame_at(&[], size, scale);

    let [wide, high] = [size.width, size.height].map(|side| side as f32 / scale);

    let across = |step: u32| pos2(wide * (step as f32 + 0.5) / 400.0, high * 0.5);
    let is_covered = |at: Pos2| {
        let covered = &driven.editor.face.covered;

        covered.iter().any(|plate| plate.contains(at))
    };

    assert!(driven.editor.panels.nodes.is_shown);
    assert!(!driven.editor.panels.viewport.is_shown);

    for at in (0..400).map(across) {
        assert!(is_covered(at), "the world is seen at {at:?}");
    }
}
