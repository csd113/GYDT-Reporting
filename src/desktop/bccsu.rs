//! A day is committed by the atomic replacement of testresults.csv. The
//! sibling journal binds that exact byte stream to ordered UUIDs, local click
//! timestamps and OPUS hashes. Nothing from the journal goes in the ZIP.
mod recovery;

pub(super) use recovery::LegacyReview;

use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File, OpenOptions},
    io::{self, Write as _},
    path::{Path, PathBuf},
};

use csv::{QuoteStyle, ReaderBuilder, StringRecord, Terminator, WriterBuilder};
use gydt_results_compiler::{DailySample, MAX_OPUS_BYTES};
use jiff::{Timestamp, civil::Date, tz::TimeZone};
use serde::{Deserialize, Serialize};
use tempfile::NamedTempFile;
use uuid::Uuid;
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

use super::{
    archive::read_file,
    model::{Draft, Result, digest, filename_stem, flat_text, parse_visit, valid_date},
    store::History,
};

pub(super) const DATA: &str = "bccsu-export-data";
const CSV: &str = "testresults.csv";
pub(super) const STATE: &str = ".gydt-bccsu";
const INDEX: &str = "index.json";
const PENDING: &str = "pending.json";
const MAX_TABLE: u64 = 64 * 1024 * 1024;

fn header() -> StringRecord {
    let mut record = StringRecord::from(vec![
        "ID",
        "TITLE",
        "VISIT_ID",
        "VISIT_DATE",
        "SITE",
        "CITY",
        "PROVINCE",
        "TECHNICIAN",
        "MAIL_IN",
        "COLLECTED_OFFSITE",
        "COLLECTON_SITE",
        "USAGE",
        "EXPECTED_DRUG",
        "EXPECTED_ID",
        "TEXTURE",
        "COLOUR",
        "EXPECTED_DRUG_PRESENT",
        "ALERT_RECOMMENDED",
        "TECHNICIAN_WITNESS_DISPOSAL",
        "SAVED_FOR_CONFIRMATORY",
        "CONFIRMATORY_LAB",
        "FLAG_FOR_REVIEW",
        "ADVERSE_EVENTS",
        "ADVERSE_EVENTS_LIST",
        "ADVERSE_EVENTS_OTHER",
    ]);
    for number in 1..=10 {
        for name in ["RESULT", "NAME", "PERCENT"] {
            record.push_field(&format!("FTIR_{name}{number}"));
        }
    }
    for name in [
        "FENTANYL_RESULT",
        "BENZO_RESULT",
        "LSD_RESULT",
        "NOTES",
        "SPECTRA_FILE",
    ] {
        record.push_field(name);
    }
    record
}

fn encode(rows: &[StringRecord]) -> Result<Vec<u8>> {
    let mut writer = WriterBuilder::new()
        .quote_style(QuoteStyle::Always)
        .terminator(Terminator::Any(b'\n'))
        .from_writer(Vec::new());
    writer.write_record(&header())?;
    for row in rows {
        writer.write_record(row)?;
    }
    let bytes = writer
        .into_inner()
        .map_err(csv::IntoInnerError::into_error)?;
    if bytes.len() as u64 > MAX_TABLE {
        return Err("Daily CSV exceeds 64 MiB. Review the export folder.".into());
    }
    Ok(bytes)
}

fn parse(bytes: &[u8]) -> Result<Vec<StringRecord>> {
    let mut reader = ReaderBuilder::new().from_reader(bytes);
    if reader.headers()? != &header() {
        return Err("Unexpected testresults.csv header. Restore the original 60 columns.".into());
    }
    let rows = reader.records().collect::<csv::Result<Vec<_>>>()?;
    // The csv reader accepts several dialects and some malformed quoting.
    // Require a byte-exact round trip, including embedded quotes and newlines.
    if rows.is_empty() || encode(&rows)? != bytes {
        return Err("Empty or malformed testresults.csv. Restore the original quoted UTF-8 CSV with LF record endings.".into());
    }
    Ok(rows)
}

#[derive(Clone, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    id: Uuid,
    name: String,
    sha256: String,
    // ISO timestamp with the workstation offset, independent of the reporting zone.
    click: String,
}

