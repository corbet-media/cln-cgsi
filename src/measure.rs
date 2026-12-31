//! Reading a picture that came from a model: its real type, that it is whole, and its pixels.
//!
//! A decoder alone is not enough for "whole": some accept a file that was cut off and fill in the
//! rest. So the container is walked to its end marker first.

use std::io::Cursor;

use cgs_colour::srgb_to_linear;
use image::imageops::{FilterType, crop_imm, resize};
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, RgbaImage};

use crate::Refusal;
use crate::brief::{BriefMark, parse_aspect_pair};

/// The picture types that are accepted.
pub const TYPES: [(ImageFormat, &str); 3] = [
    (ImageFormat::Png, "image/png"),
    (ImageFormat::Jpeg, "image/jpeg"),
    (ImageFormat::WebP, "image/webp"),
];

/// A decoded picture.
#[derive(Debug)]
pub struct Decoded {
    /// What the bytes really are, whatever was said of them.
    pub media_type: &'static str,
    /// As shown: a rotation stated in the file is applied.
    pub pixels: RgbaImage,
}

fn number<const N: usize>(bytes: &[u8], at: usize) -> Option<[u8; N]> {
    bytes.get(at..at.checked_add(N)?)?.try_into().ok()
}

const CUT_OFF: &str = "the file is cut off";
const ANIMATED: &str = "it is an animation, not one picture";

/// Chunks of a PNG up to `IEND`.
fn walk_png(bytes: &[u8]) -> Result<(), &'static str> {
    let mut at = 8;
    loop {
        let length = u32::from_be_bytes(number(bytes, at).ok_or(CUT_OFF)?) as usize;
        let kind: [u8; 4] = number(bytes, at + 4).ok_or(CUT_OFF)?;
        at = at.saturating_add(length).saturating_add(12);
        match &kind {
            _ if at > bytes.len() => return Err(CUT_OFF),
            b"acTL" => return Err(ANIMATED),
            b"IEND" => return Ok(()),
            _ => {}
        }
    }
}

/// The RIFF length of a WebP and its chunks.
fn walk_webp(bytes: &[u8]) -> Result<(), &'static str> {
    let end = u32::from_le_bytes(number(bytes, 4).ok_or(CUT_OFF)?) as usize;
    let end = end.saturating_add(8);
    if end > bytes.len() {
        return Err(CUT_OFF);
    }
    let mut at = 12;
    while at < end {
        let kind: [u8; 4] = number(bytes, at).ok_or(CUT_OFF)?;
        let length = u32::from_le_bytes(number(bytes, at + 4).ok_or(CUT_OFF)?) as usize;
        if &kind == b"ANIM" {
            return Err(ANIMATED);
        }
        // Chunks are padded to an even length.
        at = at.saturating_add(length + length % 2 + 8);
        if at > end {
            return Err(CUT_OFF);
        }
    }
    Ok(())
}

/// Segments of a JPEG up to the end-of-image marker. A plain search for that marker would be
/// fooled by the thumbnail a camera keeps inside the file.
fn walk_jpeg(bytes: &[u8]) -> Result<(), &'static str> {
    let byte = |at: usize| bytes.get(at).copied().ok_or(CUT_OFF);
    let mut at = 2;
    loop {
        if byte(at)? != 0xFF {
            return Err("the file is broken");
        }
        while byte(at)? == 0xFF {
            at += 1;
        }
        let marker = byte(at)?;
        at += 1;
        match marker {
            0xD9 => return Ok(()),
            // Markers that stand alone.
            0x01 | 0xD0..=0xD8 => continue,
            _ => {}
        }
        let length = usize::from(u16::from_be_bytes(number(bytes, at).ok_or(CUT_OFF)?));
        if length < 2 {
            return Err("the file is broken");
        }
        at += length;
        if marker == 0xDA {
            // Picture data follows a scan header; in it `FF 00` and restarts are not markers.
            while !(byte(at)? == 0xFF && !matches!(byte(at + 1)?, 0x00 | 0xD0..=0xD7 | 0xFF)) {
                at += 1;
            }
        }
    }
}

