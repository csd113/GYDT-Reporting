//! Only the pending journal owns staged files. Its CSV and spectra are
//! durable before the marker becomes visible. Installation and restart
//! follow the same checks, including verification of the committed prefix.
use std::{
    fs,
    path::{Path, PathBuf},
};

use gydt_results_compiler::MAX_OPUS_BYTES;
use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use tempfile::{Builder, TempPath};
use uuid::Uuid;

use super::{
    Batch, CSV, Entry, INDEX, Index, Ledger, MAX_TABLE, PENDING, Result, Staging, check_rows,
    digest, directory, encode, exists, parse, read_index, require_day, staged_file, sync,
    temporary,
};

#[derive(Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Resume {
    token: Uuid,
    previous_csv: String,
}

impl Resume {
    pub(super) fn folder(&self, state: &Path) -> PathBuf {
        state.join(format!("batch-{}", self.token))
    }
}

/// Keep the durable input on a failed or no-clobber rename. `TempPath`'s
/// default cleanup would otherwise discard the only remaining copy.
fn install(source: PathBuf, target: &Path, replace: bool) -> Result<()> {
    let mut staged = TempPath::try_from_path(source)?;
    staged.disable_cleanup(true);
    if replace {
        staged.persist(target)?;
    } else {
        staged.persist_noclobber(target)?;
    }
    Ok(())
}

impl Staging {
    pub(super) fn load(&mut self) -> Result<()> {
        let pending = read_index(&self.state.join(PENDING))?;
        if let Some(index) = pending {
            if index.day != self.day.to_string() {
                return Err(format!("Choose the interrupted BCCSU day {}.", index.day).into());
            }
            let csv = self.data.join(CSV);
            if exists(&csv)? && digest(&staged_file(&csv, MAX_TABLE)?) == index.csv_hash {
                // The CSV commit was durable, even if the app stopped before
                // the index was promoted (including older journal formats).
                self.promote(index)?;
            } else {
                self.load_committed()?;
                if index.resume.is_none() {
                    return Err(self.legacy_review(&index)?.into());
                }
                self.finish(index, None)?;
            }
        }
        self.load_committed()
    }

    fn load_committed(&mut self) -> Result<()> {
        let ledger = Ledger::read(&self.data, &self.state)?;
        if !ledger.rows.is_empty() && ledger.index.day != self.day.to_string() {
            return Err(format!(
                "Wrong BCCSU day. Choose the export folder for {}.",
                self.day
            )
            .into());
        }
        self.index = ledger.index;
        self.rows = ledger.rows;
        Ok(())
    }

    pub(super) fn stage(
        &mut self,
        batch: &Batch,
        click: &str,
        started: Date,
    ) -> Result<Option<Index>> {
        let mut entries = self.index.entries.clone();
        let mut additions = Vec::new();
        for sample in &batch.samples {
            let (name, bytes) = sample.spectrum();
            if let Some(i) = entries.iter().position(|other| other.id == sample.id) {
                let old = self.rows.get_mut(i).ok_or("Missing CSV record.")?;
                if !super::same_result(old, &sample.row) {
                    old.clone_from(&sample.row);
                }
            } else {
                entries.push(Entry {
                    id: sample.id,
                    name: name.to_owned(),
                    sha256: digest(bytes),
                    click: click.into(),
                });
                additions.push((name, bytes));
                self.rows.push(sample.row.clone());
            }
        }
        check_rows(self.day, &self.rows, &entries)?;
        let csv = encode(&self.rows)?;
        self.check_csv()?;
        let csv_hash = digest(&csv);
        if csv_hash == self.index.csv_hash {
            return Ok(None);
        }

        let resume = Resume {
            token: gydt_results_compiler::new_sample_id()?,
            previous_csv: self.index.csv_hash.clone(),
        };
        let directory = Builder::new()
            .prefix(&format!("batch-{}", resume.token))
            .rand_bytes(0)
            .tempdir_in(&self.state)?;
        let stage = directory.path();
        temporary(stage, &csv)?.persist_noclobber(stage.join(CSV))?;
        for (name, bytes) in additions {
            temporary(stage, bytes)?.persist_noclobber(stage.join(name))?;
        }
        sync(stage)?;
        let next = Index {
            day: self.day.to_string(),
            csv_hash,
            entries,
            resume: Some(resume),
        };
        let pending = temporary(&self.state, &serde_json::to_vec(&next)?)?;
        require_day(started)?;
        pending.persist_noclobber(self.state.join(PENDING))?;
        let _ = directory.keep();
        sync(&self.state)?;
        Ok(Some(next))
    }

