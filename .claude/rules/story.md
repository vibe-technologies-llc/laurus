---
paths:
  - "crates/laurus-scene/src/story.rs"
  - "crates/laurus-scene/src/story/**"
  - "crates/laurus-runtime/src/stories.rs"
  - "crates/laurus-runtime/src/stories/**"
  - "crates/laurus-runtime/src/net/tests/stories.rs"
  - "crates/laurus-runtime/tests/stories.rs"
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
| `question` | what is asked, as a line, and `answers`, each `id`, `key` or `says`, `when`, `to` | by the answer; `to` where none can be given |
| `if` | `when` | `to` or `otherwise` |
| `set` | `name` and `value`, or `by` for a number to add | `to` |
| `told` | `word` | `to` |
| `staged` | `cutscene`, an entity | at its end, `to` |
| `jump` | `file`, another story | at that one's `begins` |

- **A wire is the id it leads to, said on what it leaves**, so moving or removing a node changes few lines. No `to` ends the
  story. `x` and `y` are the canvas's alone.
- **Unknown keys are refused**, naming node and field (`FileSaysWrong`), as are lengths past the caps (`MOST_NODES`,
  `MOST_LINES`, `MOST_ANSWERS`, `LONGEST_WORDS`), so nothing written by hand is lost in silence.
- **What is unfinished is read, and said** (`StoryFile::faults`, `Fault`): a wire to nothing, a question without answers. An
  editor has to open and save such a file. It warns as it is played and `laurus check` tells it.
- **People are a file of their own** (`laurus = "cast"`, `CastFile`), as many stories share them: `name` or `key`, sound
  `group`, `portrait` and `moods`, a picture each. A `who` in no cast is shown by its id.
- `StoryFile::spoken`, `voices`, `portraits`, `conditions`, `keys`, `jumps_to` and `renamed` are what `check`, export and moves
  go by (`NamedAs::Story`), so all it names travels with it.

## The part

`story`: `file`, `plays`, `shown_as`, `skips`, `holds`; the rest is where it stands (`now`, `node`, `enters`, `line`,
`seconds`, `offers`, `answered`, `asked`).

- **Where it stands is plain fields**, so saves, undo, the inspector, joiners and tapes need nothing of their own. The shown
  panels (`ShownOfAStory`) are worked out from them and kept out of saves.
- `plays` turned off pauses it; ended, it is put back and `ends` is called. `stop_story` puts it back too.
- An answer is a field its next step reads, whoever gives it: a press, a reader, a script. One not in `offers` is not taken.
  `offers` is settled as the node is come into, so an answer does not vanish under a finger.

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
- It `speaks_up` to a screen reader, whose presses reach these id-less buttons by `Wishes` and are not on a tape.
- A voice is heard from the entity whose id is the speaker's, else everywhere, in the person's `group`. One left by hand is
  cut; one that went on by itself rings out. After a load it is sent to its middle (`SentTo`). A `.vtt` beside it is left out.

## Played by several

- **The host decides.** Joiners see lines and answers and choose nothing; the fields reach them as any part's.
- **With nobody at the host's screen** (`AtTheScreen`) lines go on by themselves and a question waits for a script's
  `answer_story`.
- Stories and casts are among the files compared (`Holds`, `net.md`).

## Looked at

`laurus -- capture scenes/gate.toml --after 4`; a scene saying `node = "asks", enters = true` opens at that node.
