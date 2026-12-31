//! The checks of a picture, run on the file after cutting and enlarging by code.
//!
//! Every failure here is the model's: the next round goes to another offer or higher.

use std::collections::BTreeMap;

use cgs::descriptions::{EntryCheck, EntryView, MadeEntryCheck};
use cgs::kit::{Check, Fault, Finding, Made, MadeOutput, Make};
use cgs::noun::{CdsqAnswer, CheckDecl, Judge};
use cgs::reason::{Cause, ReasonCode};
use image::{Rgba, RgbaImage};

use crate::brief::{KIND_EDIT, PictureBrief, brief_fields, parse_ratio};
use crate::inputs;
use crate::measure::{self, Decoded};
use crate::style::{Contrast, LightKey, ResolvedStyle, Saturation};

/// Id and reason code of each check.
pub const CHECKS: [(&str, ReasonCode); 8] = [
    ("i.format", ReasonCode::Format),
    ("i.shape", ReasonCode::Dimensions),
    ("i.empty", ReasonCode::Defect),
    ("i.border", ReasonCode::Defect),
    ("i.transparent", ReasonCode::Defect),
    ("i.light_key", ReasonCode::OffStyle),
    ("i.saturation", ReasonCode::Palette),
    ("i.contrast", ReasonCode::Contrast),
];

/// How far the shape may be off, as a part of the ordered one.
const SHAPE_SLACK: f64 = 0.02;
/// How far `cdsq` `image.aspect` allows ratio drift (`+/- 1%`).
const CDSQ_ASPECT_SLACK: f64 = 0.01;
/// How far apart two values of a channel may be and still be "one colour": what a lossy encoder
/// leaves in a flat area.
const SAME: u8 = 10;
/// A channel this low, or this close to the top, is nearly black or white.
const EXTREME: u8 = 10;
/// The side of a JPEG block, in pixels.
const BLOCK: u32 = 8;

/// `cdsq` code checks (`tool = ""`) directly answered by `cgsi`'s own checks.
pub fn cdsq_answers(id: &str) -> Vec<CdsqAnswer> {
    let ans = |field: &str, measure: &str| {
        vec![CdsqAnswer {
            category: "image".to_owned(),
            field: field.to_owned(),
            measure: Some(measure.to_owned()),
        }]
    };
    match id {
        "i.light_key" => ans("light-key", "image.light_key"),
        "i.saturation" => ans("saturation", "image.saturation"),
        "i.contrast" => ans("contrast", "image.tonal_contrast"),
        _ => Vec::new(),
    }
}

pub fn declared() -> Vec<CheckDecl> {
    CHECKS
        .iter()
        .map(|&(id, code)| CheckDecl {
            id: id.to_owned(),
            code,
            answers: cdsq_answers(id),
        })
        .collect()
}

struct PictureCheck {
    id: &'static str,
    code: ReasonCode,
}

pub fn all() -> Vec<Box<dyn Check>> {
    CHECKS
        .iter()
        .map(|&(id, code)| Box::new(PictureCheck { id, code }) as Box<dyn Check>)
        .collect()
}

impl Check for PictureCheck {
    fn id(&self) -> &str {
        self.id
    }

    fn code(&self) -> ReasonCode {
        self.code
    }

    fn commit(&self) -> Option<String> {
        option_env!("CGS_BUILD_COMMIT").map(str::to_owned)
    }

