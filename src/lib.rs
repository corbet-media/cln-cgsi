//! `cgsi`, media images: pictures and edits.
//!
//! A picture is made by a model that cai serves; which one is never known here and never asked, so
//! this crate asks and judges and draws nothing. The prompt is compiled by code ([`prompt`]), what
//! comes back is decoded ([`measure`]) and checked ([`checks`]). Money is the kit's concern:
//! nothing here adds to it.

#![forbid(unsafe_code)]

pub mod brief;
pub mod checks;
pub mod generator;
pub mod inputs;
pub mod measure;
pub mod prompt;
pub mod style;

pub use cgs::{Refusal, Result};
pub use generator::{Images, KIND};
