---
paths:
  - "crates/laurus-atspi/**"
  - "crates/laurus-color/src/dichromacy.rs"
  - "crates/laurus-core/src/reading.rs"
  - "crates/laurus-input/**"
  - "crates/laurus-interface/**"
  - "crates/laurus-platform/src/reader.rs"
  - "crates/laurus-render/src/overlay.rs"
  - "crates/laurus-render/shaders/laid.slang"
  - "crates/laurus-runtime/**"
---

# A game for whoever plays it

What a person needs otherwise than the author has it is set in Settings and reaches every game with nothing written
for it (`Accessibility` and `Controls` pages; words in `interface.md`, subtitles in `video.md`, crouching in
`physics.md`). **What is edited, captured or pictured for a save is as authored**, except that a save's picture keeps
depth of field and smear off where the person turned them off.

## What is pressed

- **Every action is bound anew by keys alone, pad alone and pointer alone**
  (`everything_that_is_bound_is_bound_anew_by_keys_alone_by_a_pad_alone_and_by_a_pointer_alone`).
- Each action has a page listing its sources. Listening gives up after `LISTENS_FOR`, as the cancelling click is itself
  bindable.
- **A taken source is said before binding** (`Clash`): take, share or leave. Actions clash in one context or if
  `are_heard_together`.
- **A key may be held with another** (`Source::Together`): struck so, the second does only what both do, until struck
  again, and nothing is left for what lies below. The held one still does its own, so no clash with the lone key. No
  sticks, no three.
- Bindings are heard on release, so a second can be struck (`Picking`); wheel and stick at once.
- Actions are named by what they do, never by side (`title_in`).
- **Held can be pressed once** per side (`is_pressed_once`, `press-once` in `bindings.toml`); pressing one side drops
  its opposite; `pressed` is still heard each press.
- **Looking across and up are set apart**: `SPEED`, `STICK_SPEED` and `MOTION_SPEED` are the speed of both, and
  `UPWARD_SPEED`, `STICK_UPWARD_SPEED` and `MOTION_UPWARD_SPEED` that of up and down as a share of it, one unless said. A
  stick's share is of its lean once squared (`leans_once_squared_by`), so it holds however the stick leans.
- Stick settings `STICK_SPEED` (a root of the choice, as turning goes by lean squared, `follow_the_stick`),
  `INVERT_STICK`, `STICK_REST`; applied before taping.
- Aiming by moving the pad (`platform.md`, *Motion*): `MOTION_AIM` says when, as the project has it until said, `MOTION_SPEED`
  how much and two settings turn either axis about. What is held for it is listed only where that counts
  (`heeds_what_is_held`).
- Left or right stays in the row while it has anything that way; down from a tab goes into its page.

- **A game's own script binds the same way** (`listens_on`, `choices.rs`): the next press replaces what the action has of
  that kind, keys and pointer or pad. Escape, F10, Guide, `LISTENS_FOR`, focus lost, the settings or console opening or the
  asking script going give up, so what opens Settings cannot be taken. Events of a hand reach nothing else meanwhile. A
  clash waits for `settle_clash` (take, share or leave), the same clashes as the menu's (`are_heard_together`).

## What is seen

- **`HELPED_TO_SEE` parts colours a dichromat confuses** (`Dichromacy`, `HELPED_BY`), simulated as Viénot, Brettel and
  Mollon (1999), tested against their figures.
- What is lost is moved along a primary the person tells apart, luminance kept: one linear matrix, grey stays grey.
- **It is the last thing before encoding** (`Helped`, `laid.slang`), world, interface and film alike; in the editor
  only over the played world.
- A style's `otherwise` names the style that rules for who parts colours (`Sees`; `interface.md`, *Styles*). Scripts
  ask `colour_seen`.
