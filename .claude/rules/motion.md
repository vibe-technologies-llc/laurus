---
paths:
  - "crates/laurus-runtime/src/motion.rs"
  - "crates/laurus-runtime/src/motion/**"
  - "crates/laurus-runtime/src/ragdolls.rs"
  - "crates/laurus-runtime/src/ragdolls/**"
  - "crates/laurus-physics/src/trailing.rs"
  - "crates/laurus-physics/src/trailing/**"
  - "crates/laurus-asset/src/rig.rs"
  - "crates/laurus-asset/src/rig/**"
  - "crates/laurus-runtime/src/models/made.rs"
  - "crates/laurus-scene/src/made_clip.rs"
  - "crates/laurus-editor/src/moving.rs"
  - "crates/laurus-editor/src/clipping.rs"
  - "crates/laurus-editor/src/clipping/**"
  - "crates/laurus-editor/src/document/clips.rs"
  - "crates/laurus-editor/src/panels/clips.rs"
  - "crates/laurus-editor/src/panels/clips/**"
  - "crates/laurus-editor/src/panels/posing.rs"
  - "crates/laurus-editor/src/editor/tests/clips.rs"
  - "scenes/**"
---

# Motion

`laurus-asset` knows how a skeleton stands and nothing of time or a world: `Rig::stands_under` blends
clips, lays others over them and hangs the joints together, and `bending.rs` and `wearing.rs` are arithmetic on
what comes of it. `motion.rs` of `laurus-runtime` holds what is played from frame to frame (`Posture`).

- **A `motion` plays a clip of the model beside it** (`motion.rs`): which by name, whether it `plays` and
  `loops`, its `pace`, backwards below nothing, where in it it is in `seconds`, and how long another
  `blends_over` it. What it plays is written in the part itself, so a save comes back to the moment
  and a script steers it by setting fields.
- **What has ended goes on with `next`**, round and round, if it names a clip, so a blow falls back into standing
  without a script.
- **Another clip starts at its beginning unless `seconds` was set with it**, and fades in over the ones
  before, which go on underneath, `MOST_BLENDED` at most. One that does not loop stops at its end and
  sets `plays` to false, which is how a script hears of it; whoever asks for the next clip then sets
  `plays` again.
- **Motions go on after `Move` and before `Settle`**, so what a frame asked for is seen in it, and by the
  frame rather than the step, since nothing solid is made of a pose: a solid model keeps the shape
  it has at rest, that of its resting weights.
- **An act of a cutscene leads what its clip carries** (`cutscenes.md`): what is `LedByAnAct` is moved by the steps of the
  cutscene, and `Latecomers` go on by less than the frame they were begun in.
- **A `mark` is a moment of a clip**, on a child of what moves: when the clip it names, or any where it
  names none, comes by its `seconds`, its entity and everything it hangs from is `told` what it
  `tells`, in the order of the moments and once each time round, backwards too
  (`a_mark_is_come_by_once_each_time_round_whichever_way_a_clip_is_played`). Only the clip that is on top
  has marks; one fading out under it says nothing more.
- **A `grip` puts a child where a joint of its parent's model is**: its `Place` is written each frame,
  whether the scene gave it one or not, so what it should be offset by hangs from it as a child with a place of its own
  (`a_clip_goes_round_and_what_grips_a_joint_goes_with_it`). So that place is neither told to who joined nor put back there:
  it goes with the joint of the figure they see (`goes_with_a_joint`).
- **`Rigs` is what the world knows of the models on the device**: `Models` puts it there as they come
  in. Until then a motion waits and loses no time of its clip.
- **A world being edited stands at the `seconds` its motions are written with**, and nothing is
  written back to them. The editor may hold one motion at another moment, or one clip of it that is not the one it is
  written with (`HeldAt`, a `HeldClip`), to look at it; a layer held so is faded in and out as far as it would be by then
  (`another_clip_is_looked_at_and_so_is_a_layer_faded_in_as_far_as_it_is_by_then`).

## What hangs from what moves

Everything more than one clip after another is a child of the model with a part of its own, so a prefab holds it,
the inspector edits it and a script finds it by its id:

```toml
[entities.fox]
model.file = "models/fox.glb"
motion = { clip = "goes", along = 1.4, carries = "b_Root_00" }

[entities.walks]
parent = "fox"
gait = { of = "goes", clip = "Walk", x = 1.0 }

[entities.runs]
parent = "fox"
gait = { of = "goes", clip = "Run", x = 5.0 }

[entities.tail]
parent = "fox"
over.joint = "b_Tail01_012"
motion.clip = "Wag"

[entities.looks]
parent = "fox"
gaze = { joint = "b_Head_05", at = "player" }

[entities.left-hind-foot]
parent = "fox"
foot.joint = "b_LeftFoot01_017"
```

- **`gait` gives a clip its place in a blend space**, at `x` and `y` over the values its `space` names, or over the
  motion's own `along` and `across` where none does, so a `motion` whose `clip` is that name plays them by how fast it is
  asked to go. A gait of version 1 stood at `along` and `across`, and `GAITS_STAND_AT_X_AND_Y` moves them
  (`a_scene_written_with_gaits_by_speed_is_read_and_played_as_it_was`). **They keep step**: it is the share of the round
  that goes on and not the seconds, so clips of other lengths never drift
  (`gaits_of_other_lengths_keep_step_while_the_speed_changes`), and its marks are those of the one that counts most.
- **`over` beside a `motion` lays it over the model's own**, in the order of `rank`: from a `joint` outward or all of
  it, as much of it as its `share`. One that `adds` lays what its clip changes since its first moment, or since the first
  moment of the clip it names `from`, so a pose held by hand is added onto whatever is under it
  (`a_layer_that_adds_takes_what_its_clip_changes_from_a_pose_it_names`). `fades_over` fades it in from when it is taken
  up and out toward its end, and one that `leaves` is despawned once its motion stops playing. An over plays what a
  `motion` can, a graph too, by the values of the model (`a_layer_over_a_model_plays_a_graph_of_its_own_by_the_values_of_the_model`).
