---
paths:
  - "crates/laurus-render/src/focusing.rs"
  - "crates/laurus-render/src/lens.rs"
  - "crates/laurus-render/src/smearing.rs"
  - "crates/laurus-render/shaders/{focused,narrowed,reached,widened,evened,dispersed,lensed}.slang"
  - "crates/laurus-render/shaders/{strode,hurried,neared,smeared}.slang"
  - "crates/laurus-render/shaders/shared/{aperture,front,smear}.slang"
  - "crates/laurus-render/tests/{lensed,smeared}.rs"
  - "crates/laurus-runtime/src/lenses.rs"
  - "scenes/lens.toml"
---

# What a camera does to a picture

A view may have a `Lens`, which leaves what is out of its focus blurred, and a `Shutter`, which smears what moves while it is
open. Neither is unless asked for, and a view that asks for neither is the same picture to the bit, with no pass of theirs in
its graph (`a_view_that_asks_for_neither_a_lens_nor_a_shutter_is_the_same_picture_to_the_bit`,
`a_frame_pays_for_a_lens_and_a_shutter_only_where_its_view_asks_for_them`). What each pass costs is in `render.md`, *Through a
lens*.

## How a view says it

- **`aperture` of a `view` is an f-number, and its length is worked out, not said**: from the `field` and from how high the
  `sensor` behind it is, in millimetres (`lens_of`, `Lens::of`). So the same f-number leaves less in focus through a narrow field, as
  it does on a camera. A size of the sensor is said because nothing else fixes the metres: at one field a telephone's shows nearly
  all in focus where full frame does not.
- **What is in focus is a distance or a thing.** `focus` is in metres straight ahead, to a plane and not a sphere. `focuses_on` names an
  entity by its id, found as a shot finds what it `sees`, and the plane goes through where that stands (`kept_in_focus`), after a
  dolly and a turn have had their say. Where it is gone, or behind the eye, the distance is kept to
  (`a_lens_keeps_to_what_it_focuses_on_and_to_its_distance_where_that_is_gone_or_behind_it`). Who should be in focus is a game's
  affair: it sets the field.
- **`blades` gives what is blurred as many corners**, and under three it is round.
- **`shutter` is in seconds and not a share of a frame**, so a thing is smeared as far at 30 frames a second as at 144
  (`what_passes_is_smeared_for_as_long_as_the_shutter_is_open_at_any_frame_rate`). A film's half of a twenty-fourth is 0.02. At a high rate it is open for longer
  than a frame lasts, which no camera can and an eye does not mind.
- **They are fields as any other**: a script and a lane set them
  (`a_script_opens_the_lens_and_the_shutter_of_a_view_and_says_what_is_kept_in_focus`,
  `a_lane_pulls_the_focus_of_the_view_a_shot_is_seen_from`), and a shot eases them (`a_shot_eases_a_lens_and_a_shutter_and_heeds_how_its_camera_turns`). A
  focus is eased by dioptres, as a ring is turned; a lens or a shutter opens from nothing where the other view has none.
- **Whoever flies off leaves both behind** (`without_a_lens`), in a scene and in the editor's viewport: nobody pulls the focus for an
  eye that flies.
- **A flat scene has no lens and may have a shutter.** Its eye stands a kilometre back (`2d.md`), where everything is as far as
  everything else; what moves over the plane is smeared as anything is.

## A still is traced through the lens

Every frame of a still (`Effort::REFERENCE`) leaves from one point of the lens for the whole picture, by a sequence that fills it evenly
(`points_of_a_lens_fill_it_evenly_and_never_leave_it`), with the projection sheared so that the plane in focus stays where it is
(`Leaving`). The mean of the frames is the picture, whatever is mirrored, seen through glass or lit by raster
(`a_view_lit_by_raster_is_seen_through_a_lens_as_one_lit_by_paths_is`). The shear goes into the jitter, so no shader of the world knows of a lens, and the
bookkeeping of what is near, what is asked for and what is lit goes by the middle of the lens.

A still is never smeared: nothing moves in it.

## While played it is worked out from the depth

**It stands after `resolved` or the upscaler, before the glare, and the meter reads what was there before it** (`Painter::filmed`):

- after, since histories and upscalers want a sharp picture whose jitter they know, and each edge is then blurred once and not in
  every frame it is remembered;
- before the glare, for what scatters in a lens is the light that comes through it, so a disc glows as a disc;
- the meter reads the sharp picture, so a focus that is pulled moves no exposure and a person who turns it off sees the game as
  bright as others do;
