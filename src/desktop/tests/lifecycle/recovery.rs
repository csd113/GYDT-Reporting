use std::{
    fs,
    path::{Path, PathBuf},
};

use super::{Desktop, Dialog, Draft, Job, Mode, Plan, Result, bccsu, members, previous_day};
use crate::desktop::{archive, model::SpectrumChoice};

impl Desktop {
    fn pending(&self) -> PathBuf {
        self.folder.join(bccsu::STATE).join("pending.json")
    }

    fn stage(&self, drafts: &mut [Draft]) -> Result<PathBuf> {
        let (_, plan) = self.prepare(Mode::Bccsu, drafts)?;
        plan.daily
            .as_ref()
            .ok_or("Missing BCCSU plan")?
            .stage_only(self.day, &plan.click.local())
    }

    fn partial(&mut self) -> Result<(Job, Box<Plan>, String)> {
        let Some(Dialog::Partial(job, plan, message)) = self.app.dialog.take() else {
            return Err("The incomplete export should remain available".into());
        };
        assert!(self.app.completion.is_none());
        Ok((job, plan, message))
    }

    fn retry(&mut self, job: Job, plan: Box<Plan>) -> Result<()> {
        self.app.write_plan(&self.ctx, job, plan);
        while self.app.worker.busy() {
            self.poll()?;
        }
        Ok(())
    }

    fn saved_bytes(&self) -> Result<Vec<Vec<u8>>> {
        [
            self.file("zip"),
            self.file("0"),
            self.file("eml"),
            self.csv(),
            self.index(),
        ]
        .into_iter()
        .map(|path| Ok(fs::read(path)?))
        .collect()
    }
}

#[test]
fn resume_staged_day_after_each_interruption_without_original_tabs() -> Result<()> {
    for (existing, installed, published) in [
        (false, 0, false),
        (true, 0, false),
        (true, 1, false),
        (true, 2, false),
        (true, 2, true),
    ] {
        let mut desktop = Desktop::new()?;
        if existing {
            desktop.export(Mode::Bccsu)?;
        }
        let mut samples = [desktop.sample(2)?, desktop.sample(3)?];
        let stage = desktop.stage(&mut samples)?;
        let csv = fs::read(stage.join("testresults.csv"))?;
        let data = desktop.folder.join(bccsu::DATA);
        for draft in samples.iter().take(installed) {
            let name = format!("{}.0", draft.title);
            fs::rename(stage.join(&name), data.join(&name))?;
        }
        if published {
            fs::rename(stage.join("testresults.csv"), desktop.csv())?;
        }
        drop(samples);
        desktop.app.tabs.clear();
        fs::rename(
            &desktop.source,
            desktop.root.path().join("detached-instrument"),
        )?;
        let untouched = fs::read(desktop.pending())?;
        assert!(bccsu::inspect(&desktop.folder).is_err());
        assert_eq!(fs::read(desktop.pending())?, untouched);
        let package = bccsu::package(&desktop.folder, desktop.day)?;
        assert_eq!(fs::read(desktop.csv())?, csv);
        assert!(!desktop.pending().exists());
        let files = members(&package)?;
        assert_eq!(files.len(), if existing { 4 } else { 3 });
        for (name, bytes) in &files {
            assert_eq!(fs::read(data.join(name))?, *bytes);
        }
        let again = bccsu::package(&desktop.folder, desktop.day)?;
        assert_eq!(members(&again)?, files);
        assert_eq!(desktop.rows()?.len() + 1, files.len());
    }
    Ok(())
}

#[test]
fn interrupted_correction_keeps_previous_day_and_existing_package() -> Result<()> {
    let mut desktop = Desktop::new()?;
    desktop.export(Mode::Bccsu)?;
    let day = previous_day(&desktop)?;
    desktop.app.book.history.clear();
    let first = bccsu::package(&desktop.folder, day)?;
    let saved = fs::read(&first)?;
    let mut correction = desktop.draft()?.clone();
    correction.notes = "Recovered correction".into();
    let stage = desktop.stage(&mut [correction])?;
    assert_eq!(fs::read_dir(&stage)?.count(), 1);
    desktop.app.tabs.clear();
    assert!(bccsu::package(&desktop.folder, desktop.day).is_err());
    assert!(desktop.pending().exists());
    let second = bccsu::package(&desktop.folder, day)?;
    assert_ne!(first, second);
    assert_eq!(fs::read(first)?, saved);
    assert_eq!(desktop.rows()?.len(), 1);
    let table = fs::read_to_string(desktop.csv())?;
    assert!(table.contains("Recovered correction") && table.contains(&day.to_string()));
    Ok(())
}

