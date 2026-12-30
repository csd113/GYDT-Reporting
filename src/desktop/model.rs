use std::{io, path::Path, sync::Arc};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use gydt_results_compiler::{
    AdverseEvents, Consumption, Contact, DetectedResult, Percentage, Photo, Sample, Strips,
};
pub(super) use gydt_results_compiler::{
    COLOURS, CollectionSite as Site, SHAPES, StripResult as Strip, Substance as Selection,
    filename_stem, flat_text, pill_texture, sha256 as digest,
};
use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub(super) const MAX_JPEG: u64 = 4 * 1024 * 1024;
pub(super) const PHOTO_EXTENSIONS: &[&str] = &["jpg", "jpeg"];
pub(super) type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub(super) enum Channel {
    #[default]
    None,
    Email,
    Text,
}

impl Channel {
    pub(super) const ALL: [Self; 3] = [Self::None, Self::Email, Self::Text];

    pub(super) const fn label(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Email => "Email",
            Self::Text => "Text",
        }
    }

    pub(super) fn contact(self, address: &str) -> Contact<'_> {
        let address = address.trim();
        match (self, address.is_empty()) {
            (Self::Email, false) => Contact::Email(address),
            (Self::Text, false) => Contact::Text(address),
            _ => Contact::WordPressOnly,
        }
    }

    pub(super) fn extension(self, address: &str) -> Option<&'static str> {
        match self.contact(address) {
            Contact::Email(_) => Some("eml"),
            Contact::Text(_) => Some("txt"),
            Contact::WordPressOnly => None,
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub(super) struct ResultRow {
    pub(super) substance: Option<Selection>,
    pub(super) range: String,
    pub(super) custom: bool,
    pub(super) other: String,
}

pub(super) fn parse_range(range: &str) -> Option<Percentage> {
    let (low, high) = range.strip_suffix('%')?.split_once('-')?;
    let range = Percentage {
        low: low.parse().ok()?,
        high: high.parse().ok()?,
    };
    (range.low < range.high
        && range.high <= 100
        && range.low.to_string() == low
        && range.high.to_string() == high)
        .then_some(range)
}

impl ResultRow {
    fn result(&self) -> Result<Option<DetectedResult>> {
        let Some(substance) = self.substance else {
            if self.custom || !self.range.trim().is_empty() || !self.other.trim().is_empty() {
                return Err("Select a substance or clear this row before exporting.".into());
            }
            return Ok(None);
        };
        let percentage = if self.range.is_empty() && !self.custom {
            None
        } else {
            Some(
                parse_range(&self.range)
                    .ok_or("Enter an increasing percentage range such as 10-17%.")?,
            )
        };
        Ok(Some(DetectedResult {
            substance,
            percentage,
            other: optional_text(&self.other),
        }))
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(super) struct PhotoCopy {
    pub(super) name: String,
    pub(super) extension: String,
    data: Arc<str>,
}

impl PhotoCopy {
    pub(super) fn from_path(path: &Path) -> Result<Self> {
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or("Choose a JPEG with a readable filename.")?;
        let extension = photo_ext(name).ok_or("Choose a photo ending in .jpg or .jpeg.")?;
        let bytes = super::archive::read_file(path, MAX_JPEG, "JPG/JPEG photo")
            .map_err(|error| format!("Could not read {name}: {error}"))?;
        let validated = Photo::from_jpeg_bytes(extension, bytes)?;
        Ok(Self {
            name: name.into(),
            extension: extension.into(),
            data: STANDARD.encode(validated.into_jpeg_bytes()).into(),
        })
    }

    pub(super) fn new(name: &str, extension: &str, bytes: &[u8]) -> Self {
        Self {
            name: name.into(),
            extension: extension.into(),
            data: STANDARD.encode(bytes).into(),
        }
    }

    pub(super) fn bytes(&self) -> Result<Vec<u8>> {
        Ok(STANDARD.decode(self.data.as_bytes())?)
    }

    pub(super) fn identity(&self) -> String {
        digest(self.data.as_bytes())
    }

    pub(super) fn prepare(&self) -> std::result::Result<Photo, gydt_results_compiler::ExportError> {
        let bytes = self
            .bytes()
            .map_err(|_| gydt_results_compiler::ExportError::InvalidField {
                field: "photo",
                reason: "The saved photo is unreadable. Choose it again.",
            })?;
        if self.extension == "webp" {
            Photo::from_archive(&self.extension, bytes)
        } else {
            Photo::from_jpeg_bytes(&self.extension, bytes)
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum SpectrumChoice {
    Keep,
    Replace,
    Remove,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct ArchivedSpectrum {
    pub(super) name: String,
    pub(super) bytes: Arc<[u8]>,
    pub(super) choice: SpectrumChoice,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(super) struct Draft {
    #[serde(default)]
    pub(super) intake: gydt_results_compiler::Intake,
    // Missing archive answers stay unconfirmed even if a daily row supplies a value.
    #[serde(skip)]
    pub(super) archive_intake: Option<gydt_results_compiler::ResultsIntake>,
    #[serde(skip)]
    pub(super) daily_intake: Option<[bool; 4]>,
    // In-memory projection of the opened form, independent of the current daily row.
    #[serde(skip)]
    pub(super) archive_answers: Option<Arc<csv::StringRecord>>,
    // The daily CSV records "Yes" but deliberately leaves the lab blank.
    #[serde(skip)]
    pub(super) unknown_lab: bool,
    pub(super) id: Uuid,
    pub(super) title: String,
    pub(super) suggested_title: Option<String>,
    pub(super) visit: String,
    pub(super) suggested_visit: Option<u32>,
    /// High-water marks for this sample's analysis day, by site.
    #[serde(default)]
    pub(super) visit_claims: [u32; 2],
    pub(super) site: Site,
    pub(super) analysis_date: String,
    pub(super) collection_date: String,
    #[serde(default)]
    pub(super) purchase_city: Option<String>,
    pub(super) expected: Option<Selection>,
    pub(super) sold_as_other: String,
    pub(super) rows: Vec<ResultRow>,
    pub(super) colour: String,
    pub(super) colour_other: String,
    pub(super) texture: String,
    pub(super) texture_other: String,
    pub(super) shape: String,
    pub(super) shape_other: String,
    pub(super) used: Option<bool>,
    pub(super) effects: Option<bool>,
    pub(super) effects_other: String,
    pub(super) strips: [Strip; 4],
    pub(super) code_word: String,
    pub(super) notes: String,
    pub(super) photo: Option<PhotoCopy>,
    // A verified archive snapshot belongs to this tab, never the stored intake record.
    #[serde(skip)]
    pub(super) spectrum: Option<ArchivedSpectrum>,
    pub(super) channel: Channel,
    pub(super) address: String,
    pub(super) exported: bool,
}

impl Draft {
    pub(super) fn fresh(site: Site, day: Date) -> Result<Self> {
        Ok(Self {
            intake: gydt_results_compiler::Intake::default(),
            archive_intake: None,
            daily_intake: None,
            archive_answers: None,
            unknown_lab: false,
            id: gydt_results_compiler::new_sample_id()?,
            title: String::new(),
            suggested_title: None,
            visit: String::new(),
            suggested_visit: None,
            visit_claims: [0; 2],
            site,
            analysis_date: day.to_string(),
            collection_date: day.to_string(),
            purchase_city: None,
            expected: None,
            sold_as_other: String::new(),
            rows: vec![ResultRow::default()],
            colour: String::new(),
            colour_other: String::new(),
            texture: String::new(),
            texture_other: String::new(),
            shape: String::new(),
            shape_other: String::new(),
            used: None,
            effects: None,
            effects_other: String::new(),
            strips: [Strip::NotUsed; 4],
            code_word: String::new(),
            notes: String::new(),
            photo: None,
            spectrum: None,
            channel: Channel::None,
            address: String::new(),
            exported: false,
        })
    }

    pub(super) fn tab_label(&self) -> &str {
        if self.title.trim().is_empty() {
            "New sample"
        } else {
            &self.title
        }
    }

    pub(super) fn results_intake(&self) -> gydt_results_compiler::ResultsIntake {
        let mut answers = gydt_results_compiler::ResultsIntake::from(self.intake);
        if self.unknown_lab {
            answers.confirmatory = Some(true);
            answers.confirmatory_lab = None;
        }
        if let Some(confirmed) = self.archive_intake {
            answers.sample_collection = confirmed.sample_collection.and(answers.sample_collection);
            answers.alert = confirmed.alert.and(answers.alert);
            answers.confirmatory = confirmed.confirmatory.and(answers.confirmatory);
            answers.confirmatory_lab = confirmed.confirmatory_lab.and(answers.confirmatory_lab);
            answers.flag = confirmed.flag.and(answers.flag);
        }
        answers
    }

    pub(super) fn saved_for_confirmatory(&self) -> bool {
        self.unknown_lab || self.intake.confirmatory_lab != gydt_results_compiler::Lab::None
    }

    pub(super) fn has_entry_data(&self) -> bool {
        (self.suggested_title.is_none() && !self.title.trim().is_empty())
            || (self.collection_date != self.analysis_date
                && valid_date(&self.collection_date).is_some())
            || self.intake != gydt_results_compiler::Intake::default()
            || self.purchase_city.is_some()
            || self.expected.is_some()
            || self.rows.iter().any(|row| row != &ResultRow::default())
            || !self.colour.is_empty()
            || !self.texture.is_empty()
            || self.used.is_some()
            || self.effects.is_some()
            || self.strips.iter().any(|strip| *strip != Strip::NotUsed)
            || [&self.code_word, &self.notes, &self.address]
                .iter()
                .any(|value| !value.trim().is_empty())
            || self.photo.is_some()
    }

    pub(super) fn suggest_visit(&mut self, visit: u32) {
        self.visit = visit.to_string();
        self.suggested_visit = Some(visit);
    }

    pub(super) fn claimed_visit(&self, site: Site) -> Option<u32> {
        self.visit_claims
            .get(site.slot())
            .copied()
            .filter(|visit| *visit > 0)
    }

    pub(super) fn claim_visit(&mut self) {
        if let Some(visit) = parse_visit(&self.visit)
            && let Some(highest) = self.visit_claims.get_mut(self.site.slot())
        {
            *highest = (*highest).max(visit);
        }
    }

    pub(super) fn has_missing(&self) -> bool {
        self.title.trim().is_empty()
            || parse_visit(&self.visit).is_none()
            || valid_date(&self.collection_date).is_none()
            || self.expected.is_none()
            || self.colour.is_empty()
            || self.texture.is_empty()
            || !self.rows.iter().any(|row| row.substance.is_some())
    }

    pub(super) fn normalize(&mut self) {
        for value in [
            &mut self.title,
            &mut self.code_word,
            &mut self.sold_as_other,
            &mut self.colour_other,
            &mut self.texture_other,
            &mut self.shape_other,
            &mut self.effects_other,
        ] {
            *value = flat_text(value);
        }
        for row in &mut self.rows {
            row.other = flat_text(&row.other);
        }
    }

    #[cfg(test)]
    pub(super) fn to_sample(&self) -> Result<Sample> {
        let mut sample = self.export_fields()?;
        sample.photo = self.photo.as_ref().map(PhotoCopy::prepare).transpose()?;
        Ok(sample)
    }

    pub(super) fn export_fields(&self) -> Result<Sample> {
        let [fentanyl, benzodiazepines, medetomidine, lysergamide] = self.strips;
        Ok(Sample {
            id: self.id,
            submission_number: self.title.clone(),
            visit: parse_visit(&self.visit).ok_or("Enter a positive Visit number.")?,
            site: self.site,
            analysis_date: valid_date(&self.analysis_date).ok_or("Invalid analysis date.")?,
            collection_date: valid_date(&self.collection_date)
                .ok_or("Enter a date as YYYY-MM-DD.")?,
            purchase_city: self.purchase_city.clone(),
            expected_substance: self.expected.ok_or("Choose an expected substance.")?,
            sold_as_other: optional_text(&self.sold_as_other),
            results: self
                .rows
                .iter()
                .enumerate()
                .filter_map(|(index, row)| {
                    row.result().transpose().map(|result| {
                        result.map_err(|error| {
                            format!("Detected substance row {}. {error}", index + 1).into()
                        })
                    })
                })
                .collect::<Result<_>>()?,
            colour: self.colour.clone(),
            colour_other: optional_text(&self.colour_other),
            texture: self.texture.clone(),
            texture_other: optional_text(&self.texture_other),
            pill_shape: optional_text(&self.shape),
            pill_shape_other: optional_text(&self.shape_other),
            consumption: match self.used {
                None => Consumption::Unanswered,
                Some(false) => Consumption::Pre,
                Some(true) => Consumption::Post,
            },
            adverse_events: match self.effects {
                None => AdverseEvents::Unanswered,
                Some(false) => AdverseEvents::No,
                Some(true) => AdverseEvents::Yes,
            },
            adverse_events_other: optional_text(&self.effects_other),
            strips: Strips {
                fentanyl,
                benzodiazepines,
                medetomidine,
                lysergamide,
            },
            code_word: self.code_word.clone(),
            // Preserve multiline content for the quoted CSV. The Results
            // validator still normalizes its own copy for the ACF text field.
            notes: (!self.notes.trim().is_empty()).then(|| self.notes.trim().to_owned()),
            photo: None,
        })
    }
}

pub(super) fn parse_visit(value: &str) -> Option<u32> {
    let value = value.trim();
    if !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    value
        .parse::<u32>()
        .ok()
        .filter(|visit| (1..=2_147_483_647).contains(visit))
}

pub(super) fn valid_date(value: &str) -> Option<Date> {
    let date: Date = value.parse().ok()?;
    (date.year() >= 1000 && date.to_string() == value).then_some(date)
}

pub(super) fn photo_ext(name: &str) -> Option<&str> {
    let (_, extension) = name.rsplit_once('.')?;
    PHOTO_EXTENSIONS
        .iter()
        .any(|candidate| extension.eq_ignore_ascii_case(candidate))
        .then_some(extension)
}

fn optional_text(value: &str) -> Option<String> {
    (!value.trim().is_empty()).then(|| value.to_owned())
}

pub(super) fn invalid(message: &'static str) -> Box<dyn std::error::Error + Send + Sync> {
    io::Error::new(io::ErrorKind::InvalidData, message).into()
}
