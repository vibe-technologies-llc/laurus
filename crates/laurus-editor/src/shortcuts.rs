use egui::{Event as Heard, Key as Pressed, Modifiers, Ui};

use crate::{
    aloud,
    bench::{Ask, Bench},
    commands::{
        BACK_TO_THE_RUN, Command, FOLLOWS_SURFACES, FRAME_BACK, FRAME_ON, GOES_BACK, INTO_THE_CALL,
        LAST_THAT_HAPPENED, NEXT_THAT_HAPPENED, OUT_OF_THE_CALL, SEARCHES_IN_SCRIPTS, SET_DOWN,
        SET_DOWN_ON_THE_SLOPE, STEP_BACK, STEP_ON, STOPS_HERE, STOPS_HERE_ONLY_IF,
        TO_THE_NEXT_LINE,
    },
    dock::workspaces::Workspace,
    document::Toward,
    handles::Tool,
    memory::PLACE_KEYS,
    outlining::removes_the_chosen_corner,
    panels::{rooms, shaping as brushes, tiling as tiles},
    settings::TOOLS,
    tiling::tiles_are_chosen,
};

pub type Does = (&'static str, &'static str);

pub const HELD: [(&str, &[Does]); 10] = [
    (
        "The view, once Tab stops at it",
        &[
            ("Turn the eye", "Arrows"),
            ("Slide the eye", "Shift and arrows"),
            ("Go forwards and back", "Page Up, Page Down"),
            ("Go nearer and further", "+, -"),
            ("Move what is selected", "Ctrl and arrows"),
            ("Drag it along surfaces", "Shift, held"),
            (
                "Choose the next corner of an outline, or the one before",
                "., ,",
            ),
            ("Add a corner after the one chosen", "A"),
            ("Move the corner chosen", "Ctrl and arrows"),
            ("Take it out, or let it go", "Delete, Escape"),
            ("Lead a brush held over tiles or a terrain", "Arrows"),
            ("Paint or shape where it is led", "Space, held"),
            ("Turn the eye while a brush is held", "Ctrl and arrows"),
            ("Give a stroke up", "Escape"),
            ("Lead where a block is drawn", "Arrows"),
            ("Draw its footprint, or cut an opening", "Space, held"),
            ("Raise it, and let it be", "Arrows, Space"),
            ("Stretch the block selected that way", "Ctrl and arrows"),
            ("Push that side of it in", "Ctrl, Shift and arrows"),
            ("Raise and lower its top", "Ctrl and Page Up, Page Down"),
            ("Slide an opening along its wall", "Ctrl, Left and Right"),
            ("Raise and lower the top of an opening", "Ctrl, Up and Down"),
            ("Widen and narrow an opening", "Ctrl, Shift, Left and Right"),
            ("Paint with the tile stood on", "Enter"),
            ("Turn the brush of tiles, or mirror it", "[, ], M"),
            (
                "Move what is selected in the game that plays",
                "Ctrl and arrows",
            ),
            ("Go into the game that plays", "Enter"),
            ("Come out of it, and then stop it", "Escape"),
            ("Hold it still, or let it go on", "Ctrl+F5"),
            ("Lead it on by one step", "Ctrl+Shift+F5"),
            ("Have one more join it", "Shift+F5"),
            ("Go a step back and on in the run, once held", "F7, F8"),
            ("Go a frame back and on", "Shift+F7, Shift+F8"),
            (
                "Go to the last and next thing that happened",
                "Ctrl+F7, Ctrl+F8",
            ),
            ("Go back to where the game stands", "Ctrl+Shift+F8"),
            ("Give the keys to the next player", "F4"),
        ],
    ),
    (
        "Places of the eye",
        &[
            ("Go to the place kept under a number", "Alt+1 to 9"),
            ("Keep this place under a number", "Alt+Shift+1 to 9"),
        ],
    ),
    (
        "A pane, once F6 stops at it",
        &[
            ("Go to the next pane, or the one before", "F6, Shift+F6"),
            ("Move its edge", "Shift and arrows"),
            ("Carry it among the tabs that way", "Ctrl and arrows"),
            ("Part it to that side", "Ctrl, Shift and arrows"),
            ("Move its tab along", "Ctrl and Page Up, Page Down"),
        ],
    ),
    (
        "The curves of a timeline or a clip, once Tab stops at them",
        &[
            ("Go to the key before or after", "Left, Right, Home, End"),
            ("Go to another axis", "Up, Down"),
            (
                "Go to a handle, and on to the next",
                "Shift, Left and Right",
            ),
            ("Move the key or the handle", "Ctrl and arrows"),
            ("Move it finely", "Ctrl, Shift and arrows"),
            ("Add a key after the one chosen", "A"),
            ("Stand at the moment of the key", "Enter"),
            ("Draw the time larger or smaller", "+, -"),
            ("Draw the values larger or smaller", "Page Up, Page Down"),
            ("Fit the values", "F"),
            ("Give a drag up", "Escape"),
        ],
    ),
    (
        "The files, once Tab stops at them",
        &[
            ("Go to the file that way", "Arrows"),
            ("Open it, or place it", "Enter"),
            ("Go to the folder above", "Backspace"),
            ("Delete it, asking first", "Delete"),
            ("Duplicate it beside itself", "Ctrl+D"),
        ],
    ),
    (
        "The nodes of a material or an effect, once Tab stops at them",
        &[
            ("Go to the node that way", "Arrows"),
            ("Choose more on the way", "Shift and arrows"),
            ("Move what is chosen", "Ctrl and arrows"),
            ("Search for a node and add it", "A, Space"),
            ("Choose all", "Ctrl+A"),
            (
                "Copy, cut and paste, a picture too",
                "Ctrl+C, Ctrl+X, Ctrl+V",
            ),
            ("Duplicate", "Ctrl+D"),
            ("Group", "Ctrl+G"),
            ("Take the group apart", "Ctrl+Shift+G"),
            ("Go into the group, and out of it", "Enter, Backspace"),
            ("Delete", "Delete"),
            ("Fit it in the view", "F"),
            ("Go nearer and further", "+, -"),
        ],
    ),
    (
        "The nodes of a story, once Tab stops at them",
        &[
            ("Go to the node that way", "Arrows"),
            ("Choose more on the way", "Shift and arrows"),
            ("Move what is chosen", "Ctrl and arrows"),
            ("Add one that the node stood on leads to", "A, Space"),
            ("Open the cutscene or the story it goes on in", "Enter"),
            ("Begin the story at it", "B"),
            ("Choose all", "Ctrl+A"),
            ("Copy, cut and paste", "Ctrl+C, Ctrl+X, Ctrl+V"),
            ("Duplicate", "Ctrl+D"),
            ("Delete", "Delete"),
            ("Fit it in the view", "F"),
            ("Go nearer and further", "+, -"),
        ],
    ),
    (
        "The stops of a node, once Tab stops at them",
        &[
            ("Go to the stop beside", "Left, Right"),
            ("Move the stop", "Ctrl and arrows"),
            ("Add one after it", "Enter"),
            ("Remove it", "Delete"),
        ],
    ),
    (
        "The effect that plays, once Tab stops at it",
        &[
            ("Turn it", "Arrows"),
            ("Go nearer and further", "+, -"),
            ("See all of it", "Home"),
            ("Hold it still, and let it play", "Enter"),
        ],
    ),
    (
        "A script, and the game that stands still in it",
        &[
            ("Search and replace in it", "Ctrl+F, Ctrl+H"),
            ("Go to a line by its number", "Ctrl+G"),
            ("Go to the bracket that belongs to it", "Ctrl+Shift+\\"),
            ("Go through what a search in all found", "Arrows, Enter"),
            ("Stop at the line, or not", "F9"),
            ("Stop at the line only if something holds", "Shift+F9"),
            ("Run on", "F5"),
            ("Go to the next line", "F10"),
            ("Go into the call", "F11"),
            ("Go out of the call", "Shift+F11"),
        ],
    ),
];

