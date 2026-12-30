use std::{
    fmt::Write as _,
    io,
    path::{Path, PathBuf},
    sync::{Arc, mpsc},
    thread,
};

use eframe::egui;
use gydt_results_compiler::{
    ConflictSnapshot, Contact, ExportRequest, OpusSource, PreparedExport, Profile, Reporting,
    ReportingBatch, Spectrum, WriteError, WriteSuccess,
};
use jiff::{Timestamp, civil::Date, tz::TimeZone};

use super::{
    archive, bccsu,
    model::{Channel, Draft, Result, SpectrumChoice, digest, filename_stem},
    store::History,
};

#[derive(Clone, Copy, Default, Eq, PartialEq)]
pub(super) enum Mode {
    Combined,
    #[default]
    WordPress,
    Bccsu,
}

impl Mode {
    pub(super) const fn label(self) -> &'static str {
        match self {
            Self::Combined => "WordPress + BCCSU",
            Self::WordPress => "WordPress only",
            Self::Bccsu => "BCCSU only",
        }
    }
}

#[derive(Clone)]
pub(super) struct Click {
    pub(super) day: Date,
    instant: Timestamp,
    zone: TimeZone,
}

impl Click {
    fn reports(&self, drafts: &[Draft]) -> Vec<Reporting> {
        drafts
            .iter()
            .map(|draft| {
                let mut report = Reporting::new(draft.intake, self.instant, self.zone.clone());
                report.results = draft.results_intake();
                report
            })
            .collect()
    }

    pub(super) fn now() -> Result<Self> {
        let instant = Timestamp::now();
        Ok(Self {
            day: instant
                .to_zoned_datetime(TimeZone::get("America/Vancouver")?)
                .date(),
            instant,
            zone: TimeZone::try_system()?,
        })
    }

    pub(super) fn local(&self) -> String {
        self.instant
            .to_zoned_datetime(self.zone.clone())
            .strftime("%Y-%m-%dT%H:%M:%S%:z")
            .to_string()
    }
}

#[derive(Clone)]
pub(super) struct Selection {
    // Open-tab identities, independent of position and archive sample UUID.
    pub(super) tabs: Vec<u64>,
    pub(super) mode: Mode,
    pub(super) skip_draft: bool,
}

pub(super) struct Job {
    pub(super) selection: Selection,
    pub(super) revisions: Vec<u64>,
}

impl Job {
    pub(super) fn targets(&self) -> impl Iterator<Item = (u64, u64)> + '_ {
        self.selection
            .tabs
            .iter()
            .copied()
            .zip(self.revisions.iter().copied())
    }
}

pub(super) struct Destination {
    pub(super) click: Click,
    pub(super) folder: PathBuf,
    pub(super) app_data: Option<PathBuf>,
    pub(super) use_webp: bool,
    pub(super) opus_folder: Option<PathBuf>,
}

pub(super) struct Plan {
    pub(super) click: Click,
    pub(super) wordpress: bool,
    pub(super) preparation_error: Option<String>,
    pub(super) daily: Option<bccsu::Batch>,
    pub(super) review: Vec<String>,
    pub(super) daily_result: Option<Result<bccsu::Receipt>>,
    pub(super) completed: Receipts,
    pub(super) verification_error: Option<String>,
    pub(super) approved: ConflictSnapshot,
    output: PreparedExport,
    retained: Vec<(PathBuf, String)>,
    app_data: Option<PathBuf>,
    drafts: Vec<Draft>,
    pub(super) attachments: Vec<String>,
    pub(super) review_spectra: bool,
}

#[derive(Default)]
pub(super) struct Receipts {
    pub(super) wordpress: Option<Vec<PathBuf>>,
    pub(super) daily: Option<bccsu::Receipt>,
    pub(super) warning: Option<String>,
}

impl Receipts {
    pub(super) const fn any(&self) -> bool {
        self.wordpress.is_some() || self.daily.is_some()
    }

