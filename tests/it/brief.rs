//! The brief schemas, committed copies, and all-faults-at-once validation for
//! `image.picture` and `image.edit`.

use std::path::PathBuf;

use cgsi::brief::{EditBrief, KIND_EDIT, KIND_PICTURE, PictureBrief, schema_files, schema_for};
use serde_json::{Map, Value, json};

use crate::common::{members, wish};

fn root(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(name)
}

fn valid(kind: &str, brief: &Value) -> bool {
    jsonschema::validator_for(&schema_for(kind).unwrap())
        .unwrap()
        .is_valid(brief)
}

fn edit_wish() -> Value {
    json!({
        "title": "Snowy bench",
        "change": "Cover the wooden park bench with fresh snow.",
        "keep": "Keep the trees, lamp post, and lighting unchanged.",
        "alt": { "en": "A park bench covered in fresh snow" },
        "rights": {
            "holder": "The test",
            "license": "LicenseRef-Test",
            "territories": ["001"],
            "audience": "general"
        },
        "people": []
    })
}

#[test]
fn committed_brief_schemas_are_current() {
    let dir = root("schema");
    for (file, expected) in schema_files() {
        let path = dir.join(file);
        if std::env::var_os("CGSI_WRITE_SCHEMA").is_some() {
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(&path, &expected).unwrap();
        }
        assert_eq!(
            std::fs::read_to_string(&path).unwrap_or_default(),
            expected,
            "schema/{file} is stale: run `cgsi schema --write`"
        );
    }
}

#[test]
fn picture_and_edit_reject_bad_fields_in_schema() {
    assert!(valid(KIND_PICTURE, &wish()));
    assert!(valid(KIND_EDIT, &edit_wish()));

    for (member, value) in [
        ("picture", json!("  ")),
        ("words", json!("")),
        ("aspect", json!("4x5")),
        ("minWidth", json!(0)),
        ("alt", json!({})),
        ("people", json!([""])),
        (
            "rights",
            json!({ "holder": "x", "license": "y", "territories": [], "audience": "z" }),
        ),
        ("colour", json!("blue")),
        (
            "marks",
            json!([{ "id": "hero", "what": "heron", "at": [10] }]),
        ),
    ] {
        let mut bad = wish();
        bad[member] = value;
        assert!(!valid(KIND_PICTURE, &bad), "picture {member}");
    }

    for (member, value) in [
        ("change", json!("   ")),
        ("minWidth", json!(0)),
        ("aspect", json!("0:5")),
        ("unknown", json!(1)),
    ] {
        let mut bad = edit_wish();
        bad[member] = value;
        assert!(!valid(KIND_EDIT, &bad), "edit {member}");
    }
}

#[test]
fn brief_from_map_collects_all_faults_at_once() {
    let bad_pic: Map<String, Value> = members(json!({
        "title": "   ",
        "picture": "",
        "aspect": "wide",
        "minWidth": 0,
        "alt": {},
        "rights": { "holder": "", "license": "", "territories": [], "audience": " " },
        "people": [""],
        "marks": [
            { "id": "frame", "what": "bad reserved id", "at": [0, 0, 100, 100] },
            { "id": "heron", "what": "outside", "at": [900, 0, 200, 100] }
        ],
        "extra": 1
    }));
    let err = PictureBrief::from_map(&bad_pic).unwrap_err();
    for expected in [
        "extra",
        "title",
        "picture",
        "aspect",
        "minWidth",
        "alt",
        "rights.holder",
        "people",
        "frame",
        "1000",
    ] {
        assert!(
            err.reason.contains(expected),
            "missing {expected} in {}",
            err.reason
        );
    }

    let bad_edit: Map<String, Value> = members(json!({
        "title": "",
        "change": " ",
        "minWidth": 0,
        "alt": {},
        "rights": { "holder": "", "license": "CC0-1.0", "territories": ["001"], "audience": "general" },
        "people": [],
        "pixelX": 12
    }));
    let err_e = EditBrief::from_map(&bad_edit).unwrap_err();
    for expected in [
        "pixelX",
        "title",
        "change",
        "minWidth",
        "alt",
        "rights.holder",
    ] {
        assert!(
            err_e.reason.contains(expected),
            "missing {expected} in {}",
            err_e.reason
        );
    }
}

#[test]
fn seed_marks_and_optional_aspect_round_trip() {
    let mut with_extras = wish();
    with_extras["seed"] = json!(42);
    with_extras["marks"] = json!([
        { "id": "heron", "what": "grey heron on left", "at": [120, 180, 340, 620] },
        { "id": "beak", "what": "warm spot on beak", "at": [280, 260] }
    ]);
    let brief = PictureBrief::from_map(&members(with_extras.clone())).unwrap();
    assert_eq!(brief.seed, Some(42));
    assert_eq!(brief.marks.len(), 2);
    assert_eq!(serde_json::to_value(&brief).unwrap(), with_extras);

    let mut no_aspect = wish();
    no_aspect.as_object_mut().unwrap().remove("aspect");
    let brief_no_aspect = PictureBrief::from_map(&members(no_aspect)).unwrap();
    assert_eq!(brief_no_aspect.aspect, None);
    assert_eq!(brief_no_aspect.ratio(), None);

    let edit = EditBrief::from_map(&members(edit_wish())).unwrap();
    assert_eq!(edit.aspect, None);
    assert_eq!(edit.min_width, None);

    // Explicit `null` on optional fields allowed by schema must also be accepted by `from_map`.
    let mut nulled_pic = wish();
    for k in ["look", "words", "aspect", "transparent", "seed"] {
        nulled_pic[k] = Value::Null;
    }
    assert!(valid(KIND_PICTURE, &nulled_pic));
    let parsed_pic = PictureBrief::from_map(&members(nulled_pic)).unwrap();
    assert_eq!(parsed_pic.look, None);
    assert_eq!(parsed_pic.words, None);
    assert_eq!(parsed_pic.aspect, None);
    assert_eq!(parsed_pic.transparent, None);
    assert_eq!(parsed_pic.seed, None);

    let mut nulled_edit = edit_wish();
    for k in [
        "keep",
        "look",
        "words",
        "aspect",
        "minWidth",
        "transparent",
        "seed",
    ] {
        nulled_edit[k] = Value::Null;
    }
    assert!(valid(KIND_EDIT, &nulled_edit));
    let parsed_edit = EditBrief::from_map(&members(nulled_edit)).unwrap();
    assert_eq!(parsed_edit.keep, None);
    assert_eq!(parsed_edit.min_width, None);
}
