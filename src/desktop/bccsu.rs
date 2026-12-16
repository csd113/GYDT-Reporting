//! A day is committed by the atomic replacement of testresults.csv. The
//! sibling journal binds that exact byte stream to ordered UUIDs, local click
//! timestamps and OPUS hashes. Nothing from the journal goes in the ZIP.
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
    model::{Result, digest, filename_stem, parse_visit},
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

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    id: Uuid,
    name: String,
    sha256: String,
    // ISO timestamp with the workstation offset, independent of the reporting zone.
    click: String,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Index {
    day: String,
    csv_hash: String,
    entries: Vec<Entry>,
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
        let instant: Timestamp = entry.click.parse()?;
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
        if row.len() != 60
            || row.get(0) != Some("")
            || title.is_empty()
            || filename_stem(title) != title
            || title.split('.').next().unwrap_or_default().ends_with(' ')
            || entry.name != format!("{title}.0")
            || row.get(59) != Some(entry.name.as_str())
            || row.get(2).and_then(parse_visit).is_none()
            || row.get(3) != Some(local.as_str())
            || instant.to_zoned_datetime(zone.clone()).date() != day
            || !matches!(row.get(4), Some("GYDT" | "WEST"))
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
    let _ = dir;
    Ok(())
}

struct Staging {
    data: PathBuf,
    state: PathBuf,
    day: Date,
    _lock: File,
    rows: Vec<StringRecord>,
    index: Index,
    pending: Option<Index>,
}

impl Staging {
    fn commit(
        &self,
        entries: Vec<Entry>,
        additions: BTreeMap<PathBuf, NamedTempFile>,
        csv: &Path,
        has_csv: bool,
    ) -> Result<()> {
        let day = self.day;
        check_rows(day, &self.rows, &entries)?;
        let bytes = encode(&self.rows)?;
        self.check_csv()?;
        let index = Index {
            day: day.to_string(),
            csv_hash: digest(&bytes),
            entries,
        };
        if index.csv_hash == self.index.csv_hash && self.pending.is_none() {
            return Ok(());
        }
        let staged = temporary(&self.state, &bytes)?;
        let pending = temporary(&self.state, &serde_json::to_vec(&index)?)?;
        require_day(day)?;
        pending.persist(self.state.join(PENDING))?;
        sync(&self.state)?;
        for (target, file) in additions {
            require_day(day)?;
            file.persist_noclobber(target)?;
        }
        sync(&self.data)?;
        self.check_files(&index.entries, has_csv)?;
        for entry in &index.entries {
            self.spectrum(entry)?;
        }
        self.check_csv()?;
        require_day(day)?;
        if has_csv {
            staged.persist(csv)?;
        } else {
            staged.persist_noclobber(csv)?;
        }
        sync(&self.data)?;
        self.promote()?;
        Ok(())
    }

    fn open(folder: &Path, day: Date, create: bool) -> Result<Self> {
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
        let mut result = Self {
            data,
            state,
            day,
            _lock: lock,
            rows: Vec::new(),
            index: Index {
                day: day.to_string(),
                ..Index::default()
            },
            pending: None,
        };
        result.load()?;
        Ok(result)
    }

    fn read_index(&self, name: &str) -> Result<Option<Index>> {
        let path = self.state.join(name);
        if !exists(&path)? {
            return Ok(None);
        }
        let index: Index = serde_json::from_slice(&staged_file(&path, MAX_TABLE)?)
            .map_err(|e| format!("Invalid {name}. Restore the matching .gydt-bccsu folder. {e}"))?;
        if index.day != self.day.to_string() || index.entries.is_empty() {
            return Err(format!(
                "Wrong or empty BCCSU day. Choose the export folder for {}.",
                self.day
            )
            .into());
        }
        Ok(Some(index))
    }

    fn load(&mut self) -> Result<()> {
        self.pending = self.read_index(PENDING)?;
        let csv = self.data.join(CSV);
        if !exists(&csv)? {
            if exists(&self.state.join(INDEX))? {
                return Err(
                    "Missing testresults.csv. Restore the last good CSV before exporting.".into(),
                );
            }
            return Ok(());
        }
        let bytes = staged_file(&csv, MAX_TABLE)?;
        self.rows = parse(&bytes)?;
        let hash = digest(&bytes);
        // Crash after CSV commit but before promoting the journal.
        if self.pending.as_ref().is_some_and(|p| p.csv_hash == hash) {
            self.promote()?;
            self.pending = None;
        }
        self.index = self.read_index(INDEX)?
            .filter(|index| index.csv_hash == hash)
            .ok_or("CSV differs from the saved day or lacks its identity index. Restore the matching CSV and .gydt-bccsu folder.")?;
        check_rows(self.day, &self.rows, &self.index.entries)
    }

