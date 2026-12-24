---
paths:
  - "crates/laurus-editor/src/**"
  - "crates/laurus-runtime/src/reading.rs"
  - "crates/laurus-runtime/src/overseer.rs"
  - "crates/laurus-platform/src/reader.rs"
  - "crates/laurus-atspi/src/grafting.rs"
---

# The editor by keys and read aloud

What a game tells a reader is in `accessibility.md`; this is the editor.

## What is told

- **egui says the tree and the seam carries it.** Each frame the editor hands what egui made for `accesskit` out with its
  `Oversight`, and what a reader asks comes in with its `Around`; `Aloud` of the runtime tells it through the same `Reader` a
  game's `Reading` goes through. The editor asks egui for a tree only while a reader listens
  (`nothing_is_told_until_somebody_listens_nor_once_nobody_does`). A window opens the reader; a picture, a test and what an
  agent works on open none.
- **What a reader asks is done as egui does it**: focus, a click, a number set, all by the id egui gave
  (`a_button_a_reader_presses_does_what_a_click_on_it_does`), so nothing is done by a way of its own.
- **All one can go to or press has a name** (`every_pane_names_all_that_can_be_gone_to_or_pressed_in_it`,
  `tab_stops_at_nothing_that_has_no_name_and_comes_round_again`), in what opens over the editor too
  (`what_opens_over_the_editor_names_all_that_is_in_it`). A row names what is typed in it through `name_inputs`, an icon by its
  hint. What stands in a field is shown whole under the pointer by a hint of its own making, as egui would name the field by the text of one. A number is named by its row and never by its unit, which egui takes for its name (`without_its_unit_for_a_name`).
  What only takes the pointer from what lies beneath senses it without taking the focus (`Sense::CLICK`), and a container egui
  gave no name to is hidden from the reader. A scroll bar, which it gives none either, is given one as the tree goes out (`titled`).
- **What is painted by hand is said by `aloud.rs`**: `things` tells each box, bar or tile of a pane as an option of one list, with its name,
  what is chosen and which is stood on, and `line` what is only read. A row of painted costs says its numbers.
- **The view says what is chosen and where it stands**, how far from the eye, and says it anew as it changes while one stays
  in it (`the_view_says_what_is_chosen_and_where_it_stands_and_arrows_move_it`). What is drawn in it is told by nothing else.
- **Where a game stands still is said as it comes** (`Stood::told`): the line, the file, the hook and whose script it is, anew at each step. So is a mark, with
  what it asks and what is wrong with that, while the caret is on its line. The calls and what is held are a stop each: arrows go along, Right and Left open and close, and going
  to a call shows it (`where_a_game_stands_is_told_and_gone_through_by_keys_alone`).
- **The last message is said as it comes** (`the_last_message_is_said_as_it_comes`), by the status bar.

## A game that plays

- **Its panels hang under the view as a tree of their own** (`a_game_that_plays_hangs_under_the_view_and_is_gone_once_it_stops`,
  `played.rs`): one node under the view's stands for them, and what `Overheard` of the runtime reads of the world that plays, the same
  `Reading` a window of the game would tell, goes out beside the editor's tree under `WHAT_IS_PLAYED`. A node is known by its tree and its
  number, so the game's never meet egui's. Both go in one `Trees`, and stopping leaves one of them.
- **They are placed by the view**: told in the pixels of the picture they are drawn in, moved to its corner and scaled to egui's points
  (`Placed`, `the_panels_of_a_game_are_told_where_they_are_seen_at_every_scale`).
- **What is asked of them goes to the game** (`what_a_reader_asks_of_a_game_goes_to_the_game`): it is taken out before egui hears any of it,
  since egui goes by the number alone. Whoever asks is in the game from then on and has its keys, as after a click in the view, and what was asked
  of a game that has stopped since is let go.
- **The reader stands in the game while it has the keys**, on what the game says is stood on, and in the editor once Escape gives them
  back (`a_reader_stands_in_the_game_while_it_has_the_keys_and_in_the_editor_once_they_are_given_back`). Enter in the view goes in again, which
  the view says. Settings the game asks for are the editor's own, so they take the keys (`settings_a_game_asks_for_take_the_keys_from_it`).
- **The game's tree is told after the editor's and stood in only after that** (`Grafting` of `laurus-atspi`): `accesskit` ends the program over a
  focus within a tree it was not given yet, or a tree whose place it does not know. A reader come anew is told from the beginning.
