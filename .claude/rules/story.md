---
paths:
  - "crates/laurus-scene/src/story.rs"
  - "crates/laurus-scene/src/story/**"
  - "crates/laurus-runtime/src/stories.rs"
  - "crates/laurus-runtime/src/stories/**"
  - "crates/laurus-runtime/src/net/tests/stories.rs"
  - "crates/laurus-runtime/tests/stories.rs"
  - "crates/laurus-editor/src/storying.rs"
  - "crates/laurus-editor/src/storying/**"
  - "crates/laurus-editor/src/panels/story.rs"
  - "crates/laurus-editor/src/panels/story/**"
  - "crates/laurus-editor/src/editor/tests/storying.rs"
  - "scenes/gate.toml"
  - "scenes/gate/**"
  - "scenes/scripts/gate.rhai"
---

# Stories

A story is a file of nodes and what leads from one to the next: talks, questions, turns and cutscenes. A `story` part plays
one. Items, flags and standing are the project's own variables; the engine has no notion of them.

## The file

```toml
laurus = "story"
version = 1
cast = "gate/people.toml"
begins = "asks"

[nodes.asks]
is = "question"
x = 560.0
y = 80.0
who = "watchman"
says = "What is it you want?"
answers = [{ id = "pays", says = "Here is a coin.", when = "coins >= 1", to = "takes" }]
```

| `is` | Holds | Goes on |
|---|---|---|
| `talk` | `lines`, each `who`, `key` or `says`, `voice`, `mood`, `seconds`, `goes_on` | after the last, `to` |
| `question` | what is asked, as a line, and `answers`, each `id`, `key` or `says`, `when`, `locked`, `once`, `to` | by the answer; `to` where none can be given |
| `chance` | `ways`, each `id`, `weight`, `when`, `to` | by one way; `to` where none is open |
| `if` | `when` | `to` or `otherwise` |
| `set` | `name` and `value`, or `by` for a number to add | `to` |
| `told` | `word` | `to` |
| `staged` | `cutscene`, an entity | at its end, `to` |
| `jump` | `file`, another story | at that one's `begins` |

- **A wire is the id it leads to, said on what it leaves**, so moving or removing a node changes few lines. No `to` ends the
  story. `x` and `y` are the canvas's alone.
- **Unknown keys are refused**, naming node and field (`FileSaysWrong`), as are lengths past the caps (`MOST_NODES`,
  `MOST_LINES`, `MOST_ANSWERS`, `MOST_WAYS`, `LONGEST_WORDS`), so nothing written by hand is lost in silence.
- **What is unfinished is read, and said** (`StoryFile::faults`, `Fault`): a wire to nothing, a question without answers. An
  editor has to open and save such a file. It warns as it is played and `laurus check` tells it.
- **People are a file of their own** (`laurus = "cast"`, `CastFile`), as many stories share them: `name` or `key`, sound
  `group`, `portrait` and `moods`, a picture each. A `who` in no cast is shown by its id.
- `StoryFile::spoken`, `voices`, `portraits`, `conditions`, `keys`, `jumps_to` and `renamed` are what `check`, export and moves
  go by (`NamedAs::Story`), so all it names travels with it.

## The part

`story`: `file`, `plays`, `shown_as`, `skips`, `holds`, `chosen_by`; the rest is where it stands (`now`, `node`, `enters`,
`line`, `seconds`, `offers`, `questions`, `answered`, `answered_by`, `asked`).

- **Where it stands is plain fields**, so saves, undo, the inspector, joiners and tapes need nothing of their own. The shown
  panels (`ShownOfAStory`) are worked out from them and kept out of saves.
- `plays` turned off pauses it; ended, it is put back and `ends` is called. `stop_story` puts it back too.
- An answer is a field its next step reads, whoever gives it: a press, a reader, a script. One not in `offers` is not taken.
  `offers` is settled as the node is come into, so an answer does not vanish under a finger.
- `questions` counts the questions come into, never set back, so an answer is taken for the one it was given to.
- `answered_by` is the player's number, 0 where a script gave it; `story_answered_by` tells it.

## Locked, given once, by chance

