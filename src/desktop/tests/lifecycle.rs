//! One isolated workstation, instrument and day folder for the desktop workflow.
mod closing;
mod recovery;

use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

use eframe::egui::Context;
use gydt_results_compiler::{Lab, Profile};
use jiff::civil::Date;
use serde_json::Value;

use super::{make_sample, members, worker_event};
use crate::desktop::{
    App, Dialog, TabOrigin, analysis_day, bccsu,
    export::{self, Job, Mode, Plan},
    model::{Draft, Result, digest},
    store::Store,
    ui,
};

struct Desktop {
    app: App,
    ctx: Context,
    day: Date,
    folder: PathBuf,
    source: PathBuf,
    root: tempfile::TempDir,
}

fn workstation(ctx: &Context, root: &Path) -> Result<App> {
    let store = Store::open_at(root.to_owned())?;
    let profile = Arc::new(Profile::embedded()?);
    let book = store.book(&profile)?;
    let records = store.records()?;
    Ok(App::new(ctx, store, book, records, profile, &ui::orbit()?))
}

impl Desktop {
    fn new() -> Result<Self> {
        let root = tempfile::tempdir()?;
        let folder = root.path().join("day");
        let source = root.path().join("instrument");
        fs::create_dir(&folder)?;
        fs::create_dir(&source)?;
        let folder = folder.canonicalize()?;
        let day = analysis_day()?;
        let ctx = Context::default();
        let mut app = workstation(&ctx, &root.path().join("profile"))?;
        let mut settings = app.book.settings.clone();
        assert!(settings.select_folder(folder.clone(), day, day));
        settings.opus_folder = Some(source.clone());
        settings.attach_opus = true;
        app.apply_settings(settings)?;
        app.dialog = None;
        let mut desktop = Self {
            app,
            ctx,
            day,
            folder,
            source,
            root,
        };
        let draft = desktop.sample(1)?;
        desktop.app.tabs.clear();
        desktop
            .app
            .push_tab(&desktop.ctx, draft, TabOrigin::Recorded);
        Ok(desktop)
    }

    fn sample(&self, number: usize) -> Result<Draft> {
        let mut sample = make_sample()?;
        sample.title = format!("3-011-{}-{number:03}", self.day);
        fs::write(
            self.source.join(format!("{}.0", sample.title)),
            format!("synthetic OPUS {number}"),
        )?;
        Ok(sample)
    }

    fn draft(&self) -> Result<&Draft> {
        Ok(&self.app.tabs.last().ok_or("Missing sample")?.draft)
    }

    fn edit(&mut self, change: impl FnOnce(&mut Draft)) -> Result<()> {
        let tab = self.app.tabs.last_mut().ok_or("Missing sample")?;
        change(&mut tab.draft);
        tab.edit();
        Ok(())
    }

    fn file(&self, extension: &str) -> PathBuf {
        self.folder
            .join(format!("3-011-{}-001.{extension}", self.day))
    }

    fn csv(&self) -> PathBuf {
        self.folder.join(bccsu::DATA).join("testresults.csv")
    }

    fn index(&self) -> PathBuf {
        self.folder.join(bccsu::STATE).join("index.json")
    }

    fn rows(&self) -> Result<Vec<csv::StringRecord>> {
        Ok(csv::Reader::from_path(self.csv())?
            .records()
            .collect::<csv::Result<_>>()?)
    }

    fn prepare(&self, mode: Mode, drafts: &mut [Draft]) -> Result<(Job, Box<Plan>)> {
        let selection = export::Selection {
            tabs: drafts
                .iter()
                .map(|draft| {
                    self.app
                        .tabs
                        .iter()
                        .find(|tab| tab.draft.id == draft.id)
                        .map_or(u64::MAX, |tab| tab.token)
                })
                .collect(),
            mode,
            skip_draft: drafts.len() > 1,
        };
        let revisions = selection
            .tabs
            .iter()
            .map(|&token| {
                self.app
                    .tabs
                    .iter()
                    .find(|tab| tab.token == token)
                    .map_or(0, |tab| tab.revision)
            })
            .collect();
        let destination = export::Destination {
            click: export::Click::now()?,
            folder: self.folder.clone(),
            app_data: Some(self.app.store.data_folder().to_owned()),
            opus_folder: Some(self.source.clone()),
            use_webp: self.app.book.settings.use_webp,
        };
        let prepared = export::prepare_at(
            &selection,
            drafts,
            &destination,
            &self.app.book.history,
            &self.app.profile,
        )?;
        Ok((
            Job {
                selection,
                revisions,
            },
            prepared.plan,
        ))
    }

