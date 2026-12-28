---
paths:
  - "crates/laurus-color/**"
  - "crates/laurus-wayland/**"
  - "crates/laurus-platform/**"
  - "crates/laurus-render/**"
  - "crates/laurus-asset/**"
---

# Colour

A picture whose colour is wrong on a correctly set up display is a defect. What is missing waits in `docs/ROADMAP.md`.

## One working space

**Everything from decoded asset to display mapping is scene-referred linear BT.2020, D65**, interface included: the display
gamuts share its white and lie inside it but for a sliver of Display P3's red, so no adaptation runs per frame and nothing is
lost until the last step.

- **Nothing narrows the gamut before display mapping**: no conversion to a smaller gamut, no clamp to `[0, 1]`, no clamping
  of negatives as a side effect. Hans converted to BT.709 before tone mapping and lost its wide gamut.
- **Values are linear light**; transfer functions only on the way in and out.

## Units and exposure

- **Light is authored in photometric units** (lux, nits, lumens), no hand-tuned multipliers.
- **Exposure is explicit per view** (`Exposure::Held` or `Exposure::Metered`). Tracing uses a fixed exposure and the meter's
  factor applies at developing, so accumulation is not disturbed. `metered.slang` averages log light without its extremes,
  lets at most six stops over it, shows dim scenes dimmer and adapts like an eye.
- **Buffers carry radiance times the frame's exposure** (daylight does not fit a half float); history under another exposure
  is rescaled. A sky with moon or stars (`has_a_night`) follows the sun down and meters six stops lower; others keep one
  exposure and a floor of -5 stops.
- A sky picture is in no unit; the scene says its nits (`scene.md`).
- **White is the view's** (`white` in kelvin, `display_seen_under`, `seen_under`); lights are never recoloured.
- **A half-float store is clamped to its range and NaN written as zero**, or one sample poisons every filter.

## Assets carry their colour space

- **A non-glTF picture is in the colours its file says** (`Space`, `told_by`), else sRGB. PNG order: `cICP`, `iCCP`, `sRGB`,
  `gAMA` with `cHRM`; a `gAMA` of 0.45455 is the sRGB curve.
- **Profiles are read if matrix and curves** (`profile::read`), D50 adapted by Bradford (`Space::of_a_profile`,
  `Primaries::adapted_to`), held to Little CMS.
- **Sky pictures are linear in their file's primaries** (BT.709 if unsaid), stored as `Coding::LightBlocks`, unsigned, up to
  65504; negatives are already gone in the working space.
- **What is not understood is said and read as sRGB** (`Misread`): a slightly wrong picture beats none. A video with unknown
  codes is refused.
- **Texels are kept in the narrowest of BT.709, Display P3, working** (`ColoursIn`), eight-bit sRGB curve, carried once, from
  16 bits where there are, out-of-space brought to the nearest of same hue (`Gamut::nearest`).
- **glTF textures say nothing** (`Tags::PassedOver`), as the format says.
- **A factor multiplies its texel in the texel's space** (`ColoursIn::from_bt709`, `tinted`).
- **Video colour is what the stream says** (`Coded`, `video.md`).
- **Data is not colour**: normals, roughness and masks are never converted, whatever their tags say.
- **Texture colour is converted once, in the shader sampling it**, by one function; exact after filtering.

## Display mapping

The last step, the only one that knows a display.

- **The target is the compositor's preferred image description** (primaries, curve, luminances, mastering display). A person's
  setting may refine, never be the truth; a change is followed on the next frame.
- **Diffuse white and interface white sit at reference white**; highlights use the headroom above, SDR having none.
- **Out of gamut is compressed toward the primaries, never clipped per channel**, without hue shift.
- **The operator is `developed`** (`shared/display.slang`) in display primaries: gamut pull to grey, slight contrast about
  middle grey, then a shoulder on the brightest channel from half reference white to peak, others keeping their share.
- **The interface is laid over and encoded once** (`laid.slang`), never through the operator or exposure, blended along the
  sRGB curve past one as toolkits expect; what cannot be shown is paled or darkened whole, never per channel.
- **Glare** (`Glare`, `glare.rs`) halves octave by octave and mixes back equally: it moves light, adds none, before the meter
  factor; lens and shutter come before it (`lens.md`).
- **Grading** (`Grading` of a `View`, `graded` in `shared/grading.slang`, `Grade`, `Vignette`, `GradingTable`) is none unless
  asked, after glare and meter factor and before `developed`, scene-referred, so one serves SDR and HDR.
  - **Order**: vignette; times `DEVELOPED_GAIN` (middle grey 0.18); adapted white, warmth and tint in one matrix; lift, gain,
    gamma per channel; contrast about middle grey; saturation; table. A view's `white` moves here (`Readied::display`), or
    zero saturation is not grey under a lamp.
  - Lift is in sRGB signal; gamma keeps the ends and goes straight past one; contrast scales by the brightest channel;
    warmth follows black bodies, white staying as bright.
  - A `GradingTable` may hold a curve for each channel before its cube (`after`), kept exactly and never baked in: what it
    gives is held to the cube's range, and light is held to the range of the curve. On the card its nodes follow the cube's.
  - **A table is sampled in the space the scene says** (`Expects`: sRGB, ACEScct AP1, LogC3 800, S-Log3 with S-Gamut3.Cine,
    V-Log with V-Gamut, LogC4 with ARRI Wide Gamut 4, Log3G10 with REDWideGamutRGB, DaVinci Intermediate with DaVinci Wide
    Gamut); cubes tetrahedrally. Each log's numbers and primaries are its maker's printed ones, and all are one shape
    (`LogCurve`), so the card is told numbers and no shader names a camera. A new one is a variant of `Expects` in its `ALL`,
    a word in the scene and a line in the runtime. The
    operator's contrast goes before and comes off after a finished-picture table. Light past its end is scaled down, led and
    back, what is below added, so an identity table changes nothing.
  - Grades ease by numbers, tables by mixing light (`Tables::between`, `MOST_TABLES`).
  - The editor's viewport takes a view's exposure, white and grade anew while it stands exactly where that view does, and keeps
    what it last had once moved off.
  - A wider display differs by up to a twentieth, graded or not.
  - **No grade is bit-identical and free**: `developed.slang` knows none, `graded.slang` does (0.044 to 0.16 ms at 1440p).
  - Overlays and aspect views are not graded; likenesses are. Colour-vision correction comes after.
