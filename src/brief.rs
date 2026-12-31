//! Brief types, JSON Schemas, and all-faults-at-once validation for `image.picture` and
//! `image.edit`.
//!
//! `cgs::kit` validates an order against the JSON Schema before anything is sent to `cai`.
//! Whatever would only be noticed after a model has answered (blank rights, no text alternative)
//! is refused here, because by then the answer may have been paid for.

use std::collections::{BTreeMap, BTreeSet};

use cgs::noun::{Rights, is_language, is_plain_name};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::{Refusal, Result};

pub const KIND_PICTURE: &str = "image.picture";
pub const KIND_EDIT: &str = "image.edit";

/// Something other than white space.
const NOT_BLANK: &str = r"\S";

/// A BCP 47 language tag, as strict as the kit's own reading of one.
const LANGUAGE: &str = r"^[A-Za-z]{2,3}(-[A-Za-z0-9]{1,8})*$";

/// An aspect ratio `W:H` without leading zeros.
const ASPECT: &str = r"^[1-9][0-9]*:[1-9][0-9]*$";

/// Plain lowercase identifier (`[a-z0-9]+(-[a-z0-9]+)*`).
const PLAIN_NAME: &str = r"^[a-z0-9]+(-[a-z0-9]+)*$";

/// The rights in the picture or edited picture.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PictureRights {
    #[schemars(regex(pattern = NOT_BLANK))]
    pub holder: String,
    /// An SPDX licence expression.
    #[schemars(regex(pattern = NOT_BLANK))]
    pub license: String,
    /// ISO 3166-1 alpha-2 codes, or `001` for the world.
    #[schemars(length(min = 1), inner(regex(pattern = r"^([A-Z]{2}|001)$")))]
    pub territories: Vec<String>,
    #[schemars(regex(pattern = NOT_BLANK))]
    pub audience: String,
}

impl From<PictureRights> for Rights {
    fn from(stated: PictureRights) -> Rights {
        Rights {
            holder: stated.holder,
            license: stated.license,
            territories: stated.territories,
            audience: stated.audience,
            third_party: Vec::new(),
        }
    }
}

/// One named thing in the picture on a `0..=1000` normalized grid (`[x, y]` or `[x, y, w, h]`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BriefMark {
    #[schemars(regex(pattern = PLAIN_NAME))]
    pub id: String,
    #[schemars(regex(pattern = NOT_BLANK))]
    pub what: String,
    /// Normalized coordinates in `0..=1000`: `[x, y]` point or `[x, y, width, height]` box.
    #[schemars(length(min = 2, max = 4), inner(range(min = 0, max = 1000)))]
    pub at: Vec<u32>,
}

/// One new picture (`image.picture`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PictureBrief {
    /// Short.
    #[schemars(regex(pattern = NOT_BLANK))]
    pub title: String,
    /// What is to be seen, the most important thing first.
    #[schemars(regex(pattern = NOT_BLANK))]
    pub picture: String,
    /// Optional light, material, colours, manner; `cds` descriptions are added by code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<String>,
    /// Text that must stand in the picture, exactly as written. Absent: follow `text-in-image` / none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(regex(pattern = NOT_BLANK))]
    pub words: Option<String>,
    /// The shape, such as `4:5`. Optional when `cds` `image.aspect` provides it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(regex(pattern = ASPECT))]
    pub aspect: Option<String>,
    /// The fewest pixels across that will do.
    #[schemars(range(min = 1))]
    pub min_width: u32,
    /// True: the ground must be see-through; false: overrides `cds` `background = "transparent"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transparent: Option<bool>,
    /// Optional seed forwarded to `cai`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<u64>,
    /// Optional named things in the picture on a `0..=1000` grid.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<BriefMark>,
    /// The text alternative by language tag.
    #[schemars(extend(
        "minProperties" = 1,
        "propertyNames" = { "pattern": LANGUAGE },
        "additionalProperties" = { "type": "string", "pattern": NOT_BLANK }
    ))]
    pub alt: BTreeMap<String, String>,
    /// Stated by whoever orders, never assumed.
    pub rights: PictureRights,
    /// Consent references of real people shown; empty: nobody real is shown.
    #[schemars(inner(regex(pattern = NOT_BLANK)))]
    pub people: Vec<String>,
}

