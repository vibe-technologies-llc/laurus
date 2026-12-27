use std::fmt;

use egui::{Event as Heard, Key as Pressed, Modifiers, Ui};

use crate::{
    aloud,
    bench::{Ask, Bench},
    commands::{
        ALL as ALL_COMMANDS, BACK_TO_THE_RUN, Command, FOLLOWS_SURFACES, FRAME_BACK, FRAME_ON,
        GOES_BACK, INTO_THE_CALL, LAST_THAT_HAPPENED, NEXT_THAT_HAPPENED, OUT_OF_THE_CALL,
        SEARCHES_IN_SCRIPTS, SET_DOWN, SET_DOWN_ON_THE_SLOPE, STEP_BACK, STEP_ON, STOPS_HERE,
        STOPS_HERE_ONLY_IF, TO_THE_NEXT_LINE,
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

const OTHER_EDITOR_CHORDS: &[&str] = &[
    "Ctrl+P",
    "Ctrl+Y",
    "Ctrl+A",
    "Ctrl+F",
    "Ctrl+H",
    "Ctrl+Shift+G",
    "Ctrl+Shift+\\",
    "Ctrl+Shift+C",
    "Ctrl+Shift+V",
    "Ctrl+Shift+X",
    "Ctrl+Enter",
    "Ctrl+1",
    "Ctrl+2",
    "Ctrl+3",
    "Ctrl+4",
    "Alt+1",
    "Alt+2",
    "Alt+3",
    "Alt+4",
    "Alt+5",
    "Alt+6",
    "Alt+7",
    "Alt+8",
    "Alt+9",
    "Alt+Shift+1",
    "Alt+Shift+2",
    "Alt+Shift+3",
    "Alt+Shift+4",
    "Alt+Shift+5",
    "Alt+Shift+6",
    "Alt+Shift+7",
    "Alt+Shift+8",
    "Alt+Shift+9",
    "Ctrl+Up",
    "Ctrl+Down",
    "Ctrl+Left",
    "Ctrl+Right",
    "Ctrl+Shift+Up",
    "Ctrl+Shift+Down",
    "Ctrl+Shift+Left",
    "Ctrl+Shift+Right",
    "Ctrl+PageUp",
    "Ctrl+PageDown",
    "F2",
    "F6",
    "Shift+F6",
    "Shift+F10",
    "F12",
    "Esc",
];

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct Chord {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub key: Pressed,
}

fn key_named(word: &str) -> Option<Pressed> {
    let lower = word.to_ascii_lowercase();

    Some(match lower.as_str() {
        "a" => Pressed::A,
        "b" => Pressed::B,
        "c" => Pressed::C,
        "d" => Pressed::D,
        "e" => Pressed::E,
        "f" => Pressed::F,
        "g" => Pressed::G,
        "h" => Pressed::H,
        "i" => Pressed::I,
        "j" => Pressed::J,
        "k" => Pressed::K,
        "l" => Pressed::L,
        "m" => Pressed::M,
        "n" => Pressed::N,
        "o" => Pressed::O,
        "p" => Pressed::P,
        "q" => Pressed::Q,
        "r" => Pressed::R,
        "s" => Pressed::S,
        "t" => Pressed::T,
        "u" => Pressed::U,
        "v" => Pressed::V,
        "w" => Pressed::W,
        "x" => Pressed::X,
        "y" => Pressed::Y,
        "z" => Pressed::Z,
        "0" => Pressed::Num0,
        "1" => Pressed::Num1,
        "2" => Pressed::Num2,
        "3" => Pressed::Num3,
        "4" => Pressed::Num4,
        "5" => Pressed::Num5,
        "6" => Pressed::Num6,
        "7" => Pressed::Num7,
        "8" => Pressed::Num8,
        "9" => Pressed::Num9,
        "f1" => Pressed::F1,
        "f2" => Pressed::F2,
        "f3" => Pressed::F3,
        "f4" => Pressed::F4,
        "f5" => Pressed::F5,
        "f6" => Pressed::F6,
        "f7" => Pressed::F7,
        "f8" => Pressed::F8,
        "f9" => Pressed::F9,
        "f10" => Pressed::F10,
        "f11" => Pressed::F11,
        "f12" => Pressed::F12,
        "up" | "arrowup" => Pressed::ArrowUp,
        "down" | "arrowdown" => Pressed::ArrowDown,
        "left" | "arrowleft" => Pressed::ArrowLeft,
        "right" | "arrowright" => Pressed::ArrowRight,
        "del" | "delete" => Pressed::Delete,
        "backspace" => Pressed::Backspace,
        "enter" => Pressed::Enter,
        "space" => Pressed::Space,
        "tab" => Pressed::Tab,
        "esc" | "escape" => Pressed::Escape,
        "ins" | "insert" => Pressed::Insert,
        "home" => Pressed::Home,
        "end" => Pressed::End,
        "pageup" | "page up" => Pressed::PageUp,
        "pagedown" | "page down" => Pressed::PageDown,
        "," | "comma" => Pressed::Comma,
        "." | "period" => Pressed::Period,
        "/" | "slash" => Pressed::Slash,
        "\\" | "backslash" => Pressed::Backslash,
        "[" | "openbracket" => Pressed::OpenBracket,
        "]" | "closebracket" => Pressed::CloseBracket,
        "-" | "minus" => Pressed::Minus,
        "=" | "equals" => Pressed::Equals,
        ";" | "semicolon" => Pressed::Semicolon,
        "'" | "quote" => Pressed::Quote,
        "`" | "backtick" => Pressed::Backtick,
        "plus" => Pressed::Plus,
        _ => return None,
    })
}

fn key_spelled(key: Pressed) -> &'static str {
    match key {
        Pressed::ArrowUp => "Up",
        Pressed::ArrowDown => "Down",
        Pressed::ArrowLeft => "Left",
        Pressed::ArrowRight => "Right",
        Pressed::Delete => "Del",
        Pressed::Escape => "Esc",
        Pressed::Comma => ",",
        Pressed::Period => ".",
        Pressed::Slash => "/",
        Pressed::Backslash => "\\",
        Pressed::OpenBracket => "[",
        Pressed::CloseBracket => "]",
        Pressed::Minus => "-",
        Pressed::Equals => "=",
        Pressed::Semicolon => ";",
        Pressed::Quote => "'",
        Pressed::Backtick => "`",
        Pressed::Plus => "Plus",
        key => key.name(),
    }
}

impl Chord {
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();

        if text.is_empty() {
            return None;
        }

        let parts: Vec<&str> = text.split('+').collect();
        let (key, held) = parts.split_last()?;

        let mut ctrl = false;
        let mut alt = false;
        let mut shift = false;

        for word in held {
            let slot = match word.trim().to_ascii_lowercase().as_str() {
                "ctrl" => &mut ctrl,
                "alt" => &mut alt,
                "shift" => &mut shift,
                _ => return None,
            };

            if *slot {
                return None;
            }

            *slot = true;
        }

        Some(Self {
            ctrl,
            alt,
            shift,
            key: key_named(key.trim())?,
        })
    }

    pub const fn modifiers(self) -> Modifiers {
        let mut held = Modifiers::NONE;

        if self.ctrl {
            held = held.plus(Modifiers::COMMAND);
        }

        if self.alt {
            held = held.plus(Modifiers::ALT);
        }

        if self.shift {
            held = held.plus(Modifiers::SHIFT);
        }

        held
    }

    pub const fn is_function_key(self) -> bool {
        matches!(
            self.key,
            Pressed::F1
                | Pressed::F2
                | Pressed::F3
                | Pressed::F4
                | Pressed::F5
                | Pressed::F6
                | Pressed::F7
                | Pressed::F8
                | Pressed::F9
                | Pressed::F10
                | Pressed::F11
                | Pressed::F12
        )
    }

    pub const fn needs_modifier(self) -> bool {
        !self.ctrl && !self.alt && !self.is_function_key()
    }

    pub fn is_used_by_the_editor(self) -> bool {
        ALL_COMMANDS
            .iter()
            .map(|command| command.keys)
            .chain(OTHER_EDITOR_CHORDS.iter().copied())
            .filter_map(Self::parse)
            .any(|used| used == self)
    }
}

