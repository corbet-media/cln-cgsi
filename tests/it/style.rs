//! Full-description `cds` tests (`brand`, `image`, `look`, `face`): every followed field
//! changes prompt/parameters, unfollowed fields are reported by the root, examples and `example`
//! overrides travel cleanly, and non-raster (`image/svg+xml`) blobs/examples are filtered out.

use std::collections::BTreeMap;
use std::path::PathBuf;

use cgs::cal::convention::agent::{Context, IdempotencyKey};
use cgs::cal::convention::envelope::{Actor, Cause};
use cgs::cal::convention::external::External;
use cgs::descriptions::{EntryExample, EntryView, Uses};
use cgs::door::{Bundle, FileDoor};
use cgs::kit::{Env, Generator, InputBlob};
use cgs::models::{Execution, ModelAnswer, ModelFile, ModelRequest, Models};
use cgs::noun::{Descriptor, Digest, Order, OrderId};
use cgs::sink::MemorySink;
use cgs::store::{FsStore, OrderState, Store, VersionQuery};
use cgsi::brief::{KIND_EDIT, KIND_PICTURE};
use cgsi::generator::Images;
use cgsi::inputs::model_inputs;
use cgsi::style::{NEUTRAL_NAME, ResolvedStyle};
use serde_json::{Map, Value, json};

use crate::common::{draw, good, png, wish};

fn field(id: &str, value: Value, level: &str) -> Value {
    json!({ "id": id, "value": value, "level": level, "about": id })
}

fn brand_entry() -> Value {
    let lv = "house";
    let fields = vec![
        field("character", json!(["sober", "precise"]), lv),
        field(
            "signature",
            json!("One cobalt spark against damp slate."),
            lv,
        ),
        field("never", json!(["glossy-chrome", "neon-pink"]), lv),
        field("accent", json!("#0284c7"), lv),
        field("ground", json!("#f1f5f9"), lv),
        field("ink", json!("#0f172a"), lv),
        field("palette", json!(["#334155", "#94a3b8"]), lv),
        field("accent-discipline", json!("single"), lv),
        field("polarity", json!("light"), lv),
        field("display-name", json!("House Press"), lv),
    ];
    json!({
        "piece": "cdsb",
        "commit": "1111111111111111111111111111111111111111",
        "digest": "sha256:9999999999999999999999999999999999999999999999999999999999999999",
        "asked": lv,
        "resolved": lv,
        "about": "House visual brand",
        "state": "agreed",
        "fields": fields,
        "words": [{ "level": lv, "path": "words.md", "text": "Keep chrome muted." }],
        "examples": [{
            "level": lv,
            "id": "brand-ref",
            "shows": ["accent"],
            "like": true,
            "note": "Hold cobalt accent to one focal edge.",
            "files": []
        }]
    })
}

fn image_entry() -> Value {
    let lv = "editorial";
    let fields = vec![
        field("character", json!(["quiet", "tactile"]), lv),
        field(
            "signature",
            json!("Soft window light with fine shadow grain."),
            lv,
        ),
        field("never", json!(["lens-flare", "neon"]), lv),
        field("medium", json!("photograph"), lv),
        field("shading", json!("photoreal"), lv),
        field("linework", json!("none"), lv),
        field("stylisation", json!("photorealistic"), lv),
        field("shape-language", json!("organic"), lv),
        field("texture", json!(["film-grain", "matte"]), lv),
        field("light-quality", json!("soft"), lv),
        field("light-key", json!("mid-key"), lv),
        field("light-direction", json!(["side"]), lv),
        field("light-source", json!(["window"]), lv),
        json!({ "id": "look", "value": "slate", "category": "look", "level": lv, "about": "look" }),
        field("colour-harmony", json!("analogous"), lv),
        field("palette", json!(["#334155", "#cbd5e1"]), lv),
        field("colour-temperature", json!("cool"), lv),
        field("saturation", json!("low"), lv),
        field("contrast", json!("normal"), lv),
        field("aspect", json!("4:5"), lv),
        field("projection", json!("perspective"), lv),
        field("shot-size", json!("medium-close"), lv),
        field("camera-angle", json!(["eye-level"]), lv),
        json!({ "id": "focal-length", "value": 50, "unit": "mm (35mm equivalent)", "level": lv, "about": "focal-length" }),
        field("depth-of-field", json!("shallow"), lv),
        field("focus", json!("crisp"), lv),
        field("composition", json!(["rule-of-thirds"]), lv),
        field("negative-space", json!("balanced"), lv),
        field("background", json!("environmental"), lv),
        field("text-in-image", json!("none"), lv),
    ];
    json!({
        "piece": "cdsi",
        "commit": "2222222222222222222222222222222222222222",
        "digest": "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        "asked": lv,
        "resolved": lv,
        "about": "Quiet editorial style",
        "state": "agreed",
        "fields": fields,
        "words": [{ "level": lv, "path": "words.md", "text": "Show wear on tools." }],
        "examples": [{
            "level": lv,
            "id": "grain-ref",
            "shows": ["texture"],
            "like": true,
            "note": "Copy shadow grain.",
            "files": []
        }],
        "references": {
            "look/slate": {
                "piece": "cdsl",
                "commit": "3333333333333333333333333333333333333333",
                "digest": "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
                "asked": "slate",
                "resolved": "slate",
                "about": "Slate look",
                "state": "agreed",
                "fields": [
                    field("ground", json!("#f8fafc"), "slate"),
                    field("accent", json!("#0369a1"), "slate"),
                ],
                "words": [],
                "examples": []
            }
        }
    })
}

