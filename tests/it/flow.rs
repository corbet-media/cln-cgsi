//! Whole orders through the kit, with a stand-in for the model. No network, nothing paid.

use std::cell::RefCell;
use std::path::PathBuf;
use std::process::Command;

use cgs::cal::convention::agent::{Context, IdempotencyKey};
use cgs::cal::convention::envelope::{Actor, Cause};
use cgs::cal::convention::external::External;
use cgs::door::FileDoor;
use cgs::kit::{Env, Outcome};
use cgs::models::{Execution, FileCai, ModelAnswer, ModelFile, ModelRequest, Models, Wait};
use cgs::noun::{Declaration, Digest, Input, Order, OrderId};
use cgs::sink::MemorySink;
use cgs::store::{FsStore, OrderState, Store, VersionQuery};
use cgs::{Code, Result};
use cgsi::Images;
use image::ImageFormat;
use serde_json::{Map, Value, json};

use crate::common::{busy, draw, encode, good, members, png, wish};

/// Answers each request with the next picture and keeps the requests.
struct Pictures {
    next: Vec<Vec<u8>>,
    asked: RefCell<Vec<ModelRequest>>,
}

impl Pictures {
    fn new(next: Vec<Vec<u8>>) -> Self {
        Pictures {
            next,
            asked: RefCell::default(),
        }
    }
}

impl Models for Pictures {
    fn exchange(&self) -> String {
        "test".to_owned()
    }

    fn call(&self, request: &ModelRequest) -> Result<Option<ModelAnswer>> {
        let mut asked = self.asked.borrow_mut();
        let bytes = self.next[asked.len()].clone();
        asked.push(request.clone());
        Ok(Some(ModelAnswer {
            job_id: format!("job-{}", asked.len()),
            execution: Execution::Completed,
            failure_class: "none".to_owned(),
            retry_after: None,
            maker: Some("maker".to_owned()),
            model: Some("model-1".to_owned()),
            files: vec![ModelFile {
                bytes,
                media_type: Some("image/png".to_owned()),
                width: None,
                height: None,
                duration_ms: None,
                seed: Some(7),
            }],
            usage: Map::new(),
            cost: None,
            execution_reason: None,
        }))
    }
}

struct World {
    store: FsStore,
    sink: MemorySink,
    door: FileDoor,
}

impl World {
    fn new(name: &str) -> World {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let bundle =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/it/fixtures/bundle.json");
        World {
            store: FsStore::new(dir),
            sink: MemorySink::default(),
            door: FileDoor::new(bundle),
        }
    }

    fn run(&self, models: &dyn Models, order: &Order) -> Result<Outcome> {
        let key = format!("test/{}", order.order);
        let context = Context {
            actor: Actor::rule("cgs.i.test"),
            cause: Cause::Outside(External::new("test", "run", &key).unwrap()),
            run: None,
            key: IdempotencyKey::new(&key).unwrap(),
        };
        let mut env = Env::new(&self.store, &self.sink, &self.door, context);
        env.models = Some(models);
        cgs::kit::run(&Images, order, &env)
    }
}

fn order() -> Order {
    serde_json::from_value(json!({
        "contract": 1,
        "order": OrderId::mint().unwrap(),
        "kind": cgsi::KIND,
        "zone": "private",
        "brief": wish(),
        "requestedAt": "2027-01-04T09:00:00.000Z[Europe/Zurich]"
    }))
    .unwrap()
}

