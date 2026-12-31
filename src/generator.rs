//! What `cgs`'s kit asks of us: the declaration (`image.picture` and `image.edit`), and an
//! assembly that asks a model once a round and keeps what comes back.

use std::collections::BTreeMap;

use cgs::descriptions::{FieldAdjustment, MadeNotFollowed, Uses};
use cgs::kit::{Check, Generator, Made, MadeOutput, Make, PromptingRules};
use cgs::models::{Ask, Want};
use cgs::noun::{
    By, Declaration, Determinism, KindDecl, Mark, MarkDecl, MarkKind, MarkPosition, Pixels, Styles,
};
use serde_json::{Map, json};

use crate::brief::{self, BriefMark, KIND_EDIT, KIND_PICTURE, ParsedBrief};
use crate::prompt::{PromptInput, PromptKind, PromptProfile};
use crate::style::ResolvedStyle;
use crate::{Refusal, Result, checks, inputs, measure, prompt};

pub const KIND: &str = KIND_PICTURE;
pub const USES_TOML: &str = include_str!("../uses.toml");
pub const MISTAKES_MD: &str = include_str!("../skill/mistakes.md");

/// The generator of pictures and picture edits.
pub struct Images;

/// The file the order asks for. A JPEG has no see-through parts, so for such an order it is not
/// accepted: asking for it could only bring back, perhaps for money, a file that must fail.
/// Width and height stay unset: cutting and enlarging are the kitchen's work, by code.
pub fn want(aspect: Option<&str>, transparent: bool) -> Want {
    let media_types = measure::TYPES
        .iter()
        .map(|(_, media_type)| *media_type)
        .filter(|t| !(transparent && *t == "image/jpeg"))
        .map(str::to_owned)
        .collect();
    Want {
        media_types,
        count: 1,
        aspect: aspect.filter(|a| brief::is_aspect(a)).map(str::to_owned),
        ..Want::default()
    }
}

fn build_marks(brief_marks: &[BriefMark]) -> Vec<Mark> {
    let mut out = vec![Mark {
        id: "frame".to_owned(),
        kind: MarkKind::Place,
        position: MarkPosition::Coords(vec![0, 0, 1000, 1000]),
        length: None,
        words: None,
    }];
    for m in brief_marks {
        out.push(Mark {
            id: m.id.clone(),
            kind: MarkKind::Place,
            position: MarkPosition::Coords(m.at.iter().copied().map(i64::from).collect()),
            length: None,
            words: Some(m.what.clone()),
        });
    }
    out
}

impl Generator for Images {
    fn declaration(&self) -> Declaration {
        let kind_decl = |name: &str| KindDecl {
            kind: name.to_owned(),
            brief: brief::schema_for(name).expect("valid schema"),
            // `Styles::none()` lets orders omit `style` (using `entries` or `cgsi-neutral`).
            styles: Styles::none(),
            presets: BTreeMap::new(),
            determinism: Determinism::Recorded,
            needs: Vec::new(),
            marks: vec![MarkDecl::new("frame", MarkKind::Place)],
            rough: true,
        };
        Declaration {
            contract: cgs::CONTRACT,
            letter: "i".to_owned(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            kinds: vec![kind_decl(KIND_PICTURE), kind_decl(KIND_EDIT)],
            checks: checks::declared(),
        }
    }

    fn corrects_itself(&self) -> bool {
        true
    }

    /// The rules of the picture sheets that `prompt::compile` follows in every prompt, so the
    /// chain does not report them. The others are left to be reported: the scene is the order's
    /// free text (not reordered back to front, no purpose added, an edit not shortened), colours
    /// and fonts are only what the descriptions give, and the never-lists are printed as
    /// exclusions.
    fn prompting_rules(&self) -> &'static [&'static str] {
        &[
            // `compile` asks for an image in the sentence that gives the scene.
            "explicit-image-request",
            // The brief's `look` and the camera and light lines of `cds` come before the scene.
            "camera-and-lighting-first",
            // Text in the picture is the order's `words`, final and verbatim; no model writes it.
            "draft-text-first",
            // `use_of` names every picture sent along as "Image 1", "Image 2", ...
            "label-reference-images",
        ]
    }

    fn uses(&self) -> Result<Option<Uses>> {
        Uses::from_toml(USES_TOML).map(Some)
    }

