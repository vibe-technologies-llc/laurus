---
paths:
  - "crates/laurus-runtime/src/minds.rs"
  - "crates/laurus-runtime/src/minds/**"
  - "scenes/**"
---

# Minds

A character a script does not drive step by step is given a mind: a few states, each saying what it does, and the
turns between them, written in the scene like any part (`minds/` beside `game.rs`). It drives the walker through
navigation (`navigation.md`) and is heard by scripts through a hook and three verbs.

```toml
[entities.guard]
walker = {}
mind = { watches = "intruder", sight = 12.0 }

[entities.guard-watches]
parent = "guard"
intent = { name = "watches", begins = true }

[entities.guard-chases]
parent = "guard"
intent = { name = "chases", does = "follow", within = 1.5, speed = 2.5 }

[entities.guard-returns]
parent = "guard"
intent = { name = "returns", does = "go", to = [0.0, 0.0, 0.0], then = "watches" }

[entities.guard-spots]
parent = "guard"
turn = { to = "chases", when = "sees" }

[entities.guard-loses]
parent = "guard"
turn = { from = "chases", to = "returns", when = "unseen > 1.5" }
```

## States, not trees

- **A mind is a machine of states, never a behaviour tree.** Patrolling, guarding, chasing and coming back, fleeing
  and following are each a handful of states and the turns between them. A tree would add sequences, selectors and
  decorators, a second language beside rhai that a script already speaks better; what a state machine cannot say
  is a script's to say, through the hook and the verbs below.
- **It is the motion graph's idea again, and differs where a mind is not a graph of clips**: one mind to an entity,
  so its states need no `of`; an `intent` is a child of the entity that has the `mind`, a `turn` is a child beside
  it, and a turn's `when` is read by the same grammar as a way's (`Condition`, `motion.md`), so an author learns one.
- **Where a mind is is one name**, `mind.state`, and how long it has been there, `mind.seconds`. Both are fields of
  the part, so a save keeps them, the inspector shows them, and a script that sets one is obeyed.

## Parts

- **`mind`** is on the character: `state`, `seconds`, whom it `watches` (an entity, or whoever plays where none is
  said), how far it sees (`sight`) and how wide (`view`, degrees across), where the watched one was last seen
  (`seen_at`) and for how long it has not been (`unseen`), how far it hears (`hearing`), where the last sound it heard
  came from (`heard_at`) and for how long it has heard none (`unheard`), and a word it `heard`.
- **`intent`** is one state: its `name`, what it `does`, whom or where (`at` an entity, else `to` a place, else what
  its sense tells of, `by` sight the watched one where it is seen or was last, `by` sound where one was heard), how near is there (`within`), how far it wanders or flees (`reach`),
  how fast (`speed`), how long it `lasts`, the state it turns to `then`, once it is done, a clip it `plays` over the
  model as it is entered, and whether it `begins`.
  Its `x` and `y` are where the editor draws its box; no game reads them, and they are written only once it was moved.
- **`turn`** leads `from` a state, or from any where it names none, `to` another, `when` its condition holds; a
  lower `rank` is asked first.
- The parts are at their first version, with no steps: a field added since is one a scene may leave out
  (`where_a_box_of_a_state_stands_is_written_only_where_it_was_put`).

## What an intent does

- `wait` stands; done once it has lasted.
- `go` is sent to its aim; done when it has arrived, or has nowhere to go.
- `follow` is sent to its aim again whenever the aim has moved more than `within`; never done of itself.
- `flee` is sent away from its aim, through the walker and on to `reach` and `within` beyond it, while the aim is
  nearer than `reach`; done once it is farther or has arrived.
- `wander` is sent to a place picked by `Dice` within `reach` of its aim, or of where it stands, that a way
  reaches over the mesh (`reaches`), and to another each time it arrives.
- `look` stands and turns toward its aim at a turn a second.
- Whatever it does, **it is done once it has lasted** where `lasts` is said.

## A step of a mind

- **`minds_think` runs in `Fixed::Decide`**, after `a_person_walks_where_asked` and before `agents_go`, so what it
  sends is walked the same step, and at any rate of frames
  (`the_same_tape_ends_alike_at_thirty_and_at_a_hundred_and_forty_four_frames_a_second`). Minds are taken in the
  order of their entities, and an entity without a `mind` costs nothing.
- **A mind with no state begins** in the intent that `begins`, else the first by name. A mind found in a state,
  as written in the scene or brought back by a save, goes on in it as it was; one whose state was set from outside
  since its last step is entered anew. `Minds` holds only the state each was last seen in, to tell the two apart.
