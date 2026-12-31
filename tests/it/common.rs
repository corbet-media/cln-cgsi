//! Pictures made by code, standing in for a picture model.

use std::io::Cursor;

use cgsi::brief::Brief;
use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};
use serde_json::{Map, Value, json};

/// The order's brief the good picture answers: 4:5, at least 160 across.
pub fn wish() -> Value {
    json!({
        "title": "Heron",
        "picture": "A heron standing in shallow water.",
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
    })
}

pub fn members(value: Value) -> Map<String, Value> {
    value.as_object().cloned().expect("an object")
}

pub fn brief() -> Brief {
    Brief::from_map(&members(wish())).expect("a brief")
}

pub fn draw(width: u32, height: u32, colour: impl Fn(u32, u32) -> [u8; 4]) -> RgbaImage {
    RgbaImage::from_fn(width, height, |x, y| Rgba(colour(x, y)))
}

/// Something with detail everywhere: what a full picture looks like to the checks.
pub fn busy(x: u32, y: u32) -> [u8; 4] {
    [
        (x * 3 % 200) as u8 + 20,
        (y * 5 % 200) as u8 + 20,
        ((x + y) % 97) as u8 + 60,
        255,
    ]
}

pub fn encode(picture: &RgbaImage, format: ImageFormat) -> Vec<u8> {
    let picture = DynamicImage::ImageRgba8(picture.clone());
    // JPEG has no see-through parts.
    let picture = match format {
        ImageFormat::Jpeg => DynamicImage::ImageRgb8(picture.into_rgb8()),
        _ => picture,
    };
    let mut bytes = Cursor::new(Vec::new());
    picture.write_to(&mut bytes, format).expect("encodes");
    bytes.into_inner()
}

pub fn png(picture: &RgbaImage) -> Vec<u8> {
    encode(picture, ImageFormat::Png)
}

/// The picture that passes every check.
pub fn good() -> Vec<u8> {
    png(&draw(200, 250, busy))
}
