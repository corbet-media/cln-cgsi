//! Resolved `cds` descriptions (`brand`, `image`, `look`, `face`, `tone`) and `"cgsi-neutral"`
//! fallback.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use cgs::Result;
use cgs::descriptions::{EntryExample, EntryView, MadeNotFollowed, Uses};
use serde_json::Value;

use crate::brief::is_aspect;
use crate::generator::USES_TOML;

/// Built-in neutral description name when no `cds` entries are supplied.
pub const NEUTRAL_NAME: &str = "cgsi-neutral";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LightKey {
    High,
    Mid,
    Low,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Saturation {
    None,
    Low,
    Normal,
    High,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Contrast {
    Low,
    Normal,
    High,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextPolicy {
    None,
    Diegetic,
    Integrated,
}

/// One resolved example annotation carried into the prompt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExampleHint {
    pub category: String,
    pub id: String,
    pub shows: Vec<String>,
    pub like: bool,
    pub note: String,
}

/// Resolved `cds` parameters for prompt compilation, `want` construction, and code checks.
#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedStyle {
    pub description_name: String,
    pub used_fields: BTreeMap<String, Vec<String>>,
    pub not_followed: Vec<MadeNotFollowed>,
    pub light_key: Option<LightKey>,
    pub saturation: Option<Saturation>,
    pub contrast: Option<Contrast>,
    pub aspect: Option<String>,
    pub transparent_from_style: bool,
    pub text_in_image: Option<TextPolicy>,
    pub background: Option<String>,
    pub tone: Option<cgs_tone::Tone>,
    pub prompt_lines: Vec<String>,
    pub exclusions: Vec<String>,
    pub prose_words: Vec<String>,
    pub examples: Vec<ExampleHint>,
}

const BRAND_PROMPT_FIELDS: &[(&str, &str)] = &[
    ("character", "Brand character"),
    ("signature", "Brand signature"),
    ("polarity", "Brand polarity"),
    ("ground", "Brand ground colour"),
    ("ink", "Brand ink colour"),
    ("accent", "Brand accent colour"),
    ("palette", "Brand palette"),
    ("accent-discipline", "Brand accent discipline"),
];

const IMAGE_PROMPT_FIELDS: &[(&str, &str)] = &[
    ("character", "Character"),
    ("signature", "Signature"),
    ("medium", "Medium"),
    ("shading", "Shading"),
    ("linework", "Linework"),
    ("stylisation", "Stylisation"),
    ("shape-language", "Shape language"),
    ("texture", "Surface texture"),
    ("light-quality", "Light quality"),
    ("light-key", "Light key"),
    ("light-direction", "Light direction"),
    ("light-source", "Light source"),
    ("colour-harmony", "Colour harmony"),
    ("palette", "Palette"),
    ("colour-temperature", "Colour temperature"),
    ("saturation", "Saturation"),
    ("contrast", "Contrast"),
    ("aspect", "Aspect"),
    ("projection", "Projection"),
    ("shot-size", "Shot size"),
    ("camera-angle", "Camera angle"),
    ("focal-length", "Focal length"),
    ("depth-of-field", "Depth of field"),
    ("focus", "Focus"),
    ("composition", "Composition"),
    ("negative-space", "Negative space"),
    ("background", "Background"),
    ("text-in-image", "Text policy"),
];

/// The labels above that say how the picture is framed and lit, as their prompt lines start. A
/// picture model is to read them before the scene, so `prompt::compile` moves these lines to the
/// start. They must match the labels of `IMAGE_PROMPT_FIELDS`.
pub(crate) const FRAMING_AND_LIGHT: &[&str] = &[
    "Light quality:",
    "Light key:",
    "Light direction:",
    "Light source:",
    "Projection:",
    "Shot size:",
    "Camera angle:",
    "Focal length:",
    "Depth of field:",
    "Focus:",
    "Composition:",
    "Negative space:",
];

const LOOK_PROMPT_FIELDS: &[(&str, &str)] = &[
    ("character", "Look character"),
    ("signature", "Look signature"),
    ("polarity", "Look polarity"),
    ("ground", "Ground colour"),
    ("surface", "Surface colour"),
    ("ink", "Ink colour"),
    ("accent", "Accent colour"),
    ("palette", "Look palette"),
    ("pattern", "Surface pattern"),
    ("elevation", "Surface depth"),
];

const FACE_PROMPT_FIELDS: &[(&str, &str)] = &[
    ("character", "Face character"),
    ("signature", "Face signature"),
    ("age", "Age"),
    ("presentation", "Presentation"),
    ("skin-tone", "Skin tone"),
    ("skin-undertone", "Skin undertone"),
    ("face-shape", "Face shape"),
    ("proportions", "Facial proportions"),
    ("build", "Build"),
    ("eye-colour", "Eye colour"),
    ("hairline", "Hairline"),
    ("hair-colour", "Hair colour"),
    ("hair-texture", "Hair texture"),
    ("hair-style", "Hair style"),
    ("eye-shape", "Eye shape"),
    ("eyebrows", "Eyebrows"),
    ("nose", "Nose"),
    ("lips", "Lips"),
    ("cheekbones", "Cheekbones"),
    ("jawline", "Jawline"),
    ("chin", "Chin"),
    ("facial-hair", "Facial hair"),
    ("skin-texture", "Skin texture"),
    ("facial-lines", "Facial lines"),
    ("distinguishing-marks", "Distinguishing marks"),
    ("cosmetics", "Cosmetics"),
    ("expression", "Expression"),
    ("eyelids", "Eyelids"),
    ("mouth-state", "Mouth"),
    ("gaze", "Gaze"),
    ("head-yaw", "Head angle"),
    ("eyewear", "Eyewear"),
    ("headwear", "Headwear"),
    ("attire", "Attire"),
];

fn followed_tone_fields() -> &'static BTreeSet<String> {
    static CACHE: OnceLock<BTreeSet<String>> = OnceLock::new();
    CACHE.get_or_init(|| {
        Uses::from_toml(USES_TOML)
            .ok()
            .and_then(|u| u.category.get("tone").cloned())
            .map(|m| m.into_keys().collect())
            .unwrap_or_default()
    })
}