/// Decodes a picture completely, else says why it cannot be used.
pub fn open(bytes: &[u8]) -> Result<Decoded, String> {
    let guessed = image::guess_format(bytes).ok();
    let (format, media_type) = TYPES
        .into_iter()
        .find(|(format, _)| Some(*format) == guessed)
        .ok_or("the file is no PNG, JPEG or WebP picture")?;
    match format {
        ImageFormat::Png => walk_png(bytes),
        ImageFormat::Jpeg => walk_jpeg(bytes),
        _ => walk_webp(bytes),
    }?;
    let fault = |e: image::ImageError| format!("it does not decode: {e}");
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    reader.no_limits();
    let mut decoder = reader.into_decoder().map_err(fault)?;
    let orientation = decoder.orientation().map_err(fault)?;
    let mut picture = DynamicImage::from_decoder(decoder).map_err(fault)?;
    picture.apply_orientation(orientation);
    Ok(Decoded {
        media_type,
        pixels: picture.into_rgba8(),
    })
}

/// CIELAB D65 luminance and chroma summary across opaque (`alpha > 0`) pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LabMetrics {
    pub opaque_pixels: usize,
    pub median_l: f64,
    pub l_span: f64,
    pub chroma_p90: f64,
    pub chroma_max: f64,
}

fn lab_f(t: f64) -> f64 {
    if t > 216.0 / 24389.0 {
        t.cbrt()
    } else {
        (24389.0 / 27.0 * t + 16.0) / 116.0
    }
}

fn percentile_sorted(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = ((sorted.len() - 1) as f64 * p.clamp(0.0, 1.0)).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

/// Computes CIELAB `L*` and `C*` statistics from decoded RGBA pixels (`alpha > 0`).
pub fn lab_metrics(pixels: &RgbaImage) -> LabMetrics {
    let mut ls = Vec::with_capacity((pixels.width() * pixels.height()) as usize);
    let mut cs = Vec::with_capacity(ls.capacity());
    let mut c_max = 0.0_f64;

    for px in pixels.pixels() {
        if px.0[3] == 0 {
            continue;
        }
        let r = srgb_to_linear(f64::from(px.0[0]) / 255.0);
        let g = srgb_to_linear(f64::from(px.0[1]) / 255.0);
        let b = srgb_to_linear(f64::from(px.0[2]) / 255.0);

        let x = (0.4124564 * r + 0.3575761 * g + 0.1804375 * b) / 0.95047;
        let y = 0.2126729 * r + 0.7151522 * g + 0.0721750 * b;
        let z = (0.0193339 * r + 0.1191920 * g + 0.9503041 * b) / 1.08883;

        let fx = lab_f(x);
        let fy = lab_f(y);
        let fz = lab_f(z);

        let l_star = 116.0 * fy - 16.0;
        let a_star = 500.0 * (fx - fy);
        let b_star = 200.0 * (fy - fz);
        let chroma = (a_star * a_star + b_star * b_star).sqrt();

        c_max = c_max.max(chroma);
        ls.push(l_star);
        cs.push(chroma);
    }

    if ls.is_empty() {
        return LabMetrics {
            opaque_pixels: 0,
            median_l: 0.0,
            l_span: 0.0,
            chroma_p90: 0.0,
            chroma_max: 0.0,
        };
    }

    ls.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    cs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));

    LabMetrics {
        opaque_pixels: ls.len(),
        median_l: percentile_sorted(&ls, 0.50),
        l_span: percentile_sorted(&ls, 0.95) - percentile_sorted(&ls, 0.05),
        chroma_p90: percentile_sorted(&cs, 0.90),
        chroma_max: c_max,
    }
}

/// Crop rectangle on `(orig_width, orig_height)` to match the ordered shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CropPlan {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub orig_width: u32,
    pub orig_height: u32,
}