    pub(super) fn files(&self) -> Vec<PathBuf> {
        self.wordpress
            .iter()
            .flatten()
            .chain(self.daily.iter().flat_map(|daily| &daily.paths))
            .cloned()
            .collect()
    }

    pub(super) fn describe(&self, message: &mut String) {
        for file in self.files() {
            let _ = write!(message, "\n{}", file.display());
        }
        if let Some(warning) = &self.warning {
            let _ = write!(message, "\n{warning}");
        }
    }
}

pub(super) struct Prepared {
    pub(super) plan: Box<Plan>,
}

pub(super) enum Event {
    Packaged(Result<PathBuf>),
    Isolated(Result<PathBuf>),
    Prepared(Job, Vec<Draft>, Result<Prepared>),
    Written(
        Job,
        Box<Plan>,
        std::result::Result<WriteSuccess, WriteError>,
    ),
    RetryBlocked(Job, Box<Plan>, String),
    Blocked(String),
}

#[derive(Default)]
pub(super) struct Worker {
    rx: Option<mpsc::Receiver<Event>>,
}

impl Worker {
    #[cfg(test)]
    pub(super) fn pending() -> (Self, mpsc::Sender<Event>) {
        let (tx, rx) = mpsc::channel();
        (Self { rx: Some(rx) }, tx)
    }

    pub(super) const fn busy(&self) -> bool {
        self.rx.is_some()
    }

    pub(super) fn poll(&mut self) -> Option<Event> {
        match self.rx.as_ref()?.try_recv() {
            Ok(event) => {
                self.rx = None;
                Some(event)
            }
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => {
                self.rx = None;
                Some(Event::Blocked(
                    "The export stopped unexpectedly. Review the destination before retrying."
                        .into(),
                ))
            }
        }
    }

    fn run(
        &mut self,
        ctx: &egui::Context,
        job: impl FnOnce() -> Event + Send + 'static,
    ) -> Result<()> {
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        thread::Builder::new()
            .name("gydt-export".into())
            .spawn(move || {
                let _ = tx.send(job());
                ctx.request_repaint();
            })?;
        self.rx = Some(rx);
        Ok(())
    }

    pub(super) fn prepare(
        &mut self,
        ctx: &egui::Context,
        job: Job,
        mut drafts: Vec<Draft>,
        destination: Destination,
        history: Vec<History>,
        profile: Arc<Profile>,
    ) -> Result<()> {
        self.run(ctx, move || {
            let result = prepare_at(
                &job.selection,
                &mut drafts,
                &destination,
                &history,
                &profile,
            );
            Event::Prepared(job, drafts, result)
        })
    }

    pub(super) fn package(
        &mut self,
        ctx: &egui::Context,
        folder: PathBuf,
        day: Date,
    ) -> Result<()> {
        self.run(ctx, move || {
            Event::Packaged(super::bccsu::package(&folder, day))
        })
    }

    pub(super) fn isolate(
        &mut self,
        ctx: &egui::Context,
        review: bccsu::LegacyReview,
    ) -> Result<()> {
        self.run(ctx, move || Event::Isolated(review.isolate()))
    }

    pub(super) fn write(
        &mut self,
        ctx: &egui::Context,
        job: Job,
        plan: Box<Plan>,
        profile: Arc<Profile>,
        reporting_day: Date,
    ) -> Result<()> {
        self.run(ctx, move || plan.execute(job, &profile, reporting_day))
    }
}

impl Plan {
    fn execute(mut self: Box<Self>, job: Job, profile: &Profile, today: Date) -> Event {
        match self.publish(profile, today) {
            Ok(written) => Event::Written(job, self, written),
            Err(error) if self.completed.any() => Event::RetryBlocked(job, self, error.to_string()),
            Err(error) => Event::Blocked(error.to_string()),
        }
    }