- **`carries` names the joint that goes from where it began**: how far its clip takes it over the ground moves the
  entity instead, as a place is moved, or as the wish of a `walker`, which still stops at walls. Feet stay where they
  are put (`a_body_is_carried_as_far_as_its_clip_goes_round_after_round`). Height stays in the clip.
  **How far the clip turns it about the upright turns the entity**, the leaning stays in the clip. What has gone (`Gone`)
  is taken out of each clip before they are blended, and over the loop's end whole rounds are put one after another
  (`a_body_turns_as_far_as_its_clip_turns_it_however_the_frames_fall`). Where hips sway, so does the entity and what
  hangs from it, so name the joint at the root where a skeleton has one. A `walker` is given the turn in its bearing
  alone, at both ends of its step, so it shows at once.
- **A model that walks hangs below its `walker`, turned by half**: a model faces its +Z and a walker goes toward its own -Z, so a
  figure is a child with `place.bearing = 180.0`, as in `scenes/crowd/someone.toml`. A model beside the `walker` itself faces away
  from where it goes, and hears a `going_along` below nothing, so its gaits leave it standing. A script that turns the walker
  the other way itself does as well. The samples are held to it
  (`every_figure_of_the_samples_faces_where_its_walker_goes`,
  `every_figure_that_walks_on_a_terrain_of_the_samples_faces_where_its_walker_goes`,
  `the_stroller_of_the_lands_goes_round_and_round_the_meadow`).
- **`gaze` turns a joint to see** where its own entity stands, or the one it names by `at`, found as `find` finds
  one; no further than `most` from where the clips have it. `ahead` is the way the joint faces in the model at
  rest. **`reach` puts a joint there** by bending the two above it, the bend on the side it was. Both come after
  the clips and the feet, in the order of their ids, and cost nothing where there are none.

- **The shapes of a model go with its joints.** What a clip's `weighings` say is blended as its tracks are, through fades,
  spaces, graphs and layers (`Rig::weights_nudged`), a switch eased by inertia eases each weight by a decay of its own and a
  save keeps those (`Weight` in `inertia.rs`; a save without them eases the joints alone,
  `an_easing_saved_before_models_had_morphs_eases_the_joints_alone`). A layer from a joint outward weighs the shapes of the
  nodes in its branch. A figure lying limp keeps the face it fell with, and takes what it is given.
- **A `morph` on a child sets a shape by its name** (`shaped.rs`), over what the clips say by its `share`: every morph of
  that name, so one name moves a face, its teeth and its beard alike, one `morph` after another in the order of their ids.
  It is a part as any other, so the inspector, a lane of a cutscene and a script move its `weight`, and it is let go by
  taking it away (`a_shape_set_by_its_name_takes_the_place_of_what_the_clips_say_until_it_is_let_go`). A model with no
  motion, and one in a scene that is only looked at, shows it too. The editor offers the names.
- **A voice moves the mouth of who says it** (`lips.md`) between the clips and what a `morph` sets, by the same way
  (`Weighs`), and a jaw with no shapes after the clips, as a `gaze` is (`Bend::Opens`).
- **What else a clip turns is worked out with the weights** (`Posture::dials`, the `Dial` of `asset.md`), so a fade, a layer and a graph
  blend a colour as they blend a joint; a switch eased by inertia turns it at once. Clips of another model turn nothing.
  Whoever plays one wears materials of its own (`Models::follow_the_dials`, the outfits of `render.md`) from the first moment they
  differ from rest, so two of a model each show their own moment (`each_that_plays_a_clip_wears_the_colours_of_its_own_moment`).
  A lamp is worked out where it is lit (`Dimmer`), and one that gives nothing is not told to the renderer.
- **Scripts name shapes**: `morphs(entity)` lists them, `morph(entity, name)` reads how much of one shows with everything
  laid over it, and `set_morph(entity, name, weight)` sets the child that holds one, made the first time, and gives it.
- **A model with shapes and no joints is posed from the first time one shows** and from then on
  (`Posture::has_ever_weighed`), so one at rest costs what a still mesh does and a blink does not make a bent body anew
  each time (`a_model_with_shapes_and_no_joints_is_posed_from_the_first_time_one_shows`).
- **`keeps_volume` of a `model` keeps what twists between two joints from narrowing** (`render.md`), by the share it says:
  `Rig::pivots` gives where each joint stood when its skin was bound, about which its turn is told from its going. None by
  default, for most models are painted to be bent as glTF bends them.

## Graphs of motion

What a model plays is chosen by a graph of states rather than a script's line each frame (`graph.rs`). A motion whose
`clip` names states (their `of`) plays the graph, one naming gaits plays the space, and one naming neither plays the clip:

```toml
[entities.fox]
model.file = "models/fox.glb"
motion.clip = "body"

[entities.stands]
parent = "fox"
state = { of = "body", name = "stands", plays = "Idle", begins = true }

[entities.goes]
parent = "fox"
state = { of = "body", name = "goes", plays = "goes" }

[entities.leaps]
parent = "fox"
state = { of = "body", name = "leaps", plays = "Jump", loops = false }

[entities.lands]
parent = "fox"
way = { of = "body", from = "leaps", to = "stands", ended = true }

[entities.sets-off]
parent = "fox"
way = { of = "body", from = "stands", to = "goes", when = "going_along > 0.3 and on_foot", in_step = true }

[entities.jumps]
parent = "fox"
way = { of = "body", to = "leaps", when = "jump", over = 0.1, rank = 1 }

[entities.jump]
parent = "fox"
value = { name = "jump", is = "trigger" }
```