- **Where several play, each picture is a stop that says whose it is**, over which network, how long there and back and how much is lost, and Enter goes into the game as they play it. The panels of a game hang under the picture of
  who has the keys and no other's, F4 gives them to the next from anywhere, and who has them is said as it changes
  (`the_keys_go_from_one_player_to_the_next_without_a_pointer_and_a_reader_is_told_who_has_them`).
- **What is chosen is changed by the same keys as while nothing plays** once Escape gave them back
  (`a_game_is_changed_by_keys_alone_and_what_became_of_it_is_said`): the view says who is chosen and where the game has it, or that it is not
  there now, Control with arrows moves it there, and where it came to stand is said after. It is not said as it falls, or a
  reader would never end.
- Nothing of it is read from the world while no reader listens (`a_game_that_plays_is_not_told_while_nobody_listens`).

## By keys

- **F6 and Shift+F6 go from pane to pane and Tab into what is in one**
  (`f6_goes_from_pane_to_pane_and_tab_from_there_into_what_is_in_it`). Neither stops at the edges between panes, which egui_tiles
  would have: the pane F6 stopped at takes the keys for them (`dock/carrying.rs`).
- **A pane F6 stopped at is moved by the arrows and Page keys**: Shift with an arrow moves its edge that way, the one it shares with what comes
  after it, or before it where it is the last (`the_edge_of_a_pane_goes_where_an_arrow_with_shift_points_and_neither_side_is_lost`); Control carries
  it among the tabs that way, Control and Shift parts it to stand by itself on that side, and Control with Page Up and Page
  Down moves its tab along (`a_tab_is_carried_among_others_parted_from_them_and_put_in_its_place_by_keys`). Only what lies wholly that way counts,
  so nothing goes where there is nothing (`nothing_is_carried_where_there_is_nothing_that_way`). It says its place among its tabs and how large it
  is, anew as either changes. The ring is painted over what is in the pane, which would hide it.
- **A pane of many things is one stop for Tab**, and arrows go through what is in it (`stop`, `pressed`): the nearest that way in
  a plane, one after another in a list, a page by Page Up and Page Down, the ends by Home and End. Shift takes more in, Enter
  opens. Which one is stood on is what is chosen, so a pane remembers nothing beside it.
- **Control with arrows moves what is chosen**, by what the pointer snaps to, and one hold of the key is one step to undo
  (`begins_a_nudge`): a state on its canvas, a clip along the timeline, an entity in the view. In the view the tool says whether it is moved,
  turned or made larger, along the axis that most nearly runs where the arrow points; with Shift four times as far.
  A joint is posed by the same arrows while a clip stands in the view, which says the joint, the clip, the moment and where the joint is
  (`a_joint_is_turned_and_hips_are_moved_by_keys_and_what_is_posed_is_told`), and is chosen in the rows of the Clips pane, whose keys and marks are gone through
  and moved along as those of a timeline (`every_joint_and_key_is_gone_through_and_moved_by_keys`).
- **Findings are one stop** (`findings_are_gone_through_by_arrows_each_is_said_and_enter_goes_to_it`): each says what is wrong, where and of which entity, and Enter
  goes there. Who names a file is read line by line in the dialog that deletes it, which Delete opens from the list of files.
- **G and Shift+G set down what is chosen from anywhere but a field**, and with *Along surfaces* on (Ctrl+G) a step by the arrows ends on what lies
  under it: up a rise no steeper than the step is long, down any, caught by an edge nearer than `SHARE_OF_A_STEP_CAUGHT_WITHIN` of a step, so the next
  step always leaves it. The step and the fall are one deed (`keys_alone_set_down_and_move_along_what_lies_under_and_catch_at_its_edges`).
- **In the tree Control and Right hangs an entity under the one above it and Control and Left lets it go again**
  (`an_entity_is_hung_from_the_one_above_it_and_let_go_again_by_keys`); what lies in a folder is moved to another by its menu, *Move into*.
- **The view is walked by keys while it is stood in** (`arrows_turn_the_eye_and_walk_it_while_the_view_is_stood_in`): arrows turn the eye, Shift
  slides it, Page Up and Page Down walk, plus and minus go nearer and further, Enter frames.
