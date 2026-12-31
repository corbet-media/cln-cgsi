# cgsi: still pictures and picture edits

A generator built on `cgs`. It makes one still raster picture or one edited picture per order through `cai` (`Determinism::Recorded`, `rough: true` supported): `image.picture` and `image.edit`.

## What it makes, and where the border lies

| Makes | Does not make / border |
|---|---|
| `image.picture` (`text-to-image`, or `image-text-to-image` with `reference` inputs) returning role `picture` (`PNG`, `JPEG`, `WebP`) | Exact graphics/charts/icons (`cgsg`), motion/video (`cgsm`, `cgsf`), audio (`cgsa`, `cgsz`), or 3D/print decks |
| `image.edit` (`image-text-to-image` from one `source` picture plus optional `mask` and `reference`, defaulting `aspect` and `minWidth` from `source`) | Orders `limits.nearest_aspect` without pixel width/height; cuts to ordered shape (never through `marks[].at`), enlarges up to 2x with Lanczos3, and refuses beyond 2x |
| Pixel checks (`i.format`, `i.shape`, `i.empty`, `i.border`, `i.transparent`) plus CIELAB `cdsq` measurements (`i.light_key`, `i.saturation`, `i.contrast`, `image.aspect`) | No blind retry on `failed` (`unknown_cost`), no paid/named-model run without an owner `approval`, no unimplemented face-landmarker or 3D-pass checks (left `unproven`) |

[src/prompt.rs](src/prompt.rs) compiles `brief`, `cds` descriptions (`uses.toml`), verbatim `words` and `marks` (`0..=1000`) into one prompt: framing and light first, then a plain request for the picture, then the rest. A root `PromptProfile` (`cgs::models::ModelProfile` / `CommonRules` from `--cai-program` / `--profiles`, recorded in `chain.toml`) changes how some of it is worded; its rules are never printed.

## Description categories (`uses.toml`)

`cgsi` declares five visual/signage `cds` categories in [uses.toml](uses.toml):

- `brand`: 9 visual fields (`character`, `signature`, `never`, `accent`, `ground`, `ink`, `palette`, `accent-discipline`, `polarity`); mark geometry, typography, and verbal brand names stay unfollowed (`not_followed`).
- `image`: all 30 fields (`character`, `signature`, `never`, `medium`, `shading`, `linework`, `stylisation`, `shape-language`, `texture`, `light-quality`, `light-key`, `light-direction`, `light-source`, `look`, `colour-harmony`, `palette`, `colour-temperature`, `saturation`, `contrast`, `aspect`, `projection`, `shot-size`, `camera-angle`, `focal-length`, `depth-of-field`, `focus`, `composition`, `negative-space`, `background`, `text-in-image`).
- `look`: 12 visual fields (`brand`, `character`, `signature`, `never`, `polarity`, `ground`, `surface`, `ink`, `accent`, `palette`, `pattern`, `elevation`); UI/typography/CSS fields stay unfollowed so the root reports `not_followed` with reasons.
- `face`: all 35 portrait fields (`character`, `signature`, `never`, `age`, `presentation`, `skin-tone`, `skin-undertone`, `face-shape`, `proportions`, `build`, `eye-colour`, `hairline`, `hair-colour`, `hair-texture`, `hair-style`, `eye-shape`, `eyebrows`, `nose`, `lips`, `cheekbones`, `jawline`, `chin`, `facial-hair`, `skin-texture`, `facial-lines`, `distinguishing-marks`, `cosmetics`, `expression`, `eyelids`, `mouth-state`, `gaze`, `head-yaw`, `eyewear`, `headwear`, `attire`).
- `tone`: 11 lettering/language fields read via `cgs-tone` (`character`, `signature`, `never`, `language-tag`, `contractions`, `prefer-words`, `aside-marks`, `heading-case`, `emphasis`, `exclamation-marks`, `emoji`) when `brief.words` or `text-in-image` allows lettering in the frame (remaining prose/cadence fields and output-pixel `tone` checks stay `not_followed` / `unproven` since `cgsi` produces raster images without OCR).

Person verbatim `words` always win over derived `cds` fields (`words` rule overrides `text-in-image`).

## Brief schemas

