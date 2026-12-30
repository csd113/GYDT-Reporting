#[path = "csv_row.rs"]
mod csv_row;

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    io::{Cursor, Write as _},
    sync::Arc,
};

use jiff::{Timestamp, civil::Date, tz::TimeZone};
use serde::Serialize;
use uuid::{Uuid, Variant, Version};
use zip::{CompressionMethod, System, ZipWriter, write::SimpleFileOptions};

use crate::{
    AdverseEvents, COLOURS, Catalogue, CollectionSite, Consumption, ExportError, OpusSource,
    Profile, Reporting, SHAPES, Sample, Strips, Substance, draft, invalid, live_textures,
    opus::MAX_BATCH_OPUS_BYTES, sha256,
};

const MAX_MANIFEST: usize = 8 * 1024;
const MAX_DATA: usize = 64 * 1024;
const MAX_ZIP: usize = 5 * 1024 * 1024;
// One full WordPress selection of maximum-sized ZIPs. Smaller ZIPs may
// share this budget across larger selections. Sibling OPUS has its own cap.
const MAX_BATCH_ZIPS: usize = 20 * MAX_ZIP;

fn remaining_zip_budget(available: usize, size: usize) -> Result<usize, ExportError> {
    available.checked_sub(size).ok_or_else(|| {
        invalid(
            "selection",
            "The ZIPs total more than 100 MiB. Export fewer samples together.",
        )
    })
}
#[derive(Clone, Copy)]
pub enum Contact<'a> {
    WordPressOnly,
    Email(&'a str),
    Text(&'a str),
}

/// The identity and scope of a previously successful export. Persist these
/// entries alongside the desktop records across export-folder changes.
pub struct ExportHistoryEntry {
    pub id: Uuid,
    pub submission_number: String,
    pub site: CollectionSite,
    pub analysis_date: Date,
}

#[derive(Clone, Copy)]
pub struct ExportRequest<'a> {
    pub contact: Contact<'a>,
    pub exported_at: Timestamp,
    pub history: &'a [ExportHistoryEntry],
    pub confirmed_reexports: &'a [Uuid],
}

pub struct Artifact {
    pub(crate) name: String,
    pub(crate) bytes: Vec<u8>,
}

/// A validated, immutable selection of output files.
pub struct PreparedExport {
    pub(crate) outputs: Vec<Arc<Artifact>>,
    pub(crate) retained_names: Vec<String>,
    pub(crate) history: Vec<ExportHistoryEntry>,
    pub(crate) opus_source: Option<Arc<same_file::Handle>>,
}

impl PreparedExport {
    /// A destination guard for an export that has no `WordPress` artifacts.
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            outputs: Vec::new(),
            retained_names: Vec::new(),
            history: Vec::new(),
            opus_source: None,
        }
    }

    /// Exclude already published artifacts from a retry. The caller must keep
    /// their fingerprints and recheck them at publication.
    pub fn skip_published(&mut self, mut published: impl FnMut(&str, &[u8]) -> bool) {
        self.outputs.retain(|artifact| {
            if published(&artifact.name, &artifact.bytes) {
                self.retained_names.push(artifact.name.clone());
                false
            } else {
                true
            }
        });
    }

    /// Keep earlier client messages intact. Use the first vacant or identical
    /// draft name, subject to the normal conflict checks at publication.
    ///
    /// # Errors
    /// Returns a conflict if no safe filename remains.
    pub fn preserve_drafts(
        &mut self,
        mut available: impl FnMut(&str, &[u8]) -> bool,
    ) -> Result<(), ExportError> {
        let Some(draft) = self.outputs.last_mut().and_then(Arc::get_mut) else {
            return Ok(());
        };
        let Some((stem, ext @ ("eml" | "txt"))) = draft.name.rsplit_once('.') else {
            return Ok(());
        };
        if !available(&draft.name, &draft.bytes) {
            draft.name = (2..=999)
                .map(|n| format!("{stem}-{n}.{ext}"))
                .find(|name| available(name, &draft.bytes))
                .ok_or_else(|| ExportError::OutputNameConflict(draft.name.clone()))?;
        }
        Ok(())
    }

    /// The exact filenames to show before writing or approving replacements.
    pub fn filenames(&self) -> impl ExactSizeIterator<Item = &str> {
        self.outputs.iter().map(|output| output.name.as_str())
    }

    /// SHA-256 of the exact staged spectrum, including for archive re-exports.
    #[must_use]
    pub fn spectrum_digest(&self, title: &str) -> Option<String> {
        let name = crate::opus::member_name(title)?;
        self.outputs
            .iter()
            .find(|output| output.name == name)
            .map(|output| sha256(&output.bytes))
    }

    /// Entries to persist after all outputs have been saved successfully.
    #[must_use]
    pub fn history(&self) -> &[ExportHistoryEntry] {
        &self.history
    }
}