    fn write(&mut self, (job, mut plan): (Job, Box<Plan>)) -> Result<()> {
        self.app.completion = None;
        plan.review.clear();
        self.app.write_plan(&self.ctx, job, plan);
        self.poll()
    }

    fn poll(&mut self) -> Result<()> {
        let event = worker_event(&mut self.app)?;
        self.app.handle_export(&self.ctx, event);
        Ok(())
    }

    fn export(&mut self, mode: Mode) -> Result<()> {
        self.app.mode = mode;
        self.app.export_active(&self.ctx);
        self.poll()?;
        if matches!(
            self.app.dialog,
            Some(Dialog::ConfirmPrepared(..) | Dialog::Overwrite(..))
        ) {
            let Some(Dialog::ConfirmPrepared(job, plan) | Dialog::Overwrite(job, plan)) =
                self.app.dialog.take()
            else {
                return Err("Expected an export review".into());
            };
            self.write((job, plan))?;
        } else if self.app.worker.busy() {
            self.poll()?;
        }
        match &self.app.dialog {
            Some(Dialog::Notice(title, reason)) => Err(format!("{title} — {reason}").into()),
            Some(Dialog::Partial(_, _, reason)) => Err(reason.clone().into()),
            _ if self.app.completion.is_some() => Ok(()),
            _ => Err("The synthetic export did not finish".into()),
        }
    }
}

#[test]
fn same_visit_copies_only_the_active_mail_in_default_and_new_visit_resets_it() -> Result<()> {
    let mut desktop = Desktop::new()?;
    let day = desktop.day.to_string();
    desktop.edit(|draft| {
        draft.analysis_date = day;
        draft.intake.mail_in = true;
        draft.intake.flag_for_review = true;
        draft.intake.confirmatory_lab = Lab::Das;
    })?;
    let first = desktop.draft()?.clone();
    for _ in 0..2 {
        desktop.app.create_tab(&desktop.ctx, true)?;
        let index = desktop.app.active.ok_or("Missing linked sample")?;
        assert_eq!(desktop.app.contact_source_index(index), Some(0));
        let tab = desktop.app.tabs.get(index).ok_or("Missing linked tab")?;
        assert!(tab.draft.intake.mail_in);
        assert_eq!(tab.draft.visit, first.visit);
        assert_ne!(tab.draft.id, first.id);
        assert!(!tab.draft.intake.flag_for_review && !tab.draft.saved_for_confirmatory());
        assert!(tab.draft.address.is_empty() && tab.draft.photo.is_none());
        assert!(tab.close_warning().is_none());
    }

    // A linked sample can change its own answer independently of the first.
    desktop.edit(|draft| draft.intake.mail_in = false)?;
    desktop.app.create_tab(&desktop.ctx, true)?;
    assert!(!desktop.draft()?.intake.mail_in);
    let [primary, linked, ..] = desktop.app.tabs.as_slice() else {
        return Err("Missing earlier samples".into());
    };
    assert!(primary.draft.intake.mail_in && linked.draft.intake.mail_in);
    desktop.app.select_tab(&desktop.ctx, 1);
    desktop.app.create_tab(&desktop.ctx, false)?;
    let new_visit = desktop.app.tabs.last().ok_or("Missing new visit")?;
    assert!(!new_visit.draft.intake.mail_in && new_visit.contact_source.is_none());
    assert_ne!(new_visit.draft.visit, first.visit);
    desktop.edit(|draft| "New visit".clone_into(&mut draft.notes))?;
    desktop.app.create_tab(&desktop.ctx, true)?;
    assert!(!desktop.draft()?.intake.mail_in);
    Ok(())
}