fn format_value(val: &Value, unit: Option<&str>) -> Option<String> {
    match val {
        Value::Null => None,
        Value::Bool(b) => Some(b.to_string()),
        Value::Number(n) => Some(match unit {
            Some(u) if !u.trim().is_empty() => format!("{n} {u}"),
            _ => n.to_string(),
        }),
        // Every line made from a value ends in a full stop of its own, so the value's is cut.
        Value::String(s) => {
            let t = s.trim().trim_end_matches('.').trim_end();
            (!t.is_empty()).then(|| match unit {
                Some(u) if !u.trim().is_empty() => format!("{t} {u}"),
                _ => t.to_owned(),
            })
        }
        Value::Array(items) => {
            let parts: Vec<String> = items
                .iter()
                .filter_map(|item| format_value(item, None))
                .collect();
            (!parts.is_empty()).then(|| parts.join(", "))
        }
        Value::Object(_) => Some(val.to_string()),
    }
}

fn example_cue(ex: &cgs::door::ExampleOverride) -> String {
    let note = ex.note.trim();
    if note.is_empty() {
        format!("see example {}", ex.id)
    } else {
        format!("follow example {} ({note})", ex.id)
    }
}

/// Resolves a field's display text. Per `cds` "Example over field", a positive example override
/// wins over `field.value` (`Some((None, cue))`), keeping concrete code checks unproven.
fn resolve_entry_field<'a>(
    entry: &'a EntryView,
    field_id: &str,
) -> Option<(Option<&'a Value>, String)> {
    let field = entry.field(field_id)?;
    if let Some(ex) = field.example.as_ref() {
        return Some((None, example_cue(ex)));
    }
    if let Some(val) = field.value.as_ref()
        && let Some(text) = format_value(val, field.unit.as_deref())
    {
        return Some((Some(val), text));
    }
    None
}