#[derive(Serialize)]
pub struct Payload<'a> {
    #[serde(flatten)]
    intake: crate::ResultsIntake,
    pub(crate) submission_number: String,
    visit: u32,
    site: &'a str,
    analysis_date: String,
    collection_date: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    city: Option<&'a str>,
    expected_substance: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    sold_as_other: Option<String>,
    pub(crate) results: Vec<Detection>,
    colour: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    colour_other: Option<String>,
    texture: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    texture_other: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pill_shape: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pill_shape_other: Option<String>,
    pre_post_consumption: Consumption,
    adverse_events: AdverseEvents,
    #[serde(skip_serializing_if = "Option::is_none")]
    advertse_events_yes_other: Option<String>,
    #[serde(flatten)]
    pub(crate) strips: Strips,
    pub(crate) client: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) notes: Option<String>,
}

#[derive(Serialize)]
pub struct Detection {
    pub(crate) substance: String,
    pub(crate) percentage: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) other: Option<String>,
}

#[derive(Serialize)]
struct Manifest<'a> {
    format_version: u8,
    sample_id: String,
    exported_at: &'a str,
    catalogue_version: &'a str,
    files: BTreeMap<&'a str, Member>,
}

#[derive(Serialize)]
struct Member {
    bytes: usize,
    sha256: String,
}

/// Validates the entire selection and prepares one ZIP per sample and at most
/// one contact draft. Newly generated code words are retained in `samples`.
///
/// # Errors
/// Returns an error when input, catalogue selections, history, or filenames
/// conflict with the format. Preparation does not write to the destination.
pub fn prepare_export(
    samples: &mut [Sample],
    catalogue: &Catalogue,
    request: ExportRequest<'_>,
) -> Result<PreparedExport, ExportError> {
    let templates = draft::Templates::fixture();
    ReportingBatch::validate(
        samples,
        catalogue,
        &templates,
        |site| match site {
            CollectionSite::ExampleEast => "fixture-east",
            CollectionSite::ExampleWest => "fixture-west",
        },
        request,
        BatchMedia::default(),
    )?
    .wordpress(request.contact, &|_| Ok(None))
}

/// Prepares the same format-1 export with the selected private profile.
///
/// # Errors
/// Returns an error if the supplied sample or profile cannot form a ZIP.
pub fn prepare_profile_export(
    samples: &mut [Sample],
    profile: &Profile,
    request: ExportRequest<'_>,
) -> Result<PreparedExport, ExportError> {
    prepare_profile_export_with_opus(samples, profile, request, None)
}

/// Prepares a desktop export, optionally collecting an exact OPUS member per sample.
/// # Errors
/// Returns an error if any selected sample or spectrum cannot be prepared.
pub fn prepare_profile_export_with_opus(
    samples: &mut [Sample],
    profile: &Profile,
    request: ExportRequest<'_>,
    opus: Option<&OpusSource>,
) -> Result<PreparedExport, ExportError> {
    ReportingBatch::new(samples, profile, request, opus, &[], &[])?
        .wordpress(request.contact, &|_| Ok(None))
}

/// Per-sample instruction for re-exporting an archive with a verified spectrum.
#[derive(Clone, Copy)]
pub enum Spectrum<'a> {
    Settings,
    Original { name: &'a str, bytes: &'a [u8] },
    Omit,
}

type LoadPhoto<'a> = dyn Fn(usize) -> Result<Option<crate::Photo>, ExportError> + 'a;

#[derive(Default, Clone, Copy)]
struct BatchMedia<'a, 'r> {
    opus: Option<&'a OpusSource>,
    spectra: &'a [Spectrum<'a>],
    reporting: &'r [Reporting],
}