#[test]
fn a_refused_picture_is_asked_again_with_the_reason_and_the_good_one_is_kept() {
    let world = World::new("again");
    let barred = png(&draw(200, 250, |x, y| {
        if y < 40 { [0, 0, 0, 255] } else { busy(x, y) }
    }));
    let models = Pictures::new(vec![barred, good()]);
    let outcome = world.run(&models, &order()).unwrap();
    assert_eq!(outcome.state, OrderState::Made);

    let asked = models.asked.borrow();
    assert_eq!(asked.len(), 2);
    assert_eq!(asked[0].kind, "text-to-image");
    assert!(asked[0].brief.contains("Quiet and plain."));
    assert!(!asked[0].brief.contains("The try before"));
    assert!(asked[1].brief.ends_with(
        "The try before was refused because a plain bar ran along an edge instead of the \
         picture filling the frame, so make this one without that."
    ));

    let at = outcome.creations[0];
    let info = world
        .store
        .info(at.creation, VersionQuery::Version(at.version))
        .unwrap();
    let [output] = info.outputs.as_slice() else {
        panic!("one picture")
    };
    assert_eq!(output.role, "picture");
    let pixels = output.pixels.unwrap();
    assert_eq!((pixels.width, pixels.height), (200, 250));
    // Kept as it came.
    let kept = world
        .store
        .read_blob(&output.descriptor.digest, 0, None)
        .unwrap();
    assert_eq!(kept, good());

    // The same creation as the source of an edit (`image.edit`).
    let mut change = order();
    change.kind = cgsi::brief::KIND_EDIT.to_owned();
    change.brief = members(json!({
        "title": "Heron edit",
        "change": "Add morning mist over the water.",
        "alt": { "en": "A heron in misty shallow water" },
        "rights": {
            "holder": "The test",
            "license": "LicenseRef-Test",
            "territories": ["001"],
            "audience": "general"
        },
        "people": []
    }));
    change.inputs = vec![Input::Creation {
        role: "source".to_owned(),
        creation: at.creation,
        version: at.version,
    }];
    let models = Pictures::new(vec![png(&draw(200, 250, |x, y| busy(y, x)))]);
    assert_eq!(world.run(&models, &change).unwrap().state, OrderState::Made);
    let asked = models.asked.borrow();
    assert_eq!(asked[0].kind, "image-text-to-image");
    assert_eq!(asked[0].inputs[0].role, "source");
    assert_eq!(asked[0].inputs[0].path, "source.png");

    // A mask alone marks nothing: refused before anything is sent.
    let mut mask = change;
    mask.order = OrderId::mint().unwrap();
    mask.inputs = vec![Input::Creation {
        role: "mask".to_owned(),
        creation: at.creation,
        version: at.version,
    }];
    let models = Pictures::new(Vec::new());
    assert_eq!(world.run(&models, &mask).unwrap_err().code, Code::Invalid);
    assert!(models.asked.borrow().is_empty());
}

