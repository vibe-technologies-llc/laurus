---
paths:
  - "crates/laurus-platform/**"
  - "crates/laurus-wayland/**"
  - "crates/laurus-evdev/**"
  - "crates/laurus-input/**"
---

# Platform

## The seam

- **`laurus-platform` is vocabulary and contracts with no backend**; `laurus-audio` likewise for sound.
- **A backend is a crate, empty off its system** (`laurus-wayland`, `laurus-atspi`, `laurus-pipewire`), dependencies in the
  target's table, so the workspace builds everywhere.
- **Only `laurus-runtime` names a backend**, so tests drive the rest with one that opens nothing.
- **What a picture is presented through crosses unnamed** (`presented_through`): the backend and `laurus-vk` agree on the
  type, so no raw pointer passes between crates that forbid `unsafe`.
- Pads are behind `Gamepads` (events, list, `Rumble`, `Motion`, `PadLight`, which may be named), knowing no players; a screen reader behind
  `Reader`, told a `Reading` or a `TreeUpdate` (`accessibility.md`, `editor-aloud.md`).
- **Display and pixel colour cross as `ImageDescription`** of `laurus-color`: `preferred`, `declare`,
  `PreferredDescriptionChanged`. A backend managing no colour takes only what an undescribed surface is read as (`color.md`).
- **The engine owns its loop**: `pump` sends, reads, appends events, waiting at most `Wait`. Nothing calls back into the
  engine; frames are paced by renderer and compositor feedback.

### Sizes

- **A size asked is never zero, a pixel size never guessed**: `Extent` is compositor units, `Size` pixels.
- **`Scale` counts in parts of 120** (`PARTS_OF_ONE`). `in_pixels` alone scales a length, rounding halves away from zero as
  fractional-scale requires. Event positions are pixels, unrounded (`position_in_pixels`).

### Events

- **`Resized` is every window's first event**, then only when pixels or scale change.
- **A game asks for actions, never keys** (`laurus-input`: `Controls`, contexts, `Reads`, `Input`).
  - Frames and fixed steps listen apart, so a tap between frames is heard once by each and a push never counted twice.
  - The last context entered takes what it binds; a key held as a context comes or goes is not heard by the other until
    pressed again, so closing a menu does not jump. The upper of two same-named actions answers.
  - An action may be passed over for some players (`pass_over_for`): it reads nothing and leaves its keys to the contexts
    below. A key held as that changes is deaf to whoever would newly hear it until let go.
  - Bindings are text (`written`, `laurus bindings`), a person's over the game's; unknown actions are passed over, an
    unreadable file changes nothing and is logged.
  - **A person binds each game apart** (`games/<project>/bindings.toml`, `bound_as_this_person_likes`), with their plain
    `bindings.toml` beneath. **The menu writes the game's file only**, never the plain one except where a scene has no
    project, and does not copy the plain one in. A reset says `"as-it-is-made"` where the plain file differs, or it would be
    undone. `changes` writes only what this person changed, keeping unknown entries. Sensitivity and inversion apply before
    taping. Binding, holding and clashes are in `accessibility.md`.
  - A `Taped` frame is its length and what was asked, not keys, so tapes replay under any bindings.
  - **Sticks and triggers give by how much** (`gives_by_how_much`): the largest of two sides counts, a key giving all. As a
    button, pressed past a half and released under two fifths. `dead_zone` is round, taken off first. `SWIVEL` is apart from
    a pointer's turn, going by the square of the lean.
  - **The pad's own turning is `Reads::Turn`**, degrees right and down (*Motion*), and a context above that takes the pointer or
    a turning takes it.
  - **An action is asked by name** (`holds_by_name`, `pushes_by_name`) for tests and tapes, masked by contexts as keys are.
- **A key is a place, not a character** (`Key`, US labels; `Unplaced` keeps the number).
- **What is on a cap is asked of the window** (`caps`, `Caps::of_a_board_that`): capitals only where the board has them with
  Shift (Turkish İ and I); nothing for non-writing, space, control or numpad keys. No layout means key names.