- **It sees, then turns, then acts.** Seeing is a ray between the eyes of the watched one and its own, cast from the
  watched one back, so a solid between them hides it and a collider of the watched one left behind as it was moved
  never does; it must also be within `sight`, and within `view` of the way the mind faces, across the ground
  (`a_guard_chases_who_it_sees_loses_them_behind_a_wall_and_goes_back`).
- **It hears what sounds in the world** (`Noises`, `minds/hearing.rs`): a `sound` that plays, of the group effects or
  voices and not `everywhere`. `hearing` is how far one of 0 dB carries to it, ten times as far for 20 dB more, and what
  stands between leaves less of that, by what the acoustics let through or bring round an edge
  (`a_louder_sound_is_heard_from_farther_and_one_behind_a_wall_from_nearer`). It goes by the solids alone
  (`by_the_solids`), and not by models without one as a listener does (`sound.md`), since a game played from a tape has read
  no models and must end the same. It is deaf until it says otherwise. The
  one heard best is where it was heard. Its own sounds are not heard: what hangs from it, and what its script plays,
  which `play` marks with who asked (`PlayedBy`)
  (`a_mind_hears_neither_itself_nor_music_nor_what_is_everywhere`). Volumes a person sets change nothing of it.
- **At most one turn a step**: the turns from the state, then from any, by `rank`, the first whose condition holds;
  else `then`, once the intent is done. A turn or a `then` to the state it is in, or to one no intent names, is never taken.
- **A condition reads the mind's own names first**: `seconds`, `done`, `arrived`, `falls_short` (no way leads on to where it was sent), `sees`, `unseen` (never seen is
  as long as can be), `distance` to the watched one, `hears`, `unheard` (as `unseen`) and the word `heard`; then a `value` below the entity, then a
  variable its script keeps. A word heard is heeded at the next step and forgotten after it, whether a turn took it
  or not; the last one told in a step is the one heard
  (`a_signal_turns_a_mind_and_a_script_hears_each_state_it_turns_to`).
- **A minded walker navigates.** It is given `navigates` if it has none, so tiles are laid around it before it is
  sent, and an intent that moves sets its `speed` and `within` there. An intent that does not move sends it
  nowhere.

## Asked from outside

- **`States` is the machine and names nothing of the world**: the intents and turns of one mind in the order they are
  asked, the one it begins in, and `takes`, which turn is taken from a state where a condition holds. `minds_think`
  goes by it, and so does the editor as a mind is tried by hand (`editor.md`), so neither can turn where the other
  would not. What a condition reads of the mind itself is a `Sense`, looked up by `Mind`'s `knows` from the mind and the
  `Senses` of a moment.
- **`Stage::mind_of` tells a mind as it is now** (`Minded`): the part, what it senses, where its eyes, feet and aim are,
  the one it watches, and the turn that brought it to its state (`Taken`), which says by what (`By`): a `turn`, being
  done, or another hand, as a script's
  (`a_mind_tells_what_it_sees_and_which_turn_brought_it_to_its_state`). It is worked out when it is asked for and
  changes nothing, so a mind nobody looks at costs what it did. The turn is held in `Minds` and not saved: a game loaded
  tells none until the next. Of a scene that is edited it tells what the mind would see from where it stands.

## Kept and played again

- **Everything a mind needs is in its parts and in `navigates`**: the state and its seconds, what was seen, the
  place it wanders to. A save made midway through a state comes back in it, its seconds as they were
  (`a_save_made_midway_through_a_state_comes_back_in_it_and_goes_on`), and nothing is entered again on loading.
- **Chance comes from `Dice`**, the scripts' own, so a game played from its tape picks the same places.

## Scripts

`VERBS` of `minds/verbs.rs`: `mind_state` gives the state an entity's mind is in, `set_mind_state` turns it to
another, refused where none of its intents has that name, and `signal` tells it a word its turns can heed. **The
hook `turns_to` is called with each state a mind turns to**, by a turn, by `then`, by a script or as it begins,
after the engine's steps and before `each_step` (`minds_are_heard`). A `layer` of music may be heard only in one
state of a mind, with no script (`music.md`).

## The sample

`scenes/watch.toml`: a patrol that goes round four posts and waits at each, and a guard who watches a stranger
crossing the crowd's walls, chases him when it sees him, and goes back and looks out again once he is lost
(`the_sample_patrol_goes_round_its_posts_and_its_guard_gives_chase_and_comes_back`).