#[test]
fn file_cai_writes_the_request_with_tier_and_references_and_reads_the_picture() {
    let world = World::new("file-cai");
    let first = world
        .run(&Pictures::new(vec![good()]), &order())
        .unwrap()
        .creations[0];
    let second_bytes = encode(&draw(200, 250, |x, y| busy(y, x)), ImageFormat::Jpeg);
    let second = {
        struct JpegModel(Vec<u8>);
        impl Models for JpegModel {
            fn exchange(&self) -> String {
                "jpeg".to_owned()
            }
            fn call(&self, _: &ModelRequest) -> Result<Option<ModelAnswer>> {
                Ok(Some(ModelAnswer {
                    job_id: "job-j".to_owned(),
                    execution: Execution::Completed,
                    failure_class: "none".to_owned(),
                    retry_after: None,
                    maker: Some("maker".to_owned()),
                    model: Some("model-j".to_owned()),
                    files: vec![ModelFile {
                        bytes: self.0.clone(),
                        media_type: Some("image/jpeg".to_owned()),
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
        let mut o = order();
        o.brief.insert("title".to_owned(), json!("Second"));
        world.run(&JpegModel(second_bytes), &o).unwrap().creations[0]
    };

    let exchange = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("cai-exchange-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&exchange);
    let cai = FileCai::new(&exchange, Wait::ThisTierWait);

    let mut wish_order = order();
    wish_order.tier = Some("cheap".to_owned());
    wish_order.language = Some("en".to_owned());
    wish_order
        .brief
        .insert("words".to_owned(), json!("FRESH BREAD"));
    wish_order.inputs = vec![
        Input::Creation {
            role: "reference".to_owned(),
            creation: first.creation,
            version: first.version,
        },
        Input::Creation {
            role: "reference".to_owned(),
            creation: second.creation,
            version: second.version,
        },
    ];

    assert_eq!(
        world.run(&cai, &wish_order).unwrap_err().code,
        Code::Unavailable
    );
    let key = format!("{}.1", wish_order.order);
    let folder = exchange.join(&key);
    let sent: Value =
        serde_json::from_slice(&std::fs::read(folder.join("request.json")).unwrap()).unwrap();
    assert_eq!(sent["kind"], "image-text-to-image");
    assert_eq!(sent["tier"], "cheap");
    assert_eq!(
        sent["want"],
        json!({
            "media_types": ["image/png", "image/jpeg", "image/webp"],
            "count": 1,
            "aspect": "4:5"
        })
    );
    assert_eq!(sent["inputs"][0]["path"], "inputs/reference-1.png");
    assert_eq!(sent["inputs"][1]["path"], "inputs/reference-2.jpg");

    let webp = encode(&draw(200, 250, busy), ImageFormat::WebP);
    let out = folder.join("out");
    std::fs::create_dir_all(&out).unwrap();
    std::fs::write(out.join("picture.webp"), &webp).unwrap();
    let result = json!({
        "version": 1,
        "order_id": wish_order.order.to_string(),
        "slice_id": wish_order.order.to_string(),
        "request_id": key,
        "job_id": "job-webp",
        "execution": "completed",
        "failure_class": "none",
        "maker": "maker",
        "model": "model-w",
        "session_id": "s-1",
        "outputs": [{
            "path": "picture.webp",
            "sha256": Digest::of(&webp).hex(),
            "media_type": "image/webp",
            "size": webp.len(),
            "width": 200,
            "height": 250,
            "seed": 42
        }],
        "usage": {}
    });
    std::fs::write(out.join("result.json"), result.to_string()).unwrap();

    let outcome = world.run(&cai, &wish_order).unwrap();
    assert_eq!(outcome.state, OrderState::Made);
    let at = outcome.creations[0];
    let info = world
        .store
        .info(at.creation, VersionQuery::Version(at.version))
        .unwrap();
    assert_eq!(info.language.as_deref(), Some("en"));
    assert_eq!(info.outputs[0].descriptor.media_type, "image/webp");
    let recipe = world.store.recipe(at.creation, at.version).unwrap();
    assert_eq!(recipe.rounds[0].made.seed, Some(42));
}

#[test]
fn the_binary_prints_its_declaration_and_runs_intake() {
    let bin = env!("CARGO_BIN_EXE_cgsi");
    let out = Command::new(bin).arg("declaration").output().unwrap();
    assert!(out.status.success());
    let decl: Declaration = serde_json::from_slice(&out.stdout).unwrap();
    decl.check().unwrap();
    assert_eq!(decl.letter, "i");
    assert_eq!(decl.kinds[0].kind, cgsi::KIND);

    let store = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("cli-store-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&store);
    std::fs::create_dir_all(&store).unwrap();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let order_file = store.join("order.json");
    std::fs::write(&order_file, serde_json::to_string_pretty(&order()).unwrap()).unwrap();
    let run = Command::new(bin)
        .env("PATH", "")
        .args(["run", "--order"])
        .arg(&order_file)
        .arg("--store")
        .arg(&store)
        .arg("--door")
        .arg(root.join("tests/it/fixtures/bundle.json"))
        .output()
        .unwrap();
    assert_eq!(run.status.code(), Some(1));
    let stderr = std::str::from_utf8(&run.stderr).unwrap();
    let refusal: cgs::Refusal = serde_json::from_str(stderr.lines().last().unwrap()).unwrap();
    assert_eq!(refusal.code, Code::Unavailable);
}