#[test]
fn same_visit_purchase_city_comes_from_the_first_contact_and_exports_independently() -> Result<()> {
    let mut desktop = Desktop::new()?;
    let day = desktop.day.to_string();
    desktop.edit(|draft| {
        draft.analysis_date = day;
        draft.purchase_city = Some("Burnaby".into());
    })?;
    let site = desktop.draft()?.site;
    for change_city in [true, false] {
        desktop.app.create_tab(&desktop.ctx, true)?;
        let linked = desktop.app.tabs.last().ok_or("Missing linked sample")?;
        assert_eq!(linked.draft.purchase_city.as_deref(), Some("Burnaby"));
        assert_eq!(linked.draft.site, site);
        assert!(linked.close_warning().is_none());
        desktop.edit(|draft| {
            if change_city {
                draft.purchase_city = Some("Richmond".into());
            }
            draft.expected = Some(super::Selection::Unknown);
            draft.colour = "White".into();
            draft.texture = "Powder".into();
            draft.rows = vec![super::ResultRow {
                substance: draft.expected,
                ..Default::default()
            }];
        })?;
    }

    desktop.enable_frames();
    desktop.app.dialog = None;
    desktop.app.book.settings.attach_opus = false;
    desktop.app.book.settings.folder_day = None;
    let tokens: Vec<_> = desktop.app.tabs.iter().map(|tab| tab.token).collect();
    desktop.click_button("Export")?;
    desktop.click_button("Export")?;
    assert!(matches!(desktop.app.dialog, Some(Dialog::ExportFolder)));
    desktop.click_button("Cancel")?;
    desktop.app.book.settings.folder_day = Some(desktop.day.to_string());
    // Another tab with the same visit cannot join an interrupted selection.
    let mut extra = desktop.sample(4)?;
    extra.analysis_date = desktop.day.to_string();
    desktop
        .app
        .push_tab(&desktop.ctx, extra, TabOrigin::Recorded);
    desktop.click_button("Resume…")?;
    assert!(
        matches!(&desktop.app.dialog, Some(Dialog::Batch(selection)) if selection.tabs == tokens)
    );
    desktop.click_button("Export")?;
    desktop.poll()?;
    desktop.poll()?;
    assert_eq!(
        desktop
            .app
            .completion
            .as_ref()
            .ok_or("Missing receipt")?
            .files
            .len(),
        4
    );
    assert!(desktop.app.pending_batch.is_none());
    assert!(desktop.file("eml").is_file());
    for (tab, city) in desktop
        .app
        .tabs
        .iter()
        .zip(["Burnaby", "Richmond", "Burnaby"])
    {
        assert_eq!(tab.draft.purchase_city.as_deref(), Some(city));
        assert_eq!(tab.draft.site, site);
        let file = fs::File::open(desktop.folder.join(format!("{}.zip", tab.draft.title)))?;
        let data: Value =
            serde_json::from_reader(zip::ZipArchive::new(file)?.by_name("test_data.json")?)?;
        assert_eq!(data.get("city").and_then(Value::as_str), Some(city));
        assert_eq!(data.get("site").and_then(Value::as_str), Some("west"));
    }

    desktop.app.create_tab(&desktop.ctx, false)?;
    assert!(desktop.draft()?.purchase_city.is_none());
    assert_eq!(desktop.draft()?.address, "");
    Ok(())
}

