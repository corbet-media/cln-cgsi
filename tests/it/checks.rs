//! Every check has a picture, made by code, that must fail it, and the pictures it must not
//! mistake for that, plus `cdsq` check answering and unproven preservation.

use std::collections::BTreeMap;
use std::path::PathBuf;

use cgs::cal::convention::agent::{Context, IdempotencyKey};
use cgs::cal::convention::envelope::{Actor, Cause};
use cgs::cal::convention::external::External;
use cgs::door::FileDoor;
use cgs::kit::Env;
use cgs::models::{Execution, ModelAnswer, ModelFile, ModelRequest, Models};
use cgs::noun::{Order, OrderId};
use cgs::sink::MemorySink;
use cgs::store::{FsStore, OrderState};
use cgsi::Images;
use cgsi::brief::Brief;
use cgsi::checks::{CHECKS, judge};
use cgsi::measure::lab_metrics;
use image::ImageFormat;
use serde_json::{Map, json};

use crate::common::{brief, busy, draw, encode, good, png, wish};

const PNG: &str = "image/png";

fn check(id: &str, bytes: &[u8]) -> Result<(), String> {
    judge(id, bytes, PNG, &brief())
}

fn see_through() -> Brief {
    Brief {
        transparent: Some(true),
        ..brief()
    }
}

#[test]
fn the_good_picture_passes_every_check_in_all_three_types() {
    let picture = draw(200, 250, busy);
    for (format, media_type) in [
        (ImageFormat::Png, "image/png"),
        (ImageFormat::Jpeg, "image/jpeg"),
        (ImageFormat::WebP, "image/webp"),
    ] {
        let bytes = encode(&picture, format);
        for (id, _) in CHECKS {
            assert_eq!(
                judge(id, &bytes, media_type, &brief()),
                Ok(()),
                "{id} {media_type}"
            );
        }
    }
}

#[test]
fn format_fails_a_cut_file_a_wrong_name_and_another_type() {
    let picture = draw(200, 250, busy);
    for format in [ImageFormat::Png, ImageFormat::Jpeg, ImageFormat::WebP] {
        let bytes = encode(&picture, format);
        let cut = &bytes[..bytes.len() - 4];
        assert!(check("i.format", cut).is_err(), "{format:?}");
    }
    assert!(judge("i.format", &good(), "image/jpeg", &brief()).is_err());
    assert!(check("i.format", b"GIF89a, or so it says").is_err());

    // A JPEG with an embedded thumbnail marker (FF D9 inside APP1), cut off before its real end.
    let jpeg = encode(&picture, ImageFormat::Jpeg);
    let mut with_thumb = Vec::from(&jpeg[..2]);
    with_thumb.extend_from_slice(&[0xFF, 0xE1, 0x00, 0x06, 0xFF, 0xD8, 0xFF, 0xD9]);
    with_thumb.extend_from_slice(&jpeg[2..jpeg.len() - 4]);
    assert!(judge("i.format", &with_thumb, "image/jpeg", &brief()).is_err());

    // An animated PNG (acTL chunk after the 8-byte header).
    let base = good();
    let mut apng = Vec::from(&base[..8]);
    apng.extend_from_slice(&8_u32.to_be_bytes());
    apng.extend_from_slice(b"acTL");
    apng.extend_from_slice(&[0; 12]);
    apng.extend_from_slice(&base[8..]);
    assert!(check("i.format", &apng).is_err());

    // A WebP with an ANIM chunk, and one whose trailing chunk runs past the RIFF end.
    let webp = encode(&picture, ImageFormat::WebP);
    let mut anim = Vec::from(&webp[..12]);
    anim.extend_from_slice(b"ANIM");
    anim.extend_from_slice(&6_u32.to_le_bytes());
    anim.extend_from_slice(&[0; 6]);
    anim.extend_from_slice(&webp[12..]);
    let riff_len = (anim.len() - 8) as u32;
    anim[4..8].copy_from_slice(&riff_len.to_le_bytes());
    assert!(judge("i.format", &anim, "image/webp", &brief()).is_err());

    let mut overrun = webp;
    overrun.extend_from_slice(b"EXIF");
    overrun.extend_from_slice(&40_u32.to_le_bytes());
    overrun.extend_from_slice(&[0; 4]);
    let riff_len = (overrun.len() - 8) as u32;
    overrun[4..8].copy_from_slice(&riff_len.to_le_bytes());
    assert!(judge("i.format", &overrun, "image/webp", &brief()).is_err());
}

