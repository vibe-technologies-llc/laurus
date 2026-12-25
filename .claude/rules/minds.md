---
paths:
  - "crates/laurus-runtime/src/minds.rs"
  - "crates/laurus-runtime/src/minds/**"
  - "scenes/**"
---

# Minds

A character no script drives has a mind: states, each saying what it does, and turns between them, authored as parts
(`minds/` beside `game.rs`). It drives the walker (`navigation.md`); scripts hear it by a hook and verbs.

```toml
[entities.guard]
walker = {}
mind = { watches = "intruder", sight = 12.0 }

[entities.guard-watches]
parent = "guard"
intent = { name = "watches", begins = true }

[entities.guard-spots]
parent = "guard"
turn = { to = "chases", when = "sees" }
```

## States, not trees

- **A state machine, never a behaviour tree**: a tree would be a second language beside rhai; what a machine cannot say
  is a script's.
- One mind to an entity; `intent` and `turn` are its children; `when` is the motion graph's `Condition` (`motion.md`).
- `mind.state` and `mind.seconds` are fields, so saved, inspected, and obeyed when a script sets them.

## Parts

`mind` (whom, sight, view, hearing, what was last sensed and where its rounds are), `intent` (a state: `does`, aim `at`, `to` or `by` a
sense, `lasts`, `then`, `begins`, `goes_round`, `waits`; `x`, `y` are the editor's) and `turn` (`from`, any if none, `to`, `when`, lower
`rank` first).

## What an intent does

- `wait`; `go`; `follow` (resent when the aim moves past `within`, never done); `flee` (done past `reach`); `wander`
  (by `Dice`, to places the mesh `reaches`); `look`.
- `rounds` (below).
- Any is done once it has `lasts`.

## Rounds

- Through the `point`s right below `at`, in a curve's order (`rank`, then id). `goes_round`: `round`, `back`, or `once`
  (done at the last); no points is done.
- Entered, it goes to the nearest, **or the next where it already stands on the nearest**, so a turn on `reaches` to
  another state and back does not reach the same point for ever.
- At each it has `waits` seconds, turned as the point looks. **`reaches` is true in the one step it gets there**, a sense
  as `arrived` is, so a signal of that word is shadowed.
- A point it `falls_short` of is passed over; when all have been in a row, it waits as `go` does and tries the next
  every `SECONDS_BETWEEN_TRIES_WHERE_NONE_CAN_BE_REACHED`.
- Where it is is `mind.point`, `waited`, `heads_back` and `passed_over`; a turn or `set_mind_state` clears all but
  `heads_back`, which keeps a `back` going the way it went.

## Whom it has

- `watches` names one entity and wins. Else `watches_all` names all `known_as` a name, itself aside, never those
  hidden, at rest, broken or gone (`Named`, gathered from who has a name, once a step); `laurus check` remarks a name
  nobody has. The rules below hold for them, and `has` is written even for one.
- A mind with both empty considers everyone who plays (`everyone_who_plays`: at this screen, and on a host those
  led from afar) but itself: **one it sees before one it does not, then the nearest**. It keeps the one it has unless
  another is nearer by `SHARE_NEARER_ANOTHER_HAS_TO_BE_TO_BE_HAD_INSTEAD` (or is seen while that one is not), so it
  never flaps.
- Rays go nearest first, only at those within sight and in view, and stop at the first seen, so one player costs one.
- Whom it has is `mind.has`, by id, written among those who play only while there are several; with one it is empty.

## A step of a mind

- **`minds_think` runs in `Fixed::Decide`** before `agents_go`, in entity order, alike at any frame rate.
- With no state it begins in `begins`, else the first by name. A loaded state goes on; one set from outside is entered
  anew (`Minds`).
- **It sees, then turns, then acts.** Sight is a ray cast from the watched one back, so its own stale collider never
  hides it.
- **It hears `sound`s of effects or voices not `everywhere`** (`Noises`): `hearing` scales with dB, **by solids alone**
  (`by_the_solids`), as a taped game has read no models. Deaf by default; never its own sounds (`PlayedBy`) nor
  volumes. A sound that says how far it `carries` falls as for the ears (`Falls`) and past it is not heard.
- **Water's face takes `LOST_ACROSS_THE_FACE` from a noise that crosses it** (`Sided`, the ears' rules), so a diver hears the
  bank from very near only; both under water, the way is asked through water. Its ears are its eyes, pitch is not dulled, and
  the sea is the step's (`Depths::of_the_step`), made once a step when somebody listens and there is a noise.
- At most one turn a step, then `then`. A turn to the current or an unknown state is never taken.
- A condition reads the mind's names, then a `value` below, then a script variable. A heard word lasts one step.
- A minded walker is given `navigates`.

## Asked from outside

- **`States` is the machine and names nothing of the world**; game and editor's hand trial both use it (`takes`,
  `Sense`), so they cannot differ.
- `Stage::mind_of` (`Minded`, `Taken`, `By`) is worked out on asking and changes nothing; the last turn is not saved.

## Kept and played again

All a mind needs is in its parts and `navigates`, so a save resumes mid-state. Chance is `Dice`.

## Scripts

`mind_state`, `set_mind_state`, `signal`, and the hook `turns_to` for every change (`minds_are_heard`). A music `layer`
may follow a state (`music.md`). Sample: `scenes/watch.toml`.