#[test]
fn daily_only_number_is_reserved_on_selection_and_before_opus() -> Result<()> {
    let mut desktop = Desktop::new()?;
    let other = desktop.root.path().join("empty");
    fs::create_dir(&other)?;
    let mut fresh = workstation(&desktop.ctx, &desktop.root.path().join("fresh"))?;
    let mut settings = fresh.book.settings.clone();
    assert!(settings.select_folder(other, desktop.day, desktop.day));
    fresh.apply_settings(settings.clone())?;
    assert_eq!(super::number_at(&fresh, 0)?, desktop.draft()?.title);
    desktop.export(Mode::Bccsu)?;
    let csv = fs::read(desktop.csv())?;
    let journal = fs::read(desktop.index())?;
    assert!(settings.select_folder(desktop.folder.clone(), desktop.day, desktop.day));
    fresh.apply_settings(settings)?;
    assert!(super::number_at(&fresh, 0)?.ends_with("-002"));
    assert!(fresh.book.history.is_empty());

    let mut collision = desktop.draft()?.clone();
    collision.id = gydt_results_compiler::new_sample_id()?;
    collision.exported = false;
    collision.site = crate::desktop::Site::ExampleEast;
    fs::rename(&desktop.source, desktop.root.path().join("offline"))?;
    for mode in [Mode::WordPress, Mode::Combined, Mode::Bccsu] {
        let Err(error) = desktop.prepare(mode, std::slice::from_mut(&mut collision)) else {
            return Err("Accepted a number assigned to another UUID".into());
        };
        assert!(error.to_string().contains("different BCCSU submission"));
    }
    assert!(!desktop.file("zip").exists() && !desktop.file("0").exists());
    assert_eq!(fs::read(desktop.csv())?, csv);
    assert_eq!(fs::read(desktop.index())?, journal);

    let pending = desktop.folder.join(bccsu::STATE).join("pending.json");
    fs::write(&pending, &journal)?;
    assert!(bccsu::inspect(&desktop.folder).is_err());
    assert_eq!(fs::read(&pending)?, journal);
    fs::rename(pending, desktop.root.path().join("pending-backup"))?;
    fs::write(desktop.csv(), b"broken synthetic table")?;
    assert!(bccsu::inspect(&desktop.folder).is_err());
    Ok(())
}

#[test]
fn reopened_correction_preserves_intake_click_and_multiline_notes() -> Result<()> {
    let mut desktop = Desktop::new()?;
    desktop.edit(|draft| {
        draft.intake.mail_in = true;
        draft.intake.alert_recommended = true;
        draft.intake.confirmatory_lab = Lab::Das;
        draft.intake.flag_for_review = true;
        draft.notes = "Original, quoted \"notes\"\nsecond line".into();
    })?;
    let original = desktop.draft()?.clone();
    desktop.export(Mode::Combined)?;
    let csv = fs::read(desktop.csv())?;
    let journal = fs::read(desktop.index())?;
    let zip = fs::read(desktop.file("zip"))?;
    desktop.app.tabs.clear();
    desktop.app.open_zip(&desktop.ctx, &desktop.file("zip"));
    let archived = desktop.draft()?;
    assert_eq!(archived.id, original.id);
    assert_eq!(archived.notes, original.notes);
    assert!(archived.intake.mail_in && archived.intake.alert_recommended);
    assert!(archived.intake.flag_for_review && archived.saved_for_confirmatory());
    assert_eq!(archived.intake.confirmatory_lab, Lab::Das);
    desktop.export(Mode::Combined)?;
    assert_eq!(fs::read(desktop.file("zip"))?, zip);
    assert_eq!(fs::read(desktop.csv())?, csv);
    assert_eq!(fs::read(desktop.index())?, journal);
    let package = bccsu::package(&desktop.folder, desktop.day)?;
    assert_eq!(members(&package)?.len(), 2);

    let initial = desktop.rows()?;
    desktop.edit(|draft| {
        if let Some(row) = draft.rows.last_mut() {
            row.range = "10-15%".into();
        }
    })?;
    let correction = desktop.prepare(Mode::Bccsu, &mut [desktop.draft()?.clone()])?;
    assert!(
        correction
            .1
            .review
            .iter()
            .any(|line| line.contains("FTIR_PERCENT2"))
    );
    desktop.write(correction)?;
    let corrected = desktop.rows()?;
    assert_eq!(changed_cells(&initial, &corrected)?, [30]);
    // The Results ZIP still has the earlier FTIR value. Editing only Mail-in
    // must not restore it over the more recent daily correction.
    desktop.app.tabs.clear();
    desktop.app.open_zip(&desktop.ctx, &desktop.file("zip"));
    desktop.edit(|draft| draft.intake.mail_in = false)?;
    desktop.export(Mode::Bccsu)?;
    assert_eq!(changed_cells(&corrected, &desktop.rows()?)?, [8]);
    let prior: Value = serde_json::from_slice(&journal)?;
    let after: Value = serde_json::from_slice(&fs::read(desktop.index())?)?;
    assert_eq!(prior.get("entries"), after.get("entries"));
    Ok(())
}