#[test]
fn interrupted_batch_refuses_changed_and_unknown_files_before_any_move() -> Result<()> {
    let mut desktop = Desktop::new()?;
    desktop.export(Mode::Bccsu)?;
    let before = fs::read(desktop.csv())?;
    let index = fs::read(desktop.index())?;
    let mut batch = [desktop.sample(2)?, desktop.sample(3)?];
    let stage = desktop.stage(&mut batch)?;
    let marker = fs::read(desktop.pending())?;
    let last = stage.join(format!("3-011-{}-003.0", desktop.day));
    let original = fs::read(&last)?;
    fs::write(&last, b"modified")?;
    let data = desktop.folder.join(bccsu::DATA);
    assert!(bccsu::package(&desktop.folder, desktop.day).is_err());
    assert_eq!(fs::read_dir(&data)?.count(), 2);
    fs::write(last, original)?;
    let extra = data.join("unexpected.0");
    fs::write(&extra, b"unknown")?;
    assert!(
        desktop
            .prepare(Mode::Combined, &mut [desktop.sample(4)?])
            .is_err()
    );
    assert_eq!(fs::read(&extra)?, b"unknown");
    assert_eq!(fs::read(desktop.pending())?, marker);
    assert_eq!(fs::read(desktop.csv())?, before);
    assert_eq!(fs::read(desktop.index())?, index);
    fs::rename(extra, desktop.root.path().join("reviewed"))?;
    desktop.write(desktop.prepare(Mode::Bccsu, &mut [desktop.sample(4)?])?)?;
    assert_eq!(desktop.rows()?.len(), 4);
    assert!(!desktop.pending().exists());
    Ok(())
}

#[test]
fn spectrum_conflicts_stop_the_whole_batch_before_changing_wordpress() -> Result<()> {
    let mut desktop = Desktop::new()?;
    desktop.export(Mode::Combined)?;
    let before = desktop.saved_bytes()?;
    let mut draft = desktop.draft()?.clone();
    let source = desktop.source.join(format!("{}.0", draft.title));
    let pending = desktop.prepare(Mode::Combined, &mut [draft.clone()])?;
    fs::write(&source, b"new source")?;
    let mut replacement = archive::reopen(&desktop.file("zip"), &desktop.app.profile)?;
    replacement
        .spectrum
        .as_mut()
        .ok_or("No archived spectrum")?
        .choice = SpectrumChoice::Replace;
    for item in [draft.clone(), replacement] {
        let Err(error) = desktop.prepare(Mode::Combined, &mut [desktop.sample(2)?, item]) else {
            return Err("Conflicting source was accepted".into());
        };
        assert!(error.to_string().contains("correct OPUS source"));
        assert_eq!(desktop.saved_bytes()?, before);
        assert!(
            !desktop
                .folder
                .join(format!("3-011-{}-002.zip", desktop.day))
                .exists()
        );
    }
    draft.title = desktop.sample(2)?.title;
    assert!(desktop.prepare(Mode::Combined, &mut [draft]).is_err());
    let staged = desktop
        .folder
        .join(bccsu::DATA)
        .join(format!("3-011-{}-001.0", desktop.day));
    fs::write(&staged, b"unexpected change after review")?;
    desktop.write(pending)?;
    assert!(desktop.app.completion.is_none());
    assert_eq!(desktop.saved_bytes()?, before);
    assert_eq!(fs::read(&staged)?, b"unexpected change after review");
    assert_eq!(fs::read(&source)?, b"new source");
    Ok(())
}

fn retained_original(root: &Path, name: &str) -> Result<PathBuf> {
    let dir = root.join(".gydt-export-AbC123");
    let builder = fs::DirBuilder::new();
    #[cfg(unix)]
    let builder = {
        use std::os::unix::fs::DirBuilderExt as _;
        let mut builder = builder;
        builder.mode(0o700);
        builder
    };
    if !dir.exists() {
        builder.create(&dir)?;
    }
    let originals = dir.join("originals");
    if !originals.exists() {
        builder.create(&originals)?;
    }
    let prior = originals.join(name);
    fs::write(&prior, b"previous version")?;
    Ok(prior)
}

