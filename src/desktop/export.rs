use std::{
    fmt::Write as _,
    io,
    path::{Path, PathBuf},
    sync::{Arc, mpsc},
    thread,
};

use eframe::egui;
use gydt_results_compiler::{
    ConflictSnapshot, Contact, DailySample, ExportRequest, OpusSource, PreparedExport, Profile,
    Reporting, Spectrum, WriteError, WriteSuccess, prepare_daily_samples, prepare_reporting_export,
};
use jiff::{Timestamp, civil::Date, tz::TimeZone};

use super::{
    archive,
    model::{Channel, Draft, Result, SpectrumChoice, digest, filename_stem},
    store::History,
};

#[derive(Clone, Copy, Default, Eq, PartialEq)]
pub(super) enum Mode {
    #[default]
    Combined,
    WordPress,
    Bccsu,
}

impl Mode {
    pub(super) const fn label(self) -> &'static str {
        match self {
            Self::Combined => "WordPress Results ZIP and add to BCCSU CSV",
            Self::WordPress => "WordPress export only",
            Self::Bccsu => "BCCSU export only",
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
            .map(|draft| Reporting::new(draft.intake, self.instant, self.zone.clone()))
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

    fn local(&self) -> String {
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
    pub(super) wordpress_only: bool,
    pub(super) confirmed: bool,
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
    pub(super) mode: Mode,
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
    pub(super) daily: Option<Vec<DailySample>>,
    pub(super) daily_result: Option<Result<Vec<PathBuf>>>,
    pub(super) approved: ConflictSnapshot,
    output: PreparedExport,
    retained: Vec<(PathBuf, String)>,
    app_data: Option<PathBuf>,
    drafts: Vec<Draft>,
    pub(super) attachments: Vec<String>,
    pub(super) review_spectra: bool,
}

pub(super) struct Prepared {
    pub(super) plan: Box<Plan>,
    pub(super) needs_confirmation: Vec<String>,
}

pub(super) enum Event {
    Packaged(Result<PathBuf>),
    Prepared(Job, Vec<Draft>, Result<Prepared>),
    Written(
        Job,
        Box<Plan>,
        std::result::Result<WriteSuccess, WriteError>,
    ),
    Repeat(Job, Box<Plan>, Vec<String>),
    Blocked(String),
}

#[derive(Default)]
pub(super) struct Worker {
    rx: Option<mpsc::Receiver<Event>>,
}

impl Worker {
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

    pub(super) fn write(
        &mut self,
        ctx: &egui::Context,
        job: Job,
        mut plan: Box<Plan>,
        profile: Arc<Profile>,
        reporting_day: Date,
    ) -> Result<()> {
        self.run(ctx, move || {
            if !plan.approved.directory_unchanged() || plan.click.day != reporting_day {
                return Event::Blocked("The export day or folder changed. Start Export again.".into());
            }
            match check_existing(&plan, &profile) {
                Ok(found) if found.is_empty() || job.selection.confirmed => {}
                Ok(titles) => return Event::Repeat(job, plan, titles),
                Err(error) => return Event::Blocked(error.to_string()),
            }
            let written = plan.write_checked(|| {
                if super::analysis_day().map_err(io::Error::other)? != reporting_day {
                    return Err(io::Error::other(
                        "The Vancouver reporting day changed. Choose today's export folder, then try Export again.",
                    ));
                }
                Ok(())
            });
            if !matches!(&written, Err(WriteError::Conflicts(_)))
                && let Some(samples) = &plan.daily
            {
                plan.daily_result = Some(if plan.approved.directory_unchanged() {
                    super::bccsu::publish(
                        plan.folder(), reporting_day, &plan.click.local(), samples, job.selection.confirmed,
                    )
                } else {
                    Err("The export folder changed. Review the destination.".into())
                });
            }
            Event::Written(job, plan, written)
        })
    }
}

impl Plan {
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
        if !self.wordpress || self.preparation_error.is_some() {
            return Ok(WriteSuccess {
                written: Vec::new(),
                cleanup_warning: None,
            });
        }
        let check = || {
            before_publish()?;
            for (path, hash) in &self.retained {
                let bytes = archive::read_file(path, 5 * 1024 * 1024, "previous export")
                    .map_err(io::Error::other)?;
                if digest(&bytes) != *hash {
                    return Err(io::Error::other(
                        "A completed output changed. Review it and start Export again.",
                    ));
                }
            }
            Ok(())
        };
        let mut success = if self.output.filenames().len() == 0 {
            check().map_err(|error| WriteError::Prepare {
                path: self.folder().to_owned(),
                error,
            })?;
            Ok(WriteSuccess {
                written: Vec::new(),
                cleanup_warning: None,
            })
        } else if let Some(app_data) = &self.app_data {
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
    let mut recipient = None;
    for draft in drafts {
        let address = draft.address.trim();
        if draft.channel == Channel::None || address.is_empty() {
            continue;
        }
        let candidate = (draft.channel, address);
        if *recipient.get_or_insert(candidate) != candidate {
            return Err(
                "Selected samples have different contact details. Select Skip client draft or export the samples separately.",
            );
        }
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
            mode: Mode::WordPress,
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

fn retain_matching(output: &mut PreparedExport, folder: &Path) -> Vec<(PathBuf, String)> {
    let mut retained = Vec::new();
    output.skip_published(|name, bytes| {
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

fn frozen_spectra(batch: &[DailySample]) -> Vec<Spectrum<'_>> {
    // Never ask the instrument for a second snapshot in combined mode.
    // Retain the source handle for the existing destination identity guard.
    batch
        .iter()
        .map(|sample| match &sample.spectrum {
            Some((name, bytes)) => Spectrum::Original { name, bytes },
            None => Spectrum::Omit,
        })
        .collect()
}

fn prepare_at(
    selection: &Selection,
    drafts: &mut [Draft],
    destination: &Destination,
    history: &[History],
    profile: &Profile,
) -> Result<Prepared> {
    let folder = destination.folder.as_path();
    let app_data = destination.app_data.as_deref();
    let mut samples = export_samples(drafts)?;
    let history = history
        .iter()
        .map(History::entry)
        .collect::<Result<Vec<_>>>()?;
    let confirmed_reexports: Vec<_> = drafts
        .iter()
        .filter(|_| selection.confirmed)
        .map(|draft| draft.id)
        .collect();
    let (spectra, opus) = selected_spectra(drafts, destination)?;
    let reports = destination.click.reports(drafts);
    let request = ExportRequest {
        contact: Contact::WordPressOnly,
        exported_at: Timestamp::now(),
        history: &history,
        confirmed_reexports: &confirmed_reexports,
    };
    let daily = (destination.mode != Mode::WordPress)
        .then(|| {
            prepare_daily_samples(
                &samples,
                profile,
                request,
                opus.as_ref(),
                &spectra,
                &reports,
            )
        })
        .transpose()?;
    let wordpress = destination.mode != Mode::Bccsu;
    let mut preparation_error = None;
    let prepared = wordpress.then(|| -> Result<_> {
        let contact = export_contact(drafts, selection.wordpress_only)?;
        let frozen = daily.as_deref().map(frozen_spectra);
        let mut output = prepare_reporting_export(
            &mut samples,
            profile,
            ExportRequest { contact, ..request },
            opus.as_ref(),
            frozen.as_deref().unwrap_or(&spectra),
            &|index| export_photo(drafts, index, destination.use_webp),
            &reports,
        )?;
        let summary = attachment_summary(drafts, &output);
        let retained = if daily.is_some() {
            retain_matching(&mut output, folder)
        } else {
            Vec::new()
        };
        let approved = app_data
            .map_or_else(
                || output.inspect_folder(folder),
                |data| output.inspect_with_local_staging(folder, data),
            )
            .map_err(|e| write_error(&e))?;
        Ok((output, approved, summary, retained))
    });
    let (output, approved, (attachments, review_spectra), retained) = match prepared {
        Some(Ok(pair)) => pair,
        Some(Err(error)) if daily.is_none() => return Err(error),
        other => {
            preparation_error = other
                .and_then(std::result::Result::err)
                .map(|e| e.to_string());
            let output = PreparedExport::empty();
            let approved = output.inspect_folder(folder)?;
            (output, approved, (Vec::new(), false), Vec::new())
        }
    };
    for (draft, sample) in drafts.iter_mut().zip(samples) {
        draft.code_word = sample.code_word;
    }
    let plan = Plan {
        retained,
        click: destination.click.clone(),
        wordpress,
        preparation_error,
        daily,
        daily_result: None,
        attachments,
        review_spectra,
        approved,
        output,
        app_data: app_data.map(Path::to_owned),
        drafts: drafts.to_vec(),
    };
    let needs_confirmation = check_existing(&plan, profile)?;
    Ok(Prepared {
        plan: Box::new(plan),
        needs_confirmation,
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

fn check_existing(plan: &Plan, profile: &Profile) -> Result<Vec<String>> {
    let mut same_sample = Vec::new();
    if plan.daily.is_some()
        && let Ok(ids) = super::bccsu::recorded_ids(plan.folder(), plan.click.day)
    {
        same_sample.extend(
            plan.drafts
                .iter()
                .filter(|draft| ids.contains(&draft.id))
                .map(|draft| draft.title.clone()),
        );
    }
    if !plan.wordpress {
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
                && (standard_title(&draft.title)
                    || (profile.site(draft.site.into()).token() == existing.site
                        && draft.analysis_date == existing.analysis_date));
            if matches_title && existing_id != draft.id {
                return Err(format!("Sample number {} has already been used.", draft.title).into());
            }
            if existing_id == draft.id && !same_sample.contains(&draft.title) {
                same_sample.push(draft.title.clone());
            }
        }
    }
    Ok(same_sample)
}

fn standard_title(title: &str) -> bool {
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
    [city, site, year, month, day, serial]
        .into_iter()
        .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()))
        && site.len() == 3
        && year.len() == 4
        && month.len() == 2
        && day.len() == 2
        && serial.len() >= 3
        && serial.bytes().any(|byte| byte != b'0')
        && super::model::valid_date(&format!("{year}-{month}-{day}")).is_some()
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