/// Alias preserved for callers built against `image.picture`.
pub type Brief = PictureBrief;

/// An edit to an existing `source` picture (`image.edit`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EditBrief {
    /// Short.
    #[schemars(regex(pattern = NOT_BLANK))]
    pub title: String,
    /// What to change in the `source` picture.
    #[schemars(regex(pattern = NOT_BLANK))]
    pub change: String,
    /// Optional note of what must stay unchanged in `source`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep: Option<String>,
    /// Optional light, material, or colour guidance for the edit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<String>,
    /// Text that must stand in the edited picture, exactly as written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(regex(pattern = NOT_BLANK))]
    pub words: Option<String>,
    /// Optional shape override (`W:H`); defaults to `cds` `image.aspect` or `source` aspect.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(regex(pattern = ASPECT))]
    pub aspect: Option<String>,
    /// Optional minimum width in pixels; defaults to `source` width.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1))]
    pub min_width: Option<u32>,
    /// True: see-through ground; false: overrides `cds` `background = "transparent"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transparent: Option<bool>,
    /// Optional seed forwarded to `cai`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<u64>,
    /// Optional named things in the edited picture on a `0..=1000` grid.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<BriefMark>,
    /// The text alternative by language tag.
    #[schemars(extend(
        "minProperties" = 1,
        "propertyNames" = { "pattern": LANGUAGE },
        "additionalProperties" = { "type": "string", "pattern": NOT_BLANK }
    ))]
    pub alt: BTreeMap<String, String>,
    /// Stated by whoever orders, never assumed.
    pub rights: PictureRights,
    /// Consent references of real people shown; empty: nobody real is shown.
    #[schemars(inner(regex(pattern = NOT_BLANK)))]
    pub people: Vec<String>,
}

/// Parses `W:H` into `(aw, ah)` when valid.
pub fn parse_aspect_pair(aspect: &str) -> Option<(u32, u32)> {
    if !is_aspect(aspect) {
        return None;
    }
    let (w, h) = aspect.split_once(':')?;
    let (aw, ah): (u32, u32) = (w.parse().ok()?, h.parse().ok()?);
    (aw > 0 && ah > 0).then_some((aw, ah))
}

/// Parses `W:H` into `(width / height)` when valid.
pub fn parse_ratio(aspect: &str) -> Option<f64> {
    let (width, height) = parse_aspect_pair(aspect)?;
    Some(f64::from(width) / f64::from(height))
}

/// Parsed brief for either `image.picture` or `image.edit`.
pub enum ParsedBrief {
    Picture(PictureBrief),
    Edit(EditBrief),
}

impl ParsedBrief {
    pub fn parse(kind: &str, brief: &Map<String, Value>) -> Result<Self> {
        match kind {
            KIND_PICTURE => Ok(Self::Picture(PictureBrief::from_map(brief)?)),
            KIND_EDIT => Ok(Self::Edit(EditBrief::from_map(brief)?)),
            other => Err(Refusal::invalid(format!("cgsi makes no kind {other:?}"))),
        }
    }

    pub fn fields(&self) -> BriefFields {
        match self {
            Self::Picture(b) => BriefFields {
                aspect: b.aspect.clone(),
                transparent: b.transparent,
                has_words: b.words.is_some(),
                min_width: Some(b.min_width),
                marks: b.marks.clone(),
            },
            Self::Edit(b) => BriefFields {
                aspect: b.aspect.clone(),
                transparent: b.transparent,
                has_words: b.words.is_some(),
                min_width: b.min_width,
                marks: b.marks.clone(),
            },
        }
    }
}