impl Entry {
    fn valid_for(&self, day: Date, zone: &TimeZone) -> bool {
        self.id.get_version() == Some(uuid::Version::Random)
            && self.id.get_variant() == uuid::Variant::RFC4122
            && self.sha256.len() == 64
            && self.sha256.bytes().all(|byte| byte.is_ascii_hexdigit())
            && self
                .click
                .parse::<Timestamp>()
                .is_ok_and(|instant| instant.to_zoned_datetime(zone.clone()).date() == day)
    }
}

#[derive(Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct Index {
    day: String,
    csv_hash: String,
    entries: Vec<Entry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    resume: Option<recovery::Resume>,
}

fn check_rows(day: Date, rows: &[StringRecord], entries: &[Entry]) -> Result<()> {
    if entries.len() != rows.len() {
        return Err(
            "CSV and saved sample identities disagree. Restore the matching day folder.".into(),
        );
    }
    let zone = TimeZone::get("America/Vancouver")?;
    let mut names = BTreeSet::new();
    let mut ids = BTreeSet::new();
    for (i, (row, entry)) in rows.iter().zip(entries).enumerate() {
        let title = row.get(1).ok_or("Missing TITLE.")?;
        let local = entry
            .click
            .get(..19)
            .ok_or("Invalid visit timestamp.")?
            .replace('T', " ");
        if !ids.insert(entry.id) || !names.insert(entry.name.to_ascii_lowercase()) {
            return Err(format!(
                "Duplicate sample or spectrum {}. Resolve the collision.",
                entry.name
            )
            .into());
        }
        if !entry.valid_for(day, &zone)
            || row.len() != 60
            || row.get(0) != Some("")
            || title.is_empty()
            || filename_stem(title) != title
            || title.split('.').next().unwrap_or_default().ends_with(' ')
            || entry.name != format!("{title}.0")
            || row.get(59) != Some(entry.name.as_str())
            || row.get(2).and_then(parse_visit).is_none()
            || row.get(3) != Some(local.as_str())
            || !matches!(row.get(4), Some("GYDT" | "WEST"))
            || !matches!(row.get(8), Some("True" | "False"))
            || [17, 19, 21]
                .iter()
                .any(|&column| !matches!(row.get(column), Some("Yes" | "No")))
            || row.get(20) != Some("")
            || row.get(26).is_none_or(str::is_empty)
            || row
                .iter()
                .skip(27)
                .take(28)
                .step_by(3)
                .any(|p| p.contains('%'))
        {
            return Err(format!("Invalid CSV record {}. Check the title, visit, reporting day ({day}) and exact .0 name.", i + 2).into());
        }
    }
    Ok(())
}

fn ordinary(metadata: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt as _;
        if metadata.file_attributes() & 0x400 != 0 {
            return false;
        }
    }
    !metadata.is_symlink()
}

fn directory(path: &Path, create: bool) -> Result<()> {
    if create {
        let builder = fs::DirBuilder::new();
        #[cfg(unix)]
        let mut builder = builder;
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt as _;
            builder.mode(0o700);
        }
        if let Err(error) = builder.create(path)
            && error.kind() != io::ErrorKind::AlreadyExists
        {
            return Err(error.into());
        }
    }
    let info = path.symlink_metadata().map_err(|e| {
        format!(
            "Cannot open {}. Export BCCSU data for this day first. {e}",
            path.display()
        )
    })?;
    if !info.is_dir() || !ordinary(&info) {
        return Err(format!(
            "{} must be a regular directory without links.",
            path.display()
        )
        .into());
    }
    Ok(())
}

fn exists(path: &Path) -> Result<bool> {
    match path.symlink_metadata() {
        Ok(info) if ordinary(&info) && info.is_file() => Ok(true),
        Ok(_) => Err(format!("{} must be a regular file without links.", path.display()).into()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
    }
}

fn staged_file(path: &Path, limit: u64) -> Result<Vec<u8>> {
    if !exists(path)? {
        return Err(format!("Missing {}. Restore the staged file.", path.display()).into());
    }
    read_file(path, limit, "BCCSU staging")
        .map_err(|e| format!("Cannot read {}. {e}", path.display()).into())
}

fn temporary(dir: &Path, bytes: &[u8]) -> Result<NamedTempFile> {
    let mut file = NamedTempFile::new_in(dir)?;
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    Ok(file)
}

fn sync(dir: &Path) -> io::Result<()> {
    #[cfg(unix)]
    File::open(dir)?.sync_all()?;
    #[cfg(not(unix))]
    if !dir.symlink_metadata()?.is_dir() {
        return Err(io::Error::other("The BCCSU staging directory changed."));
    }
    Ok(())
}

/// An accepted daily destination, independent of analysis date or ZIP history.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(super) struct Reference {
    pub(super) folder: PathBuf,
    day: String,
}