    // Check every proposed path and byte before moving even one spectrum.
    // An interrupted move leaves a file at either its staged or final name.
    fn remaining(&self, next: &Index, stage: &Path) -> Result<Vec<String>> {
        directory(stage, false)?;
        let bytes = staged_file(&stage.join(CSV), MAX_TABLE)?;
        if digest(&bytes) != next.csv_hash {
            return Err("The interrupted BCCSU CSV changed. Restore its staged copy.".into());
        }
        check_rows(self.day, &parse(&bytes)?, &next.entries)?;
        let mut installed = self.files()?;
        let mut staged = super::filenames(stage)?;
        if !staged.remove(CSV) || installed.remove(CSV) == self.index.entries.is_empty() {
            return Err("Review the original and staged testresults.csv filenames.".into());
        }
        let mut remaining = Vec::new();
        for (position, entry) in next.entries.iter().enumerate() {
            if installed.remove(&entry.name) {
                self.spectrum(entry)?;
            } else if position >= self.index.entries.len() && staged.remove(&entry.name) {
                let source = stage.join(&entry.name);
                if digest(&staged_file(&source, MAX_OPUS_BYTES)?) != entry.sha256 {
                    return Err(format!(
                        "{} changed in the interrupted batch. Restore the original spectrum.",
                        entry.name
                    )
                    .into());
                }
                remaining.push(entry.name.clone());
            } else {
                return Err(format!(
                    "Missing or misplaced {}. Check the interrupted BCCSU folder.",
                    entry.name
                )
                .into());
            }
        }
        if let Some(name) = installed.first().or_else(|| staged.first()) {
            return Err(format!(
                "Unexpected {name} in the interrupted BCCSU batch. Review it before recovery."
            )
            .into());
        }
        Ok(remaining)
    }

    pub(super) fn finish(&self, next: Index, started: Option<Date>) -> Result<()> {
        let resume = next.resume.as_ref().ok_or(
            "This older interrupted export has no staged CSV. Keep the entire folder intact and reconcile the pending samples with staff.",
        )?;
        if resume.previous_csv != self.index.csv_hash
            || !next.entries.starts_with(&self.index.entries)
        {
            return Err("The interrupted batch does not match the committed BCCSU day. Restore the matching files before retrying.".into());
        }
        let stage = resume.folder(&self.state);
        let remaining = self.remaining(&next, &stage)?;
        self.check_csv()?;
        for name in remaining {
            if let Some(day) = started {
                require_day(day)?;
            }
            install(stage.join(&name), &self.data.join(name), false)?;
        }
        sync(&self.data)?;
        self.check_files(&next.entries, !self.index.entries.is_empty())?;
        for entry in &next.entries {
            self.spectrum(entry)?;
        }
        self.check_csv()?;
        if let Some(day) = started {
            require_day(day)?;
        }
        install(
            stage.join(CSV),
            &self.data.join(CSV),
            !self.index.entries.is_empty(),
        )?;
        sync(&self.data)?;
        self.promote(next)
    }

    fn promote(&self, mut next: Index) -> Result<()> {
        let bytes = staged_file(&self.data.join(CSV), MAX_TABLE)?;
        if digest(&bytes) != next.csv_hash {
            return Err(
                "The daily CSV changed before journal promotion. Review the original folder."
                    .into(),
            );
        }
        check_rows(self.day, &parse(&bytes)?, &next.entries)?;
        self.check_files(&next.entries, true)?;
        for entry in &next.entries {
            self.spectrum(entry)?;
        }
        let previous = read_index(&self.state.join(INDEX))?.unwrap_or_default();
        if previous.csv_hash == next.csv_hash {
            if previous.entries != next.entries {
                return Err(
                    "The saved and pending BCCSU identities disagree. Review both journals.".into(),
                );
            }
        } else {
            check_prefix(&previous, &next)?;
        }
        let pending = self.state.join(PENDING);
        if read_index(&pending)?.as_ref() != Some(&next) {
            return Err(
                "The pending BCCSU journal changed. Review the day before continuing.".into(),
            );
        }
        let stage = next.resume.take().map(|resume| resume.folder(&self.state));
        let index = self.state.join(INDEX);
        exists(&index)?;
        temporary(&self.state, &serde_json::to_vec(&next)?)?.persist(index)?;
        sync(&self.state)?;
        fs::remove_file(pending)?;
        sync(&self.state)?;
        if let Some(stage) = stage {
            // Only remove an empty directory belonging to this transaction.
            // Never clean up unknown files, even after successful promotion.
            let _ = fs::remove_dir(stage);
        }
        Ok(())
    }
}