#[test]
fn retained_originals_block_mixed_and_all_matching_outputs_in_both_roots() -> Result<()> {
    let mut desktop = Desktop::new()?;
    desktop.export(Mode::Combined)?;
    let before = desktop.saved_bytes()?;
    let local = desktop
        .app
        .store
        .data_folder()
        .join(".gydt-export-work")
        .join(desk_key(&desktop.folder)?);
    let unrelated = retained_original(&desktop.folder, "unrelated.zip")?;
    for (attempt, ext) in ["zip", "0", "eml"].iter().enumerate() {
        let mut samples = vec![desktop.draft()?.clone()];
        if attempt == 1 {
            samples.push(desktop.sample(2)?);
        }
        let reviewed = desktop.prepare(Mode::Combined, &mut samples)?;
        let root = if attempt == 0 {
            &desktop.folder
        } else {
            &local
        };
        let name = format!("{}.{ext}", desktop.draft()?.title);
        let original = retained_original(root, &name)?;
        desktop.write(reviewed)?;
        let (job, plan, message) = desktop.partial()?;
        assert!(message.contains("originals") && message.contains(&name));
        assert!(plan.completed.daily.is_some());
        assert_eq!(fs::read(&original)?, b"previous version");
        assert_eq!(
            fs::read(desktop.file("zip"))?,
            before.first().ok_or("Missing ZIP")?.clone()
        );
        fs::rename(
            &original,
            desktop.root.path().join(format!("reviewed-{attempt}")),
        )?;
        desktop.retry(job, plan)?;
        assert!(desktop.app.completion.is_some());
    }
    assert_eq!(fs::read(unrelated)?, b"previous version");
    Ok(())
}

fn desk_key(folder: &Path) -> Result<String> {
    Ok(super::digest(
        folder.canonicalize()?.as_os_str().as_encoded_bytes(),
    ))
}

#[test]
fn retry_daily_keeps_the_earlier_receipt_and_rechecks_its_exact_files() -> Result<()> {
    let mut desktop = Desktop::new()?;
    let data = desktop.folder.join(bccsu::DATA);
    fs::write(&data, b"blocked")?;
    desktop.app.mode = Mode::Combined;
    desktop.app.export_active(&desktop.ctx);
    desktop.poll()?;
    let mut event = super::worker_event(&mut desktop.app)?;
    if let crate::desktop::export::Event::Written(_, _, Ok(success)) = &mut event {
        success.cleanup_warning = Some(gydt_results_compiler::CleanupWarning {
            directory: desktop.folder.join("synthetic-cleanup"),
            error: std::io::Error::other("synthetic warning"),
        });
    }
    desktop.app.handle_export(&desktop.ctx, event);
    let zip = desktop.file("zip");
    let original = fs::read(&zip)?;
    let count = desktop.app.tabs.len();
    desktop.drop_file(&zip);
    assert_eq!(desktop.app.tabs.len(), count);
    let (job, plan, message) = desktop.partial()?;
    assert!(message.contains("synthetic-cleanup") && message.contains(".zip"));
    desktop.retry(job, plan)?;
    let (job, plan, message) = desktop.partial()?;
    assert!(message.contains("synthetic-cleanup") && message.contains("WordPress files saved"));
    fs::rename(&data, desktop.root.path().join("unblocked"))?;
    let moved = desktop.root.path().join("moved.zip");
    fs::rename(&zip, &moved)?;
    desktop.retry(job, plan)?;
    let (job, plan, message) = desktop.partial()?;
    assert!(message.contains(".zip") && message.contains("synthetic-cleanup"));
    assert!(!zip.exists() && !desktop.csv().exists());
    fs::rename(moved, &zip)?;
    let sibling = desktop.file("0");
    let bytes = fs::read(&sibling)?;
    fs::write(&sibling, b"newer sibling")?;
    desktop.retry(job, plan)?;
    let (job, plan, message) = desktop.partial()?;
    assert!(message.contains(".0") && message.contains("changed"));
    assert_eq!(fs::read(&sibling)?, b"newer sibling");
    fs::write(&sibling, bytes)?;
    let old = retained_original(&desktop.folder, &format!("{}.zip", desktop.draft()?.title))?;
    desktop.retry(job, plan)?;
    let (job, plan, message) = desktop.partial()?;
    assert!(message.contains("originals"));
    fs::rename(old, desktop.root.path().join("prior-zip"))?;
    desktop.edit(|draft| draft.notes = "Newer than the retry".into())?;
    desktop.retry(job, plan)?;
    let receipt = desktop
        .app
        .completion
        .as_ref()
        .ok_or("No combined receipt")?;
    assert!(receipt.mode == Mode::Combined);
    assert_eq!(receipt.files.len(), 5);
    for expected in [zip.clone(), sibling, desktop.file("eml"), desktop.csv()] {
        assert_eq!(
            receipt
                .files
                .iter()
                .filter(|file| **file == expected)
                .count(),
            1
        );
    }
    assert!(
        receipt
            .warning
            .as_ref()
            .is_some_and(|warning| warning.contains("synthetic-cleanup"))
    );
    assert_eq!(fs::read(&zip)?, original);
    assert!(
        desktop
            .app
            .tabs
            .last()
            .and_then(crate::desktop::Tab::close_warning)
            .is_some()
    );
    desktop.drop_file(&zip);
    assert_eq!(desktop.app.tabs.len(), count + 1);
    Ok(())
}