#[test]
fn wordpress_mail_in_survives_an_older_walk_in_row_for_the_same_uuid() -> Result<()> {
    let mut desktop = Desktop::new()?;
    desktop.export(Mode::Bccsu)?;
    let original = fs::read(desktop.csv())?;
    let id = desktop.draft()?.id;
    desktop.edit(|draft| draft.intake.mail_in = true)?;
    desktop.export(Mode::WordPress)?;
    desktop.app.tabs.clear();
    desktop.app.open_zip(&desktop.ctx, &desktop.file("zip"));
    assert!(desktop.draft()?.intake.mail_in);
    desktop.export(Mode::WordPress)?;
    let reopened = crate::desktop::archive::reopen(&desktop.file("zip"), &desktop.app.profile)?;
    assert_eq!(reopened.id, id);
    assert!(reopened.intake.mail_in);
    assert_eq!(fs::read(desktop.csv())?, original);
    Ok(())
}

fn changed_cells(before: &[csv::StringRecord], after: &[csv::StringRecord]) -> Result<Vec<usize>> {
    let ([a], [b]) = (before, after) else {
        return Err("Expected a single corrected row".into());
    };
    assert_eq!((a.len(), b.len()), (60, 60));
    Ok(a.iter()
        .zip(b)
        .enumerate()
        .filter_map(|(column, (x, y))| (x != y).then_some(column))
        .collect())
}

#[test]
fn approval_is_specific_to_destination_uuid_and_reviewed_row() -> Result<()> {
    let mut desktop = Desktop::new()?;
    desktop.export(Mode::Bccsu)?;
    let mut first = desktop.draft()?.clone();
    first.notes = "First proposal".into();
    let mut later = first.clone();
    later.notes = "Another operator".into();
    let stale = desktop.prepare(Mode::Bccsu, &mut [first.clone()])?;
    let second = desktop.prepare(Mode::Bccsu, &mut [later.clone()])?;
    desktop.write(second)?;
    let newer = fs::read(desktop.csv())?;
    desktop.write(stale)?;
    assert!(desktop.app.completion.is_none());
    assert_eq!(fs::read(desktop.csv())?, newer);
    desktop.app.dialog = None;

    let reviewed = desktop.prepare(Mode::Bccsu, &mut [first])?;
    let mut extra = desktop.sample(2)?;
    desktop.write(desktop.prepare(Mode::Bccsu, std::slice::from_mut(&mut extra))?)?;
    desktop.write(reviewed)?;
    assert!(desktop.app.completion.is_some());
    assert_eq!(desktop.rows()?.len(), 2);
    assert!(fs::read_to_string(desktop.csv())?.contains("First proposal"));

    let third = desktop.sample(3)?;
    let batch = desktop.prepare(Mode::Bccsu, &mut [later, third.clone()])?;
    assert_eq!(batch.1.review.len(), 1);
    let mut changed = third;
    changed.notes = "Saved after review".into();
    desktop.write(desktop.prepare(Mode::Bccsu, &mut [changed])?)?;
    let before = fs::read(desktop.csv())?;
    desktop.write(batch)?;
    assert!(desktop.app.completion.is_none());
    assert_eq!(fs::read(desktop.csv())?, before);
    Ok(())
}