/// Returns a field's concrete value only when no per-field `example` overrides it.
fn effective_value<'a>(entry: &'a EntryView, field_id: &str) -> Option<&'a Value> {
    let field = entry.field(field_id)?;
    if field.example.is_some() {
        return None;
    }
    field.value.as_ref()
}

fn push_used(used: &mut BTreeMap<String, Vec<String>>, cat: &str, field: &str) {
    let list = used.entry(cat.to_owned()).or_default();
    if !list.iter().any(|f| f == field) {
        list.push(field.to_owned());
    }
}

fn push_not_followed(
    out: &mut Vec<MadeNotFollowed>,
    cat: &str,
    field: &str,
    value: &Value,
    reason: &str,
) {
    if !out
        .iter()
        .any(|existing| existing.category == cat && existing.field == field)
    {
        out.push(MadeNotFollowed {
            category: cat.to_owned(),
            field: field.to_owned(),
            value: value.clone(),
            reason: reason.to_owned(),
        });
    }
}

fn push_suppressed(
    suppressed: &[MadeNotFollowed],
    out: &mut Vec<MadeNotFollowed>,
    cat: &str,
    field: &str,
) -> bool {
    if let Some(item) = suppressed
        .iter()
        .find(|n| n.category == cat && n.field == field)
    {
        push_not_followed(out, &item.category, &item.field, &item.value, &item.reason);
        true
    } else {
        false
    }
}

fn push_words_and_examples(
    cat: &str,
    entry: &EntryView,
    prose_words: &mut Vec<String>,
    examples: &mut Vec<ExampleHint>,
) {
    for w in &entry.words {
        let t = w.text.trim();
        if !t.is_empty() {
            prose_words.push(format!("{cat} note ({}): {t}", w.level));
        }
    }
    for EntryExample {
        id,
        shows,
        like,
        note,
        ..
    } in &entry.examples
    {
        let t = note.trim();
        if !t.is_empty() || !shows.is_empty() {
            examples.push(ExampleHint {
                category: cat.to_owned(),
                id: id.clone(),
                shows: shows.clone(),
                like: *like,
                note: t.to_owned(),
            });
        }
    }
}

fn find_ref<'a>(entry: &'a EntryView, category: &str) -> Option<&'a EntryView> {
    let prefix = format!("{category}/");
    entry
        .references
        .values()
        .find(|r| r.category == category)
        .or_else(|| {
            entry
                .references
                .iter()
                .find(|(k, _)| k.starts_with(&prefix))
                .map(|(_, v)| v)
        })
}

fn parse_light_key(val: &Value) -> std::result::Result<LightKey, String> {
    match val.as_str() {
        Some("high-key") => Ok(LightKey::High),
        Some("mid-key") => Ok(LightKey::Mid),
        Some("low-key") => Ok(LightKey::Low),
        _ => Err("unknown light-key; expected high-key, mid-key, or low-key".to_owned()),
    }
}

fn parse_saturation(val: &Value) -> std::result::Result<Saturation, String> {
    match val.as_str() {
        Some("none") => Ok(Saturation::None),
        Some("low") => Ok(Saturation::Low),
        Some("normal") => Ok(Saturation::Normal),
        Some("high") => Ok(Saturation::High),
        _ => Err("unknown saturation; expected none, low, normal, or high".to_owned()),
    }
}

fn parse_contrast(val: &Value) -> std::result::Result<Contrast, String> {
    match val.as_str() {
        Some("low") => Ok(Contrast::Low),
        Some("normal") => Ok(Contrast::Normal),
        Some("high") => Ok(Contrast::High),
        _ => Err("unknown contrast; expected low, normal, or high".to_owned()),
    }
}

