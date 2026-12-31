use std::path::PathBuf;
use std::process::Command;

use cgs::kit::Generator;
use cgs::noun::{Declaration, Digest, OrderId};
use cgsi::Images;
use cgsi::brief::{self, KIND_EDIT, KIND_PICTURE};
use serde_json::{Value, json};

use crate::common::{draw, good, png};

fn cgsi_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_cgsi"))
}

fn temp_dir(label: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("cgsi-{label}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn skill_and_mistakes_meet_layout_and_examples_validate() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let skill_path = manifest_dir.join("skill/README.md");
    let skill = std::fs::read_to_string(&skill_path).unwrap();
    assert!(
        skill.lines().count() <= 140,
        "skill/README.md must stay <= 2 pages (got {} lines)",
        skill.lines().count()
    );

    // Extract every `### \`image.<kind>\` ... ```json ... ``` ` brief example.
    let mut examples: Vec<(String, Value)> = Vec::new();
    let mut current_kind: Option<String> = None;
    let mut lines = skill.lines().peekable();
    while let Some(line) = lines.next() {
        if let Some(rest) = line.strip_prefix("### `")
            && let Some(kind) = rest.split('`').next()
            && kind.starts_with("image.")
        {
            current_kind = Some(kind.to_owned());
        } else if line.trim() == "```json"
            && let Some(kind) = current_kind.take()
        {
            let mut body = String::new();
            for inner in lines.by_ref() {
                if inner.trim() == "```" {
                    break;
                }
                body.push_str(inner);
                body.push('\n');
            }
            let val: Value = serde_json::from_str(&body)
                .unwrap_or_else(|e| panic!("invalid JSON example for {kind}: {e}\n{body}"));
            examples.push((kind, val));
        }
    }
    assert_eq!(
        examples.len(),
        2,
        "expected one brief example per kind (image.picture, image.edit) in skill/README.md"
    );

    for (kind, brief_val) in examples {
        let schema = brief::schema_for(&kind).unwrap();
        let validator = jsonschema::validator_for(&schema).unwrap();
        assert!(
            validator.is_valid(&brief_val),
            "schema rejected skill example for {kind}: {brief_val}"
        );
        let map = brief_val.as_object().unwrap();
        if kind == KIND_PICTURE {
            brief::PictureBrief::from_map(map).unwrap();
        } else {
            brief::EditBrief::from_map(map).unwrap();
        }
    }

    let mistakes_path = manifest_dir.join("skill/mistakes.md");
    let mistakes_disk = std::fs::read_to_string(&mistakes_path).unwrap();
    let embedded = Images
        .mistakes()
        .unwrap()
        .expect("Images::mistakes() present");
    assert_eq!(embedded, mistakes_disk);
    let sections: Vec<&str> = mistakes_disk.split("\n## ").skip(1).collect();
    assert!(
        sections.len() >= 8,
        "expected at least 8 concrete visual mistakes, got {}",
        sections.len()
    );
    for section in sections {
        assert!(
            section.contains("what goes wrong")
                && section.contains("how to spot it")
                && section.contains("what to do"),
            "mistake section missing required fields:\n{section}"
        );
    }

    let readme = std::fs::read_to_string(manifest_dir.join("README.md")).unwrap();
    let json_start = readme.find("```json\n").expect("README.md json example") + "```json\n".len();
    let json_end = readme[json_start..].find("\n```").unwrap() + json_start;
    let readme_ord: cgs::noun::Order = serde_json::from_str(&readme[json_start..json_end]).unwrap();
    assert_eq!(readme_ord.kind, KIND_PICTURE);
    brief::PictureBrief::from_map(&readme_ord.brief).unwrap();
}

#[test]
fn cli_runs_declaration_schema_cai_flow_offer_and_pick() {
    let bin = cgsi_bin();
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));

    let help_out = Command::new(&bin).arg("--help").output().unwrap();
    assert!(help_out.status.success());
    let help_txt = String::from_utf8_lossy(&help_out.stderr);
    for cmd in [
        "declaration",
        "schema",
        "run",
        "offer",
        "pick",
        "list",
        "find",
        "conform",
    ] {
        assert!(
            help_txt.contains(cmd),
            "missing {cmd} in --help:\n{help_txt}"
        );
    }

    let schema_check = Command::new(&bin)
        .current_dir(&manifest_dir)
        .args(["schema", "--check"])
        .output()
        .unwrap();
    assert!(
        schema_check.status.success(),
        "schema --check failed: {}",
        String::from_utf8_lossy(&schema_check.stderr)
    );

    for kind in [KIND_PICTURE, KIND_EDIT] {
        let s_out = Command::new(&bin).args(["schema", kind]).output().unwrap();
        assert!(s_out.status.success());
        let schema: Value = serde_json::from_slice(&s_out.stdout).unwrap();
        assert!(schema.get("$schema").is_some());
    }

    let decl_out = Command::new(&bin).arg("declaration").output().unwrap();
    assert!(decl_out.status.success());
    let decl: Declaration = serde_json::from_slice(&decl_out.stdout).unwrap();
    decl.check().unwrap();
    assert_eq!(decl.letter, "i");
    assert_eq!(decl.kinds.len(), 2);

    let root = temp_dir("cli-e2e");
    let store = root.join("store");
    let cai_dir = root.join("cai");
    let door_path = root.join("door.json");
    std::fs::write(
        &door_path,
        json!({
            "contract": 1,
            "query": { "kind": KIND_PICTURE },
            "loading": { "piece": "cdsa", "commit": "1111111111111111111111111111111111111111" },
            "layers": [{ "kind": "own", "source": "cdsi", "commit": "2222222222222222222222222222222222222222" }],
            "pieces": [{ "piece": "cdsi", "commit": "2222222222222222222222222222222222222222" }],
            "rules": {},
            "provenance": {},
            "entries": {}
        })
        .to_string(),
    )
    .unwrap();

    let order_id = OrderId::mint().unwrap();
    let ord_path = root.join("order.json");
    std::fs::write(
        &ord_path,
        serde_json::to_string_pretty(&json!({
            "contract": 1,
            "order": order_id,
            "kind": KIND_PICTURE,
            "zone": "private",
            "work": "cli-heron",
            "rough": true,
            "candidates": 2,
            "pick": "person",
            "brief": {
                "title": "CLI Heron",
                "picture": "A grey heron wading in calm shallows.",
                "aspect": "4:5",
                "minWidth": 160,
                "alt": { "en": "A heron in calm shallows" },
                "rights": { "holder": "House", "license": "CC-BY-4.0", "territories": ["001"], "audience": "general" },
                "people": []
            },
            "requestedAt": "2027-01-04T09:00:00.000Z[Europe/Zurich]"
        }))
        .unwrap(),
    )
    .unwrap();

    // Candidate 1 then candidate 2: answer each request only after FileCai wrote request.json.
    for c in [1, 2] {
        let waiting = Command::new(&bin)
            .args([
                "run",
                "--order",
                ord_path.to_str().unwrap(),
                "--store",
                store.to_str().unwrap(),
                "--door",
                door_path.to_str().unwrap(),
                "--cai",
                cai_dir.to_str().unwrap(),
            ])
            .output()
            .unwrap();
        assert!(
            !waiting.status.success(),
            "expected waiting exit for candidate {c}"
        );

        let key = format!("{order_id}.c{c}.1");
        assert!(
            cai_dir.join(&key).join("request.json").is_file(),
            "missing request.json for {key}"
        );
        let out_dir = cai_dir.join(&key).join("out");
        std::fs::create_dir_all(&out_dir).unwrap();
        let img = if c == 1 {
            good()
        } else {
            png(&draw(200, 250, |x, y| {
                [(x * 7 % 180) as u8 + 30, (y * 11 % 170) as u8 + 30, 90, 255]
            }))
        };
        std::fs::write(out_dir.join("picture.png"), &img).unwrap();
        std::fs::write(
            out_dir.join("result.json"),
            json!({
                "version": 1,
                "order_id": order_id.to_string(),
                "slice_id": order_id.to_string(),
                "request_id": key,
                "job_id": format!("job-c{c}"),
                "execution": "completed",
                "failure_class": "none",
                "maker": "m",
                "model": format!("m-{c}"),
                "session_id": format!("s-{c}"),
                "outputs": [{
                    "path": "picture.png",
                    "sha256": Digest::of(&img).hex(),
                    "media_type": "image/png",
                    "size": img.len(),
                    "width": 200,
                    "height": 250
                }],
                "usage": {}
            })
            .to_string(),
        )
        .unwrap();
    }

    let made_wait = Command::new(&bin)
        .args([
            "run",
            "--order",
            ord_path.to_str().unwrap(),
            "--store",
            store.to_str().unwrap(),
            "--door",
            door_path.to_str().unwrap(),
            "--cai",
            cai_dir.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        made_wait.status.success(),
        "run resume failed: {}",
        String::from_utf8_lossy(&made_wait.stderr)
    );

    let offer_out = Command::new(&bin)
        .args([
            "offer",
            "--store",
            store.to_str().unwrap(),
            "--json",
            "cli-heron",
        ])
        .output()
        .unwrap();
    assert!(offer_out.status.success());
    let offer_json: Value = serde_json::from_slice(&offer_out.stdout).unwrap();
    assert_eq!(offer_json["candidates"].as_array().unwrap().len(), 2);

    let pick_out = Command::new(&bin)
        .args([
            "pick",
            "--store",
            store.to_str().unwrap(),
            "--choose",
            "a",
            "--by",
            "ada",
            "--note",
            "Clear reflection",
            "cli-heron",
        ])
        .output()
        .unwrap();
    assert!(
        pick_out.status.success(),
        "pick failed: {}",
        String::from_utf8_lossy(&pick_out.stderr)
    );

    let find_out = Command::new(&bin)
        .args(["find", "--store", store.to_str().unwrap(), "Heron"])
        .output()
        .unwrap();
    assert!(find_out.status.success());
    assert!(String::from_utf8_lossy(&find_out.stdout).contains("cli-heron"));
}

#[test]
fn version_flags_reach_run_generator() {
    for cmd in ["run", "declaration", "--version", "-V"] {
        assert!(cgs::cli::is_generator_command(cmd), "{cmd}");
    }
    for cmd in ["info", "schema", "check", ""] {
        assert!(!cgs::cli::is_generator_command(cmd), "{cmd}");
    }

    let bin = cgsi_bin();
    for flag in ["--version", "-V"] {
        let out = Command::new(&bin).arg(flag).output().unwrap();
        assert!(
            out.status.success(),
            "{flag} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let stdout = String::from_utf8(out.stdout).unwrap();
        assert!(
            stdout.starts_with(&format!("cgsi {}", env!("CARGO_PKG_VERSION"))),
            "unexpected {flag} output: {stdout:?}"
        );
        assert!(out.stderr.is_empty());

        let bad = Command::new(&bin).args([flag, "extra"]).output().unwrap();
        assert_eq!(bad.status.code(), Some(2), "{flag} extra");
    }

    let unknown = Command::new(&bin).arg("no-such-cmd").output().unwrap();
    assert_eq!(unknown.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&unknown.stderr).contains("--version | -V"));
}