#[test]
fn original_destination_survives_restart_and_a_delayed_first_report_is_distinct() -> Result<()> {
    let mut desktop = Desktop::new()?;
    desktop.export(Mode::WordPress)?;
    assert!(!desktop.folder.join(bccsu::STATE).exists());
    assert!(!desktop.folder.join(bccsu::DATA).exists());
    let legacy = serde_json::to_string(&desktop.app.book.history)?;
    assert!(!legacy.contains("daily"));
    desktop.app.book.history = serde_json::from_str(&legacy)?;
    desktop.app.tabs.clear();
    desktop.app.open_zip(&desktop.ctx, &desktop.file("zip"));
    let first = desktop.prepare(Mode::Bccsu, &mut [desktop.draft()?.clone()])?;
    assert!(
        first
            .1
            .review
            .iter()
            .any(|text| text.contains("First BCCSU report") && text.contains("Mail-in"))
    );
    desktop.write(first)?;
    let before = fs::read(desktop.csv())?;
    let original = desktop.folder.clone();
    let zip = desktop.file("zip");
    let local = desktop.root.path().join("profile");
    drop(desktop.app);
    desktop.app = workstation(&desktop.ctx, &local)?;
    desktop.app.open_zip(&desktop.ctx, &zip);
    desktop.folder = desktop.root.path().join("second-day");
    fs::create_dir(&desktop.folder)?;
    let Err(error) = desktop.prepare(Mode::Combined, &mut [desktop.draft()?.clone()]) else {
        return Err("A correction would have produced another submission".into());
    };
    let message = error.to_string();
    assert!(message.contains("separate copy") && message.contains("second-day"));
    assert!(fs::read_dir(&desktop.folder)?.next().is_none());
    desktop.folder = original;
    assert_eq!(fs::read(desktop.csv())?, before);
    desktop.export(Mode::Bccsu)?;
    assert_eq!(fs::read(desktop.csv())?, before);
    Ok(())
}

// Put the synthetic day on the other side of midnight without changing the workstation clock.
fn previous_day(desktop: &Desktop) -> Result<Date> {
    let day = desktop.day.yesterday()?;
    let mut index: Value = serde_json::from_slice(&fs::read(desktop.index())?)?;
    let mut table = fs::read_to_string(desktop.csv())?;
    let entry = index.pointer_mut("/entries/0/click").ok_or("No click")?;
    let local = entry
        .as_str()
        .and_then(|s| s.get(..19))
        .ok_or("Bad click")?
        .replace('T', " ");
    table = table.replace(&local, &format!("{day} 12:00:00"));
    *entry = Value::String(format!("{day}T12:00:00-08:00"));
    *index.get_mut("day").ok_or("Missing day")? = Value::String(day.to_string());
    *index.get_mut("csv_hash").ok_or("Missing digest")? = Value::String(digest(table.as_bytes()));
    fs::write(desktop.csv(), table)?;
    fs::write(desktop.index(), serde_json::to_vec(&index)?)?;
    Ok(day)
}

#[test]
fn corrections_keep_the_original_reporting_day_across_midnight() -> Result<()> {
    let mut desktop = Desktop::new()?;
    desktop.export(Mode::Combined)?;
    let yesterday = previous_day(&desktop)?;
    desktop.app.book.history.clear();
    desktop.app.tabs.clear();
    desktop.app.open_zip(&desktop.ctx, &desktop.file("zip"));
    desktop.edit(|draft| draft.notes = "After midnight".into())?;
    desktop.export(Mode::Bccsu)?;
    let table = fs::read_to_string(desktop.csv())?;
    assert!(table.contains(&format!("{yesterday} 12:00:00")) && table.contains("After midnight"));
    let _ = bccsu::package(&desktop.folder, yesterday)?;
    assert!(
        desktop
            .prepare(Mode::Bccsu, &mut [desktop.sample(2)?])
            .is_err()
    );
    let mut stale = desktop.prepare(Mode::Bccsu, &mut [desktop.draft()?.clone()])?;
    stale.1.click.day = yesterday;
    desktop.app.write_plan(&desktop.ctx, stale.0, stale.1);
    assert!(!desktop.app.worker.busy());
    assert_eq!(fs::read_to_string(desktop.csv())?, table);
    Ok(())
}

