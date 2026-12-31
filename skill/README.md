---
name: cgsi
description: Make or edit one raster picture through cai (image.picture, image.edit) with pixel checks and provenance.
---

# cgsi: still pictures and picture edits

1. **Look at `works/` first.** Run `cgsi list --store .` and `cgsi find --store . <words>` before ordering. When derived `cds` text disagrees with the person's verbatim `words`, the person's words win.
2. **Spend and retry discipline.** Free-tier runs need no approval. Any priced run or named `model` requires an owner spend `approval` first (`cgsi approve ...`). Never automatically retry after `failed` (`unknown_cost`).

## Which kind to order

| Kind | Use when | Does not belong here |
|---|---|---|
| `image.picture` | One new photograph, illustration, or painting made by `cai` (`text-to-image`, or `image-text-to-image` with `reference` inputs) | Charts, icons, diagrams (`cgsg`); moving video (`cgsm`, `cgsf`) |
| `image.edit` | Change an existing `source` raster picture (optional `mask`, `reference`), preserving `source` `aspect` and `minWidth` unless overridden | Generating from scratch without a `source` image (`image.picture`) |

## Brief and input rules

- Schemas live in `schema/image.picture.brief.json` and `schema/image.edit.brief.json` (`cgsi schema <kind>`).
- Every order states `zone`, `brief.alt` (by BCP 47 tag), `brief.rights` (`holder`, SPDX `license`, `territories`, `audience`), and `brief.people` (`[]` when nobody real appears; consent IDs otherwise).
- Describe observable facts: **subject first** in `picture` (pose, count, framing, placement), and in `look` give **single light direction**, **materials**, and **2-3 colours**. Avoid quality slogans (`"stunning"`, `"8k"`) or long negative lists.
- Omit `words` when no text should appear in the picture; pass short exact signage in `words` with order `language` when lettering is needed.
- Inputs by role: `reference` (both kinds); `source` (required once for `image.edit`, rejected by `image.picture`); `mask` (at most once on `image.edit`).
- `marks` (`id`, `what`, `at` = `[x, y]` or `[x, y, width, height]` in `0..=1000`) record named things for inspection and downstream composition.
- Use `entries` (`brand`, `image`, `look`, `face`, `tone`) for `cds` style rules; omit `entries` to fall back to `cgsi-neutral`.
- Set `rough: true` and `candidates` (`pick: "person"`) to explore compositions cheaply, inspect with `cgsi offer`, and choose with `cgsi pick`.

## Examples (`brief` payloads)

### `image.picture`

```json
{
  "title": "Heron at first light",
  "picture": "A grey heron standing on one leg in shallow water, seen from water level in three-quarter profile on the right third with misty water on the left.",
  "look": "Cold dawn light from the left, thin mist over dark reeds, muted slate and blue-grey.",
  "aspect": "4:5",
  "minWidth": 1080,
  "marks": [{ "id": "heron", "what": "Grey heron standing in shallow water", "at": [620, 240, 260, 580] }],
  "alt": { "en": "A grey heron standing in misty shallow water at dawn" },
  "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" },
  "people": []
}
```

### `image.edit`

```json
{
  "title": "Heron bench in light snow",
  "change": "Dust the wooden bench and reed bank with a thin layer of fresh snow while keeping the heron unchanged.",
  "keep": "Keep the heron's pose, silhouette, and water reflection intact.",
  "look": "Same cold overcast morning light from the left.",
  "alt": { "en": "The heron scene with light snow on the bench and reeds" },
  "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" },
  "people": []
}
```