    fn promote(&self) -> Result<()> {
        let index = self.state.join(INDEX);
        exists(&index)?;
        fs::rename(self.state.join(PENDING), index)?;
        sync(&self.state)?;
        Ok(())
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
        directory(&self.data, false)?;
        let mut files = BTreeSet::new();
        for item in fs::read_dir(&self.data)? {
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

// Only a prompt hint. Publication authenticates the whole CSV/index pair again
// under the writer lock and never uses this read to authorize a replacement.
pub(super) fn recorded_ids(folder: &Path, day: Date) -> Result<BTreeSet<Uuid>> {
    let state = folder.join(STATE);
    directory(&state, false)?;
    let mut ids = BTreeSet::new();
    for name in [INDEX, PENDING] {
        let path = state.join(name);
        if exists(&path)? {
            let index: Index = serde_json::from_slice(&staged_file(&path, MAX_TABLE)?)?;
            if index.day == day.to_string() {
                ids.extend(index.entries.into_iter().map(|entry| entry.id));
            }
        }
    }
    Ok(ids)
}

pub(super) fn publish(
    folder: &Path,
    day: Date,
    click: &str,
    samples: &[DailySample],
    confirmed: bool,
) -> Result<Vec<PathBuf>> {
    require_day(day)?;
    for sample in samples {
        if sample.spectrum.is_none() {
            return Err(format!(
                "No OPUS snapshot for {}. Enable OPUS and choose its folder, or keep the matching archived spectrum. No CSV rows added.",
                sample.row.last().map_or("this submission", String::as_str)
            ).into());
        }
    }
    let mut current = Staging::open(folder, day, true)?;
    let mut entries = current.index.entries.clone();
    let mut files = current.files()?;
    let has_csv = !current.rows.is_empty();
    if has_csv && !files.remove(CSV) {
        return Err("Restore the exact testresults.csv filename.".into());
    }
    for entry in &entries {
        if !files.remove(&entry.name) {
            return Err(
                format!("Restore the exact staged {} before exporting.", entry.name).into(),
            );
        }
        current.spectrum(entry)?;
    }

    let csv = current.data.join(CSV);
    let mut written = vec![csv.clone()];
    let mut additions = BTreeMap::new();
    for sample in samples {
        let (name, bytes) = sample.spectrum.as_ref().ok_or("Missing spectrum.")?;
        let row = StringRecord::from(sample.row.clone());
        let entry = Entry {
            id: sample.id,
            name: name.clone(),
            sha256: digest(bytes),
            click: click.into(),
        };
        let target = current.data.join(name);
        written.push(target.clone());
        if let Some(i) = entries.iter().position(|other| other.id == sample.id) {
            let previous = entries.get_mut(i).ok_or("Missing sample identity.")?;
            let old = current.rows.get_mut(i).ok_or("Missing CSV record.")?;
            if previous.name != *name || previous.sha256 != entry.sha256 {
                return Err(format!("This sample already owns {}. Restore the same title and spectrum before correcting its result.", previous.name).into());
            }
            // A retry changes only the click time. Preserve the original visit.
            if old
                .iter()
                .enumerate()
                .all(|(n, value)| n == 3 || Some(value) == row.get(n))
            {
                continue;
            }
            if !confirmed {
                return Err(format!(
                    "{name} has a saved result. Confirm the correction with Re-export."
                )
                .into());
            }
            *old = row;
            *previous = entry;
        } else {
            if entries
                .iter()
                .any(|other| other.name.eq_ignore_ascii_case(name))
            {
                return Err(format!(
                    "{name} belongs to a different submission. Check the sample number."
                )
                .into());
            }
            if files.remove(name) {
                // Only reclaim an interrupted install recorded for this same UUID.
                if !current.pending.as_ref().is_some_and(|index| {
                    index.entries.iter().any(|other| {
                        other.id == entry.id && other.name == *name && other.sha256 == entry.sha256
                    })
                }) {
                    return Err(
                        format!("Untracked spectrum {name}. Review it before exporting.").into(),
                    );
                }
                current.spectrum(&entry)?;
            } else if exists(&target)? {
                return Err(format!("Filename collision for {name}. Check case.").into());
            } else {
                additions.insert(target, temporary(&current.state, bytes)?);
            }
            entries.push(entry);
            current.rows.push(row);
        }
    }
    if let Some(name) = files.first() {
        return Err(format!(
            "Unexpected {name} in BCCSU staging. Retry the interrupted batch or review the folder."
        )
        .into());
    }
    current.commit(entries, additions, &csv, has_csv)?;
    Ok(written)
}

pub(super) fn package(folder: &Path, day: Date) -> Result<PathBuf> {
    let current = Staging::open(folder, day, false)?;
    if current.pending.is_some() {
        return Err("An export was interrupted. Retry that selection before packaging.".into());
    }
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
