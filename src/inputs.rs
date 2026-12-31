//! The pictures of an order and positive `cds` examples, as the model is given them.

use std::collections::BTreeMap;

use cgs::Code;
use cgs::descriptions::EntryView;
use cgs::kit::InputBlob;
use cgs::models::ModelInput;

use crate::brief::{KIND_EDIT, KIND_PICTURE};
use crate::{Refusal, Result, measure};

/// Whether `media_type` is one of the decoded picture formats (`image/png`, `image/jpeg`,
/// `image/webp`).
fn is_supported_image(media_type: &str) -> bool {
    measure::TYPES.iter().any(|(_, m)| *m == media_type)
}

/// The file ending of a picture type, for the name the file travels under.
fn ending(media_type: &str) -> &'static str {
    match media_type {
        "image/png" => ".png",
        "image/jpeg" => ".jpg",
        "image/webp" => ".webp",
        _ => "",
    }
}

/// The supported raster pictures of a role. A film's contact sheet is for whoever judges, and
/// vector/non-raster formats such as `image/svg+xml` are skipped.
fn pictures(blobs: &[InputBlob]) -> Vec<&InputBlob> {
    blobs
        .iter()
        .filter(|b| is_supported_image(&b.descriptor.media_type))
        .filter(|b| b.output.as_ref().is_none_or(|o| o.role != "sheet"))
        .collect()
}

/// Pixel dimensions `(width, height)` of the `source` input picture, when present.
pub fn source_pixels(inputs: &BTreeMap<String, Vec<InputBlob>>) -> Option<(u32, u32)> {
    let blob = inputs
        .get("source")
        .and_then(|b| pictures(b).into_iter().next())?;
    if let Some(px) = blob.output.as_ref().and_then(|o| o.pixels) {
        return Some((px.width, px.height));
    }
    let decoded = measure::open(&blob.bytes).ok()?;
    Some(decoded.pixels.dimensions())
}

/// Greatest common divisor for expressing source dimensions as a reduced `W:H` aspect string.
pub fn aspect_of(width: u32, height: u32) -> Option<String> {
    if width == 0 || height == 0 {
        return None;
    }
    let (mut a, mut b) = (width, height);
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    Some(format!("{}:{}", width / a, height / a))
}

/// Builds the model inputs for `image.picture` (`reference`) or `image.edit` (`source`, optional
/// `mask`, optional `reference`), plus any readable positive `cds` example images.
pub fn model_inputs(
    kind: &str,
    inputs: &BTreeMap<String, Vec<InputBlob>>,
    entries: &BTreeMap<String, EntryView>,
) -> Result<Vec<ModelInput>> {
    let roles: &[(&str, bool)] = match kind {
        KIND_PICTURE => {
            if let Some(bad) = ["source", "mask"]
                .into_iter()
                .find(|r| inputs.contains_key(*r))
            {
                return Err(Refusal::invalid(format!(
                    "input {bad:?}: use kind {KIND_EDIT} to change or mask an existing picture"
                )));
            }
            &[("reference", false)]
        }
        KIND_EDIT => {
            if !inputs.contains_key("source") {
                return Err(Refusal::invalid(
                    "input source: image.edit requires one source picture",
                ));
            }
            &[("reference", false), ("source", true), ("mask", true)]
        }
        other => {
            return Err(Refusal::invalid(format!("cgsi makes no kind {other:?}")));
        }
    };

    if let Some(role) = inputs
        .keys()
        .find(|role| !roles.iter().any(|r| r.0 == role.as_str()))
    {
        let expected = match kind {
            KIND_PICTURE => "reference",
            _ => "reference, source, and mask",
        };
        return Err(Refusal::invalid(format!(
            "input {role:?}: {kind} takes {expected}"
        )));
    }
    if inputs.contains_key("mask") && !inputs.contains_key("source") {
        return Err(Refusal::invalid(
            "input mask: only together with the source it marks",
        ));
    }

    let mut given = Vec::new();
    for &(role, single) in roles {
        let Some(blobs) = inputs.get(role) else {
            continue;
        };
        let pics = pictures(blobs);
        if pics.is_empty() || (single && pics.len() > 1) {
            let wanted = if single { "one" } else { "at least one" };
            return Err(Refusal::invalid(format!(
                "input {role}: needs {wanted} picture, has {}",
                pics.len()
            )));
        }
        for (i, blob) in pics.into_iter().enumerate() {
            let media_type = blob.descriptor.media_type.clone();
            let number = if single {
                String::new()
            } else {
                format!("-{}", i + 1)
            };
            given.push(ModelInput {
                path: format!("{role}{number}{}", ending(&media_type)),
                media_type,
                role: role.to_owned(),
                bytes: blob.bytes.clone(),
                language: None,
            });
        }
    }

    // Attach readable positive `cds` example pictures as reference inputs when `--pieces` is present.
    let mut ex_idx = 0usize;
    for (cat, entry) in entries {
        for ex in &entry.examples {
            if !ex.like {
                continue;
            }
            for file in &ex.files {
                if !is_supported_image(&file.descriptor.media_type) {
                    continue;
                }
                match file.read() {
                    Ok(bytes) => {
                        ex_idx += 1;
                        given.push(ModelInput {
                            path: format!(
                                "example-{cat}-{ex_idx}{}",
                                ending(&file.descriptor.media_type)
                            ),
                            media_type: file.descriptor.media_type.clone(),
                            role: "reference".to_owned(),
                            bytes,
                            language: None,
                        });
                    }
                    Err(refusal) if refusal.code == Code::NotFound => {
                        // Bundle ran without `--pieces`; example prose note still travels in prompt.
                    }
                    Err(refusal) => return Err(refusal),
                }
            }
        }
    }

    Ok(given)
}