- **A `state` plays a clip, a space or another graph** by its `plays`, at its own `pace`, looping or not. A graph begins
  in the state that `begins`, else in the first by name. **`motion.state` is where it is**, the names of the states from
  the outermost graph inward joined by `/` (`WITHIN`), at most `MOST_NESTED` deep, so a save comes back to that state at
  its `seconds`, the editor reads it and a script that sets it is obeyed, eased as any way is
  (`a_state_that_plays_a_graph_goes_into_it_and_a_path_written_is_followed_back`).
- **A `way` leads `from` a state, or from any but its own `to` where it names none**, when its condition holds. Ways
  of an outer graph come before those of one within, and among them a lower `rank` first; the first that holds is
  taken. One that is `ended` waits for the clip's end and one that is `marked` for a mark that tells that word; they
  are asked after the clips move and the new state is moved on by the time left over, the others before. A frame
  takes at most one way before and one after, so a graph never runs round within a frame.
- **A `value` is a number, a flag, a trigger or a colour** (`is`), on a child of the model, so the network and a save carry it as
  any part. A colour is for an effect (`effects.md`), and no condition reads one. **A trigger is taken back by the way it fires**, and is kept until one does
  (`a_graph_goes_by_a_value_and_by_a_trigger_which_the_way_it_fires_takes_back`). Scripts reach them by `value`,
  `set_value` and `trigger`.
- **A condition is clauses joined by `and`** (`condition.rs`): a name, `not` a name, or a name compared to a number by
  `<`, `<=`, `>`, `>=`, `==` or `!=`. Empty, it always holds; a name nothing gives reads as nought and as unset. It is
  read once and kept (`Heeded`); one that cannot be read is said once in the log and its way never taken. Text is held
  to `MOST_SAID`, `MOST_CLAUSES` and `LONGEST_NAME`, and fuzzed
  (`a_condition_of_any_text_is_read_and_written_as_the_same_or_refused`).
- **A name is looked for among the values, then in the motion's `along` and `across`, then in the walk** (`Walked`):
  `going_along` and `going_across` are how fast a walker goes in the model's own frame, and `on_foot`, `in_the_air`,
  `climbing`, `swimming`, `on_the_ground`, `sliding`, `vaulting`, `hanging`, `pulled_up`, `running_on_a_wall`,
  `wall_at_the_left`, `crouched` and `going_up` what `Walking` says it does
  (`a_walker_steers_a_graph_by_how_fast_it_goes_and_whether_it_stands`).

- **A state's `x` and `y` are where the editor draws its box**, nothing to a game; a state without them is laid out
  by the editor (`editor.md`, *Graphs of motion*).
- **What a graph is doing is read whole by `graphed`** (`Graphed`): the state, the way still easing and how far
  (`Posture::switching`), where its space's point stands (`Posture::point`) and its values. A model the editor names in
  `GoesOnAlone` goes on in a world held still, by the frame's time, so values tried by hand move it
  (`a_graph_held_still_goes_on_alone_where_it_is_asked_and_says_how_far_its_switch_has_eased`).

### Blend spaces

A `space` names the values its gaits are placed over, `x` and `y`; one with no `y` is a line (`space.rs`, `Laid`).

- **Samples are placed by hand.** Each axis is measured by how far the samples spread on it, so metres a second and
  degrees weigh alike.
- **On a plane the shares come from a Delaunay triangulation**, Bowyer and Watson's, built once for a set of samples
  and kept per posture (`MOST_KEPT`): the three corners of the triangle a point is in share by where in it it is, and a
  point outside the samples is held to the nearest edge of their hull
  (`a_plane_of_samples_gives_each_all_at_its_place_and_three_share_between`,
  `a_point_outside_the_samples_is_held_to_the_nearest_edge_of_them`). Samples all on one line share as on a line, by
  the two nearest either side. Shares always come to one, and samples at one place count as the first of them.
  `MOST_SAMPLES` at most.

- **A ladder is a space over `going_up`**, with `climb down` at the pace of the walker below nought, `climb still` at nought and `climb up` at that pace. The three are of one length and still is a
  moment of the climb, so half the pace moves hands and feet half as far and none slides on what it holds
  (`a_figure_on_a_ladder_holds_on_without_sliding_and_never_goes_through_it`). The plain figure's go at 0.7 metres a second, what a walker sent at 1.4 climbs at.
  `scenes/climbs/climber.toml` is a prefab of a figure with it, a state of its graph while it is `climbing`.

### In step by marks

Clips blended in a space land their feet together, as Unreal's sync markers do it (`in_step.rs`).

- **What keeps them in step is the words their marks tell** that every clip of the space has exactly once, in the
  same order round the loop (`steps_of`). Between two such marks each clip is a stretch of its own length, and the
  round goes on through the stretches weighted by the shares (`Synced`), so where one clip's left foot lands, every
  other's does (`a_walk_and_a_run_blended_keep_their_feet_in_step_by_their_marks`). Clips whose marks differ keep step
  by the share of the round alone.
- **A way that is `in_step` starts its clip at the moment of the marks the old one was at**, so a walk becomes a run on
  the same foot; without marks in common, at the same share of the round.

### Easing a switch