- Off, no pass is added and no number changes.
- **Things of the world take a colour by its meaning** (`means`, naming a style as `wears` does) on an `outline`, a `sprite`, a
  `shape`, a `decal`, a `lamp`, a `tilemap`, `water`, a `river`, `fog`, a `murk`, a `model`, a `ground` and a `basin`;
  `particles` alone have none (three colours over a life; an effect's `value` is what one leads), and a `label`'s panel wears
  styles already. The colour is the first the style, what it rests on or its `otherwise` says, of its words, picture,
  bar, tick, slider, scrolls, option, `takes_in` or panel (`colour_meant`). It is held beside the part (`as_meant`), never
  written over it, so what a lane, a script or a change writes is hidden while a meaning is found, and it is settled only
  where a part, a style or `Sees` changed (`colours_by_meaning`). A name that is no style with a colour leaves the written
  one and is logged once; `laurus check` finds both that and a name that is no entity, judged by the game's own lookup
  (`colour_named`) for a person who parts no colours.
- **Whatever draws or works out by such a colour asks `as_meant`.** Sprites, shapes, decals, lamps and outlines wait for
  their part to be marked changed. A tilemap, water, a river, fog, a murk, a model, a ground and a basin are **never marked
  changed** by a meaning (`WAITS_TO_BE_MARKED_CHANGED`), which would lay solids, shores, footings or tiles again. A tilemap's
  chunks and water's and a basin's sheets and falls are made again of the colour meant, a river keeps its course
  (`differs_in_colour_alone`), a ground redresses its covers in place without cutting tiles anew (`differs_in_tint_alone`), a
  model's `Askers` and `Placed` follow `Meant` directly so `Groundwork` lays no solid again, and weather leads a fog from the
  colour meant (`fog_as_led`).
- Words naming a key follow rebinding (`interface.md`, *Words that name a key*).
- **Less motion** (`CALM`): the interface only fades (`at_without_moving`), ease durations unchanged so scripts'
  timing holds; view motion stops (`physics.md`, *Through the eyes*; `VIEW_MOVES` scales it otherwise); `jolt` is
  still. A script shaking a camera itself asks `moves_less`. It is in `Pointing`, so on the tape.
- `DEPTH_OF_FIELD` and `MOTION_BLUR` can be turned off whatever the game asks (`lens.md`, *What a person says*).
- Words over the world are backed on request (`BACKED`) where what is behind hides less than
  `ENOUGH_OF_A_GROUND`; drawn, never laid out.

## Voices

Speaking to the others is bound anew, held or pressed once as any action; that the microphone is open is told aloud (`voices.md`).

## Reaching the settings

F10 and Guide open Settings anywhere. **A pointer-only player needs the game's menu to call `open_settings`**, as
`scenes/menu.toml` does. In the editor's play mode the editor's settings open.

## What is told to a screen reader

- **The screen is told as data, a `Reading`** (`laurus-core`, since interface and backend are blind to each other),
  made by `Interface::reads`, so game panels and Settings are told alike. Speech is the reader's.
- **A button is named by `called`, else its words, else those beside it**; with both, the words are its value. A
  picture button, panel or bar is told only by `called`.
- Options say whether chosen; a button's hover word is its description (`described`), come or not. While carrying, the
  places are told instead.
- A panel saying nothing is passed over, its content told. Hidden or faded is not told; scrolled out is.
- **The panel that holds (`keeps_to_itself`, `interface.md`) is told as a modal dialog**, named by `called`, else the words in it
  that no button has. Nothing behind it is told but what `speaks_up`. A button that is off is told as unavailable
  (`is_off`) and offers nothing to do.
- `speaks_up` speaks a panel as it appears or changes, for one-off things, never what ticks.
- A multi-line field is told a line for each row it shows: `Typed` says where each begins (`rows_begin`, bytes of what it
  says), gathered from the shaped words each time the interface is laid out, and `laurus-atspi` makes a text run of each,
  breaking after every `\n` too. A caret where a row was wrapped is at the beginning of the next, as it is drawn. A place
  that is no letter's beginning is passed over; runs stop at `MOST_RUNS_OF_A_FIELD`, so no run's id meets an entity's.
  A secret is told as dots.
- **A reader's requests are done as a hand would** (`Asks`), for buttons alone: a `Stroke` by stable id in a game, so
  taped. A rebuilt Settings page has new ids (`told_as`), and a story's id-less buttons are pressed by `Wishes`
  (`story.md`).
- **`Reader` of `laurus-platform` is the seam**, `laurus-atspi` fills it (`accesskit_unix`) on its own thread, at most
  once in `BETWEEN_TELLINGS`. Nothing is done until a reader listens (`Aloud`).
- A changed value on the stood-on part is announced as part of its name (AT-SPI values are numbers only).
- **Only a window opens a reader** (`told_to_a_screen_reader`, and the editor, `editor-aloud.md`); captures and tests
  open none. The bus is the person's session and nothing goes elsewhere.
- The hosted test runs its own bus, launcher and registry, read through `busctl` (`platform.md`, *Testing a window*).
- The on-screen keyboard is told while up (`reads_the_game`): its keys by their letters, the board and the key that goes
  round by the name of the alphabet, marked forms while offered. A reader's presses type as `Strokes`.
- Not told: subtitles and world labels. What `Captions` shows beside subtitles is (`cutscenes.md`).
