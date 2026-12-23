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
  - "crates/laurus-runtime/src/stage/aside.rs"
  - "crates/laurus-editor/src/offering.rs"
  - "crates/laurus-editor/src/document/to_an_effect.rs"
  - "crates/laurus-editor/src/panels/inspector/offered.rs"
  - "crates/laurus-editor/src/noding.rs"
  - "crates/laurus-editor/src/noding/**"
  - "crates/laurus-editor/src/panels/nodes.rs"
  - "crates/laurus-editor/src/panels/nodes/**"
  - "crates/laurus-editor/src/editor/tests/effecting.rs"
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
- **One that strikes is as large as it is at its birth, half its life and its end**, in a straight line between, so a curve of its size with a bend elsewhere is solid a little otherwise than it is seen.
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

## In the inspector

- **What an effect offers has a row each under the `effect` of its entity**, with the name, bounds, usual value and hint its node says
  (`offers_an_effect`, `what_an_effect_offers_is_told_with_its_bounds_and_its_hint_and_from_within_groups_too`), from within groups by the whole name. The rows are the ones a property of code has.
- **A row is a view of the `value` below the entity, which stays how it is stored.** Changing one hangs or changes that `value`, one deed for a whole drag; *Reset* takes it away, and with it the entity that
  held nothing else (`what_an_effect_offers_is_a_row_with_its_bounds_and_changing_it_hangs_a_value_in_one_deed`,
  `a_value_dragged_is_one_deed_and_one_reset_leaves_nothing_below_the_entity`). One dragged onto what is usual stays, as any field that is set does, so what names its entity keeps it.
- **Of several chosen at once what all of them offer is shown**, by name and kind, and is changed for each of them
  (`what_all_that_are_chosen_offer_is_shown_and_changed_for_each_of_them_at_once`).
- **A name no node offers any more is said to be so and can be taken away** (`a_name_no_node_offers_any_more_is_shown_as_such_and_taken_away`). An entity with a `motion` or a `mind` shows none, since a
  `value` below it may be theirs. A `value` of another kind is marked, for the effect goes by what is usual.
- **The rows show what the scene says**, not what a game has made of it as it plays, nor what a cutscene does at the moment it is stood at.

## Made of the particles of an entity

*Make an effect of its particles* (`MAKES_AN_EFFECT_OF_IT`), beside the name of the `particles` of the one entity that is chosen and in the palette, writes `effects/<id>.toml` and puts an `effect` that plays it in
their place, one deed (`an_effect_is_made_of_the_particles_of_an_entity_and_plays_in_their_place_in_one_deed`). The file stays when the deed is taken back, as a prefab does, and opens on the canvas.

- **`EffectFile::of_particles` says all the part does with one emitter**, and `number` goes on the `effect` part, so each particle draws the same chances and the picture is the same to the pixel
  (`an_effect_made_of_particles_draws_the_picture_the_particles_drew`). Young, ripe and old are three stops of a curve.
- **Where colour and glow change at once the curve of `nits` has up to eight stops.** The part goes in a straight line between the products of the two, an effect multiplies two lines, which at half the way
  could be half as bright. The stops keep the light the same and only its hue strays (`a_glow_that_changes_with_its_colour_is_followed_and_how_far_it_is_off_is_told`).
- **What it cannot say is told before**, in a dialog that may be left (`what_an_effect_cannot_say_of_particles_is_told_before_it_is_made_and_may_be_left_at_that`), and nothing is asked where nothing is
  forgone: what the file leaves unsaid (`Unsaid`: a splash of another entity, a hue that strays by more than a hundredth, how large one is as it strikes, a burst of long ago, what is past a limit), others whose
  `splashes` name it, lanes that set its fields, and the lines of scripts that reach its `particles` or call `burst` (`Forgone`). A lane that sets `particles.plays` sets `effect.plays` from then on.
- **Not offered** with several chosen, nor where an `effect` stands beside the `particles` (`only_the_particles_of_one_entity_with_no_effect_beside_them_become_one`).

## On the canvas

The Nodes pane of `materials.md` lays an effect out as it does a material: one canvas, one search, one set of deeds, with `Making` telling what is offered
(`only_what_means_something_in_an_effect_is_offered_among_its_nodes`). What differs is here.

- **The Nodes pane shows one file at a time**, the material or the effect last opened (`Noding`). An effect opens by a double click, Enter or *Open* among the files, by the pen beside
  the `file` of an `effect` part or node, and by its name in the palette (`an_effect_is_begun_and_opened_among_the_files_and_opened_from_what_wears_it`). A single click leaves it be, and what is dragged into
  the view is placed, unlike a material, which is never an entity. *New effect* stands beside *New material* in the menu of a folder.
- **One made from nothing plays at once** (`plain_effect`, `an_effect_made_from_nothing_plays_is_changed_on_the_canvas_and_read_back_as_it_was_left`).
- **The document owns an effect as it owns a material** (`OwnFiles`): written with the scene, followed on the disk a node at a time
  (`an_effect_changed_on_the_disk_is_taken_up_node_by_node_beside_what_is_not_saved`), and kept through a crash. One that moves is named where it went by the scene that is open and by other effects, and like any file is not
  moved where a prefab or another scene would lose it (`an_effect_moved_is_named_where_it_went_by_the_scene_and_other_effects_and_stays_where_a_prefab_would_lose_it`). One that another names is taken into the document too, so a change there is seen before either is saved
  (`an_effect_named_by_another_is_followed_as_it_is_changed_before_either_is_saved`).