fn parse_text_policy(val: &Value) -> Option<TextPolicy> {
    match val.as_str() {
        Some("none") => Some(TextPolicy::None),
        Some("diegetic") => Some(TextPolicy::Diegetic),
        Some("integrated") => Some(TextPolicy::Integrated),
        _ => None,
    }
}

impl ResolvedStyle {
    /// Convenience entry point with no prompting-sheet suppressions.
    pub fn from_entries(
        entries: &BTreeMap<String, EntryView>,
        brief_aspect: Option<&str>,
        brief_transparent: Option<bool>,
        brief_words_present: bool,
        order_language: Option<&str>,
    ) -> Result<Self> {
        Self::from_entries_with_unsupported(
            entries,
            brief_aspect,
            brief_transparent,
            brief_words_present,
            order_language,
            &[],
        )
    }

    /// Resolves `brand`, `image`, `look`, `face`, and `tone` entries from `Make::entries` together
    /// with order-level overrides and prompting-sheet suppressions (`suppressed`), so suppressed
    /// fields never leak into `prompt_lines`, `exclusions`, `tone`, or code-check parameters.
    pub fn from_entries_with_unsupported(
        entries: &BTreeMap<String, EntryView>,
        brief_aspect: Option<&str>,
        brief_transparent: Option<bool>,
        brief_words_present: bool,
        order_language: Option<&str>,
        suppressed: &[MadeNotFollowed],
    ) -> Result<Self> {
        let mut names = Vec::new();
        let mut used_fields = BTreeMap::new();
        let mut not_followed = Vec::new();
        let mut prompt_lines = Vec::new();
        let mut exclusions = Vec::new();
        let mut prose_words = Vec::new();
        let mut examples = Vec::new();

        let mut light_key = None;
        let mut saturation = None;
        let mut contrast = None;
        let mut aspect = None;
        let mut transparent_from_style = false;
        let mut text_in_image = None;
        let mut background = None;
        let mut tone = None;

        let direct_brand = entries.get("brand");
        let image_entry = entries.get("image");
        let direct_look = entries.get("look");
        let face_entry = entries.get("face");

        // Determine achromatic mode first unless `image.saturation` is suppressed or overridden
        // by an example.
        let is_achromatic = if suppressed
            .iter()
            .any(|n| n.category == "image" && n.field == "saturation")
        {
            false
        } else if let Some(img) = image_entry
            && let Some(val) = effective_value(img, "saturation")
        {
            match parse_saturation(val) {
                Ok(sat) => {
                    saturation = Some(sat);
                    sat == Saturation::None
                }
                Err(_) => false,
            }
        } else {
            false
        };

        // Explicit `entries.brand` wins if present; record it first and check `look.brand` below.
        if let Some(brand) = direct_brand {
            names.push(format!("brand:{}", brand.resolved));
            apply_brand(
                brand,
                true,
                is_achromatic,
                suppressed,
                &mut used_fields,
                &mut not_followed,
                &mut prompt_lines,
                &mut exclusions,
                &mut prose_words,
                &mut examples,
            );
        }

        if let Some(img) = image_entry {
            names.push(format!("image:{}", img.resolved));
            if let Some(look_field) = img.field("look")
                && !push_suppressed(suppressed, &mut not_followed, "image", "look")
            {
                if let Some(ex) = look_field.example.as_ref() {
                    let cue = example_cue(ex);
                    if let Some(explicit) = direct_look {
                        let val = look_field.value.clone().unwrap_or(Value::Null);
                        push_not_followed(
                            &mut not_followed,
                            "image",
                            "look",
                            &val,
                            "order entries.look overrides referenced look entry",
                        );
                        let _ = explicit;
                    } else {
                        push_used(&mut used_fields, "image", "look");
                        prompt_lines.push(format!("Look: {cue}."));
                    }
                } else if let Some(look_val) = look_field.value.as_ref() {
                    let ref_look = find_ref(img, "look");
                    if let Some(explicit) = direct_look {
                        if ref_look.is_some_and(|r| r.resolved == explicit.resolved) {
                            push_used(&mut used_fields, "image", "look");
                        } else {
                            push_not_followed(
                                &mut not_followed,
                                "image",
                                "look",
                                look_val,
                                "order entries.look overrides referenced look entry",
                            );
                        }
                    } else if let Some(look_ref) = ref_look {
                        push_used(&mut used_fields, "image", "look");
                        apply_look(
                            look_ref,
                            false,
                            is_achromatic,
                            direct_brand,
                            suppressed,
                            &mut used_fields,
                            &mut not_followed,
                            &mut prompt_lines,
                            &mut exclusions,
                            &mut prose_words,
                            &mut examples,
                        );
                    } else {
                        push_not_followed(
                            &mut not_followed,
                            "image",
                            "look",
                            look_val,
                            "referenced look entry is missing from bundle",
                        );
                    }
                }
            }

            if img.field("never").is_some()
                && !push_suppressed(suppressed, &mut not_followed, "image", "never")
                && let Some((_, text)) = resolve_entry_field(img, "never")
            {
                push_used(&mut used_fields, "image", "never");
                exclusions.push(text);
            }

            for &(field_id, label) in IMAGE_PROMPT_FIELDS {
                if img.field(field_id).is_some()
                    && push_suppressed(suppressed, &mut not_followed, "image", field_id)
                {
                    continue;
                }
                let Some((val_opt, text)) = resolve_entry_field(img, field_id) else {
                    continue;
                };
                if let Some(val) = val_opt {
                    if is_achromatic
                        && matches!(
                            field_id,
                            "colour-harmony" | "palette" | "colour-temperature"
                        )
                    {
                        push_not_followed(
                            &mut not_followed,
                            "image",
                            field_id,
                            val,
                            "achromatic (saturation = none) ignores chromatic colour fields",
                        );
                        continue;
                    }
                    match field_id {
                        "light-key" => match parse_light_key(val) {
                            Ok(k) => light_key = Some(k),
                            Err(why) => {
                                push_not_followed(&mut not_followed, "image", field_id, val, &why);
                                continue;
                            }
                        },
                        "saturation" => {
                            if let Err(why) = parse_saturation(val) {
                                push_not_followed(&mut not_followed, "image", field_id, val, &why);
                                continue;
                            }
                        }
                        "contrast" => match parse_contrast(val) {
                            Ok(c) => contrast = Some(c),
                            Err(why) => {
                                push_not_followed(&mut not_followed, "image", field_id, val, &why);
                                continue;
                            }
                        },
                        "aspect" => {
                            let Some(entry_aspect) = val.as_str() else {
                                push_not_followed(
                                    &mut not_followed,
                                    "image",
                                    "aspect",
                                    val,
                                    "expected integer ratio W:H string",
                                );
                                continue;
                            };
                            if !is_aspect(entry_aspect) {
                                push_not_followed(
                                    &mut not_followed,
                                    "image",
                                    "aspect",
                                    val,
                                    "expected integer ratio W:H (for example \"4:5\")",
                                );
                                continue;
                            }
                            if let Some(order_aspect) = brief_aspect
                                && order_aspect != entry_aspect
                            {
                                push_not_followed(
                                    &mut not_followed,
                                    "image",
                                    "aspect",
                                    val,
                                    "order brief.aspect overrides entry aspect",
                                );
                                continue;
                            }
                            aspect = Some(entry_aspect.to_owned());
                        }
                        "background" => {
                            if let Some(bg) = val.as_str() {
                                if bg == "transparent" && brief_transparent == Some(false) {
                                    push_not_followed(
                                        &mut not_followed,
                                        "image",
                                        "background",
                                        val,
                                        "order brief.transparent = false overrides entry background = transparent",
                                    );
                                    continue;
                                }
                                if brief_transparent == Some(true) && bg != "transparent" {
                                    push_not_followed(
                                        &mut not_followed,
                                        "image",
                                        "background",
                                        val,
                                        "order brief.transparent = true overrides entry background",
                                    );
                                    continue;
                                }
                                background = Some(bg.to_owned());
                                if bg == "transparent" {
                                    transparent_from_style = true;
                                }
                            }
                        }
                        "text-in-image" => {
                            if let Some(policy) = parse_text_policy(val) {
                                if policy == TextPolicy::None && brief_words_present {
                                    push_not_followed(
                                        &mut not_followed,
                                        "image",
                                        "text-in-image",
                                        val,
                                        "order brief.words requires text in the image",
                                    );
                                    continue;
                                }
                                text_in_image = Some(policy);
                            } else {
                                push_not_followed(
                                    &mut not_followed,
                                    "image",
                                    field_id,
                                    val,
                                    "unknown text-in-image policy; expected none, diegetic, or integrated",
                                );
                                continue;
                            }
                        }
                        _ => {}
                    }
                }
                push_used(&mut used_fields, "image", field_id);
                prompt_lines.push(format!("{label}: {text}."));
            }
            push_words_and_examples("image", img, &mut prose_words, &mut examples);
        }

        if let Some(look) = direct_look {
            names.push(format!("look:{}", look.resolved));
            apply_look(
                look,
                true,
                is_achromatic,
                direct_brand,
                suppressed,
                &mut used_fields,
                &mut not_followed,
                &mut prompt_lines,
                &mut exclusions,
                &mut prose_words,
                &mut examples,
            );
        }

        if let Some(face) = face_entry {
            names.push(format!("face:{}", face.resolved));
            let is_bald = !suppressed
                .iter()
                .any(|n| n.category == "face" && n.field == "hairline")
                && effective_value(face, "hairline")
                    .and_then(Value::as_str)
                    .is_some_and(|h| h == "bald");
            if face.field("never").is_some()
                && !push_suppressed(suppressed, &mut not_followed, "face", "never")
                && let Some((_, text)) = resolve_entry_field(face, "never")
            {
                push_used(&mut used_fields, "face", "never");
                exclusions.push(text);
            }
            for &(field_id, label) in FACE_PROMPT_FIELDS {
                if face.field(field_id).is_some()
                    && push_suppressed(suppressed, &mut not_followed, "face", field_id)
                {
                    continue;
                }
                let Some((val_opt, text)) = resolve_entry_field(face, field_id) else {
                    continue;
                };
                if is_bald
                    && matches!(field_id, "hair-colour" | "hair-texture" | "hair-style")
                    && let Some(val) = val_opt
                {
                    push_not_followed(&mut not_followed, "face", field_id, val, "hairline is bald");
                    continue;
                }
                push_used(&mut used_fields, "face", field_id);
                prompt_lines.push(format!("{label}: {text}."));
            }
            push_words_and_examples("face", face, &mut prose_words, &mut examples);
        }

        let has_lettering = brief_words_present
            || matches!(
                text_in_image,
                Some(TextPolicy::Diegetic | TextPolicy::Integrated)
            );
        if let Some(tone_entry) = entries.get("tone") {
            names.push(format!("tone:{}", tone_entry.resolved));
            let allowed_tone = followed_tone_fields();
            let mut active_fields = Vec::new();
            for f in &tone_entry.fields {
                if !allowed_tone.contains(f.id.as_str()) {
                    continue;
                }
                if push_suppressed(suppressed, &mut not_followed, "tone", &f.id) {
                    continue;
                }
                active_fields.push(f);
            }
            let inputs = active_fields.into_iter().map(|f| cgs_tone::FieldInput {
                id: &f.id,
                value: f.value.as_ref(),
                example: f.example.as_ref().map(|ex| cgs_tone::ExampleWordsRef {
                    id: &ex.id,
                    level: &ex.level,
                    note: &ex.note,
                }),
            });
            let mut read = cgs_tone::Tone::read(inputs);
            for nf in read.not_followed {
                push_not_followed(&mut not_followed, "tone", &nf.field, &nf.value, &nf.reason);
            }
            if !has_lettering {
                for field_id in read.used_fields {
                    let val = tone_entry
                        .field(&field_id)
                        .and_then(|f| f.value.clone())
                        .unwrap_or(Value::Null);
                    push_not_followed(
                        &mut not_followed,
                        "tone",
                        &field_id,
                        &val,
                        "no lettering ordered in picture (brief.words absent and text-in-image != diegetic/integrated)",
                    );
                }
            } else {
                if let Some(ord_lang) = order_language
                    && read.used_fields.iter().any(|f| f == "language-tag")
                    && let Some(setting) = read.tone.language_tag.as_ref()
                {
                    let same = matches!(
                        setting,
                        cgs_tone::ToneSetting::Value(tag) if tag.as_str() == ord_lang
                    );
                    if !same {
                        let val = tone_entry
                            .value("language-tag")
                            .cloned()
                            .unwrap_or(Value::Null);
                        push_not_followed(
                            &mut not_followed,
                            "tone",
                            "language-tag",
                            &val,
                            "order.language overrides tone.language-tag",
                        );
                        read.used_fields.retain(|f| f != "language-tag");
                        read.tone.language_tag = None;
                    }
                }
                if !read.used_fields.is_empty() {
                    used_fields.insert("tone".to_owned(), read.used_fields);
                }
                push_words_and_examples("tone", tone_entry, &mut prose_words, &mut examples);
                tone = Some(read.tone);
            }
        }

        let description_name = if names.is_empty() {
            NEUTRAL_NAME.to_owned()
        } else {
            names.join(", ")
        };

        Ok(ResolvedStyle {
            description_name,
            used_fields,
            not_followed,
            light_key,
            saturation,
            contrast,
            aspect,
            transparent_from_style,
            text_in_image,
            background,
            tone,
            prompt_lines,
            exclusions,
            prose_words,
            examples,
        })
    }
}