/// Parsed fields shared by `generator` and `checks` for either `image.picture` or `image.edit`.
pub struct BriefFields {
    pub aspect: Option<String>,
    pub transparent: Option<bool>,
    pub has_words: bool,
    pub min_width: Option<u32>,
    pub marks: Vec<BriefMark>,
}

pub fn brief_fields(kind: &str, brief: &Map<String, Value>) -> Result<BriefFields> {
    ParsedBrief::parse(kind, brief).map(|p| p.fields())
}

pub fn is_aspect(text: &str) -> bool {
    let num =
        |n: &str| !n.is_empty() && !n.starts_with('0') && n.bytes().all(|b| b.is_ascii_digit());
    text.split_once(':').is_some_and(|(w, h)| num(w) && num(h))
}

fn is_territory(s: &str) -> bool {
    s == "001" || (s.len() == 2 && s.bytes().all(|b| b.is_ascii_uppercase()))
}

fn check_unknown_keys(map: &Map<String, Value>, allowed: &[&str], faults: &mut Vec<String>) {
    for key in map.keys() {
        if !allowed.contains(&key.as_str()) {
            faults.push(format!("unknown field {key:?}; remove it or check schema"));
        }
    }
}

fn check_non_blank_str(map: &Map<String, Value>, key: &str, hint: &str, faults: &mut Vec<String>) {
    match map.get(key) {
        None => faults.push(format!("{key}: missing ({hint})")),
        Some(Value::String(s)) if s.trim().is_empty() => {
            faults.push(format!("{key}: must not be blank ({hint})"));
        }
        Some(Value::String(_)) => {}
        Some(_) => faults.push(format!("{key}: must be a string ({hint})")),
    }
}

fn opt_field<'a>(map: &'a Map<String, Value>, key: &str) -> Option<&'a Value> {
    map.get(key).filter(|v| !v.is_null())
}

fn check_opt_non_blank_str(map: &Map<String, Value>, key: &str, faults: &mut Vec<String>) {
    if let Some(val) = opt_field(map, key) {
        match val.as_str() {
            Some(s) if s.trim().is_empty() => {
                faults.push(format!("{key}: must not be blank when set"));
            }
            Some(_) => {}
            None => faults.push(format!("{key}: must be a string")),
        }
    }
}

fn check_opt_str(map: &Map<String, Value>, key: &str, faults: &mut Vec<String>) {
    if let Some(val) = opt_field(map, key)
        && !val.is_string()
    {
        faults.push(format!("{key}: must be a string"));
    }
}