- **What a key types is `Typed`** (keymap and locale dead keys), as is `KeyRepeated`, which no action hears; nothing is typed
  with ctrl, alt or logo. `typed_by` names a shortcut's key.
- **Input methods**: `Written` and `Composing` (whole each time, empty when over). A window says `takes_text` with the caret
  (`Writing`) every frame. Surrounding text crosses (`Surrounding`, cut between letters to one message), and `TakenBack`
  counts letters, never bytes. **A secret is never told and nothing is taken from it.**
- A scroll is one event a pointer frame with pixels and notches side by side.
- **Carried files are `FilesOver` until `FilesGone` or `FilesDropped`**, the pointer silent meanwhile; `FilesNamed` comes
  once, maybe late, and the drop says them again. Paths say only what is carried. The engine acts on none in games.

## Pads

- **A gamepad is read from kernel event devices** (`Pads`, `laurus-evdev`). Strikes are said only with the keyboard focused
  (the kernel tells everyone); `PadCame` and `PadGone` always.
- **A returning pad keeps its `PadId`** (`Numbers`: its own name, else what and where), bounded in memory, `MOST_PADS`
  opened. A `PadState` diffs by `says_since`; an unplugged pad releases all before it is gone.
- **What is a pad is asked of sysfs once a second and nothing else opened**, since open and close can block longer than a
  frame. An unreadable one is retried (rights come late); a non-pad is remembered by inode.
- **Buttons are named by position** (`PadButton`). Xbox drivers name by letter, swapping X and Y, so `Maker` says who means
  which.