#[test]
fn shape_fails_the_wrong_shape_and_too_few_pixels() {
    let square = png(&draw(200, 200, busy));
    assert!(check("i.shape", &square).is_err());
    let small = png(&draw(120, 150, busy));
    assert!(check("i.shape", &small).is_err());
    // Two percent off still passes.
    let nearly = png(&draw(204, 250, busy));
    assert_eq!(check("i.shape", &nearly), Ok(()));
}

#[test]
fn empty_fails_one_colour_and_nearly_black_or_white() {
    let flat = png(&draw(200, 250, |_, _| [40, 90, 160, 255]));
    assert!(check("i.empty", &flat).is_err());
    let black = png(&draw(200, 250, |x, y| {
        let v = if (x + y) % 7 == 0 { 9 } else { 0 };
        [v, v, v, 255]
    }));
    // Within one colour's slack, and also nearly black with a bright speck.
    assert!(check("i.empty", &black).is_err());
    let nearly_black = png(&draw(200, 250, |x, y| {
        let v = if x == 3 && y < 100 { 250 } else { 4 };
        [v, v, v, 255]
    }));
    assert!(
        check("i.empty", &nearly_black)
            .unwrap_err()
            .contains("black")
    );
    let white = png(&draw(200, 250, |x, y| {
        let v = if x == 3 && y < 100 { 0 } else { 253 };
        [v, v, v, 255]
    }));
    assert!(check("i.empty", &white).unwrap_err().contains("white"));
    let white_with_clear_corner = png(&draw(200, 250, |x, y| {
        if (x, y) == (0, 0) {
            [0, 0, 0, 0]
        } else {
            [253, 253, 253, 255]
        }
    }));
    assert!(
        check("i.empty", &white_with_clear_corner)
            .unwrap_err()
            .contains("white")
    );
    let clear = png(&draw(200, 250, |_, _| [200, 10, 10, 0]));
    assert!(check("i.empty", &clear).is_err());
    for shade in [0_u8, 255] {
        let logo = png(&draw(200, 250, |x, y| {
            let inside = (60..140).contains(&x) && (80..170).contains(&y);
            [shade, shade, shade, if inside { 255 } else { 0 }]
        }));
        assert_eq!(check("i.empty", &logo), Ok(()));
    }
}

#[test]
fn border_fails_a_squeezed_picture() {
    let letterbox = draw(200, 250, |x, y| {
        if (40..210).contains(&y) {
            busy(x, y)
        } else {
            [0, 0, 0, 255]
        }
    });
    let pillarbox = draw(200, 250, |x, y| {
        if (30..170).contains(&x) {
            busy(x, y)
        } else {
            [255, 255, 255, 255]
        }
    });
    for picture in [letterbox, pillarbox] {
        for format in [ImageFormat::Png, ImageFormat::Jpeg] {
            let bytes = encode(&picture, format);
            assert!(
                judge("i.border", &bytes, PNG, &brief()).is_err(),
                "{format:?}"
            );
        }
    }
}

#[test]
fn border_passes_a_subject_on_a_plain_ground() {
    let ground = [255, 255, 255, 255];
    let round = draw(200, 250, |x, y| {
        let (dx, dy) = (i64::from(x) - 100, i64::from(y) - 125);
        if dx * dx + dy * dy < 60 * 60 {
            busy(x, y)
        } else {
            ground
        }
    });
    // A box with a straight top, which still leaves ground at its sides.
    let boxed = draw(200, 250, |x, y| {
        let inside = (20..180).contains(&x) && (60..250).contains(&y);
        if inside { busy(x, y) } else { ground }
    });
    for picture in [round, boxed] {
        assert_eq!(check("i.border", &png(&picture)), Ok(()));
    }
}

