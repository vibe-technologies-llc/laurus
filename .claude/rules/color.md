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
display is a defect, however good the frame is otherwise. Nothing here is built yet; this is
what the code is written against, and each part becomes a test as it lands (`docs/FEATURES.md`).

## One working space

**Everything between a decoded asset and the display mapping is scene-referred linear BT.2020
with a D65 white.** Lighting, materials, volumetrics, denoising, grading and the interface all
work in it. BT.2020 because every display gamut a compositor can describe (sRGB, Display P3,
BT.2020 itself) lies inside it and shares its white, so no chromatic adaptation runs per frame
and no conversion to a display loses colour until the last step.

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
- **Exposure is explicit**, one value per view, chosen by a meter or by the author. Buffers
  carry radiance already multiplied by the frame's exposure, since daylight in nits does not
  fit a half float; a history buffer written under another exposure is rescaled when read.
- **A value stored in a half-float target is bounded to what the format holds, and a NaN is
  written as zero.** One unbounded sample otherwise poisons every filter that touches it.

## Assets carry their colour space

- **Every colour texture is tagged with its primaries and transfer function at import**, from
  what the file says (an ICC profile, a cICP tag, EXR chromaticities) and otherwise from the
  format's convention (glTF base colour and emission are sRGB). Hans read only EXR
  chromaticities and took everything else for sRGB.
- **Data is not colour.** A normal, roughness or mask texture has no colour space and is never
  converted.
- **A texture is converted into the working space once**, by one function, and that function
  is the only way texels reach lighting.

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
  and luminance is mapped without shifting hue. The operator itself is open work.
- **The interface is composited in the working space before the mapping**, not blended in
  sRGB after it, so an editor panel and the viewport beneath it are one picture.

## What the surface declares

- **Laurus describes its pixels to the compositor itself** through `wp_color_manager_v1`: a
  parametric image description of the primaries, transfer function and luminances it encoded
  with, set on the surface through `wp_color_management_surface_v1`. The swapchain is created
  in the pass-through colour space (`VK_COLOR_SPACE_PASS_THROUGH_EXT`), so the Vulkan driver
  attaches no description of its own: a surface takes one colour-management object, and
  whoever owns it also reads the preferred description
  (`wp_color_management_surface_feedback_v1`), which Vulkan has no call for.
- **The encoding follows the preferred description** where the compositor supports it as an
  input, so pixels can pass through unconverted and a fullscreen surface can be scanned out
  directly.
- **The description always matches the pixels.** It changes in the same commit as the first
  frame encoded the new way, never a frame before or after.
- **Without the protocol, laurus presents sRGB**, which is what a compositor assumes of an
  untagged surface, and reports once that wide gamut and HDR are unavailable and why. It never
  guesses a wider encoding the compositor was not told about.
- **A capture is tagged.** A screenshot or recording carries the colour space it was written
  in (a cICP tag in PNG, chromaticities in EXR), in the display's encoding or the working
  space as asked.
- Windows fills the same contract through its own description of a swapchain's colour space;
  nothing above the platform seam changes.

## Written once

`laurus-color` holds the arithmetic in Rust: primaries and white points, the matrices derived
from them (never pasted), the transfer functions and their inverses, luminance and gamut
mapping. It is tested against published values and round trips with no GPU. A shader's
constants and conversion functions are generated from it, so Rust and Slang cannot disagree.
