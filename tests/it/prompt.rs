//! Prompt compilation (root `ModelProfile` / `CommonRules` via `cgs::models`, `cds`, `cgs-tone`,
//! `person_words`, `EditBrief`, `marks`, `rough`) and `Want` / `inputs` rules.

use std::collections::BTreeMap;

use cgs::cal::convention::time::Instant;
use cgs::descriptions::EntryView;
use cgs::models::{ModelInput, ModelProfile, ProfileLimits, ProfileRule, common_rules};
use cgs::noun::{Judge, PersonNote, PersonNoteKind, Reason, Verdict};
use cgs::reason::{Cause, ReasonCode};
use cgsi::brief::{BriefMark, EditBrief, KIND_EDIT, KIND_PICTURE};
use cgsi::generator::want;
use cgsi::inputs::model_inputs;
use cgsi::prompt::{PromptInput, PromptKind, PromptProfile, compile, design_texts};
use cgsi::style::ResolvedStyle;
use serde_json::json;

use crate::common::{brief, members};

fn given(role: &str) -> ModelInput {
    ModelInput {
        path: format!("{role}.png"),
        media_type: "image/png".to_owned(),
        role: role.to_owned(),
        bytes: Vec::new(),
        language: None,
    }
}

fn reason(check: &str, code: ReasonCode) -> Reason {
    Reason {
        code,
        cause: Cause::Model,
        check: check.to_owned(),
        judge: Judge::CODE,
        note: None,
        fix: None,
        place: None,
        time_ms: None,
    }
}

#[test]
fn design_texts_come_bottom_layer_first() {
    let bundle = json!({
        "pieces": [{ "piece": "cdsb", "context": [{ "text": " Ours. " }] }],
        "layers": [
            { "kind": "own", "source": "cdsb" },
            { "kind": "client", "source": "c", "context": [{ "text": "Theirs." }, { "text": " " }] }
        ]
    });
    assert_eq!(design_texts(&bundle), ["Ours.", "Theirs."]);
}