impl Reference {
    fn new(folder: &Path, day: Date) -> Result<Self> {
        Ok(Self {
            folder: folder.canonicalize()?,
            day: day.to_string(),
        })
    }

    fn date(&self) -> Result<Date> {
        valid_date(&self.day).ok_or_else(|| "Invalid saved BCCSU reporting day.".into())
    }
}

fn read_index(path: &Path) -> Result<Option<Index>> {
    if !exists(path)? {
        return Ok(None);
    }
    let index: Index = serde_json::from_slice(&staged_file(path, MAX_TABLE)?).map_err(|e| {
        format!(
            "Invalid {}. Restore the matching .gydt-bccsu folder. {e}",
            path.display()
        )
    })?;
    if valid_date(&index.day).is_none() || index.entries.is_empty() {
        return Err("Invalid or empty BCCSU day. Restore the matching day folder.".into());
    }
    Ok(Some(index))
}

#[derive(Default)]
pub(super) struct Ledger {
    index: Index,
    rows: Vec<StringRecord>,
}

impl Ledger {
    fn read(data: &Path, state: &Path) -> Result<Self> {
        let csv = data.join(CSV);
        let index = read_index(&state.join(INDEX))?;
        if index.as_ref().is_some_and(|index| index.resume.is_some()) {
            return Err(
                "The committed index contains an unfinished BCCSU write. Review the folder.".into(),
            );
        }
        if !exists(&csv)? {
            if index.is_some() {
                return Err(
                    "Missing testresults.csv. Restore the last good CSV before exporting.".into(),
                );
            }
            return Ok(Self::default());
        }
        let bytes = staged_file(&csv, MAX_TABLE)?;
        let index = index.filter(|i| i.csv_hash == digest(&bytes))
            .ok_or("CSV differs from the saved day or lacks its identity index. Restore the matching CSV and .gydt-bccsu folder.")?;
        let rows = parse(&bytes)?;
        check_rows(index.day.parse()?, &rows, &index.entries)?;
        Ok(Self { index, rows })
    }

    pub(super) fn titles(&self) -> impl Iterator<Item = &str> {
        self.rows.iter().filter_map(|row| row.get(1))
    }

    fn lookup(&self, id: Uuid) -> Option<(&Entry, &StringRecord)> {
        self.index
            .entries
            .iter()
            .zip(&self.rows)
            .find(|(entry, _)| entry.id == id)
    }

    pub(super) fn restore(&self, folder: &Path, draft: &mut Draft) -> Result<Option<Reference>> {
        let Some((_, row)) = self.lookup(draft.id) else {
            return Ok(None);
        };
        let reference = Reference::new(folder, self.index.day.parse()?)?;
        let daily = daily_intake(row);
        draft.daily_intake = Some(daily);
        let [mail, alert, saved, flag] = daily;
        let confirmed = draft.archive_intake.unwrap_or_default();
        if confirmed.sample_collection.is_none() {
            draft.intake.mail_in = mail;
        }
        if confirmed.alert.is_none() {
            draft.intake.alert_recommended = alert;
        }
        if confirmed.confirmatory.is_none() {
            draft.unknown_lab = saved;
        }
        if confirmed.flag.is_none() {
            draft.intake.flag_for_review = flag;
        }
        if let Some(notes) = row.get(58)
            && flat_text(notes) == draft.notes
        {
            notes.clone_into(&mut draft.notes);
        }
        if let Some(baseline) = &draft.archive_answers {
            let restored: StringRecord = baseline
                .iter()
                .enumerate()
                .map(|(column, field)| match column {
                    // Compare edits to the displayed form, never a conflicting destination.
                    8 if confirmed.sample_collection.is_none() => row.get(column).unwrap_or(field),
                    17 if confirmed.alert.is_none() => row.get(column).unwrap_or(field),
                    19 if draft.unknown_lab => "Yes",
                    21 if confirmed.flag.is_none() => row.get(column).unwrap_or(field),
                    58 => &draft.notes,
                    _ => field,
                })
                .collect();
            draft.archive_answers = Some(restored.into());
        }
        Ok(Some(reference))
    }

