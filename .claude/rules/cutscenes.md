---
paths:
  - "crates/laurus-runtime/src/cutscenes.rs"
  - "crates/laurus-runtime/src/cutscenes/**"
  - "crates/laurus-editor/src/bending.rs"
  - "crates/laurus-editor/src/bending/**"
  - "crates/laurus-editor/src/panels/bending.rs"
  - "crates/laurus-editor/src/panels/bending/**"
  - "crates/laurus-runtime/src/net/rolls.rs"
  - "crates/laurus-runtime/src/net/tests/together.rs"
  - "crates/laurus-runtime/src/stage/scrubbed.rs"
  - "crates/laurus-runtime/src/stage/recordings.rs"
  - "crates/laurus-runtime/src/stage/listening.rs"
  - "crates/laurus-runtime/src/stage/listening/**"
  - "crates/laurus-runtime/src/motion/acted.rs"
  - "crates/laurus-runtime/tests/cutscenes.rs"
  - "crates/laurus-scene/src/keys.rs"
  - "crates/laurus-scene/src/curve.rs"
  - "crates/laurus-editor/src/timing.rs"
  - "crates/laurus-editor/src/timing/**"
  - "crates/laurus-editor/src/panels/timeline.rs"
  - "crates/laurus-editor/src/panels/timeline/**"
  - "crates/laurus-editor/src/panels/dollies.rs"
  - "crates/laurus-editor/src/editor/tests/timeline.rs"
  - "scenes/arrival.toml"
  - "scenes/scripts/arrival.rhai"
---

# Cutscenes

A `cutscene` is a stretch of time on an entity; the entities right below lie along it, each with one part saying when it
`begins`. Nothing is its own format, so undo, merge, prefabs and scripts work as anywhere.

| Part | What it lays |
|---|---|
| `shot` | what it is seen from, until the next |
| `act` | a clip a figure plays, or its graph back |
| `cue` | a sound, video or music played |
| `line` | subtitle words |
| `prompt` | a word told to scripts |
| `lane` | one field of one part, by keys |

## Time

- **It goes by the fixed step**, first in `Fixed::Decide` (`cutscenes_go_on`), so one snapshot at any rate and tape
  (`the_arrival_ends_as_one_snapshot_at_every_frame_rate_and_wherever_it_is_skipped`). It pauses and slows with the world.
- **What happens at a moment happens once, in order** (`Laid::happens`): cue ends, acts, cue starts, prompts, by id.
- A lane is a function of time, set where it differs; silent before the first key, holding after the last; a lane on `place`
  gives a `Between`.
- The view is worked out for the shown moment (`shown_at`), never written to the world.

## The end, and skipping

- **`lands` is the one end.** `skips` runs the very `goes` that `steps` runs, so a skip leaves what the end would
  (`a_cutscene_skipped_at_any_moment_lands_where_its_end_would_have`). Told prompts are told after; a passed cue plays only
  if `goes_on`, from where it would be. A skip cannot know physics or scripts meanwhile.
- At the end `plays` is false, `seconds` 0, cues without `goes_on` stop, `ends` is called (`scripts_hear_what_is_over`).
- **Stopped is not skipped**: `plays` false leaves things where they are and calls `ends`. A removed cutscene calls nothing.
- A story plays one and goes on at its end (`story.md`).
- `skip-cutscene` is in context `cutscene` while one that `skips` plays; while one that `holds` plays there are no walk,
  drive or flight contexts.

## Played by several

- **The host decides begin, move, stop and end**, telling position and pace (`Rolls`, `Roll`) only on change over 0.05 s;
  each playing has a `roll` number.
- **Joiners play it by themselves along what was told** (`follows`), on their world clock (`net.md`), small drift in pace, up to
  a second played through, more taken as a save. **One heard late begins where it is**; **a still one goes back to where it
  stands**, as the halt is heard late.
- **What it moves is moved by it alone there** (`Covers`): told ahead, taken up as the host has it after, or lamps flicker and
  clips begin twice.
- **Joiners begin none**; their scripts' changes are undone; once-only work goes where `joined()` is false. With the host lost
  it plays on.
