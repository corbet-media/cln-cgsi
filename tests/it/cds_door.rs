use std::path::PathBuf;
use std::process::Command;

use cgs::cal::convention::agent::{Context, IdempotencyKey};
use cgs::cal::convention::envelope::{Actor, Cause};
use cgs::cal::convention::external::External;
use cgs::door::{Bundle, CommandDoor};
use cgs::kit::Env;
use cgs::models::{Execution, ModelAnswer, ModelFile, ModelRequest, Models};
use cgs::noun::{Order, OrderId};
use cgs::sink::MemorySink;
use cgs::store::{FsStore, OrderState};
use cgsi::Images;
use cgsi::brief::{KIND_EDIT, KIND_PICTURE};
use serde_json::{Map, json};

use crate::common::good;

struct StubModels(Vec<u8>);

impl Models for StubModels {
    fn exchange(&self) -> String {
        "stub-cds-door".to_owned()
    }

    fn call(&self, _: &ModelRequest) -> cgs::Result<Option<ModelAnswer>> {
        Ok(Some(ModelAnswer {
            job_id: "job-real-cds-door".to_owned(),
            execution: Execution::Completed,
            failure_class: "none".to_owned(),
            retry_after: None,
            maker: Some("stub".to_owned()),
            model: Some("stub-v1".to_owned()),
            files: vec![ModelFile {
                bytes: self.0.clone(),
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

#[test]
#[ignore = "requires live cds binary (CDS_DOOR_BIN) and CDS_PIECES_DIR"]
fn real_cds_door_for_image_picture_and_image_edit() {
    let door_path = PathBuf::from(
        std::env::var_os("CDS_DOOR_BIN")
            .expect("CDS_DOOR_BIN must be set to run ignored real_cds_door test"),
    );
    let pieces_path = PathBuf::from(
        std::env::var_os("CDS_PIECES_DIR")
            .expect("CDS_PIECES_DIR must be set to run ignored real_cds_door test"),
    );
    assert!(
        door_path.is_file(),
        "CDS_DOOR_BIN does not exist: {}",
        door_path.display()
    );
    assert!(
        pieces_path.is_dir(),
        "CDS_PIECES_DIR does not exist: {}",
        pieces_path.display()
    );

    for kind in [KIND_PICTURE, KIND_EDIT] {
        let out = Command::new(&door_path)
            .args(["door", "--kind", kind, "--pieces"])
            .arg(&pieces_path)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "cds door --kind {kind} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        Bundle::from_json(&out.stdout)
            .unwrap_or_else(|e| panic!("cds door --kind {kind} invalid JSON bundle: {e}"));
    }

    let tmp = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("cgsi-real-cds-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let store = FsStore::new(tmp.join("store"));
    let sink = MemorySink::default();
    let door = CommandDoor::new(&door_path).with_pieces(&pieces_path);
    let models = StubModels(good());

    let pic_order: Order = serde_json::from_value(json!({
        "contract": 1,
        "order": OrderId::mint().unwrap(),
        "kind": KIND_PICTURE,
        "zone": "private",
        "brief": {
            "title": "Real door check for image.picture",
            "picture": "A grey heron standing in calm shallow water.",
            "aspect": "4:5",
            "minWidth": 160,
            "alt": { "en": "A heron in shallow water" },
            "rights": {
                "holder": "The test",
                "license": "LicenseRef-Test",
                "territories": ["001"],
                "audience": "general"
            },
            "people": []
        },
        "requestedAt": "2027-01-04T09:00:00.000Z[Europe/Zurich]"
    }))
    .unwrap();
    let mut env_pic = Env::new(
        &store,
        &sink,
        &door,
        Context {
            actor: Actor::rule("cgs.i.test"),
            cause: Cause::Outside(External::new("test", "cds-door", "pic").unwrap()),
            run: None,
            key: IdempotencyKey::new("real-cds/pic").unwrap(),
        },
    );
    env_pic.models = Some(&models);
    let made_pic = cgs::kit::run(&Images, &pic_order, &env_pic).unwrap();
    assert_eq!(made_pic.state, OrderState::Made);

    let pic_ref = made_pic.creations[0];
    let edit_order: Order = serde_json::from_value(json!({
        "contract": 1,
        "order": OrderId::mint().unwrap(),
        "kind": KIND_EDIT,
        "zone": "private",
        "inputs": [{
            "role": "source",
            "creation": pic_ref.creation,
            "version": pic_ref.version
        }],
        "brief": {
            "title": "Real door check for image.edit",
            "change": "Add thin morning mist above the water.",
            "alt": { "en": "A heron in shallow water with morning mist" },
            "rights": {
                "holder": "The test",
                "license": "LicenseRef-Test",
                "territories": ["001"],
                "audience": "general"
            },
            "people": []
        },
        "requestedAt": "2027-01-04T09:01:00.000Z[Europe/Zurich]"
    }))
    .unwrap();
    let mut env_edit = Env::new(
        &store,
        &sink,
        &door,
        Context {
            actor: Actor::rule("cgs.i.test"),
            cause: Cause::Outside(External::new("test", "cds-door", "edit").unwrap()),
            run: None,
            key: IdempotencyKey::new("real-cds/edit").unwrap(),
        },
    );
    env_edit.models = Some(&models);
    let made_edit = cgs::kit::run(&Images, &edit_order, &env_edit).unwrap();
    assert_eq!(made_edit.state, OrderState::Made);
}