    fn run(&self, made: &Made, make: &Make<'_>) -> Finding {
        let bf = match brief_fields(make.order.kind.as_str(), &make.order.brief) {
            Ok(b) => b,
            Err(r) => return Finding::fail_as(Cause::Ours, r.reason),
        };
        let style = match ResolvedStyle::from_entries_with_unsupported(
            make.entries,
            bf.aspect.as_deref(),
            bf.transparent,
            bf.has_words,
            make.order.language.as_deref(),
            &made.not_followed,
        ) {
            Ok(s) => s,
            Err(r) => return Finding::fail_as(Cause::Ours, r.reason),
        };
        let src_px = (make.order.kind == KIND_EDIT)
            .then(|| inputs::source_pixels(make.inputs))
            .flatten();
        let aspect = bf
            .aspect
            .or_else(|| style.aspect.clone())
            .or_else(|| src_px.and_then(|(w, h)| inputs::aspect_of(w, h)));
        let min_width = bf.min_width.or_else(|| src_px.map(|(w, _)| w)).unwrap_or(1);
        let transparent = bf.transparent.unwrap_or(style.transparent_from_style);
        let Some(picture) = made.outputs.iter().find(|o| o.role == "picture") else {
            return Finding::Faults(vec![
                Fault::new("no picture was made", "return a picture output")
                    .with_cause(Cause::Model),
            ]);
        };
        if matches!(self.id, "i.light_key" | "i.saturation" | "i.contrast") {
            return run_style_check(
                self.id,
                &picture.bytes,
                &style,
                make.entries,
                make.order.rough,
            );
        }
        if self.id == "i.shape"
            && let Some(blocked) = made
                .settings
                .get("markBlocked")
                .and_then(serde_json::Value::as_str)
        {
            return Finding::Faults(vec![
                Fault::new(
                    blocked,
                    "keep named marks away from the edges so the picture can be cut to the ordered shape",
                )
                .with_cause(Cause::Model),
            ]);
        }
        match judge_target(
            self.id,
            &picture.bytes,
            &picture.media_type,
            aspect.as_deref(),
            min_width,
            transparent,
        ) {
            Ok(()) => Finding::Pass,
            Err(note) => Finding::Faults(vec![
                Fault::new(note, fix_for(self.id, transparent)).with_cause(Cause::Model),
            ]),
        }
    }
}

fn fix_for(id: &str, transparent: bool) -> &'static str {
    match id {
        "i.format" => "return a complete, non-animated PNG, JPEG, or WebP matching media_type",
        "i.shape" => "match the ordered aspect ratio and minWidth",
        "i.empty" => "draw the ordered subject with tonal detail",
        "i.border" => "fill the whole frame edge-to-edge without border bars",
        "i.transparent" if transparent => "leave the background fully transparent (alpha = 0)",
        "i.transparent" => "render every pixel opaque without transparent cutouts",
        _ => "match the ordered description",
    }
}

/// Evaluates `cdsq` checks that name an external tool (`tool = "cgsq measure"`, such as
/// `image.aspect`) when offered in `Make::entry_checks`.
pub fn evaluate_offered_entry_checks(
    entry_checks: &[EntryCheck],
    outputs: &[MadeOutput],
    style: &ResolvedStyle,
) -> Vec<MadeEntryCheck> {
    let mut out = Vec::new();
    let Some(picture) = outputs.iter().find(|o| o.role == "picture") else {
        return out;
    };
    let Ok(decoded) = measure::open(&picture.bytes) else {
        return out;
    };
    let (w, h) = decoded.pixels.dimensions();

    for ec in entry_checks {
        if ec.category != "image" || ec.field != "aspect" {
            continue;
        }
        let Some(aspect_str) = style.aspect.as_deref() else {
            continue;
        };
        let Some(wanted) = parse_ratio(aspect_str) else {
            continue;
        };
        let ratio = f64::from(w) / f64::from(h).max(1.0);
        let finding = if (ratio / wanted - 1.0).abs() <= CDSQ_ASPECT_SLACK + 1e-9 {
            Finding::Pass
        } else {
            Finding::Faults(vec![
                Fault::new(
                    format!("{w}x{h} ratio {ratio:.3} differs from cds image.aspect {aspect_str} ({wanted:.3}) by > 1%"),
                    "match width-to-height ratio within 1% of image.aspect",
                )
                .with_cause(Cause::Model),
            ])
        };
        out.push(MadeEntryCheck {
            category: ec.category.clone(),
            field: ec.field.clone(),
            finding,
            judge: Some(Judge::CODE),
        });
    }
    out
}

