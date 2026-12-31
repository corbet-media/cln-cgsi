//! Full `cai` request/response schema validation and prepared answer file handling:
//! completed, still waiting, `no_offer`, `refused`, failed with unknown cost, wrong file type,
//! empty/cut-off answers, approval gating, `rough`, `candidates`, and `image.edit`.

use std::path::{Path, PathBuf};

use cgs::cal::convention::agent::{ApprovalId, Context, IdempotencyKey};
use cgs::cal::convention::envelope::{Actor, Cause};
use cgs::cal::convention::external::External;
use cgs::chain::ChainFile;
use cgs::door::FileDoor;
use cgs::kit::{Env, Outcome};
use cgs::models::{
    Execution, FileCai, FileProfiles, ModelAnswer, ModelFile, ModelRequest, Models, Wait,
    check_job_request_contract, check_result_contract,
};
use cgs::noun::{Amount, Digest, Money, Order, OrderId, VersionRef, Zone};
use cgs::operation::{self, Chooser, PickDecision, PickRequest};
use cgs::sink::MemorySink;
use cgs::spend::{Approval, NewApproval, Said, SaidAs, Source};
use cgs::store::{FsStore, OrderState, Store, VersionQuery};
use cgs::{Code, Result};
use cgsi::Images;
use cgsi::brief::{KIND_EDIT, KIND_PICTURE};
use serde_json::{Map, Value, json};

use crate::common::{busy, draw, good, members, png, wish};

fn assert_caic(kind: &str, value: &Value) {
    match kind {
        "job-request" => assert_eq!(check_job_request_contract(value), Ok(()), "{value}"),
        "result" => assert_eq!(check_result_contract(value), Ok(()), "{value}"),
        other => panic!("unknown caic contract kind {other}"),
    }
}

struct TestEnv {
    dir: PathBuf,
    store: FsStore,
    sink: MemorySink,
    door: FileDoor,
    exchange: PathBuf,
}