- **A way eases by inertialization** (`inertia.rs`), as David Bollo told of it at GDC 2018: the new state is played at
  once, and what the old pose differed from it by, joint by joint in its parent's frame, is laid on it and decays to
  nothing over the way's `over` by a quintic (`Decay`) that starts at the offset and the speed it was changing at,
  never goes past nought and rests at the end. The speed is taken from the old clips a moment apart, the one before the
  switch or, where it is taken as a frame starts, the one they would have come to by its end
  (`a_switch_eased_by_inertia_goes_on_as_fast_as_the_joints_went_at_any_frame_rate`). A place decays
  along the line it is off by, a turn about its own axis; sizes are not eased. At the switch the pose is the old one
  exactly and from `over` on the new one exactly
  (`a_switch_eased_by_inertia_starts_where_the_pose_was_and_ends_on_the_new_one_exactly`). It costs one pose of the old
  clips at the switch and nothing of them after.
- **One that `fades` cross-fades** both over its time, as a motion's new clip does
  (`a_way_that_fades_blends_both_clips_over_its_time`), and one whose `over` is nought switches at once.
- **How far a body is carried** goes on through a switch: what the old clips had moved in a frame they were dropped
  in is kept.
- **A save keeps what a posture is midway through** (`midway.rs`, `Midway`), in a `midway` table of the save keyed by
  the entity's id beside `moving`, and only for a posture with something under way: an easing, a way still fading, or a
  clip played over not yet faded in, or a rise from lying limp. It holds the clips the posture blends, each by its state, seconds, pace, share,
  fade and the point its space stood at; the seconds since the top was taken up; the way being taken, in its own
  stored form; and the easing itself, each joint as the direction and the two decays it set off with (offset, speed
  and how long), a joint at rest as nothing. Loaded, it is handed to the posture once it is made
  (`midways_are_taken_up`) and taken up on its first frame that goes on, before any way is asked, so the game goes on
  frame by frame as it would have
  (`a_game_saved_while_a_switch_eases_by_inertia_comes_back_easing_as_it_would_have`,
  `a_game_saved_while_a_way_fades_comes_back_fading_as_it_would_have`).
- **The easing is kept and not worked out again** from the state left and its seconds: a way taken while another still
  eased, or while one faded, or from a space whose point has moved since, starts from a pose no single clip gives, and
  only the decays themselves bring it back to the bit (`what_is_under_way_is_written_and_read_back_to_the_bit`). It is
  a pose's worth of numbers, written only for the tenths of a second a switch lasts.
- **What is broken is dropped, not refused**: a number that is not finite or past what could be, more than
  `MOST_BLENDED` clips or more joints than a rig could have drop the entry, and a broken easing drops the easing alone
  (`what_is_under_way_and_broken_is_not_read`, `an_easing_read_from_numbers_past_what_one_could_be_stays_finite`).
  A save from before, without it, shows the new state at once
  (`a_save_written_before_switches_were_kept_loads_and_shows_the_new_state_at_once`). The table was added to `V1` of
  the save, which is not yet released, as a section one may leave out.

### Played over

**`play_over(entity, clip)`, or with a joint, plays a clip over whatever the graph plays**: a child with an `over` that
fades in and out over `SECONDS_A_CLIP_PLAYED_OVER_FADES`, laid on top at `HIGHEST_RANK`, the most a rank may be so a save
holding it loads, and leaves when the clip ends, the graph under it going on all the while
(`a_clip_a_script_plays_over_a_graph_fades_in_and_out_and_leaves_it_as_it_was`). Saved halfway through its fade, it comes
back at the fade it had (`a_game_saved_while_a_clip_played_over_fades_in_comes_back_at_the_fade_it_had`).

### Played the same

Ways are asked in a fixed order, the children of a model read sorted by their entities, and nothing reads the clock but
the frame's seconds, so a tape plays a graph again the same (`a_graph_played_again_from_its_tape_goes_the_same_way`) and
two frame rates end where each other do (`a_graph_ends_where_it_would_whatever_the_frame_rate`).

### Cost

A thousand of the figure of the tests, each with a graph of two states, one a space of three gaits kept in step by two
marks, a way eased by inertia now and then, take about 1.0 to 1.1 ms of a frame on a Ryzen 7 7700 in release, against
0.5 ms playing one clip each (`what_a_crowd_with_a_graph_each_costs`, ignored, run by `--run-ignored only`). It grows with
the states, ways and values a model has and not with the world.

## Matched to what a body does

A `repertoire` is the clips of a model a figure's next moment is chosen from by what it does and is asked to do
(motion matching), so it starts, stops, turns and changes pace with no graph drawn by hand. It is played by its name as a
clip is, by a `motion` or by a `state` among the others of a graph:

```toml
[entities.rover]
model.file = "models/rover.glb"
motion.clip = "legs"
walker.gathers = 0.2

[entities.legs]
parent = "rover"
repertoire = { name = "legs", feet = "left foot, right foot" }
```

- **A moment is what a body is about to do and how it stands** (`Moments`, `matching.rs` of `laurus-asset`), thirty a second:
  how far it will have gone and turned in each of `SECONDS_AHEAD`, how fast the hips go, and where each foot is and how fast,
  all in the frame of the body at that moment. Each kind of number is measured by how far it spreads over the whole
  repertoire, so metres, degrees and speeds weigh alike, and the five weights an author sets (`way`, `faces`, `hips`,
  `stance`, `steps`) mean the same for any clips. They stand at one; round about it the choice hardly changes.
- **They are made in memory as a model is first played and never written**: a minute of clips takes about two
  milliseconds, less than reading it back would be worth. `Matchings` shares them among all who are of one rig and say the same.
- **A search reads eight moments at once and skips thirty-two by their bounds**
  (`what_is_skipped_by_its_bounds_is_never_what_would_have_been_nearest`).
- **The way ahead is the walk's**: from how a walker goes toward what it is asked, as quickly as it `gathers` pace, facing
  the way it is asked to go where that is ahead of it and turning on as it turns where it is not. The hips asked for go as
  the body does and not as the clip, since that is what is seen. What has no walker above it and `carries` its hips is asked by
  `along` and `across`, and its clips move it (`a_repertoire_that_carries_its_entity_goes_as_it_is_asked_and_never_slides`).