impl CropPlan {
    pub fn is_cropped(&self) -> bool {
        self.width != self.orig_width || self.height != self.orig_height
    }
}

/// Result of fitting a decoded model picture to the ordered shape and minimum width.
pub struct FittedPicture {
    pub bytes: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub orig_width: u32,
    pub orig_height: u32,
    pub cut: Option<CropPlan>,
    pub enlarged_from: Option<(u32, u32)>,
    pub marks: Vec<BriefMark>,
    pub mark_blocked: Option<String>,
}

/// Smallest cut of `(orig_w, orig_h)` to match `aspect` (`W:H`).
pub fn crop_dimensions(orig_w: u32, orig_h: u32, aspect: Option<&str>) -> (u32, u32) {
    let Some((aw, ah)) = aspect.and_then(parse_aspect_pair) else {
        return (orig_w, orig_h);
    };
    let left = u64::from(orig_w) * u64::from(ah);
    let right = u64::from(orig_h) * u64::from(aw);
    if left == right {
        (orig_w, orig_h)
    } else if left > right {
        let cw = ((f64::from(orig_h) * f64::from(aw)) / f64::from(ah)).round() as u32;
        (cw.clamp(1, orig_w), orig_h)
    } else {
        let ch = ((f64::from(orig_w) * f64::from(ah)) / f64::from(aw)).round() as u32;
        (orig_w, ch.clamp(1, orig_h))
    }
}

/// Target `(width, height)` when enlarging from `(crop_w, crop_h)` to at least `min_width`.
pub fn target_dimensions(
    crop_w: u32,
    crop_h: u32,
    aspect: Option<&str>,
    min_width: u32,
) -> (u32, u32) {
    if crop_w >= min_width {
        return (crop_w, crop_h);
    }
    let h = if let Some((aw, ah)) = aspect.and_then(parse_aspect_pair) {
        ((f64::from(min_width) * f64::from(ah)) / f64::from(aw)).round() as u32
    } else {
        ((f64::from(min_width) * f64::from(crop_h)) / f64::from(crop_w).max(1.0)).round() as u32
    };
    (min_width, h.max(1))
}

/// Refuses when enlargement exceeds twice the side on width or height, naming both sizes.
pub fn check_enlargement_limit(
    orig_w: u32,
    orig_h: u32,
    crop_w: u32,
    crop_h: u32,
    aspect: Option<&str>,
    min_width: u32,
) -> crate::Result<()> {
    let (target_w, target_h) = target_dimensions(crop_w, crop_h, aspect, min_width);
    if target_w <= crop_w.saturating_mul(2) && target_h <= crop_h.saturating_mul(2) {
        return Ok(());
    }
    if crop_w == orig_w && crop_h == orig_h {
        Err(Refusal::invalid(format!(
            "minWidth: ordered {target_w} x {target_h} needs more than 2x enlargement from {crop_w} x {crop_h}"
        )))
    } else {
        Err(Refusal::invalid(format!(
            "minWidth: ordered {target_w} x {target_h} needs more than 2x enlargement from {crop_w} x {crop_h} (cut from {orig_w} x {orig_h})"
        )))
    }
}

fn mark_span_milli(mark: &BriefMark, orig_side: u32, horizontal: bool) -> (u64, u64) {
    let idx = usize::from(!horizontal);
    let start = u64::from(mark.at[idx]);
    let end = if mark.at.len() == 4 {
        start + u64::from(mark.at[idx + 2])
    } else {
        start
    };
    (start * u64::from(orig_side), end * u64::from(orig_side))
}

