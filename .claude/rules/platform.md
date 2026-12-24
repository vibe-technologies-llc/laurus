---
paths:
  - "crates/laurus-platform/**"
  - "crates/laurus-wayland/**"
  - "crates/laurus-evdev/**"
  - "crates/laurus-input/**"
---

# Platform

## The seam

- **`laurus-platform` is vocabulary and contracts, with no backend in it**: a window, the
  events it delivers, sizes and scales, and the trait a backend fills.
  `laurus-audio` is the same for sound (`sound.md`).
- **A backend is a crate of its own, empty off its system**: `laurus-wayland`, `laurus-atspi` and
  `laurus-pipewire` on Linux, their Windows counterparts later. The crate's root is compiled
  for its system alone and its dependencies sit in that target's table, so the workspace
  builds everywhere.
- **Only `laurus-runtime` names a backend**, in one place. The renderer, the editor and a
  game see the seam, so a test can drive them with a backend that opens nothing.
- **What a picture is presented through crosses the seam unnamed.** `presented_through`
  answers a value whose type the seam does not know; the backend and `laurus-vk` agree on
  what it is (on Wayland, the client library's own surface object), so neither the seam nor
  the renderer names a windowing system and no raw pointer is passed between crates that
  forbid `unsafe`.
- **Pads are behind `Gamepads`**: their events, which there are, what shakes one (`Rumble`) and which may be named
  by the person, those the system does not know and those it does.
  It names no system, and knows nothing of players or of what several pads are together.
- **A screen reader is behind `Reader`**: whether one listens, what it is told, by a game a `Reading` and by the editor a tree
  egui made (`TreeUpdate`), and what it asks (`accessibility.md`, `editor-aloud.md`).
- **What the display wants and what the pixels are cross the seam as one type**, the
  `ImageDescription` of `laurus-color`: `preferred` answers what the compositor would best be
  given, `declare` says what the next picture is, and `PreferredDescriptionChanged` says the
  first has changed. A backend that manages no colour prefers, and accepts, only what an
  undescribed surface is taken for (`color.md`).
- **The engine owns its event loop.** A window is pumped: `pump` sends what is waiting, reads
  what has come, and appends the events to a list the caller keeps, waiting as long as `Wait`
  says and no longer. Nothing calls back into the engine, and a frame is paced by the renderer
  and the compositor's feedback, not by a toolkit.

### Sizes

- **A size asked for is never zero, and a size in pixels is never guessed.** `Extent` is what a
  window is asked to be, in the compositor's own units and never zero on either side; `Size`
  is what it is, in pixels, and is what a swapchain is made from.
- **`Scale` counts in parts of 120**, as the fractional-scale protocol does, so a scale the
  compositor sends is held exactly (`PARTS_OF_ONE`). `in_pixels` is the one place a length is
  scaled, rounding halves away from zero as that protocol requires of a buffer's size;
  `a_fractional_scale_rounds_halves_away_from_zero` pins it.
- **Every position an event carries is in pixels**, scaled without rounding
  (`position_in_pixels`).

### Events

- **`Resized` is the first event of every window** and is sent again whenever the size in
  pixels or the scale changes, and only then
  (`a_window_opens_at_the_size_asked_for_and_says_so_first`).
- **A game asks for actions, never for keys** (`laurus-input`). `Controls` holds contexts, each a
  list of actions and what they read (`Reads`: a button, between two, a way of four, a push of
  the pointer, the wheel), and `Input` is what was asked since the last time it was read.
  - Frames and fixed steps listen apart, so a tap between two frames is seen by the next frame
    and by one step alone, and a push is never counted twice
    (`a_tap_between_two_frames_is_seen_by_the_next_and_by_one_step_alone`).
  - The context entered last takes what it is bound to. A key held as one comes or goes is not
    heard by the other until it is pressed again
    (`a_key_held_as_a_context_comes_or_goes_is_not_heard_by_the_other`), so what closes a menu
    does not also jump.
    Of two contexts with an action of one name, the upper answers for it.
  - Bindings are text (`written`, `laurus bindings` prints them), and a person's are read over
    the game's. An action the game no longer has is passed over; one that makes no sense leaves them all as
    they were, and the log says so.
  - **A person binds each game apart** (`bound_as_this_person_likes`): `games/<the project's name>/bindings.toml` among
    their settings, named as its saves are, or by the project's folder where it has no name. Beneath it counts their plain
    `bindings.toml`, for every game there is
    (`two_projects_bind_one_action_apart_and_the_old_file_is_heard_beneath_both`).
  - **The menu writes the file of the game that is played, and never the one for every game**, since two games may ask for
    one action and the person looked at one of them. The plain file is written by hand; the menu writes it only where
    a scene belongs to no project. What every game has been told is not copied into a game's file, so a change to the
    plain one is still heard by each.
  - The settings menus take a key, mouse button, wheel, pad button, stick direction or
    trigger; how a person binds, holds and is told of a clash is in `accessibility.md`. A reset puts back the
    declarations of the game and project; where the plain file says otherwise the game's own then says
    `"as-it-is-made"`, or the reset would be undone by what lies beneath. `changes` writes only what the person
    changed in this game, the dead zone if it was said there, keeping entries of actions not present here. A broken or
    oversized file is left alone. Sensitivity and inversion apply before taping.
  - A `Taped` frame is how long it was and what was asked, not which keys were down, so a tape
    replays whatever they are bound to
    (`a_game_replayed_from_its_tape_ends_where_it_did_whatever_the_keys_are_bound_to`).
  - **A stick and a trigger give by how much** (`gives_by_how_much`): of two sides of an action the
    one that gives most counts, a key giving all. Bound to a button, one is pressed past a half and
    let go under two fifths, so it does not tremble
    (`a_trigger_that_trembles_where_it_is_pressed_is_pressed_once`). The `dead_zone` is round, is
    said once at the top of the bindings and is taken off before anything is asked.
  - **An action is asked for by its name too** (`holds_by_name`, `pushes_by_name`), as a game's own tests and their tapes do: held, leant or
    pushed as if by something bound to it, whatever is, and where nothing is. It is masked by contexts as its keys would be, not heard under a menu that has
    them (`an_action_asked_for_by_its_name_is_heard_as_the_key_it_is_bound_to`).
  - What a stick turns is an action of its own (`SWIVEL`), since a stick says how fast and a pointer how
    far. It goes by the square of the lean, so it is fine near the middle.
- **A key is a place on the board, not a character.** `Key` names each by the label a US
  layout prints there, so movement keys stay under the same fingers on every layout; one the
  table does not place keeps its number in `Unplaced`.
- **What stands on a key's cap is asked of the window** (`caps`), which answers with `Caps`: for each key that writes something, the letter,
  as a capital where the board itself has one with Shift, so a Turkish i is İ and an ı is I. It is asked every frame and costs a
  count of references while nothing changed. A key that writes nothing, a space or a control has none and neither has one of the numbers' pad, which writes
  what another does and must be told from it. A backend answers with `Caps::of_a_board_that`, given what a key writes alone and with Shift;
  one that knows no layout answers with none, and every key keeps the name of its place.
- **What a key types is an event of its own** (`Typed`, a character at a time), from the compositor's
  keymap and the dead keys of the person's locale, and so is a held key's `KeyRepeated`, which no
  action hears. With control, alt or the logo key held nothing is typed. `typed_by` says what a key
  types alone, for a shortcut that is written by its letter and for saying which key that is.
- **What an input method writes comes as `Written`, and what it has not decided yet as `Composing`**, whole
  each time and empty once it is over, so whoever shows it only replaces it. A window says every frame
  with `takes_text` where the caret is (`Writing`), or that nothing is typed into, and the
  backend tells only what changed.
- **The text around the caret crosses the seam too** (`Surrounding`, in the `Writing`), cut between letters to what one message can
  carry, so an input method may turn what stands there into something else. What it takes back comes as `TakenBack`, before what it writes
  in its place: so many letters before what is chosen and after it, and never bytes, which mean something only beside the text that was told.
  A secret is never told and nothing of it is taken back (`a_secret_is_told_to_no_input_method_and_none_takes_letters_of_it_back`).
- **A scroll is one event a pointer frame**, carrying pixels and wheel notches side by side
  so neither a touchpad nor a wheel is approximated from the other.
- **Files carried over the window are `FilesOver`, at every move and where, until `FilesGone` or `FilesDropped`**, one of which
  ends every carrying. While it lasts the pointer says nothing. What they are is told once by `FilesNamed`, some frames after
  they came over the window and before they are let go, where the program they come from tells it by then; whoever shows
  them does without it until then, and the drop says them again. The paths say only what is carried: whether it is there
  and may be read is for whoever takes it. A game hears them as it hears anything, and nothing in the engine acts on
  them there.

## Pads

- **A gamepad is read from the kernel's event devices** (`Pads`, in `laurus-evdev`), by `Session` beside
  the window's own events. What is struck on one is said only while the window has the keyboard, as the kernel tells everybody;
  that one came or went (`PadCame`, `PadGone`) is said always.
- **Every event of a pad says which it is**, a `PadId` the backend gives, never used for two at once. It stays while the pad is plugged in,
  and **a pad that comes back has the one it had** (`Numbers`): known by the name it has of its own, or by what it is and where it is
  plugged in where it has none. So many gone ones are remembered
  (`however_many_pads_come_and_go_only_so_many_are_remembered_and_none_that_is_there_is_forgotten`), and no more than
  `MOST_PADS` are opened.
- **What a pad holds is a `PadState`**, of the seam, so any backend tells what changed in one by `says_since`.
- **What is a pad is asked of sysfs, once a second, and nothing else is opened**: opening and closing a
  device can wait on the kernel for longer than a frame has. One that may not be read yet is tried again,
  since the right to read it is given a moment after it appears.
- **A button is named by where it is on the pad** (`PadButton`: south, east, west, north), as a key is. The
  kernel's layout says that too, but the drivers of Xbox pads name by the letter on the button, which
  puts X and Y the other way round, so `Maker` says who means which
  (`a_button_is_where_it_is_on_the_pad_whatever_the_driver_calls_it`).
- **A pad is shaken by the kernel's force feedback, on a thread of its own** (`Shaker`), begun with the first rumble and with
  its own hold of the device: a pad made by another program, as Steam's are, is answered by that program, and the
  kernel waits for it up to thirty seconds. Only the newest rumble is told, so one that was slow to answer is not shaken by
  what is long over.
  - The kernel stops and forgets an effect as the file closes, so a game that ends or crashes leaves no pad shaking
    (`a_pad_falls_still_when_the_game_that_shook_it_crashes`).
  - A `Rumble` has both motors and how long it lasts, `LONGEST` at most, and is told to one pad. Which ones are meant is
    `Shaking`'s to say (`laurus-runtime`, `rumble.rs`): the pads that were played with since a key or a button of the mouse
    was last pressed, so one that lies on the table is still. Where several play, a key puts down the first player's alone
    (`a_key_puts_down_the_first_players_pad_and_nobody_elses`).
  - One that may only be read, or has no motor, is played with and does not rumble, said once in the log.
- **A pad the kernel has no driver for names no button**: it is a joystick of numbers and axes (`Kind`). It is `wired`, and
  says what is struck as `PadWired`, which no action hears. Once the person has named its buttons it is a pad like any
  other, read through `Wires`.
  - **One the kernel knows may be named too**, since a driver may claim the buttons in the wrong order. It is read through
    the kernel's layout until it is named, and says what is struck as `PadWired` all the while, so the naming has
    something to hear. `wired` lists every pad there is, each model once, and `WiredPad::is_known` tells which the
    kernel has a driver for. A known pad that is named is read through its `Wires` and only those, and one that is
    forgotten is read through the layout again, as `are_wired_as` opens it anew under the number it had
    (`a_pad_the_kernel_knows_is_read_by_what_a_person_named_and_by_the_drivers_once_forgotten`).
    One nobody named is read as ever.
  - It is remembered by what it is, vendor, product and version (`PadModel`), so one plugged in elsewhere or tomorrow is
    known. `pads.toml` among the person's settings keeps them (`NamedPads`), headed and stepped as bindings are: each part
    of the pad beside a `Wire`, written `button 289` or `axis 1 less`.
  - It is named once for every game, beside the plain `bindings.toml`, since the wiring is the pad's and not the game's.
  - An axis is not believed until it moves, since one that has not yet been touched may say anything. A trigger
    with an axis to itself has the whole of it, so it gives nothing at the end it rests at; two that share one have half each.
- What was looked at and is no pad is passed over by its inode, as the kernel gives the number of an event device
  again. One whose sysfs could not be read is asked again.
- What differs from what was last said of a pad becomes events, so one unplugged lets everything go before it is said to be
  gone. `LAURUS_VIRTUAL_PAD=1` runs tests over virtual pads of the kernel's, here and in `laurus-runtime`
  (`two_of_the_kernels_pads_drive_two_things_apart_and_one_unplugged_drives_on_once_it_is_back`); they are asked for because the
  desktop they run on sees the pads too. They take turns, since each would see the others' pads.

### Players

**`Controls` makes one person or several of the pads there are** (`laurus-input`), and is the only place that does.

- **Until a game asks for several there is one player, with the keyboard, the mouse and every pad**: a button is held while any
  holds it, and the stick that leans most is the one heard (`a_game_that_asks_for_nobody_else_hears_two_pads_as_one`).
- **`ask_for_players` says how many at most**, a `Player` being a number from one to `Player::LAST`. A pad is then nobody's until a button
  of it is pressed; a stick or a trigger takes nothing, since one may drift. The first player has the keyboard, the mouse and the
  first pad pressed, or the one they were playing with as the game asked.
- **Who lacks a pad comes before who joins** (`another_pad_takes_the_place_of_one_that_is_gone_before_anybody_joins`): a pad pressed that
  nobody has goes to the first player there without one, and only then makes a new player of the lowest number free. With no room it is
  nobody's. **The press that joins does nothing else** until it is let go and made again
  (`the_press_that_joins_is_not_heard_until_it_is_let_go_and_made_again`); one that takes up a place is heard.
- **A pad unplugged keeps its player's place and lets go of everything it held**, and its player has it again as it comes back, without a press
  (`a_pad_unplugged_lets_go_and_its_player_stays_until_it_is_back`). `send_away` lets a player go; the first only loses their pad.
- **The first may keep to the keyboard, and then the only pad is another's** (`first_keeps_to_the_keyboard`): they are given no pad, let go
  of the one they have, and the first button pressed joins as the second player
  (`the_first_keeps_the_keyboard_while_the_only_pad_leads_the_second`). A script asks for it, a save keeps that it did, and what the
  person says on the Controls page stands over it (`a_person_keeps_the_first_to_the_keyboard`), as they know how many pads lie there. The
  row is there only in a game several may play.
- **An `Input` is of everybody, and `of` a player is theirs alone.** What names no player is what it was before there were any: all
  pads and the keyboard as one. So a menu, the interface and an old script are answered by any pad
  (`the_sample_menu_is_answered_by_the_pad_of_any_player_and_by_one_that_is_nobodys`), and who plays is in the tape with what they asked.
- **Bindings are one set for everyone, and so is a context unless it is entered for some** (`enter_for`): one flies or drives while
  another is on foot, each with the sources of what they are in and deaf to the rest
  (`a_context_heard_by_one_player_is_heard_by_no_other`). What names no player hears what the first does. Who plays nobody
  hears what the first is in, so while they walk on foot another's stick is read as `walk`. Each has `Ears` of their own: what is held, and what one is deaf to as a context comes.
- **A `person` says whose it is** (`person.player`), and is led by that player alone, with a pad here or from afar
  (`a_person_is_led_by_the_first_player_and_by_nobody_elses_pad`, `a_person_another_player_walks_as_is_never_who_plays_alone`).
  `Companions` is who plays someone at this screen beside the first, worked out before each step: they walk, leap, crouch, get in, drive
  and rise as the first does, and their stick turns the eyes below their person, or the walk goes as the picture looks where there are none
  (`someone_without_eyes_of_their_own_walks_as_the_picture_looks`). There is one picture, the first's; the flight is theirs alone.
  - A scene with someone for a second player lets two play by itself, and a script that asks for fewer or more has the last word
    (`a_scene_with_someone_for_a_second_player_lets_two_play_and_a_script_has_the_last_word`).
  - Who leaves lets their person stand where they were (`who_leaves_lets_their_person_stand_where_they_were`).
- **One who joined over the network is a player too** (`net.md`, *Who joined plays*): `seat_one_from_afar` gives them the
  lowest free number, no pad ever takes it and they never take a pad's, and what they hold is told to `Controls`
  (`hear_from_afar`), heard under their number alone and never as everybody's
  (`a_pad_never_takes_the_place_of_one_from_afar_nor_one_from_afar_a_pads`). Their press is heard once by the frame and
  once by a step (`a_press_from_afar_is_heard_once_by_the_frame_and_once_by_a_step`).
- **Players stay seated from scene to scene** (`has_the_players_of`), hidden while a scene asks for nobody else. A backend's `there` is told to `Controls` each frame
  (`have_these_pads`), as a pad may go while a scene opens or the settings are shown, when the game hears nothing.

## Pens and tablets

- **A pen is a pointer that also says how hard, how tilted and by which end** (`Pen`): `PenMoved` comes before the `PointerMoved` and
  the `PointerButton` it is, so whatever a mouse does a pen does, and who cares for the rest hears it first
  (`a_pen_says_how_hard_and_how_tilted_and_points_as_a_mouse_does`). Its end is the left button, its lower button the right one, its
  upper the middle one and a third goes back, as a compositor makes a mouse of a pen for a program that knows of none.
- **`pressure` is from 0 to 1 and nothing while it does not touch**; a pen that says nothing of it presses wholly. `tilt` is a `Lean`, 1
  lying flat (`tilted_by`). `PenLeft` lets everything of it go.
- **`TabletButton` is a button of the tablet itself**, counted from one, let go as the window loses the tablet or the tablet is unplugged
  (`the_buttons_of_a_tablet_are_counted_from_one_and_let_go_as_it_is_unplugged`). Its rings and strips are not heard.
- **Actions are bound to them as to anything** (`PenPart`): `PenTip` and `PenEraser` are held while that end touches, `PenLower`,
  `PenUpper`, `PenThird` and `TabletButton1` on are buttons, `PenPressure` and `PenTiltLeft`, `PenTiltRight`, `PenTiltDown` and `PenTiltUp`
  give by how much (`a_pen_gives_how_hard_and_how_it_leans_and_touches_as_a_button_does`). They are the first player's. A binding is
  never made by a pen moving over the menu that listens for one (`struck`): its press is a mouse's there.
- **A button bound to what gives by how much says how far** (`along`), 1 where a key holds it
  (`a_button_bound_to_what_gives_by_how_much_says_how_far_it_is_pressed`).
- **On Wayland it is the tablet protocol** (`pens.rs`): what is told of a tool is gathered and acted on at the `frame` that closes it, the move
  before what is pressed. One tool is near at a time; a puck and a lens are a mouse and no pen (`a_puck_is_a_mouse_and_no_pen`). It has its own cursor of
  the same shape, moves and sizes a window by the number of its press (`a_window_is_carried_by_the_press_of_a_pen`), and points at the frame
  as a pointer does. Bound at its first version, which has no dials. Without the protocol the compositor makes a mouse of the pen.

## Wayland

- **Laurus is a native Wayland client**, written on `wayland-client` and `wayland-protocols`.
  There is no winit and no X11 path: colour management, presentation feedback, fractional
  scale and pointer capture are protocols the engine must speak itself, and an abstraction
  made for every platform hides exactly those. A Wayland session is required on Linux.
- **libwayland stays underneath** (`wayland-client`'s system backend). A Vulkan surface is
  created from libwayland's own display and surface pointers, and the driver calls libwayland
  on them, so the pure-Rust wire implementation cannot be used while presentation goes through
  the Vulkan swapchain (`dependencies.md`).
- **A protocol the compositor lacks costs the feature it carries, never the window.** The core
  (`wl_compositor`, `xdg_wm_base`) is required and its absence is
  `ProtocolRequired`; everything else is bound when offered and its absence is logged once,
  by name, with what is lost
  (`a_compositor_that_offers_less_costs_what_it_carried_and_not_the_window`); one whose feature nobody asked for is
  not missed. Colour management is the case that matters most (`color.md`).
- **A window listens to every seat** (`seats.rs`), those there as it opens and those that come while it is
  (`every_seat_is_heard_and_so_is_one_that_comes_while_the_window_is_open`); with none it opens all the same and waits for one. What
  belongs to a seat is its own, in its `Seated`: the keyboard with its layout and what is composed on it, the pointer and what it holds,
  the frame's `Hand`, the pens, the clipboard, what is carried over the window. Every object of a seat carries its `SeatName`, and one
  that comes with an event, an offer or a tool, its `Owner`, so what is still told of a seat that went is passed over.
  - **The seam knows of no seats**: the events of all come as one stream, since a game's players are told apart by their pads and one keyboard
    is one player's. So what two hold is pressed once and let go once both have (`what_two_seats_hold_is_let_go_once_both_let_it_go`),
    `Modified` is what any holds, `PointerLeft` comes as the last pointer leaves, and the window is focused while any seat's keyboard is in it.
  - **A seat that goes takes up with it what it held**, its keys, buttons, pen and the buttons of its tablets, and nothing another holds
    (`a_seat_that_goes_takes_up_with_it_all_that_it_held_and_nothing_of_the_others`); so does one whose keyboard or pointer alone is unplugged.
  - **What is asked of the compositor is asked of one seat**: a move or a resize of the seat that pressed last, copying and pasting of the seat
    heard last. The shape of the cursor and holding the pointer are asked of all.
- **The surface's size is the compositor's to say.** A configure that suggests a size is
  obeyed; one that suggests none leaves the size asked for. The scale comes one of three ways,
  `Scaling`: the fractional-scale protocol with the viewport, the surface's preferred whole
  scale with the viewport, or that whole scale set on the buffer where there is no viewport.
  Nothing rounds a fractional scale to a whole one or assumes one
  (`a_window_on_a_fractionally_scaled_output_is_sized_in_its_pixels`).
- **A window fills the screen when the compositor says so**: `fill_the_screen` asks, `fills_the_screen` is
  what the last configure said, and taken back it has the size it had
  (`a_window_fills_the_screen_and_goes_back_to_the_size_it_had`). `F11`, the context `window`, and the
  verb `fill_the_screen` ask it of the session, which remembers it as preferred; the editor's window is the
  editor's own.
- **A window is never asked to be smaller than `least`**, an `Extent` of the `Request`: a game's is held to the size
  the game asks for where that is smaller still (`window_for`), since a least size past the size makes no sense.
- **A game says that it is one** (`is_a_game`), so the display may be driven for little delay; the editor does not, playing
  or not.
- **The session does not go idle while a game is played**: `keep_the_screen_lit` is said every frame and the backend
  tells only what changed (`Awake`). `Session` asks it while its window has the keyboard, the settings are
  closed and the world goes on, neither paused nor at no pace, and in the editor only while the scene is played
  (`the_screen_is_kept_lit_only_while_a_game_goes_on_before_whoever_plays_it`). That a window nobody sees holds
  nothing is the protocol's own.
- **A window started from another takes the focus with the token it was handed** (`Token`), read from
  `XDG_ACTIVATION_TOKEN` by `Window::open` alone and spent before the first commit, so it counts as the window appears
  (`a_window_handed_a_token_takes_the_focus_where_another_is_not_given_it`). It is text from outside: a long one, one
  with a null and one that is no text is passed over. The variable stays set, since taking it out is `unsafe`: nothing here
  starts another program while it runs, and what comes to takes it out of what the child is given (`env_remove`).
- **No text a file holds reaches the protocol with a null in it** (`without_nulls`): the client library panics on one,
  and a project's `name` is the title (`a_window_whose_name_has_a_null_in_it_opens_all_the_same`). The sink does the same
  with the name a game is heard under, and what else is said to either is the backend's own words.
- **An `Icon` crosses the seam as a square of pixels**, sRGB with the colour already times what it covers, of sides up to
  `LONGEST_SIDE`, and a `Request` carries one for each size. The compositor is lent them through shared memory and gives them back at
  once. It is said always, as the engine installs no desktop entry. `mark` draws the engine's own in code, and a
  project may name another (`scene.md`).
- **Who draws the title bar is asked for in the `Request`** (`Decorations`): a game asks the
  compositor, the editor draws its own. The compositor's answer is what counts, and `framing` says it
  with whether the window is maximized, tiled or fills the screen and whether it may be minimized
  or maximized, all as the last configure said
  (`a_window_is_answered_with_the_decorations_it_asks_for`). Of a window that asked the
  compositor and is not given a title bar, as on GNOME, the backend draws one (`ByTheBackend`, *A frame of our own*); it may
  be asked for outright too
  (`without_the_protocol_a_window_is_framed_here_unless_it_draws_its_own_and_misses_nothing`).
- **A window that draws its own is moved, resized and minimized by asking** (`steer`, a `Steer`):
  a move or a resize from an `Edge` is begun with the number of the last press of a pointer button,
  which a compositor allows it by, and maximizing is told back through the configure
  (`a_window_maximized_and_restored_is_told_so_and_sized_by_the_compositor`). From a move or a
  resize on, the compositor has the pointer and tells the window nothing of the release, so every
  button held is let go there, as it is when the pointer leaves while one is held.
- **A pointer over the frame is not over the window**: the application hears `PointerLeft` as it comes there and nothing of
  what is pressed, and files carried over it are refused.
- **Kernel key codes are mapped by one sorted table**, `PLACED`, searched by `key_at`. Its tests hold the order the search needs and that no code or key is placed
  twice.
- **The keymap is the compositor's, read by `kbvm`** (`typing.rs`), never one of our own making: it is
  capped, may include no file, and one that makes no sense leaves the layout there was. The pace of a
  held key is the compositor's too; the repeats are ours to make, inside `pump`, whose wait ends when
  the next is due, and what a late frame missed is made up by a few at most.
- **The caps are of the layout in use** (`caps_of_the_layout`), read anew when a keymap comes and when the group changes, never as a key goes down. Of several
  seats the board last heard from is asked. A dead key is called by the accent it writes struck twice
  (`caps_say_what_the_layout_the_compositor_tells_of_writes_and_change_as_the_person_switches`,
  `caps_say_what_the_layout_in_use_writes_and_a_dead_key_the_accent_it_puts_on_others`).
- **The cursor is one of the shapes the compositor draws** (`Cursor`, `point_with`), so it is the
  person's own theme at the display's own scale, **or a picture of the game's** (`PointerPicture`, `draw_the_pointer`): pixels, how
  many points they cover and the point of them that points. The window gives it to the compositor as a surface of its own for each seat (`pointers.rs`),
  as large as those points through a viewport at any scale, and never draws it itself
  (`a_pointer_is_drawn_by_a_picture_as_large_as_it_is_in_points_and_is_the_persons_own_again_after`,
  `a_pointer_that_comes_back_is_drawn_by_its_picture_again`, `a_compositor_takes_a_picture_for_the_pointer_at_a_scale_between_whole_ones`). A shape
  is asked for beside it and stands in where there is no viewport or no shared memory
  (`where_no_picture_can_be_shown_the_pointer_is_a_shape_as_ever`), over a frame the window draws itself, and for a pen, whose cursor is always a shape.
- **What is copied is text, and pasting never waits** (`clipboard.rs`). `ask_to_paste` asks whoever
  holds the text, and it is there some frames later (`take_what_was_pasted`); both ways through pipes
  that never block, moved along by `pump`, capped in bytes and given up after five seconds, so a
  program that hangs hangs alone. What the window copied itself it pastes without asking, and without
  the protocol that still works. A selection is set with the number of the last press heard, which is
  what a compositor allows it by
  (`what_one_window_copies_is_pasted_into_another_and_into_itself`).
- **A picture is pasted where the clipboard holds one and no words** (`take_the_picture_pasted`): the bytes of a PNG as they came, under a cap of their own and
  read by nobody here, so whoever takes them distrusts them. The window copies text alone
  (`a_picture_copied_elsewhere_is_pasted_whole_and_words_copied_beside_one_are_pasted_instead`).
- **What was chosen last is a second board beside the clipboard** (`Board::Primary`): `copy`, `ask_to_paste` and
  `take_what_was_pasted` all say which board they mean. Each board is a `Shelf` of its own over the same pipes,
  filled by `wl_data_device` for the clipboard and by primary-selection-v1 for the other, so a paste of one never
  waits on, or is taken for, a paste of the other. The window offers what was chosen, and pastes it by a middle press
  of the pointer, which it asks for there and then. Without the protocol the window keeps its own to itself and says
  so once, as the clipboard does
  (`what_one_window_selects_is_pasted_into_another_and_into_itself_apart_from_the_clipboard`).
- **Files are dropped through the data device that carries text** (`dragging.rs`, over the same `pipes.rs`), as a
  `text/uri-list`. What lists files is taken and to be copied, anything else refused, and the source is told when it is
  done, or a file manager would think it failed
  (`files_carried_over_the_window_are_followed_named_and_told_once_they_are_dropped`). The list is asked for as it comes
  over the window, which the protocol lets a client do to look at what it is offered, and the drop uses what was read; a
  program that tells it only once it is let go is waited for anew, and one that never answered asked again
  (`files_that_are_told_only_once_they_are_let_go_are_dropped_all_the_same`). A list that names no file here is gone and
  refused as soon as it is read, so its owner shows that it will not be taken
  (`a_list_that_names_no_file_here_is_gone_and_refused_once_it_is_read`).
- **A list is text from another program** (`uris.rs`): a `file:` of this machine, whole from the root, its path any bytes
  but a null, so one that is no UTF-8 is a path all the same. What is none of this is passed over and said once, and
  the rest is taken (`what_is_no_file_here_is_passed_over_and_the_rest_is_read`).
- **An input method is spoken to through text-input-v3** (`composing.rs`), enabled only while a box is typed
  in, with the caret's rect and a password's purpose for a secret; its events are gathered and acted on at the
  `done` that closes them, as the protocol asks. **A caret that only moves is not told while something is
  composed**: KWin answers each commit with a bare `done`, which says that nothing is composed any more.
  **The text around it is told with why it changed**, by the input method itself or otherwise, so one drops what it was at when a
  person types past it. What it takes back it says in bytes of the text it was told last, and that is counted there into whole letters, held to
  those there are (`whole_letters_within`): two numbers and no more, so it has a test of odd ones and no fuzz target
  (`an_input_method_is_told_the_text_around_the_caret_and_takes_letters_back_there`).
  KWin without an input method goes as far as `enter`, taking the caret and answering, which is what the
  hosted test sees (`a_window_that_takes_text_is_heard_by_a_compositor_with_no_input_method_and_hears_nothing`);
  composing itself is driven through the `Conversation` and through `StandIn`.
- **A window with no picture is not on screen.** Where no renderer presents into it, `blank`
  attaches one opaque black pixel stretched by the viewport, which maps the window and lets
  it take the keyboard; without the two protocols that needs it answers `ProtocolMissing`.
- **A connection that ends is an error, never a hang**: `pump` reads through a poll bounded
  by its `Wait`, and a compositor that has gone answers `Connection` or `Dispatch`
  (`a_compositor_that_went_away_is_an_error_and_not_a_hang`).
- **The pointer is taken through the protocols for it** (relative motion and a constraint,
  `held.rs`), never by warping. `hold_the_pointer` asks, `PointerHeld` says when it is so and
  when it no longer is, and while it is the cursor is hidden and `PointerPushed` carries how far
  the pointer would have gone, in pixels. It is given back when focus leaves, and is not taken
  again until it is asked for. Without the protocols nothing is held and the pointer's own
  movement is what there is, so whoever looks around with it hears both, as `Walk` does.
- **`Seen` says when a picture reached the display** and how long one refresh of it lasts, for
  the next picture after `ask_when_the_next_picture_is_seen`, which gives the `Picture` its number; one that was
  replaced before it was shown is `NeverSeen`
  (`pictures_are_told_by_their_numbers_to_be_seen_and_when_on_our_own_clock`). The time crosses the seam as an
  `Instant`, whatever clock the compositor counts by. The request rides
  on the commit the driver makes when it presents, so it is asked just before drawing.
- **`wp_presentation` is bound at its first version on purpose**: there a refresh of nothing says that the display
  refreshes as pictures come (`refresh` is `None`), which the second hides behind the fastest it can.
- **The driver owns the protocols that hold a picture back.** Mesa makes the fifo and the commit-timing object of a
  surface for every swapchain, whatever its mode, and the tearing one where it presents at once. A surface may have
  one of each, and a second ends the connection, so laurus makes none of them, and learns when pictures are shown
  from feedback alone, which any number may ask for. What is done with it is `scene.md`'s, *When a frame is begun*.

### A frame of our own

A game asks the compositor for its title bar, and one that decorates nobody's windows leaves it to the backend (`frame.rs`).

- **It is drawn beside the game's picture and never into it.** The title bar, the sides, their shadow and the line around are
  four surfaces under the window's own (`Part`), each a picture in shared memory. So a game's size is what it draws, a
  capture has nothing of them, and the renderer knows of none. They wait for the window's next picture to be shown, so
  the frame and what it is around change size together.
- **The size a compositor suggests is of the window with its title bar** (`within_the_frame`), and so are the geometry and the
  least size told to it; the size asked for in a `Request` is the game's alone, as it is where the compositor decorates.
- **It is gone while the window fills the screen**, and has neither sides nor shadow while maximized or tiled (`lies_free`)
  (`nothing_of_the_frame_is_there_while_the_window_fills_the_screen_and_all_of_it_is_after`).
- **It looks and behaves as the editor's bar does, out of one place** (`frame.rs` of `laurus-platform`): the colours, the
  height, which controls there are and in what order, their marks, and what an edge reaches (`Edge::held_at` by a `Grip`).
  The editor's edges are held from within, since its window ends there; these from outside, in the shadow, so no point of
  the game's picture is taken from it. The drawing itself is apart, egui's there and `painted` here.
- **Every point is painted at the scale of the display** (`painted.rs`), and the bar, the shadow and
  the corners are multiples of four points, so a side begins and ends on a whole pixel at every scale of quarters. A picture is painted again only as its `Look` changes.
- **Its colours are encoded as what an undescribed surface is taken for** (`UNDESCRIBED`), since nothing is declared of them:
  taken as they are written, the darkest would be twice as bright beside a described window
  (`the_ground_is_written_as_a_surface_nothing_is_said_of_is_read`).
- **The letters of the title come through the seam** (`Letters`, in the `Request`), as the backend has no fonts: a game's are
  the interface's own. A title too long fades before the controls.
- A press on the bar moves the window once it is carried a few points, so a second press on it can still maximize; a control
  acts as it is let go; the right button offers the compositor's own menu of the window (`Hand`).

KWin forgets to tell a window that the button was let go which ended a move or a resize, so the tests press once more after each.

### Testing a window

`crates/laurus-wayland/tests/hosted.rs` hosts a compositor for a test: `Compositor::hosted`
starts `kwin_wayland --virtual` and `open_over` opens the window on its socket. What keeps it
off the desktop it runs on:

- **A socket of its own**, named by the process id and a counter, beside the live one.
- **Scratch `XDG_CONFIG_HOME`, `XDG_DATA_HOME`, `XDG_CACHE_HOME` and `XDG_STATE_HOME`** under
  `CARGO_TARGET_TMPDIR`: a hosted KWin writes its output layout to the configuration folder,
  the live compositor's otherwise.
- **No session bus**: `DBUS_SESSION_BUS_ADDRESS` names a socket that does not exist, so
  nothing on the live bus is activated or renamed.
- **Stopped by its own process id**, never by name, and what it left is removed with it: its
  scratch folder, its socket, the socket's lock, and the input socket KWin names after its own
  process id (`a_hosted_compositor_leaves_nothing_in_the_runtime_folder`).

**What a test hosts goes with it, however it ends**: the compositor, the sound server and the bus of
a screen reader are each started by a watcher (`watched.rs`, a few lines of `sh`) that reads a pipe
only the test writes to. `Watched` closes it when dropped and waits; the kernel closes it when the
test is killed. At its end the watcher kills the server's process group (`setsid`), so what the
server started goes too (the accessibility bus of `at-spi-bus-launcher`), and removes what was left.

- **The watcher has a process group of its own** (`process_group`), since nextest and a terminal's
  Ctrl-C signal the test's.
- **A parent-death signal would not do**: `kwin_wayland` has a file capability, which clears it, it
  fires when the starting thread ends, and asking for it takes `unsafe`.
- **Every watcher of one scratch folder removes it**, so the last to end does so after the others'
  servers are gone; removing it is tried again, since two doing so at once can fail.
- Each kind has a test that kills a test hosting it (`killed.rs`, as
  `a_hosted_compositor_is_gone_with_a_test_that_is_killed`).

Two things stand beside it. `without` (`narrowed.rs`) is a relay between a window and the compositor that keeps chosen
protocols out of the registry, and `what_is_missed` hears what the window logs as lost. `Witness` and `Launcher`
(`witness.rs`) are a client of the test's own: the one is told by the compositor when the session goes idle, the other has a
window, the focus and a token to hand over. A new window takes the focus from any other unless `hosted_under` is given rules that guard it.
`Carrier` presses, carries and drops with a pointer of its own through KWin's fake input, which the hosted compositor lets
anyone use; it raises whatever files are carried over, so a window that filled the screen hides the one they came from.
`Taskbar` (`laurus-runtime/tests/taskbar.rs`) closes a window or fills the screen with it as a person's taskbar does, and finds
it by its uuid, since KWin takes a window asked for by number to be gone at once.
KWin refuses an icon that is no square with a protocol error, and says nothing of a least size or of what a window shows, so
those two are tested as what is asked for.

**`StandIn` is a compositor of the tests' own** (`standin.rs`, on `wayland-server`), for what KWin has none of where it is hosted: tablets, seats that come and go, and an input method.
It runs on a thread, says what a test tells it to (`does`) and speaks only the requests the window makes there. It draws nothing and
holds a window to no rule but those of the wire, so what a real compositor does with a pen is not seen by the tests.

The output's scale is seeded through that layout file (`output_layout`), since KWin 6.8's
virtual backend takes `--scale` as a larger mode and leaves the scale at one. The tests fail
where no compositor can be hosted; `LAURUS_HOSTED_COMPOSITOR=skip` passes over them.

## Windows

Promised, not started. It arrives as backends filling the same two seams and nothing above
them changes. Until then, **a Linux-only assumption does not leave a backend crate**: a path,
a protocol name, a file descriptor or a system call in `laurus-platform`, `laurus-render` or
`laurus-runtime` is a defect. Once a Windows backend exists the workspace is cross-checked
from Linux before each push.