#[test]
fn transparent_wants_a_clear_corner_only_when_ordered() {
    let cut_out = png(&draw(200, 250, |x, y| {
        let mut pixel = busy(x, y);
        if x < 20 {
            pixel[3] = 0;
        }
        pixel
    }));
    let semi = png(&draw(200, 250, |x, y| {
        let mut pixel = busy(x, y);
        if x < 20 {
            pixel[3] = 128;
        }
        pixel
    }));
    let see_through = see_through();
    assert_eq!(judge("i.transparent", &cut_out, PNG, &see_through), Ok(()));
    assert!(judge("i.transparent", &good(), PNG, &see_through).is_err());
    assert!(check("i.transparent", &cut_out).is_err());
    assert!(check("i.transparent", &semi).is_err());
    assert_eq!(check("i.transparent", &good()), Ok(()));
}

#[test]
fn light_key_saturation_and_contrast_measure_cielab_pixels() {
    let dark_low_sat_low_contrast = draw(200, 250, |x, y| {
        let v = 18 + ((x + y) % 12) as u8;
        [v, v, v, 255]
    });
    let bright_vivid_high_contrast = draw(200, 250, |_x, y| {
        if y < 125 {
            [245, 240, 20, 255]
        } else {
            [20, 20, 220, 255]
        }
    });
    let mid_grey = draw(200, 250, |x, y| {
        let v = 110 + ((x + y) % 20) as u8;
        [v, v, v, 255]
    });

    let m_dark = lab_metrics(&dark_low_sat_low_contrast);
    assert!(m_dark.median_l < 35.0, "median_l={}", m_dark.median_l);
    assert!(m_dark.chroma_max <= 2.0, "chroma_max={}", m_dark.chroma_max);
    assert!(m_dark.l_span < 25.0, "l_span={}", m_dark.l_span);

    let m_vivid = lab_metrics(&bright_vivid_high_contrast);
    assert!(
        m_vivid.chroma_p90 > 40.0,
        "chroma_p90={}",
        m_vivid.chroma_p90
    );
    assert!(m_vivid.l_span > 55.0, "l_span={}", m_vivid.l_span);

    let m_mid = lab_metrics(&mid_grey);
    assert!((35.0..=65.0).contains(&m_mid.median_l));
}