/// Chooses the crop window matching `aspect` while keeping every mark intact.
pub fn plan_crop(
    orig_w: u32,
    orig_h: u32,
    aspect: Option<&str>,
    marks: &[BriefMark],
) -> std::result::Result<CropPlan, String> {
    let (crop_w, crop_h) = crop_dimensions(orig_w, orig_h, aspect);
    if crop_w == orig_w && crop_h == orig_h {
        return Ok(CropPlan {
            x: 0,
            y: 0,
            width: orig_w,
            height: orig_h,
            orig_width: orig_w,
            orig_height: orig_h,
        });
    }
    let horizontal = crop_w < orig_w;
    let (orig_side, crop_side) = if horizontal {
        (orig_w, crop_w)
    } else {
        (orig_h, crop_h)
    };
    let max_offset = orig_side - crop_side;
    let crop_milli = u64::from(crop_side) * 1000;

    let mut lo: u32 = 0;
    let mut hi: u32 = max_offset;
    let mut lo_mark: Option<&BriefMark> = None;
    let mut hi_mark: Option<&BriefMark> = None;
    for mark in marks {
        let (m_lo_milli, m_hi_milli) = mark_span_milli(mark, orig_side, horizontal);
        if m_hi_milli.saturating_sub(m_lo_milli) > crop_milli {
            let shape = aspect.unwrap_or("ordered");
            return Err(format!(
                "cutting {orig_w}x{orig_h} to {shape} would cut through mark \"{}\"",
                mark.id
            ));
        }
        let req_lo = (m_hi_milli.saturating_sub(crop_milli).div_ceil(1000) as u32).min(max_offset);
        let req_hi = ((m_lo_milli / 1000) as u32).min(max_offset);
        if req_lo >= lo {
            lo = req_lo;
            lo_mark = Some(mark);
        }
        if req_hi <= hi {
            hi = req_hi;
            hi_mark = Some(mark);
        }
    }
    if lo > hi {
        let shape = aspect.unwrap_or("ordered");
        let names = match (hi_mark, lo_mark) {
            (Some(a), Some(b)) if a.id != b.id => {
                format!("marks \"{}\" and \"{}\"", a.id, b.id)
            }
            (Some(a), _) | (_, Some(a)) => format!("mark \"{}\"", a.id),
            (None, None) => "named marks".to_owned(),
        };
        return Err(format!(
            "cutting {orig_w}x{orig_h} to {shape} would cut through {names}"
        ));
    }
    let offset = (max_offset / 2).clamp(lo, hi);
    let (x, y) = if horizontal { (offset, 0) } else { (0, offset) };
    Ok(CropPlan {
        x,
        y,
        width: crop_w,
        height: crop_h,
        orig_width: orig_w,
        orig_height: orig_h,
    })
}

fn map_coord(milli: u64, crop_off: u32, crop_side: u32) -> u32 {
    let rel = milli.saturating_sub(u64::from(crop_off) * 1000);
    let side = u64::from(crop_side.max(1));
    ((rel + side / 2) / side).min(1000) as u32
}

/// Moves `marks[].at` from original frame coordinates to the cropped frame.
pub fn move_marks(marks: &[BriefMark], plan: &CropPlan) -> Vec<BriefMark> {
    if !plan.is_cropped() {
        return marks.to_vec();
    }
    marks
        .iter()
        .map(|m| {
            let mut moved = m.clone();
            let x0 = u64::from(m.at[0]) * u64::from(plan.orig_width);
            let y0 = u64::from(m.at[1]) * u64::from(plan.orig_height);
            let nx0 = map_coord(x0, plan.x, plan.width);
            let ny0 = map_coord(y0, plan.y, plan.height);
            if m.at.len() == 4 {
                let x1 = u64::from(m.at[0] + m.at[2]) * u64::from(plan.orig_width);
                let y1 = u64::from(m.at[1] + m.at[3]) * u64::from(plan.orig_height);
                let nw = map_coord(x1, plan.x, plan.width).saturating_sub(nx0).max(1);
                let nh = map_coord(y1, plan.y, plan.height)
                    .saturating_sub(ny0)
                    .max(1);
                moved.at = vec![nx0.min(1000 - nw), ny0.min(1000 - nh), nw, nh];
            } else {
                moved.at = vec![nx0, ny0];
            }
            moved
        })
        .collect()
}