impl TestEnv {
    fn new(name: &str) -> Self {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("cai-flow-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store_dir = dir.join("store");
        let exchange = dir.join("cai");
        std::fs::create_dir_all(&store_dir).unwrap();
        std::fs::create_dir_all(&exchange).unwrap();
        let bundle =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/it/fixtures/bundle.json");
        Self {
            dir,
            store: FsStore::new(store_dir),
            sink: MemorySink::default(),
            door: FileDoor::new(bundle),
            exchange,
        }
    }

    fn run(&self, order: &Order, wait: Wait) -> Result<Outcome> {
        let cai = FileCai::new(&self.exchange, wait);
        let approvals = cgs::spend::StoreApprovals(&self.store);
        let key = format!("cai/{}", order.order);
        let mut env = Env::new(
            &self.store,
            &self.sink,
            &self.door,
            Context {
                actor: Actor::rule("cgs.i.test"),
                cause: Cause::Outside(External::new("test", "cai", &key).unwrap()),
                run: None,
                key: IdempotencyKey::new(&key).unwrap(),
            },
        );
        env.approvals = &approvals;
        env.models = Some(&cai);
        cgs::kit::run(&Images, order, &env)
    }

    fn approve(&self, order_id: OrderId, ceiling: &str, model: Option<&str>) -> ApprovalId {
        let context = Context {
            actor: Actor::rule("cgs.i.test"),
            cause: Cause::Outside(External::new("test", "approve", &order_id.to_string()).unwrap()),
            run: None,
            key: IdempotencyKey::new(&format!("approve/{order_id}")).unwrap(),
        };
        let approval: Approval = cgs::spend::record(
            &self.store,
            &self.sink,
            &context,
            "i",
            NewApproval {
                from: cgs::spend::From::Owner(Said {
                    words: format!(
                        "yes, up to {ceiling} USD{}",
                        model.map(|m| format!(" with {m}")).unwrap_or_default()
                    ),
                    source: Source {
                        session: "sess-1".to_owned(),
                        message: "0194e162-0000-7000-8000-000000000999".to_owned(),
                        form: SaidAs::User,
                        at: serde_json::from_value(json!("2027-01-04T09:00:00Z")).unwrap(),
                    },
                }),
                order: Some(order_id),
                ceiling: Money {
                    amount: Amount::parse(ceiling).unwrap(),
                    currency: "USD".to_owned(),
                },
                model: model.map(str::to_owned),
            },
        )
        .unwrap();
        approval.id
    }

    fn request_json(&self, call_key: &str) -> Value {
        let bytes = std::fs::read(self.exchange.join(call_key).join("request.json")).unwrap();
        let val: Value = serde_json::from_slice(&bytes).unwrap();
        assert_caic("job-request", &val);
        val
    }

    fn write_result(&self, call_key: &str, order_id: OrderId, body: Value) {
        let out = self.exchange.join(call_key).join("out");
        std::fs::create_dir_all(&out).unwrap();
        let mut result = json!({
            "version": 1,
            "order_id": order_id.to_string(),
            "slice_id": order_id.to_string(),
            "request_id": call_key,
            "job_id": format!("job-{call_key}"),
            "failure_class": "none"
        });
        result
            .as_object_mut()
            .unwrap()
            .extend(body.as_object().unwrap().clone());
        assert_caic("result", &result);
        std::fs::write(out.join("result.json"), result.to_string()).unwrap();
    }

    fn write_output_file(&self, call_key: &str, rel: &str, bytes: &[u8]) {
        let path = self.exchange.join(call_key).join("out").join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }
}

fn base_order(kind: &str) -> Order {
    serde_json::from_value(json!({
        "contract": 1,
        "order": OrderId::mint().unwrap(),
        "kind": kind,
        "zone": "private",
        "brief": wish(),
        "requestedAt": "2027-01-04T09:00:00.000Z[Europe/Zurich]"
    }))
    .unwrap()
}

#[test]
fn paid_and_named_model_require_approval_and_request_holds_against_caic_schema() {
    let t = TestEnv::new("approval-and-schema");
    let mut unpaid = base_order(KIND_PICTURE);
    unpaid.limits.cost_limit = Some(Money {
        amount: Amount::parse("0.50").unwrap(),
        currency: "USD".to_owned(),
    });
    assert_eq!(
        t.run(&unpaid, Wait::ThisTierWait).unwrap_err().code,
        Code::NeedsApproval
    );
    assert!(std::fs::read_dir(&t.exchange).unwrap().next().is_none());

    let mut named_unapproved = base_order(KIND_PICTURE);
    named_unapproved.model = Some("flux-pro".to_owned());
    assert_eq!(
        t.run(&named_unapproved, Wait::ThisTierWait)
            .unwrap_err()
            .code,
        Code::NeedsApproval
    );

    // Approved with tier, zone, named model, seed, marks, and ceiling.
    let mut ord = base_order(KIND_PICTURE);
    ord.zone = Some(Zone::Confidential);
    ord.tier = Some("quality".to_owned());
    ord.model = Some("flux-pro".to_owned());
    ord.brief.insert("seed".to_owned(), json!(77));
    ord.brief.insert(
        "marks".to_owned(),
        json!([{ "id": "heron", "what": "grey heron", "at": [100, 120, 300, 600] }]),
    );
    ord.limits.cost_limit = Some(Money {
        amount: Amount::parse("0.50").unwrap(),
        currency: "USD".to_owned(),
    });
    ord.approval = Some(t.approve(ord.order, "1.00", Some("flux-pro")));

    // Still waiting on round 1 -> Unavailable, OrderState::Accepted, valid job-request on disk.
    let wait_err = t.run(&ord, Wait::ThisTierWait).unwrap_err();
    assert_eq!(wait_err.code, Code::Unavailable);
    assert_eq!(
        t.store.order(ord.order).unwrap().unwrap().state,
        OrderState::Accepted
    );

    let key = format!("{}.1", ord.order);
    let req = t.request_json(&key);
    assert_eq!(req["kind"], "text-to-image");
    assert_eq!(req["zone"], "confidential");
    assert_eq!(req["tier"], "quality");
    assert_eq!(req["model"], "flux-pro");
    assert_eq!(req["seed"], 77);
    assert_eq!(
        req["price_limit"],
        json!({ "amount": "0.50", "currency": "USD" })
    );

    // Repeating while still waiting sends no second request.
    assert_eq!(
        t.run(&ord, Wait::ThisTierWait).unwrap_err().code,
        Code::Unavailable
    );
    assert!(!t.exchange.join(format!("{}.2", ord.order)).exists());

    // Complete with prepared result file.
    let img = good();
    t.write_output_file(&key, "picture.png", &img);
    t.write_result(
        &key,
        ord.order,
        json!({
            "execution": "completed",
            "maker": "bfl",
            "model": "flux-pro",
            "session_id": "sess-9",
            "outputs": [{
                "path": "picture.png",
                "sha256": Digest::of(&img).hex(),
                "media_type": "image/png",
                "size": img.len(),
                "width": 200,
                "height": 250,
                "seed": 77
            }],
            "usage": { "cost": { "amount": "0.12", "currency": "USD" } }
        }),
    );
    let done = t.run(&ord, Wait::ThisTierWait).unwrap();
    assert_eq!(done.state, OrderState::Made);
    let at = done.creations[0];
    let chain = t.store.chain_of(at.creation, at.version).unwrap().unwrap();
    let marks = chain.marks.unwrap();
    assert!(marks.items.iter().any(|m| m.id == "frame"));
    assert!(marks.items.iter().any(|m| m.id == "heron"));
}

#[test]
fn no_offer_and_vendor_refusal_never_send_a_second_request() {
    for (exec, failure_class) in [("no_offer", "none"), ("failed", "refused")] {
        let t = TestEnv::new(&format!("stop-{exec}-{failure_class}"));
        let ord = base_order(KIND_PICTURE);
        assert_eq!(
            t.run(&ord, Wait::NowAnyTier).unwrap_err().code,
            Code::Unavailable
        );
        let key1 = format!("{}.1", ord.order);
        let _ = t.request_json(&key1);
        t.write_result(
            &key1,
            ord.order,
            json!({
                "execution": exec,
                "failure_class": failure_class,
                "usage": {}
            }),
        );
        let outcome = t.run(&ord, Wait::NowAnyTier).unwrap();
        assert_eq!(outcome.state, OrderState::Abandoned);
        assert!(!t.exchange.join(format!("{}.2", ord.order)).exists());
    }
}

#[test]
fn failed_with_unknown_cost_stops_paid_attempts_never_paying_twice() {
    let t = TestEnv::new("unknown-cost-paid");
    let mut ord = base_order(KIND_PICTURE);
    ord.limits.cost_limit = Some(Money {
        amount: Amount::parse("1.00").unwrap(),
        currency: "USD".to_owned(),
    });
    ord.approval = Some(t.approve(ord.order, "1.00", None));

    assert_eq!(
        t.run(&ord, Wait::NowAnyTier).unwrap_err().code,
        Code::Unavailable
    );
    let key1 = format!("{}.1", ord.order);
    assert_eq!(t.request_json(&key1)["price_limit"]["amount"], "1.00");

    // Failed with cost = null (may have been billed, cost unknown): root stops at once without
    // sending any second request (`OrderState::Abandoned` + `paid_stopped`).
    t.write_result(
        &key1,
        ord.order,
        json!({
            "execution": "failed",
            "failure_class": "transport",
            "usage": { "cost": null }
        }),
    );
    let outcome = t.run(&ord, Wait::NowAnyTier).unwrap();
    assert_eq!(outcome.state, OrderState::Abandoned);
    assert!(outcome.paid_stopped.is_some());
    assert!(!t.exchange.join(format!("{}.2", ord.order)).exists());
}

#[test]
fn wrong_file_type_and_empty_or_truncated_answers_are_handled_without_blind_retry() {
    // 1. Unwanted media_type in result.json -> Conflict, no second request.
    let t1 = TestEnv::new("wrong-media-type");
    let ord1 = base_order(KIND_PICTURE);
    assert_eq!(
        t1.run(&ord1, Wait::NowAnyTier).unwrap_err().code,
        Code::Unavailable
    );
    let k1 = format!("{}.1", ord1.order);
    let gif = b"GIF89a\x01\x00\x01\x00\x00\x00\x00;";
    t1.write_output_file(&k1, "pic.gif", gif);
    t1.write_result(
        &k1,
        ord1.order,
        json!({
            "execution": "completed",
            "maker": "m",
            "model": "m1",
            "session_id": "s1",
            "outputs": [{
                "path": "pic.gif",
                "sha256": Digest::of(gif).hex(),
                "media_type": "image/gif",
                "size": gif.len()
            }],
            "usage": {}
        }),
    );
    assert_eq!(
        t1.run(&ord1, Wait::NowAnyTier).unwrap_err().code,
        Code::Conflict
    );
    assert!(!t1.exchange.join(format!("{}.2", ord1.order)).exists());

    // 2. Spoofed bytes (result.json claims image/png, bytes are GIF) -> i.format fails; with rounds=1 abandons.
    let t2 = TestEnv::new("spoofed-bytes");
    let mut ord2 = base_order(KIND_PICTURE);
    ord2.limits.rounds = Some(1);
    assert_eq!(
        t2.run(&ord2, Wait::NowAnyTier).unwrap_err().code,
        Code::Unavailable
    );
    let k2 = format!("{}.1", ord2.order);
    t2.write_output_file(&k2, "pic.png", gif);
    t2.write_result(
        &k2,
        ord2.order,
        json!({
            "execution": "completed",
            "maker": "m",
            "model": "m1",
            "session_id": "s2",
            "outputs": [{
                "path": "pic.png",
                "sha256": Digest::of(gif).hex(),
                "media_type": "image/png",
                "size": gif.len()
            }],
            "usage": {}
        }),
    );
    let ab2 = t2.run(&ord2, Wait::NowAnyTier).unwrap();
    assert_eq!(ab2.state, OrderState::Abandoned);
    assert_eq!(ab2.reasons[0].code, cgs::reason::ReasonCode::Format);

    // 3. Empty answer cut at token limit (harness failure with finish_reason=length, or empty outputs / truncated PNG).
    let t3 = TestEnv::new("empty-cut-token");
    let mut ord3 = base_order(KIND_PICTURE);
    ord3.limits.rounds = Some(1);
    assert_eq!(
        t3.run(&ord3, Wait::NowAnyTier).unwrap_err().code,
        Code::Unavailable
    );
    let k3 = format!("{}.1", ord3.order);
    let out3 = t3.exchange.join(&k3).join("out");
    std::fs::create_dir_all(&out3).unwrap();
    // Prepared raw answer: completed with empty outputs (would fail schema/FileCai).
    let empty_raw = json!({
        "version": 1,
        "order_id": ord3.order.to_string(),
        "slice_id": ord3.order.to_string(),
        "request_id": k3,
        "job_id": "job-cut",
        "execution": "completed",
        "failure_class": "none",
        "maker": "m",
        "model": "m1",
        "session_id": "s3",
        "outputs": [],
        "usage": { "finish_reason": "length", "tokens_out": 0 }
    });
    std::fs::write(out3.join("result.json"), empty_raw.to_string()).unwrap();
    assert_eq!(
        t3.run(&ord3, Wait::NowAnyTier).unwrap_err().code,
        Code::Unavailable
    );
    assert!(!t3.exchange.join(format!("{}.2", ord3.order)).exists());

    // Truncated PNG file returned when completed -> i.format catches cut-off container.
    let t4 = TestEnv::new("truncated-png");
    let mut ord4 = base_order(KIND_PICTURE);
    ord4.limits.rounds = Some(1);
    assert_eq!(
        t4.run(&ord4, Wait::NowAnyTier).unwrap_err().code,
        Code::Unavailable
    );
    let k4 = format!("{}.1", ord4.order);
    let img = good();
    let cut = &img[..img.len() - 8];
    t4.write_output_file(&k4, "cut.png", cut);
    t4.write_result(
        &k4,
        ord4.order,
        json!({
            "execution": "completed",
            "maker": "m",
            "model": "m1",
            "session_id": "s4",
            "outputs": [{
                "path": "cut.png",
                "sha256": Digest::of(cut).hex(),
                "media_type": "image/png",
                "size": cut.len()
            }],
            "usage": {}
        }),
    );
    let ab4 = t4.run(&ord4, Wait::NowAnyTier).unwrap();
    assert_eq!(ab4.state, OrderState::Abandoned);
    assert_eq!(ab4.reasons[0].code, cgs::reason::ReasonCode::Format);
}

#[test]
fn rough_candidates_and_edit_preserve_inputs_and_pick_cleanly() {
    let t = TestEnv::new("rough-candidates-edit");
    let mut rough_ord = base_order(KIND_PICTURE);
    rough_ord.work = Some("heron-study".to_owned());
    rough_ord.rough = true;
    rough_ord.candidates = Some(2);
    rough_ord.pick = Some(cgs::noun::PickBy::Person);
    assert_eq!(
        t.run(&rough_ord, Wait::NowAnyTier).unwrap_err().code,
        Code::Unavailable
    );

    // Answer candidate 1 and candidate 2 via FileCai.
    let mut chosen_ref = None;
    for c in [1, 2] {
        let key = format!("{}.c{c}.1", rough_ord.order);
        let req = t.request_json(&key);
        assert!(req.get("price_limit").is_none());
        let img = if c == 1 {
            good()
        } else {
            png(&draw(200, 250, |x, y| busy(y, x)))
        };
        t.write_output_file(&key, "rough.png", &img);
        t.write_result(
            &key,
            rough_ord.order,
            json!({
                "execution": "completed",
                "maker": "m",
                "model": format!("m-{c}"),
                "session_id": format!("s-{c}"),
                "outputs": [{
                    "path": "rough.png",
                    "sha256": Digest::of(&img).hex(),
                    "media_type": "image/png",
                    "size": img.len(),
                    "width": 200,
                    "height": 250
                }],
                "usage": {}
            }),
        );
        let res = t.run(&rough_ord, Wait::NowAnyTier);
        if c == 1 {
            assert_eq!(res.unwrap_err().code, Code::Unavailable);
        } else {
            let needs_choice = res.unwrap();
            assert_eq!(needs_choice.state, OrderState::NeedsChoice);
            assert!(needs_choice.rough);
            assert_eq!(needs_choice.candidates.len(), 2);
            chosen_ref = Some(
                needs_choice
                    .candidates
                    .iter()
                    .find(|cand| cand.label == "a")
                    .unwrap()
                    .clone(),
            );
        }
    }

    let picked = operation::pick(
        &t.store,
        &t.sink,
        &Context {
            actor: Actor::rule("cgs.i.test"),
            cause: Cause::Outside(External::new("test", "pick", "heron-study").unwrap()),
            run: None,
            key: IdempotencyKey::new("pick/heron-study").unwrap(),
        },
        &PickRequest {
            target: "heron-study".to_owned(),
            decision: PickDecision::Choose("a".to_owned()),
            note: Some("Better silhouette".to_owned()),
            chooser: Chooser::Person("ada".to_owned()),
        },
    )
    .unwrap();
    assert_eq!(picked.chosen.as_deref(), Some("a"));
    let chosen_ref = chosen_ref.unwrap();

    // Edit the chosen rough study while staying in rough stage (finished works cannot use rough parts).
    let edit_ord: Order = serde_json::from_value(json!({
        "contract": 1,
        "order": OrderId::mint().unwrap(),
        "kind": KIND_EDIT,
        "zone": "private",
        "work": "heron-rough-edit",
        "rough": true,
        "inputs": [{
            "role": "source",
            "creation": chosen_ref.creation,
            "version": chosen_ref.version
        }],
        "brief": {
            "title": "Heron edit",
            "change": "Add morning reed silhouettes in the background.",
            "alt": { "en": "Heron with morning reeds" },
            "rights": {
                "holder": "The test",
                "license": "LicenseRef-Test",
                "territories": ["001"],
                "audience": "general"
            },
            "people": []
        },
        "requestedAt": "2027-01-04T09:05:00.000Z[Europe/Zurich]"
    }))
    .unwrap();
    assert_eq!(
        t.run(&edit_ord, Wait::NowAnyTier).unwrap_err().code,
        Code::Unavailable
    );
    let edit_key = format!("{}.1", edit_ord.order);
    let edit_req = t.request_json(&edit_key);
    assert_eq!(edit_req["kind"], "image-text-to-image");
    assert_eq!(edit_req["want"]["aspect"], "4:5");
    assert!(edit_req["want"].get("min_width").is_none());
    assert_eq!(edit_req["inputs"][0]["role"], "source");
    let edited = good();
    t.write_output_file(&edit_key, "edit.png", &edited);
    t.write_result(
        &edit_key,
        edit_ord.order,
        json!({
            "execution": "completed",
            "maker": "m",
            "model": "m-edit",
            "session_id": "s-edit",
            "outputs": [{
                "path": "edit.png",
                "sha256": Digest::of(&edited).hex(),
                "media_type": "image/png",
                "size": edited.len()
            }],
            "usage": {}
        }),
    );
    let edit_done = t.run(&edit_ord, Wait::NowAnyTier).unwrap();
    assert_eq!(edit_done.state, OrderState::Made);
    let info = t
        .store
        .info(edit_done.creations[0].creation, VersionQuery::Latest)
        .unwrap();
    assert_eq!(
        info.parents,
        vec![VersionRef {
            creation: chosen_ref.creation,
            version: chosen_ref.version,
        }]
    );
    let _ = Path::new(&t.dir);
    let _ = members;
}

#[test]
fn root_profiles_select_sheet_enforce_limits_cannot_and_record_chain() {
    let t = TestEnv::new("root-profiles");
    let prof_dir = t.dir.join("profiles");
    std::fs::create_dir_all(&prof_dir).unwrap();
    std::fs::write(
        prof_dir.join("text-to-image.json"),
        json!({
            "version": 1,
            "sheets": [
                {
                    "model": "fast-pic",
                    "reader": "fast-reader",
                    "kinds": ["text-to-image"],
                    "offered": true,
                    "revision": "rev-fast-1",
                    "read": "2026-12-29",
                    "rules": [
                        { "id": "light-first", "text": "Place light direction first.", "source": "https://example.test/fast" }
                    ],
                    "limits": { "prompt_chars": 2500, "aspects": ["4:5", "16:9"] },
                    "cannot": ["transparent"]
                }
            ]
        })
        .to_string(),
    )
    .unwrap();
    let profiles = FileProfiles::open(&prof_dir).unwrap();
    let cai = FileCai::new(&t.exchange, Wait::NowAnyTier);
    let approvals = cgs::spend::StoreApprovals(&t.store);

    // `cannot = ["transparent"]` rejects an explicit transparent order cleanly before billing.
    let mut bad_trans = base_order(KIND_PICTURE);
    bad_trans
        .brief
        .insert("transparent".to_owned(), json!(true));
    let mut env_bad = Env::new(
        &t.store,
        &t.sink,
        &t.door,
        Context {
            actor: Actor::rule("cgs.i.test"),
            cause: Cause::Outside(External::new("test", "prof", "trans").unwrap()),
            run: None,
            key: IdempotencyKey::new("prof/trans").unwrap(),
        },
    );
    env_bad.approvals = &approvals;
    env_bad.models = Some(&cai);
    env_bad.profiles = Some(&profiles);
    assert_eq!(
        cgs::kit::run(&Images, &bad_trans, &env_bad)
            .unwrap_err()
            .code,
        Code::Invalid
    );

    // Normal order selects the single offered sheet's model (`fast-pic`), runs, and records
    // `model_profile` in chain.toml.
    let ord = base_order(KIND_PICTURE);
    let mut env_ok = Env::new(
        &t.store,
        &t.sink,
        &t.door,
        Context {
            actor: Actor::rule("cgs.i.test"),
            cause: Cause::Outside(External::new("test", "prof", "ok").unwrap()),
            run: None,
            key: IdempotencyKey::new("prof/ok").unwrap(),
        },
    );
    env_ok.approvals = &approvals;
    env_ok.models = Some(&cai);
    env_ok.profiles = Some(&profiles);
    assert_eq!(
        cgs::kit::run(&Images, &ord, &env_ok).unwrap_err().code,
        Code::Unavailable
    );

    let key = format!("{}.1", ord.order);
    let req = t.request_json(&key);
    assert_eq!(req["model"], "fast-pic");
    let brief_txt = std::fs::read_to_string(t.exchange.join(&key).join("brief.txt")).unwrap();
    assert!(
        !brief_txt.contains("Place light direction first."),
        "{brief_txt}"
    );
    assert!(!brief_txt.contains("example.test"), "{brief_txt}");

    let img = good();
    t.write_output_file(&key, "out.png", &img);
    t.write_result(
        &key,
        ord.order,
        json!({
            "execution": "completed",
            "maker": "m",
            "model": "fast-pic",
            "session_id": "s-prof",
            "outputs": [{
                "path": "out.png",
                "sha256": Digest::of(&img).hex(),
                "media_type": "image/png",
                "size": img.len(),
                "width": 200,
                "height": 250
            }],
            "usage": {}
        }),
    );
    let done = cgs::kit::run(&Images, &ord, &env_ok).unwrap();
    assert_eq!(done.state, OrderState::Made);
    let chain = t
        .store
        .chain_of(done.creations[0].creation, done.creations[0].version)
        .unwrap()
        .unwrap();
    let chain_toml = toml_roundtrip_check(&chain);
    assert!(chain_toml.contains("rev-fast-1"));
    assert!(chain_toml.contains("fast-pic"));
    // The sheet's rule is not one `cgsi` follows in code, so the chain names it.
    let not_followed = chain.step.iter().find_map(|step| match step {
        cgs::chain::Step::Make { model_profile, .. } => {
            model_profile.as_ref().map(|m| m.rules_not_followed.clone())
        }
        _ => None,
    });
    assert_eq!(not_followed.unwrap(), ["light-first"]);

    // 1. `limits.prompt_chars`, `limits.aspects`, and `limits.inputs` enforce refusals before `Models::call`.
    let limits_dir = t.dir.join("profiles-limits");
    std::fs::create_dir_all(&limits_dir).unwrap();
    std::fs::write(
        limits_dir.join("text-to-image.json"),
        json!({
            "version": 1,
            "sheets": [{
                "model": "tight",
                "reader": "tight-r",
                "kinds": ["text-to-image", "image-text-to-image"],
                "offered": true,
                "revision": "rev-tight",
                "read": "2026-12-29",
                "rules": [],
                "limits": { "prompt_chars": 80, "aspects": ["4:5"] },
                "cannot": []
            }]
        })
        .to_string(),
    )
    .unwrap();
    std::fs::write(
        limits_dir.join("image-text-to-image.json"),
        json!({
            "version": 1,
            "sheets": [{
                "model": "tight-edit",
                "reader": "tight-r",
                "kinds": ["image-text-to-image"],
                "offered": true,
                "revision": "rev-tight-edit",
                "read": "2026-12-29",
                "rules": [],
                "limits": { "inputs": 1, "aspects": ["16:9"] },
                "cannot": []
            }]
        })
        .to_string(),
    )
    .unwrap();
    let tight_profiles = FileProfiles::open(&limits_dir).unwrap();
    let mut over_chars = base_order(KIND_PICTURE);
    over_chars.order = OrderId::mint().unwrap();
    over_chars
        .brief
        .insert("title".to_owned(), json!("Prompt chars limit overflow"));
    let mut env_tight = Env::new(
        &t.store,
        &t.sink,
        &t.door,
        Context {
            actor: Actor::rule("cgs.i.test"),
            cause: Cause::Outside(External::new("test", "prof", "chars").unwrap()),
            run: None,
            key: IdempotencyKey::new("prof/chars").unwrap(),
        },
    );
    env_tight.approvals = &approvals;
    env_tight.models = Some(&cai);
    env_tight.profiles = Some(&tight_profiles);
    assert_eq!(
        cgs::kit::run(&Images, &over_chars, &env_tight)
            .unwrap_err()
            .code,
        Code::Invalid
    );
    assert!(!t.exchange.join(format!("{}.1", over_chars.order)).exists());

    // Empty `limits.aspects` refuses `1:1`; non-empty `["4:5"]` picks nearest aspect `4:5`.
    std::fs::write(
        limits_dir.join("text-to-image.json"),
        json!({
            "version": 1,
            "sheets": [{
                "model": "tight",
                "reader": "tight-r",
                "kinds": ["text-to-image"],
                "offered": true,
                "revision": "rev-tight-2",
                "read": "2026-12-29",
                "rules": [],
                "limits": { "aspects": [] },
                "cannot": []
            }]
        })
        .to_string(),
    )
    .unwrap();
    let tight_profiles = FileProfiles::open(&limits_dir).unwrap();
    let mut bad_aspect = base_order(KIND_PICTURE);
    bad_aspect.order = OrderId::mint().unwrap();
    bad_aspect.brief.insert("aspect".to_owned(), json!("1:1"));
    let mut env_aspect = Env::new(
        &t.store,
        &t.sink,
        &t.door,
        Context {
            actor: Actor::rule("cgs.i.test"),
            cause: Cause::Outside(External::new("test", "prof", "aspect").unwrap()),
            run: None,
            key: IdempotencyKey::new("prof/aspect").unwrap(),
        },
    );
    env_aspect.approvals = &approvals;
    env_aspect.models = Some(&cai);
    env_aspect.profiles = Some(&tight_profiles);
    assert_eq!(
        cgs::kit::run(&Images, &bad_aspect, &env_aspect)
            .unwrap_err()
            .code,
        Code::Invalid
    );

    // `limits.inputs = 1` refuses an `image.edit` with `source` + `reference` (2 inputs).
    let src_ref = done.creations[0];
    let too_many_inputs: Order = serde_json::from_value(json!({
        "contract": 1,
        "order": OrderId::mint().unwrap(),
        "kind": KIND_EDIT,
        "zone": "private",
        "inputs": [
            { "role": "source", "creation": src_ref.creation, "version": src_ref.version },
            { "role": "reference", "creation": src_ref.creation, "version": src_ref.version }
        ],
        "brief": {
            "title": "Too many inputs",
            "change": "Adjust warmth.",
            "aspect": "16:9",
            "alt": { "en": "Edited" },
            "rights": { "holder": "The test", "license": "LicenseRef-Test", "territories": ["001"], "audience": "general" },
            "people": []
        },
        "requestedAt": "2027-01-04T09:00:00.000Z[Europe/Zurich]"
    }))
    .unwrap();
    let mut env_edit_lim = Env::new(
        &t.store,
        &t.sink,
        &t.door,
        Context {
            actor: Actor::rule("cgs.i.test"),
            cause: Cause::Outside(External::new("test", "prof", "edit-lim").unwrap()),
            run: None,
            key: IdempotencyKey::new("prof/edit-lim").unwrap(),
        },
    );
    env_edit_lim.approvals = &approvals;
    env_edit_lim.models = Some(&cai);
    env_edit_lim.profiles = Some(&tight_profiles);
    assert_eq!(
        cgs::kit::run(&Images, &too_many_inputs, &env_edit_lim)
            .unwrap_err()
            .code,
        Code::Invalid
    );

    // 2. Entry fields suppressed via `cannot` / `limits.aspects`:
    // - never appear in compiled `brief.txt` (`Light key:`, `Saturation:`, `Avoid: neon`, `- emoji:`),
    // - stay in `not_followed` and `Finding::Unproven` (completing in 1 round without false retry),
    // - keep `tone.write_instructions` + `tone.language-tag` fallback active when `brief.words` is set.
    let cdsq_dir = t.dir.join("cdsq");
    std::fs::create_dir_all(cdsq_dir.join("checks")).unwrap();
    std::fs::copy(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/it/fixtures/cdsq/checks/image.toml"),
        cdsq_dir.join("checks/image.toml"),
    )
    .unwrap();
    let rich_bundle_path = t.dir.join("rich-bundle.json");
    std::fs::write(
        &rich_bundle_path,
        json!({
            "contract": 1,
            "query": { "kind": "image.picture" },
            "loading": { "piece": "cdsa", "commit": "1111111111111111111111111111111111111111" },
            "layers": [
                { "kind": "own", "source": "cdsi", "commit": "2222222222222222222222222222222222222222" },
                { "kind": "own", "source": "cdst", "commit": "3333333333333333333333333333333333333333" }
            ],
            "pieces": [
                { "piece": "cdsi", "commit": "2222222222222222222222222222222222222222" },
                { "piece": "cdst", "commit": "3333333333333333333333333333333333333333" }
            ],
            "entries": {
                "image": {
                    "piece": "cdsi",
                    "commit": "2222222222222222222222222222222222222222",
                    "digest": "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                    "asked": "rich",
                    "resolved": "rich",
                    "about": "Rich style",
                    "state": "agreed",
                    "fields": [
                        { "id": "light-key", "value": "high-key", "level": "rich", "about": "light-key" },
                        { "id": "saturation", "value": "none", "level": "rich", "about": "saturation" },
                        { "id": "never", "value": ["neon"], "level": "rich", "about": "never" },
                        { "id": "background", "value": "transparent", "level": "rich", "about": "background" },
                        { "id": "aspect", "value": "16:9", "level": "rich", "about": "aspect" }
                    ],
                    "words": [],
                    "examples": []
                },
                "tone": {
                    "piece": "cdst",
                    "commit": "3333333333333333333333333333333333333333",
                    "digest": "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
                    "asked": "clear",
                    "resolved": "clear",
                    "about": "Clear",
                    "state": "agreed",
                    "fields": [
                        { "id": "language-tag", "value": "en-GB", "level": "clear", "about": "language-tag" },
                        { "id": "contractions", "value": "never", "level": "clear", "about": "contractions" },
                        { "id": "emoji", "value": "never", "level": "clear", "about": "emoji" }
                    ],
                    "words": [],
                    "examples": []
                }
            }
        })
        .to_string(),
    )
    .unwrap();
    let rich_door = FileDoor::new(&rich_bundle_path);
    let sup_dir = t.dir.join("profiles-cannot");
    std::fs::create_dir_all(&sup_dir).unwrap();
    std::fs::write(
        sup_dir.join("text-to-image.json"),
        json!({
            "version": 1,
            "sheets": [{
                "model": "basic-cam",
                "reader": "basic-r",
                "kinds": ["text-to-image"],
                "offered": true,
                "revision": "rev-basic",
                "read": "2026-12-29",
                "rules": [],
                "limits": { "aspects": ["4:5"] },
                "cannot": ["image.light-key", "image.saturation", "image.never", "tone.emoji", "image.background"]
            }]
        })
        .to_string(),
    )
    .unwrap();
    let sup_profiles = FileProfiles::open(&sup_dir).unwrap();
    let mut sup_ord = base_order(KIND_PICTURE);
    sup_ord
        .entries
        .insert("image".to_owned(), "rich".to_owned());
    sup_ord
        .entries
        .insert("tone".to_owned(), "clear".to_owned());
    sup_ord.limits.rounds = Some(3);
    sup_ord.brief.insert("words".to_owned(), json!("OPEN"));
    sup_ord.language = None;
    let mut env_sup = Env::new(
        &t.store,
        &t.sink,
        &rich_door,
        Context {
            actor: Actor::rule("cgs.i.test"),
            cause: Cause::Outside(External::new("test", "prof", "sup").unwrap()),
            run: None,
            key: IdempotencyKey::new("prof/sup").unwrap(),
        },
    );
    env_sup.approvals = &approvals;
    env_sup.models = Some(&cai);
    env_sup.profiles = Some(&sup_profiles);
    env_sup.cdsq = Some(cdsq_dir);
    assert_eq!(
        cgs::kit::run(&Images, &sup_ord, &env_sup).unwrap_err().code,
        Code::Unavailable
    );
    let sup_key = format!("{}.1", sup_ord.order);
    let sup_brief = std::fs::read_to_string(t.exchange.join(&sup_key).join("brief.txt")).unwrap();
    assert!(!sup_brief.contains("Light key:"));
    assert!(!sup_brief.contains("Saturation:"));
    assert!(!sup_brief.contains("neon"));
    assert!(!sup_brief.contains("- emoji:"));
    assert!(!sup_brief.contains("Background:"));
    assert!(sup_brief.contains("Lettering tone rules:"));
    assert!(sup_brief.contains("contractions"));

    // Hand back a 4:5 (200x250) vivid/dark/opaque PNG (`good()`): succeeds in round 1 because
    // light-key=high-key, saturation=none, background=transparent, and aspect=16:9 were suppressed!
    let vivid_dark = png(&draw(200, 250, |x, y| {
        [
            if x < 100 { 220 } else { 15 },
            ((x + y) % 120) as u8,
            20,
            255,
        ]
    }));
    t.write_output_file(&sup_key, "out.png", &vivid_dark);
    t.write_result(
        &sup_key,
        sup_ord.order,
        json!({
            "execution": "completed",
            "maker": "m",
            "model": "basic-cam",
            "session_id": "s-sup",
            "outputs": [{
                "path": "out.png",
                "sha256": Digest::of(&vivid_dark).hex(),
                "media_type": "image/png",
                "size": vivid_dark.len(),
                "width": 200,
                "height": 250
            }],
            "usage": {}
        }),
    );
    let sup_done = cgs::kit::run(&Images, &sup_ord, &env_sup).unwrap();
    assert_eq!(sup_done.state, OrderState::Made);
    assert!(!t.exchange.join(format!("{}.2", sup_ord.order)).exists());
    for expected in [
        ("image", "light-key"),
        ("image", "saturation"),
        ("image", "never"),
        ("image", "background"),
        ("image", "aspect"),
        ("tone", "emoji"),
    ] {
        assert!(
            sup_done
                .not_followed
                .iter()
                .any(|n| (n.category.as_str(), n.field.as_str()) == expected),
            "missing suppressed {expected:?} in {:?}",
            sup_done.not_followed
        );
    }
    assert!(
        sup_done
            .unproven_checks
            .iter()
            .any(|u| u.check == "cdsq.image.light-key")
    );
    assert!(
        sup_done
            .unproven_checks
            .iter()
            .any(|u| u.check == "cdsq.image.saturation")
    );
    let created_info = t
        .store
        .info(sup_done.creations[0].creation, VersionQuery::Latest)
        .unwrap();
    assert_eq!(created_info.language.as_deref(), Some("en-GB"));

    // 3. `image.edit` with `16:9` source, `image.aspect = "4:5"`, and sheet `limits.aspects = ["16:9"]`:
    // `nearest_aspect("4:5")` orders `"16:9"`, then cuts the returned `320x180` to `4:5` (`144x180`)
    // and enlarges to `minWidth` (`200x250`) in 1 round while keeping `image.aspect` followed.
    let mut src16_ord = base_order(KIND_PICTURE);
    src16_ord.order = OrderId::mint().unwrap();
    src16_ord.brief.insert("aspect".to_owned(), json!("16:9"));
    assert_eq!(
        t.run(&src16_ord, Wait::NowAnyTier).unwrap_err().code,
        Code::Unavailable
    );
    let src16_key = format!("{}.1", src16_ord.order);
    let img16 = png(&draw(320, 180, |x, _| {
        if x < 160 {
            [180, 190, 200, 255]
        } else {
            [50, 60, 70, 255]
        }
    }));
    t.write_output_file(&src16_key, "out.png", &img16);
    t.write_result(
        &src16_key,
        src16_ord.order,
        json!({
            "execution": "completed",
            "maker": "m",
            "model": "basic-cam",
            "session_id": "s-src16",
            "outputs": [{
                "path": "out.png",
                "sha256": Digest::of(&img16).hex(),
                "media_type": "image/png",
                "size": img16.len(),
                "width": 320,
                "height": 180
            }],
            "usage": {}
        }),
    );
    let src16_done = t.run(&src16_ord, Wait::NowAnyTier).unwrap();
    let src16_ref = src16_done.creations[0];

    let edit45_bundle = t.dir.join("edit45-bundle.json");
    std::fs::write(
        &edit45_bundle,
        json!({
            "contract": 1,
            "query": { "kind": "image.edit" },
            "loading": { "piece": "cdsa", "commit": "1111111111111111111111111111111111111111" },
            "layers": [{ "kind": "own", "source": "cdsi", "commit": "2222222222222222222222222222222222222222" }],
            "pieces": [{ "piece": "cdsi", "commit": "2222222222222222222222222222222222222222" }],
            "entries": {
                "image": {
                    "piece": "cdsi",
                    "commit": "2222222222222222222222222222222222222222",
                    "digest": "sha256:cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc",
                    "asked": "portrait-45",
                    "resolved": "portrait-45",
                    "about": "Portrait aspect",
                    "state": "agreed",
                    "fields": [{ "id": "aspect", "value": "4:5", "level": "portrait-45", "about": "aspect" }],
                    "words": [],
                    "examples": []
                }
            }
        })
        .to_string(),
    )
    .unwrap();
    std::fs::write(
        sup_dir.join("image-text-to-image.json"),
        json!({
            "version": 1,
            "sheets": [{
                "model": "basic-edit",
                "reader": "basic-r",
                "kinds": ["image-text-to-image"],
                "offered": true,
                "revision": "rev-basic-edit",
                "read": "2026-12-29",
                "rules": [],
                "limits": { "aspects": ["16:9"] },
                "cannot": []
            }]
        })
        .to_string(),
    )
    .unwrap();
    let edit_profiles = FileProfiles::open(&sup_dir).unwrap();
    let edit_door = FileDoor::new(&edit45_bundle);
    let mut edit16_ord: Order = serde_json::from_value(json!({
        "contract": 1,
        "order": OrderId::mint().unwrap(),
        "kind": KIND_EDIT,
        "zone": "private",
        "inputs": [{ "role": "source", "creation": src16_ref.creation, "version": src16_ref.version }],
        "entries": { "image": "portrait-45" },
        "brief": {
            "title": "Cut wide output to portrait",
            "change": "Warm the sky.",
            "minWidth": 200,
            "alt": { "en": "Edited" },
            "rights": { "holder": "The test", "license": "LicenseRef-Test", "territories": ["001"], "audience": "general" },
            "people": []
        },
        "requestedAt": "2027-01-04T09:00:00.000Z[Europe/Zurich]"
    }))
    .unwrap();
    edit16_ord.limits.rounds = Some(2);
    let mut env_edit16 = Env::new(
        &t.store,
        &t.sink,
        &edit_door,
        Context {
            actor: Actor::rule("cgs.i.test"),
            cause: Cause::Outside(External::new("test", "prof", "edit16").unwrap()),
            run: None,
            key: IdempotencyKey::new("prof/edit16").unwrap(),
        },
    );
    env_edit16.approvals = &approvals;
    env_edit16.models = Some(&cai);
    env_edit16.profiles = Some(&edit_profiles);
    assert_eq!(
        cgs::kit::run(&Images, &edit16_ord, &env_edit16)
            .unwrap_err()
            .code,
        Code::Unavailable
    );
    let edit16_key = format!("{}.1", edit16_ord.order);
    assert_eq!(t.request_json(&edit16_key)["want"]["aspect"], "16:9");
    t.write_output_file(&edit16_key, "out.png", &img16);
    t.write_result(
        &edit16_key,
        edit16_ord.order,
        json!({
            "execution": "completed",
            "maker": "m",
            "model": "basic-edit",
            "session_id": "s-edit16",
            "outputs": [{
                "path": "out.png",
                "sha256": Digest::of(&img16).hex(),
                "media_type": "image/png",
                "size": img16.len(),
                "width": 320,
                "height": 180
            }],
            "usage": {}
        }),
    );
    let edit16_done = cgs::kit::run(&Images, &edit16_ord, &env_edit16).unwrap();
    assert_eq!(edit16_done.state, OrderState::Made);
    assert!(!t.exchange.join(format!("{}.2", edit16_ord.order)).exists());
    let edit16_px = t
        .store
        .info(edit16_done.creations[0].creation, VersionQuery::Latest)
        .unwrap()
        .outputs[0]
        .pixels
        .unwrap();
    assert_eq!((edit16_px.width, edit16_px.height), (200, 250));
}

fn toml_roundtrip_check(chain: &ChainFile) -> String {
    let mp = chain
        .step
        .iter()
        .find_map(|s| match s {
            cgs::chain::Step::Make { model_profile, .. } => model_profile.as_ref(),
            _ => None,
        })
        .expect("model_profile in chain.toml");
    format!(
        "model={:?} reader={:?} revision={:?}",
        mp.model, mp.reader, mp.revision
    )
}

#[test]
fn standin_864x1152_cuts_enlarges_and_refuses_beyond_twice_the_side() {
    use cgs::noun::MarkPosition;

    struct Fixed3x4Model {
        bytes: Vec<u8>,
        asked: std::sync::Mutex<Vec<ModelRequest>>,
    }
    impl Fixed3x4Model {
        fn new() -> Self {
            Self {
                bytes: png(&draw(864, 1152, busy)),
                asked: std::sync::Mutex::new(Vec::new()),
            }
        }
    }
    impl Models for Fixed3x4Model {
        fn exchange(&self) -> String {
            "fixed-864x1152".to_owned()
        }
        fn call(&self, req: &ModelRequest) -> Result<Option<ModelAnswer>> {
            self.asked.lock().unwrap().push(req.clone());
            Ok(Some(ModelAnswer {
                job_id: "job-864x1152".to_owned(),
                execution: Execution::Completed,
                failure_class: "none".to_owned(),
                retry_after: None,
                maker: Some("google".to_owned()),
                model: Some("gemini-4-neon-low".to_owned()),
                files: vec![ModelFile {
                    bytes: self.bytes.clone(),
                    media_type: Some("image/png".to_owned()),
                    width: Some(864),
                    height: Some(1152),
                    duration_ms: None,
                    seed: None,
                }],
                usage: Map::new(),
                cost: None,
                execution_reason: None,
            }))
        }
    }

    let t = TestEnv::new("standin-864x1152");
    let approvals = cgs::spend::StoreApprovals(&t.store);
    let prof_dir = t.dir.join("profiles");
    std::fs::create_dir_all(&prof_dir).unwrap();
    std::fs::write(
        prof_dir.join("text-to-image.json"),
        json!({
            "version": 1,
            "sheets": [{
                "model": "gemini-4-neon-low",
                "reader": "gemini",
                "kinds": ["text-to-image"],
                "offered": true,
                "revision": "rev-g4",
                "read": "2026-12-30",
                "rules": [
                    { "id": "state-aspect-in-text", "text": "State the aspect ratio in the brief.", "source": "https://example.test/gemini" }
                ],
                "limits": {
                    "aspects": ["1:1", "3:4", "16:9"],
                    "sizes": { "3:4": "864x1152" }
                },
                "cannot": []
            }]
        })
        .to_string(),
    )
    .unwrap();
    let profiles = FileProfiles::open(&prof_dir).unwrap();

    let make_ord = |min_width: u32, marks: Value| -> Order {
        let mut ord = base_order(KIND_PICTURE);
        ord.brief.insert("aspect".to_owned(), json!("4:5"));
        ord.brief.insert("minWidth".to_owned(), json!(min_width));
        ord.brief.insert("marks".to_owned(), marks);
        ord
    };

    let run_with = |ord: &Order, models: &dyn Models, prof: Option<&dyn cgs::models::Profiles>| {
        let key = format!("standin/{}", ord.order);
        let mut env = Env::new(
            &t.store,
            &t.sink,
            &t.door,
            Context {
                actor: Actor::rule("cgs.i.test"),
                cause: Cause::Outside(External::new("test", "standin", &key).unwrap()),
                run: None,
                key: IdempotencyKey::new(&key).unwrap(),
            },
        );
        env.approvals = &approvals;
        env.models = Some(models);
        env.profiles = prof;
        cgs::kit::run(&Images, ord, &env)
    };

    // 1. 4:5 at 800 wide: asks nearest aspect 3:4 without width/height in want, cuts 864x1152 -> 864x1080, moves mark.
    let m800 = Fixed3x4Model::new();
    let ord800 = make_ord(
        800,
        json!([{ "id": "heron", "what": "grey heron", "at": [640, 240, 240, 560] }]),
    );
    let out800 = run_with(&ord800, &m800, Some(&profiles)).unwrap();
    assert_eq!(out800.state, OrderState::Made);
    {
        let asked = m800.asked.lock().unwrap();
        assert_eq!(asked.len(), 1);
        let w = asked[0].want.as_ref().unwrap();
        assert_eq!(w.aspect.as_deref(), Some("3:4"));
        assert_eq!((w.min_width, w.width, w.height), (None, None, None));
        assert!(
            asked[0].brief.contains("Aspect ratio: 3:4."),
            "{}",
            asked[0].brief
        );
        assert!(
            asked[0]
                .brief
                .contains("Compose for 4:5 inside the 3:4 frame"),
            "{}",
            asked[0].brief
        );
    }
    let at800 = out800.creations[0];
    let info800 = t
        .store
        .info(at800.creation, VersionQuery::Version(at800.version))
        .unwrap();
    let px800 = info800.outputs[0].pixels.unwrap();
    assert_eq!((px800.width, px800.height), (864, 1080));
    let chain800 = t
        .store
        .chain_of(at800.creation, at800.version)
        .unwrap()
        .unwrap();
    let make800 = chain800
        .step
        .iter()
        .find_map(|s| match s {
            cgs::chain::Step::Make { settings, .. } => Some(settings),
            _ => None,
        })
        .unwrap();
    assert_eq!(
        make800.get("receivedPixels"),
        Some(&json!({ "width": 864, "height": 1152 }))
    );
    assert_eq!(
        make800.get("cut"),
        Some(&json!({ "x": 0, "y": 36, "width": 864, "height": 1080 }))
    );
    assert!(make800.get("enlargement").is_none());
    assert!(chain800.adjustments.is_empty());
    let heron800 = chain800
        .marks
        .as_ref()
        .unwrap()
        .items
        .iter()
        .find(|m| m.id == "heron")
        .unwrap();
    assert_eq!(
        heron800.position,
        MarkPosition::Coords(vec![640, 223, 240, 597])
    );

    // 2. 4:5 at 1080 wide: cuts 864x1152 -> 864x1080, enlarges to 1080x1350, recorded in chain.
    let m1080 = Fixed3x4Model::new();
    let ord1080 = make_ord(1080, json!([]));
    let out1080 = run_with(&ord1080, &m1080, Some(&profiles)).unwrap();
    assert_eq!(out1080.state, OrderState::Made);
    let at1080 = out1080.creations[0];
    let info1080 = t
        .store
        .info(at1080.creation, VersionQuery::Version(at1080.version))
        .unwrap();
    let px1080 = info1080.outputs[0].pixels.unwrap();
    assert_eq!((px1080.width, px1080.height), (1080, 1350));
    let chain1080 = t
        .store
        .chain_of(at1080.creation, at1080.version)
        .unwrap()
        .unwrap();
    let make1080 = chain1080
        .step
        .iter()
        .find_map(|s| match s {
            cgs::chain::Step::Make { settings, .. } => Some(settings),
            _ => None,
        })
        .unwrap();
    assert_eq!(
        make1080.get("receivedPixels"),
        Some(&json!({ "width": 864, "height": 1152 }))
    );
    assert_eq!(
        make1080.get("cut"),
        Some(&json!({ "x": 0, "y": 36, "width": 864, "height": 1080 }))
    );
    assert_eq!(
        make1080.get("enlargement"),
        Some(&json!({
            "from": { "width": 864, "height": 1080 },
            "to": { "width": 1080, "height": 1350 },
            "filter": "lanczos3",
            "note": "864 x 1080 made, enlarged to 1080 x 1350"
        }))
    );
    assert_eq!(chain1080.adjustments.len(), 1);
    assert_eq!(
        chain1080.adjustments[0].reason,
        "864 x 1080 made, enlarged to 1080 x 1350"
    );

    // 3a. 4:5 at 2000 wide WITH limits.size_of knowing 864x1152: refused BEFORE asking model, naming both numbers.
    let m2000_known = Fixed3x4Model::new();
    let ord2000_known = make_ord(2000, json!([]));
    let err_known = run_with(&ord2000_known, &m2000_known, Some(&profiles)).unwrap_err();
    assert_eq!(err_known.code, Code::Invalid);
    assert!(
        m2000_known.asked.lock().unwrap().is_empty(),
        "must refuse before calling model when limits.size_of knows size"
    );
    assert!(
        err_known.reason.contains("864") && err_known.reason.contains("2000"),
        "{}",
        err_known.reason
    );

    // 3b. 4:5 at 2000 wide WITHOUT limits.size_of: refused AFTER first picture, naming both numbers.
    let m2000_unknown = Fixed3x4Model::new();
    let ord2000_unknown = make_ord(2000, json!([]));
    let err_unknown = run_with(&ord2000_unknown, &m2000_unknown, None).unwrap_err();
    assert_eq!(err_unknown.code, Code::Invalid);
    assert_eq!(m2000_unknown.asked.lock().unwrap().len(), 1);
    assert!(
        err_unknown.reason.contains("864") && err_unknown.reason.contains("2000"),
        "{}",
        err_unknown.reason
    );

    // 4. Unnamed model across two sheets uses `common_rules`: intersects aspects and sizes.
    let multi_dir = t.dir.join("profiles-multi");
    std::fs::create_dir_all(&multi_dir).unwrap();
    std::fs::write(
        multi_dir.join("text-to-image.json"),
        json!({
            "version": 1,
            "sheets": [
                {
                    "model": "m-a",
                    "reader": "r-a",
                    "kinds": ["text-to-image"],
                    "offered": true,
                    "revision": "1",
                    "rules": [{ "id": "state-aspect-in-text", "text": "State aspect in brief.", "source": "https://example.test/a" }],
                    "limits": { "aspects": ["1:1", "3:4", "16:9"], "sizes": { "3:4": "864x1152" } },
                    "cannot": []
                },
                {
                    "model": "m-b",
                    "reader": "r-b",
                    "kinds": ["text-to-image"],
                    "offered": true,
                    "revision": "1",
                    "rules": [{ "id": "state-aspect-in-text", "text": "State aspect in brief.", "source": "https://example.test/b" }],
                    "limits": { "aspects": ["3:4", "16:9"], "sizes": { "3:4": "864x1152", "16:9": "1344x756" } },
                    "cannot": []
                }
            ]
        })
        .to_string(),
    )
    .unwrap();
    let multi_profiles = FileProfiles::open(&multi_dir).unwrap();
    let m_multi_2000 = Fixed3x4Model::new();
    let err_multi = run_with(
        &make_ord(2000, json!([])),
        &m_multi_2000,
        Some(&multi_profiles),
    )
    .unwrap_err();
    assert_eq!(err_multi.code, Code::Invalid);
    assert!(m_multi_2000.asked.lock().unwrap().is_empty());

    let m_multi_800 = Fixed3x4Model::new();
    let ok_multi = run_with(
        &make_ord(800, json!([])),
        &m_multi_800,
        Some(&multi_profiles),
    )
    .unwrap();
    assert_eq!(ok_multi.state, OrderState::Made);
    let asked_multi = m_multi_800.asked.lock().unwrap();
    assert_eq!(
        asked_multi[0].want.as_ref().unwrap().aspect.as_deref(),
        Some("3:4")
    );
    assert!(asked_multi[0].brief.contains("Aspect ratio: 3:4."));
    assert!(
        asked_multi[0]
            .brief
            .contains("Compose for 4:5 inside the 3:4 frame")
    );

    // 5. Enlargement limit checks height too: 3:1 at 200 wide from 100x100 -> cut 100x33, target 200x67 (> 2*33).
    assert!(cgsi::measure::check_enlargement_limit(100, 100, 100, 33, Some("3:1"), 200).is_err());

    // 6. Ordered 3:4 (no crop) with `state-aspect-in-text` states "Aspect ratio: 3:4."; without the rule it does not.
    let m_nocrop_rule = Fixed3x4Model::new();
    let mut ord_34 = make_ord(800, json!([]));
    ord_34.brief.insert("aspect".to_owned(), json!("3:4"));
    assert_eq!(
        run_with(&ord_34, &m_nocrop_rule, Some(&profiles))
            .unwrap()
            .state,
        OrderState::Made
    );
    let brief_rule = &m_nocrop_rule.asked.lock().unwrap()[0].brief;
    assert!(brief_rule.contains("Aspect ratio: 3:4."), "{brief_rule}");
    assert!(!brief_rule.contains("Compose for"), "{brief_rule}");

    let m_nocrop_plain = Fixed3x4Model::new();
    let mut ord_34_plain = make_ord(800, json!([]));
    ord_34_plain.brief.insert("aspect".to_owned(), json!("3:4"));
    ord_34_plain
        .brief
        .insert("title".to_owned(), json!("No-rule 3:4 picture"));
    assert_eq!(
        run_with(&ord_34_plain, &m_nocrop_plain, None)
            .unwrap()
            .state,
        OrderState::Made
    );
    let brief_plain = &m_nocrop_plain.asked.lock().unwrap()[0].brief;
    assert!(!brief_plain.contains("Aspect ratio:"), "{brief_plain}");
}

#[test]
fn mark_in_the_way_fails_round_with_reason_and_shifts_crop_when_clear() {
    struct SequenceModel {
        images: Vec<Vec<u8>>,
        asked: std::sync::Mutex<Vec<ModelRequest>>,
    }
    impl Models for SequenceModel {
        fn exchange(&self) -> String {
            "seq-mark".to_owned()
        }
        fn call(&self, req: &ModelRequest) -> Result<Option<ModelAnswer>> {
            let mut asked = self.asked.lock().unwrap();
            let bytes = self.images[asked.len()].clone();
            asked.push(req.clone());
            Ok(Some(ModelAnswer {
                job_id: format!("job-seq-{}", asked.len()),
                execution: Execution::Completed,
                failure_class: "none".to_owned(),
                retry_after: None,
                maker: Some("m".to_owned()),
                model: Some("m1".to_owned()),
                files: vec![ModelFile {
                    bytes,
                    media_type: Some("image/png".to_owned()),
                    width: Some(864),
                    height: Some(1152),
                    duration_ms: None,
                    seed: None,
                }],
                usage: Map::new(),
                cost: None,
                execution_reason: None,
            }))
        }
    }

    let t = TestEnv::new("mark-in-the-way");
    let img_3x4 = png(&draw(864, 1152, busy));
    let img_4x5 = png(&draw(864, 1080, busy));

    // Top and bottom marks leave no 1080-tall slice out of 1152 without cutting one:
    // round 1 fails with mark reason in prompt of round 2; round 2 returns 4:5 and succeeds.
    let mut ord = base_order(KIND_PICTURE);
    ord.limits.rounds = Some(2);
    ord.brief.insert("aspect".to_owned(), json!("4:5"));
    ord.brief.insert("minWidth".to_owned(), json!(800));
    ord.brief.insert(
        "marks".to_owned(),
        json!([
            { "id": "sky", "what": "upper edge", "at": [400, 10, 100, 40] },
            { "id": "reeds", "what": "lower edge", "at": [400, 950, 100, 40] }
        ]),
    );
    let seq = SequenceModel {
        images: vec![img_3x4.clone(), img_4x5],
        asked: std::sync::Mutex::new(Vec::new()),
    };
    let key = format!("mark-way/{}", ord.order);
    let mut env = Env::new(
        &t.store,
        &t.sink,
        &t.door,
        Context {
            actor: Actor::rule("cgs.i.test"),
            cause: Cause::Outside(External::new("test", "mark-way", &key).unwrap()),
            run: None,
            key: IdempotencyKey::new(&key).unwrap(),
        },
    );
    env.models = Some(&seq);
    let done = cgs::kit::run(&Images, &ord, &env).unwrap();
    assert_eq!(done.state, OrderState::Made);
    let asked = seq.asked.lock().unwrap();
    assert_eq!(asked.len(), 2);
    assert!(
        asked[1].brief.contains("sky") && asked[1].brief.contains("reeds"),
        "round 2 brief must carry mark reason: {}",
        asked[1].brief
    );

    // Single mark near top [400, 10, 100, 100]: crop shifts up instead of centering, keeping mark intact.
    let mut shift_ord = base_order(KIND_PICTURE);
    shift_ord.brief.insert("aspect".to_owned(), json!("4:5"));
    shift_ord.brief.insert("minWidth".to_owned(), json!(800));
    shift_ord.brief.insert(
        "marks".to_owned(),
        json!([{ "id": "crest", "what": "top crest", "at": [400, 10, 100, 100] }]),
    );
    let seq_shift = SequenceModel {
        images: vec![img_3x4],
        asked: std::sync::Mutex::new(Vec::new()),
    };
    let skey = format!("mark-shift/{}", shift_ord.order);
    let mut senv = Env::new(
        &t.store,
        &t.sink,
        &t.door,
        Context {
            actor: Actor::rule("cgs.i.test"),
            cause: Cause::Outside(External::new("test", "mark-shift", &skey).unwrap()),
            run: None,
            key: IdempotencyKey::new(&skey).unwrap(),
        },
    );
    senv.models = Some(&seq_shift);
    let sdone = cgs::kit::run(&Images, &shift_ord, &senv).unwrap();
    assert_eq!(sdone.state, OrderState::Made);
    let at_shift = sdone.creations[0];
    let px = t
        .store
        .info(at_shift.creation, VersionQuery::Latest)
        .unwrap()
        .outputs[0]
        .pixels
        .unwrap();
    assert_eq!((px.width, px.height), (864, 1080));
    let shift_chain = t
        .store
        .chain_of(at_shift.creation, at_shift.version)
        .unwrap()
        .unwrap();
    let shift_make = shift_chain
        .step
        .iter()
        .find_map(|s| match s {
            cgs::chain::Step::Make { settings, .. } => Some(settings),
            _ => None,
        })
        .unwrap();
    assert_eq!(
        shift_make.get("cut"),
        Some(&json!({ "x": 0, "y": 11, "width": 864, "height": 1080 }))
    );
    let crest = shift_chain
        .marks
        .as_ref()
        .unwrap()
        .items
        .iter()
        .find(|m| m.id == "crest")
        .unwrap();
    assert_eq!(
        crest.position,
        cgs::noun::MarkPosition::Coords(vec![400, 0, 100, 107])
    );

    // Mark blocking cut even when uncut 1344x768 (7:4) is within 2% slack of 16:9 (1.56% off):
    // round 1 must fail with the mark reason into round 2, never finish Made with uncut image.
    let img_7x4 = png(&draw(1344, 768, busy));
    let img_16x9 = png(&draw(1344, 756, busy));
    let mut slack_ord = base_order(KIND_PICTURE);
    slack_ord.limits.rounds = Some(2);
    slack_ord.brief.insert("aspect".to_owned(), json!("16:9"));
    slack_ord.brief.insert("minWidth".to_owned(), json!(1280));
    slack_ord.brief.insert(
        "marks".to_owned(),
        json!([
            { "id": "top", "what": "top edge", "at": [400, 0, 100, 20] },
            { "id": "bottom", "what": "bottom edge", "at": [400, 980, 100, 20] }
        ]),
    );
    let seq_slack = SequenceModel {
        images: vec![img_7x4, img_16x9],
        asked: std::sync::Mutex::new(Vec::new()),
    };
    let sl_key = format!("mark-slack/{}", slack_ord.order);
    let mut sl_env = Env::new(
        &t.store,
        &t.sink,
        &t.door,
        Context {
            actor: Actor::rule("cgs.i.test"),
            cause: Cause::Outside(External::new("test", "mark-slack", &sl_key).unwrap()),
            run: None,
            key: IdempotencyKey::new(&sl_key).unwrap(),
        },
    );
    sl_env.models = Some(&seq_slack);
    let sl_done = cgs::kit::run(&Images, &slack_ord, &sl_env).unwrap();
    assert_eq!(sl_done.state, OrderState::Made);
    let sl_asked = seq_slack.asked.lock().unwrap();
    assert_eq!(sl_asked.len(), 2, "must fail round 1 and retry in round 2");
    assert!(
        sl_asked[1].brief.contains("top") && sl_asked[1].brief.contains("bottom"),
        "round 2 brief must name blocked marks: {}",
        sl_asked[1].brief
    );
}
