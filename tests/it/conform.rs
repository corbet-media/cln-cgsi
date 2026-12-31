use std::path::{Path, PathBuf};
use std::process::Command;

use cgs::middle::conform::{GeneratorRun, conform_generator};
use cgs::noun::{Digest, Order};
use cgsi::brief::{PictureBrief, parse_ratio};
use serde_json::json;

use crate::common::{draw, png};

fn seed_cai_for_orders(bin: &str, orders_dir: &Path, door_path: &Path, label: &str) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("cgsi-{label}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let cai_dir = root.join("cai");
    let store_dir = root.join("seed-store");
    std::fs::create_dir_all(&cai_dir).unwrap();

    for entry in std::fs::read_dir(orders_dir).unwrap() {
        let entry = entry.unwrap();
        if !entry.file_type().unwrap().is_file() {
            continue;
        }
        let ord_path = entry.path();
        let bytes = std::fs::read(&ord_path).unwrap();
        let order: Order = serde_json::from_slice(&bytes).unwrap();
        let brief = PictureBrief::from_map(&order.brief).unwrap();

        // Run once so FileCai writes the exact request.json before we stage out/.
        let _ = Command::new(bin)
            .args([
                "run",
                "--order",
                ord_path.to_str().unwrap(),
                "--store",
                store_dir.to_str().unwrap(),
                "--door",
                door_path.to_str().unwrap(),
                "--cai",
                cai_dir.to_str().unwrap(),
            ])
            .output()
            .unwrap();

        let key = format!("{}.1", order.order);
        assert!(
            cai_dir.join(&key).join("request.json").is_file(),
            "order {} did not write cai request {key}",
            ord_path.display()
        );

        let ratio = brief
            .aspect
            .as_deref()
            .and_then(parse_ratio)
            .unwrap_or(4.0 / 3.0);
        let width = brief.min_width.max(160);
        let height = ((f64::from(width) / ratio).round() as u32).max(160);
        let transparent = brief.transparent.unwrap_or(false);

        let img = png(&draw(width, height, |x, y| {
            if transparent && (x < width / 8 || y < height / 8) {
                [0, 0, 0, 0]
            } else {
                [
                    (35 + (x * 11 + y * 7) % 185) as u8,
                    (45 + (x * 5 + y * 13) % 175) as u8,
                    (60 + (x * 17 + y * 3) % 165) as u8,
                    255,
                ]
            }
        }));

        let out_dir = cai_dir.join(&key).join("out");
        std::fs::create_dir_all(&out_dir).unwrap();
        std::fs::write(out_dir.join("picture.png"), &img).unwrap();
        std::fs::write(
            out_dir.join("result.json"),
            json!({
                "version": 1,
                "order_id": order.order.to_string(),
                "slice_id": order.order.to_string(),
                "request_id": key,
                "job_id": format!("conform-{}", order.order),
                "execution": "completed",
                "failure_class": "none",
                "maker": "conform-stub",
                "model": "stub-image-v1",
                "session_id": format!("sess-{}", order.order),
                "outputs": [{
                    "path": "picture.png",
                    "sha256": Digest::of(&img).hex(),
                    "media_type": "image/png",
                    "size": img.len(),
                    "width": width,
                    "height": height
                }],
                "usage": {}
            })
            .to_string(),
        )
        .unwrap();
    }

    cai_dir
}

#[test]
fn conform_generator_passes_eight_to_twelve_ordinary_orders() {
    let bin = env!("CARGO_BIN_EXE_cgsi");
    let orders_dir = Path::new("orders");
    let door_path = Path::new("tests/it/fixtures/door.json");

    let count = std::fs::read_dir(orders_dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .count();
    assert!(
        (8..=12).contains(&count),
        "expected 8..=12 orders in orders/, found {count}"
    );

    let seed_cai = seed_cai_for_orders(bin, orders_dir, door_path, "conform-lib");
    let findings = conform_generator(&GeneratorRun {
        program: Path::new(bin),
        orders: orders_dir,
        door: door_path,
        pieces: None,
        clients: None,
        campaigns: None,
        routes: None,
        cai: Some(&seed_cai),
        tools: None,
    })
    .unwrap();
    assert!(
        findings.is_empty(),
        "cgs conform --generator findings: {findings:#?}"
    );

    let cli_cai = seed_cai_for_orders(bin, orders_dir, door_path, "conform-cli");
    let out = Command::new(bin)
        .args([
            "conform",
            "--generator",
            bin,
            "--door",
            door_path.to_str().unwrap(),
            "--cai",
            cli_cai.to_str().unwrap(),
            orders_dir.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "cgsi conform failed:\n{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}