impl BatchMedia<'_, '_> {
    fn spectrum(
        &self,
        index: usize,
        payload: &Payload<'_>,
        opus_size: &mut usize,
    ) -> Result<Option<Arc<Artifact>>, ExportError> {
        let spectrum = snapshot(
            self.spectra
                .get(index)
                .copied()
                .unwrap_or(Spectrum::Settings),
            &payload.submission_number,
            self.opus,
        )?;
        if let Some((_, bytes)) = &spectrum {
            *opus_size += bytes.len();
            if *opus_size > MAX_BATCH_OPUS_BYTES {
                return Err(ExportError::Opus("The selected OPUS files total more than 32 MiB. Export fewer samples at a time.".into()));
            }
        }
        Ok(spectrum.map(|(name, bytes)| Arc::new(Artifact { name, bytes })))
    }
}

impl Sample {
    /// Project the visible answers for comparing an opened result with later
    /// edits. This does not look up a spectrum or authorize publication.
    ///
    /// # Errors
    /// Returns a validation error for invalid sample fields or reporting data.
    pub fn reporting_preview(
        &self,
        profile: &Profile,
        report: &Reporting,
    ) -> Result<csv::StringRecord, ExportError> {
        if !report.valid() {
            return Err(invalid(
                "reporting",
                "Review the visit date and advanced fields.",
            ));
        }
        let catalogue = profile.catalogue();
        let payload = validate(self, catalogue, profile.site(self.site).token())?;
        Ok(payload
            .csv_row(catalogue, report, self.notes.as_deref())
            .into())
    }
}

/// One validated row and the guarded spectrum used by both destinations.
pub struct DailySample {
    pub id: Uuid,
    pub row: csv::StringRecord,
    spectrum: Arc<Artifact>,
}

impl DailySample {
    #[must_use]
    pub fn spectrum(&self) -> (&str, &[u8]) {
        (&self.spectrum.name, &self.spectrum.bytes)
    }
}

/// The selection is checked once. Both outputs use the same sample data,
/// history and instrument snapshots, even when one destination cannot be saved.
pub struct ReportingBatch<'a> {
    samples: &'a mut [Sample],
    payloads: Vec<Payload<'a>>,
    history: Vec<ExportHistoryEntry>,
    catalogue: &'a Catalogue,
    templates: &'a draft::Templates,
    exported_at: Timestamp,
    opus_source: Option<Arc<same_file::Handle>>,
    spectra: Vec<Option<Arc<Artifact>>>,
    reports: &'a [Reporting],
}

fn snapshot(
    choice: Spectrum<'_>,
    title: &str,
    opus: Option<&OpusSource>,
) -> Result<Option<(String, Vec<u8>)>, ExportError> {
    Ok(match choice {
        Spectrum::Settings => opus.map(|src| src.snapshot(title)).transpose()?,
        Spectrum::Omit => None,
        Spectrum::Original { name, bytes } => {
            if crate::opus::member_name(title).as_deref() != Some(name)
                || bytes.is_empty()
                || bytes.len() as u64 > crate::MAX_OPUS_BYTES
            {
                return Err(ExportError::Opus("The original spectrum no longer matches the submission number. Restore the number or explicitly replace or remove the spectrum.".into()));
            }
            Some((name.to_owned(), bytes.to_vec()))
        }
    })
}

fn visit_contact<'a>(samples: &[Sample], contact: Contact<'a>) -> Result<Contact<'a>, ExportError> {
    let contact = draft::validate_contact(contact)?;
    if !matches!(contact, Contact::WordPressOnly)
        && let Some((first, rest)) = samples.split_first()
        && rest.iter().any(|sample| {
            (sample.site, sample.analysis_date, sample.visit)
                != (first.site, first.analysis_date, first.visit)
        })
    {
        return Err(ExportError::MixedContactVisit);
    }
    Ok(contact)
}

