# Typical mistakes with pictures

Handed to a fresh blind critic only (`cgs` `docs/LAYOUT.md`). Every entry reports what goes wrong, how to spot it, and what to do.

## 1. Default observer framing
- **what goes wrong**: Leaving framing unspecified produces an eye-level, centered, mid-distance, normal-lens snapshot that feels generic (`cdsi/guide.md`).
- **how to spot it**: Check camera height, subject off-center placement, and shot scale; if everything sits dead center at human eye level, framing fell back to defaults.
- **what to do**: Specify a distinct vantage (`water level`, `three-quarters from above`, `close-up`), focal length feel, and negative-space placement in the picture brief and `cdsi` fields.

## 2. Surface filter over weak lighting
- **what goes wrong**: Film grain, halftone, or paper texture laid over uniform flat shading looks fake rather than physical (`cdsi/guide.md`).
- **how to spot it**: Strip away the surface grain mentally and inspect the underlying key-to-fill light ratio and form shadows; see if depth collapses into flat midtones.
- **what to do**: Establish one clear key light direction, crisp cast/form shadows, and tonal separation first, then keep texture subtle and integrated into surfaces.

## 3. Softened scale words and drifted edges
- **what goes wrong**: Qualitative scale words soften during generation: `close-up` drifts to a waist-up shot, and `"at the edge"` drifts toward the middle (`cdsi/guide.md`; after `one-shot` by Imaginative Prompting, MIT, https://github.com/Imaginative-Prompting/one-shot, and `claude-video-skills` by Imaginative Prompting, MIT, https://github.com/Imaginative-Prompting/claude-video-skills).
- **how to spot it**: Measure framing proportions: a portrait `close-up` head should span roughly one-third to one-half of frame height, and `"at the edge"` belongs in the outer `10%` band (`<= 0.1` or `>= 0.9`).
- **what to do**: State concrete proportions, crop boundaries, and normalized `marks` coordinates (`0..=1000`) instead of vague size adjectives.

## 4. Subject merge and leaked accent colour
- **what goes wrong**: A dark silhouette fuses into a dark wall, or the single reserved accent colour scatters onto background props (`cdsi/guide.md`).
- **how to spot it**: View the image in greyscale to check figure-ground contrast along the subject silhouette, and scan whether minor props share the hero accent hue.
- **what to do**: Separate subject from ground by lightness or rim light, and reserve the accent hue strictly for the primary focal point or cue.

## 5. Additive clutter and unasked frame devices
- **what goes wrong**: Asking for `"richer"` or `"more striking"` detail invites extra props, vignettes, borders, or mascots nobody ordered (`cdsi/guide.md`; after `one-shot` by Imaginative Prompting, MIT, https://github.com/Imaginative-Prompting/one-shot).
- **how to spot it**: Inventory every object and edge element in the frame against the brief and `what it does not ask for`.
- **what to do**: Name the exact scene elements, keep resting negative space clear, and reject frames with invented borders or unrequested objects.

## 6. Empty sets and plastic surfaces
- **what goes wrong**: Floors sit bare, scale cues vanish, and materials render as smooth unweathered plastic (`cdsi/guide.md`).
- **how to spot it**: Inspect at `100%` zoom for large-to-small surface detail, contact shadows where objects touch the ground, and ordinary wear (dust, scratches, grain).
- **what to do**: Specify real material grain, ground contact, and at least one scale cue in the scene description.

## 7. Symbols for things and garbled lettering
- **what goes wrong**: Signs, book spines, screens, or backgrounds sprout unreadable gibberish letters or generic placeholder icons (`cdsi/guide.md`).
- **how to spot it**: Zoom to `100%` on every background placard, screen, label, and architectural sign; look for misspelled or alien letterforms and unexpected text when `words` was omitted.
- **what to do**: Leave `words` absent when no lettering belongs in the frame; when diegetic signage is required, keep `words` short and verify exact spelling on the returned pixels.

## 8. Mannequin poses, mirrored limbs, and broken hands or faces
- **what goes wrong**: Figures freeze in stiff symmetry, clone poses across crowds, or show fused fingers, extra limbs, and asymmetric pupils (`cdsi/guide.md`; after `one-shot` by Imaginative Prompting, MIT, https://github.com/Imaginative-Prompting/one-shot).
- **how to spot it**: Count fingers and trace limb joints against skeletal weight distribution; check eye alignment and natural asymmetric hand poses at `100%` zoom.
- **what to do**: Request an asymmetric natural action, specify clear hand placement, and inspect every face and hand before accepting a candidate or rough draft.

## 9. Unmotivated glow, clipping blowout, and crushed black voids
- **what goes wrong**: Emissive halos float without a light source, pale walls blow out past near-white (`> 215/255`), or shadows drop into pure black voids (`< 10/255`) (`cdsi/guide.md`; after `one-shot` by Imaginative Prompting, MIT, https://github.com/Imaginative-Prompting/one-shot).
- **how to spot it**: Trace every bright highlight back to a visible or motivated off-frame source and inspect highlight/shadow detail histograms for clipped flat plateaus.
- **what to do**: Anchor highlights to physical windows, lamps, or sky angle, preserve shadow texture above black void, and honor ordered `light-key` and `contrast`.

## 10. Wrong-size judging and colour-blind collapse
- **what goes wrong**: Judging only thumbnails hides hand/sign defects, judging only at `100%` misses weak composition, and red-green contrasts vanish for colour-vision-deficient viewers (`cdsi/guide.md`; after `one-shot` by Imaginative Prompting, MIT, https://github.com/Imaginative-Prompting/one-shot).
- **how to spot it**: Inspect both a phone-width preview (`~360 px` wide) for instant silhouette/gist and a `100%` greyscale pass for tonal separation and artifacts.
- **what to do**: Verify clarity at `360 px`, contrast in greyscale (no hue-only separation), and surface integrity at `100%` before approving a final picture.