    fn publish(
        &mut self,
        profile: &Profile,
        today: Date,
    ) -> Result<std::result::Result<WriteSuccess, WriteError>> {
        if !self.approved.directory_unchanged() || self.click.day != today {
            return Err("The export day or folder changed. Start Export again.".into());
        }
        if !self.review.is_empty() {
            return Err("Review the selected results before exporting.".into());
        }
        self.verification_error = None;
        check_existing(self, profile)?;
        // Hold the writer lock across both destinations. Only an independent
        // staging failure can allow a partial write, never a known conflict.
        let guard = if let Some(batch) = &self.daily {
            if self.completed.daily.is_none() && batch.blocked_new_day(self.folder()) {
                self.daily_result = Some(Err(
                    "A file blocks bccsu-export-data. Move it aside and retry.".into(),
                ));
                None
            } else {
                Some(batch.lock(self.folder(), today, self.completed.daily.as_ref())?)
            }
        } else {
            None
        };
        if self.completed.wordpress.is_some() {
            self.verify_wordpress()?;
        }
        let written = self.write_checked(|| {
            if super::analysis_day().map_err(io::Error::other)? != today {
                return Err(io::Error::other(
                    "The Vancouver reporting day changed. Choose today's export folder and retry.",
                ));
            }
            Ok(())
        });
        if matches!(written, Err(WriteError::Conflicts(_))) {
            return Ok(written);
        }
        if let (Some(current), Some(batch)) = (guard, &self.daily) {
            if let Some(saved) = &self.completed.daily {
                // Keep the new WordPress receipt even if the previously
                // saved side changed while installing the new files.
                self.verification_error = current.verify(saved).err().map(|e| e.to_string());
            } else {
                self.daily_result = Some(if self.approved.directory_unchanged() {
                    current.publish(today, &self.click.local(), batch)
                } else {
                    Err("The export folder changed. Review the destination.".into())
                });
                if self.completed.wordpress.is_some() {
                    self.verification_error = self.verify_wordpress().err().map(|e| e.to_string());
                }
            }
        }
        Ok(written)
    }

    pub(super) fn retain_wordpress(&mut self, success: WriteSuccess) {
        let folder = self.approved.directory();
        self.output.skip_published(|name, bytes| {
            self.retained.push((folder.join(name), digest(bytes)));
            true
        });
        self.completed.wordpress = Some(success.written);
        self.completed.warning = success.cleanup_warning.map(|warning| warning.to_string());
    }

    fn check_retained(&self) -> io::Result<()> {
        for (path, hash) in &self.retained {
            let bytes =
                archive::read_file(path, 5 * 1024 * 1024, "previous export").map_err(|error| {
                    io::Error::other(format!(
                        "Check previously saved {}. {error}",
                        path.display()
                    ))
                })?;
            if digest(&bytes) != *hash {
                return Err(io::Error::other(format!(
                    "A completed output changed. Review {} and start Export again.",
                    path.display()
                )));
            }
        }
        Ok(())
    }

    fn verify_wordpress(&self) -> Result<()> {
        self.app_data
            .as_deref()
            .map_or_else(
                || self.output.inspect_folder(self.folder()),
                |data| self.output.inspect_with_local_staging(self.folder(), data),
            )
            .map_err(|error| write_error(&error))?;
        self.check_retained()?;
        Ok(())
    }

    pub(super) fn drafts(&self) -> &[Draft] {
        &self.drafts
    }

    pub(super) fn published_drafts(&self, written: &[PathBuf]) -> impl Iterator<Item = &Draft> {
        self.drafts.iter().filter(move |draft| {
            // Each sample's ZIP is installed before its other outputs.
            let name = format!(
                "{}.zip",
                filename_stem(&super::model::flat_text(&draft.title))
            );
            written
                .iter()
                .any(|path| path.file_name().is_some_and(|file| file == name.as_str()))
        })
    }

    pub(super) fn folder(&self) -> &Path {
        self.approved.directory()
    }