    pub(super) fn check_titles(&self, drafts: &[Draft]) -> Result<()> {
        for draft in drafts {
            let title = flat_text(&draft.title);
            for (entry, other) in self.index.entries.iter().zip(self.titles()) {
                if entry.id != draft.id && same_number(&title, other) {
                    return Err(format!("{title} belongs to a different BCCSU submission. Check the sample number and OPUS source before exporting.").into());
                }
            }
        }
        Ok(())
    }

    pub(super) fn destination(
        &self,
        folder: &Path,
        today: Date,
        drafts: &[Draft],
        history: &[History],
    ) -> Result<Reference> {
        let day = valid_date(&self.index.day).unwrap_or(today);
        let proposed = Reference::new(folder, day)?;
        for draft in drafts {
            let existing = self.lookup(draft.id).is_some();
            if let Some(prior) = history
                .iter()
                .filter(|record| record.id == draft.id)
                .find_map(|record| record.daily.as_ref())
                && (prior != &proposed || !existing)
            {
                return Err(format!(
                    "{} was already reported to BCCSU on {} in {}. The selection for {day} in {} would create a separate copy or is missing the original row. Reconnect and select the original day folder, or reconcile the files with staff before exporting.",
                    draft.title, prior.day, prior.folder.display(), proposed.folder.display()
                ).into());
            }
            if day != today && !existing {
                return Err(format!("{} is a new report for {today}. Choose today's folder instead of the BCCSU day {day}.", draft.title).into());
            }
        }
        Ok(proposed)
    }
}

fn same_number(title: &str, other: &str) -> bool {
    if title.eq_ignore_ascii_case(other) {
        return true;
    }
    if let (Some((a, x)), Some((b, y))) = (title.rsplit_once('-'), other.rsplit_once('-')) {
        return a == b
            && x.trim_start_matches('0') == y.trim_start_matches('0')
            && gydt_results_compiler::standard_title(title)
            && gydt_results_compiler::standard_title(other);
    }
    false
}

pub(super) fn inspect_for_write(folder: &Path) -> Result<Ledger> {
    let state = folder.join(STATE);
    if state.try_exists()? {
        directory(&state, false)?;
        if let Some(pending) = read_index(&state.join(PENDING))? {
            let current = Staging::open(folder, pending.day.parse()?, false)?;
            return Ok(Ledger {
                index: current.index,
                rows: current.rows,
            });
        }
    }
    inspect(folder)
}