fn handed(ui: &Ui) -> Vec<Heard> {
    ui.input(|input| {
        input
            .events
            .iter()
            .filter(|event| matches!(event, Heard::Copy | Heard::Cut | Heard::Paste(_)))
            .cloned()
            .collect()
    })
}

fn works_on_the_story(ui: &Ui, bench: &mut Bench) {
    for event in handed(ui) {
        if let Heard::Paste(text) = &event {
            bench.pastes_into_the_story(text);

            continue;
        }

        if let Some(text) = bench.copies_the_chosen_of_the_story() {
            ui.ctx().copy_text(text);

            if event == Heard::Cut {
                bench.deletes_the_chosen_of_the_story();
            }
        }
    }

    let pressed = |held, key| ui.input_mut(|input| input.consume_key(held, key));

    if pressed(Modifiers::COMMAND, Pressed::D) {
        bench.duplicates_the_chosen_of_the_story();
    }

    if pressed(Modifiers::COMMAND, Pressed::A) {
        bench.chooses_all_of_the_story();
    }

    if !bench.storying.picked.chosen.is_empty() && pressed(Modifiers::NONE, Pressed::Delete) {
        bench.deletes_the_chosen_of_the_story();
    }

    if [Pressed::A, Pressed::Space]
        .into_iter()
        .any(|key| pressed(Modifiers::NONE, key))
    {
        bench.asks_to_add_to_the_story();
    }

    if pressed(Modifiers::NONE, Pressed::B) {
        bench.begins_with_the_chosen();
    }

    if pressed(Modifiers::NONE, Pressed::F) {
        bench.storying.fits = true;
    }
}