- **An answer that cannot be given is hidden, unless it says `locked`** (a table of the why, `key` or `says`, or empty). It
  is then shown, dim, with the engine's "not to be chosen" and the why. Which are locked is what the file says less `offers`,
  so joiners and saves need nothing more. A question with none offered goes by its `to`, locked ones or not.
- **It is passed over by keys and pad**, as any button that is off is, and no press, reader or script gives it. A reader has
  its words and the why in its name, and is told it is unavailable. `story_answers` lists it with `locked` and `why`.
- **`once` is kept by file and answer id, not by node**, so two questions with one id share it. The editor gives an answer
  switched to `once` a name no other question has (`a_name_given_once`), and names new answers past those given once.
- **A chance picks by weight, 1 unless said, among ways whose `when` holds and whose weight is above nothing**, leaving out
  the one taken last while another is open. It casts the world's `Dice`, which saves and tapes carry.
- **What was given and the way taken last are `Kept`** (`GIVEN_ONCE`, `TAKEN_LAST`), under names with spaces that no
  condition can write, so saves and a change of scene carry them.

## How it goes

- **The machine is pure** (`machine.rs`, `goes_on`): a `Stand`, what is asked, and `Hands` for all it reaches. It is tested
  with no world (`tests/by_hand.rs`).
- **It goes by the fixed step** (`stories_go_on` in `Fixed::Decide`, before `cutscenes_go_on`), so one snapshot at any rate and
  tape (`the_talk_at_the_gate_ends_as_one_snapshot_at_every_frame_rate_and_when_its_tape_is_replayed`).
- **A ring neither hangs nor overflows**: `MOST_NODES_IN_A_STEP` are gone through, the rest wait for the next step, and it is
  warned once. A skip goes through `MOST_NODES_SKIPPED`.
- **Skipping goes to the next question or the end**, doing all on the way (`set`, `told`), a cutscene landing where its end
  would (`is_skipped`, `cutscenes.md`). `skip-story` is in context `story`.
- **A line waits for a press unless it `goes_on`**; its `seconds`, unsaid, are a reading time (`seconds_to_read`) in the
  language played. Its voice's length is not used: a tape and a joiner have read no sounds. Say `seconds` beside a voice.
- `set` writes `Kept`, which saves carry. **A condition reads `Kept`, then the variables of the script on the entity or the
  nearest above, else 0** (`Remembered`), so `when = "coins >= 1"` begins from the script's `let coins = 1;`.
- `comes_to(node)` is told in order after the step, `told` as a cutscene's `prompt` is.

## Shown and heard

- **`box`** lays name, portrait and words, answers below; **`subtitles`** goes through `Captions`, answers alone laid out;
  **`nothing`** leaves it to a script (`story_line`, `story_answers`). One story at a time is laid out, the first by id.
- The go-on button is stood on as it comes (`Wishes::asks`); **answers are not**, or a press meant for the line before would
  give the first.
- It `speaks_up` to a screen reader, whose presses reach these id-less buttons by `Wishes`. A reader's or a pointer's pick is on
  a tape by story and answer (`notes_a_pick`, `Picks`); keys and pads are there as actions already.
- A voice is heard from the entity whose id is the speaker's, else everywhere, in the person's `group`. One left by hand is
  cut; one that went on by itself rings out. After a load it is sent to its middle (`SentTo`). A `.vtt` beside it is left out.

## Played by several

- **The host decides.** Joiners see lines and answers; the fields reach them as any part's. With `chosen_by = "anyone"` a
  joiner who has a seat chooses answers, and never goes on or skips.
- What a joiner sends (`Answered`: story, question number, answer) goes with their once-only steps. The host takes it only if
  the story plays, stands on that question, says `anyone`, offers it and has no answer yet, so its own press comes first and
  else the first to arrive; else it is dropped in silence. A taken one is on the host's tape with its player.
- **With nobody at the host's screen** (`AtTheScreen`) lines go on by themselves and a question waits for whoever may answer:
  a script's `answer_story`, or a joiner with `anyone`.
- Stories and casts are among the files compared (`Holds`, `net.md`).

## In the editor

The Story pane (`panels/story.rs`, `storying.rs`), opened from the Files pane, the `story` part, the palette or its own *New
story*. It shows the document, never the world.