    fn assemble(&self, make: &Make<'_>) -> Result<Made> {
        let kind_name = make.order.kind.as_str();
        let parsed = ParsedBrief::parse(kind_name, &make.order.brief)?;
        let bf = parsed.fields();

        let given = inputs::model_inputs(kind_name, make.inputs, make.entries)?;
        let cai_kind = if given.is_empty() && kind_name == KIND_PICTURE {
            "text-to-image"
        } else {
            "image-text-to-image"
        };
        let prompting = make.prompting(cai_kind)?;
        let unsupported = unsupported_for_rules(make, &prompting);
        let style = ResolvedStyle::from_entries_with_unsupported(
            make.entries,
            bf.aspect.as_deref(),
            bf.transparent,
            bf.has_words,
            make.order.language.as_deref(),
            &unsupported,
        )?;
        let source_px = inputs::source_pixels(make.inputs);
        let source_aspect = source_px.and_then(|(w, h)| inputs::aspect_of(w, h));
        let effective_aspect = bf
            .aspect
            .or_else(|| style.aspect.clone().filter(|a| brief::is_aspect(a)))
            .or(source_aspect);

        if kind_name == KIND_PICTURE && effective_aspect.is_none() {
            return Err(Refusal::invalid(
                "aspect: state W:H in brief.aspect or cds image.aspect",
            ));
        }

        let min_width = match (bf.min_width, source_px) {
            (Some(w), _) => w,
            (None, Some((w, _))) => w.max(1),
            (None, None) => {
                return Err(Refusal::invalid(
                    "minWidth: state minWidth or provide a source picture with dimensions",
                ));
            }
        };
        let transparent = bf.transparent.unwrap_or(style.transparent_from_style);
        if transparent && prompting.cannot().iter().any(|c| c == "transparent") {
            return Err(Refusal::invalid(
                "transparent: selected prompting sheet cannot make transparent pictures",
            ));
        }

        let model_aspect = effective_aspect.as_deref().map(|a| {
            prompting
                .limits()
                .map_or(a, |l| l.nearest_aspect(a))
                .to_owned()
        });
        if let Some((model_w, model_h)) = prompting
            .limits()
            .and_then(|l| model_aspect.as_deref().and_then(|a| l.size_of(a)))
        {
            let (crop_w, crop_h) =
                measure::crop_dimensions(model_w, model_h, effective_aspect.as_deref());
            measure::check_enlargement_limit(
                model_w,
                model_h,
                crop_w,
                crop_h,
                effective_aspect.as_deref(),
                min_width,
            )?;
        }

        let design = prompt::design_texts(make.design.value());
        let (prompt_kind, seed, alt, rights, people, has_words) = match &parsed {
            ParsedBrief::Picture(b) => (
                PromptKind::Picture(b),
                b.seed,
                b.alt.clone(),
                b.rights.clone(),
                b.people.clone(),
                b.words.is_some(),
            ),
            ParsedBrief::Edit(b) => (
                PromptKind::Edit(b),
                b.seed,
                b.alt.clone(),
                b.rights.clone(),
                b.people.clone(),
                b.words.is_some(),
            ),
        };
        let profile_ref = prompting_profile(&prompting);
        let compiled = prompt::compile(
            &PromptInput {
                kind: prompt_kind,
                style: &style,
                design_texts: &design,
                person_words: make.person_words,
                order_words: make.order.words.as_deref(),
                inputs: &given,
                rough: make.order.rough,
                last: make.last,
                transparent,
                ordered_aspect: effective_aspect.as_deref(),
                model_aspect: model_aspect.as_deref(),
            },
            profile_ref,
        );

        let models = make.models.ok_or_else(|| {
            Refusal::unavailable("a picture is made by a model, and no port to one was given")
        })?;
        let answer = models.call(Ask {
            kind: cai_kind.to_owned(),
            model: prompting.model().map(str::to_owned),
            brief: compiled.clone(),
            inputs: given,
            want: Some(want(model_aspect.as_deref(), transparent)),
            seed,
        })?;
        let file = answer.one()?.clone();
        // What the file is said to be is checked against what it is, so without a word on it
        // there is nothing to hold it to: never guessed.
        let media_type = file
            .media_type
            .ok_or_else(|| Refusal::unavailable("the model's file names no media type"))?;

        let fitted = measure::fit_picture(
            &file.bytes,
            &media_type,
            effective_aspect.as_deref(),
            min_width,
            &bf.marks,
        )?;

        let language = if has_words {
            make.order.language.clone().or_else(|| {
                style
                    .tone
                    .as_ref()
                    .and_then(|t| t.language_tag.as_ref())
                    .and_then(|s| s.as_value())
                    .cloned()
            })
        } else {
            None
        };

        let mut settings = Map::new();
        settings.insert("description".to_owned(), json!(style.description_name));
        settings.insert("rough".to_owned(), json!(make.order.rough));
        settings.insert("transparent".to_owned(), json!(transparent));
        if let Some(a) = effective_aspect {
            settings.insert("aspect".to_owned(), json!(a));
        }
        if fitted.orig_width > 0 {
            settings.insert(
                "receivedPixels".to_owned(),
                json!({ "width": fitted.orig_width, "height": fitted.orig_height }),
            );
        }
        if let Some(cut) = fitted.cut {
            settings.insert(
                "cut".to_owned(),
                json!({ "x": cut.x, "y": cut.y, "width": cut.width, "height": cut.height }),
            );
        }
        if let Some(blocked) = fitted.mark_blocked {
            settings.insert("markBlocked".to_owned(), json!(blocked));
        }
        let mut adjustments = Vec::new();
        if let Some((ew, eh)) = fitted.enlarged_from {
            let note = format!(
                "{ew} x {eh} made, enlarged to {} x {}",
                fitted.width, fitted.height
            );
            settings.insert(
                "enlargement".to_owned(),
                json!({
                    "from": { "width": ew, "height": eh },
                    "to": { "width": fitted.width, "height": fitted.height },
                    "filter": "lanczos3",
                    "note": note,
                }),
            );
            adjustments.push(FieldAdjustment {
                category: "image".to_owned(),
                field: "size".to_owned(),
                requested: format!("{min_width} across"),
                rendered: format!("{} x {}", fitted.width, fitted.height),
                reason: note,
            });
        }

        let outputs = vec![MadeOutput {
            role: "picture".to_owned(),
            pixels: (fitted.width > 0 && fitted.height > 0).then_some(Pixels {
                width: fitted.width,
                height: fitted.height,
            }),
            media_type,
            bytes: fitted.bytes,
            duration_ms: None,
        }];
        let check_results =
            checks::evaluate_offered_entry_checks(make.entry_checks, &outputs, &style);

        Ok(Made {
            outputs,
            alt,
            captions: Vec::new(),
            language,
            rights: rights.into(),
            people,
            settings,
            prompt: Some(compiled),
            seed: file.seed,
            // The kit puts the model's ids here.
            by: By::CODE,
            used_fields: style.used_fields,
            not_followed: style.not_followed,
            adjustments,
            check_results,
            marks: build_marks(&fitted.marks),
        })
    }