- **While a brush is held over tiles or a terrain the arrows lead it and Space held is its stroke** (`panels/guided.rs`). It is the pointer's
  own stroke, handed a place and a press from the keys instead, so what it does, Control and Shift with it, Escape and the one step to undo are the
  same (`a_stroke_held_by_a_key_and_led_by_arrows_paints_as_a_drag_does_and_is_undone_as_one`,
  `the_ground_is_shaped_by_a_key_held_where_arrows_led_the_brush_as_one_deed`). It goes a tile a press, or a quarter of the brush's width, the way the
  arrow points on the screen (`Walked`). Control with an arrow turns the eye meanwhile, and during a stroke every arrow leads the brush.
- **A brush led by keys is never out of sight**: it begins in the middle of the view, begins there anew where the eye left it, and the eye goes along
  with one led out of the view (`the_eye_goes_along_with_a_brush_led_out_of_sight_and_is_moved_by_control_while_one_is_held`). The pointer leads again as
  soon as it moves over the view (`the_pointer_leads_the_brush_again_as_soon_as_it_moves_over_the_view`). The view says where the brush is and what tile or
  height is there, and when it is over a hole.
- **The nodes of a material or an effect are one stop** (`nodes_are_worked_on_by_keys_alone`): arrows go from node to node, Shift takes more in, Control moves them a square of the grid, `A` or Space searches for one to add, whose
  rows are gone through while the word is typed, Enter goes into a group and Backspace out of it, and Ctrl+G, Ctrl+D, Ctrl+C, Ctrl+X and Ctrl+V do there what they say. Each
  says what it is, what it takes from where, and what is wrong at it. A wire is joined and cut in the rows beside, where each socket has a menu
  of all that fits (`a_wire_is_joined_and_cut_without_a_pointer_and_heard_by_a_screen_reader`).
- **The stops of a curve and of colours are one stop each** (`the_points_of_a_curve_are_added_moved_and_removed_by_keys_each_in_a_deed`): arrows go from one to the next, Control moves it, Enter adds one after it and Delete takes it away,
  and each says where it lies and what it is there. The rows below type the same numbers.
- **An effect that plays beside its nodes is one stop** (`what_plays_is_turned_and_drawn_near_by_the_pointer_and_by_keys`): arrows turn it, plus and minus go nearer and further, Home sees all of it and Enter holds it still. Beginning
  again, holding and its time have buttons and a slider of their own (`what_plays_is_held_begun_again_and_stood_anywhere_in_its_time_without_a_pointer`), and so has seeing it in
  place of the canvas (`what_plays_is_seen_in_place_of_the_canvas_when_asked_and_the_canvas_comes_back_to_add_a_node`).
- **The palette of tiles is one stop too**: arrows choose a tile, with Shift a stamp of several, and Enter goes to the view to paint with it
  (`a_tile_taken_by_keys_in_the_palette_is_painted_with_once_enter_goes_to_the_view`). While sides or feels are marked in it Enter or Space marks where one stands and Shift
  with arrows marks along.
- **Keys that are not a command's are listed in `HELD`** of `shortcuts.rs`, which the settings show under the tools' own
  (`the_settings_say_the_keys_of_the_view_and_of_a_pane_beside_those_of_the_tools`); a new one is added there.
- **A menu is asked for by the Menu key or Shift+F10** where one stands
  (`a_menu_is_asked_for_by_a_key_and_what_it_was_asked_of_is_gone_back_to`).
- **What is dropped has a way by keys**: a material is worn from the menu of what is chosen, from its own among the files or by the rows
  of the inspector (`materials.md`), where Tab goes from slot to slot.
- **The values a project shares are rows like any other** (`materials.md`), reached by *Shared values* of the palette: a name, a kind, a range and a hint are typed or chosen, and a
  value that is not shared any more is told in words at what reads it.
- **What is stood on wears the ring** (`ring`), painted things too, and a hint a pointer would have shown is shown there as well.
- By the pointer alone, each with another way by keys: the square of colours in the picker, whose numbers are typed instead, lines
  drawn between states, which their menus make too, wires between nodes, which the rows beside them join, and the corners of a flat shape, whose points are typed.

## How it is tested

- `reads`, `asks_of` and `stands_on` of `editor/tests/aloud.rs` are what a test hears, asks and is at.
- **A reader reads the editor over a bus of its own** (`a_reader_hears_the_editor_walks_it_and_presses`): the hosted bus of
  `laurus-atspi`, on which the test's own program tells the editor's tree with no window. A game is begun, gone into, pressed in and stopped,
  twice, on the same one (`a_reader_begins_a_game_presses_in_it_and_hears_it_go`).
