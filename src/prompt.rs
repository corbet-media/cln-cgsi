//! The prompt of a picture or edit, compiled by one function from brief, `cds` descriptions,
//! verbatim person words, inputs, marks and previous-round reasons. An optional root
//! `PromptProfile` (`cai prompt rules`) changes how some of it is worded; its rules speak to
//! whoever writes a prompt and are never printed.

use cgs::models::{CommonRules, ModelInput, ModelProfile, ProfileRule};
use cgs::noun::{PersonNote, Reason, Verdict};
use serde_json::Value;

use crate::brief::{BriefMark, EditBrief, PictureBrief, parse_aspect_pair};
use crate::style::{FRAMING_AND_LIGHT, ResolvedStyle, TextPolicy};

/// Prompting rules supplied by the root (`cai prompt rules`).
#[derive(Clone, Copy, Debug)]
pub enum PromptProfile<'a> {
    Sheet(&'a ModelProfile),
    Common(&'a CommonRules),
}

impl<'a> PromptProfile<'a> {
    pub fn rules(self) -> &'a [ProfileRule] {
        match self {
            PromptProfile::Sheet(p) => &p.rules,
            PromptProfile::Common(c) => &c.rules,
        }
    }

    pub fn cannot(self) -> &'a [String] {
        match self {
            PromptProfile::Sheet(p) => &p.cannot,
            PromptProfile::Common(c) => &c.cannot,
        }
    }
}

/// Which brief kind is being prompted.
#[derive(Clone, Copy, Debug)]
pub enum PromptKind<'a> {
    Picture(&'a PictureBrief),
    Edit(&'a EditBrief),
}

/// Complete deterministic input to [`compile`].
pub struct PromptInput<'a> {
    pub kind: PromptKind<'a>,
    pub style: &'a ResolvedStyle,
    pub design_texts: &'a [String],
    pub person_words: &'a [PersonNote],
    pub order_words: Option<&'a str>,
    pub inputs: &'a [ModelInput],
    pub rough: bool,
    pub last: Option<&'a Verdict>,
    pub transparent: bool,
    pub ordered_aspect: Option<&'a str>,
    pub model_aspect: Option<&'a str>,
}

/// Legacy `context` texts from the design door, bottom layer first.
pub fn design_texts(bundle: &Value) -> Vec<String> {
    let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let pieces = list(&bundle["pieces"]);
    list(&bundle["layers"])
        .iter()
        .flat_map(|layer| match layer["kind"].as_str() {
            Some("own") => pieces
                .iter()
                .filter(|p| p["piece"] == layer["source"])
                .flat_map(|p| list(&p["context"]))
                .collect(),
            _ => list(&layer["context"]),
        })
        .filter_map(|c| c["text"].as_str().map(|t| t.trim().to_owned()))
        .filter(|t| !t.is_empty())
        .collect()
}

/// What each picture sent along is for. The sheet asks for each to be named by its place among
/// them, counted from 1, so this follows the order of `inputs`.
fn use_of(inputs: &[ModelInput]) -> Vec<String> {
    inputs
        .iter()
        .zip(1..)
        .filter_map(|(input, n)| {
            let role = match input.role.as_str() {
                "source" => {
                    "is the source picture: change it as described and keep everything else in it \
                     as it is."
                }
                "mask" => "is the mask: change only what the mask marks.",
                "reference" => {
                    "is a reference: it shows what the result should be like; do not copy it."
                }
                _ => return None,
            };
            Some(format!("Image {n} {role}"))
        })
        .collect()
}

fn words_rule(
    words: Option<&str>,
    policy: Option<TextPolicy>,
    is_edit: bool,
    positive_only: bool,
) -> String {
    if let Some(words) = words.filter(|w| !w.trim().is_empty()) {
        return format!(
            "The picture shows exactly this text, letter for letter, and no other text:\n{words}"
        );
    }
    match policy {
        Some(TextPolicy::Diegetic) => {
            "Only incidental diegetic text on real objects in the scene (such as signs or labels) may appear; leave all other surfaces free of lettering.".to_owned()
        }
        Some(TextPolicy::Integrated) => {
            "Integrated hand-drawn lettering belonging to the scene is allowed; avoid stray watermarks.".to_owned()
        }
        _ if is_edit => {
            if positive_only {
                "Keep the edited picture free of any newly added text, letters, numbers, or watermarks.".to_owned()
            } else {
                "Do not add any new text, letters, numbers, or watermarks.".to_owned()
            }
        }
        _ => {
            if positive_only {
                "Every surface stays clean and unlabelled, completely free of text, letters, or numbers.".to_owned()
            } else {
                "No text, letters or numbers appear anywhere in the picture.".to_owned()
            }
        }
    }
}