fn patterned_jpeg(offset: u8) -> Result<Vec<u8>> {
    let pixels: Vec<_> = (0_u8..=255)
        .cycle()
        .take(64 * 64 * 3)
        .map(|x| x.wrapping_mul(37).wrapping_add(offset))
        .collect();
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 97).encode(
        &pixels,
        64,
        64,
        image::ExtendedColorType::Rgb8,
    )?;
    Ok(jpeg)
}

impl Desktop {
    fn drop_file(&mut self, path: &Path) {
        self.ctx
            .run_ui(
                eframe::egui::RawInput {
                    dropped_files: vec![Arc::new(super::DroppedPath(path.to_owned()))],
                    ..Default::default()
                },
                |ui| self.app.dropped(ui.ctx()),
            )
            .textures_delta
            .clear();
    }

    fn reopen(&mut self) {
        self.app.tabs.clear();
        self.app.open_zip(&self.ctx, &self.file("zip"));
        assert_eq!(self.app.tabs.len(), 1);
        assert!(self.app.dialog.is_none());
    }
}

#[test]
fn photo_webp_reopen_reuses_bytes_and_replacements_change_identity() -> Result<()> {
    use crate::desktop::{archive, model::PhotoCopy};

    let mut desktop = Desktop::new()?;
    let photo = PhotoCopy::new("source.jpg", "jpg", &patterned_jpeg(1)?);
    desktop.edit(|draft| draft.photo = Some(photo))?;
    desktop.app.book.settings.use_webp = true;
    desktop.export(Mode::Combined)?;
    let path = desktop.file("zip");
    let first = fs::read(&path)?;
    let id = desktop.draft()?.id;
    let archived = archive::reopen(&path, &desktop.app.profile)?;
    let image = archived.photo.ok_or("Missing WebP")?;
    assert_eq!(image.extension, "webp");
    let bytes = image.bytes()?;
    let hash = digest(&bytes);

    for enabled in [true, false] {
        desktop.reopen();
        desktop.app.book.settings.use_webp = enabled;
        desktop.export(Mode::WordPress)?;
        let regenerated = fs::read(&path)?;
        assert!(archive::same_result(first.clone(), &regenerated)?);
        let result = archive::reopen(&path, &desktop.app.profile)?;
        assert_eq!(result.id, id);
        let next = result.photo.ok_or("Missing re-exported photo")?.bytes()?;
        assert_eq!(digest(&next), hash);
        assert_eq!(next, bytes);
        desktop.reopen();
        desktop.export(Mode::Combined)?;
        assert_eq!(fs::read(&path)?, regenerated);
    }
    let replacement = PhotoCopy::new("replacement.jpg", "jpg", &patterned_jpeg(90)?);
    desktop.app.set_photo(&desktop.ctx, 0, Some(replacement));
    desktop.app.book.settings.use_webp = true;
    desktop.export(Mode::Combined)?;
    assert!(!archive::same_result(first, &fs::read(&path)?)?);
    let changed = archive::reopen(&path, &desktop.app.profile)?;
    assert_eq!(changed.id, id);
    assert_ne!(
        digest(&changed.photo.ok_or("Missing replacement")?.bytes()?),
        hash
    );
    Ok(())
}