impl<'a> ReportingBatch<'a> {
    /// # Errors
    /// Reject invalid fields, conflicting identities and unreadable spectra before writing.
    pub fn new(
        samples: &'a mut [Sample],
        profile: &'a Profile,
        request: ExportRequest<'_>,
        opus: Option<&OpusSource>,
        spectra: &[Spectrum<'_>],
        reporting: &'a [Reporting],
    ) -> Result<Self, ExportError> {
        if !reporting.is_empty()
            && (reporting.len() != samples.len() || reporting.iter().any(|r| !r.valid()))
        {
            return Err(invalid(
                "reporting",
                "Review the visit date and advanced fields.",
            ));
        }
        if !spectra.is_empty() && spectra.len() != samples.len() {
            return Err(ExportError::Opus(
                "The spectrum selection changed. Review the batch.".into(),
            ));
        }
        Self::validate(
            samples,
            profile.catalogue(),
            &profile.templates,
            |site| profile.site(site).token(),
            request,
            BatchMedia {
                opus,
                spectra,
                reporting,
            },
        )
    }

    fn validate(
        samples: &'a mut [Sample],
        catalogue: &'a Catalogue,
        templates: &'a draft::Templates,
        site_token: impl Fn(CollectionSite) -> &'a str,
        request: ExportRequest<'_>,
        media: BatchMedia<'_, 'a>,
    ) -> Result<Self, ExportError> {
        if samples.is_empty() {
            return Err(invalid("selection", "Select at least one sample."));
        }
        let payloads = samples
            .iter()
            .enumerate()
            .map(|(index, sample)| {
                validate(sample, catalogue, site_token(sample.site)).map_err(|error| {
                    ExportError::Sample {
                        number: index + 1,
                        error: Box::new(error),
                    }
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        let history = collect_history(samples, &payloads, &request)?;
        if request.exported_at.to_zoned_datetime(TimeZone::UTC).year() < 1 {
            return Err(invalid(
                "export timestamp",
                "Use a UTC timestamp in years 0001–9999.",
            ));
        }
        let mut total = 0;
        let spectra = payloads
            .iter()
            .enumerate()
            .map(|(i, payload)| media.spectrum(i, payload, &mut total))
            .collect::<Result<_, _>>()?;
        Ok(Self {
            samples,
            payloads,
            history,
            catalogue,
            templates,
            exported_at: request.exported_at,
            opus_source: media.opus.map(|source| Arc::clone(&source.identity)),
            spectra,
            reports: media.reporting,
        })
    }

    /// # Errors
    /// Daily rows require the visit time recorded at the export click.
    pub fn daily_samples(&self) -> Result<Vec<DailySample>, ExportError> {
        if self.reports.is_empty() {
            return Err(invalid("reporting", "Missing visit details."));
        }
        self.samples
            .iter()
            .zip(&self.payloads)
            .zip(self.reports)
            .zip(&self.spectra)
            .map(|(((sample, payload), report), spectrum)| {
                Ok(DailySample {
                    id: sample.id,
                    row: payload
                        .csv_row(self.catalogue, report, sample.notes.as_deref())
                        .into(),
                    spectrum: spectrum.clone().ok_or_else(|| {
                        ExportError::Opus(format!(
                            "BCCSU requires the matching {}.0 spectrum.",
                            payload.submission_number
                        ))
                    })?,
                })
            })
            .collect()
    }

    /// # Errors
    /// Reject invalid contact, photo or output data. Retain generated codes only on success.
    pub fn wordpress(
        self,
        contact: Contact<'_>,
        load_photo: &LoadPhoto<'_>,
    ) -> Result<PreparedExport, ExportError> {
        let Self {
            samples,
            mut payloads,
            history,
            catalogue,
            templates,
            exported_at: instant,
            opus_source,
            spectra,
            reports,
        } = self;
        let contact = visit_contact(samples, contact)?;
        for (payload, report) in payloads.iter_mut().zip(reports) {
            if !report.results.valid() {
                return Err(invalid(
                    "confirmatory lab",
                    "Check the saved sample and lab selection.",
                ));
            }
            payload.intake = report.results;
        }
        let first = payloads
            .first()
            .ok_or_else(|| invalid("selection", "Select at least one sample."))?;
        let first_stem = filename_stem(&first.submission_number);
        let exported_at = instant.strftime("%Y-%m-%dT%H:%M:%SZ").to_string();
        let mut names = HashSet::new();
        let mut outputs = Vec::new();
        let mut zip_budget = MAX_BATCH_ZIPS;
        let visit_key = |sample: &Sample| (sample.site, sample.analysis_date, sample.visit);
        let mut visit_codes = HashMap::<_, HashSet<_>>::new();
        for (sample, payload) in samples.iter().zip(&payloads) {
            if !payload.client.is_empty() {
                visit_codes
                    .entry(visit_key(sample))
                    .or_default()
                    .insert(payload.client.to_ascii_uppercase());
            }
        }
        for (index, ((sample, payload), spectrum)) in
            samples.iter().zip(&mut payloads).zip(spectra).enumerate()
        {
            let stem = filename_stem(&payload.submission_number);
            let name = format!("{stem}.zip");
            if !names.insert(name.to_ascii_lowercase()) {
                return Err(ExportError::OutputNameConflict(name));
            }
            if payload.client.is_empty() {
                let reserved = visit_codes.entry(visit_key(sample)).or_default();
                payload.client = reserve_code(reserved, random_code_start()?)?;
            }
            let photo = load_photo(index).map_err(|error| ExportError::Sample {
                number: index + 1,
                error: Box::new(error),
            })?;
            if photo.is_some() && sample.photo.is_some() {
                return Err(invalid("photo", "Choose only one photo per sample."));
            }
            let bytes = package(
                payload,
                sample.id,
                photo.as_ref().or(sample.photo.as_ref()),
                &stem,
                &exported_at,
                catalogue.version(),
                spectrum
                    .as_ref()
                    .map(|file| (file.name.as_str(), file.bytes.as_slice())),
            )?;
            zip_budget = remaining_zip_budget(zip_budget, bytes.len())?;
            outputs.push(Arc::new(Artifact { name, bytes }));
            if let Some(file) = spectrum {
                // The exact spectrum stem is the same as the unique ZIP stem.
                outputs.push(file);
            }
        }
        if let Some(artifact) = draft::make(contact, catalogue, templates, &payloads, &first_stem)?
        {
            outputs.push(Arc::new(artifact));
        }
        for (sample, payload) in samples.iter_mut().zip(payloads) {
            if sample.code_word.trim().is_empty() {
                sample.code_word = payload.client;
            }
        }
        Ok(PreparedExport {
            outputs,
            retained_names: Vec::new(),
            history,
            opus_source,
        })
    }
}

fn validate<'a>(
    sample: &Sample,
    catalogue: &Catalogue,
    site: &'a str,
) -> Result<Payload<'a>, ExportError> {
    validate_identity(sample)?;
    let submission_number = required_text(&sample.submission_number, "submission number", 200)?;
    let expected_substance = substance(sample.expected_substance, catalogue, "expected substance")?;
    let sold_as_other = optional_text(
        sample.sold_as_other.as_deref(),
        "Sold As details",
        255,
        expected_substance == "other",
    )?;
    let city = sample
        .purchase_city
        .as_deref()
        .map(|value| {
            crate::purchase_cities()
                .find(|&city| city == value)
                .ok_or_else(|| invalid("purchase city", "Choose a city from the list."))
        })
        .transpose()?
        .filter(|&value| value != crate::DEFAULT_PURCHASE_CITY);
    let results = detections(sample, catalogue)?;
    let colour = choice(&sample.colour, COLOURS, "sample colour")?;
    let texture = choice(&sample.texture, live_textures(), "sample texture")?;
    let pill_shape = sample
        .pill_shape
        .as_deref()
        .filter(|value| crate::pill_texture(texture) && !value.is_empty())
        .map(|value| {
            SHAPES
                .iter()
                .find(|(token, _)| *token == value)
                .map(|(token, _)| *token)
                .ok_or_else(|| invalid("shape", "Choose a supported value."))
        })
        .transpose()?;
    if matches!(sample.consumption, Consumption::Unanswered)
        && !matches!(sample.adverse_events, AdverseEvents::Unanswered)
    {
        return Err(invalid(
            "unexpected effects",
            "Answer whether the sample was used first.",
        ));
    }

    Ok(Payload {
        intake: crate::ResultsIntake::default(),
        submission_number,
        visit: sample.visit,
        site,
        analysis_date: sample.analysis_date.to_string(),
        collection_date: sample.collection_date.to_string(),
        city,
        expected_substance,
        sold_as_other,
        results,
        colour,
        texture,
        pill_shape,
        colour_other: optional_text(
            sample.colour_other.as_deref(),
            "colour details",
            255,
            colour == "other",
        )?,
        texture_other: optional_text(
            sample.texture_other.as_deref(),
            "texture details",
            255,
            texture == "other",
        )?,
        pill_shape_other: optional_text(
            sample.pill_shape_other.as_deref(),
            "shape details",
            255,
            pill_shape == Some("other"),
        )?,
        pre_post_consumption: sample.consumption,
        adverse_events: sample.adverse_events,
        advertse_events_yes_other: optional_text(
            sample.adverse_events_other.as_deref(),
            "unexpected effects details",
            255,
            matches!(sample.adverse_events, AdverseEvents::Yes),
        )?,
        strips: sample.strips,
        client: text(&sample.code_word, "code word", 255)?.unwrap_or_default(),
        notes: optional_text(sample.notes.as_deref(), "notes", 2000, true)?,
    })
}

fn validate_identity(sample: &Sample) -> Result<(), ExportError> {
    if sample.id.get_version() != Some(Version::Random)
        || sample.id.get_variant() != Variant::RFC4122
    {
        return Err(invalid(
            "sample ID",
            "Use the saved UUIDv4 for this sample.",
        ));
    }
    if !(1..=2_147_483_647).contains(&sample.visit) {
        return Err(invalid(
            "Visit number",
            "Enter a positive integer up to 2,147,483,647.",
        ));
    }
    if sample.analysis_date.year() < 1000 || sample.collection_date.year() < 1000 {
        return Err(invalid("date", "Use years 1000–9999."));
    }
    let zone = TimeZone::get("America/Vancouver")
        .map_err(|_| invalid("collection date", "The Vancouver time zone is unavailable."))?;
    zone.to_ambiguous_zoned_datetime(sample.collection_date.at(0, 0, 0, 0))
        .unambiguous()
        .map_err(|_| {
            invalid(
                "collection date",
                "The date has no unique Vancouver midnight.",
            )
        })?;

    Ok(())
}

fn choice(
    value: &str,
    allowed: &'static [&'static str],
    field: &'static str,
) -> Result<&'static str, ExportError> {
    allowed
        .iter()
        .copied()
        .find(|&item| item == value)
        .ok_or_else(|| invalid(field, "Choose a supported value."))
}

fn substance(
    value: Substance,
    catalogue: &Catalogue,
    field: &'static str,
) -> Result<String, ExportError> {
    match value {
        Substance::Catalogue(id) if catalogue.get(id).is_some() => Ok(id.to_string()),
        Substance::Catalogue(_) => Err(invalid(
            field,
            "Choose a substance from the bundled catalogue.",
        )),
        Substance::Unknown => Ok("unknown".into()),
        Substance::Other => Ok("other".into()),
    }
}

fn detections(sample: &Sample, catalogue: &Catalogue) -> Result<Vec<Detection>, ExportError> {
    if !(1..=10).contains(&sample.results.len()) {
        return Err(invalid(
            "detected substances",
            "Include one to ten results.",
        ));
    }
    sample
        .results
        .iter()
        .map(|row| {
            let substance = substance(row.substance, catalogue, "detected substance")?;
            let percentage = match row.percentage {
                None => "blank".into(),
                Some(range) if range.low < range.high && range.high <= 100 => {
                    format!("{}-{}%", range.low, range.high)
                }
                Some(_) => {
                    return Err(invalid(
                        "percentage",
                        "Enter an increasing whole-number range within 0–100%.",
                    ));
                }
            };
            let other = optional_text(
                row.other.as_deref(),
                "detected substance details",
                255,
                substance == "other",
            )?;
            Ok(Detection {
                substance,
                percentage,
                other,
            })
        })
        .collect()
}

#[must_use]
pub fn flat_text(value: &str) -> String {
    value
        .replace("\r\n", " ")
        .replace(['\r', '\n', '\t', '\u{2028}', '\u{2029}'], " ")
        .trim_matches(' ')
        .to_owned()
}

fn text(value: &str, field: &'static str, max: usize) -> Result<Option<String>, ExportError> {
    let value = flat_text(value);
    if value.len() > max
        || value
            .chars()
            .any(|character| character.is_control() || matches!(character, '<' | '>'))
    {
        return Err(invalid(
            field,
            "Enter plain text within the allowed byte limit.",
        ));
    }
    Ok((!value.chars().all(char::is_whitespace)).then_some(value))
}

fn required_text(value: &str, field: &'static str, max: usize) -> Result<String, ExportError> {
    text(value, field, max)?.ok_or_else(|| invalid(field, "This field is required."))
}

fn optional_text(
    value: Option<&str>,
    field: &'static str,
    max: usize,
    allowed: bool,
) -> Result<Option<String>, ExportError> {
    if allowed {
        text(value.unwrap_or_default(), field, max)
    } else {
        Ok(None)
    }
}

const CODE_WORDS: [&str; 16] = [
    "ASPEN", "BIRCH", "CEDAR", "CLOVER", "FERN", "HAZEL", "LARCH", "MAPLE", "MOSS", "OAK",
    "ORCHID", "PINE", "REED", "SPRUCE", "VIOLET", "WILLOW",
];
const CODE_COUNT: u32 = 160_000;

fn random_code_start() -> Result<u32, ExportError> {
    loop {
        let number = getrandom::u32()?;
        if number < u32::MAX - u32::MAX % CODE_COUNT {
            return Ok(number % CODE_COUNT);
        }
    }
}

fn reserve_code(reserved: &mut HashSet<String>, start: u32) -> Result<String, ExportError> {
    for offset in 0..CODE_COUNT {
        let candidate = (start + offset) % CODE_COUNT;
        let word = CODE_WORDS
            .get((candidate / 10_000) as usize)
            .ok_or_else(|| invalid("code word", "The word list is unavailable."))?;
        let code = format!("{word}{:04}", candidate % 10_000);
        if reserved.insert(code.clone()) {
            return Ok(code);
        }
    }
    Err(invalid("code word", "Enter a code word for this sample."))
}

pub fn filename_stem(title: &str) -> String {
    let base = title
        .split('.')
        .next()
        .unwrap_or_default()
        .to_ascii_uppercase();
    let device = matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ["COM", "LPT"].iter().any(|prefix| {
            base.strip_prefix(prefix).is_some_and(|suffix| {
                suffix.len() == 1 && suffix.bytes().any(|digit| (b'1'..=b'9').contains(&digit))
            })
        });
    if title.len() <= 80
        && !title.ends_with(['.', ' '])
        && !device
        && title
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphanumeric)
        && title
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b" _.-".contains(&byte))
    {
        title.into()
    } else {
        format!("sample-{}", sha256(title.as_bytes()))
    }
}

