---
paths:
  - "crates/laurus-color/**"
  - "crates/laurus-wayland/**"
  - "crates/laurus-platform/**"
  - "crates/laurus-render/**"
  - "crates/laurus-asset/**"
---

# Colour

The contract every stage is held to. A picture whose colour is wrong on a correctly set up
display is a defect, however good the frame is otherwise. It is built end to end;
what is left is named where it is missing, and waits in `docs/ROADMAP.md`.

## One working space

**Everything between a decoded asset and the display mapping is scene-referred linear BT.2020
with a D65 white.** Lighting, materials, volumetrics, denoising, grading and the interface all
work in it. BT.2020 because the display gamuts a compositor describes (sRGB, Display P3,
BT.2020 itself) share its white and lie inside it, but for a sliver: Display P3's red sits
just past the edge and is held as a blue of about -0.0012
(`display_p3_sits_inside_the_working_space_but_for_a_sliver_at_its_red`). So no chromatic
adaptation runs per frame, and since nothing clamps a negative away, no conversion to a
display loses colour until the last step.

- **Nothing narrows the gamut before the display mapping.** Hans kept BT.2020 through
  lighting, then converted to BT.709 before grading and tone mapping with operators that clamp
  negatives, so its wide gamut never reached the screen. No stage converts to a smaller gamut,
  clamps to `[0, 1]` or clamps negatives away as a side effect.
- **Values are linear light.** A transfer function is applied on the way in (decoding an
  asset) and on the way out (encoding for the surface), nowhere between.

## Units and exposure

- **Light is authored in photometric units** (a sun in lux, an emitter in nits, a lamp in
  lumens), so a scene lit by daylight and a scene lit by a candle are both right without a
  hand-tuned multiplier.
- **Exposure is explicit**, one value per view: `Exposure::Held` in stops, or
  `Exposure::Metered`. What is traced is multiplied by a fixed exposure and the meter's factor is
  applied as the picture is developed, so the meter never disturbs what is accumulated, and what it lets a path bring at most stays as it was
  while a picture settles (`render.md`)
  (`a_metered_picture_is_shown_alike_however_bright_the_scene_is`). `metered.slang` averages the
  logarithm of the light without its darkest and brightest parts, lets what is left run no more
  than six stops over that average (one lit window in the dark washed out the picture), shows a dim
  scene dimmer than a bright one, and follows a change as an eye does. Buffers
  carry radiance already multiplied by the frame's exposure, since daylight in nits does not
  fit a half float; a history buffer written under another exposure is rescaled when read. A sky with a moon or stars
  is traced under an exposure that follows the sun down, a stop a degree until 12 are gone, since starlight
  under the exposure of a day has three binary digits left, and its meter goes six stops lower
  (`has_a_night`, `a_room_is_shown_alike_on_every_frame_while_the_sun_sinks_outside_of_it`). Without them a scene
  keeps one exposure and a floor of −5 stops, so a lamp in a dark room stays a lamp in a dark room.
- **A picture of a sky is in no unit**: what a one in its file stands for is the scene's to say, in nits (`scene.md`).
- **White is the view's to say.** `white` in kelvin is the light an eye there has got used to, and
  the picture is adapted from it as it is developed (`display_seen_under`, `seen_under`); without
  it daylight is white. Lights are never recoloured to fake it.
- **A value stored in a half-float target is bounded to what the format holds, and a NaN is
  written as zero.** One unbounded sample otherwise poisons every filter that touches it.

## Assets carry their colour space

- **A picture that is not glTF's is of the colours its file says** (`Space`, `told_by`), and of sRGB where it says
  nothing. A PNG is heard in the order its standard gives: its codes (`cICP`), its profile (`iCCP`), `sRGB`, then
  `gAMA` with `cHRM`; a JPEG and a WebP by the profile they carry, a KTX2 by the primaries of its description.
  A `gAMA` of 0.45455 is the sRGB curve, which is what every program that writes it means by it.
- **A profile is read where it is a matrix and curves** (`profile::read`: `curv`, `para`, `cicp`, or the one curve of a grey
  one), from the white of profiles, D50, to ours by Bradford (`Space::of_a_profile`, `Primaries::adapted_to`), as any
  other white is (`a_profile_and_the_primaries_it_was_made_of_are_one_space`). It is held to what Little CMS shows
  (`a_picture_of_adobe_rgb_is_seen_as_little_cms_shows_it_however_it_says_so`).