fn look_entry() -> Value {
    let lv = "slate";
    let fields = vec![
        json!({ "id": "brand", "value": "house", "category": "brand", "level": lv, "about": "brand" }),
        field("character", json!(["crisp", "restrained"]), lv),
        field(
            "signature",
            json!("Clean slate ground with one blue accent."),
            lv,
        ),
        field("never", json!(["drop shadows"]), lv),
        field("polarity", json!("light"), lv),
        field("ground", json!("#f8fafc"), lv),
        field("surface", json!("#ffffff"), lv),
        field("ink", json!("#0f172a"), lv),
        field("accent", json!("#0369a1"), lv),
        field("palette", json!(["#0284c7", "#475569"]), lv),
        field("pattern", json!("none"), lv),
        field("elevation", json!("flat"), lv),
        field("type-base", json!(16), lv),
        field("radius", json!(4), lv),
    ];
    json!({
        "piece": "cdsl",
        "commit": "3333333333333333333333333333333333333333",
        "digest": "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
        "asked": lv,
        "resolved": lv,
        "about": "Slate look",
        "state": "agreed",
        "fields": fields,
        "words": [{ "level": lv, "path": "words.md", "text": "Keep whites unclipped." }],
        "examples": [{
            "level": lv,
            "id": "slate-swatch",
            "shows": ["ground"],
            "like": true,
            "note": "Keep ground matte off-white.",
            "files": []
        }],
        "references": {
            "brand/house": {
                "piece": "cdsb",
                "commit": "1111111111111111111111111111111111111111",
                "digest": "sha256:9999999999999999999999999999999999999999999999999999999999999999",
                "asked": "house",
                "resolved": "house",
                "about": "House visual brand",
                "state": "agreed",
                "fields": [field("character", json!(["sober"]), "house")],
                "words": [],
                "examples": []
            }
        }
    })
}

fn face_entry() -> Value {
    let lv = "ada";
    let fields = vec![
        field("character", json!(["calm", "attentive"]), lv),
        field(
            "signature",
            json!("Wide-set green eyes and small mole under left cheekbone."),
            lv,
        ),
        field("never", json!(["theatrical-grin"]), lv),
        json!({ "id": "age", "value": 36, "unit": "years", "level": lv, "about": "age" }),
        field("presentation", json!("feminine"), lv),
        field("skin-tone", json!("light-medium"), lv),
        field("skin-undertone", json!("warm"), lv),
        field("face-shape", json!("oval"), lv),
        field("proportions", json!(["wide-set-eyes"]), lv),
        field("build", json!("average"), lv),
        field("eye-colour", json!("green"), lv),
        field("hairline", json!("rounded"), lv),
        field("hair-colour", json!("dark-brown"), lv),
        field("hair-texture", json!("wavy"), lv),
        field("hair-style", json!("shoulder-length bob"), lv),
        field("eye-shape", json!(["almond"]), lv),
        field("eyebrows", json!("medium soft arch"), lv),
        field("nose", json!(["straight"]), lv),
        field("lips", json!(["medium"]), lv),
        field("cheekbones", json!(["high"]), lv),
        field("jawline", json!(["defined"]), lv),
        field("chin", json!(["rounded"]), lv),
        field("facial-hair", json!(["none"]), lv),
        field("skin-texture", json!(["natural-pores"]), lv),
        field("facial-lines", json!(["crows-feet"]), lv),
        field(
            "distinguishing-marks",
            json!(["mole under left cheekbone"]),
            lv,
        ),
        field("cosmetics", json!("bare natural skin"), lv),
        field("expression", json!("relaxed"), lv),
        field("eyelids", json!("open"), lv),
        field("mouth-state", json!("closed"), lv),
        field("gaze", json!("camera"), lv),
        field("head-yaw", json!("slight-right"), lv),
        field("eyewear", json!("thin-frame"), lv),
        field("headwear", json!("none"), lv),
        field("attire", json!("charcoal knit sweater"), lv),
    ];
    json!({
        "piece": "cdsf",
        "commit": "4444444444444444444444444444444444444444",
        "digest": "sha256:cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc",
        "asked": lv,
        "resolved": lv,
        "about": "Patient explainer",
        "state": "agreed",
        "fields": fields,
        "words": [{ "level": lv, "path": "words.md", "text": "Silver strands near left temple." }],
        "examples": [{
            "level": lv,
            "id": "ada-turn",
            "shows": ["head-yaw"],
            "like": true,
            "note": "Gentle three-quarter turn.",
            "files": []
        }]
    })
}