#[must_use]
pub fn standard_title(title: &str) -> bool {
    let mut parts = title.split('-');
    let (Some(city), Some(site), Some(year), Some(month), Some(day), Some(serial), None) = (
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
    ) else {
        return false;
    };
    !city.is_empty()
        && site.len() == 3
        && year.len() == 4
        && month.len() == 2
        && day.len() == 2
        && serial.len() >= 3
        && [city, site, year, month, day, serial]
            .into_iter()
            .all(|field| field.bytes().all(|byte| byte.is_ascii_digit()))
        && serial.bytes().any(|digit| digit != b'0')
        && format!("{year}-{month}-{day}")
            .parse::<Date>()
            .is_ok_and(|date| date.year() >= 1000)
}

fn ambiguous_serial(a: &str, b: &str) -> bool {
    if a == b {
        return false;
    }
    let (Some((left, x)), Some((right, y))) = (a.rsplit_once('-'), b.rsplit_once('-')) else {
        return false;
    };
    left == right
        && x.trim_start_matches('0') == y.trim_start_matches('0')
        && standard_title(a)
        && standard_title(b)
}

fn same_scope(a: &ExportHistoryEntry, b: &ExportHistoryEntry) -> bool {
    a.submission_number == b.submission_number
        && (standard_title(&a.submission_number)
            || (a.site == b.site && a.analysis_date == b.analysis_date))
}