- **A picture of a sky is linear and of the colours its file says**: the `chromaticities` of an OpenEXR file, the `PRIMARIES` of a
  Radiance one, BT.709 where neither is said. It is cooked into the working space, whites adapted by Bradford, and what is below
  zero there is left out. It is stored as blocks of light without a sign (`Coding::LightBlocks`), linear up to 65 504 times a one; what is
  brighter and is no sun taken out stops there. A sign would keep nothing: a part is below zero only where the working space does not
  hold a colour, and that part is gone before a block is made.
- **What is not understood is said, with why, and read as sRGB** (`Misread`): a profile of tables or of inks, a damaged
  one, codes nobody gave a meaning, primaries that span nothing. A picture a person can see a little wrong is worth more than none, where a
  video of unknown codes is refused.
- **Texels are kept in the narrowest of three spaces that holds them** (`ColoursIn`: BT.709, Display P3, the working space),
  always along the sRGB curve in eight bits. What is in one of them already, by any wording, keeps its texels to the bit; anything
  else is carried once, from sixteen bits where the PNG has them
  (`a_dark_step_that_eight_bits_would_lose_is_kept_of_a_linear_picture_of_sixteen`), and what leaves the space is brought to
  the nearest colour of the same hue (`Gamut::nearest`).
- **glTF's textures say nothing**: the format says base colour and emission are sRGB and that a profile in them is passed over
  (`Tags::PassedOver`), and a file is to look the same here as elsewhere.
- **A factor and its texel are multiplied in the space the texel is in**, so whoever wears such a picture brings its tint there
  first (`ColoursIn::from_bt709`, `tinted`); a strong tint therefore shades a wide picture a little otherwise than a narrow one of the same colours.
- **A video's colour is what its stream says** (`Coded`, `video.md`): primaries, curve, matrix and range from its
  codes, converted into the working space as each frame is decoded, its reference white on working white, whether it
  is SDR, PQ or HLG. A code we do not know refuses the video; it is never taken for sRGB.
- **Data is not colour.** A normal, roughness or mask texture has no colour space and is never
  converted, whatever its file says: a program that tags all it writes means nothing by it there
  (`a_tag_is_heeded_by_what_is_a_colour_alone_and_asked_for_in_the_working_space_it_comes_so`).
- **A texture's colour is converted into the working space once**, in the shader that samples
  it, by one function that is the only way texels reach lighting. Filtering and a change of
  primaries are both linear in light, so converting after sampling is exact, and the texels keep
  the precision and the blocks they were stored in.

## Display mapping

The last step, and the only one that knows about a display.

- **Its target is the compositor's preferred image description for the surface**: primaries,
  transfer function, minimum, maximum and reference luminance, and the mastering display where
  given. A setting of the person's may refine it (a peak the display misreports, a preferred
  paper white) but is never the source of truth; hans asked the person to type peak nits.
- **When the preferred description changes, the mapping follows on the next frame**: a window
  dragged to another output, HDR switched on, a profile loaded.
- **Reference white is where diffuse white and the interface sit.** A scene's diffuse white
  and an interface's white land at the description's reference luminance; highlights use the
  headroom above it up to the maximum. An SDR display has no headroom and the same mapping
  serves it.
- **Out-of-gamut colour is compressed toward the target primaries, never clipped per channel**,
  and light is mapped without shifting hue.
- **The operator is `developed`**, in `shared/display.slang`, run in the display's primaries: what
  lies past the gamut is drawn toward grey by its largest excess; a little contrast about middle
  grey; then the brightest channel follows a shoulder from half of reference white to the peak
  and the others keep their share of it, paling toward white only where much was compressed. The
  headroom is the one number that differs between SDR and HDR
  (`brighter_light_is_never_shown_darker_and_never_past_the_peak`,
  `colour_past_the_gamut_of_the_display_is_drawn_in_and_not_cut_off`).
- **The interface is laid over the developed world and encoded with it, once** (`laid.slang`), so a
  panel and the viewport beneath it are one picture to the compositor. It never goes through the
  operator: a tone curve made for light would turn the grey someone chose for a panel into another,
  and exposure would follow the sun. Its white is reference white, its colours are BT.709's turned
  into the display's primaries, and it is blended along the sRGB curve carried on past one, which
  is what toolkits draw the edges of letters for
  (`what_is_laid_over_the_world_covers_it_and_the_world_keeps_to_its_place`). A colour may be brighter than
  white or outside of BT.709. What the display cannot show is made paler or darker as a whole, never cut
  channel by channel, which would turn an orange yellow
  (`a_colour_brighter_than_white_or_wider_than_bt709_is_shown_as_far_as_the_display_goes`).