    #[cfg(test)]
    pub(super) fn write(&self) -> std::result::Result<WriteSuccess, WriteError> {
        self.write_checked(|| Ok(()))
    }

    pub(super) fn write_checked(
        &self,
        before_publish: impl FnOnce() -> io::Result<()>,
    ) -> std::result::Result<WriteSuccess, WriteError> {
        if !self.wordpress || self.preparation_error.is_some() || self.completed.wordpress.is_some()
        {
            return Ok(WriteSuccess {
                written: Vec::new(),
                cleanup_warning: None,
            });
        }
        if self.approved.filenames().any(is_message) {
            return Err(WriteError::Prepare {
                path: self.folder().to_owned(),
                error: io::Error::other(
                    "A client draft appeared. Start Export again to keep both files.",
                ),
            });
        }
        let check = || {
            before_publish()?;
            if self.daily.is_none() {
                bccsu::inspect(self.folder())
                    .and_then(|ledger| ledger.check_titles(self.drafts()))
                    .map_err(io::Error::other)?;
            }
            self.check_retained()
        };
        let mut success = if let Some(app_data) = &self.app_data {
            self.output.write_with_local_staging_checked(
                self.folder(),
                Some(&self.approved),
                app_data,
                check,
            )
        } else {
            check().map_err(|error| WriteError::Prepare {
                path: self.folder().to_owned(),
                error,
            })?;
            self.output.write(self.folder(), Some(&self.approved))
        }?;
        success
            .written
            .extend(self.retained.iter().map(|(path, _)| path.clone()));
        Ok(success)
    }
}

pub(super) fn batch_recipient<'a>(
    drafts: impl IntoIterator<Item = &'a Draft>,
) -> std::result::Result<Option<(Channel, &'a str)>, &'static str> {
    // Linked contacts are already resolved. A missing recipient on any
    // remaining sample must never opt it into another sample's draft.
    let mut visit = None;
    let mut mixed = false;
    let mut recipients = drafts.into_iter().map(|draft| {
        let key = super::VisitKey::of(draft);
        mixed |= *visit.get_or_insert(key) != key;
        let address = draft.address.trim();
        (draft.channel != Channel::None && !address.is_empty()).then_some((draft.channel, address))
    });
    let recipient = recipients.next().flatten();
    if recipients.any(|other| other != recipient) {
        return Err(
            "A shared draft needs the same contact method and address on every sample. Select Skip client draft or export the samples separately.",
        );
    }
    if mixed && recipient.is_some() {
        return Err(
            "A shared draft needs the same site, analysis date and visit. Skip the draft or export separately.",
        );
    }
    Ok(recipient)
}

#[cfg(test)]
pub(super) fn prepare(
    selection: &Selection,
    drafts: &mut [Draft],
    folder: &Path,
    history: &[History],
    profile: &Profile,
    opus_folder: Option<&Path>,
) -> Result<Prepared> {
    prepare_at(
        selection,
        drafts,
        &Destination {
            click: Click::now()?,
            folder: folder.to_owned(),
            app_data: None,
            opus_folder: opus_folder.map(Path::to_owned),
            use_webp: false,
        },
        history,
        profile,
    )
}

fn export_samples(drafts: &[Draft]) -> Result<Vec<gydt_results_compiler::Sample>> {
    drafts
        .iter()
        .enumerate()
        .map(|(index, draft)| {
            draft.export_fields().map_err(|error| {
                format!("Sample {} ({}). {error}", index + 1, draft.tab_label()).into()
            })
        })
        .collect()
}

fn selected_spectra<'a>(
    drafts: &'a [Draft],
    destination: &Destination,
) -> Result<(Vec<Spectrum<'a>>, Option<OpusSource>)> {
    let opus_folder = destination.opus_folder.as_deref();
    let spectra = drafts
        .iter()
        .map(|draft| {
            draft
                .spectrum
                .as_ref()
                .map_or(Spectrum::Settings, |original| match original.choice {
                    SpectrumChoice::Keep => Spectrum::Original {
                        name: &original.name,
                        bytes: &original.bytes,
                    },
                    SpectrumChoice::Remove => Spectrum::Omit,
                    SpectrumChoice::Replace => Spectrum::Settings,
                })
        })
        .collect::<Vec<_>>();
    if opus_folder.is_none()
        && drafts.iter().any(|draft| {
            draft
                .spectrum
                .as_ref()
                .is_some_and(|s| s.choice == SpectrumChoice::Replace)
        })
    {
        return Err("Enable OPUS attachment and choose its source folder to replace a spectrum, or keep the original.".into());
    }
    let opus = opus_folder
        .filter(|_| spectra.iter().any(|s| matches!(s, Spectrum::Settings)))
        .map(|source| OpusSource::new(source, &destination.folder))
        .transpose()?;
    Ok((spectra, opus))
}