fn full_bundle() -> Value {
    json!({
        "contract": 1,
        "query": { "kind": "image.picture" },
        "loading": { "piece": "cdsa", "commit": "1111111111111111111111111111111111111111" },
        "layers": [
            { "kind": "own", "source": "cdsb", "commit": "1111111111111111111111111111111111111111" },
            { "kind": "own", "source": "cdsi", "commit": "2222222222222222222222222222222222222222" },
            { "kind": "own", "source": "cdsl", "commit": "3333333333333333333333333333333333333333" },
            { "kind": "own", "source": "cdsf", "commit": "4444444444444444444444444444444444444444" }
        ],
        "pieces": [
            { "piece": "cdsb", "commit": "1111111111111111111111111111111111111111" },
            { "piece": "cdsi", "commit": "2222222222222222222222222222222222222222" },
            { "piece": "cdsl", "commit": "3333333333333333333333333333333333333333" },
            { "piece": "cdsf", "commit": "4444444444444444444444444444444444444444" }
        ],
        "entries": {
            "brand": brand_entry(),
            "image": image_entry(),
            "look": look_entry(),
            "face": face_entry()
        }
    })
}

fn to_view(cat: &str, e: &cgs::door::LoadedEntry) -> EntryView {
    EntryView {
        category: cat.to_owned(),
        piece: e.piece.clone(),
        commit: e.commit.clone(),
        digest: e.digest.clone(),
        asked: e.asked.clone(),
        resolved: e.resolved.clone(),
        about: e.about.clone(),
        state: e.state,
        fallbacks: e.fallbacks.clone(),
        fields: e.fields.clone(),
        parts: e.parts.clone(),
        words: e.words.clone(),
        examples: e
            .examples
            .iter()
            .map(|ex| EntryExample {
                level: ex.level.clone(),
                id: ex.id.clone(),
                shows: ex.shows.clone(),
                like: ex.like,
                note: ex.note.clone(),
                files: Vec::new(),
            })
            .collect(),
        references: e
            .references
            .iter()
            .map(|(k, r)| {
                let rcat = k.split('/').next().unwrap_or(k);
                (k.clone(), to_view(rcat, r))
            })
            .collect(),
    }
}

fn views_from(val: &Value, uses: &Uses) -> BTreeMap<String, EntryView> {
    let bundle = Bundle::from_value(val.clone()).unwrap();
    bundle
        .entries()
        .iter()
        .filter(|(cat, _)| uses.category.contains_key(*cat))
        .map(|(cat, e)| (cat.clone(), to_view(cat, e)))
        .collect()
}

#[test]
fn uses_toml_covers_brand_image_look_face_and_tone_fields() {
    let uses = Images.uses().unwrap().expect("uses.toml");
    assert_eq!(uses.category["brand"].len(), 9);
    assert_eq!(uses.category["image"].len(), 30);
    assert_eq!(uses.category["look"].len(), 12);
    assert_eq!(uses.category["face"].len(), 35);
    assert_eq!(uses.category["tone"].len(), 11);
    assert!(!uses.category["look"].contains_key("type-base"));
    assert!(!uses.category["look"].contains_key("radius"));
    assert!(!uses.category["brand"].contains_key("display-name"));
    assert!(!uses.category["tone"].contains_key("sentence-length"));
}

#[test]
fn neutral_style_has_expected_name_and_empty_used_fields() {
    let style = ResolvedStyle::from_entries(&BTreeMap::new(), None, None, false, None).unwrap();
    assert_eq!(style.description_name, NEUTRAL_NAME);
    assert!(style.used_fields.is_empty());
    assert!(style.not_followed.is_empty());
}

