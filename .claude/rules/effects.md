---
paths:
  - "crates/laurus-core/src/steps.rs"
  - "crates/laurus-scene/src/effect.rs"
  - "crates/laurus-scene/src/effect/**"
  - "crates/laurus-scene/src/nodes/sorts/**"
  - "crates/laurus-render/src/particles/**"
  - "crates/laurus-render/tests/effects.rs"
  - "crates/laurus-render/shaders/effected.slang"
  - "crates/laurus-render/shaders/{flown,splashed}.slang"
  - "crates/laurus-render/shaders/shared/coursing.slang"
  - "crates/laurus-runtime/src/particles/**"
  - "scenes/effects.toml"
  - "scenes/effects/**"
---

# Effects made of nodes

An effect is a file of a project, `laurus = "effect"`, that lays particles out as nodes joined by wires: any number of emitters up to `MOST_FLOWS`, which
may let one another go. An `effect` part plays it where its entity stands. All that `particles.md` says of a particle holds for one of an effect, which is
the same particle, met, lit, sorted and drawn by the same passes. `scenes/effects.toml` plays two, a fire and fireworks.

## The file

- **It is text and says nothing but `[nodes]`** (`EffectFile`, `an_effect_is_written_as_it_is_read`, `an_effect_says_nothing_but_its_nodes`), in the nodes,
  wires, groups and faults of a material's (`materials.md`). `Making` tells the two apart: each refuses the sorts of the other at their node
  (`an_effect_and_a_material_refuse_the_nodes_of_one_another`), and those that reckon with numbers and colours are of both.
- **There is no end node.** An effect is all of its `emitter` nodes together, each taking its `births`, `motion`, `look` and `strikes`.
- **It has a part of its own** and is no field of `particles`, whose every field would lie dead beside a file.
- **A file may play another** by an `effect` node, never itself (`an_effect_lies_within_another_and_never_within_itself`), as it stands or let go by an emitter
  of this one.
- **It is followed on the disk** and read on a thread (`EffectFiles`). A change is taken up as it plays, each emitter going on by its node's name
  (`an_effect_changed_as_it_plays_goes_on_from_where_it_is`). One that comes to a fault says it once in the log and what played before plays on. One that
  was faulty from the start plays once it is put right (`a_faulty_effect_is_told_once_and_plays_once_it_is_put_right`). An export takes in what an effect names.
- **A picture waits until every effect has begun**, whichever moment its file was read at (`an_effect_read_before_it_is_waited_for_has_still_to_begin`), since a
  world held at one moment takes no step that would begin it later.

## What a node may settle, and when

A particle has no state (`particles.md`), so where it is follows from its birth and its age in one step. That decides what may change:

| | Same for all | Settled as it is let go | All along its life |
|---|---|---|---|
| **What** | `drag`, `varies`, `ragged`, `streaks`, all of `births`, `let-go` and `strikes` | `life`, `toward`, `speed`, `spread`, `weight`, `swirls`, `spin` | `size`, `colour`, `opacity`, `nits` |

A wire that brings what changes to where it may not is a fault at its node (`how_one_moves_is_settled_as_it_is_let_go`). So `chance`, `born` and `handed` go into
movement, and `life`, `life-curve` and `life-colours` into looks alone.

**Left out because it does not follow in one step**: a speed or a pull that changes along a life, going round or toward a point, a value that goes by the
clock, one that was let go by a strike letting others go, one that meets things letting others go but where it strikes, and speed handed on from a strike.

## Told as steps, never as Slang

**The processor walks the graph and tells each emitter as a short list of `Steps`** (`laurus_core::steps`), which one shader that is always there goes through for
each particle (`coursing.slang`). So an effect compiles nothing: a change is seen in the next frame, an export needs no compiler, and what a file says
cannot reach past what a step does. What it costs is a branch a step in a shader that would else have none, and that the nodes of Slang are of materials alone.

- **What is the same for all is reckoned before** (`Woven`), and only what differs from one to the next is a step. There are at most `MOST_STEPS` and `MOST_KEPT` numbers kept
  between them; an emitter that asks for more is a fault.
- **Each step is written twice**, in `coursing.slang` and by hand in Rust, and the card is held to it
  (`every_step_gives_on_the_card_what_it_gives_by_hand`, `steps_give_what_the_graph_says_by_hand`). None gives what is no number (`no_step_gives_what_is_no_number`).
- **How far each number can go is reckoned beside it** (`Reach`), least and most, which is what the ball an emitter is culled by is made of
  (`how_far_a_particle_can_go_is_told_before_any_is_let_go`). A new step owes its reach.
- **An emitter told as steps flies as the part does** (`an_emitter_told_as_steps_flies_as_one_that_is_told_as_it_is`). Those of an effect go through a pass of their own, `effected`, and
  through variants of `flown` and `splashed`, there only while one is in view, so `particles` alone run the shaders they did.

## Emitters that let others go

A `let-go` node is what an emitter takes for its `births` in place of a `births` node: `of` whose particles, `when`, how many each. What lets one go hands on
its place, its speed as far as `keeps_speed`, and how it looked then (`handed`).

- **At its birth, along its way and at its end nothing is kept for it.** The number of one says which let it go, and when and where follows from that one's own
  birth, so it is the same at any frame rate and as it comes into view
  (`what_lets_go_another_is_the_same_at_any_frame_rate_and_as_it_comes_into_view`, `one_lets_go_another_where_it_is_then_and_hands_its_speed_on`).
- **As it strikes is the splash of `particles.md`** and is bounded as one is (`what_is_let_go_as_another_strikes_heeds_its_colour_there`).
- **A chain is `DEEPEST_CHAIN` emitters long at most** (`a_chain_of_emitters_goes_only_so_deep`), a ring is refused (`a_ring_of_emitters_is_refused`), and each emitter has
  at most `MOST_EACH` alive, since numbers multiply along a chain.
- **The ball of one let go has room for the way of what lets it go** (`nothing_let_go_by_another_is_ever_outside_the_ball_it_is_culled_by`).

## In a scene and a script

- **What an effect offers is given by a `value` below its entity** (`motion.md`), a number, a flag or a colour by the name of the node, held within what the node offers
  (`a_value_given_is_kept_within_what_it_is_offered_in`). So scripts give it by `set_value`, and saves and the network carry it as any part, with nothing of
  their own. It is heeded as it plays, by those in the air too (`a_value_below_an_effect_is_heeded_as_it_goes_on`).
- **`burst`, `start_particles` and `stop_particles` are for an effect as well.** A burst lets the bursts of all its nodes go again
  (`what_waits_and_ends_is_let_go_within_its_time_and_again_as_it_is_asked`).
- **Emitters have one trail each**, or none where another lets them go, and go by the fixed step (`an_effect_is_let_go_the_same_at_any_frame_rate`).
- **The editor has no canvas for one**: the file is written by hand, and the Nodes pane and the tools of an agent offer the nodes of materials alone.
- What an effect costs over the part has not been measured.