- **The hips are held over the entity**: how far a clip has gone and turned since the pose at rest is taken out of it
  (`Carried::from_rest`), so a clip that goes forward and one in place are led alike. `root` names what is held, else what
  the legs hang from.
- **What is chosen is played until something is nearer by more than `stays`**, looked for `every` so many seconds, at once when
  the wish changes by `A_SUDDEN_CHANGE` and before a clip runs out. Each figure has its own turn, by its id, so a crowd spreads
  its searches over the steps (`a_crowd_takes_turns_to_choose_and_spreads_them_over_the_steps`). A switch is eased by inertia over `over`, and the clip goes up to `gives` quicker or slower
  to keep up with the ground.
- **A clip that ends as it begins goes round** (`Rig::goes_round`), found and not said. Another is not entered in its last
  0.45 s.
- **A `mark` that `lasts` says how readily the clip is entered in that while** (`entered`): `rather`, `seldom` or `never`
  (`what_a_mark_keeps_a_repertoire_from_is_not_entered_and_what_it_draws_it_to_is`). One that `tells` nothing says nothing.
- **`motion.state` ends in the clip chosen** (`goes/walk left`), so a save comes back in it, the editor reads it, and a script
  that writes a clip there sends the figure to it
  (`a_script_that_writes_a_clip_of_it_into_the_state_sends_a_repertoire_there`). `chosen` in `midway` keeps it for a clip fading.
  The walker's own pace and wish are in the save too (*The walk* in `physics.md`), so a figure saved as it walks goes on in its stride
  and takes no step to a halt (`a_figure_matched_to_its_walk_goes_on_after_a_save_in_the_stride_it_was_in`).
- **It goes by the fixed step and is shown between two** (`matched.rs`, `choosing.rs`): each step writes down how the body
  goes (`strides_are_taken`), and a frame takes the strides since the last from where they left the clip (`Matched`) and then
  shows it ahead by the share of a step gone, which the next frame takes back. So the same tape plays the same clips, to the
  bit, at any frame rate (`the_same_way_led_is_matched_by_the_same_clips_at_any_frame_rate`). A way of a graph into it is
  taken by the frame, as all ways are.
- **The network tells nothing of it**: each machine matches by how the walker goes there.

Against a graph of a space of three gaits, over one course of 23 s that starts, circles, runs, turns sharply, halts and turns
where it stands, a foot that is down slides half as fast and at most 0.35 m against 0.87 m
(`a_figure_matched_to_its_walk_slides_no_farther_than_one_led_by_a_graph`); held where they were put down (*Feet*), less than
a centimetre (`feet_that_are_held_where_they_were_put_down_do_not_slide_at_all`). What is left comes of the walk doing what no clip
does: give a walker `gathers` its clips can follow, and clips for what it is asked.

A search of a minute and a half of clips takes about 5 µs, of twenty minutes 47 µs, and a minute holds 210 KiB
(`what_a_search_and_a_minute_of_clips_cost`). A thousand matched walkers take 0.2 ms of a frame more than playing one clip each,
and less than by the graph above (`what_a_crowd_that_is_matched_costs`), measured on a Ryzen 7 7700 beside other work.

## Feet

A `foot` names the joint at the ankle, one a child (`footing.rs`). The ground under each is asked of physics
(`ground_under`, one ray down), the hips are let down by what the lowest foot lacks, each leg is bent as `reach` bends one
and the sole is turned to the slope, no further than `most`
(`soles_lie_on_a_slope_whichever_way_it_falls`).

- **What counts is how the ground differs from level at the entity's own place**, so on flat ground the clip is played
  to the bit as it was made (`on_flat_ground_a_clip_is_played_to_the_bit_as_it_was_made`). The centimetre a walker keeps
  from the ground is left as it is there, and taken back where the ground is not level.
- **A foot is down by as much as its joint is no higher than at rest**, or than `height` where a skeleton does not rest on
  its feet, and is lifted once it is `lifted_by` over that. A lifted one goes by its clip over the hips and asks nothing.
- **`holds` keeps a foot where it was put down** (`holding.rs`): the ball of it, the joint under the ankle, stays where it was
  trodden and turned as it was while the body goes on, until the clip has it more than that many metres off, from where
  it is dragged. Lifted, it goes back to its clip as it swings. Nothing by default, and the clip has the last word.
- **Hips are the nearest joint over every leg** (`what_legs_hang_from`), or the one any of the feet names in `hips`: a pelvis
  beside the spine and not under it is let down without the rest of the body.
- **Nothing lags on a slope and nothing jumps on a stair**: what is eased, over `eases_over`, is the part of a step the
  plane last stood on does not foretell, carried along with whatever is stood on. So is the body's own jump when a walker
  steps up (`who_goes_up_and_down_stairs_does_so_smoothly_and_puts_soles_on_them`).
- **In the air it fades** into the clip and back (`Walking` says when); what is no walker is always on its feet.
- **The ground is nothing of the walker above, nor of what hangs from it, nor another walker**, and heeds the layers the walker
  does. What moves by steps is trodden where it is shown and not where physics has it.
- **Farther than `METRES_FEET_ARE_SEEN_FROM` from who looks, nothing is asked.** A figure with two feet costs about two
  microseconds. The renderer says nothing of what is in view, so one behind the eyes costs the same.
- **Nothing of it is saved or written.** A world being edited has no bodies, so its feet find the ground by `Groundwork`
  (`physics.md`) and stand at once where they would come to stand in a game
  (`feet_in_a_scene_that_is_only_looked_at_stand_where_they_come_to_stand_in_a_game`).

## What swings after