#[test]
fn prompt_includes_brief_style_person_words_marks_and_root_prompt_profile() {
    let mut b = brief();
    b.look = Some("Cold light.".to_owned());
    b.marks = vec![BriefMark {
        id: "heron".to_owned(),
        what: "grey heron on left".to_owned(),
        at: vec![100, 150, 350, 700],
    }];
    let style =
        ResolvedStyle::from_entries(&BTreeMap::new(), Some("4:5"), None, false, None).unwrap();
    let person_words = vec![PersonNote {
        at: Instant::from_unix_ms(0).unwrap(),
        kind: PersonNoteKind::Order,
        text: "Make the mist thicker than the style says.".to_owned(),
        by: None,
        decision: None,
        chosen: None,
    }];
    let design = ["Calm.".to_owned()];
    let p_none = compile(
        &PromptInput {
            kind: PromptKind::Picture(&b),
            style: &style,
            design_texts: &design,
            person_words: &person_words,
            order_words: Some("Make the mist thicker than the style says."),
            inputs: &[],
            rough: false,
            last: None,
            transparent: false,
            ordered_aspect: b.aspect.as_deref(),
            model_aspect: b.aspect.as_deref(),
        },
        None,
    );
    assert!(p_none.contains("A heron standing in shallow water."));
    assert!(p_none.contains("Look: Cold light."));
    assert!(p_none.contains("Calm."));
    assert!(p_none.contains("Make the mist thicker than the style says."));
    assert!(p_none.contains("heron"));
    assert!(p_none.contains("[100, 150, 350, 700]"));
    assert!(p_none.contains("No text, letters or numbers"));
    assert!(p_none.contains("No watermark or signature"));

    let sheets: Vec<ModelProfile> = serde_json::from_value(json!([
        {
            "model": "flux-2",
            "reader": "flux-2",
            "kinds": ["text-to-image"],
            "offered": true,
            "revision": "sha256:rev-flux",
            "read": "2026-12-29",
            "rules": [
                { "id": "light-first", "text": "Describe light before texture.", "source": "https://example.test/bfl" },
                { "id": "positive-only", "text": "Use positive visual wording.", "source": "https://example.test/bfl" }
            ],
            "limits": { "prompt_chars": 2000, "inputs": 4, "media_types": ["image/png", "image/webp"] },
            "cannot": ["negative-prompt"]
        },
        {
            "model": "imagen-4",
            "reader": "imagen-4",
            "kinds": ["text-to-image"],
            "offered": true,
            "revision": "sha256:rev-imagen",
            "read": "2026-12-29",
            "rules": [
                { "id": "light-first", "text": "Describe light before texture.", "source": "https://example.test/google" },
                { "id": "imagen-extra", "text": "Keep colour palette concise.", "source": "https://example.test/google" }
            ],
            "limits": { "prompt_chars": 1200, "inputs": 2, "media_types": ["image/png", "image/jpeg"] },
            "cannot": ["transparent"]
        }
    ]))
    .unwrap();

    // Unnamed model uses root's `cgs::models::common_rules`.
    let common = common_rules(&sheets).unwrap();
    assert_eq!(
        common.rules,
        vec![ProfileRule {
            id: "light-first".to_owned(),
            text: "Describe light before texture.".to_owned(),
            source: "https://example.test/bfl".to_owned(),
        }]
    );
    assert_eq!(
        common.limits,
        ProfileLimits {
            prompt_chars: Some(1200),
            inputs: Some(2),
            aspects: None,
            sizes: BTreeMap::new(),
            media_types: Some(vec!["image/png".to_owned()]),
            seconds: None,
        }
    );
    assert!(common.cannot.contains(&"transparent".to_owned()));

    let p_any = compile(
        &PromptInput {
            kind: PromptKind::Picture(&b),
            style: &style,
            design_texts: &design,
            person_words: &person_words,
            order_words: None,
            inputs: &[],
            rough: true,
            last: None,
            transparent: false,
            ordered_aspect: b.aspect.as_deref(),
            model_aspect: b.aspect.as_deref(),
        },
        Some(PromptProfile::Common(&common)),
    );
    // The sheet's wording switch acts; neither its rules nor their sources are printed.
    assert!(!p_any.contains("Describe light before texture."));
    assert!(p_any.contains("Every surface stays clean"));
    assert!(p_any.contains("Rough composition"));

    // Named model selects only its sheet.
    let p_imagen = compile(
        &PromptInput {
            kind: PromptKind::Picture(&b),
            style: &style,
            design_texts: &design,
            person_words: &person_words,
            order_words: None,
            inputs: &[],
            rough: false,
            last: None,
            transparent: false,
            ordered_aspect: b.aspect.as_deref(),
            model_aspect: b.aspect.as_deref(),
        },
        Some(PromptProfile::Sheet(&sheets[1])),
    );
    assert!(!p_imagen.contains("Keep colour palette concise."));
    assert!(p_imagen.contains("No text, letters or numbers"));
    assert!(!p_imagen.contains("Do not ask for"));
}

#[test]
fn edit_prompt_words_transparent_and_retry_feedback_work() {
    let edit = EditBrief::from_map(&members(json!({
        "title": "Snowy bench",
        "change": "Cover the bench with snow.",
        "keep": "Keep the trees and lamp unchanged.",
        "words": "  Open today  ",
        "transparent": true,
        "alt": { "en": "Snowy bench" },
        "rights": {
            "holder": "The test",
            "license": "LicenseRef-Test",
            "territories": ["001"],
            "audience": "general"
        },
        "people": []
    })))
    .unwrap();
    let tone_read = cgs_tone::Tone::read([
        cgs_tone::FieldInput {
            id: "contractions",
            value: Some(&json!("never")),
            example: None,
        },
        cgs_tone::FieldInput {
            id: "emoji",
            value: Some(&json!("never")),
            example: None,
        },
    ]);
    let mut tone_style =
        ResolvedStyle::from_entries(&BTreeMap::new(), None, Some(true), true, None).unwrap();
    tone_style.tone = Some(tone_read.tone);
    let last = Verdict {
        accepted: false,
        reasons: vec![
            reason("i.shape", ReasonCode::Dimensions),
            reason("i.transparent", ReasonCode::Defect),
        ],
    };
    let prompt = compile(
        &PromptInput {
            kind: PromptKind::Edit(&edit),
            style: &tone_style,
            design_texts: &[],
            person_words: &[],
            order_words: None,
            inputs: &[given("source"), given("mask")],
            rough: false,
            last: Some(&last),
            transparent: true,
            ordered_aspect: None,
            model_aspect: None,
        },
        None,
    );
    assert!(prompt.contains("Lettering tone rules:"));
    assert!(prompt.contains("contractions"));
    assert!(prompt.contains("emoji"));
    assert!(prompt.contains("Cover the bench with snow."));
    assert!(prompt.contains("Keep unchanged: Keep the trees and lamp unchanged."));
    assert!(prompt.contains("letter for letter, and no other text:\n  Open today  "));
    assert!(prompt.contains("keep everything else"));
    assert!(prompt.contains("only what the mask marks"));
    assert!(prompt.contains("only the subject is drawn."));
    assert!(prompt.ends_with(
        "The try before was refused because the picture had the wrong shape or was too small \
         and the background was not see-through, so make this one without that."
    ));
}