fn check_prefix(previous: &Index, next: &Index) -> Result<()> {
    if !previous.entries.is_empty() && previous.day != next.day
        || previous.entries.len() > next.entries.len()
        || previous
            .entries
            .iter()
            .zip(&next.entries)
            .any(|(old, new)| old.id != new.id || old.name != new.name || old.sha256 != new.sha256)
        || next.resume.as_ref().is_some_and(|resume| {
            resume.previous_csv != previous.csv_hash || !next.entries.starts_with(&previous.entries)
        })
    {
        return Err(
            "The pending batch does not match the previous BCCSU day. Check the original folder."
                .into(),
        );
    }
    Ok(())
}

/// Older journals contain no row data. Only explicit review can abandon
/// such an attempt. Never infer a replacement row from a title or filename.
#[derive(Debug, Eq, PartialEq, thiserror::Error)]
#[error(
    "An older BCCSU export was interrupted. Use Package BCCSU Data for {day} to review the unfinished batch."
)]
pub(in crate::desktop) struct LegacyReview {
    pub(in crate::desktop) folder: PathBuf,
    pub(in crate::desktop) day: Date,
    pub(in crate::desktop) samples: Vec<String>,
    target: same_file::Handle,
    pending_hash: String,
    previous_csv: String,
    installed: Vec<String>,
}

impl Staging {
    fn legacy_review(&self, index: &Index) -> Result<LegacyReview> {
        use std::collections::BTreeSet;
        check_prefix(&self.index, index)?;
        if index.resume.is_some()
            || index.day != self.day.to_string()
            || index.csv_hash.len() != 64
            || !index.csv_hash.bytes().all(|c| c.is_ascii_hexdigit())
            || index.csv_hash == self.index.csv_hash
        {
            return Err("The pending BCCSU journal changed. Review the day again.".into());
        }
        let folder = self
            .state
            .parent()
            .ok_or("Missing day folder.")?
            .canonicalize()?;
        let mut ids = BTreeSet::new();
        let mut names = BTreeSet::new();
        let mut files = self.files()?;
        if files.remove(CSV) == self.index.entries.is_empty() {
            return Err("Unexpected daily CSV during recovery. Review the day.".into());
        }
        let mut installed = Vec::new();
        let mut samples = Vec::new();
        let zone = super::TimeZone::get("America/Vancouver")?;
        for (position, entry) in index.entries.iter().enumerate() {
            let title = entry
                .name
                .strip_suffix(".0")
                .ok_or("Invalid pending spectrum name.")?;
            if title.is_empty()
                || !entry.valid_for(self.day, &zone)
                || super::filename_stem(title) != title
                || !ids.insert(entry.id)
                || !names.insert(entry.name.to_ascii_lowercase())
            {
                return Err(
                    "Ambiguous pending spectrum ownership. Review the day with staff.".into(),
                );
            }
            let new = position >= self.index.entries.len();
            let status = if new {
                "Uncommitted"
            } else {
                "Keep committed row"
            };
            samples.push(format!("{title} · {status}"));
            if files.remove(&entry.name) {
                self.spectrum(entry)?;
                if new {
                    installed.push(entry.name.clone());
                }
            } else if !new {
                return Err(
                    format!("Restore the committed {} before recovery.", entry.name).into(),
                );
            }
        }
        if let Some(name) = files.first() {
            return Err(format!("Unexpected {name}. Review it before attempting recovery.").into());
        }
        Ok(LegacyReview {
            target: same_file::Handle::from_path(&folder)?,
            folder,
            day: self.day,
            samples,
            installed,
            pending_hash: digest(&serde_json::to_vec(index)?),
            previous_csv: self.index.csv_hash.clone(),
        })
    }
}

impl LegacyReview {
    pub(in crate::desktop) fn isolate(&self) -> Result<PathBuf> {
        let mut current = Staging::acquire(&self.folder, self.day, false)?;
        current.load_committed()?;
        let pending = current.state.join(PENDING);
        let index =
            read_index(&pending)?.ok_or("The interrupted batch has already been resolved.")?;
        if current.legacy_review(&index)? != *self {
            return Err(
                "The interrupted batch changed. Review it again before setting it aside.".into(),
            );
        }
        // This directory survives even if one move fails. The pending marker
        // stays in place until every verified, uncommitted file is isolated.
        let retained = Builder::new()
            .prefix("review-")
            .tempdir_in(&current.state)?
            .keep();
        for name in &self.installed {
            install(current.data.join(name), &retained.join(name), false)?;
        }
        sync(&current.data)?;
        sync(&retained)?;
        current.check_csv()?;
        install(pending, &retained.join(PENDING), false)?;
        sync(&retained)?;
        sync(&current.state)?;
        Ok(retained)
    }
}