A `swing` on a child names the joint it begins at, and that joint and all below it lag behind the clips and swing past them: hair, a
tail, an ear, a strap (`swings.rs`). `to` ends it at a joint further down. `scenes/swings.toml` has a ponytail, two ends of a scarf and
a heavy pouch on a figure that runs, halts and turns in a wind.

- **`stiff` is said in the kilograms a metre can carry, against what a metre `weighs`**, so what counts is the one over the other: as much as it
  weighs and it stays as it was modelled while its figure stands, which is what the defaults say and suits hair with nothing but its joint
  named; less and it sags, nothing and it hangs as a rope. How far it sags does not hang on how many bones it is made of
  (`how_far_it_sags_hangs_on_how_stiff_it_is_and_not_on_how_many_bones_it_has`). `slowed` is a share of what just does not swing past, and
  `most` bounds the angle at each joint.
- **A chain follows the longest way down** (`Chains`), and what branches off is a chain of its own on the bone it leaves
  (`what_branches_off_hangs_from_the_longest_way_down_and_a_joint_beside_it_stays`). A last joint goes on half as far as the one above it. A chain has
  `MOST_BONES_OF_A_TRAIL` bones; what lies beyond goes with the last.
- **It comes after all else that poses a figure** (`what_hangs_swings`, last in `move_on` but for grips): clips, layers, feet, gazes, a mouth, and lying limp. The pose under it is
  `Posture::settled` and what is shown is `Posture::stood`, so clips that key the joints are what it swings about, `share` goes from
  one to the other, a script and a lane lead it as any number, and what is gripped to such a joint goes with it
  (`what_is_gripped_goes_where_a_joint_that_swings_is`).
- **The solver is one of our own** (`Trail`, `trailing.rs`): points at the ends of bones, how they bend solved for all of a chain at once
  and into the step to come, so no stiffness can burst it (`no_number_a_scene_can_say_bursts_it_or_changes_its_lengths`), and
  bones laid out from the root at the end of a step, so their lengths are exact. Springs from bone to bone were passed over: they are soft or burst by the length of a step, and
  sag by how many there are. More than `TIMES_ITS_WEIGHT_IT_HOLDS_AT_MOST` is no stiffer. It works about its own root, so it is alike far from the
  middle of the world (`a_figure_swings_alike_at_the_origin_and_far_from_it`).
- **It goes by fixed steps and is shown by frames**, as cloths are: `swings_feel_a_step` notes the wind and the place at each step, and the frame takes the
  steps it has come to, the pose between that of the frame before and its own. Standing still it is alike to the bit at every frame rate, and on
  who runs within `METRES_APART_AT_ANOTHER_FRAME_RATE` but for a moment after a hard halt in a wind, for the pose at a step is known only from the frames around it.
- **A root that leaps takes the chain along** (`leaps`): a change of its going no body makes in a step, or a turn past a radian, moves the chain with it as it hangs, so who is set elsewhere
  whips nothing (`who_is_set_elsewhere_takes_what_swings_along_without_a_whip`). Only one step in a row counts as one. A quick halt is felt over a few steps.
- **It is at rest from the first frame** and costs a comparison while nothing moves it
  (`it_hangs_as_it_comes_to_rest_from_the_first_frame_on_and_stays_there`).
- **It is kept out of the limbs**, the capsules of the ragdoll (`limbs_of`), so a `bone` fits them: a head is guessed small, and long hair wants one of
  its own width there. A bone modelled within a limb stays as deep as it was and gets no deeper (`apart_at_rest`). It is looked at once more in the
  pose that is shown (`turned_clear_of_limbs`), for limbs move between a step and a frame (`nothing_swings_into_a_limb_of_who_wears_it`).
  **What swings is no limb** (`all_below`): it is neither a bone of the ragdoll nor says how long the limb it hangs from is, unless a `bone` names it, and then the
  physics has it while the figure lies limp.
- **The air holds it** by `thick`, `drag` and how fast it goes: the scene's wind with its gusts and its shelter (`physics.md`, *Shelter from the wind*), and a `fluid` lighter than
  water that flows and that it is in (`blown_through_at`).
- **One no eye is near is left alone** past `LENGTHS_ONE_IS_SEEN_TO_SWING_FROM` of its own lengths, or behind the eyes, as a cloth is; it keeps its bends and is taken up again going
  with its figure (`one_no_eye_is_near_is_left_alone_and_taken_up_again_without_a_jerk`).
- **A save keeps how it swung** in `swings`, by the figure's id (`Hung`), and one without it lets it come to rest. Nothing is told over the network: each machine works it out.
- **In the editor it swings where a clip goes on** and rests where the time is dragged to; a clip shown alone swings nothing
  (`it_swings_where_a_clip_is_looked_at_as_it_goes_and_rests_where_it_is_dragged_to`). No wind blows there. A chosen `swing` shows its bones, as thick as they are, and the limbs they
  keep out of (`what_swings_of`).
- **It meets no ground, no solid and no water**, nor another chain, so long hair of who lies limp sinks into the floor.
- **A hundred running figures cost 0.3 ms a frame more with a ponytail each and 0.6 with four chains, where a cape each costs 6.5**
  (`what_swinging_costs_beside_a_cape_and_in_a_hundred_figures`, ignored, optimised as tests are, on a Ryzen 7 7700 beside other work).

## Lying limp and rising

A figure whose `ragdoll` has gone limp is posed by the physics (`physics.md`, *Ragdolls*), and its motion is the way
that pose reaches the skins.

- **`Posture` holds how it lies** (`Lying`, `lying.rs`): standing, limp in a pose the physics gave, or rising from one.
  While limp it follows no gait and its feet tread nothing, and `limp_figures_are_posed`, before the motions go on each
  frame, lays the joints where the limbs lie between the last two steps; a joint that is no limb hangs from the one
  above as it hung when the figure fell, but for what a `swing` moves, which goes on swinging from the limbs. `figures_are_glimpsed`, after them, keeps the last two poses shown, which a fall starts from.
