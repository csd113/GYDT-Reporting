use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use uuid::{Builder, Uuid};

use crate::{ExportError, Photo};

/// Synthetic fixture code. Desktop numbering comes from the selected profile.
pub const DEFAULT_SITE_CODE: &str = "901";

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, Hash, PartialEq, Serialize)]
pub enum CollectionSite {
    #[default]
    #[serde(rename = "fixture-east")]
    ExampleEast,
    #[serde(rename = "fixture-west")]
    ExampleWest,
}

impl CollectionSite {
    pub const ALL: [Self; 2] = [Self::ExampleEast, Self::ExampleWest];

    #[must_use]
    pub const fn slot(self) -> usize {
        match self {
            Self::ExampleEast => 0,
            Self::ExampleWest => 1,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum Substance {
    Catalogue(u64),
    Unknown,
    Other,
}

impl Substance {
    #[must_use]
    pub fn parse(token: &str) -> Option<Self> {
        match token {
            "unknown" => Some(Self::Unknown),
            "other" => Some(Self::Other),
            _ => {
                let id = token.parse::<u64>().ok()?;
                (id > 0 && id.to_string() == token).then_some(Self::Catalogue(id))
            }
        }
    }
}

#[derive(Clone, Copy)]
pub struct Percentage {
    pub low: u8,
    pub high: u8,
}

#[derive(Clone)]
pub struct DetectedResult {
    pub substance: Substance,
    pub percentage: Option<Percentage>,
    pub other: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum StripResult {
    #[default]
    #[serde(rename = "Not Used")]
    NotUsed,
    Positive,
    Negative,
    Invalid,
}

impl StripResult {
    pub const ALL: [Self; 4] = [Self::NotUsed, Self::Positive, Self::Negative, Self::Invalid];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::NotUsed => "Not Used",
            Self::Positive => "Positive",
            Self::Negative => "Negative",
            Self::Invalid => "Invalid",
        }
    }
}

#[derive(Clone, Copy, Default, Serialize)]
pub struct Strips {
    #[serde(rename = "fent_strip")]
    pub fentanyl: StripResult,
    #[serde(rename = "benzo")]
    pub benzodiazepines: StripResult,
    pub medetomidine: StripResult,
    #[serde(rename = "lysergamide_strip")]
    pub lysergamide: StripResult,
}

#[derive(Clone, Copy, Serialize)]
pub enum Consumption {
    #[serde(rename = "n/a")]
    Unanswered,
    #[serde(rename = "pre")]
    Pre,
    #[serde(rename = "post")]
    Post,
}

#[derive(Clone, Copy, Serialize)]
pub enum AdverseEvents {
    #[serde(rename = "na")]
    Unanswered,
    #[serde(rename = "no")]
    No,
    #[serde(rename = "yes")]
    Yes,
}

/// The selected sample and its exportable fields. Store the identity with the
/// sample when it is first created, and pass it back unchanged on re-export.
pub struct Sample {
    pub id: Uuid,
    pub submission_number: String,
    pub visit: u32,
    pub site: CollectionSite,
    pub analysis_date: Date,
    pub collection_date: Date,
    pub purchase_city: Option<String>,
    pub expected_substance: Substance,
    pub sold_as_other: Option<String>,
    pub results: Vec<DetectedResult>,
    pub colour: String,
    pub colour_other: Option<String>,
    pub texture: String,
    pub texture_other: Option<String>,
    pub pill_shape: Option<String>,
    pub pill_shape_other: Option<String>,
    pub consumption: Consumption,
    pub adverse_events: AdverseEvents,
    pub adverse_events_other: Option<String>,
    pub strips: Strips,
    pub code_word: String,
    pub notes: Option<String>,
    pub photo: Option<Photo>,
}

/// Creates a new sample's `UUIDv4`. Call once when creating the sample.
///
/// # Errors
/// Returns an error if the operating system cannot provide randomness.
pub fn new_sample_id() -> Result<Uuid, ExportError> {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes)?;
    Ok(Builder::from_random_bytes(bytes).into_uuid())
}

pub const COLOURS: &[&str] = &[
    "Black",
    "Blue",
    "Light Blue",
    "Dark Blue",
    "Brown",
    "Light Brown",
    "Dark Brown",
    "Colourless",
    "Green",
    "Light Green",
    "Dark Green",
    "Grey",
    "Light Grey",
    "Dark Grey",
    "Orange",
    "Light Orange",
    "Dark Orange",
    "Pink",
    "Light Pink",
    "Dark Pink",
    "Purple",
    "Light Purple",
    "Dark Purple",
    "Red",
    "Light Red",
    "Dark Red",
    "White",
    "Yellow",
    "Light Yellow",
    "Dark Yellow",
    "other",
];
pub const SHAPES: &[(&str, &str)] = &[
    ("round", "Round"),
    ("rectangle", "Rectangle"),
    ("capsule", "Capsule"),
    ("teardrop", "Tear Drop"),
    ("oval", "Oval"),
    ("barrel", "Barrel"),
    ("cup", "Cup"),
    ("heart", "Heart"),
    ("star", "Star"),
    ("3-sided", "3-Sided"),
    ("4-sided", "4-Sided"),
    ("5-sided", "5-Sided"),
    ("6-sided", "6-Sided"),
    ("7-sided", "7-Sided"),
    ("8-sided", "8-Sided"),
    ("figure8", "Figure 8"),
    ("character", "Character"),
    ("unique", "Unique"),
    ("other", "Other"),
];

#[must_use]
pub fn pill_texture(value: &str) -> bool {
    matches!(value, "Tablet" | "Pressed Pill")
}

/// Supported new-entry texture tokens in the approved form's order.
#[must_use]
pub const fn live_textures() -> &'static [&'static str] {
    &[
        "Blotter",
        "Capsule",
        "Chunk",
        "Crystal",
        "Flake",
        "Granules",
        "Liquid",
        "Organic",
        "Paste",
        "Pebble",
        "Powder",
        "Pressed Pill",
        "Residue",
        "Tablet",
        "other",
    ]
}

/// Historic purchase-city default, independent of the testing site.
pub const DEFAULT_PURCHASE_CITY: &str = "Vancouver";

/// Exact City choice values from the `WordPress` ACF field export.
pub fn purchase_cities() -> impl Iterator<Item = &'static str> {
    include_str!("../data/purchase-cities.txt").lines()
}