fn format_marks(marks: &[BriefMark]) -> Option<String> {
    if marks.is_empty() {
        return None;
    }
    let lines: Vec<String> = marks
        .iter()
        .map(|m| {
            let coords: Vec<String> = m.at.iter().map(u32::to_string).collect();
            format!(
                "- {} (`{}`): place at [{}] on a 0..1000 grid",
                m.what.trim(),
                m.id,
                coords.join(", ")
            )
        })
        .collect();
    Some(format!(
        "Named placements (0..1000 grid):\n{}",
        lines.join("\n")
    ))
}

fn fault(reason: &Reason, transparent: bool) -> String {
    match reason.check.as_str() {
        "i.format" => "the file was not a complete picture of an accepted type",
        "i.shape" => {
            if let Some(note) = reason.note.as_deref().filter(|n| n.contains("mark")) {
                return note.to_owned();
            }
            "the picture had the wrong shape or was too small"
        }
        "i.empty" => "the picture was blank",
        "i.border" => "a plain bar ran along an edge instead of the picture filling the frame",
        "i.transparent" if transparent => "the background was not see-through",
        "i.transparent" => "parts of the picture were see-through",
        "i.light_key" => "the tonal brightness did not match the ordered light-key",
        "i.saturation" => "the colour intensity did not match the ordered saturation",
        "i.contrast" => "the tonal contrast did not match the ordered contrast",
        _ => return format!("it was judged {}", reason.code.as_str().replace('_', " ")),
    }
    .to_owned()
}

fn before(last: &Verdict, transparent: bool) -> Option<String> {
    let mut faults: Vec<String> = Vec::new();
    for reason in &last.reasons {
        let f = fault(reason, transparent);
        if !faults.contains(&f) {
            faults.push(f);
        }
    }
    let (end, rest) = faults.split_last()?;
    let listed = match rest {
        [] => end.clone(),
        _ => format!("{} and {end}", rest.join(", ")),
    };
    Some(format!(
        "The try before was refused because {listed}, so make this one without that."
    ))
}