#[test]
fn retry_wordpress_accepts_an_append_but_refuses_changed_daily_rows_or_spectra() -> Result<()> {
    let mut desktop = Desktop::new()?;
    let zip = desktop.file("zip");
    fs::create_dir(&zip)?;
    desktop.app.mode = Mode::Combined;
    desktop.app.export_active(&desktop.ctx);
    desktop.poll()?;
    desktop.poll()?;
    let (job, plan, _) = desktop.partial()?;
    assert!(plan.completed.daily.is_some());
    assert!(
        desktop
            .app
            .book
            .history
            .iter()
            .any(|record| record.daily.is_some())
    );
    let mut other = desktop.draft()?.clone();
    other.notes = "Newer daily result".into();
    desktop.write(desktop.prepare(Mode::Bccsu, &mut [other])?)?;
    let changed = fs::read(desktop.csv())?;
    fs::rename(&zip, desktop.root.path().join("unblocked"))?;
    desktop.app.completion = None;
    desktop.retry(job, plan)?;
    let (job, plan, message) = desktop.partial()?;
    assert!(message.contains("BCCSU") && message.contains("changed"));
    assert!(!zip.exists());
    assert_eq!(fs::read(desktop.csv())?, changed);
    desktop.write(desktop.prepare(Mode::Bccsu, &mut [desktop.draft()?.clone()])?)?;
    desktop.write(desktop.prepare(Mode::Bccsu, &mut [desktop.sample(2)?])?)?;
    desktop.app.completion = None;
    let csv = fs::read(desktop.csv())?;
    let journal = fs::read(desktop.index())?;
    let spectrum = desktop
        .folder
        .join(bccsu::DATA)
        .join(format!("{}.0", desktop.draft()?.title));
    let original = fs::read(&spectrum)?;
    fs::write(&spectrum, b"unexpected daily spectrum")?;
    desktop.retry(job, plan)?;
    let (job, plan, _) = desktop.partial()?;
    assert!(!zip.exists());
    fs::write(&spectrum, original)?;
    desktop.retry(job, plan)?;
    let receipt = desktop
        .app
        .completion
        .as_ref()
        .ok_or("No combined receipt")?;
    assert_eq!(receipt.files.len(), 5);
    assert!(receipt.files.contains(&desktop.csv()) && receipt.files.contains(&zip));
    assert_eq!(fs::read(desktop.csv())?, csv);
    assert_eq!(fs::read(desktop.index())?, journal);
    assert_eq!(desktop.rows()?.len(), 2);
    Ok(())
}

#[test]
fn older_interrupted_day_requires_review_before_isolating_only_verified_new_files() -> Result<()> {
    let mut desktop = Desktop::new()?;
    desktop.export(Mode::Bccsu)?;
    let csv = fs::read(desktop.csv())?;
    let journal = fs::read(desktop.index())?;
    let second = desktop.sample(2)?;
    let name = format!("{}.0", second.title);
    let stage = desktop.stage(&mut [second])?;
    let data = desktop.folder.join(bccsu::DATA);
    let path = data.join(&name);
    fs::rename(stage.join(&name), &path)?;
    let bytes = fs::read(&path)?;
    let mut marker: serde_json::Value = serde_json::from_slice(&fs::read(desktop.pending())?)?;
    marker
        .as_object_mut()
        .ok_or("Missing journal")?
        .remove("resume");
    fs::write(desktop.pending(), serde_json::to_vec(&marker)?)?;
    desktop.app.tabs.clear();
    desktop
        .app
        .worker
        .package(&desktop.ctx, desktop.folder.clone(), desktop.day)?;
    desktop.poll()?;
    let Some(Dialog::LegacyRecovery(review)) = desktop.app.dialog.take() else {
        return Err("Expected a legacy recovery decision".into());
    };
    assert!(review.samples.iter().any(|sample| sample.contains("-002")));
    assert_eq!(fs::read(&path)?, bytes);
    fs::write(&path, b"changed after review")?;
    assert!(review.isolate().is_err());
    assert_eq!(fs::read(&path)?, b"changed after review");
    assert!(desktop.pending().exists());
    fs::write(&path, &bytes)?;
    let retained = review.isolate()?;
    assert_eq!(fs::read(retained.join(name))?, bytes);
    assert!(retained.join("pending.json").is_file());
    assert!(!desktop.pending().exists());
    assert_eq!(fs::read(desktop.csv())?, csv);
    assert_eq!(fs::read(desktop.index())?, journal);
    assert_eq!(
        members(&bccsu::package(&desktop.folder, desktop.day)?)?.len(),
        2
    );
    Ok(())
}