fn collect_history(
    samples: &[Sample],
    payloads: &[Payload<'_>],
    request: &ExportRequest<'_>,
) -> Result<Vec<ExportHistoryEntry>, ExportError> {
    let mut history = Vec::new();
    for (sample, payload) in samples.iter().zip(payloads) {
        let entry = ExportHistoryEntry {
            id: sample.id,
            submission_number: payload.submission_number.clone(),
            site: sample.site,
            analysis_date: sample.analysis_date,
        };
        if history
            .iter()
            .chain(request.history)
            .any(|other: &ExportHistoryEntry| {
                other.id != entry.id
                    && ambiguous_serial(&entry.submission_number, &other.submission_number)
            })
        {
            return Err(invalid(
                "submission number",
                "A sample uses a different zero padding for this serial. Review both numbers before exporting.",
            ));
        }
        if history
            .iter()
            .any(|other: &ExportHistoryEntry| other.id == entry.id || same_scope(&entry, other))
            || request
                .history
                .iter()
                .any(|other| other.id != entry.id && same_scope(&entry, other))
        {
            return Err(ExportError::DuplicateSubmission(entry.submission_number));
        }
        if request.history.iter().any(|other| other.id == entry.id)
            && !request.confirmed_reexports.contains(&entry.id)
        {
            return Err(ExportError::ReexportConfirmation(entry.submission_number));
        }
        history.push(entry);
    }
    Ok(history)
}

fn package(
    result: &Payload<'_>,
    sample_id: Uuid,
    photo: Option<&crate::Photo>,
    stem: &str,
    exported_at: &str,
    catalogue_version: &str,
    spectrum: Option<(&str, &[u8])>,
) -> Result<Vec<u8>, ExportError> {
    let data = serde_json::to_vec(result)?;
    if data.len() > MAX_DATA {
        return Err(invalid(
            "sample data",
            "The ZIP sample JSON exceeds 64 KiB.",
        ));
    }
    let mut members = BTreeMap::from([("test_data.json", data.as_slice())]);
    let photo_name = photo.map(|image| format!("{stem}.{}", image.extension()));
    let photo_copy = photo.map(crate::Photo::for_import).transpose()?;
    if let (Some(name), Some(bytes)) = (photo_name.as_deref(), photo_copy.as_deref()) {
        members.insert(name, bytes);
    }
    if let Some((name, bytes)) = spectrum {
        members.insert(name, bytes);
    }
    let files = members
        .iter()
        .map(|(name, bytes)| {
            (
                *name,
                Member {
                    bytes: bytes.len(),
                    sha256: sha256(bytes),
                },
            )
        })
        .collect();
    let manifest = serde_json::to_vec(&Manifest {
        format_version: 1,
        sample_id: sample_id.to_string(),
        exported_at,
        catalogue_version,
        files,
    })?;
    if manifest.len() > MAX_MANIFEST {
        return Err(invalid("manifest", "The ZIP manifest exceeds 8 KiB."));
    }
    // Stored members need no compression buffer. Reserve once, including
    // central/local headers, to avoid doubling a multi-megabyte allocation.
    let capacity = manifest.len() + members.values().map(|bytes| bytes.len()).sum::<usize>() + 2048;
    if capacity > MAX_ZIP + 2048 {
        return Err(invalid("ZIP", "The WordPress package exceeds 5 MiB."));
    }
    let mut zip = ZipWriter::new(Cursor::new(Vec::with_capacity(capacity)));
    // Match the Unix regular-file mode with an explicit creator platform on every host.
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Stored)
        .system(System::Unix)
        .unix_permissions(0o600);
    zip.start_file("manifest.json", options)?;
    zip.write_all(&manifest)?;
    for (name, bytes) in members {
        zip.start_file(name, options)?;
        zip.write_all(bytes)?;
    }
    let bytes = zip.finish()?.into_inner();
    if bytes.len() > MAX_ZIP {
        return Err(invalid("ZIP", "The WordPress package exceeds 5 MiB."));
    }
    Ok(bytes.into_boxed_slice().into_vec())
}