- **Rising blends each joint from how it lay to what the motion plays** (`risen`), in the joint's own space so a limb
  turns about its joint and never cuts across, eased in and out over `rises_over`, the graph playing under it all the
  while; `rises_with` is a clip played over the whole, as `play_over` plays one, fading in over the same time. The pose
  it lay in is said again from where the walker stood up, so the blend starts where the body was.
- **A save keeps a rise half done** in `midway` (`rising`: the pose it rises from, a joint twelve numbers, and how far it
  has come), taken up as soon as the posture is made, even with no clip playing
  (`a_figure_saved_halfway_through_rising_goes_on_rising_from_there`). One of another skeleton, or with a joint pressed flat,
  is left out and the figure stands, as from a save made before.

## Clips of another model

`clips_of` names a file whose clips are worn by this skeleton. Joints are paired by name, without what is before a colon and
whatever the case; a joint turns from its rest as much as the one it is paired with, in the model and not in its own
axes, so bones may be laid otherwise, and the first pair with another below it takes the place along, as much as it is taller and in metres
whatever size it hangs in, as Blender's FBX puts a skeleton of centimetres under one a hundred times as large
(`a_rig_of_an_fbx_wears_the_clips_of_a_gltf_and_its_own_are_worn_by_the_other`). The file is
read for its skeleton alone, off the frame (`only_moves`), and a clip is worn through when first played (`Worn`), at
thirty moments a second.

**They may rest in other poses and face other ways** (`pairing.rs`), found once for two files (`Pairing`):

- **Which way they face is the one turn about the upright that brings the paired joints nearest to each other**, taken as
  a whole quarter where it is nearly one.
- **A joint is first brought into their pose by where its bone points at rest**, toward the next joint that is paired. One
  with several bones, as a hand, is turned about the longest until the others fit. One with none, as a fingertip, is
  turned as the joint it hangs from
  (`a_clip_made_in_one_pose_puts_hands_where_they_belong_in_another_that_faces_elsewhere`).
- **A bone less than `DEGREES_WITHIN_ONE_POSE` off is of one pose** and nothing is corrected, as where a limb points
  there as a whole though its first bone does not: people are built otherwise without standing otherwise.
- **Which way a bone is turned about itself cannot be seen from where it points**, so palms end as the shorter way round
  from pose to pose leaves them.
- **What cannot be paired keeps still and is named once in the log** (`Unpaired`): one that points the other way, hangs
  the other way round or hangs from one that is not paired.

## Clips made of others

A clip that came with a model is changed, and one made from nothing, by a file of its own (`MadeClip`, `made_clip.rs`), text of the
kind `clip`; the model is never written. What it holds:

- **What it begins as**: a clip that came with a model (`from`: its `clip`, the `file` of another model or none for its own,
  where it `begins` and `ends`, its `pace` and whether it is `mirrored`), or nothing, for as long as it `lasts`. It is never
  another made clip, so none can go round in a ring.
- **Keys a joint** (`joints`, by name): a `turn` in degrees about x, y and z in what the joint hangs from, a `place` in metres
  and a `size`, each keys of a cutscene (`Keys`, `cutscenes.md`), written over what the clip does there or, with `adds`, added to
  it: a turn after the clip's own, a place beside it, a size times it. A turn goes the short way round from key to key, so one of
  more than a half needs a key between.
- **How its ends are joined** (`joins_over`): what is off at the end is led back to the beginning over the last seconds, by a
  curve that sets off and arrives level. The joint that `travels` keeps how far it has gone over the ground and turned about
  the upright, since a stride that joined those would jump back.
- **Which joints are the two sides of one body** (`pairs`), where the names do not say it, and its `marks`.

**Where it lies says what it is of, and no part has a field for it**: `models/fox.clips/leap.toml` is the clip `leap` of
`models/fox.glb` (`file_of_a_made_clip`), looked for beside the scene, in the project and among the sources, the nearest
standing first. It is laid into the model's own `Rig` beside the clips that came with it, so whatever names a clip names
it: a motion, a graph, a cutscene, a repertoire, another model by `clips_of`, a script's `clips` and `lasts`. One called as
a clip that came with the model stands in for it everywhere. Two models of one stem in one folder share theirs.

**It is worked out once, as it is read, into plain keys** (`made`, `models/made.rs`), and costs what any clip costs. What is cut is cut
between keys and keeps the curve it had (`what_is_kept_between_two_curved_keys_is_one_curve_however_it_is_cut`); keys laid
along a straight line stay as they are, and what eases is taken at sixty moments a second, or fewer where a clip would
hold more than a million. One with nothing changed is the clip to the bit
(`a_clip_made_from_one_with_nothing_changed_is_that_clip_to_the_bit`). The order is: cut, sped up, mirrored, keyed, joined, so keys and
marks are in the seconds of what is made and a key near the end is joined with the rest.

- **A mirror is told by the pairs and by where they rest** (`Rig::sides`): names that differ by left and right, or by an L and an
  R apart from the rest, are paired, whatever number an exporter put after them, and the way across is the one their rests
  lie apart along. Each joint takes what the other did from its own rest, so a skeleton whose bones are laid otherwise on
  either side is mirrored as it looks (`a_mirrored_clip_stands_as_a_mirror_shows_it_and_mirrored_twice_is_itself`). Weights
  of morphs change sides by the same names.
- **What makes no sense is left out and said, and the model's own clips stay**: a file that is no clip, a clip that is not
  there (`NoClipToMakeItFrom`), a model with no joint in common (`NoJointInCommon`). A joint that is gone is named once in the log
  and passed over, so a model exported again with one fewer keeps the rest.