fn export_photo(
    drafts: &[Draft],
    index: usize,
    use_webp: bool,
) -> std::result::Result<Option<gydt_results_compiler::Photo>, gydt_results_compiler::ExportError> {
    drafts
        .get(index)
        .ok_or(gydt_results_compiler::ExportError::InvalidField {
            field: "selection",
            reason: "The photo selection changed. Review this batch.",
        })?
        .photo
        .as_ref()
        .map(|copy| {
            let photo = copy.prepare()?;
            if use_webp {
                photo.into_webp()
            } else {
                Ok(photo)
            }
        })
        .transpose()
}

fn is_message(name: &str) -> bool {
    Path::new(name)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("eml") || ext.eq_ignore_ascii_case("txt"))
}

fn retain_matching(
    output: &mut PreparedExport,
    folder: &Path,
    combined: bool,
) -> Vec<(PathBuf, String)> {
    let mut retained = Vec::new();
    output.skip_published(|name, bytes| {
        if !combined && !is_message(name) {
            return false;
        }
        let path = folder.join(name);
        let Ok(prior) = archive::read_file(&path, 5 * 1024 * 1024, "existing export") else {
            return false;
        };
        let hash = digest(&prior);
        let same = if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("zip"))
        {
            archive::same_result(prior, bytes).unwrap_or(false)
        } else {
            prior == bytes
        };
        if same {
            retained.push((path, hash));
        }
        same
    });
    retained
}

fn export_contact(drafts: &[Draft], skip_draft: bool) -> Result<Contact<'_>> {
    let recipient = if skip_draft {
        None
    } else {
        batch_recipient(drafts)?
    };
    Ok(
        recipient.map_or(Contact::WordPressOnly, |(channel, address)| {
            channel.contact(address)
        }),
    )
}

struct WordPressFiles {
    output: PreparedExport,
    approved: ConflictSnapshot,
    attachments: Vec<String>,
    review_spectra: bool,
    retained: Vec<(PathBuf, String)>,
    preparation_error: Option<String>,
}