#[test]
fn want_and_kind_input_borders_are_enforced() {
    let plain = want(brief().aspect.as_deref(), false);
    assert_eq!(plain.media_types, ["image/png", "image/jpeg", "image/webp"]);
    assert_eq!(
        (plain.count, plain.min_width, plain.width, plain.height),
        (1, None, None, None)
    );
    assert_eq!(plain.aspect.as_deref(), Some("4:5"));

    let clear = want(brief().aspect.as_deref(), true);
    assert_eq!(clear.media_types, ["image/png", "image/webp"]);

    let empty_entries: BTreeMap<String, EntryView> = BTreeMap::new();
    let empty_inputs = BTreeMap::new();
    assert!(model_inputs(KIND_PICTURE, &empty_inputs, &empty_entries).is_ok());
    let err = model_inputs(KIND_EDIT, &empty_inputs, &empty_entries).unwrap_err();
    assert!(err.reason.contains("source"), "{}", err.reason);
}

#[test]
fn state_aspect_in_text_example_override_and_equivalent_ratios_work() {
    let b = brief();
    let style_plain =
        ResolvedStyle::from_entries(&BTreeMap::new(), Some("4:5"), None, false, None).unwrap();
    let sheet_with_rule: ModelProfile = serde_json::from_value(json!({
        "model": "g",
        "reader": "g",
        "kinds": ["text-to-image"],
        "offered": true,
        "revision": "1",
        "rules": [{ "id": "state-aspect-in-text", "text": "State aspect ratio in text.", "source": "https://example.test" }],
        "limits": { "aspects": ["3:4", "16:9"] },
        "cannot": []
    }))
    .unwrap();
    let sheet_without_rule: ModelProfile = serde_json::from_value(json!({
        "model": "plain",
        "reader": "plain",
        "kinds": ["text-to-image"],
        "offered": true,
        "revision": "1",
        "rules": [],
        "limits": { "aspects": ["3:4", "16:9"] },
        "cannot": []
    }))
    .unwrap();

    // 1. With `state-aspect-in-text` and cropping (`4:5` -> `3:4`): states `"Aspect ratio: 3:4."` and crop guidance.
    let p_crop_rule = compile(
        &PromptInput {
            kind: PromptKind::Picture(&b),
            style: &style_plain,
            design_texts: &[],
            person_words: &[],
            order_words: None,
            inputs: &[],
            rough: false,
            last: None,
            transparent: false,
            ordered_aspect: Some("4:5"),
            model_aspect: Some("3:4"),
        },
        Some(PromptProfile::Sheet(&sheet_with_rule)),
    );
    assert!(p_crop_rule.contains("Aspect ratio: 3:4."), "{p_crop_rule}");
    assert!(
        p_crop_rule.contains("Compose for 4:5 inside the 3:4 frame"),
        "{p_crop_rule}"
    );

    // 2. Without `state-aspect-in-text`: no `"Aspect ratio:"` line, still has crop guidance when cropping.
    let p_crop_no_rule = compile(
        &PromptInput {
            kind: PromptKind::Picture(&b),
            style: &style_plain,
            design_texts: &[],
            person_words: &[],
            order_words: None,
            inputs: &[],
            rough: false,
            last: None,
            transparent: false,
            ordered_aspect: Some("4:5"),
            model_aspect: Some("3:4"),
        },
        Some(PromptProfile::Sheet(&sheet_without_rule)),
    );
    assert!(
        !p_crop_no_rule.contains("Aspect ratio:"),
        "{p_crop_no_rule}"
    );
    assert!(
        p_crop_no_rule.contains("Compose for 4:5 inside the 3:4 frame"),
        "{p_crop_no_rule}"
    );

    // 3. No crop (`3:4` == `3:4`) with `cds` `image.aspect` as example override: still states `"Aspect ratio: 3:4."`.
    let mut style_example = style_plain.clone();
    style_example
        .prompt_lines
        .push("Aspect: follow example ex-1 (vertical portrait).".to_owned());
    let p_nocrop_ex = compile(
        &PromptInput {
            kind: PromptKind::Picture(&b),
            style: &style_example,
            design_texts: &[],
            person_words: &[],
            order_words: None,
            inputs: &[],
            rough: false,
            last: None,
            transparent: false,
            ordered_aspect: Some("3:4"),
            model_aspect: Some("3:4"),
        },
        Some(PromptProfile::Sheet(&sheet_with_rule)),
    );
    assert!(p_nocrop_ex.contains("Aspect ratio: 3:4."), "{p_nocrop_ex}");
    assert!(!p_nocrop_ex.contains("Compose for"), "{p_nocrop_ex}");

    // 4. Equivalent aspect strings (`"8:10"` vs `"4:5"`): no spurious crop guidance.
    let p_equiv = compile(
        &PromptInput {
            kind: PromptKind::Picture(&b),
            style: &style_plain,
            design_texts: &[],
            person_words: &[],
            order_words: None,
            inputs: &[],
            rough: false,
            last: None,
            transparent: false,
            ordered_aspect: Some("8:10"),
            model_aspect: Some("4:5"),
        },
        Some(PromptProfile::Sheet(&sheet_with_rule)),
    );
    assert!(p_equiv.contains("Aspect ratio: 4:5."), "{p_equiv}");
    assert!(!p_equiv.contains("Compose for"), "{p_equiv}");
}