fn run_style_check(
    id: &str,
    bytes: &[u8],
    style: &ResolvedStyle,
    entries: &BTreeMap<String, EntryView>,
    rough: bool,
) -> Finding {
    let (requested, entry_field) = match id {
        "i.light_key" => (style.light_key.is_some(), "light-key"),
        "i.saturation" => (style.saturation.is_some(), "saturation"),
        "i.contrast" => (style.contrast.is_some(), "contrast"),
        _ => return Finding::Pass,
    };
    if !requested {
        let entry_set = entries
            .get("image")
            .and_then(|e| e.field(entry_field))
            .is_some_and(|f| f.value.is_some() || f.example.is_some());
        if entry_set {
            return Finding::unproven(format!(
                "image.{entry_field} was not resolved to a code-checkable value"
            ));
        }
        return Finding::Pass;
    }
    if rough {
        return Finding::unproven("rough composition draft skips finished tonal/colour check");
    }
    let decoded = match measure::open(bytes) {
        Ok(d) => d,
        Err(note) => {
            return Finding::Faults(vec![
                Fault::new(note, "return a valid image file").with_cause(Cause::Model),
            ]);
        }
    };
    let m = measure::lab_metrics(&decoded.pixels);
    if m.opaque_pixels == 0 {
        return Finding::unproven("no opaque pixels to measure CIELAB tone/chroma");
    }

    let fault = match id {
        "i.light_key" => match style.light_key {
            Some(LightKey::High) if m.median_l <= 65.0 => Some(Fault::new(
                format!("median CIE L* {:.1} <= 65.0 (ordered high-key)", m.median_l),
                "brighten overall tones so median L* > 65",
            )),
            Some(LightKey::Mid) if !(35.0..=65.0).contains(&m.median_l) => Some(Fault::new(
                format!(
                    "median CIE L* {:.1} outside 35..=65 (ordered mid-key)",
                    m.median_l
                ),
                "balance midtones so median L* lies in 35..=65",
            )),
            Some(LightKey::Low) if m.median_l >= 35.0 => Some(Fault::new(
                format!("median CIE L* {:.1} >= 35.0 (ordered low-key)", m.median_l),
                "deepen shadows and overall dark balance so median L* < 35",
            )),
            _ => None,
        },
        "i.saturation" => match style.saturation {
            Some(Saturation::None) if m.chroma_max > 2.0 => Some(Fault::new(
                format!(
                    "max CIELAB C* {:.1} > 2.0 (ordered saturation = none)",
                    m.chroma_max
                ),
                "render strictly achromatic black, white, and neutral grey (C* <= 2)",
            )),
            Some(Saturation::Low) if m.chroma_p90 > 40.0 => Some(Fault::new(
                format!(
                    "p90 CIELAB C* {:.1} > 40.0 (ordered saturation = low)",
                    m.chroma_p90
                ),
                "mute colour chroma so p90 C* <= 40",
            )),
            Some(Saturation::Normal) if m.chroma_max <= 2.0 || m.chroma_p90 > 80.0 => {
                Some(Fault::new(
                    format!(
                        "CIELAB C* max={:.1} p90={:.1} outside normal colour intensity",
                        m.chroma_max, m.chroma_p90
                    ),
                    "keep natural chroma (max C* > 2, p90 C* <= 80)",
                ))
            }
            Some(Saturation::High) if m.chroma_p90 < 35.0 => Some(Fault::new(
                format!(
                    "p90 CIELAB C* {:.1} < 35.0 (ordered saturation = high)",
                    m.chroma_p90
                ),
                "increase colour vividness so p90 C* >= 35",
            )),
            _ => None,
        },
        "i.contrast" => match style.contrast {
            Some(Contrast::Low) if m.l_span > 55.0 => Some(Fault::new(
                format!(
                    "CIE L* p95-p05 span {:.1} > 55.0 (ordered contrast = low)",
                    m.l_span
                ),
                "lift blacks and soften highlights so L* span <= 55",
            )),
            Some(Contrast::Normal) if m.l_span < 25.0 => Some(Fault::new(
                format!(
                    "CIE L* p95-p05 span {:.1} < 25.0 (ordered contrast = normal)",
                    m.l_span
                ),
                "widen tonal separation so L* span >= 25",
            )),
            Some(Contrast::High) if m.l_span < 65.0 => Some(Fault::new(
                format!(
                    "CIE L* p95-p05 span {:.1} < 65.0 (ordered contrast = high)",
                    m.l_span
                ),
                "deepen darks and brighten highlights so L* span >= 65",
            )),
            _ => None,
        },
        _ => None,
    };

    match fault {
        Some(f) => Finding::Faults(vec![f.with_cause(Cause::Model)]),
        None => Finding::Pass,
    }
}