#[test]
fn cdsq_checks_are_answered_where_code_can_and_stay_unproven_otherwise() {
    struct StaticModel(Vec<u8>);
    impl Models for StaticModel {
        fn exchange(&self) -> String {
            "static".to_owned()
        }
        fn call(&self, _: &ModelRequest) -> cgs::Result<Option<ModelAnswer>> {
            Ok(Some(ModelAnswer {
                job_id: "job-cdsq".to_owned(),
                execution: Execution::Completed,
                failure_class: "none".to_owned(),
                retry_after: None,
                maker: Some("maker".to_owned()),
                model: Some("model-1".to_owned()),
                files: vec![ModelFile {
                    bytes: self.0.clone(),
                    media_type: Some("image/png".to_owned()),
                    width: None,
                    height: None,
                    duration_ms: None,
                    seed: None,
                }],
                usage: Map::new(),
                cost: None,
                execution_reason: None,
            }))
        }
    }

    let tmp =
        PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("cdsq-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let store_dir = tmp.join("store");
    let cdsq_dir = tmp.join("cdsq");
    std::fs::create_dir_all(cdsq_dir.join("checks")).unwrap();
    std::fs::copy(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/it/fixtures/cdsq/checks/image.toml"),
        cdsq_dir.join("checks/image.toml"),
    )
    .unwrap();

    let bundle_path = tmp.join("bundle.json");
    let bundle = json!({
        "contract": 1,
        "query": { "kind": "image.picture" },
        "loading": { "piece": "cdsa", "commit": "1111111111111111111111111111111111111111" },
        "layers": [{ "kind": "own", "source": "cdsi", "commit": "2222222222222222222222222222222222222222" }],
        "pieces": [{ "piece": "cdsi", "commit": "2222222222222222222222222222222222222222" }],
        "entries": {
            "image": {
                "piece": "cdsi",
                "commit": "2222222222222222222222222222222222222222",
                "digest": "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                "asked": "mono-low",
                "resolved": "mono-low",
                "about": "Dark monochrome",
                "state": "agreed",
                "fields": [
                    { "id": "light-key", "value": "low-key", "level": "mono-low", "about": "light-key" },
                    { "id": "saturation", "value": "none", "level": "mono-low", "about": "saturation" },
                    { "id": "contrast", "value": "high", "level": "mono-low", "about": "contrast" },
                    { "id": "aspect", "value": "4:5", "level": "mono-low", "about": "aspect" },
                    { "id": "medium", "value": "photograph", "level": "mono-low", "about": "medium" }
                ],
                "words": [],
                "examples": []
            }
        }
    });
    std::fs::write(&bundle_path, bundle.to_string()).unwrap();

    // High-contrast dark greyscale image passes light-key=low-key, saturation=none, contrast=high, aspect=4:5.
    let good_mono = png(&draw(200, 250, |x, y| {
        let dx = x as i32 - 100;
        let dy = y as i32 - 125;
        let v = if dx * dx + dy * dy <= 42 * 42 {
            245
        } else {
            12 + ((x * 7 + y * 5) % 24) as u8
        };
        [v, v, v, 255]
    }));
    // Colourful bright image fails i.light_key, i.saturation, i.contrast.
    let bad_vivid = png(&draw(200, 250, |x, _y| {
        if x % 2 == 0 {
            [240, 230, 30, 255]
        } else {
            [200, 210, 40, 255]
        }
    }));

    let order: Order = serde_json::from_value(json!({
        "contract": 1,
        "order": OrderId::mint().unwrap(),
        "kind": cgsi::KIND,
        "zone": "private",
        "entries": { "image": "mono-low" },
        "brief": wish(),
        "requestedAt": "2027-01-04T09:00:00.000Z[Europe/Zurich]"
    }))
    .unwrap();

    let store = FsStore::new(&store_dir);
    let sink = MemorySink::default();
    let door = FileDoor::new(&bundle_path);

    let bad_key = format!("cdsq/{}/bad", order.order);
    let mut bad_env = Env::new(
        &store,
        &sink,
        &door,
        Context {
            actor: Actor::rule("cgs.i.test"),
            cause: Cause::Outside(External::new("test", "cdsq", &bad_key).unwrap()),
            run: None,
            key: IdempotencyKey::new(&bad_key).unwrap(),
        },
    );
    let bad_models = StaticModel(bad_vivid);
    bad_env.models = Some(&bad_models);
    bad_env.cdsq = Some(cdsq_dir.clone());

    let mut bad_order = order.clone();
    bad_order.order = OrderId::mint().unwrap();
    bad_order.limits.rounds = Some(1);
    let ab = cgs::kit::run(&Images, &bad_order, &bad_env).unwrap();
    assert_eq!(ab.state, OrderState::Abandoned);
    let codes: BTreeMap<_, _> = ab.reasons.iter().map(|r| (r.code, r.cause)).collect();
    assert!(!codes.is_empty(), "expected cdsq style failures");

    let ok_key = format!("cdsq/{}/ok", order.order);
    let mut ok_env = Env::new(
        &store,
        &sink,
        &door,
        Context {
            actor: Actor::rule("cgs.i.test"),
            cause: Cause::Outside(External::new("test", "cdsq", &ok_key).unwrap()),
            run: None,
            key: IdempotencyKey::new(&ok_key).unwrap(),
        },
    );
    let ok_models = StaticModel(good_mono);
    ok_env.models = Some(&ok_models);
    ok_env.cdsq = Some(cdsq_dir.clone());

    let ok = cgs::kit::run(&Images, &order, &ok_env).unwrap();
    assert_eq!(ok.state, OrderState::Made);
    let unproven_ids: Vec<&str> = ok
        .unproven_checks
        .iter()
        .map(|u| u.check.as_str())
        .collect();
    assert!(!unproven_ids.contains(&"cdsq.image.light-key"));
    assert!(!unproven_ids.contains(&"cdsq.image.saturation"));
    assert!(!unproven_ids.contains(&"cdsq.image.contrast"));
    assert!(!unproven_ids.contains(&"cdsq.image.aspect"));
    assert!(unproven_ids.contains(&"cdsq.image.medium"));
    assert!(unproven_ids.contains(&"cdsq.image.whole.image.clipping"));
    assert!(unproven_ids.contains(&"cdsq.image.whole.colour.lit_albedo"));

    // An image 1.5% off 4:5 (203x250) passes i.shape (+/-2%) while cdsq.image.aspect (+/-1%)
    // rejects it directly; through kit::run, cgsi cuts 203x250 -> 200x250 so cdsq.image.aspect passes.
    let aspect_off = png(&draw(203, 250, |x, y| {
        let dx = x as i32 - 101;
        let dy = y as i32 - 125;
        let v = if dx * dx + dy * dy <= 42 * 42 {
            245
        } else {
            12 + ((x * 7 + y * 5) % 24) as u8
        };
        [v, v, v, 255]
    }));
    assert_eq!(judge("i.shape", &aspect_off, PNG, &brief()), Ok(()));
    let mut style_45 =
        cgsi::style::ResolvedStyle::from_entries(&BTreeMap::new(), Some("4:5"), None, false, None)
            .unwrap();
    style_45.aspect = Some("4:5".to_owned());
    let entry_checks = cgs::descriptions::load_checks_for(&cdsq_dir, "image").unwrap();
    let ec_res = cgsi::checks::evaluate_offered_entry_checks(
        &entry_checks,
        &[cgs::kit::MadeOutput {
            role: "picture".to_owned(),
            bytes: aspect_off.clone(),
            media_type: PNG.to_owned(),
            pixels: None,
            duration_ms: None,
        }],
        &style_45,
    );
    assert!(
        matches!(ec_res[0].finding, cgs::kit::Finding::Faults(_)),
        "expected cdsq.image.aspect +/-1% fault on 203x250, got {:?}",
        ec_res[0].finding
    );

    let mut off_aspect_order = order.clone();
    off_aspect_order.order = OrderId::mint().unwrap();
    off_aspect_order.limits.rounds = Some(1);
    let off_key = format!("cdsq/{}/aspect-off", off_aspect_order.order);
    let off_store = FsStore::new(tmp.join("off-store"));
    let mut off_env = Env::new(
        &off_store,
        &sink,
        &door,
        Context {
            actor: Actor::rule("cgs.i.test"),
            cause: Cause::Outside(External::new("test", "cdsq", &off_key).unwrap()),
            run: None,
            key: IdempotencyKey::new(&off_key).unwrap(),
        },
    );
    let off_models = StaticModel(aspect_off);
    off_env.models = Some(&off_models);
    off_env.cdsq = Some(cdsq_dir.clone());
    let aspect_cropped = cgs::kit::run(&Images, &off_aspect_order, &off_env).unwrap();
    assert_eq!(aspect_cropped.state, OrderState::Made);
    assert!(
        !aspect_cropped
            .unproven_checks
            .iter()
            .any(|u| u.check == "cdsq.image.aspect")
    );

    // Unrecognized light-key must report cdsq.image.light-key as unproven, never passed.
    let custom_bundle = json!({
        "contract": 1,
        "query": { "kind": "image.picture" },
        "loading": { "piece": "cdsa", "commit": "1111111111111111111111111111111111111111" },
        "layers": [{ "kind": "own", "source": "cdsi", "commit": "2222222222222222222222222222222222222222" }],
        "pieces": [{ "piece": "cdsi", "commit": "2222222222222222222222222222222222222222" }],
        "entries": {
            "image": {
                "piece": "cdsi",
                "commit": "2222222222222222222222222222222222222222",
                "digest": "sha256:cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc",
                "asked": "custom-key",
                "resolved": "custom-key",
                "about": "Custom key",
                "state": "agreed",
                "fields": [
                    { "id": "light-key", "value": "custom-chiaroscuro", "level": "custom-key", "about": "light-key" }
                ],
                "words": [],
                "examples": []
            }
        }
    });
    let custom_bundle_path = tmp.join("custom-bundle.json");
    std::fs::write(&custom_bundle_path, custom_bundle.to_string()).unwrap();
    let custom_door = FileDoor::new(&custom_bundle_path);
    let custom_order: Order = serde_json::from_value(json!({
        "contract": 1,
        "order": OrderId::mint().unwrap(),
        "kind": cgsi::KIND,
        "zone": "private",
        "entries": { "image": "custom-key" },
        "brief": wish(),
        "requestedAt": "2027-01-04T09:00:00.000Z[Europe/Zurich]"
    }))
    .unwrap();
    let custom_key = format!("cdsq/{}/custom", custom_order.order);
    let mut custom_env = Env::new(
        &store,
        &sink,
        &custom_door,
        Context {
            actor: Actor::rule("cgs.i.test"),
            cause: Cause::Outside(External::new("test", "cdsq", &custom_key).unwrap()),
            run: None,
            key: IdempotencyKey::new(&custom_key).unwrap(),
        },
    );
    let custom_models = StaticModel(good());
    custom_env.models = Some(&custom_models);
    custom_env.cdsq = Some(cdsq_dir.clone());
    let custom_out = cgs::kit::run(&Images, &custom_order, &custom_env).unwrap();
    assert_eq!(custom_out.state, OrderState::Made);
    assert!(
        custom_out
            .unproven_checks
            .iter()
            .any(|u| u.check == "cdsq.image.light-key"),
        "unrecognized light-key must keep cdsq.image.light-key unproven"
    );
}

#[test]
fn per_band_style_checks_fail_individually_and_pass_when_matched() {
    struct StaticModel(Vec<u8>);
    impl Models for StaticModel {
        fn exchange(&self) -> String {
            "static-bands".to_owned()
        }
        fn call(&self, _: &ModelRequest) -> cgs::Result<Option<ModelAnswer>> {
            Ok(Some(ModelAnswer {
                job_id: "job-band".to_owned(),
                execution: Execution::Completed,
                failure_class: "none".to_owned(),
                retry_after: None,
                maker: Some("maker".to_owned()),
                model: Some("model-1".to_owned()),
                files: vec![ModelFile {
                    bytes: self.0.clone(),
                    media_type: Some("image/png".to_owned()),
                    width: None,
                    height: None,
                    duration_ms: None,
                    seed: None,
                }],
                usage: Map::new(),
                cost: None,
                execution_reason: None,
            }))
        }
    }

    let tmp =
        PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("bands-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    let sink = MemorySink::default();

    let dark_mono_low_contrast = png(&draw(200, 250, |x, y| {
        let v = 14 + ((x + y) % 14) as u8;
        [v, v, v, 255]
    }));
    let bright_mono_low_contrast = png(&draw(200, 250, |x, y| {
        let v = 220 + ((x + y) % 14) as u8;
        [v, v, v, 255]
    }));
    let mid_grey_low_contrast = png(&draw(200, 250, |x, y| {
        let v = 115 + ((x + y) % 14) as u8;
        [v, v, v, 255]
    }));
    let mid_grey_muted_colour = png(&draw(200, 250, |x, y| {
        let d = ((x + y) % 12) as u8;
        [130 + d, 118, 108, 255]
    }));
    let vivid_high_contrast = png(&draw(200, 250, |_x, y| {
        if y < 125 {
            [250, 245, 15, 255]
        } else {
            [12, 12, 18, 255]
        }
    }));
    let mid_split_bw = png(&draw(200, 250, |x, y| {
        let dx = x as i32 - 100;
        let dy = y as i32 - 125;
        let v = if dx * dx + dy * dy <= 55 * 55 {
            195
        } else {
            95 + ((x + y) % 14) as u8
        };
        [v, v, v, 255]
    }));

    use cgs::reason::ReasonCode;
    type BandCase<'a> = (&'a str, &'a str, ReasonCode, &'a [u8], &'a [u8]);
    let cases: &[BandCase<'_>] = &[
        // (field, value, expected_reason_code, failing_png, passing_png)
        (
            "light-key",
            "high-key",
            ReasonCode::OffStyle,
            &dark_mono_low_contrast,
            &bright_mono_low_contrast,
        ),
        (
            "light-key",
            "mid-key",
            ReasonCode::OffStyle,
            &dark_mono_low_contrast,
            &mid_grey_low_contrast,
        ),
        (
            "light-key",
            "low-key",
            ReasonCode::OffStyle,
            &bright_mono_low_contrast,
            &dark_mono_low_contrast,
        ),
        (
            "saturation",
            "none",
            ReasonCode::Palette,
            &vivid_high_contrast,
            &mid_grey_low_contrast,
        ),
        (
            "saturation",
            "low",
            ReasonCode::Palette,
            &vivid_high_contrast,
            &mid_grey_muted_colour,
        ),
        (
            "saturation",
            "normal",
            ReasonCode::Palette,
            &mid_grey_low_contrast,
            &mid_grey_muted_colour,
        ),
        (
            "saturation",
            "high",
            ReasonCode::Palette,
            &mid_grey_muted_colour,
            &vivid_high_contrast,
        ),
        (
            "contrast",
            "low",
            ReasonCode::Contrast,
            &vivid_high_contrast,
            &mid_grey_low_contrast,
        ),
        (
            "contrast",
            "normal",
            ReasonCode::Contrast,
            &dark_mono_low_contrast,
            &mid_split_bw,
        ),
        (
            "contrast",
            "high",
            ReasonCode::Contrast,
            &mid_grey_low_contrast,
            &vivid_high_contrast,
        ),
    ];

    for (idx, &(field, value, reason_code, fail_bytes, pass_bytes)) in cases.iter().enumerate() {
        // A store for each case: these bundles differ under one and the same commit, which a real `cds`
        // never does, and a work made for one of them would be handed out for the next.
        let store = FsStore::new(tmp.join(format!("store-{idx}")));
        let bundle_path = tmp.join(format!("bundle-{idx}.json"));
        let bundle = json!({
            "contract": 1,
            "query": { "kind": "image.picture" },
            "loading": { "piece": "cdsa", "commit": "1111111111111111111111111111111111111111" },
            "layers": [{ "kind": "own", "source": "cdsi", "commit": "2222222222222222222222222222222222222222" }],
            "pieces": [{ "piece": "cdsi", "commit": "2222222222222222222222222222222222222222" }],
            "entries": {
                "image": {
                    "piece": "cdsi",
                    "commit": "2222222222222222222222222222222222222222",
                    "digest": "sha256:dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd",
                    "asked": value,
                    "resolved": value,
                    "about": field,
                    "state": "agreed",
                    "fields": [{ "id": field, "value": value, "level": value, "about": field }],
                    "words": [],
                    "examples": []
                }
            }
        });
        std::fs::write(&bundle_path, bundle.to_string()).unwrap();
        let door = FileDoor::new(&bundle_path);

        let mut fail_ord: Order = serde_json::from_value(json!({
            "contract": 1,
            "order": OrderId::mint().unwrap(),
            "kind": cgsi::KIND,
            "zone": "private",
            "entries": { "image": value },
            "limits": { "rounds": 1 },
            "brief": wish(),
            "requestedAt": "2027-01-04T09:00:00.000Z[Europe/Zurich]"
        }))
        .unwrap();
        let mut env_fail = Env::new(
            &store,
            &sink,
            &door,
            Context {
                actor: Actor::rule("cgs.i.test"),
                cause: Cause::Outside(External::new("test", "band", &format!("f-{idx}")).unwrap()),
                run: None,
                key: IdempotencyKey::new(&format!("band/fail/{idx}")).unwrap(),
            },
        );
        let fail_models = StaticModel(fail_bytes.to_vec());
        env_fail.models = Some(&fail_models);
        let failed = cgs::kit::run(&Images, &fail_ord, &env_fail).unwrap();
        assert_eq!(failed.state, OrderState::Abandoned, "{field}={value}");
        assert!(
            failed.reasons.iter().any(|r| r.code == reason_code),
            "expected {reason_code:?} failure for {field}={value}, got {:?}",
            failed.reasons
        );

        fail_ord.order = OrderId::mint().unwrap();
        let mut env_pass = Env::new(
            &store,
            &sink,
            &door,
            Context {
                actor: Actor::rule("cgs.i.test"),
                cause: Cause::Outside(External::new("test", "band", &format!("p-{idx}")).unwrap()),
                run: None,
                key: IdempotencyKey::new(&format!("band/pass/{idx}")).unwrap(),
            },
        );
        let pass_models = StaticModel(pass_bytes.to_vec());
        env_pass.models = Some(&pass_models);
        let passed = cgs::kit::run(&Images, &fail_ord, &env_pass).unwrap();
        assert_eq!(
            passed.state,
            OrderState::Made,
            "expected pass for {field}={value}: {:?}",
            passed.reasons
        );
    }
}