#[test]
fn photo_drop_discard_reuse_and_failed_export_keep_both_sources() -> Result<()> {
    let mut desktop = Desktop::new()?;
    let a = desktop.root.path().join("first.JPG");
    let b = desktop.root.path().join("second.jpeg");
    let first = patterned_jpeg(5)?;
    let second = patterned_jpeg(67)?;
    fs::write(&a, &first)?;
    fs::write(&b, &second)?;
    desktop.app.set_photo(&desktop.ctx, 0, None);
    desktop.drop_file(&a);
    let proposed = desktop.draft()?.title.clone();
    let target = desktop.root.path().join(format!("{proposed}.jpg"));
    assert!(!target.exists());
    desktop.app.discard_tab(
        &desktop.ctx,
        desktop.app.active_token().ok_or("Missing tab")?,
    );
    desktop.app.create_tab(&desktop.ctx, false)?;
    assert_eq!(desktop.draft()?.title, proposed);
    super::fill_numbered_sample(&mut desktop.app, 0)?;
    desktop.app.set_photo(&desktop.ctx, 0, None);
    desktop.drop_file(&b);
    desktop.drop_file(&a);
    assert!(matches!(
        desktop.app.dialog.take(),
        Some(Dialog::ReplacePhoto(..))
    ));
    assert_eq!(
        desktop
            .draft()?
            .photo
            .as_ref()
            .ok_or("No attachment")?
            .bytes()?,
        second
    );

    desktop.edit(|draft| {
        draft.title = "Renumbered".into();
        draft.suggested_title = None;
        draft.site = crate::desktop::Site::ExampleWest;
    })?;
    let final_name = desktop.root.path().join("Renumbered.jpg");
    desktop.app.export_active(&desktop.ctx);
    desktop.poll()?;
    assert!(matches!(
        desktop.app.dialog.take(),
        Some(Dialog::Notice(..))
    ));
    assert!(desktop.app.completion.is_none());
    assert_eq!(fs::read(&a)?, first);
    assert_eq!(fs::read(&b)?, second);
    assert!(!target.exists() && !final_name.exists());

    desktop.app.book.settings.attach_opus = false;
    desktop.export(Mode::WordPress)?;
    let saved = members(&desktop.folder.join("Renumbered.zip"))?;
    assert!(saved.contains(&("Renumbered.jpg".into(), second.clone())));
    assert_eq!(fs::read(&b)?, second);
    assert!(!target.exists() && !final_name.exists());
    #[cfg(target_os = "windows")]
    {
        let rename = desktop
            .app
            .completion
            .as_ref()
            .and_then(|done| done.renames.first())
            .ok_or("Missing explicit rename option")?;
        assert_eq!(rename.source, b);
        assert_eq!(rename.name, "Renumbered.jpg");
        desktop.app.rename_source(rename.token);
        assert!(!b.exists());
        assert_eq!(fs::read(final_name)?, second);
    }
    assert_eq!(fs::read(a)?, first);
    Ok(())
}

#[cfg(target_os = "windows")]
#[test]
fn photo_rename_rechecks_source_and_never_overwrites_an_occupied_name() -> Result<()> {
    let mut desktop = Desktop::new()?;
    let camera = desktop.root.path().join("camera.jpeg");
    let target = desktop
        .root
        .path()
        .join(format!("{}.jpg", desktop.draft()?.title));
    let bytes = patterned_jpeg(11)?;
    let other = patterned_jpeg(64)?;
    let token = desktop.app.active_token().ok_or("Missing tab")?;
    for changed in [false, true] {
        desktop.app.set_photo(&desktop.ctx, 0, None);
        fs::write(&camera, &bytes)?;
        desktop.drop_file(&camera);
        desktop.export(Mode::WordPress)?;
        if changed {
            fs::write(&camera, &other)?;
        } else {
            fs::write(&target, &other)?;
        }
        desktop.app.rename_source(token);
        assert!(matches!(
            desktop.app.dialog.take(),
            Some(Dialog::Notice("Original photo unchanged", _))
        ));
        assert_eq!(
            desktop
                .draft()?
                .photo
                .as_ref()
                .ok_or("Missing photo")?
                .bytes()?,
            bytes
        );
        if changed {
            assert_eq!(fs::read(&camera)?, other);
            assert!(!target.exists());
        } else {
            assert_eq!(fs::read(&camera)?, bytes);
            assert_eq!(fs::read(&target)?, other);
            fs::rename(&target, desktop.root.path().join("retained.jpg"))?;
        }
    }
    desktop.app.set_photo(&desktop.ctx, 0, None);
    desktop.app.add_photo(&desktop.ctx, &camera, false);
    desktop.export(Mode::WordPress)?;
    assert!(
        desktop
            .app
            .completion
            .as_ref()
            .is_some_and(|done| done.renames.is_empty())
    );
    assert_eq!(fs::read(&camera)?, other);
    Ok(())
}