/// Whether the file, said to be of type `stated`, passes the check `id`, else why not. A file
/// that cannot be decoded passes none.
pub fn judge(id: &str, bytes: &[u8], stated: &str, brief: &PictureBrief) -> Result<(), String> {
    judge_target(
        id,
        bytes,
        stated,
        brief.aspect.as_deref(),
        brief.min_width,
        brief.transparent.unwrap_or(false),
    )
}

fn judge_target(
    id: &str,
    bytes: &[u8],
    stated: &str,
    aspect: Option<&str>,
    min_width: u32,
    is_transparent: bool,
) -> Result<(), String> {
    let found = measure::open(bytes)?;
    match id {
        "i.format" => format(&found, stated),
        "i.shape" => shape(&found.pixels, aspect, min_width),
        "i.empty" => empty(&found.pixels),
        "i.border" => border(&found.pixels),
        "i.transparent" => transparent(&found.pixels, is_transparent),
        "i.light_key" | "i.saturation" | "i.contrast" => Ok(()),
        other => Err(format!("no check {other:?}")),
    }
}

fn format(found: &Decoded, stated: &str) -> Result<(), String> {
    if found.media_type == stated {
        Ok(())
    } else {
        Err(format!("said to be {stated}, is {}", found.media_type))
    }
}

fn shape(pixels: &RgbaImage, aspect: Option<&str>, min_width: u32) -> Result<(), String> {
    let (width, height) = pixels.dimensions();
    if width < min_width {
        return Err(format!(
            "{width}x{height}, ordered at least {min_width} across"
        ));
    }
    let Some(aspect_str) = aspect else {
        return Ok(());
    };
    let Some(wanted) = parse_ratio(aspect_str) else {
        return Ok(());
    };
    let ratio = f64::from(width) / f64::from(height);
    // A shape off by exactly the slack passes, whatever the division leaves.
    if (ratio / wanted - 1.0).abs() <= SHAPE_SLACK + 1e-9 {
        Ok(())
    } else {
        Err(format!(
            "{width}x{height}, ordered {aspect_str} at least {min_width} across"
        ))
    }
}

/// What is seen of a pixel: the colour under a clear one does not count.
fn seen(pixel: &Rgba<u8>) -> [u8; 4] {
    if pixel.0[3] == 0 { [0; 4] } else { pixel.0 }
}

/// Not one single colour, and not nearly black or white throughout.
fn empty(pixels: &RgbaImage) -> Result<(), String> {
    let (mut low, mut high) = ([u8::MAX; 4], [0_u8; 4]);
    let (mut dark, mut light) = (0_u64, 0_u64);
    for pixel in pixels.pixels() {
        let value = seen(pixel);
        for c in 0..4 {
            low[c] = low[c].min(value[c]);
            high[c] = high[c].max(value[c]);
        }
        if value[3] > 0 {
            let rgb = &value[..3];
            dark += u64::from(rgb.iter().all(|v| *v <= EXTREME));
            light += u64::from(rgb.iter().all(|v| *v >= u8::MAX - EXTREME));
        }
    }
    if (0..4).all(|c| high[c].saturating_sub(low[c]) <= SAME) {
        return Err("it is one single colour".to_owned());
    }
    let all = u64::from(pixels.width()) * u64::from(pixels.height());
    // All but half a percent counts as "throughout".
    let throughout = |count: u64| count * 200 >= all * 199;
    match () {
        () if throughout(dark) => Err("it is nearly black throughout".to_owned()),
        () if throughout(light) => Err("it is nearly white throughout".to_owned()),
        () => Ok(()),
    }
}