- `schema/image.picture.brief.json` — `title`, `picture`, optional `look`, optional `words`, optional `aspect` (falls back to `cds` `image.aspect`), `minWidth`, optional `transparent`, optional `seed`, optional `marks` (`id`, `what`, `at` on `0..=1000`), `alt`, `rights`, `people`.
- `schema/image.edit.brief.json` — `title`, `change`, optional `keep`, optional `look`, optional `words`, optional `aspect`, optional `minWidth` (fall back to `source`), optional `transparent`, optional `seed`, optional `marks`, `alt`, `rights`, `people`.

Schemas stay synchronized via `cgsi schema --write` / `cgsi schema --check`.

## Checks

| Id | Code | Answers / measures |
|---|---|---|
| `i.format` | `format` | Complete, non-animated `PNG`, `JPEG`, or `WebP` matching declared `media_type` |
| `i.shape` | `dimensions` | Ratio within `+/- 2%` of ordered `aspect`, width `>= minWidth` |
| `i.empty` | `defect` | Not one solid colour, not nearly black or white throughout |
| `i.border` | `defect` | No uniform opaque border bar along an edge (`1%..=45%` deep) |
| `i.transparent` | `defect` | If `transparent`: corners clear (`alpha = 0`); otherwise every pixel opaque |
| `i.light_key` | `off_style` | CIELAB median `L*` (`high-key > 65`, `mid-key 35..=65`, `low-key < 35`) (`cdsq` `image.light_key`) |
| `i.saturation` | `palette` | CIELAB chroma `max`/`p90` for `none`/`low`/`normal`/`high` (`cdsq` `image.saturation`) |
| `i.contrast` | `contrast` | CIELAB `L*` `p95 - p05` span (`low <= 55`, `normal >= 25`, `high >= 65`) (`cdsq` `image.tonal_contrast`) |
| `cdsq` `image.aspect` | `entry_check` | Measured within `+/- 1%` when offered via `Make::entry_checks` |

## Example order

```json
{
  "contract": 1,
  "order": "0194e300-0000-7000-8000-000000000001",
  "kind": "image.picture",
  "zone": "private",
  "brief": {
    "title": "Heron at first light",
    "picture": "A grey heron standing motionless on one leg in calm shallow marsh water under willow branches, seen from water level in side profile on the right third.",
    "look": "Cold diffused morning light from the left, thin ground mist, slate grey and muted reed brown.",
    "aspect": "4:5",
    "minWidth": 1080,
    "marks": [
      { "id": "heron", "what": "Grey heron standing in shallow marsh water", "at": [640, 240, 240, 560] }
    ],
    "alt": { "en": "A grey heron standing in misty shallow marsh water at dawn" },
    "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" },
    "people": []
  },
  "requestedAt": "2027-01-04T09:00:00.000Z[Europe/Zurich]"
}
```

Skill instructions live in [skill/README.md](skill/README.md) and blind-critic failure patterns in [skill/mistakes.md](skill/mistakes.md); ordinary standalone orders live in [orders/](orders).

## Running and testing

```bash
cgsi declaration
cgsi schema --check
cgsi run --order orders/01-heron-first-light.json --store <dir> --door <cds or door.json> --cai <exchange-dir>
cgsi conform --generator target/debug/cgsi --door tests/it/fixtures/door.json --cai <exchange-dir> orders
```

## Sources

Checks and notes here cite work of others by a short path. The repositories:

| Cited as | By | Licence | Address |
|---|---|---|---|
| `one-shot` | Imaginative Prompting | MIT | https://github.com/Imaginative-Prompting/one-shot |
| `most-satisfying-animation` (`msa-*`) | Imaginative Prompting | code MIT, texts CC BY 4.0 | https://github.com/Imaginative-Prompting/most-satisfying-animation |
| `claude-video-skills` | Imaginative Prompting | MIT | https://github.com/Imaginative-Prompting/claude-video-skills |
| `de-kat-windmill` | Imaginative Prompting | code MIT; other material as its `NOTICE` and `ATTRIBUTION.md` say | https://github.com/Imaginative-Prompting/de-kat-windmill |
| `video-to-scene` | Imaginative Prompting | MIT | https://github.com/Imaginative-Prompting/video-to-scene |