- **A clip is followed as it is written**, one added and one taken away too: `Models` watches the folder and what each clip is
  made from, reads the rig again off the frame and puts it under the figures that wear it, whose meshes stay. A posture is
  made anew for it and goes on from the `seconds` its motion says.
- **`HeldOver` stands over the files**: whoever edits hands the stage the clips as they are held, or that one is gone
  (`holds_clips`), and only what changed is worked out again, in the same frame.
- **One clip is shown alone while it is made** (`Stage::shows_a_clip_alone`): no layer, gait, reach or foot on the ground moves the
  model besides, and it need have no `motion`
  (`a_clip_shown_alone_is_all_a_model_does_whatever_moves_it_or_nothing_does`). What is posed would otherwise be keyed with what was laid over it.
- An export and a pack take the clips of every model they take, and the models those are from (`takes_the_clips_made_of`).
  There is nothing of them to cook.

## The Clips pane

`panels/clips.rs`, below the viewport in the workspace that animates, makes and changes the clips of the model chosen, or of the one
the chosen thing hangs from. One is made from a clip that came with the model, as a copy of one made, or from nothing.

- **It shows the file and nothing worked out of it** (`Sheet`): a row for marks, one of all joints, and one a joint, hung as the
  skeleton hangs, with a diamond for each moment any channel of it is keyed at. Joints the model no longer has come last, in `WARNING`. The
  ruler, its scale and its diamonds are the Timeline pane's.
- **Clips are part of the document** (`document/clips.rs`): each edit is a deed with its `Hand`, undone in the order it was done among those of the
  scene (`a_clip_and_what_was_done_to_the_scene_are_undone_in_the_order_they_were_done`), kept beside the scene by what a crash leaves
  (`a_clip_left_unsaved_by_a_crash_is_taken_up_again`), and written when the scene is saved
  (`a_clip_begun_is_written_beside_its_model_when_the_scene_is_saved_and_gone_when_undone`). A second way to save would be one more thing to forget.
- **What is written elsewhere is taken up beside what was changed here**, joint by joint
  (`what_was_written_elsewhere_of_a_clip_is_taken_up_beside_what_was_changed_here`). A file that is no clip is said to be so and never written over
  (`a_clip_that_cannot_be_read_says_why_and_is_not_written_over`,
  `a_broken_clip_is_not_taken_in_and_one_broken_elsewhere_keeps_the_scene_from_being_saved`).
- **The clips of a model go along when it is moved** in the Files pane and come back when that is undone (`with_the_clips_beside`,
  `the_clips_made_of_a_model_go_along_as_it_is_moved_and_come_back_with_it`), since where they lie is what says whose they are. One changed
  and not saved keeps it where it is.
- **A drag is worked out from the clip as the press found it** (`changes_the_clip_by_hand`), so a key dragged over another and on leaves that
  one where it was. A key dragged onto another and let go takes its place.
- **Moments are whole thousandths of a second** (`thousandths`), so a key is found again by its moment after an undo. Snapping draws to keys, marks,
  the playhead and the ends, else to tenths.
- **Cutting or speeding a clip up keeps its keys and marks at the same moment of what it came of** (`takes_otherwise`,
  `a_clip_sped_up_or_cut_keeps_its_keys_and_marks_at_the_same_moment_of_what_it_came_of`), since they are written in the seconds of what is made.
- **A joint keyed first in a clip made from another adds to it, in one from nothing stands in its place**, and saying otherwise says its keys anew
  so that it stands as it did (`is_added_or_not`,
  `a_key_for_a_stance_brings_it_back_whether_it_is_added_or_stands_in_place`).
- **Copied keys are a clip in text**, so they are put down at the playhead of any clip and of any editor
  (`what_is_copied_of_a_moment_is_put_down_at_another_with_its_easing_and_read_from_text`).

## Posing in the view

While the pane stands at a moment the joints of the model are drawn over it (`Joints`, `panels/posing.rs`) and the tools of the view hold
the joint chosen and not the model. Scrubbing stands at one, and the toggle beside Play lets it go.

- **A joint is dragged by its dot or by the handles** on the one chosen (`Posed`, `clipping/posing.rs`): turned about itself, or led somewhere
  (`Rig::leads`). What is led with it is told by the skeleton (`Rig::led`): a hand or a foot takes its limb along and stays turned as it was, the hips
  carry the whole, and any other joint swings the bone above it
  (`a_hand_and_a_foot_take_their_limb_along_and_what_ends_none_swings_the_bone_above_it`). A limb is two bones nearly alike in length that have
  another side by name, or that hang on in one line where nothing has.
- **It is keyed at the playhead, once a drag** (`a_hand_pulled_in_the_view_takes_its_arm_along_and_is_keyed_once_where_the_playhead_is`), and shown as the clip
  has it all the while, so what is let go of is what was seen. Escape gives it up.
- **A click beside every joint lets go of the joint, and the next is the view's own**, or a miss would choose something else and lose the clip.
- **A pose is mirrored to the other side on demand** (`mirrors_the_pose`): the joint chosen and all below it, by the reflection a mirrored
  clip is made with, only what differs being keyed. From the hips the whole pose changes sides.
- Near an end that is joined to the other a key is joined with the rest, so a pose keyed there is not wholly the one shown.

## Marks of a model

glTF has no word for a moment of a clip: no extension of Khronos's or a vendor's names one, and Blender
writes an action's own properties into its `extras` but leaves its markers out. A scene says them, with a `mark` each, or
a made clip does for whoever plays it: those of its file are told by the entity whose model it moves and what that hangs from,
keep steps together as a scene's do, and draw a repertoire (`marks_of_its_clips`).