#[test]
fn every_followed_field_in_full_description_changes_prompt_or_parameters() {
    let uses = Images.uses().unwrap().unwrap();
    let base_val = full_bundle();
    let base_views = views_from(&base_val, &uses);
    let base = ResolvedStyle::from_entries(&base_views, None, None, false, None).unwrap();
    assert_eq!(base.used_fields["brand"].len(), 9);
    assert_eq!(base.used_fields["image"].len(), 30);
    assert_eq!(base.used_fields["look"].len(), 12);
    assert_eq!(base.used_fields["face"].len(), 35);
    // Deduplicated look & brand: Ground colour and Brand character appear once each.
    assert_eq!(
        base.prompt_lines
            .iter()
            .filter(|l| l.starts_with("Ground colour:"))
            .count(),
        1
    );
    assert_eq!(
        base.prompt_lines
            .iter()
            .filter(|l| l.starts_with("Brand character:"))
            .count(),
        1
    );
    let base_sig = (
        base.prompt_lines.clone(),
        base.exclusions.clone(),
        base.aspect.clone(),
        base.light_key,
        base.saturation,
        base.contrast,
    );

    let alt_values: &[(&str, &str, Value)] = &[
        ("brand", "character", json!(["playful", "loud"])),
        (
            "brand",
            "signature",
            json!("Bright crimson tab on every corner."),
        ),
        ("brand", "never", json!(["pastel-pink"])),
        ("brand", "accent", json!("#dc2626")),
        ("brand", "ground", json!("#fefce8")),
        ("brand", "ink", json!("#111827")),
        ("brand", "palette", json!(["#059669"])),
        ("brand", "accent-discipline", json!("paired")),
        ("brand", "polarity", json!("dark")),
        ("image", "character", json!(["dramatic", "sharp"])),
        (
            "image",
            "signature",
            json!("Hard key light with stark ink shadows."),
        ),
        ("image", "never", json!(["pastel-wash"])),
        ("image", "medium", json!("painting")),
        ("image", "shading", json!("cel-shaded")),
        ("image", "linework", json!("bold")),
        ("image", "stylisation", json!("stylised")),
        ("image", "shape-language", json!("angular")),
        ("image", "texture", json!(["halftone"])),
        ("image", "light-quality", json!("hard")),
        ("image", "light-key", json!("low-key")),
        ("image", "light-direction", json!(["backlit"])),
        ("image", "light-source", json!(["golden-hour"])),
        ("image", "colour-harmony", json!("duotone")),
        ("image", "palette", json!(["#b91c1c", "#fde047"])),
        ("image", "colour-temperature", json!("warm")),
        ("image", "saturation", json!("high")),
        ("image", "contrast", json!("high")),
        ("image", "aspect", json!("16:9")),
        ("image", "projection", json!("isometric")),
        ("image", "shot-size", json!("wide")),
        ("image", "camera-angle", json!(["low-angle"])),
        ("image", "focal-length", json!(85)),
        ("image", "depth-of-field", json!("deep")),
        ("image", "focus", json!("soft-focus")),
        ("image", "composition", json!(["symmetrical"])),
        ("image", "negative-space", json!("generous")),
        ("image", "background", json!("studio-backdrop")),
        ("image", "text-in-image", json!("diegetic")),
        ("look", "character", json!(["brash", "dense"])),
        ("look", "signature", json!("Heavy brass border.")),
        ("look", "never", json!(["pale-grey"])),
        ("look", "polarity", json!("dark")),
        ("look", "ground", json!("#0f172a")),
        ("look", "surface", json!("#1e293b")),
        ("look", "ink", json!("#f8fafc")),
        ("look", "accent", json!("#f97316")),
        ("look", "palette", json!(["#22c55e"])),
        ("look", "pattern", json!("grid")),
        ("look", "elevation", json!("hard-shadow")),
        ("face", "character", json!(["weathered", "stern"])),
        ("face", "signature", json!("Thick scar over right brow.")),
        ("face", "never", json!(["soft-blur"])),
        ("face", "age", json!(62)),
        ("face", "presentation", json!("masculine")),
        ("face", "skin-tone", json!("deep")),
        ("face", "skin-undertone", json!("olive")),
        ("face", "face-shape", json!("square")),
        ("face", "proportions", json!(["close-set-eyes"])),
        ("face", "build", json!("lean")),
        ("face", "eye-colour", json!("amber")),
        ("face", "hairline", json!("receding")),
        ("face", "hair-colour", json!("grey")),
        ("face", "hair-texture", json!("curly")),
        ("face", "hair-style", json!("cropped close")),
        ("face", "eye-shape", json!(["hooded"])),
        ("face", "eyebrows", json!("bushy flat")),
        ("face", "nose", json!(["aquiline"])),
        ("face", "lips", json!(["thin"])),
        ("face", "cheekbones", json!(["hollow"])),
        ("face", "jawline", json!(["square"])),
        ("face", "chin", json!(["cleft"])),
        ("face", "facial-hair", json!(["short-beard"])),
        ("face", "skin-texture", json!(["weathered"])),
        ("face", "facial-lines", json!(["forehead"])),
        ("face", "distinguishing-marks", json!(["chin scar"])),
        ("face", "cosmetics", json!("none")),
        ("face", "expression", json!("serious")),
        ("face", "eyelids", json!("squinting")),
        ("face", "mouth-state", json!("parted")),
        ("face", "gaze", json!("left")),
        ("face", "head-yaw", json!("profile-left")),
        ("face", "eyewear", json!("none")),
        ("face", "headwear", json!("cap")),
        ("face", "attire", json!("waxed canvas jacket")),
    ];

    for (cat, field_id, new_val) in alt_values {
        let mut mutated = base_val.clone();
        let fields = mutated["entries"][cat]["fields"].as_array_mut().unwrap();
        let entry = fields.iter_mut().find(|f| f["id"] == *field_id).unwrap();
        entry["value"] = new_val.clone();
        let views = views_from(&mutated, &uses);
        let style = ResolvedStyle::from_entries(&views, None, None, false, None).unwrap();
        let sig = (
            style.prompt_lines.clone(),
            style.exclusions.clone(),
            style.aspect.clone(),
            style.light_key,
            style.saturation,
            style.contrast,
        );
        assert_ne!(sig, base_sig, "changing {cat}.{field_id} had no effect");
    }

    // Without direct `entries.look`, `image.references["look/slate"]` supplies look rules cleanly.
    let mut ref_only = base_val.clone();
    ref_only["entries"].as_object_mut().unwrap().remove("look");
    let views_a = views_from(&ref_only, &uses);
    let style_a = ResolvedStyle::from_entries(&views_a, None, None, false, None).unwrap();
    ref_only["entries"]["image"]["references"]["look/slate"]["fields"][0]["value"] =
        json!("#000000");
    let views_b = views_from(&ref_only, &uses);
    let style_b = ResolvedStyle::from_entries(&views_b, None, None, false, None).unwrap();
    assert_ne!(style_a.prompt_lines, style_b.prompt_lines);

    // `ResolvedField.example` override MUST win over non-null `field.value` ("Example over field"):
    // leaves `light_key`, `is_achromatic`, and `is_bald` inactive/unproven, records `used_fields`,
    // and emits example cues in `prompt_lines`.
    let mut ex_override = base_val.clone();
    let set_ex = |fields: &mut Vec<Value>, id: &str, val: Value, ex_id: &str, note: &str| {
        let f = fields.iter_mut().find(|f| f["id"] == id).unwrap();
        *f = json!({
            "id": id,
            "value": val,
            "level": "editorial",
            "about": id,
            "example": { "id": ex_id, "level": "editorial", "note": note }
        });
    };
    {
        let img_fields = ex_override["entries"]["image"]["fields"]
            .as_array_mut()
            .unwrap();
        set_ex(
            img_fields,
            "light-key",
            json!("low-key"),
            "bright-sample",
            "Match bright window fill",
        );
        set_ex(
            img_fields,
            "saturation",
            json!("none"),
            "sat-sample",
            "Keep faint warm wash",
        );
        set_ex(
            img_fields,
            "texture",
            json!(["matte"]),
            "grain-ref",
            "Match grain sample",
        );
        set_ex(
            img_fields,
            "look",
            json!("slate"),
            "look-sample",
            "Use slate look study",
        );
    }
    ex_override["entries"]
        .as_object_mut()
        .unwrap()
        .remove("look");
    {
        let face_fields = ex_override["entries"]["face"]["fields"]
            .as_array_mut()
            .unwrap();
        set_ex(
            face_fields,
            "hairline",
            json!("bald"),
            "hair-sample",
            "Match widow's peak",
        );
    }
    let ex_style =
        ResolvedStyle::from_entries(&views_from(&ex_override, &uses), None, None, false, None)
            .unwrap();
    assert_eq!(ex_style.light_key, None);
    assert_eq!(ex_style.saturation, None);
    assert!(
        ex_style.used_fields["image"]
            .iter()
            .any(|f| f == "light-key")
    );
    assert!(ex_style.used_fields["image"].iter().any(|f| f == "texture"));
    assert!(ex_style.used_fields["image"].iter().any(|f| f == "look"));
    assert!(
        ex_style.used_fields["face"]
            .iter()
            .any(|f| f == "hair-colour")
    );
    assert!(
        ex_style
            .prompt_lines
            .iter()
            .any(|l| l.contains("bright-sample") && !l.contains("low-key"))
    );
    assert!(
        ex_style
            .prompt_lines
            .iter()
            .any(|l| l.contains("grain-ref") && l.contains("Match grain sample"))
    );
    assert!(
        ex_style
            .prompt_lines
            .iter()
            .any(|l| l.contains("look-sample"))
    );
    assert!(
        !ex_style
            .not_followed
            .iter()
            .any(|n| n.category == "image" && n.field == "palette")
    );
    assert!(
        !ex_style
            .not_followed
            .iter()
            .any(|n| n.category == "face" && n.field == "hair-colour")
    );
}