/// Compiles the prompt from brief, resolved `cds` descriptions, verbatim person words, inputs,
/// marks and previous-round reasons. Framing and light come first, then a plain request for the
/// picture, then the rest.
pub fn compile(input: &PromptInput<'_>, profile: Option<PromptProfile<'_>>) -> String {
    let positive_only = profile.is_some_and(|p| {
        p.cannot().iter().any(|c| c == "negative-prompt")
            || p.rules().iter().any(|r| {
                r.id.contains("positive")
                    || r.text.to_ascii_lowercase().contains("positive phrasing")
            })
    });
    let state_aspect_in_text =
        profile.is_some_and(|p| p.rules().iter().any(|r| r.id == "state-aspect-in-text"));
    let crop_needed = match (
        input.ordered_aspect.and_then(parse_aspect_pair),
        input.model_aspect.and_then(parse_aspect_pair),
    ) {
        (Some((ow, oh)), Some((mw, mh))) => {
            u64::from(ow) * u64::from(mh) != u64::from(oh) * u64::from(mw)
        }
        (Some(_), None) | (None, Some(_)) => true,
        (None, None) => false,
    };

    // The request is said plainly, so that a model that also writes does not answer in text alone.
    let (request, brief_look, brief_words, brief_marks, is_edit) = match input.kind {
        PromptKind::Picture(b) => (
            vec![format!("Generate an image: {}", b.picture.trim())],
            b.look.as_deref(),
            b.words.as_deref(),
            b.marks.as_slice(),
            false,
        ),
        PromptKind::Edit(b) => {
            let mut request = vec![format!(
                "Generate the edited image. Change the source picture: {}",
                b.change.trim()
            )];
            if let Some(keep) = b.keep.as_deref().map(str::trim).filter(|k| !k.is_empty()) {
                request.push(format!("Keep unchanged: {keep}"));
            }
            (
                request,
                b.look.as_deref(),
                b.words.as_deref(),
                b.marks.as_slice(),
                true,
            )
        }
    };

    let (framing_and_light, style_lines): (Vec<&str>, Vec<&str>) = input
        .style
        .prompt_lines
        .iter()
        .map(String::as_str)
        .filter(|l| !(crop_needed && l.starts_with("Aspect:")))
        .partition(|l| FRAMING_AND_LIGHT.iter().any(|label| l.starts_with(label)));

    // Framing and light open the prompt, ahead of the scene: the brief's own `look`, then the
    // `cds` lines for camera and light. An order that states neither opens with the request.
    let mut parts = Vec::new();
    if let Some(look) = brief_look.map(str::trim).filter(|l| !l.is_empty()) {
        parts.push(format!("Look: {look}"));
    }
    if !framing_and_light.is_empty() {
        parts.push(framing_and_light.join("\n"));
    }
    parts.extend(request);
    if !style_lines.is_empty() {
        parts.push(style_lines.join("\n"));
    }
    if crop_needed {
        if let (Some(ord), Some(mdl)) = (input.ordered_aspect, input.model_aspect) {
            if state_aspect_in_text {
                parts.push(format!("Aspect ratio: {mdl}."));
            }
            parts.push(format!(
                "Compose for {ord} inside the {mdl} frame, leaving room around the edges to cut to {ord} without clipping the subject or any named placement."
            ));
        }
    } else if state_aspect_in_text
        && let Some(aspect) = input.model_aspect.or(input.ordered_aspect)
        && !style_lines
            .iter()
            .any(|l| *l == format!("Aspect: {aspect}."))
    {
        parts.push(format!("Aspect ratio: {aspect}."));
    }
    if let Some(tone) = &input.style.tone {
        let mut tone_lines = String::new();
        tone.write_instructions(&mut tone_lines);
        let trimmed = tone_lines.trim();
        if !trimmed.is_empty() {
            parts.push(format!("Lettering tone rules:\n{trimmed}"));
        }
    }
    if !input.style.prose_words.is_empty() {
        parts.push(input.style.prose_words.join("\n"));
    }
    for ex in &input.style.examples {
        let stance = if ex.like { "Match" } else { "Avoid" };
        let scope = if ex.shows.is_empty() {
            "overall feel".to_owned()
        } else {
            ex.shows.join(", ")
        };
        parts.push(format!(
            "Example {} ({}, {stance} on {scope}): {}",
            ex.id, ex.category, ex.note
        ));
    }

    parts.extend(input.design_texts.iter().cloned());

    let mut verbatim: Vec<String> = input
        .person_words
        .iter()
        .map(|p| p.text.trim().to_owned())
        .filter(|t| !t.is_empty())
        .collect();
    if let Some(ow) = input.order_words.map(str::trim).filter(|t| !t.is_empty())
        && !verbatim.iter().any(|v| v == ow)
    {
        verbatim.push(ow.to_owned());
    }
    if !verbatim.is_empty() {
        let lines: Vec<String> = verbatim.into_iter().map(|w| format!("- {w}")).collect();
        parts.push(format!(
            "Person's words (where derived fields and these words disagree, these words win):\n{}",
            lines.join("\n")
        ));
    }

    parts.extend(use_of(input.inputs));
    if let Some(marks_block) = format_marks(brief_marks) {
        parts.push(marks_block);
    }

    parts.push(words_rule(
        brief_words,
        input.style.text_in_image,
        is_edit,
        positive_only,
    ));

    if positive_only {
        let avoid = if input.style.exclusions.is_empty() {
            String::new()
        } else {
            format!(" Keep clear of: {}.", input.style.exclusions.join("; "))
        };
        parts.push(format!(
            "Fill the entire frame cleanly edge-to-edge without watermarks, signatures, borders, or bars.{avoid}"
        ));
    } else {
        let mut line =
            "No watermark or signature, and no border, frame or bars around the picture."
                .to_owned();
        if !input.style.exclusions.is_empty() {
            line.push_str(&format!(" Avoid: {}.", input.style.exclusions.join("; ")));
        }
        parts.push(line);
    }

    if input.transparent {
        parts.push("The background is fully transparent: only the subject is drawn.".to_owned());
    }
    if input.rough {
        parts.push(
            "Rough composition block-in: establish clear silhouettes, placement of named elements, \
             and overall light; skip fine surface finish."
                .to_owned(),
        );
    }
    parts.extend(before_opt(input.last, input.transparent));
    parts.join("\n\n")
}

fn before_opt(last: Option<&Verdict>, transparent: bool) -> Option<String> {
    last.and_then(|v| before(v, transparent))
}