fn works_on_the_nodes(ui: &Ui, bench: &mut Bench) {
    for event in handed(ui) {
        if let Heard::Paste(text) = &event {
            bench.pastes_among_the_nodes(text);

            continue;
        }

        if let Some(text) = bench.copies_the_chosen_nodes() {
            ui.ctx().copy_text(text);

            if event == Heard::Cut {
                bench.deletes_the_chosen_nodes();
            }
        }
    }

    let pressed = |held, key| ui.input_mut(|input| input.consume_key(held, key));

    if pressed(Modifiers::COMMAND.plus(Modifiers::SHIFT), Pressed::G) {
        bench.takes_the_chosen_groups_apart();
    }

    if pressed(Modifiers::COMMAND, Pressed::G) {
        bench.groups_the_chosen_nodes();
    }

    if pressed(Modifiers::COMMAND, Pressed::D) {
        bench.duplicates_the_chosen_nodes();
    }

    if pressed(Modifiers::COMMAND, Pressed::A) {
        bench.chooses_every_node();
    }

    if !bench.noding.picked.chosen.is_empty() && pressed(Modifiers::NONE, Pressed::Delete) {
        bench.deletes_the_chosen_nodes();
    }

    if [Pressed::A, Pressed::Space]
        .into_iter()
        .any(|key| pressed(Modifiers::NONE, key))
    {
        bench.noding.asks_to_add(None, None);
    }

    if pressed(Modifiers::NONE, Pressed::F) {
        bench.noding.fits = true;
    }
}