/// A read-only scan, also used before snapshotting OPUS for a WordPress-only
/// export. Never create a journal, take a creating lock or promote pending data.
pub(super) fn inspect(folder: &Path) -> Result<Ledger> {
    directory(folder, false)?;
    let state = folder.join(STATE);
    let data = folder.join(DATA);
    let has_state = match state.symlink_metadata() {
        Ok(_) => {
            directory(&state, false)?;
            true
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => false,
        Err(e) => return Err(e.into()),
    };
    if has_state && exists(&state.join(PENDING))? {
        return Err("An interrupted BCCSU day needs recovery. Use Package BCCSU Data with the original folder and day.".into());
    }
    match data.symlink_metadata() {
        Ok(info) if info.is_file() && ordinary(&info) && !has_state => return Ok(Ledger::default()),
        Ok(_) => directory(&data, false)?,
        Err(e) if e.kind() == io::ErrorKind::NotFound && !has_state => return Ok(Ledger::default()),
        Err(e) if e.kind() == io::ErrorKind::NotFound && !exists(&state.join(INDEX))? => {
            return Ok(Ledger::default());
        }
        Err(e) => return Err(e.into()),
    }
    let ledger = Ledger::read(&data, &state)?;
    if ledger.rows.is_empty() && !filenames(&data)?.is_empty() {
        return Err(
            "Untracked BCCSU files. Restore the matching CSV and identity index before exporting."
                .into(),
        );
    }
    Ok(ledger)
}

fn filenames(folder: &Path) -> Result<BTreeSet<String>> {
    directory(folder, false)?;
    let mut files = BTreeSet::new();
    for item in fs::read_dir(folder)? {
        let item = item?;
        let name = item
            .file_name()
            .into_string()
            .map_err(|_| "Unexpected non-UTF8 filename in BCCSU data.")?;
        if !exists(&item.path())? || !files.insert(name) {
            return Err(
                "Duplicate or changing file in BCCSU data. Review the staging folder.".into(),
            );
        }
    }
    Ok(files)
}

pub(super) struct Staging {
    data: PathBuf,
    state: PathBuf,
    day: Date,
    _lock: File,
    rows: Vec<StringRecord>,
    index: Index,
}

impl Staging {
    fn open(folder: &Path, day: Date, create: bool) -> Result<Self> {
        let mut guard = Self::acquire(folder, day, create)?;
        guard.load()?;
        Ok(guard)
    }

    fn acquire(folder: &Path, day: Date, create: bool) -> Result<Self> {
        directory(folder, false)?;
        let state = folder.join(STATE);
        let data = folder.join(DATA);
        directory(&state, create)?;
        let lock = state.join("writer.lock");
        exists(&lock)?;
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(lock)?;
        lock.try_lock()
            .map_err(|e| format!("Cannot lock this day. Close other exports and retry. {e}"))?;
        directory(&data, create)?;
        Ok(Self {
            data,
            state,
            day,
            _lock: lock,
            rows: Vec::new(),
            index: Index {
                day: day.to_string(),
                ..Index::default()
            },
        })
    }

    fn check_csv(&self) -> Result<()> {
        let path = self.data.join(CSV);
        let unchanged = if exists(&path)? {
            digest(&staged_file(&path, MAX_TABLE)?) == self.index.csv_hash
        } else {
            self.index.csv_hash.is_empty()
        };
        if !unchanged {
            return Err(
                "testresults.csv changed during export. Review the folder and retry.".into(),
            );
        }
        Ok(())
    }

    fn files(&self) -> Result<BTreeSet<String>> {
        filenames(&self.data)
    }

    fn spectrum(&self, entry: &Entry) -> Result<Vec<u8>> {
        let bytes = staged_file(&self.data.join(&entry.name), MAX_OPUS_BYTES)?;
        if digest(&bytes) != entry.sha256 {
            return Err(format!(
                "{} conflicts with the saved spectrum. Restore the original bytes.",
                entry.name
            )
            .into());
        }
        Ok(bytes)
    }

    fn check_files(&self, entries: &[Entry], csv: bool) -> Result<()> {
        let mut files = self.files()?;
        if csv && !files.remove(CSV) {
            return Err("Missing exact testresults.csv filename. Check capitalization.".into());
        }
        for entry in entries {
            if !files.remove(&entry.name) {
                return Err(format!(
                    "Missing {}. Check case and restore the exact staged .0 file.",
                    entry.name
                )
                .into());
            }
        }
        if let Some(name) = files.first() {
            return Err(format!(
                "Extra file {name} in BCCSU data. Review it or retry the interrupted export."
            )
            .into());
        }
        Ok(())
    }
}

fn require_day(day: Date) -> Result<()> {
    if super::analysis_day()? != day {
        return Err(
            "The Vancouver reporting day changed. Choose today's folder and start again.".into(),
        );
    }
    Ok(())
}

/// The immutable row and spectrum evidence shown for each replacement.
pub(super) struct Batch {
    pub(super) reference: Reference,
    target: same_file::Handle,
    prior: BTreeMap<Uuid, (Entry, StringRecord)>,
    samples: Vec<DailySample>,
}

impl Batch {
    pub(super) fn prepare(
        reference: Reference,
        mut samples: Vec<DailySample>,
        ledger: &Ledger,
        drafts: &mut [Draft],
        history: &[History],
        review: &mut Vec<String>,
    ) -> Result<Self> {
        let target = same_file::Handle::from_path(&reference.folder)?;
        let mut prior = BTreeMap::new();
        let destination = format!("{} in {}", reference.day, reference.folder.display());
        for (sample, draft) in samples.iter_mut().zip(drafts) {
            let title = &draft.title;
            if draft.unknown_lab {
                sample.row = sample
                    .row
                    .iter()
                    .enumerate()
                    .map(|(column, value)| if column == 19 { "Yes" } else { value })
                    .collect();
            }
            let baseline = draft
                .archive_answers
                .as_mut()
                .map(|original| std::mem::replace(original, sample.row.clone().into()));
            if let Some((entry, old)) = ledger.lookup(sample.id) {
                check_spectrum(entry, sample)?;
                let row = correction(&sample.row, old, baseline.as_deref());
                let changes = differences(old, &row);
                review.push(format!(
                    "{title} · BCCSU {destination}\nOriginal visit {}. {changes}",
                    old.get(3).unwrap_or_default()
                ));
                prior.insert(sample.id, (entry.clone(), old.clone()));
                sample.row = row;
            } else if draft.exported || history.iter().any(|record| record.id == sample.id) {
                let row = &sample.row;
                review.push(format!(
                    "{title} · First BCCSU report here, {destination}. Confirm there is no earlier report elsewhere. Review Mail-in {}, Alert recommended {}, Saved for confirmatory {}, Flag for review {}.",
                    row.get(8).unwrap_or_default(), row.get(17).unwrap_or_default(),
                    row.get(19).unwrap_or_default(), row.get(21).unwrap_or_default()
                ));
            }
            draft.daily_intake = Some(daily_intake(&sample.row));
        }
        Ok(Self {
            reference,
            target,
            prior,
            samples,
        })
    }

    fn check_folder(&self, folder: &Path) -> Result<()> {
        if same_file::Handle::from_path(folder)? != self.target {
            return Err("The reviewed BCCSU folder changed. Start Export again.".into());
        }
        Ok(())
    }
}

fn daily_intake(row: &StringRecord) -> [bool; 4] {
    [
        row.get(8) == Some("True"),
        row.get(17) == Some("Yes"),
        row.get(19) == Some("Yes"),
        row.get(21) == Some("Yes"),
    ]
}

fn correction(
    row: &StringRecord,
    old: &StringRecord,
    baseline: Option<&StringRecord>,
) -> StringRecord {
    row.iter()
        .enumerate()
        .map(|(column, value)| {
            // Never mistake an older ZIP, flattened notes, or an absent intake
            // answer for an instruction to replace a newer daily value.
            if column == 3 || baseline.is_some_and(|original| original.get(column) == Some(value)) {
                old.get(column).unwrap_or(value)
            } else {
                value
            }
        })
        .collect()
}

fn differences(old: &StringRecord, next: &StringRecord) -> String {
    let columns = header();
    let changes = columns
        .iter()
        .zip(old.iter().zip(next))
        .filter(|(_, (before, after))| before != after)
        .map(|(column, (before, after))| format!("{column}  {before} → {after}"))
        .collect::<Vec<_>>();
    if changes.is_empty() {
        "No changes to the daily row.".into()
    } else {
        changes.join("\n")
    }
}

fn same_result(row: &StringRecord, other: &StringRecord) -> bool {
    row.iter()
        .enumerate()
        .all(|(column, value)| column == 3 || Some(value) == other.get(column))
}

fn check_spectrum(entry: &Entry, sample: &DailySample) -> Result<()> {
    let (name, bytes) = sample.spectrum();
    if entry.name != name || entry.sha256 != digest(bytes) {
        return Err(format!("This sample already owns {}. Restore the original title and spectrum or select the correct OPUS source before correcting {name}.", entry.name).into());
    }
    Ok(())
}

impl Staging {
    fn check_batch(&self, batch: &Batch) -> Result<()> {
        for sample in &batch.samples {
            let (name, _) = sample.spectrum();
            let prior = batch.prior.get(&sample.id);
            if let Some((entry, row)) = self
                .index
                .entries
                .iter()
                .zip(&self.rows)
                .find(|(entry, _)| entry.id == sample.id)
            {
                check_spectrum(entry, sample)?;
                if same_result(row, &sample.row)
                    || prior.is_some_and(|(saved, old)| saved == entry && old == row)
                {
                    continue;
                }
            } else if prior.is_none() {
                let title = sample.row.get(1).ok_or("Missing TITLE.")?;
                if self
                    .rows
                    .iter()
                    .filter_map(|row| row.get(1))
                    .any(|other| same_number(title, other))
                {
                    return Err(format!("{name} belongs to a different submission. Check the sample number and OPUS source.").into());
                }
                continue;
            }
            return Err(format!(
                "{name} changed after review. Start Export again to review the current BCCSU row."
            )
            .into());
        }
        Ok(())
    }
}

/// Only selected rows are compared on retry. A later unrelated append
/// changes the day hash but leaves these UUIDs, visits and spectra intact.
#[derive(Eq, PartialEq)]
pub(super) struct Receipt {
    pub(super) paths: Vec<PathBuf>,
    rows: Vec<(Entry, StringRecord)>,
}

impl Batch {
    #[cfg(test)]
    pub(super) fn stage_only(&self, day: Date, click: &str) -> Result<PathBuf> {
        let mut guard = self.lock(&self.reference.folder, day, None)?;
        let next = guard.stage(self, click, day)?.ok_or("No pending changes")?;
        Ok(next
            .resume
            .ok_or("Missing recovery data")?
            .folder(&guard.state))
    }

    pub(super) fn lock(
        &self,
        folder: &Path,
        started: Date,
        saved: Option<&Receipt>,
    ) -> Result<Staging> {
        require_day(started)?;
        self.check_folder(folder)?;
        let current = Staging::open(folder, self.reference.date()?, saved.is_none())?;
        current.check_files(&current.index.entries, !current.rows.is_empty())?;
        for entry in &current.index.entries {
            current.spectrum(entry)?;
        }
        if let Some(saved) = saved {
            current.verify(saved)?;
        } else {
            current.check_batch(self)?;
        }
        Ok(current)
    }

    /// A regular file occupying the staging directory cannot contain a
    /// previous day. The independent `WordPress` write can still succeed.
    pub(super) fn blocked_new_day(&self, folder: &Path) -> bool {
        self.prior.is_empty()
            && folder
                .join(DATA)
                .symlink_metadata()
                .is_ok_and(|m| m.is_file() && ordinary(&m))
            && matches!(folder.join(STATE).symlink_metadata(), Err(e) if e.kind() == io::ErrorKind::NotFound)
    }
}

impl Staging {
    pub(super) fn verify(&self, saved: &Receipt) -> Result<()> {
        self.check_csv()?;
        for (entry, row) in &saved.rows {
            if !self
                .index
                .entries
                .iter()
                .zip(&self.rows)
                .any(|(current, cells)| current == entry && cells == row)
            {
                return Err(format!("The previously saved BCCSU result for {} changed or is missing. Review the day before retrying.", entry.name).into());
            }
            self.spectrum(entry)?;
        }
        Ok(())
    }

    pub(super) fn publish(mut self, started: Date, click: &str, batch: &Batch) -> Result<Receipt> {
        require_day(started)?;
        self.check_batch(batch)?;
        let next = self.stage(batch, click, started)?;
        let index = next.as_ref().unwrap_or(&self.index);
        let mut paths = vec![self.data.join(CSV)];
        let mut rows = Vec::with_capacity(batch.samples.len());
        for sample in &batch.samples {
            let (entry, row) = index
                .entries
                .iter()
                .zip(&self.rows)
                .find(|(entry, _)| entry.id == sample.id)
                .ok_or("Missing accepted BCCSU sample.")?;
            paths.push(self.data.join(&entry.name));
            rows.push((entry.clone(), row.clone()));
        }
        if let Some(index) = next {
            self.finish(index, Some(started))?;
        }
        Ok(Receipt { paths, rows })
    }
}

pub(super) fn package(folder: &Path, day: Date) -> Result<PathBuf> {
    let current = Staging::open(folder, day, false)?;
    if current.rows.is_empty() {
        return Err("No staged results. Export a sample with BCCSU enabled first.".into());
    }
    current.check_files(&current.index.entries, true)?;
    let mut output = NamedTempFile::new_in(folder)?;
    let mut zip = ZipWriter::new(output.as_file_mut());
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Stored)
        .unix_permissions(0o600);
    zip.start_file(CSV, options)?;
    zip.write_all(&encode(&current.rows)?)?;
    for entry in &current.index.entries {
        let bytes = current.spectrum(entry)?;
        zip.start_file(entry.name.as_str(), options)?;
        zip.write_all(&bytes)?;
    }
    zip.finish()?.sync_all()?;
    current.check_files(&current.index.entries, true)?;
    current.check_csv()?;
    // Never replace a prior package or a sample ZIP, even with a custom title.
    for number in 1..=9999 {
        let suffix = if number == 1 {
            String::new()
        } else {
            format!("-{number}")
        };
        let path = folder.join(format!("BCCSU-{day}{suffix}.zip"));
        if !exists(&path)? {
            output.persist_noclobber(&path)?;
            sync(folder)?;
            return Ok(path);
        }
    }
    Err("Choose a folder with an available BCCSU ZIP filename.".into())
}