- **Rumble runs on its own thread** (`Shaker`) with its own handle, since a program-made pad (Steam) may make the kernel wait
  30 s; only the newest rumble is told. The kernel drops effects on close, so a crash leaves nothing shaking.
  `Shaking` (`rumble.rs`) picks pads played since a key or mouse button (first player's only, where several play). A pad
  without motor or write access is played and said once.
- **A pad with no kernel driver is numbered buttons** (`Kind`, `wired`, `PadWired`, heard by no action) until the person names
  them (`Wires`). A known one may be named too, for a driver that has them wrong, and reads through the driver again once
  forgotten. Kept per `PadModel` (vendor, product, version) in `pads.toml` (`NamedPads`), for all games since wiring is the
  pad's. An untouched axis is not believed; a lone trigger takes the whole axis, two sharing have half each.
- `LAURUS_VIRTUAL_PAD=1` runs tests over virtual pads; opt-in since the desktop sees them, and they take turns. The kernel
  says nothing of whose a virtual motion device is, so the test describes them itself (`looked_for_in`).

### Motion

- **A `Motion` is turning in radians a second, gravity in g and how long it lasted**, in the pad's own axes: right, up out of
  its face, toward who holds it, turning by the right hand. A backend turns its own into these (`Lies`: Nintendo's sensor lies
  otherwise).
- **The kernel gives it a device of its own**, paired with its pad by the parent both hang from, else by name, else by port
  (`Kin`), never by order. Akin to no pad, as a laptop's, it is never opened.
- **It is open only while an action turns by it** (`feel_motion`, `wants_motion`), as that may switch a Steam pad's sensor on,
  and read on its own thread (`Feeler`): the kernel keeps some fourteen readings, fewer than a slow frame lasts. Time is the
  pad's clock, a gap counted to `Motion::LONGEST`.
- **An action gets angles, not a speed**: a share of the pad's own turn, alike at any frame rate.
  `aim = { motion = 1.0, acts = "while-held", held = ["PadLeftTrigger"] }`, `acts` one of `Acts`. The engine's `aim` acts
  `never` until project or person says otherwise. What is held for it is heeded, not taken, so it may be another action's.
- **Yaw is about the way up, however the pad is tilted** (`Steady`): gravity, carried on by the turning and levelled over a
  second. Pitch is about its right laid level, fading where it stands on edge; rolling turns nothing.
- **Drift is learnt at rest alone**, never from a turn on purpose: after a second lying (`LIES_AFTER`), or held still for three
  within half a degree a second of what is known, which follows warmth. A hand trembles, a table does not; a turn as steady as
  a table is taken for rest after ten seconds.
- **Until a pad first lay, turns under 2 degrees a second are not heard** and under 4 in part, its drift being unknown. It is
  kept across scenes, learnt under the settings too, and forgotten at unplugging.
- Under 8 degrees a second a turn is eased over 60 ms, what is held back paid whole; quicker ones pass at once.

### Light

- **A pad shines in its player's colour** (`lit_in`), a joiner's in their number's, one nobody holds as it was found, until a script
  says otherwise (`script.md`). What is edited lights nothing.
- `Lighting` tells a pad only what changed; `Lamp` writes it on its own thread, to one lamp of three colours or three of one,
  and gives back what it found at leaving; a crash does not. Nintendo's and Steam's have no coloured light.
- **Neither motion nor light is a person's by default**: systemd hands over the pad's own device alone. Refused, each is tried for
  a second, said once and gone without; the README has the udev rules.

### Players

**Only `Controls` (`laurus-input`) makes players of pads.**

- **Until a game asks, there is one player with keyboard, mouse and every pad**, the hardest-leaning stick heard.
- **`ask_for_players`** (up to `Player::LAST`): a pad is nobody's until a button (not stick or trigger, which drift). The
  first has keyboard, mouse and the pad they were using. A pressed pad goes to a player lacking one before making a new one.
  **The joining press does nothing else.**
- A pad unplugged releases all and keeps its player's place; `send_away` lets a player go (the first only loses the pad).
- `first_keeps_to_the_keyboard` gives the only pad to player two; the Controls page overrides a script
  (`a_person_keeps_the_first_to_the_keyboard`).
- **An `Input` is everybody's; `of` a player is theirs.** Naming no player means all pads and keyboard as one, so menus,
  interface and old scripts answer any pad. The tape keeps who.
- **Bindings are shared, and so is a context unless `enter_for`** some players; each has own `Ears`. Unnamed hears what the
  first does; non-players read the first's context.
- **A `person.player` is led by that player alone.** `Companions` play others at this screen, before each step, with the
  first's moves; one picture and flight are the first's, and without eyes of their own walk goes as the picture looks.
  A scene with a second player lets two play, a script overriding; who leaves lets the person stand.
- **The world is near to, and minds notice, everyone at this screen**, not the first alone: each companion's person is
  looked from (`where_companions_are`: regions, cloth, cables, swings, feet) and holds its region (`regions.md`), and a
  mind with no one named has one of them (`everyone_who_plays`, `minds.md`). The picture and the ears stay the first's,
  and `player()` means the first to scripts.
- **A network joiner is a player** (`net.md`): `seat_one_from_afar` takes the lowest free number, pads never cross them,
  `hear_from_afar` is heard under their number only, once per frame and step.
- Players stay seated across scenes (`has_the_players_of`); a backend's `there` is told each frame (`have_these_pads`).

## Pens and tablets

- **A pen is a pointer that also says pressure, tilt and end** (`Pen`): `PenMoved` precedes the matching pointer events; ends
  and buttons map as compositors map a mouse.
- `pressure` is 0 to 1 while touching, full where unsaid; `tilt` is a `Lean` (`tilted_by`); `PenLeft` releases all.
  `TabletButton`s count from one and release on unplug or loss; rings and strips are not heard.
- **Actions bind to them** (`PenPart`): ends held, buttons, pressure and tilt give by how much, first player only. A pen
  moving over a listening menu binds nothing. A button bound to an amount says `along`, 1 by a key.
- **Wayland uses the tablet protocol** (`pens.rs`), acting at `frame`, move before press; one tool at a time, pucks and lenses
  are mice; own cursor; moves windows by its press number; bound at version 1. Without it the compositor makes a mouse.

## Wayland

- **A native client** (`wayland-client`, `wayland-protocols`), no winit or X11, since colour management, presentation,
  fractional scale and pointer capture must be spoken directly.
- **libwayland stays underneath**: the Vulkan driver calls it on the surface's own pointers (`dependencies.md`).
- **A missing protocol costs its feature, never the window.** `wl_compositor` and `xdg_wm_base` are required
  (`ProtocolRequired`); others are logged once by name (`a_compositor_that_offers_less_costs_what_it_carried_and_not_the_window`).
  Colour matters most (`color.md`).
- **Every seat is heard** (`seats.rs`), its state in `Seated`, objects tagged `SeatName` and `Owner` so late words of a gone
  seat are dropped. The seam knows no seats: one stream, a button released once both let go, focus while any is in. A gone
  seat releases only its own. Move and resize ask of the last presser, copy and paste of the last heard, cursor and grab of all.
- **The size is the compositor's**: obey a suggestion, else keep the request. Scale comes three ways (`Scaling`); a
  fractional scale is never rounded or assumed whole.
- Fill the screen: `fill_the_screen`, `fills_the_screen` from the last configure; F11 and context `window`, remembered by the
  session.
- **Which screen is filled is the person's** (`ON_SCREEN`, `screens`, `choose_the_screen`, and `screen` of a `Request`). The
  backend tells a `ScreenNamed` each (make, model, connector, from `wl_output`); one that tells none hides the row.
  - It is kept by those words, never by a number: the same three, else the only one of that make and model (`screen_meant`),
    so a screen moved to another port is found. Two called alike are told apart by their connectors (`screens_called`).
  - **One that is gone is left to the compositor, said to be gone and kept**, and filled again as it returns.
  - **KWin leaves a window that fills a screen where it is** when asked for another, so the window leaves it and fills again.
  - A session tells the window the choice for a played game alone.
- Least size is `least`, held to the game's asked size (`window_for`). `is_a_game` asks low latency. `keep_the_screen_lit`
  every frame while a focused game runs unpaused, no settings (`Awake`).
- **A spawned window takes focus by `XDG_ACTIVATION_TOKEN`** (`Token`, `Window::open` only, before the first commit; odd text
  passed over). The variable stays set (unsetting is `unsafe`), so a child process gets `env_remove`.
- **No NUL reaches the protocol** (`without_nulls`): the client library panics, and project names are titles. The sink does
  the same.
- An `Icon` is square sRGB premultiplied, up to `LONGEST_SIDE`, one per size, lent through shm; always said (no desktop entry
  installed). `mark` draws the engine's.
- **Decorations are asked in `Request`** (`Decorations`); the compositor's answer counts (`framing`). Without them, the
  backend frames a game (`ByTheBackend`, *A frame of our own*).
- **A self-framed window moves and resizes by asking** (`steer`, `Edge`) with the last press number; the release is then never
  told, so held buttons are released there, as on pointer leave. A pointer over the frame is not over the window, and files
  there are refused.
- Kernel key codes map by the sorted table `PLACED` (`key_at`).
- **The keymap is the compositor's, read by `kbvm`** (`typing.rs`): capped, no includes, a bad one keeps the old. Repeats are
  ours inside `pump`, a few at most after a stall. Caps (`caps_of_the_layout`) are re-read on keymap or group change, from the
  last board heard; a dead key is named by the accent struck twice.
- **Cursors are the compositor's shapes** (`Cursor`, `point_with`) or a game's `PointerPicture` as its own surface per seat
  and per tablet tool (`pointers.rs`, `draw_the_pointer`) sized by viewport; a shape stands in without viewport or shm, and
  over our frame.
- **Clipboard is text and pasting never waits** (`clipboard.rs`, `ask_to_paste`, `take_what_was_pasted`): non-blocking pipes
  moved by `pump`, capped, dropped after 5 s; our own pastes need no asking. Set with the last press number. A PNG is pasted
  raw and unread where there are no words (`take_the_picture_pasted`). `Board::Primary` is a second `Shelf` over the same
  pipes, pasted by middle press.
- **Drops use the data device** (`dragging.rs`, `pipes.rs`, `text/uri-list`), copy only, source told when done or it thinks
  it failed. The list is read on entry and re-asked if the source tells it only on drop; a list with no local file is refused
  at once. `uris.rs` distrusts it: local absolute `file:`, any bytes but NUL.
- **Input methods by text-input-v3** (`composing.rs`), enabled only over a box, password purpose for secrets, acted on at
  `done`. **A caret that only moves is not told while composing**: KWin answers each commit with a bare `done` that clears it.
  Taken-back bytes are counted into whole letters (`whole_letters_within`). KWin without an IM only reaches `enter`;
  composing is tested by `Conversation` and `StandIn`.
- **A window with no picture is not on screen**: `blank` maps one black pixel (`ProtocolMissing` without it).
- **A lost connection is an error, never a hang** (`Connection`, `Dispatch`).
- **The pointer is held by the protocols, never by warping** (`held.rs`: `hold_the_pointer`, `PointerHeld`, `PointerPushed`),
  returned on focus loss. Without them movement is all, so look-around code hears both (`Walk`).
- **`Seen` says when a picture reached the display** and the refresh, after `ask_when_the_next_picture_is_seen` just before
  drawing; a replaced one is `NeverSeen`; times cross as `Instant`.
- **`wp_presentation` is bound at version 1 on purpose**: a refresh of nothing says variable refresh, which version 2 hides.
- **Mesa owns the fifo, commit-timing and tearing objects** of a surface, and a second ends the connection, so laurus makes
  none and learns from feedback alone (*When a frame is begun* in `scene.md`).

### A frame of our own

- **Drawn beside the picture, never into it** (`frame.rs`): four shm surfaces (`Part`), so a game's size is what it draws and
  captures lack them; they wait for the next picture so both resize together.
- **The suggested size includes the title bar** (`within_the_frame`); the `Request` size is the game's alone. No frame while
  filling the screen, no sides or shadow while maximized or tiled (`lies_free`).
- **Colours, height, controls, marks and edges are shared with the editor's bar** (`frame.rs` of `laurus-platform`, `Grip`);
  edges are held from outside, in the shadow.
- Painted at display scale (`painted.rs`) in multiples of four points, repainted only when `Look` changes. **Colours are
  encoded as an undescribed surface is read** (`UNDESCRIBED`), or the darkest would be twice as bright. Title letters come
  through `Letters`.
- A press moves only once carried a few points (so double press maximizes), controls act on release, right button opens the
  compositor's menu (`Hand`).

KWin forgets the release that ended a move or resize, so tests press once more after each.

### Testing a window

`crates/laurus-wayland/tests/hosted.rs` hosts `kwin_wayland --virtual` (`Compositor::hosted`, `open_over`), kept off the
desktop:

- its own socket; scratch `XDG_*` homes (a hosted KWin writes its output layout there); `DBUS_SESSION_BUS_ADDRESS` pointed
  at nothing; stopped by pid, never by name, leftovers removed.
- **What a test hosts goes with it however it ends** (compositor, sound, reader bus): a `sh` watcher (`watched.rs`, `Watched`)
  reads a pipe only the test writes, has its own `process_group` (nextest and Ctrl-C signal the test's), and kills the
  server's `setsid` group. A parent-death signal would not do (kwin's file capability clears it, it fires on thread end,
  needs `unsafe`). Cleanup is retried, several watchers removing one folder. Each kind has a test in `killed.rs`.

Helpers: `without` (`narrowed.rs`) hides protocols, `what_is_missed` hears losses; `Witness`, `Launcher` (`witness.rs`);
`Carrier` uses KWin's fake input and is hidden by filled windows; `Taskbar` (by uuid, since KWin takes a numbered window as
gone). `hosted_under` guards focus. `Compositor::with_screens` hosts several screens of the scales given, and
`StandIn` plugs screens in and out. KWin refuses a non-square icon and says nothing of least size or content, so those are
tested as asked. **`StandIn`** (`standin.rs`) is our own compositor for tablets, seats and IMs, drawing nothing and holding
only wire rules.

The output scale is seeded through the layout file (`output_layout`): KWin 6.8 takes `--scale` as a larger mode. Tests fail
where no compositor can be hosted unless `LAURUS_HOSTED_COMPOSITOR=skip`.

## Windows

Promised, not started: backends filling the same seams. **A Linux-only assumption never leaves a backend crate** (path,
protocol, fd or syscall in `laurus-platform`, `laurus-render` or `laurus-runtime` is a defect). Once it exists the
workspace is cross-checked from Linux before each push.