pub fn shortcuts(ui: &Ui, bench: &mut Bench, types: bool) {
    const REDOES: [(Modifiers, Pressed); 2] = [
        (Modifiers::COMMAND.plus(Modifiers::SHIFT), Pressed::Z),
        (Modifiers::COMMAND, Pressed::Y),
    ];
    const ASKED_WITH_CONTROL: [(Pressed, Ask); 3] = [
        (Pressed::O, Ask::Open),
        (Pressed::N, Ask::New),
        (Pressed::P, Ask::Palette),
    ];
    const OF_THE_RUN: [(Modifiers, Pressed, Command); 7] = [
        (Modifiers::NONE, Pressed::F7, STEP_BACK),
        (Modifiers::NONE, Pressed::F8, STEP_ON),
        (Modifiers::SHIFT, Pressed::F7, FRAME_BACK),
        (Modifiers::SHIFT, Pressed::F8, FRAME_ON),
        (Modifiers::COMMAND, Pressed::F7, LAST_THAT_HAPPENED),
        (Modifiers::COMMAND, Pressed::F8, NEXT_THAT_HAPPENED),
        (
            Modifiers::COMMAND.plus(Modifiers::SHIFT),
            Pressed::F8,
            BACK_TO_THE_RUN,
        ),
    ];
    const OF_A_SCRIPT: [(bool, Pressed, Command); 5] = [
        (false, Pressed::F9, STOPS_HERE),
        (true, Pressed::F9, STOPS_HERE_ONLY_IF),
        (false, Pressed::F10, TO_THE_NEXT_LINE),
        (false, Pressed::F11, INTO_THE_CALL),
        (true, Pressed::F11, OUT_OF_THE_CALL),
    ];
    const TURNED_TO: [Pressed; Workspace::ALL.len()] =
        [Pressed::Num1, Pressed::Num2, Pressed::Num3, Pressed::Num4];

    const UNDER_A_NUMBER: [Pressed; PLACE_KEYS as usize] = [
        Pressed::Num1,
        Pressed::Num2,
        Pressed::Num3,
        Pressed::Num4,
        Pressed::Num5,
        Pressed::Num6,
        Pressed::Num7,
        Pressed::Num8,
        Pressed::Num9,
    ];

    let pressed = |held, key| ui.input_mut(|input| input.consume_key(held, key));

    if SEARCHES_IN_SCRIPTS.is_possible(bench)
        && pressed(Modifiers::COMMAND.plus(Modifiers::SHIFT), Pressed::F)
    {
        (SEARCHES_IN_SCRIPTS.does)(bench, ui.ctx());
    }

    if pressed(Modifiers::COMMAND, Pressed::Comma) {
        bench.asks.push(Ask::Settings);
    }

    if pressed(Modifiers::COMMAND.plus(Modifiers::SHIFT), Pressed::S) {
        bench.asks.push(Ask::SaveAs);
    }

    if pressed(Modifiers::COMMAND, Pressed::S) {
        bench.asks.push(if bench.scripts.is_typed_in {
            Ask::SaveScript
        } else {
            Ask::Save
        });
    }

    for (key, ask) in ASKED_WITH_CONTROL {
        if pressed(Modifiers::COMMAND, key) {
            bench.asks.push(ask);
        }
    }

    for (key, workspace) in TURNED_TO.into_iter().zip(Workspace::ALL) {
        if bench.document.is_some() && pressed(Modifiers::COMMAND, key) {
            bench.asks.push(Ask::TurnTo(workspace));
        }
    }

    for (held, by) in [(Modifiers::SHIFT, -1), (Modifiers::NONE, 1)] {
        if pressed(held, Pressed::F6) {
            aloud::goes_between_panes(ui.ctx(), by);
        }
    }

    for (held, key, command) in OF_THE_RUN {
        let is_pressed = ui
            .input_mut(|input| input.modifiers.matches_exact(held) && input.consume_key(held, key));

        if is_pressed && command.is_possible(bench) {
            (command.does)(bench, ui.ctx());
        }
    }

    for (is_with_shift, key, command) in OF_A_SCRIPT {
        let is_asked = command.is_possible(bench)
            && ui.input_mut(|input| {
                input.modifiers.shift == is_with_shift && input.consume_key(input.modifiers, key)
            });

        if is_asked {
            (command.does)(bench, ui.ctx());
        }
    }

    if types {
        return;
    }

    for (key, number) in UNDER_A_NUMBER.into_iter().zip(1..) {
        if bench.document.is_none() {
            break;
        }

        if pressed(Modifiers::ALT.plus(Modifiers::SHIFT), key) {
            bench.asks.push(Ask::KeepPlaceUnder(number));
        }

        if pressed(Modifiers::ALT, key) {
            bench.asks.push(Ask::GoToPlaceUnder(number));
        }
    }

    for (held, key) in REDOES {
        if pressed(held, key)
            && !bench.refuses_at_an_earlier_moment()
            && let Some(document) = &mut bench.document
        {
            document.redo();
        }
    }

    if pressed(Modifiers::COMMAND, Pressed::Z)
        && !bench.refuses_at_an_earlier_moment()
        && let Some(document) = &mut bench.document
    {
        document.undo();
    }

    if bench.noding.stops_are_worked_on {
        if pressed(Modifiers::NONE, Pressed::Delete) {
            bench.removes_the_chosen_stop();
        }

        return;
    }

    if bench.noding.is_worked_in {
        works_on_the_nodes(ui, bench);

        return;
    }

    if bench.storying.is_worked_in {
        works_on_the_story(ui, bench);

        return;
    }

    if !bench.files_worked_in.is_empty() && pressed(Modifiers::COMMAND, Pressed::D) {
        let files = std::mem::take(&mut bench.files_worked_in);

        bench.asks.push(Ask::Duplicate(files));

        return;
    }

    if !bench.files_worked_in.is_empty() && pressed(Modifiers::NONE, Pressed::Delete) {
        let files = std::mem::take(&mut bench.files_worked_in);

        bench.asks.push(Ask::Delete(files));

        return;
    }

    let handed = handed(ui);

    for event in handed {
        match event {
            Heard::Cut => bench.cut_the_chosen(ui.ctx()),
            Heard::Paste(text) => bench.paste(&text),

            _ => {
                bench.copy_the_chosen(ui.ctx());
            }
        }
    }

    if pressed(Modifiers::COMMAND, Pressed::D) {
        bench.duplicate_the_chosen();
    }

    for (key, toward) in [
        (Pressed::ArrowUp, Toward::TheFirst),
        (Pressed::ArrowDown, Toward::TheLast),
    ] {
        if pressed(Modifiers::ALT, key) {
            bench.moves_the_chosen(toward);
        }
    }

    if GOES_BACK.is_possible(bench) && pressed(Modifiers::ALT, Pressed::ArrowLeft) {
        bench.asks.push(Ask::GoBack);
    }

    if pressed(Modifiers::NONE, Pressed::Delete)
        && !removes_the_chosen_corner(bench)
        && !bench.removes_the_chosen_key()
    {
        bench.delete_the_chosen();
    }

    if pressed(Modifiers::NONE, Pressed::X) {
        bench.in_its_own_axes = !bench.in_its_own_axes;
    }

    of_the_view_worked_in(ui, bench);

    for ((_, tool, ..), key) in TOOLS.into_iter().zip(bench.tool_keys) {
        if pressed(Modifiers::NONE, key) {
            bench.tool = tool;
        }
    }
}

fn of_the_view_worked_in(ui: &Ui, bench: &mut Bench) {
    let pressed = |held, key| ui.input_mut(|input| input.consume_key(held, key));

    if pressed(Modifiers::NONE, Pressed::F) {
        bench.asks.push(Ask::Frame);
    }

    if bench.tool == Tool::Rooms && !bench.plays {
        rooms::shortcuts(bench, |key| pressed(Modifiers::NONE, key));
    } else if bench.tool == Tool::Shape && tiles_are_chosen(bench) {
        tiles::shortcuts(bench, |key| pressed(Modifiers::NONE, key));
    } else if bench.tool == Tool::Shape {
        brushes::shortcuts(bench, |key, with_shift| {
            let held = if with_shift {
                Modifiers::SHIFT
            } else {
                Modifiers::NONE
            };

            pressed(held, key)
        });
    }

    for (held, command) in [
        (Modifiers::COMMAND, FOLLOWS_SURFACES),
        (Modifiers::SHIFT, SET_DOWN_ON_THE_SLOPE),
        (Modifiers::NONE, SET_DOWN),
    ] {
        if pressed(held, Pressed::G) && command.is_possible(bench) {
            (command.does)(bench, ui.ctx());
        }
    }
}