- **Stories and casts are files of the document** (`OwnFiles`, `editor.md`): an edit is one deed, undone in order with the
  scene's, kept over a crash, written as the scene is. One written elsewhere meanwhile is merged by node, field and person
  (`taking_what_changed`). The stage plays the drafts (`StoryDrafts`), so nothing need be saved to be seen.
- **What a story may become is settled in `laurus-scene`** (`story/edited.rs`): `adds`, `joins`, `removes`, `calls`, `takes_in`,
  each refused with a `NotTold`. The pane writes no node by itself.
- **The canvas is that of the nodes** (`panels/canvas/wired.rs`) with ports that pass `Passes::Onward`. **A wire is owned by what
  it leaves**: one from each way out, any number into a node. Dropped on nothing it adds what it is to lead to; what is added
  after somebody has spoken is said by them. The way out of an `Answered` is named by the answer's id, so its wire stays as
  answers are moved.
- A box shows who speaks, their portrait, first lines, conditions, the cutscene; `faults` are marked on their node and said in
  the strip below, and what nothing leads to is dim.
- **On the left** (`panels/story/sidebar.rs`): stories with their lines and answers, read from disk only as a file changes
  (`Shelf`), people, and variables, which choose the nodes that read and set them. Shown unasked where there is room.
- **On the right** what is chosen: a node (`side.rs`), a person (`people.rs`) or the whole. Text is a deed as it is left or
  entered, never with a `Hand`, or the press that leaves it would run into one deed with what it presses.
- **Words are said in every language beside one another** (`panels/story/worded.rs`): a line, an answer or a name of its own
  words is given a key by one press, `<story>.<node>.<line>` or the next free, and is then written in each language the game
  has, or in one more. **What a key says is in its table on the disk at once** (`WordTables::says`, as `laurus words` writes
  it) and is no deed: tables are read by the whole project, never drafted. So the table is written first and the key named
  after, and undoing takes the key back and leaves the table. What is counted is shown and changed in its table alone.
- **The line chosen is shown by the game's own box** (`Stage::shows_a_story_as_it_stands`, `is_shown_as_it_stands`), which lays
  it out in a still world with no step taken, in the way the scene's `story` part shows it. It lies over the Viewport where
  that is on the screen, and else over the scene in a strip the pane keeps free under its canvas
  (`Panels::lends_the_scene_to_the_story`): the viewport is drawn beneath the editor, so its fill has a hole there.
- **The voice of what is chosen is drawn and heard under its row** (`panels/story/voiced.rs`, `storying/heard.rs`): how loud it
  is, as a cue is drawn (`levels.rs`), how long, and a press that plays it or begins it from there. `Stage::hears_a_story_as_it_stands`
  says it everywhere in the group of whoever speaks (`heard_as_it_stands`) while the world stands still, in the language voices
  are heard in, before any moment the Timeline stands at. A talk tried by hand says its voices so, by a clock of their own:
  a line that waits stops counting at its length, a voice longer than it does not. **The files followed are asked for in one set**
  with the Timeline's (`reads_what_is_heard`), since `follows_the_recordings` lets go of all it is not asked for.
- **It is tried by hand by the machine the game runs** (`a_story_goes_on`, `storying/trying.rs`): `Tried` is the hands it is
  given, whose variables are typed in, whose cutscenes are over when somebody says so and whose words to scripts are listed.
  It waits, answers, skips and goes into other stories as the game does, the node it stands on is marked, and its line is the
  one shown over the scene. What it sets, what was given once and which ways were taken are gone when it begins again; what
  was typed in stays, and its dice go on, so another way may be taken.
- **Played in the game from a node** (`Ask::PlayTheStoryFrom`): the scene is played and the first entity whose `story` part names
  the file is sent there (`Stage::sends_a_story_to`). While the scene plays the node the story is at is marked.
- A node that plays a cutscene opens it in the Timeline, whose head then leads back.
- **A person or a mood called anew is followed by every story of that cast**, open or not, in one deed (`calls_a_person`).

## Looked at

`laurus -- capture scenes/gate.toml --after 4`; a scene saying `node = "asks", enters = true` opens at that node.