#[test]
fn combined_zip_budget_accepts_a_full_queue_before_rejecting_overflow() -> Result<(), ExportError> {
    let mut remaining = MAX_BATCH_ZIPS;
    for _ in 0..20 {
        remaining = remaining_zip_budget(remaining, MAX_ZIP)?;
    }
    assert_eq!(remaining, 0);
    assert!(remaining_zip_budget(remaining, 1).is_err());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serial_ambiguity_preserves_distinct_custom_and_historical_titles() {
        let first = "3-901-2026-11-30-001";
        assert!(ambiguous_serial(first, "3-901-2026-11-30-0001"));
        for title in [
            first,
            "3-901-2026-11-30-01",
            "3-902-2026-11-30-0001",
            "3-901-2026-11-29-0001",
            "3-901-2026-11-30-1000",
        ] {
            assert!(!ambiguous_serial(first, title));
        }
        assert!(!ambiguous_serial("custom-001", "custom-0001"));
    }

    #[test]
    fn generating_codes_skips_entered_and_newly_reserved_codes() -> Result<(), ExportError> {
        let entered = "aspen0000";
        let mut reserved = HashSet::from([entered.to_ascii_uppercase()]);
        assert_eq!(reserve_code(&mut reserved, 0)?, "ASPEN0001");
        assert_eq!(reserve_code(&mut reserved, 0)?, "ASPEN0002");
        assert_eq!(reserve_code(&mut HashSet::new(), 0)?, "ASPEN0000");
        Ok(())
    }
}