fn encode_image(pixels: &RgbaImage, media_type: &str) -> std::result::Result<Vec<u8>, String> {
    let format = TYPES
        .into_iter()
        .find(|(_, mt)| *mt == media_type)
        .map(|(f, _)| f)
        .ok_or_else(|| format!("unsupported image media_type {media_type:?}"))?;
    let image = match format {
        ImageFormat::Jpeg => {
            DynamicImage::ImageRgb8(DynamicImage::ImageRgba8(pixels.clone()).into_rgb8())
        }
        _ => DynamicImage::ImageRgba8(pixels.clone()),
    };
    let mut out = Cursor::new(Vec::new());
    image
        .write_to(&mut out, format)
        .map_err(|e| format!("encode {media_type}: {e}"))?;
    Ok(out.into_inner())
}

/// Decodes `bytes` and cuts/enlarges to `aspect` and `min_width` when valid; leaves corrupt or
/// wrong-format files untouched so `i.format` fails into the next round.
pub fn fit_picture(
    bytes: &[u8],
    stated_media_type: &str,
    aspect: Option<&str>,
    min_width: u32,
    marks: &[BriefMark],
) -> crate::Result<FittedPicture> {
    let Ok(decoded) = open(bytes) else {
        return Ok(FittedPicture {
            bytes: bytes.to_vec(),
            width: 0,
            height: 0,
            orig_width: 0,
            orig_height: 0,
            cut: None,
            enlarged_from: None,
            marks: marks.to_vec(),
            mark_blocked: None,
        });
    };
    if decoded.media_type != stated_media_type {
        let (w, h) = decoded.pixels.dimensions();
        return Ok(FittedPicture {
            bytes: bytes.to_vec(),
            width: w,
            height: h,
            orig_width: w,
            orig_height: h,
            cut: None,
            enlarged_from: None,
            marks: marks.to_vec(),
            mark_blocked: None,
        });
    }
    let (orig_w, orig_h) = decoded.pixels.dimensions();
    let (would_w, would_h) = crop_dimensions(orig_w, orig_h, aspect);
    check_enlargement_limit(orig_w, orig_h, would_w, would_h, aspect, min_width)?;

    let plan = match plan_crop(orig_w, orig_h, aspect, marks) {
        Ok(p) => p,
        Err(why) => {
            return Ok(FittedPicture {
                bytes: bytes.to_vec(),
                width: orig_w,
                height: orig_h,
                orig_width: orig_w,
                orig_height: orig_h,
                cut: None,
                enlarged_from: None,
                marks: marks.to_vec(),
                mark_blocked: Some(why),
            });
        }
    };

    let needs_enlarge = plan.width < min_width;
    if !plan.is_cropped() && !needs_enlarge {
        return Ok(FittedPicture {
            bytes: bytes.to_vec(),
            width: orig_w,
            height: orig_h,
            orig_width: orig_w,
            orig_height: orig_h,
            cut: None,
            enlarged_from: None,
            marks: marks.to_vec(),
            mark_blocked: None,
        });
    }

    let mut working = if plan.is_cropped() {
        crop_imm(&decoded.pixels, plan.x, plan.y, plan.width, plan.height).to_image()
    } else {
        decoded.pixels
    };
    let (target_w, target_h) = if needs_enlarge {
        let (tw, th) = target_dimensions(plan.width, plan.height, aspect, min_width);
        working = resize(&working, tw, th, FilterType::Lanczos3);
        (tw, th)
    } else {
        (plan.width, plan.height)
    };
    let out_bytes = encode_image(&working, stated_media_type).map_err(Refusal::unavailable)?;
    let moved_marks = move_marks(marks, &plan);
    Ok(FittedPicture {
        bytes: out_bytes,
        width: target_w,
        height: target_h,
        orig_width: orig_w,
        orig_height: orig_h,
        cut: plan.is_cropped().then_some(plan),
        enlarged_from: needs_enlarge.then_some((plan.width, plan.height)),
        marks: moved_marks,
        mark_blocked: None,
    })
}