/// An edge of the picture, read as lines that run along it, counted from the outside in.
#[derive(Clone, Copy)]
enum Edge {
    Top,
    Bottom,
    Left,
    Right,
}

impl Edge {
    /// How many lines lie behind this edge and how long each is.
    fn size(self, pixels: &RgbaImage) -> (u32, u32) {
        let (width, height) = pixels.dimensions();
        match self {
            Edge::Top | Edge::Bottom => (height, width),
            Edge::Left | Edge::Right => (width, height),
        }
    }

    fn line(self, pixels: &RgbaImage, depth: u32) -> impl Iterator<Item = [u8; 4]> + '_ {
        let (lines, length) = self.size(pixels);
        (0..length).map(move |i| {
            let (x, y) = match self {
                Edge::Top => (i, depth),
                Edge::Bottom => (i, lines - 1 - depth),
                Edge::Left => (depth, i),
                Edge::Right => (lines - 1 - depth, i),
            };
            seen(pixels.get_pixel(x, y))
        })
    }
}

fn near(a: [u8; 4], b: [u8; 4], by: u8) -> bool {
    a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= by)
}

/// Whether a bar lies along an edge: a band of one opaque colour, at least a hundredth deep, that
/// ends abruptly across nearly the whole width. Where the ground of the picture has that colour it
/// goes on around the subject instead, and that is no bar. A see-through band is ground too.
fn bar(pixels: &RgbaImage, edge: Edge) -> bool {
    let (lines, length) = edge.size(pixels);
    let Some(colour) = edge.line(pixels, 0).next() else {
        return false;
    };
    if colour[3] != u8::MAX {
        return false;
    }
    let depth = (0..lines)
        .take_while(|d| edge.line(pixels, *d).all(|p| near(p, colour, SAME)))
        .count() as u32;
    // Deeper than this it is a ground with something small on it, not a bar.
    let deepest = u64::from(lines) * 45 / 100;
    if depth < lines.div_ceil(100).max(2) || u64::from(depth) > deepest {
        return false;
    }
    // Just past the band, the picture takes nearly the whole line. Several lines are looked at
    // because a lossy encoder smears the end of a bar over up to one of its blocks.
    (depth + 1..=depth + BLOCK)
        .take_while(|d| *d < lines)
        .any(|d| {
            let ground = edge
                .line(pixels, d)
                .filter(|p| near(*p, colour, SAME * 2))
                .count();
            (ground as u64) * 10 < u64::from(length)
        })
}

fn border(pixels: &RgbaImage) -> Result<(), String> {
    let edges = [
        (Edge::Top, "top"),
        (Edge::Bottom, "bottom"),
        (Edge::Left, "left"),
        (Edge::Right, "right"),
    ];
    let found: Vec<&str> = edges
        .iter()
        .filter(|(edge, _)| bar(pixels, *edge))
        .map(|(_, name)| *name)
        .collect();
    if found.is_empty() {
        Ok(())
    } else {
        Err(format!("a plain bar at the {}", found.join(", ")))
    }
}

/// Ordered see-through: at least one corner is fully clear. Otherwise no pixel is.
fn transparent(pixels: &RgbaImage, ordered: bool) -> Result<(), String> {
    if ordered {
        let (right, bottom) = (pixels.width() - 1, pixels.height() - 1);
        let corners = [(0, 0), (right, 0), (0, bottom), (right, bottom)];
        if corners
            .iter()
            .any(|&(x, y)| pixels.get_pixel(x, y).0[3] == 0)
        {
            Ok(())
        } else {
            Err("ordered see-through, but no corner is clear".to_owned())
        }
    } else if pixels.pixels().any(|p| p.0[3] < u8::MAX) {
        Err("it has clear or semi-transparent pixels, which were not ordered".to_owned())
    } else {
        Ok(())
    }
}