- **Grain** (`[grain]`, `grained`) is off unless asked, bit-identical at none. On developed light once per shown pixel, after
  upscaling, meter and history, before encoding; by `developed.slang`, or `laid.slang` under the interface on the world only,
  so generated frames have their own. None on other eyes, aspects, likenesses, films. Its spread follows the light to the
  3/4 power, fading to reference white, **moves no light** and is the same for the same frame.

## What the surface declares

An `ImageDescription` is primaries, curve, black, peak and reference luminances and target volume.

- **Laurus describes its pixels itself** by `wp_color_manager_v1` (`declare`, `wp_color_management_surface_v1`).
- **The driver describes nothing**: a surface takes one colour object and a second ends the connection, so the swapchain is
  pass-through (`passes_pixels_through`, `VK_COLOR_SPACE_PASS_THROUGH_EXT`; Mesa 26.3 attaches its own under an HDR space).
  Without pass-through, sRGB and nothing declared (`encoding_for`).
- **The description always matches the pixels**: declared state rides the present's commit (`follow_the_display`).
- **The encoding follows the preference** (`preferred`, `wp_color_management_surface_feedback_v1`) narrowed to what can be
  declared: unsupported curves fall to 2.2 then piecewise sRGB, unsound descriptions are not followed (`Told`).
- **Extended linear goes in half floats** where pass-through offers them, else 2.2 (`Passing`); the swapchain is remade
  before the first such frame and back (`carried`, `Carries`).
- **PQ stays ten bits**: under 1% steps above 100 nits, the link carries ten bits and it can scan out directly; near black is
  for dither.
- **Nothing is sent that would be a protocol error** (`Wire`, else `Undeclarable`; compositor refusal `DescriptionRefused`):
  pixels stay and the frame goes on.
- **Colour is managed only where a whole parametric description can be made** (`lacks`); else once reported and presented as
  undescribed (`ColourUnmanaged`). Never guess wider.
- **Undescribed is sRGB primaries under 2.2** (`UNDESCRIBED`).
- KWin 6.8 takes explicit primaries, luminances, target volume, 2.2, PQ, extended linear and piecewise (`Accepted` tests).
- **A capture is tagged** (cICP in PNG, `scene.md`); a film by its stream and container (`filming.md`); EXR is not built. Windows fills the same seam.

## Written once

`laurus-color` holds the arithmetic in Rust, doubles, no GPU, no dependency.

- **Matrices are derived from `Primaries`, never pasted** (`to_xyz`, `to`, `luminance_weights`); published ones only in tests.
  `WORKING` names the space once.
- **Different whites convert only by Bradford** (`adapted_to`; `to` answers nothing). Viewers are adapted to the display's
  white. Degenerate primaries have no matrix.
- **Light colours come from spectra** (`spectrum.rs`), Planck integrated, never looked up.
- **Curves are `decoded` and `encoded` pairs** checked to standards; `Srgb` and `Gamma22` are different, most near black.
- `Gamut` says what a display holds and `nearest` pales and darkens whole; `Hued` is for picking, never light.
- Out of range is mirrored through zero for sRGB and power curves; PQ holds at its ends; finite input never gives NaN.
- **PQ is relative**: one is `PQ_PEAK_NITS`; black encodes just above zero.

**Shader constants are generated from it** (`constants`, the render build script, `developing`, `in_a_shader`, `Tabled`); no
shader types one.

## Encoding for the display

The last pass encodes in `shared/display.slang` from a `Display` (`display_for`); `developed.slang` develops, `shown.slang`
encodes the test pattern.

- **Working one is reference white**, adapted by `adapted_to`, held between black and target peak.
- Power curves reach one at the description's brightest, PQ counts from its own peak; a display dimmer than reference white
  puts white on its peak.
- **Extended linear is one at the description's maximum** and goes on to the target peak (80 nits with target 800: peak at
  ten), held to half float range, NaN as nothing.
- **What is quantised is dithered in the written signal** (`signalled`, triangular, per pixel and frame,
  `step_of_the_code`, `bits_of_a_channel`, `dithered_in`): none for half floats or the interface layer (`unsignalled`); exact
  black and top are kept.
- The pattern's out-of-gamut colour is held per channel, since it shows what the display can do.
- **The test pattern is the proof**: grey scale, ramp past white, three primary sets, held for six displays
  (`the_pattern_is_encoded_as_the_colour_arithmetic_predicts_for_every_kind_of_display`).