    fn checks(&self) -> Vec<Box<dyn Check>> {
        checks::all()
    }

    fn mistakes(&self) -> Result<Option<String>> {
        Ok(Some(MISTAKES_MD.to_owned()))
    }

    fn build_commit(&self) -> Option<&'static str> {
        option_env!("CGS_BUILD_COMMIT")
    }
}

fn prompting_profile(rules: &PromptingRules) -> Option<PromptProfile<'_>> {
    if let Some(s) = &rules.sheet {
        Some(PromptProfile::Sheet(s))
    } else {
        rules.common.as_ref().map(PromptProfile::Common)
    }
}

fn unsupported_for_rules(make: &Make<'_>, rules: &PromptingRules) -> Vec<MadeNotFollowed> {
    let mut unsupported = if let Some(s) = &rules.sheet {
        make.unsupported_for_sheet(s)
    } else if let Some(c) = &rules.common {
        make.unsupported_for_common(c)
    } else {
        Vec::new()
    };
    let aspect_forbidden = rules
        .cannot()
        .iter()
        .any(|c| c == "aspect" || c == "image.aspect")
        || rules
            .limits()
            .and_then(|l| l.aspects.as_ref())
            .is_some_and(Vec::is_empty);
    if !aspect_forbidden {
        unsupported.retain(|nf| !(nf.category == "image" && nf.field == "aspect"));
    }
    unsupported
}