impl fmt::Display for Chord {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.ctrl {
            formatter.write_str("Ctrl+")?;
        }

        if self.alt {
            formatter.write_str("Alt+")?;
        }

        if self.shift {
            formatter.write_str("Shift+")?;
        }

        formatter.write_str(key_spelled(self.key))
    }
}

fn is_exactly(event: &Heard, chord: Chord) -> bool {
    matches!(
        event,
        Heard::Key {
            key,
            pressed: true,
            modifiers,
            ..
        } if *key == chord.key && modifiers.matches_exact(chord.modifiers())
    )
}

fn pressed_tool(ui: &Ui, bench: &Bench) -> Option<String> {
    let is_pressed = |chord: Chord| {
        ui.input_mut(|input| {
            input.events.iter().any(|event| is_exactly(event, chord))
                && input.consume_key(chord.modifiers(), chord.key)
        })
    };

    bench
        .tooling
        .keyed()
        .find(|(_, chord)| is_pressed(*chord))
        .map(|(name, _)| name.to_owned())
}

pub type Does = (&'static str, &'static str);

pub const HELD: [(&str, &[Does]); 11] = [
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
        "The changes git tells, once Tab stops at one",
        &[
            ("Show what changed in it", "Enter"),
            ("Put it aside or throw its changes away", "Shift+F10"),
            ("Throw its changes away, asking first", "Delete"),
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

fn takes_what_is_awaited(ui: &Ui, bench: &mut Bench) {
    let asks_of_its_own = ui.input(|input| {
        input.events.iter().any(|event| {
            matches!(event, Heard::Key { key: Pressed::V, pressed: true, modifiers, .. } if modifiers.command)
        })
    });

    if asks_of_its_own {
        bench.awaits_a_part = false;
    }

    if !bench.awaits_a_part {
        return;
    }

    let pasted = ui.input_mut(|input| {
        let at = input
            .events
            .iter()
            .position(|event| matches!(event, Heard::Paste(_)))?;

        Some(input.events.remove(at))
    });

    if let Some(Heard::Paste(text)) = pasted {
        bench.takes_the_part_awaited(&text);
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

    takes_what_is_awaited(ui, bench);

    if !types
        && bench.document.is_some()
        && let Some(name) = pressed_tool(ui, bench)
    {
        bench.asks_for_a_tool(&name);

        return;
    }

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

    if !bench.changes_worked_in.is_empty() && pressed(Modifiers::NONE, Pressed::Delete) {
        let files = std::mem::take(&mut bench.changes_worked_in);

        bench.asks.push(Ask::ThrowAway(Some(files)));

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

    if !bench.scripts.marks_are_worked_in
        && pressed(Modifiers::NONE, Pressed::Delete)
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

#[cfg(test)]
mod tests {
    use egui::Key;

    use super::{Chord, OTHER_EDITOR_CHORDS};
    use crate::commands::ALL;

    #[test]
    fn every_command_key_of_the_editor_parses_and_is_held_by_the_editor() {
        for command in ALL {
            if command.keys.is_empty() {
                continue;
            }

            let chord = Chord::parse(command.keys)
                .unwrap_or_else(|| panic!("{} could not be read", command.keys));

            assert!(chord.is_used_by_the_editor(), "{}", command.keys);
        }

        for keys in OTHER_EDITOR_CHORDS {
            let chord = Chord::parse(keys).unwrap_or_else(|| panic!("{keys} could not be read"));

            assert!(chord.is_used_by_the_editor(), "{keys}");
        }
    }

    #[test]
    fn chords_spell_themselves_as_the_editor_does_and_refuse_bare_letters_and_nonsense() {
        let chord = Chord::parse("Alt+Ctrl+r").expect("a chord");

        assert_eq!(chord.to_string(), "Ctrl+Alt+R");
        assert!(!chord.needs_modifier());
        assert!(!chord.is_used_by_the_editor());
        assert_eq!(chord.key, Key::R);

        assert!(Chord::parse("R").expect("letter").needs_modifier());
        assert!(Chord::parse("Shift+R").expect("shifted").needs_modifier());
        assert!(!Chord::parse("F3").expect("function").needs_modifier());
        assert!(
            !Chord::parse("F3")
                .expect("function")
                .is_used_by_the_editor()
        );
        assert!(Chord::parse("F5").expect("play").is_used_by_the_editor());
        assert!(
            Chord::parse("Ctrl+S")
                .expect("save")
                .is_used_by_the_editor()
        );
        assert!(
            Chord::parse("Ctrl+P")
                .expect("palette")
                .is_used_by_the_editor()
        );
        assert!(
            Chord::parse("Alt+1")
                .expect("place")
                .is_used_by_the_editor()
        );

        for unread in ["", "Ctrl+", "+R", "Ctrl+Ctrl+R", "Ctrl+Banana", "Super+R"] {
            assert_eq!(Chord::parse(unread), None, "{unread}");
        }
    }
}