- **A lens scatters a little of what passes through it** (`Glare`, `glare.rs`): the light is halved
  octave by octave across the whole picture and mixed back in equal parts, which falls off with the
  square of the angle as the glare of an eye does. It moves light and adds none, happens before the
  meter's factor and the mapping, and is what makes a lamp at dusk look bright on a display that
  cannot be. What a view asks of its lens and its shutter is done before it (`lens.md`), so a disc out of focus glows as a disc.

- **A view may be graded** (`Grading` of a `View`, `graded` in `shared/grading.slang`, `Grade`, `Vignette` and `GradingTable` in
  `laurus-color`), and none is unasked. It stands after the glare and the meter's factor and before `developed`, on light in the
  working space that knows no display, so one grade serves SDR and HDR and the meter never sees it
  (`a_change_of_grade_starts_no_light_over_and_the_meter_never_sees_it`).
  - **In this order**: the vignette, which is the lens's; the light times `DEVELOPED_GAIN`, so that middle grey is 0.18 and
    diffuse white about one; the white the eye is used to with warmth and tint, one matrix; lift, gain and gamma a channel; contrast
    about middle grey; saturation; the table. A view's `white` moves there from the display's matrix (`Readied::display`), or
    no saturation would not be grey under a lamp
    (`without_saturation_what_is_seen_under_the_white_of_a_lamp_is_grey_all_the_same`).
  - **Each number is a thing one can name.** Lift is said in the signal black gets, along the sRGB curve, and leaves one where it
    is. Gamma leaves both ends and goes on straight past one, so highlights are not bent. Contrast scales by the brightest channel and keeps
    every hue. Warmth goes along the black bodies, a hundred mireds either way, and tint across them, white staying as bright
    (`warmth_leads_white_along_the_colours_of_what_glows_and_keeps_it_as_bright`). The shader is held to the arithmetic in Rust
    (`each_control_leads_known_patches_to_where_it_is_worked_out_to_lead_them`).
  - **A table is sampled in the space it was made for**, which the file does not say and the scene must (`Expects`): a finished picture
    in sRGB, ACEScct in AP1, or ARRI LogC3 at 800 in its wide gamut, in and out alike. The operator's own contrast goes before one for a
    finished picture and is taken off after, so on an sRGB display what the table gives is what is shown, up to the shoulder
    (`what_a_table_for_a_finished_picture_gives_is_what_that_picture_has`). A cube is read by tetrahedra, curves a channel each.
  - **Light over the end of a table is kept**: it is scaled down whole until it fits, led, and scaled up again, and what is below its
    beginning is added back, so a table that changes nothing changes nothing however bright, and highlights reach an HDR display
    (`a_table_that_changes_nothing_leaves_every_light_and_every_colour_of_it`,
    `light_past_the_end_of_a_table_is_led_as_its_brightest_is_and_kept_as_bright`).
  - **Two grades are eased by their numbers and two tables by mixing the light they give** (`Tables::between`), at most `MOST_TABLES` at
    once, the faintest left out (`two_tables_half_way_give_the_mean_of_what_each_gives`).
  - **What SDR and HDR differ by is what a display can show.** With the same primaries they are within a thousandth of reference white of each other up to
    half of it, where the shoulder begins, and within 0.18 up to it
    (`a_grade_holds_in_hdr_as_it_does_in_sdr_and_only_what_is_near_white_parts`). With wider ones a colour is up to a twentieth brighter or darker, graded or
    not, since `developed` takes its brightest channel among the display's own
    (`a_wider_display_shows_a_picture_within_a_twentieth_of_a_narrow_one_graded_or_not`).
  - **None is the same to the bit and costs nothing**: a view that asks for none is drawn by `developed.slang`, which knows of no grade, and one that
    asks by `graded.slang` (`a_neutral_grade_and_a_table_that_is_not_there_leave_the_picture_as_it_is_to_the_bit`). At 2560x1440 on
    an RX 9070 XT the pass takes 0.044 ms with none, 0.050 with a vignette, 0.066 with every number, 0.10 with a table of either kind and
    0.16 with every number and two tables (medians of seventy rounds by turns).
  - **What lies over the world is not graded**, nor a picture of one aspect
    (`what_is_laid_over_the_world_and_a_part_of_the_picture_shown_alone_are_not_graded`); a likeness is, and another eye wears what its own view
    says. Correction for those who tell fewer colours apart comes after, on the picture as it is shown.