fn prepare_files(
    batch: ReportingBatch<'_>,
    drafts: &[Draft],
    destination: &Destination,
    selection: &Selection,
) -> Result<WordPressFiles> {
    let folder = destination.folder.as_path();
    let prepare = || -> Result<_> {
        let contact = export_contact(drafts, selection.skip_draft)?;
        let mut output = batch.wordpress(contact, &|index| {
            export_photo(drafts, index, destination.use_webp)
        })?;
        let (attachments, review_spectra) = attachment_summary(drafts, &output);
        output.preserve_drafts(|name, bytes| {
            let path = folder.join(name);
            matches!(path.symlink_metadata(), Err(e) if e.kind() == io::ErrorKind::NotFound)
                || archive::read_file(&path, 5 * 1024 * 1024, "client draft")
                    .is_ok_and(|old| old == bytes)
        })?;
        let retained = retain_matching(&mut output, folder, selection.mode == Mode::Combined);
        let inspection = destination.app_data.as_deref().map_or_else(
            || output.inspect_folder(folder),
            |data| output.inspect_with_local_staging(folder, data),
        );
        let approved = match inspection {
            Ok(approved) => approved,
            // A blocked WordPress staging folder can be retried independently.
            Err(_) if selection.mode == Mode::Combined => {
                PreparedExport::empty().inspect_folder(folder)?
            }
            Err(error) => return Err(write_error(&error).into()),
        };
        Ok(WordPressFiles {
            output,
            approved,
            attachments,
            review_spectra,
            retained,
            preparation_error: None,
        })
    };
    let preparation_error = match selection.mode {
        Mode::WordPress => return prepare(),
        Mode::Combined => match prepare() {
            Ok(files) => return Ok(files),
            Err(error) => Some(error.to_string()),
        },
        Mode::Bccsu => None,
    };
    let output = PreparedExport::empty();
    Ok(WordPressFiles {
        approved: output.inspect_folder(folder)?,
        output,
        retained: Vec::new(),
        attachments: Vec::new(),
        review_spectra: false,
        preparation_error,
    })
}

pub(super) fn prepare_at(
    selection: &Selection,
    drafts: &mut [Draft],
    destination: &Destination,
    history: &[History],
    profile: &Profile,
) -> Result<Prepared> {
    let folder = destination.folder.as_path();
    let mut samples = export_samples(drafts)?;
    let ledger = if selection.mode == Mode::WordPress {
        bccsu::inspect(folder)?
    } else {
        bccsu::inspect_for_write(folder)?
    };
    ledger.check_titles(drafts)?;
    let reference = (selection.mode != Mode::WordPress)
        .then(|| ledger.destination(folder, destination.click.day, drafts, history))
        .transpose()?;
    let entries = history
        .iter()
        .map(History::entry)
        .collect::<Result<Vec<_>>>()?;
    // Validate repeats against history while preparing the preview.
    // Publication still requires review of the exact plan below.
    let repeats = drafts
        .iter()
        .filter(|draft| draft.exported || history.iter().any(|record| record.id == draft.id))
        .map(|draft| draft.id)
        .collect::<Vec<_>>();
    let (spectra, opus) = selected_spectra(drafts, destination)?;
    let reports = destination.click.reports(drafts);
    let request = ExportRequest {
        contact: Contact::WordPressOnly,
        exported_at: Timestamp::now(),
        history: &entries,
        confirmed_reexports: &repeats,
    };
    let batch = ReportingBatch::new(
        &mut samples,
        profile,
        request,
        opus.as_ref(),
        &spectra,
        &reports,
    )?;
    let rows = reference
        .as_ref()
        .map(|_| batch.daily_samples())
        .transpose()?;
    let WordPressFiles {
        output,
        approved,
        attachments,
        review_spectra,
        retained,
        preparation_error,
    } = prepare_files(batch, drafts, destination, selection)?;
    for (draft, sample) in drafts.iter_mut().zip(samples) {
        draft.code_word = sample.code_word;
    }
    let mut review = Vec::new();
    let daily = reference
        .zip(rows)
        .map(|(reference, rows)| {
            bccsu::Batch::prepare(reference, rows, &ledger, drafts, history, &mut review)
        })
        .transpose()?;
    let mut plan = Plan {
        review,
        retained,
        click: destination.click.clone(),
        wordpress: selection.mode != Mode::Bccsu,
        preparation_error,
        daily,
        daily_result: None,
        completed: Receipts::default(),
        verification_error: None,
        attachments,
        review_spectra,
        approved,
        output,
        app_data: destination.app_data.clone(),
        drafts: drafts.to_vec(),
    };
    let existing = check_existing(&plan, profile)?;
    if plan.daily.is_none() {
        for draft in drafts.iter() {
            if repeats.contains(&draft.id) || existing.contains(&draft.id) {
                plan.review.push(format!(
                    "{} · Re-export this WordPress result with the same sample ID.",
                    draft.title
                ));
            }
        }
    }
    Ok(Prepared {
        plan: Box::new(plan),
    })
}