#[allow(clippy::too_many_arguments)]
fn apply_brand(
    brand: &EntryView,
    record_usage: bool,
    is_achromatic: bool,
    suppressed: &[MadeNotFollowed],
    used_fields: &mut BTreeMap<String, Vec<String>>,
    not_followed: &mut Vec<MadeNotFollowed>,
    prompt_lines: &mut Vec<String>,
    exclusions: &mut Vec<String>,
    prose_words: &mut Vec<String>,
    examples: &mut Vec<ExampleHint>,
) {
    if brand.field("never").is_some()
        && !(record_usage && push_suppressed(suppressed, not_followed, "brand", "never"))
        && !(!record_usage
            && suppressed
                .iter()
                .any(|n| n.category == "brand" && n.field == "never"))
        && let Some((_, text)) = resolve_entry_field(brand, "never")
    {
        if record_usage {
            push_used(used_fields, "brand", "never");
        }
        exclusions.push(text);
    }
    for &(field_id, label) in BRAND_PROMPT_FIELDS {
        if brand.field(field_id).is_some() {
            if record_usage {
                if push_suppressed(suppressed, not_followed, "brand", field_id) {
                    continue;
                }
            } else if suppressed
                .iter()
                .any(|n| n.category == "brand" && n.field == field_id)
            {
                continue;
            }
        }
        let Some((val_opt, text)) = resolve_entry_field(brand, field_id) else {
            continue;
        };
        if is_achromatic
            && matches!(field_id, "accent" | "palette")
            && let Some(val) = val_opt
        {
            if record_usage {
                push_not_followed(
                    not_followed,
                    "brand",
                    field_id,
                    val,
                    "achromatic (saturation = none) ignores chromatic brand colour fields",
                );
            }
            continue;
        }
        if record_usage {
            push_used(used_fields, "brand", field_id);
        }
        prompt_lines.push(format!("{label}: {text}."));
    }
    push_words_and_examples("brand", brand, prose_words, examples);
}