fn check_common_raw(map: &Map<String, Value>, faults: &mut Vec<String>) {
    check_non_blank_str(map, "title", "write a short title", faults);
    check_opt_str(map, "look", faults);
    check_opt_non_blank_str(map, "words", faults);
    if let Some(aspect) = opt_field(map, "aspect") {
        match aspect.as_str() {
            Some(a) if is_aspect(a) => {}
            _ => faults.push("aspect: write W:H such as \"4:5\"".to_owned()),
        }
    }
    if let Some(seed) = opt_field(map, "seed")
        && !seed.is_u64()
    {
        faults.push("seed: must be a non-negative integer".to_owned());
    }
    if let Some(tr) = opt_field(map, "transparent")
        && !tr.is_boolean()
    {
        faults.push("transparent: must be true or false".to_owned());
    }
    match map.get("alt") {
        None => faults.push("alt: provide at least one language text alternative".to_owned()),
        Some(Value::Object(obj)) => {
            if obj.is_empty() {
                faults.push("alt: provide at least one language entry".to_owned());
            }
            for (tag, val) in obj {
                if !is_language(tag) {
                    faults.push(format!("alt[{tag:?}]: must be a BCP 47 language tag"));
                }
                if val.as_str().is_none_or(|s| s.trim().is_empty()) {
                    faults.push(format!("alt[{tag:?}]: must be a non-blank string"));
                }
            }
        }
        Some(_) => faults.push("alt: must be an object mapping language tag to text".to_owned()),
    }
    match map.get("rights") {
        None => faults.push("rights: state holder, license, territories, and audience".to_owned()),
        Some(Value::Object(obj)) => {
            check_unknown_keys(
                obj,
                &["holder", "license", "territories", "audience"],
                faults,
            );
            for (field, hint) in [
                ("holder", "state the rights holder"),
                ("license", "state an SPDX licence"),
                ("audience", "state the intended audience"),
            ] {
                match obj.get(field) {
                    None => faults.push(format!("rights.{field}: missing ({hint})")),
                    Some(Value::String(s)) if s.trim().is_empty() => {
                        faults.push(format!("rights.{field}: must not be blank ({hint})"));
                    }
                    Some(Value::String(_)) => {}
                    Some(_) => faults.push(format!("rights.{field}: must be a string")),
                }
            }
            match obj.get("territories") {
                None => faults.push(
                    "rights.territories: list at least one territory (e.g. [\"001\"])".to_owned(),
                ),
                Some(Value::Array(arr)) => {
                    if arr.is_empty() {
                        faults.push(
                            "rights.territories: list at least one territory (e.g. [\"001\"])"
                                .to_owned(),
                        );
                    }
                    for (i, item) in arr.iter().enumerate() {
                        if item.as_str().is_none_or(|t| !is_territory(t)) {
                            faults.push(format!(
                                "rights.territories[{i}]: must be ISO 3166-1 alpha-2 or \"001\""
                            ));
                        }
                    }
                }
                Some(_) => faults.push("rights.territories: must be an array".to_owned()),
            }
        }
        Some(_) => faults.push("rights: must be an object".to_owned()),
    }
    match map.get("people") {
        None => faults
            .push("people: list consent references or [] when nobody real is shown".to_owned()),
        Some(Value::Array(arr)) => {
            for (i, item) in arr.iter().enumerate() {
                if item.as_str().is_none_or(|s| s.trim().is_empty()) {
                    faults.push(format!("people[{i}]: consent reference must not be blank"));
                }
            }
        }
        Some(_) => faults.push("people: must be an array of consent references".to_owned()),
    }
    if let Some(marks) = map.get("marks") {
        match marks.as_array() {
            None => faults.push("marks: must be an array".to_owned()),
            Some(list) => {
                let mut seen = BTreeSet::new();
                for (i, item) in list.iter().enumerate() {
                    let Some(obj) = item.as_object() else {
                        faults.push(format!("marks[{i}]: must be an object"));
                        continue;
                    };
                    check_unknown_keys(obj, &["id", "what", "at"], faults);
                    match obj.get("id").and_then(Value::as_str) {
                        Some("frame") => faults.push(format!(
                            "marks[{i}].id: \"frame\" is reserved; pick another mark id"
                        )),
                        Some(id) if is_plain_name(id) => {
                            if !seen.insert(id.to_owned()) {
                                faults.push(format!("marks[{i}].id {id:?}: duplicate mark id"));
                            }
                        }
                        _ => faults.push(format!(
                            "marks[{i}].id: must be lowercase letters, digits, and hyphens"
                        )),
                    }
                    if obj
                        .get("what")
                        .and_then(Value::as_str)
                        .is_none_or(|s| s.trim().is_empty())
                    {
                        faults.push(format!("marks[{i}].what: describe what sits at this mark"));
                    }
                    match obj.get("at").and_then(Value::as_array) {
                        Some(coords) if matches!(coords.len(), 2 | 4) => {
                            let vals: Option<Vec<u64>> = coords.iter().map(Value::as_u64).collect();
                            match vals {
                                Some(v) if v.iter().all(|&n| n <= 1000) => {
                                    if v.len() == 4 {
                                        if v[2] == 0 || v[3] == 0 {
                                            faults.push(format!(
                                                "marks[{i}].at: box width and height must be >= 1"
                                            ));
                                        } else if v[0] + v[2] > 1000 || v[1] + v[3] > 1000 {
                                            faults.push(format!(
                                                "marks[{i}].at: box extends past 0..=1000"
                                            ));
                                        }
                                    }
                                }
                                _ => faults.push(format!(
                                    "marks[{i}].at: coordinates must be integers in 0..=1000"
                                )),
                            }
                        }
                        _ => faults.push(format!(
                            "marks[{i}].at: write [x, y] or [x, y, width, height] in 0..=1000"
                        )),
                    }
                }
            }
        }
    }
}