- **Grain is a look a scene may ask for** (`strength` of `[grain]`, `grained` in `shared/display.slang`), and no
  scene has it unasked: at one it is what a picture traced for 64 frames and not reconstructed has left, chosen by
  eye and measured on `scenes/yard.toml`, and at none the pass gives to the bit what it gives without it
  (`with_no_strength_the_picture_is_the_same_to_the_bit_in_every_frame`).
  - **It is laid on developed light, once for each shown pixel**: after upscaling, the meter and everything
    remembered between frames, and before the encoding. So exposure never sees it
    (`the_light_the_meter_reads_has_no_grain`), a still capture comes clean as soon as without it
    (`a_still_picture_comes_clean_as_soon_with_grain_laid_over_it`) and has it on the picture it writes. Where
    nothing lies over the world `developed.slang` lays it; where something does, `laid.slang`, on the world
    alone and beneath the interface (`what_is_laid_over_the_world_has_no_grain`), so a generated picture has
    grain of its own and none that was moved. Pictures of other eyes, of one aspect, likenesses and films
    over the whole screen have none (`what_another_eye_sees_has_no_grain`). Raster and paths share both passes.
  - **Its spread follows the light as noise left of counted light does**: as the three-quarter power of the light,
    so the darker the more it shows beside what it lies on, fading out toward reference white, where what is
    seen is what glows and carries none. Each pixel is drawn apart from its neighbours from a long-tailed
    spread, mostly alike in its three channels and a little coloured, from the pixel and the frame's number.
  - **It moves no light**: what is added is as often taken away, and never more than the light there, so black
    stays black (`what_is_black_stays_black_under_any_grain`) and the mean stays
    (`grain_keeps_the_mean_of_a_grey_within_a_step_dark_or_bright`). A window's seed is its frame and a
    capture's the eye's, so a capture made twice is the same (`grain_is_new_every_frame_and_the_same_for_the_same_frame`).

## What the surface declares

An `ImageDescription` says what pixels are: primaries, transfer function, the luminances of
black, peak and reference white, and the target volume a display can really show where it is
narrower. It is what the compositor's preference is read into and what laurus declares back.

- **Laurus describes its pixels to the compositor itself** through `wp_color_manager_v1`:
  `declare` on the platform seam makes a parametric description (primaries by chromaticity,
  a named transfer function, luminances, the target volume), waits for the compositor to
  accept it and sets it on the surface through `wp_color_management_surface_v1`.
- **The driver describes nothing.** A surface takes one colour object and a second ends the
  connection (`a_second_colour_object_on_the_surface_ends_the_connection`), so the swapchain
  is made in the pass-through colour space wherever that is offered
  (`passes_pixels_through`, `VK_COLOR_SPACE_PASS_THROUGH_EXT`). Mesa 26.3 was seen to attach
  an object of its own the moment a swapchain named an HDR colour space, and none under
  pass-through: `the_pixels_are_described_as_the_compositor_prefers_and_by_nobody_else`
  presents beside the window's own object and would lose its connection otherwise. Where
  pass-through is not offered the sRGB colour space is taken and laurus declares nothing
  (`encoding_for`).
- **The description always matches the pixels.** What is declared is pending state that the
  next commit carries, and the commit is the present: `follow_the_display` declares and the
  renderer encodes that way from the very next frame, never a frame before or after.
- **The encoding follows what the compositor prefers** (`preferred`,
  `wp_color_management_surface_feedback_v1`), narrowed to what can be declared back: a curve
  laurus does not encode (HLG, BT.1886, a power other than 2.2) gives way to gamma 2.2 and
  then to the piecewise sRGB curve, a target is kept only where one can be declared, and a
  description that is unsound is not followed at all (`Told`). When it changes the window
  says `PreferredDescriptionChanged` and the next frame follows.