#[test]
fn prompting_rules_are_followed_by_code_and_named_instead_of_printed() {
    use cgs::kit::Generator;

    let ids = [
        "positive-wording",
        "explicit-image-request",
        "camera-and-lighting-first",
        "draft-text-first",
        "label-reference-images",
    ];
    let sheet: ModelProfile = serde_json::from_value(json!({
        "model": "painter",
        "reader": "painter",
        "kinds": ["text-to-image", "image-text-to-image"],
        "offered": true,
        "revision": "1",
        "rules": ids.map(|id| json!({
            "id": id,
            "text": format!("Advice for the writer about {id}."),
            "source": "https://example.test/advice"
        })),
        "cannot": ["seed", "mask"]
    }))
    .unwrap();

    let mut b = brief();
    b.look = Some("Low sun from the left.".to_owned());
    let mut style =
        ResolvedStyle::from_entries(&BTreeMap::new(), Some("4:5"), None, false, None).unwrap();
    style.prompt_lines = vec![
        "Medium: photograph.".to_owned(),
        "Light quality: soft.".to_owned(),
        "Shot size: medium-close.".to_owned(),
    ];
    let inputs = [given("reference"), given("source"), given("mask")];
    let prompt = compile(
        &PromptInput {
            kind: PromptKind::Picture(&b),
            style: &style,
            design_texts: &[],
            person_words: &[],
            order_words: None,
            inputs: &inputs,
            rough: false,
            last: None,
            transparent: false,
            ordered_aspect: b.aspect.as_deref(),
            model_aspect: b.aspect.as_deref(),
        },
        Some(PromptProfile::Sheet(&sheet)),
    );
    for unwanted in ["Advice for the writer", "http", "Do not ask for", "painter"] {
        assert!(!prompt.contains(unwanted), "{unwanted}: {prompt}");
    }

    // Framing and light, then the plain request with the scene, then the rest.
    assert!(
        prompt.starts_with(
            "Look: Low sun from the left.\n\nLight quality: soft.\nShot size: medium-close.\n\n\
             Generate an image: A heron standing in shallow water."
        ),
        "{prompt}"
    );
    assert!(prompt.contains("\n\nMedium: photograph."), "{prompt}");
    for (number, role) in [(1, "a reference"), (2, "the source"), (3, "the mask")] {
        assert!(
            prompt.contains(&format!("Image {number} is {role}")),
            "{prompt}"
        );
    }

    assert_eq!(
        cgsi::generator::Images.prompting_rules(),
        [
            "explicit-image-request",
            "camera-and-lighting-first",
            "draft-text-first",
            "label-reference-images",
        ]
    );
}