impl PictureBrief {
    pub fn from_map(map: &Map<String, Value>) -> Result<PictureBrief> {
        let mut faults = Vec::new();
        check_unknown_keys(
            map,
            &[
                "title",
                "picture",
                "look",
                "words",
                "aspect",
                "minWidth",
                "transparent",
                "seed",
                "marks",
                "alt",
                "rights",
                "people",
            ],
            &mut faults,
        );
        check_common_raw(map, &mut faults);
        check_non_blank_str(map, "picture", "describe what is to be seen", &mut faults);
        match map.get("minWidth").and_then(Value::as_u64) {
            Some(n) if n >= 1 && u32::try_from(n).is_ok() => {}
            _ => faults.push("minWidth: must be a whole number >= 1".to_owned()),
        }
        if !faults.is_empty() {
            return Err(Refusal::invalid(faults.join("; ")));
        }
        serde_json::from_value(Value::Object(map.clone()))
            .map_err(|e| Refusal::invalid(format!("brief: {e}")))
    }

    /// The ordered shape as width over height; `None` when `aspect` is unset or invalid.
    pub fn ratio(&self) -> Option<f64> {
        self.aspect.as_deref().and_then(parse_ratio)
    }
}

impl EditBrief {
    pub fn from_map(map: &Map<String, Value>) -> Result<EditBrief> {
        let mut faults = Vec::new();
        check_unknown_keys(
            map,
            &[
                "title",
                "change",
                "keep",
                "look",
                "words",
                "aspect",
                "minWidth",
                "transparent",
                "seed",
                "marks",
                "alt",
                "rights",
                "people",
            ],
            &mut faults,
        );
        check_common_raw(map, &mut faults);
        check_opt_str(map, "keep", &mut faults);
        check_non_blank_str(
            map,
            "change",
            "describe what to change in source",
            &mut faults,
        );
        if let Some(mw) = opt_field(map, "minWidth") {
            match mw.as_u64() {
                Some(n) if n >= 1 && u32::try_from(n).is_ok() => {}
                _ => faults.push("minWidth: must be a whole number >= 1".to_owned()),
            }
        }
        if !faults.is_empty() {
            return Err(Refusal::invalid(faults.join("; ")));
        }
        serde_json::from_value(Value::Object(map.clone()))
            .map_err(|e| Refusal::invalid(format!("brief: {e}")))
    }

    pub fn ratio(&self) -> Option<f64> {
        self.aspect.as_deref().and_then(parse_ratio)
    }
}

/// The JSON Schema of one brief kind.
pub fn schema_for(kind: &str) -> Result<Value> {
    match kind {
        KIND_PICTURE => Ok(schemars::schema_for!(PictureBrief).to_value()),
        KIND_EDIT => Ok(schemars::schema_for!(EditBrief).to_value()),
        other => Err(Refusal::invalid(format!("cgsi makes no kind {other:?}"))),
    }
}

/// Backwards-compatible alias returning the `image.picture` schema.
pub fn schema() -> Value {
    schema_for(KIND_PICTURE).expect("valid picture schema")
}

/// Committed schema file names and contents under `schema/`.
pub fn schema_files() -> [(&'static str, String); 2] {
    let fmt = |kind: &str| {
        let val = schema_for(kind).expect("valid schema");
        format!(
            "{}\n",
            serde_json::to_string_pretty(&val).expect("serialize schema")
        )
    };
    [
        ("image.picture.brief.json", fmt(KIND_PICTURE)),
        ("image.edit.brief.json", fmt(KIND_EDIT)),
    ]
}