- **Extended linear is presented in half floats** where the device offers them in the
  pass-through colour space, declared as extended linear and carrying values past one; where it
  does not, it is answered with gamma 2.2 over the same primaries and luminances, since ten bits
  hold nothing past one (`encoding_for`, `Passing`). The swapchain is made again in half floats
  before the first frame encoded so, and in ten bits again once the encoding leaves linear
  (`carried`, `Carries`), so the description and the pixels change in the same commit
  (`linear_light_is_encoded_as_it_stands_where_values_past_one_are_carried`,
  `half_floats_passed_through_are_taken_where_values_past_one_are_carried`,
  `extended_linear_told_is_declared_back_as_extended_linear_with_its_peak_past_one`).
- **PQ stays in ten bits.** A step of ten bits of PQ parts light by under one percent from a
  hundred nits up, near what an eye can tell, and by more toward black
  (`a_step_of_ten_bits_of_pq_parts_light_by_under_one_percent_above_a_hundred_nits`). Half floats
  would halve that above ten nits and do far better below, but the link to an HDR display
  mostly carries PQ in ten bits, so a compositor quantises it there again; and a ten-bit PQ
  buffer can go to the screen as it is, where half floats double what is written and read each
  frame. What is left near black is a matter of dithering (`dithered`), not of a wider format.
- **Nothing is sent that the compositor would answer with a protocol error**, because that
  ends the connection and the window with it: a description is checked and put into the
  protocol's own units first (`Wire`), and what cannot go is `Undeclarable`, by reason. What
  the compositor itself turns down is `DescriptionRefused`. Either way the pixels stay as
  they were and the frame goes on.
- **Colour is managed only where a description can be made whole**: the compositor must take
  parametric descriptions with explicit primaries and luminances (`lacks`). Without the
  protocol, or without one of those, laurus presents what an undescribed surface is taken
  for and reports once what is unavailable and why; anything else is `ColourUnmanaged`. It
  never guesses a wider encoding the compositor was not told about.
- **An undescribed surface is taken for sRGB primaries under a 2.2 power** (`UNDESCRIBED`),
  not the piecewise curve: the protocol withdrew its `srgb` name for meaning both, KWin
  prefers gamma 2.2 for an SDR output, and it is what an SDR display does.
- KWin 6.8 takes explicit primaries, luminances and a target volume, and pixels in gamma 2.2,
  PQ, extended linear and the piecewise curve; the fixtures of `Accepted`'s tests are what
  it says.
- **A capture is tagged.** A screenshot or recording carries the colour space it was written
  in: a cICP chunk in PNG (`scene.md`). A recording, and the working space itself in EXR, are
  not built.
- Windows fills the same contract through its own description of a swapchain's colour space;
  nothing above the platform seam changes.

## Written once

`laurus-color` holds the arithmetic in Rust, in double precision, with no GPU and no
dependency:

- **A matrix is derived, never pasted.** `Primaries` are four chromaticities, and `to_xyz`,
  `to` and `luminance_weights` are computed from them; the published matrices appear only in
  the tests that check the derivation (`bt2020_to_xyz_is_the_matrix_of_bt_2087`,
  `bt709_to_bt2020_is_the_matrix_of_bt_2087` and their kin). `WORKING` names the working
  space once.
- **Two spaces with different whites are converted only by adapting**: `to` answers nothing
  rather than a matrix that would tint, and `adapted_to` goes through the Bradford
  `adaptation` of one white to the other, so white stays white
  (`adapting_from_d65_to_d50_is_the_bradford_matrix_as_published`). A display's white is
  rarely the working space's to the last digit, and a viewer is taken to be adapted to the
  display's. Primaries that span no gamut have no matrix either.
- **The colour of a light comes from its spectrum** (`spectrum.rs`): the response of the eye as
  fitted lobes, a black body by Planck's law, and `gathered` over any part of either. A colour
  temperature is integrated, never looked up.
- **A transfer function is a pair, `decoded` and `encoded`**, each the other's inverse over
  its range (`every_curve_undoes_itself_across_its_range`) and checked against the levels its
  standard prints. `Srgb` is the piecewise curve and `Gamma22` the pure power: they are two
  curves, a display is one or the other, and the difference is largest near black
  (`srgb_and_gamma_22_are_two_curves_and_part_most_near_black`).
- **A `Gamut` says what a display holds** of the working space, by its primaries and its headroom, and the `nearest` it has
  to what it does not: paler and darker as a whole, as `laid.slang` does it on the device
  (`what_is_past_a_gamut_is_made_paler_and_darker_whole_and_what_is_within_is_left_alone`). What eight bits cannot tell
  from its edge counts as held. `Hued` is the hue, saturation and value of a signal, of whichever primaries it is, for
  picking a colour and never for light.