fn attachment_summary(drafts: &[Draft], output: &PreparedExport) -> (Vec<String>, bool) {
    let mut review_spectra = false;
    let attachments = drafts
        .iter()
        .map(|draft| {
            let photo = if draft.photo.is_some() {
                "photo included"
            } else {
                "no photo"
            };
            let spectrum = match (&draft.spectrum, output.spectrum_digest(&draft.title)) {
                (Some(_), None) => {
                    review_spectra = true;
                    "REMOVE spectrum from ZIP (existing separate files stay in place)"
                }
                (Some(original), Some(hash)) if hash != digest(&original.bytes) => {
                    review_spectra = true;
                    "REPLACE original spectrum with different OPUS data"
                }
                (Some(_), Some(_)) => "original spectrum bytes retained",
                (None, Some(_)) => "OPUS spectrum included",
                (None, None) => "no spectrum",
            };
            format!("{}  ·  {photo}  ·  {spectrum}", draft.title)
        })
        .collect();

    (attachments, review_spectra)
}

fn check_existing(plan: &Plan, profile: &Profile) -> Result<Vec<uuid::Uuid>> {
    let mut same_sample = Vec::new();
    if !plan.wordpress || plan.completed.wordpress.is_some() {
        return Ok(same_sample);
    }
    for filename in plan.approved.filenames().filter(|name| {
        Path::new(name)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("zip"))
    }) {
        let Ok((existing_id, existing)) = archive::identity(&plan.folder().join(filename)) else {
            continue;
        };
        for draft in &plan.drafts {
            let matches_title = draft.title == existing.submission_number
                && (gydt_results_compiler::standard_title(&draft.title)
                    || (profile.site(draft.site).token() == existing.site
                        && draft.analysis_date == existing.analysis_date));
            if matches_title && existing_id != draft.id {
                return Err(format!("Sample number {} has already been used.", draft.title).into());
            }
            if existing_id == draft.id {
                same_sample.push(draft.id);
            }
        }
    }
    Ok(same_sample)
}

pub(super) fn preview(draft: &Draft) -> Option<(String, Option<String>)> {
    if draft.title.trim().is_empty() {
        return None;
    }
    let stem = filename_stem(&super::model::flat_text(&draft.title));
    let client_draft = draft
        .channel
        .extension(&draft.address)
        .map(|ext| format!("{stem}.{ext}"));
    Some((format!("{stem}.zip"), client_draft))
}

pub(super) fn written_before_error(error: &WriteError) -> &[PathBuf] {
    match error {
        WriteError::Interrupted(failure) => &failure.written,
        WriteError::Cleanup { failure, .. } => written_before_error(failure),
        _ => &[],
    }
}

pub(super) fn write_error(error: &WriteError) -> String {
    match error {
        WriteError::Prepare { path, error } => format!("Can't use {}. {error}", path.display()),
        WriteError::Interrupted(failure) => {
            let mut message = format!("{failure} {}", failure.error);
            if let Some(recovery) = &failure.recovery {
                let _ = write!(
                    message,
                    "\nRetained originals: {}",
                    recovery.join("originals").display()
                );
            }
            if !failure.written.is_empty() {
                message.push_str("\nFiles already written:");
                for path in &failure.written {
                    let _ = write!(message, "\n{}", path.display());
                }
            }
            message
        }
        WriteError::Cleanup { failure, warning } => format!("{}\n{warning}", write_error(failure)),
        WriteError::RecoveryRequired(recovery) => {
            let originals = recovery
                .originals()
                .iter()
                .map(|path| path.display().to_string())
                .collect::<Vec<_>>()
                .join("\n");
            format!("{recovery}\n{originals}")
        }
        _ => error.to_string(),
    }
}