#[test]
fn coupled_conflicts_invalid_aspect_transparent_conflict_and_missing_refs_report_not_followed() {
    let uses = Images.uses().unwrap().unwrap();
    let mut val = full_bundle();
    let img_fields = val["entries"]["image"]["fields"].as_array_mut().unwrap();
    img_fields
        .iter_mut()
        .find(|f| f["id"] == "saturation")
        .unwrap()["value"] = json!("none");
    img_fields.iter_mut().find(|f| f["id"] == "aspect").unwrap()["value"] = json!("2.39:1");
    img_fields
        .iter_mut()
        .find(|f| f["id"] == "background")
        .unwrap()["value"] = json!("transparent");
    val["entries"]["image"]
        .as_object_mut()
        .unwrap()
        .remove("references");
    val["entries"]["look"]
        .as_object_mut()
        .unwrap()
        .remove("references");
    let face_fields = val["entries"]["face"]["fields"].as_array_mut().unwrap();
    face_fields
        .iter_mut()
        .find(|f| f["id"] == "hairline")
        .unwrap()["value"] = json!("bald");

    // Override `entries.look` to a different entry name and remove `entries.brand` so `look.brand`
    // detects missing reference, while `image.look` detects missing reference / override.
    val["entries"].as_object_mut().unwrap().remove("brand");
    let views = views_from(&val, &uses);
    let style = ResolvedStyle::from_entries(&views, None, Some(false), true, None).unwrap();
    let nf: Vec<(&str, &str)> = style
        .not_followed
        .iter()
        .map(|x| (x.category.as_str(), x.field.as_str()))
        .collect();
    for expected in [
        ("image", "colour-harmony"),
        ("image", "palette"),
        ("image", "colour-temperature"),
        ("image", "aspect"),
        ("image", "background"),
        ("image", "text-in-image"),
        ("look", "brand"),
        ("look", "accent"),
        ("look", "palette"),
        ("face", "hair-colour"),
        ("face", "hair-texture"),
        ("face", "hair-style"),
    ] {
        assert!(
            nf.contains(&expected),
            "missing not_followed {expected:?}: {nf:?}"
        );
    }
    assert_eq!(style.aspect, None);
    assert!(!style.prompt_lines.iter().any(|l| l.contains("2.39:1")));

    // Achromatic (`image.saturation = "none"`) with `entries.brand` present must suppress
    // `brand.accent` and `brand.palette` into `not_followed` and omit them from the prompt.
    let mut mono_brand = full_bundle();
    mono_brand["entries"]["image"]["fields"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|f| f["id"] == "saturation")
        .unwrap()["value"] = json!("none");
    let mono_style =
        ResolvedStyle::from_entries(&views_from(&mono_brand, &uses), None, None, false, None)
            .unwrap();
    for suppressed in ["accent", "palette"] {
        assert!(
            mono_style
                .not_followed
                .iter()
                .any(|n| n.category == "brand" && n.field == suppressed),
            "missing achromatic brand.{suppressed} in not_followed"
        );
    }
    assert!(
        !mono_style
            .prompt_lines
            .iter()
            .any(|l| l.starts_with("Brand accent colour:") || l.starts_with("Brand palette:"))
    );

    // Reverse conflict: `image.background = "environmental"` + `brief.transparent = Some(true)`
    // must put `image.background` in `not_followed` and omit "Background: environmental."
    let rev_views = views_from(&full_bundle(), &uses);
    let rev = ResolvedStyle::from_entries(&rev_views, None, Some(true), false, None).unwrap();
    assert!(
        rev.not_followed
            .iter()
            .any(|x| x.category == "image" && x.field == "background")
    );
    assert!(
        !rev.prompt_lines
            .iter()
            .any(|l| l.starts_with("Background:"))
    );

    // Conflicting explicit `entries.look` ("night") suppresses `image.references["look/slate"]`.
    let mut conflict_look = full_bundle();
    conflict_look["entries"]["look"]["resolved"] = json!("night");
    conflict_look["entries"]["look"]["fields"][5]["value"] = json!("#090d16");
    let conf =
        ResolvedStyle::from_entries(&views_from(&conflict_look, &uses), None, None, false, None)
            .unwrap();
    assert!(
        conf.not_followed
            .iter()
            .any(|x| x.category == "image" && x.field == "look")
    );
    assert!(!conf.prompt_lines.iter().any(|l| l.contains("#f8fafc")));
    assert!(conf.prompt_lines.iter().any(|l| l.contains("#090d16")));
}