- **`skipped_by`**: `everyone` (default, so no one loses a scene to another's haste), `host` or `anyone`; never each for
  themselves, the world being one. `Askers`: askings kept per roll; all at the host's screen are one voice; a served game has
  nobody there (`AtTheScreen`); watchers have none.
- **Who waits is shown** (`WaitNoted`, `Captions`, `engine.cutscenes` words, or `asked_to_skip` for a game that empties them).
- **It ends the same for all** (`How`, `lands` at the host's moment); saves mid-play come back to the same end, askings not
  saved but taped.
- The host does not freeze joiners; their own machine does.

## Saves

- **A save comes back into it**: what moved is in fields; `Rolling` is worked out from the timeline (`taken_up_at`), so played
  acts are left, a current cue is sent to its moment and old prompts not retold. `seek_cutscene` does the same.

## Shots

- A shot sees from `from`'s `view` or its own, riding what carries it. It cuts or `eases_over` place, turn, field, exposure,
  grade, lens and shutter (`blended`); the first from the player; `comes_back_over` eases back within the cutscene's time.
- A shot has the last word over a view a script looks through and gives back to it (`scene.md`, *Who is seen through*).
- **A cut is a jump to the renderer however near** (`Take`, compared with the shot last cut to).
- Lanes may lead shared values (`sets.number`, `materials.md`), grade and focus (`lens.md`).
- **`along` leads along a `dolly`** (not `rail`, a physics joint): centripetal Catmull-Rom through child `point`s by `rank`,
  walked by length (`Rail`, `MOST_POINTS`), shared with rivers and fences (`water.md`, `along.md`). `faces_along`, `sees`.
- **Regions, feet and terrain detail follow the camera** (`from_where_one_looks`, `films_from`); of two, first by id.

## Acts

- An act sets the figure's `motion`; a graph name gives it back.
- **A carried figure is placed by the act** (`LedByAnAct`, `has_acted`, `Gone` since it began), never summed per frame, so it
  can be skipped to; a walker still goes through physics.
- A clip begun within a frame goes on by the rest of it alone (`Latecomers`).

## Sounds, videos and lines

- A cue sets `plays` of the sound and video, late ones sent to their moment (`SentTo`, `Playhead`).
- **A several-file sound takes its cue's turn** (`Laid::turn_of`): first cue 0, next 1, so it is alike however reached.
- **A music cue turns `plays` on and off as a script would** (`music.md`), going by its own `comes` and `over`; what played
  before does not return; edited worlds play none when scrubbed.
- **A cutscene is as long in every language**: longer lines ring past their cue (cut by skip), shorter are silent; moving cues
  by language was refused, since two playing together would watch different cutscenes.
- `line` is shown by `Captions` with subtitles' settings unless `always`, `key` looked up (`interface.md`).

## Lanes

- `sets` is part.field, `of` nothing means the scene's own.
- **`keys` are text, `seconds value way`** (`Keys`, `Kind::Keys`): number, three, bool or quoted text (holds to next); way a
  curve or `hold`, linear if unsaid. Unreadable text refuses the scene (`Unkeyed`). One field, not entities, as a lane is
  drawn and moved as one.
- **A way may be `bend x1 y1 x2 y2`** (`Onward::Bends`, `Bend`), the handles of a cubic Bézier over the stretch to the next
  key, kept in thousandths: x a share of the time within 0..1, so time never goes back, y a share of the change within
  `FARTHEST_SWING` either way. One bend for all the numbers of a key. A value may swing past its keys, so every reader takes a
  share outside 0..1 and holds what has bounds (`Keys::held_at`); flags and texts hold.
- **A stretch cut through is split, never eased anew** (`Keys::cut_in`, `halves_of_a_bend`), alike by all that keys, cuts or
  adds.
- A lane or cue naming nothing is warned and left out.

## Verbs

`play_cutscene`, `stop_cutscene`, `skip_cutscene`, `seek_cutscene`, `cutscene_at`, `cutscene_plays`, `asked_to_skip`, hook
`ends`. Look with `laurus -- capture scenes/arrival.toml --after 6.5`; `laurus film` makes a film of one (`filming.md`).

## The Timeline pane

`panels/timeline.rs`, in the animating workspace: the chosen cutscene, else the last, else the first.

- **Rows or curves of the chosen lane**, switched in the pane's bar (`panels/bending.rs`, which the Clips pane draws too,
  over the keys as `bending.rs` changes them). Flags and texts have no curve. A handle dragged off a named ease makes the bend
  nearest it, exact but for `in-out`; *Smooth* sends a value through a key at one speed (Catmull-Rom).
- **It reads the document** (`Timeline::of`, `timing.rs`, no egui), rereading on `revision`. Shots and acts end where the next
  begins (`Ends`).
- **A cue is as long as the file it names sounds** (its end, else sound or video at `pitch`, else the cutscene's end), alike in
  every language, with a loudness
  `Envelope` relative to its own max, read off the frame and followed (`Recording`, `Stage::follows_the_recordings`).
- **A line that rings past its cue** in the editor's voice language, or runs into the next cue of its speaker, is marked
  (`Rings`, `timing/ringing.rs`): a line under the bar, in warning where it runs into one, and told with the bar to the pointer and
  a screen reader. A line is a sound that is a voice (`is_a_voice`) or lasts otherwise in the language heard; its speaker is
  `said_by`, else the figure it is on or hangs from, else itself. One cut by its cue or by the cutscene does not ring.
- **Every edit is one deed** through free functions of `timing.rs` from the press's state with its `Hand`; Escape undoes.
- Snapping (`edge_near`) to edges, keys, playhead, ends, never itself, else tenths; Shift inverts.
- **Choosing a bar chooses its entity.** A key is no entity (`KeyOfALane`, edited in `keys` row); Delete takes the key only.
- **Scrubbing changes nothing of the document** (`Stage::stands_at_a_moment`, restored after; only while seen and no game
  plays; a game's playhead shows as `Stage::rolls_at`).
- **Cues are heard and shown there** (`cued_at`, `Listening`, `stage/listening.rs`) from the moment, never writing; scrubbed
  sounds play 0.2 s, at most every 80 ms, one voice each so they never pile; sounds are read on entering (`cued_ever`); videos
  stand at the moment (`Shows::AtAMoment`), seeking once the last has shown.
- Cued voices move lips (`lips.md`); lanes on a `morph` lie over them.
- **Moving in the view at a moment keys what a lane sets** (`Keying`, `timing/keying.rs`), at the press's moment, one key a
  drag, stopping the timeline, turns the short way; what no lane drives moves in the scene by the drag, not to where the
  cutscene has it.
- **The Inspector shows and keys lane-set fields at the moment** (`AtTheMoment`, `timing/typing.rs`), with a button to the
  lane; else typing would change nothing seen. Among several, lane ones are keyed, others set, in one deed.
- The viewport follows shots (`looks_through`) and returns the person's view; flying leaves the camera with their lens.
- What is added goes at the playhead (`adds_a_point`). Dollies are drawn (`Dollies`, `Stage::led_by`), points being entities.