- **What is not saved plays in the scene as well** (`drafts_an_effect`), and a fault of such a draft goes to no log, since it is said at its node
  (`a_fault_of_an_effect_is_told_at_its_node_and_goes_once_it_is_mended`). What played before plays on meanwhile, in the scene and beside the canvas.
- **It plays beside the canvas by itself** (`EffectAlone`, `panels/nodes/playing.rs`), drawn by the frame's own renderer as one more eye (`shows_an_effect_alone`): a dim sky of its own, and a floor only
  where something strikes, half a metre below where the effect stands (`what_strikes_is_seen_no_lower_than_the_floor_it_lands_on`). It is no onlooker, so it wakes no region, no sowing and no streaming by nearness, and it bounces no light, so the probes of the scene never learn from it. Its picture
  costs what a small view lit by raster does, and only while the pane is seen
  (`what_plays_has_the_shape_of_the_room_it_is_given_and_nothing_is_drawn_once_the_pane_is_left`). `an_effect_pictured` draws the same with no scene and no window, for the agent of `mcp.md`.
- **It is seen in place of the canvas when asked** (`plays_over_the_canvas`, a toggle in the head of the pane), with the rows of the node that is chosen beside it and the whole pane where none is, so numbers are
  turned over a picture as large as the pane. The canvas comes back by the same toggle or as a node is added
  (`what_plays_is_seen_in_place_of_the_canvas_when_asked_and_the_canvas_comes_back_to_add_a_node`), and `editor.toml` keeps which it was, as it keeps the sizes of the panes
  (`an_effect_seen_in_place_of_its_canvas_is_so_again_and_a_memory_that_never_said_so_has_both`). Beside the canvas it is never a sliver: in a low pane it takes from the rows, which scroll, until it is
  `LEAST_HIGH_PLAYED_IN` or most of the side (`what_plays_is_never_a_sliver_in_a_small_window_with_a_large_scale`).
- **It goes by the fixed step and its trails are gone over again** wherever it is stood in its time, so a moment looks as it would have come to
  (`where_it_is_put_in_its_time_is_where_it_would_have_come_to`). What ends begins again by itself, what does not has a bar of ten seconds. A change goes over the time that passed with what
  it says now, held still or not (`a_change_is_seen_though_it_is_paused_and_what_else_is_in_the_air_stays`).
- **It is framed by where its particles mostly are** (`where_it_is_mostly_seen`) and not by the ball they are culled by, which holds the farthest any could go. It is framed as it is opened and when asked, never
  as it is changed, so a change is not hidden by the eye moving with it.
- **The stops of a node are dragged on a strip** (`panels/nodes/stops.rs`), the same for `life-curve` and `life-colours` and for the `curve` and `ramp` of a material: a curve as high as it goes, colours as they run. A stop keeps between
  those beside it, since what the steps read goes by their order, and one drag is one deed
  (`a_point_of_a_curve_dragged_changes_what_plays_in_one_deed`, `the_points_of_a_curve_are_added_moved_and_removed_by_keys_each_in_a_deed`).
- **There is no Slang to read and nothing to compile**, so the pane has neither the text nor the time of a compiler for one, and its nodes wear icons and no pictures.

## What it costs

In ms of the device at 1920x1080 on the development machine (RDNA 4), in release, among the ground and models of `campfire`: the median of 120 frames played of each, a frame of the part, a frame of
the effect made of it (`EffectFile::of_particles`) and a frame of the part again in turn. A game was played and other code was built on the machine meanwhile, so what counts is the difference in a row and not how
large it is: the two of the part differ by up to 0.006 in any pass here.

| | Pass | `particles` | An effect |
|---|---|---|---|
| The campfire, 259 alive of 3 emitters | `wafted` or `effected` | 0.007 | 0.004 and 0.015 |
| 30 400 specks of 8 emitters that pass through | `wafted` or `effected` | 0.009 | 0.004 and 0.021 |
| The same that bounce | `flown` | 0.058 | 0.093 |

- **An effect costs a hundredth of a millisecond over the part, and not by how many it lets go**: `effected` is a pass more, and
  `wafted` still clears the line all of them are ranked in.
- **One that meets things costs three fifths more in `flown`**, 0.035 for the 30 400.
- **What draws them is the same** to within what the two of the part differ by (`puffed`, `ranked`, `bathed`, `basked`, `mingled`), traced and rasterized, and so is what a step of the world takes the processor. What they cover is what they cost (`particles.md`).

**Beside its canvas** one costs, the median of 120 frames with the same machine busy, over a traced frame of the scene that took 7.0 meanwhile for `fire` and 4.6 for `fireworks`, and its least tenth is a fifth below what is told for `fire`:

| | 286x255, beside the canvas at 1920x1080 | 932x602, in its place |
|---|---|---|
| `fire` | 0.35 | 0.51 |
| `fireworks` | 0.23 | 0.33 |

What does not grow with the picture is most of the small one: `ranked` 0.04 to 0.06, `skyward` 0.02 to 0.04 and the maps of its light. The processor takes 0.1 to tell it and 0.7 to draw it. Nothing is spent once the pane is left.