#[allow(clippy::too_many_arguments)]
fn apply_look(
    look: &EntryView,
    record_usage: bool,
    is_achromatic: bool,
    direct_brand: Option<&EntryView>,
    suppressed: &[MadeNotFollowed],
    used_fields: &mut BTreeMap<String, Vec<String>>,
    not_followed: &mut Vec<MadeNotFollowed>,
    prompt_lines: &mut Vec<String>,
    exclusions: &mut Vec<String>,
    prose_words: &mut Vec<String>,
    examples: &mut Vec<ExampleHint>,
) {
    if let Some(brand_field) = look.field("brand") {
        let suppressed_brand = if record_usage {
            push_suppressed(suppressed, not_followed, "look", "brand")
        } else {
            suppressed
                .iter()
                .any(|n| n.category == "look" && n.field == "brand")
        };
        if !suppressed_brand {
            if let Some(ex) = brand_field.example.as_ref() {
                let cue = example_cue(ex);
                if direct_brand.is_some() {
                    if record_usage {
                        let val = brand_field.value.clone().unwrap_or(Value::Null);
                        push_not_followed(
                            not_followed,
                            "look",
                            "brand",
                            &val,
                            "order entries.brand overrides referenced brand entry",
                        );
                    }
                } else {
                    if record_usage {
                        push_used(used_fields, "look", "brand");
                    }
                    prompt_lines.push(format!("Brand: {cue}."));
                }
            } else if let Some(brand_val) = brand_field.value.as_ref() {
                let ref_brand = find_ref(look, "brand");
                if let Some(explicit) = direct_brand {
                    if ref_brand.is_some_and(|r| r.resolved == explicit.resolved) {
                        if record_usage {
                            push_used(used_fields, "look", "brand");
                        }
                    } else if record_usage {
                        push_not_followed(
                            not_followed,
                            "look",
                            "brand",
                            brand_val,
                            "order entries.brand overrides referenced brand entry",
                        );
                    }
                } else if let Some(brand_ref) = ref_brand {
                    if record_usage {
                        push_used(used_fields, "look", "brand");
                    }
                    apply_brand(
                        brand_ref,
                        false,
                        is_achromatic,
                        suppressed,
                        used_fields,
                        not_followed,
                        prompt_lines,
                        exclusions,
                        prose_words,
                        examples,
                    );
                } else if record_usage {
                    push_not_followed(
                        not_followed,
                        "look",
                        "brand",
                        brand_val,
                        "referenced brand entry is missing from bundle",
                    );
                }
            }
        }
    }

    if look.field("never").is_some()
        && !(record_usage && push_suppressed(suppressed, not_followed, "look", "never"))
        && !(!record_usage
            && suppressed
                .iter()
                .any(|n| n.category == "look" && n.field == "never"))
        && let Some((_, text)) = resolve_entry_field(look, "never")
    {
        if record_usage {
            push_used(used_fields, "look", "never");
        }
        exclusions.push(text);
    }
    for &(field_id, label) in LOOK_PROMPT_FIELDS {
        if look.field(field_id).is_some() {
            if record_usage {
                if push_suppressed(suppressed, not_followed, "look", field_id) {
                    continue;
                }
            } else if suppressed
                .iter()
                .any(|n| n.category == "look" && n.field == field_id)
            {
                continue;
            }
        }
        let Some((val_opt, text)) = resolve_entry_field(look, field_id) else {
            continue;
        };
        if is_achromatic
            && matches!(field_id, "accent" | "palette")
            && let Some(val) = val_opt
        {
            if record_usage {
                push_not_followed(
                    not_followed,
                    "look",
                    field_id,
                    val,
                    "achromatic (saturation = none) ignores chromatic colour fields",
                );
            }
            continue;
        }
        if record_usage {
            push_used(used_fields, "look", field_id);
        }
        prompt_lines.push(format!("{label}: {text}."));
    }
    push_words_and_examples("look", look, prose_words, examples);
}