#[test]
fn full_bundle_runs_through_kit_reporting_unfollowed_root_fields_and_filtering_svg() {
    struct CaptureCall {
        kind: String,
        brief: String,
        inputs: Vec<(String, String, String)>,
    }
    struct CaptureModel {
        asked: std::sync::Mutex<Vec<CaptureCall>>,
        image_bytes: Vec<u8>,
    }
    impl Models for CaptureModel {
        fn exchange(&self) -> String {
            "capture".to_owned()
        }
        fn call(&self, req: &ModelRequest) -> cgs::Result<Option<ModelAnswer>> {
            self.asked.lock().unwrap().push(CaptureCall {
                kind: req.kind.clone(),
                brief: req.brief.clone(),
                inputs: req
                    .inputs
                    .iter()
                    .map(|i| (i.path.clone(), i.role.clone(), i.media_type.clone()))
                    .collect(),
            });
            Ok(Some(ModelAnswer {
                job_id: "job-full-style".to_owned(),
                execution: Execution::Completed,
                failure_class: "none".to_owned(),
                retry_after: None,
                maker: Some("m".to_owned()),
                model: Some("m-1".to_owned()),
                files: vec![ModelFile {
                    bytes: self.image_bytes.clone(),
                    media_type: Some("image/png".to_owned()),
                    width: Some(200),
                    height: Some(250),
                    duration_ms: None,
                    seed: None,
                }],
                usage: Map::new(),
                cost: None,
                execution_reason: None,
            }))
        }
    }

    let tmp = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("kit-style-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let pieces_dir = tmp.join("pieces");
    let ex_dir = pieces_dir.join("cdsl/examples/slate");
    std::fs::create_dir_all(&ex_dir).unwrap();
    let svg_bytes = b"<svg xmlns='http://www.w3.org/2000/svg' width='10' height='10'/>";
    std::fs::write(ex_dir.join("swatch.svg"), svg_bytes).unwrap();

    // Matches editorial style: mid-key (L* ~ 40), low saturation (C* <= 40), normal contrast (span ~ 36).
    let matching_png = png(&draw(200, 250, |x, y| {
        let dx = x as i32 - 100;
        let dy = y as i32 - 125;
        let v = if dx * dx + dy * dy <= 55 * 55 {
            195
        } else {
            95 + ((x + y) % 14) as u8
        };
        [v + 6, v, v.saturating_sub(6), 255]
    }));
    std::fs::write(ex_dir.join("swatch.png"), &matching_png).unwrap();

    let mut bundle = full_bundle();
    bundle["entries"]["look"]["examples"][0]["files"] = json!([{
        "path": "examples/slate/swatch.svg",
        "descriptor": {
            "mediaType": "image/svg+xml",
            "digest": format!("sha256:{}", Digest::of(svg_bytes).hex()),
            "size": svg_bytes.len()
        }
    }]);
    let bundle_path = tmp.join("bundle.json");
    std::fs::write(&bundle_path, bundle.to_string()).unwrap();

    let order: Order = serde_json::from_value(json!({
        "contract": 1,
        "order": OrderId::mint().unwrap(),
        "kind": KIND_PICTURE,
        "zone": "private",
        "entries": { "brand": "house", "image": "editorial", "look": "slate", "face": "ada" },
        "brief": wish(),
        "requestedAt": "2027-01-04T09:00:00.000Z[Europe/Zurich]"
    }))
    .unwrap();

    let store = FsStore::new(tmp.join("store"));
    let sink = MemorySink::default();
    let door = FileDoor::new(&bundle_path).with_pieces(&pieces_dir);
    let models = CaptureModel {
        asked: std::sync::Mutex::new(Vec::new()),
        image_bytes: matching_png.clone(),
    };
    let mut env = Env::new(
        &store,
        &sink,
        &door,
        Context {
            actor: Actor::rule("cgs.i.test"),
            cause: Cause::Outside(External::new("test", "full-style", "run").unwrap()),
            run: None,
            key: IdempotencyKey::new("full-style/run").unwrap(),
        },
    );
    env.models = Some(&models);

    let out = cgs::kit::run(&Images, &order, &env).unwrap();
    assert_eq!(out.state, OrderState::Made, "{:?}", out.reasons);

    let nf: Vec<(&str, &str)> = out
        .not_followed
        .iter()
        .map(|n| (n.category.as_str(), n.field.as_str()))
        .collect();
    for unfollowed in [
        ("look", "type-base"),
        ("look", "radius"),
        ("brand", "display-name"),
    ] {
        assert!(
            nf.contains(&unfollowed),
            "expected root to report {unfollowed:?} in not_followed, got {nf:?}"
        );
    }

    // Readable SVG positive example (`examples/slate/swatch.svg`) is filtered out: stays `text-to-image` with 0 inputs.
    {
        let asked = models.asked.lock().unwrap();
        assert_eq!(asked[0].kind, "text-to-image");
        assert!(asked[0].inputs.is_empty());
        assert!(asked[0].brief.contains("Brand character: sober, precise."));
        assert!(
            asked[0]
                .brief
                .contains("Look character: crisp, restrained.")
        );
        assert!(
            asked[0]
                .brief
                .contains("Example slate-swatch (look, Match on ground):")
        );
    }

    // Companion check with a readable positive raster example (`examples/slate/swatch.png`):
    // switches to `image-text-to-image` and attaches `example-look-1.png` (`role: "reference"`).
    bundle["entries"]["look"]["examples"][0]["files"] = json!([{
        "path": "examples/slate/swatch.png",
        "descriptor": {
            "mediaType": "image/png",
            "digest": format!("sha256:{}", Digest::of(&matching_png).hex()),
            "size": matching_png.len()
        }
    }]);
    std::fs::write(&bundle_path, bundle.to_string()).unwrap();
    let mut order_with_ex = order.clone();
    order_with_ex.order = OrderId::mint().unwrap();
    let mut env_ex = Env::new(
        &store,
        &sink,
        &door,
        Context {
            actor: Actor::rule("cgs.i.test"),
            cause: Cause::Outside(External::new("test", "full-style", "png-ex").unwrap()),
            run: None,
            key: IdempotencyKey::new("full-style/png-ex").unwrap(),
        },
    );
    env_ex.models = Some(&models);
    let out_ex = cgs::kit::run(&Images, &order_with_ex, &env_ex).unwrap();
    assert_eq!(out_ex.state, OrderState::Made, "{:?}", out_ex.reasons);
    {
        let asked = models.asked.lock().unwrap();
        assert_eq!(asked[1].kind, "image-text-to-image");
        assert_eq!(
            asked[1].inputs,
            vec![(
                "example-look-1.png".to_owned(),
                "reference".to_owned(),
                "image/png".to_owned()
            )]
        );
    }

    // Tone entry via `cgs-tone`: inactive when wordless (`not_followed`), active when `words` or
    // `text-in-image = "diegetic"`, and `order.language` overrides `tone.language-tag`.
    let mut tone_bundle = full_bundle();
    tone_bundle["entries"]["tone"] = json!({
        "piece": "cdst",
        "commit": "5555555555555555555555555555555555555555",
        "digest": "sha256:eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee",
        "asked": "clear",
        "resolved": "clear",
        "about": "Plain lettering tone",
        "state": "agreed",
        "fields": [
            field("language-tag", json!("en-GB"), "clear"),
            field("contractions", json!("never"), "clear"),
            field("exclamation-marks", json!("never"), "clear"),
            field("sentence-length", json!(16), "clear")
        ],
        "words": [],
        "examples": []
    });
    let uses = Images.uses().unwrap().unwrap();
    let tone_views = views_from(&tone_bundle, &uses);
    let wordless = ResolvedStyle::from_entries(&tone_views, None, None, false, None).unwrap();
    assert!(wordless.tone.is_none());
    assert!(!wordless.used_fields.contains_key("tone"));
    assert!(
        wordless
            .not_followed
            .iter()
            .any(|n| n.category == "tone" && n.field == "contractions")
    );

    let with_words =
        ResolvedStyle::from_entries(&tone_views, None, None, true, Some("de-CH")).unwrap();
    assert!(with_words.tone.is_some());
    assert!(
        with_words.used_fields["tone"]
            .iter()
            .any(|f| f == "contractions")
    );
    assert!(
        with_words
            .not_followed
            .iter()
            .any(|n| n.category == "tone" && n.field == "language-tag")
    );

    // `tone.language-tag` set via `example` must ALSO be overridden when `order.language` is set.
    let mut ex_tone_bundle = tone_bundle.clone();
    ex_tone_bundle["entries"]["tone"]["fields"][0] = json!({
        "id": "language-tag",
        "value": Value::Null,
        "level": "clear",
        "about": "language-tag",
        "example": { "id": "en-sample", "level": "clear", "note": "British spelling" }
    });
    let ex_tone_views = views_from(&ex_tone_bundle, &uses);
    let ex_with_lang =
        ResolvedStyle::from_entries(&ex_tone_views, None, None, true, Some("de-CH")).unwrap();
    assert!(ex_with_lang.tone.as_ref().unwrap().language_tag.is_none());
    assert!(
        ex_with_lang
            .not_followed
            .iter()
            .any(|n| n.category == "tone" && n.field == "language-tag")
    );
    assert!(
        !ex_with_lang.used_fields["tone"]
            .iter()
            .any(|f| f == "language-tag")
    );

    // Mixed `image/svg+xml` + `image/png` input on `source` attaches only `image/png`.
    let info = store
        .info(out.creations[0].creation, VersionQuery::Latest)
        .unwrap();
    let mut mixed_inputs = BTreeMap::new();
    let png_bytes = good();
    mixed_inputs.insert(
        "source".to_owned(),
        vec![
            InputBlob {
                descriptor: Descriptor::of(svg_bytes, "image/svg+xml"),
                bytes: svg_bytes.to_vec(),
                output: None,
                creation: info.clone(),
                captions: Vec::new(),
                marks: Vec::new(),
            },
            InputBlob {
                descriptor: Descriptor::of(&png_bytes, "image/png"),
                bytes: png_bytes,
                output: None,
                creation: info,
                captions: Vec::new(),
                marks: Vec::new(),
            },
        ],
    );
    let edit_inputs = model_inputs(KIND_EDIT, &mixed_inputs, &BTreeMap::new()).unwrap();
    assert_eq!(edit_inputs.len(), 1);
    assert_eq!(edit_inputs[0].media_type, "image/png");
    assert_eq!(edit_inputs[0].path, "source.png");
}

/// The fixture's `signature` ends in a full stop of its own, and so does every line made of a
/// value.
#[test]
fn a_value_that_ends_in_a_full_stop_gets_no_second_one() {
    let uses = Images.uses().unwrap().unwrap();
    let views = views_from(&full_bundle(), &uses);
    let style = ResolvedStyle::from_entries(&views, None, None, false, None).unwrap();
    assert!(
        style
            .prompt_lines
            .contains(&"Signature: Soft window light with fine shadow grain.".to_owned()),
        "{:?}",
        style.prompt_lines
    );
    assert!(
        style.prompt_lines.iter().all(|l| !l.ends_with("..")),
        "{:?}",
        style.prompt_lines
    );
}