- the vignette, the grade, the grain and the interface come after. What lies over the world is never blurred.

The depth and motion are those `fronted` and `mingled` hand on, as upscalers are handed them: a pane where little comes through it,
particles where they hide what is behind them, and else what is seen through the glass. The sky is infinitely far.

- **How wide a point is blurred is one formula for the still and the played** (`blurredBy`): the radius of the lens times how much a
  metre's inverse differs from that in focus, in pixels. A test holds the played to the still within 0.11 of the mean light and to under half of
  what a sharp picture is off by, still and walked, focused near, amid and wide open
  (`what_is_played_through_a_lens_is_near_what_is_traced_through_it_still_and_walked`), and 0.07 of that is the stairs `resolved` takes off
  the edges with no lens at all.
- **What is behind and what is before are gathered apart, at half the size** (`dispersed`). Behind the plane in focus a pixel takes light from what
  is blurred at least as far as it lies away, and from what is sharp nothing: no bleeding, no halo
  (`what_is_in_focus_neither_bleeds_into_what_is_blurred_behind_it_nor_leaves_a_halo_there`, which a blur that does not ask fails five times
  over). What is before spreads over everything, as much as it covers.
- **It reads every pixel of a grid within the disc and no rings of points**, or small discs come out square, crossed or spotted
  (`a_bright_small_thing_out_of_focus_is_as_round_and_as_wide_as_the_lens_says`). A radius takes eight steps at most (`apartOver`), an odd number of
  pixels apart, and `evened` gives each the mean of as many first, so that nothing bright falls between two. Behind the focus all go by one step, that of the sky,
  for a step that changed across a disc would show in it.
- **What is blurred by less than some four pixels is gathered at the whole size** (`spreadCloseBy`), or a slight blur would be coarse. Wider than that it
  is never gathered there, whatever half the size could not find: a pixel under a near thing with nothing seen behind it takes the light of that thing
  (`foundWide`). Gathered at the whole size after all, a near thing wide open cost 13 ms and now costs 0.1.
- **No disc is wider than a twentieth of the height either way** (`WIDEST_SHARE_OF_THE_HEIGHT`), which bounds the cost. A still has no such bound.
- **What it cannot know**: what stands hidden behind the edge of a blurred near thing is made up of what is about it; what a mirror shows is
  as sharp as the mirror, and what lies inside of rough or filled glass as sharp as the glass.

## What is smeared

- **The motion is that which upscalers are told**, over the time since the last frame, half of it either way of where a thing is now. So frame generation changes
  nothing: it is handed the smeared picture with the sharp depth and motion, and what it puts between two frames is smeared as long as they
  are (`upscaling.md`). A cut has no motion (`Take` in `cutscenes.md`).
- **A fast thing smears over the still ground and the ground stays sharp; one that is followed stays sharp over ground that smears**
  (`what_passes_leaves_the_still_ground_sharp_and_what_is_followed_stays_sharp_over_it`). A pixel is made of its own smear, from what is no nearer
  than it, and of what passes before it, found through the longest smear about (`neared`).
- **An eye's own turning smears nothing unless it is heeded** (`turning` of a `Shutter`,
  `the_turning_of_an_eye_smears_nothing_unless_it_is_heeded`): a person who looks about would be given a picture they cannot read. How far a pixel went
  by the turn and the field alone is taken off, unless that leaves more than there was, which is what is followed by turning. The camera of a shot and an
  eye of a panel are turned by the game and not by the person, so they heed it (`heeds_its_turning`).
- **None is longer than a tenth of the height** (`LONGEST_SHARE_OF_THE_HEIGHT`).
- What a mirror shows is smeared as the mirror moves.

## What a person says

`DEPTH_OF_FIELD` and `MOTION_BLUR` on the `Accessibility` page have the last word over any game, and less motion takes the smear away
whatever is chosen (`as_the_person_has_it`,
`what_a_person_says_of_a_lens_and_a_shutter_wins_over_what_a_game_asks_while_it_is_played`). *When turning too* heeds the person's own turns. They are applied to
the view before anything is drawn, for the screen and the eyes of panels alike, so the picture of a save is as the person saw it. What is
edited or captured is as authored.

`laurus -- capture scenes/lens.toml --view "Across the row"` shows the still, and `--walking 0.2` the played beside it; `--view "What passes" --walking 3` what a
shutter does. A capture stands still while its eye walks, so what a script moves is seen smeared in play alone. `--scored` holds a walk to stills and so closes
the shutter. `scenes/arrival.toml` pulls its focus from the fire to who stands behind it.