- **Out of range is kept where the encoding can carry it.** The sRGB and power curves are
  mirrored through zero, so a negative or a value past one survives a round trip, as an
  extended-range surface needs; PQ has no such range and holds at its ends. No finite input
  gives a result that is not a number.
- **PQ is relative to its peak**: one is `PQ_PEAK_NITS`. No light encodes to a code a little
  above zero, which is the curve and not an error
  (`pq_encodes_no_light_just_above_its_lowest_code`).

**A shader's constants are generated from it**, so Rust and Slang cannot disagree:
`constants` writes a Slang module of the curves' constants, the numbers the curves go by
(`in_a_shader`), the matrices into the working space and its luminance weights, the bounds of the
table a video's curve is read from (`Tabled`, `video.md`), and
`laurus-render`'s build script puts it where its shaders import it. The operator's own gain, contrast and middle
grey are among them (`developing`), since a grade counts by them in both. No shader types one of
them (`a_shader_is_given_the_constants_the_curves_are_computed_with`).

## Encoding for the display

The last pass of a frame encodes the picture for the display, in `shared/display.slang`, told
what to do by a `Display` that `display_for` fills from the description in force. A scene is
developed first (`developed.slang`); the test pattern is encoded as it stands (`shown.slang`).

- **Working values count reference white as one.** They are taken into the display's
  primaries by `adapted_to`, scaled so reference white lands at the description's reference
  luminance, held between black and the peak of the target, and encoded with its curve.
- **A power curve reaches one at the brightest the description holds; PQ counts from its own
  peak.** So headroom is the peak over reference white, and where the display is dimmer than
  reference white, white lands on its peak
  (`a_reference_white_brighter_than_the_display_lands_on_its_peak`).
- **Extended linear counts one at the description's maximum luminance and goes on past it** to
  the peak of its target, as the protocol's normalised values and KWin's linear curve both have
  it: a description of 80 nits with a target of 800 has reference white at one and its peak at
  ten (`extended_linear_counts_one_at_its_maximum_and_goes_on_past_it_to_the_peak`). The signal
  is held to what a half float holds (`extended_linear_is_held_to_what_a_half_float_holds`), and
  `signalled` writes a value that is not a number as nothing.
- **What is quantised is dithered, in the signal that is written.** `signalled` shakes the encoded value by
  triangular noise a step of the target's bits either way (two uniform values from `Chance` of the pixel and the
  frame, so a dim gradient turns to fine noise the eye averages, not to bands), and the noise moves each
  frame. The step is in the `Display` (`step_of_the_code`, `frame`), which the renderer fills from what the
  swapchain holds (`bits_of_a_channel`, `dithered_in`): one over 255 for eight bits, one over 1023 for ten,
  none for half floats, which do not band, and none for the half floats the interface is laid over, which is
  encoded only once, at the end (`unsignalled`). A value of exactly black or at the top is kept as it is, so
  black stays black and white white, and the noise never takes a value out of the codes
  (`a_dim_ramp_in_eight_bits_has_no_long_flat_run_once_dithered_and_has_one_when_not`,
  `a_dithered_ramp_keeps_the_mean_of_every_block_within_half_a_step_of_what_it_should_be`,
  `black_stays_black_and_white_stays_white_under_dither`,
  `a_target_that_is_not_quantised_is_drawn_as_it_would_be_with_no_dither_in_any_frame`,
  `dither_changes_from_one_frame_to_the_next`).
- **The pattern's colour outside the display's gamut is held at its edge a channel at a time**,
  since it shows what the display can do and not what a picture should look like.
- **The test pattern is the proof.** A neutral grey scale, a ramp that goes on past reference
  white with a mark where it passes it, and the primaries of BT.709, Display P3 and BT.2020
  at full strength. `the_pattern_is_encoded_as_the_colour_arithmetic_predicts_for_every_kind_of_display`
  draws it through a graph on the GPU for six kinds of display and holds every pixel to what
  `laurus-color` computes in double precision; `a_picture_encoded_for_another_display_is_told_apart`
  shows the comparison can fail.
  `extended_linear_is_written_into_half_floats_past_one_as_the_colour_arithmetic_predicts`
  draws it into half floats, as a swapchain of them is, and reads its ramp back up to ten. A power curve is steep at black, so a value that should be
  nothing and is a rounding error away from it is the largest difference there is.

