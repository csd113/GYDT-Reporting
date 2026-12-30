use std::fs;

use eframe::egui::{self, Key, ViewportCommand, ViewportEvent, ViewportId};

use super::{Desktop, Dialog, Lab, Mode, Result, TabOrigin, ui};
use crate::desktop::{
    CloseWarning, Tab, Worker,
    model::{Channel, Strip},
    tests::{app_frame, button, click, press},
};

impl Desktop {
    fn warning(&self) -> Result<CloseWarning> {
        self.app
            .tabs
            .last()
            .and_then(Tab::close_warning)
            .ok_or_else(|| "Expected a sample warning".into())
    }

    pub(super) fn enable_frames(&self) {
        ui::configure(&self.ctx);
        self.ctx.enable_accesskit();
    }

    fn close_requested(&mut self) -> Result<bool> {
        let mut input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1136.0, 823.0),
            )),
            ..Default::default()
        };
        input
            .viewports
            .entry(ViewportId::ROOT)
            .or_default()
            .events
            .push(ViewportEvent::Close);
        let mut output = self.ctx.run_ui(input, |ui| {
            self.app.frame_logic(ui.ctx());
            self.app.show(ui);
        });
        output.textures_delta.clear();
        Ok(output
            .viewport_output
            .get(&ViewportId::ROOT)
            .ok_or("No root viewport")?
            .commands
            .contains(&ViewportCommand::CancelClose))
    }

    fn press(&mut self, key: Key) -> Result<()> {
        let _ = app_frame(&self.ctx, &mut self.app, press(key))?;
        Ok(())
    }

    pub(super) fn click_button(&mut self, label: &str) -> Result<()> {
        let _ = app_frame(&self.ctx, &mut self.app, Vec::new())?;
        let tree = app_frame(&self.ctx, &mut self.app, Vec::new())?;
        let (_, point) = button(&tree, label)?;
        let _ = click(&self.ctx, &mut self.app, point)?;
        Ok(())
    }
}

#[test]
fn complementary_exports_cover_only_captured_answers_and_clears() -> Result<()> {
    let mut desktop = Desktop::new()?;
    desktop.enable_frames();
    desktop.export(Mode::Bccsu)?;
    desktop.edit(|draft| {
        draft.intake.mail_in = true;
        draft.intake.alert_recommended = true;
        draft.intake.flag_for_review = true;
    })?;
    desktop.export(Mode::WordPress)?;
    let warning = desktop.warning()?;
    for label in ["Mail-in", "Alert recommended", "Flag for review"] {
        assert!(warning.message().contains(label));
    }
    assert!(!warning.message().contains("notes"));
    assert_eq!(
        desktop.rows()?.first().and_then(|row| row.get(8)),
        Some("False")
    );
    desktop.app.close_tab(&desktop.ctx, 0);
    assert!(
        matches!(&desktop.app.dialog, Some(Dialog::DiscardTab(request)) if request.warning == warning)
    );
    desktop.click_button("Keep Editing")?;
    assert!(desktop.app.dialog.is_none());
    desktop.export(Mode::Bccsu)?;
    assert!(
        desktop
            .app
            .tabs
            .last()
            .and_then(Tab::close_warning)
            .is_none()
    );
    assert!(!desktop.close_requested()?);

    desktop.edit(|draft| draft.intake.mail_in = false)?;
    assert_eq!(desktop.warning()?, CloseWarning::Changed);
    desktop.export(Mode::WordPress)?;
    let warning = desktop.warning()?;
    assert!(warning.message().contains("Mail-in"));
    assert!(!warning.message().contains("Flag for review"));
    assert!(desktop.close_requested()?);
    assert!(
        matches!(&desktop.app.dialog, Some(Dialog::Quit(quit)) if quit.warnings.iter().any(|(_, value)| *value == warning))
    );
    desktop.press(Key::Escape)?;
    desktop.app.close_tab(&desktop.ctx, 0);
    desktop.click_button("Discard and Close")?;
    assert!(desktop.app.tabs.is_empty());
    Ok(())
}

#[test]
fn daily_only_protects_medetomidine_photo_and_contact_without_creating_a_zip() -> Result<()> {
    let mut desktop = Desktop::new()?;
    desktop.edit(|draft| {
        let [_, _, medetomidine, _] = &mut draft.strips;
        *medetomidine = Strip::Positive;
        draft.intake.confirmatory_lab = Lab::Substance;
    })?;
    desktop.export(Mode::Bccsu)?;
    let warning = desktop.warning()?;
    for field in [
        "Medetomidine",
        "confirmatory lab",
        "photo",
        "Contact details",
        "code word",
        "pill shape",
        "collection date",
    ] {
        assert!(warning.message().contains(field));
    }
    assert!(!warning.message().contains(&desktop.draft()?.address));
    assert!(!desktop.file("zip").exists() && !desktop.file("eml").exists());
    let record = desktop
        .app
        .store
        .data_folder()
        .join("samples")
        .join(format!("{}.json", desktop.draft()?.id));
    let saved = fs::read_to_string(record)?;
    for secret in ["address", "photo", "notes", "strips", "intake", "channel"] {
        assert!(!saved.contains(secret));
    }
    desktop.export(Mode::WordPress)?;
    assert!(
        desktop
            .app
            .tabs
            .last()
            .and_then(Tab::close_warning)
            .is_none()
    );
    desktop.edit(|draft| draft.photo = None)?;
    desktop.export(Mode::Bccsu)?;
    let warning = desktop.warning()?;
    assert!(warning.message().contains("photo"));
    assert!(!warning.message().contains("Medetomidine"));
    Ok(())
}

#[test]
fn contact_entered_without_a_method_is_unsaved_until_a_draft_is_written() -> Result<()> {
    let mut desktop = Desktop::new()?;
    desktop.enable_frames();
    desktop.edit(|draft| draft.channel = Channel::None)?;
    desktop.export(Mode::WordPress)?;
    assert!(!desktop.file("eml").exists() && !desktop.file("txt").exists());
    let warning = desktop.warning()?;
    assert!(warning.message().contains("Contact details"));
    assert!(!warning.message().contains(&desktop.draft()?.address));
    assert!(desktop.close_requested()?);
    desktop.press(Key::Escape)?;

    desktop.edit(|draft| draft.channel = Channel::Email)?;
    desktop.export(Mode::WordPress)?;
    assert!(desktop.file("eml").exists());
    assert!(!desktop.close_requested()?);
    Ok(())
}

#[test]
fn mixed_batch_saves_the_lab_and_reports_only_the_omitted_contact() -> Result<()> {
    let mut desktop = Desktop::new()?;
    desktop.edit(|draft| {
        draft.channel = Channel::None;
        draft.address.clear();
        draft.intake.confirmatory_lab = Lab::Das;
    })?;
    let mut second = desktop.sample(2)?;
    let mut third = desktop.sample(3)?;
    third.channel = Channel::None;
    third.address.clear();
    second.intake.flag_for_review = true;
    desktop
        .app
        .push_tab(&desktop.ctx, second, TabOrigin::Recorded);
    desktop
        .app
        .push_tab(&desktop.ctx, third, TabOrigin::Recorded);
    let mut drafts = desktop
        .app
        .tabs
        .iter()
        .map(|tab| tab.draft.clone())
        .collect::<Vec<_>>();
    desktop.write(desktop.prepare(Mode::Combined, &mut drafts)?)?;
    let completion = desktop.app.completion.as_ref().ok_or("No batch receipt")?;
    let [second] = completion.omissions.as_slice() else {
        return Err("Only the skipped client draft should be missing".into());
    };
    assert!(
        second.contains("-002")
            && second.contains("Contact details")
            && !second.contains("Flag for review")
    );
    assert!(
        desktop
            .app
            .tabs
            .last()
            .and_then(Tab::close_warning)
            .is_none()
    );
    assert_eq!(
        desktop.rows()?.first().and_then(|row| row.get(19)),
        Some("Yes")
    );
    desktop.reopen();
    assert_eq!(desktop.draft()?.intake.confirmatory_lab, Lab::Das);
    assert!(
        desktop
            .app
            .tabs
            .last()
            .and_then(Tab::close_warning)
            .is_none()
    );
    Ok(())
}

#[test]
fn reverted_entry_closes_quietly_after_numbering_has_been_saved() -> Result<()> {
    let mut desktop = Desktop::new()?;
    let settings = desktop.app.book.settings.clone();
    desktop.app = super::workstation(&desktop.ctx, &desktop.root.path().join("first-run"))?;
    assert_eq!(desktop.draft()?.title, "");
    desktop.app.apply_settings(settings)?;
    assert!(desktop.draft()?.title.ends_with("-001"));
    desktop.app.dialog = None;
    desktop.edit(|draft| "TEMP".clone_into(&mut draft.code_word))?;
    desktop.app.flush(true)?;
    assert_eq!(desktop.warning()?, CloseWarning::NeverExported);
    desktop.edit(|draft| draft.code_word.clear())?;
    desktop.app.close_tab(&desktop.ctx, 0);
    assert!(desktop.app.tabs.is_empty() && desktop.app.dialog.is_none());
    Ok(())
}

#[test]
fn reverted_export_still_checks_omissions_and_changed_fields() -> Result<()> {
    let mut desktop = Desktop::new()?;
    desktop.enable_frames();
    desktop.edit(|draft| {
        draft.suggested_title = Some(draft.title.clone());
        draft.suggest_visit(1);
        draft.intake.mail_in = true;
    })?;
    desktop.export(Mode::WordPress)?;
    assert!(!desktop.close_requested()?);
    let original = desktop.draft()?.code_word.clone();
    desktop.edit(|draft| draft.code_word.push('X'))?;
    assert_eq!(desktop.warning()?, CloseWarning::Changed);
    desktop.edit(|draft| draft.code_word.clone_from(&original))?;
    assert!(!desktop.close_requested()?);
    desktop.export(Mode::Bccsu)?;
    desktop.edit(|draft| draft.code_word.clear())?;
    assert_eq!(desktop.warning()?, CloseWarning::Changed);
    desktop.edit(|draft| draft.code_word = original)?;
    assert!(!desktop.close_requested()?);
    desktop.edit(|draft| draft.notes.push('!'))?;
    assert!(desktop.close_requested()?);
    Ok(())
}

#[test]
fn reverting_after_a_partial_replacement_cannot_restore_the_old_save() -> Result<()> {
    let mut desktop = Desktop::new()?;
    desktop.enable_frames();
    desktop.export(Mode::WordPress)?;
    let initial = fs::read(desktop.file("zip"))?;
    let notes = desktop.draft()?.notes.clone();
    desktop.edit(|draft| "Replaced in WordPress only".clone_into(&mut draft.notes))?;
    fs::write(desktop.folder.join(super::bccsu::DATA), b"blocked")?;
    assert!(desktop.export(Mode::Combined).is_err());
    assert!(
        matches!(&desktop.app.dialog, Some(Dialog::Partial(_, plan, _)) if plan.completed.wordpress.is_some())
    );
    assert_ne!(fs::read(desktop.file("zip"))?, initial);
    desktop.click_button("Close")?;
    desktop.edit(|draft| draft.notes = notes)?;
    assert_eq!(desktop.warning()?, CloseWarning::Changed);
    Ok(())
}

#[test]
fn no_warning_for_blank_unchanged_archive_or_daily_only_without_omissions() -> Result<()> {
    let mut desktop = Desktop::new()?;
    desktop.enable_frames();
    desktop.edit(|draft| {
        "Powder".clone_into(&mut draft.texture);
        draft.shape.clear();
        draft.shape_other.clear();
        draft.collection_date.clone_from(&draft.analysis_date);
        draft.photo = None;
        draft.code_word.clear();
        draft.channel = Channel::None;
        draft.address.clear();
    })?;
    desktop.export(Mode::Bccsu)?;
    assert!(
        desktop
            .app
            .tabs
            .last()
            .and_then(Tab::close_warning)
            .is_none()
    );
    assert!(!desktop.close_requested()?);
    desktop.export(Mode::WordPress)?;
    desktop.reopen();
    desktop.app.new_tab(&desktop.ctx, false);
    desktop.app.dialog = None;
    assert_eq!(desktop.app.tabs.len(), 2);
    assert!(!desktop.close_requested()?);
    Ok(())
}

#[test]
fn quit_keeps_hidden_and_reopened_edits_until_explicit_discard() -> Result<()> {
    let mut desktop = Desktop::new()?;
    desktop.enable_frames();
    desktop.export(Mode::Combined)?;
    desktop.reopen();
    desktop.edit(|draft| "New archive notes".clone_into(&mut draft.notes))?;
    desktop
        .app
        .push_tab(&desktop.ctx, desktop.sample(2)?, TabOrigin::Recorded);
    desktop.edit(|draft| "New second notes".clone_into(&mut draft.notes))?;
    desktop.app.flush(true)?;
    let active = desktop.app.active_token();
    for _ in 0..2 {
        assert!(desktop.close_requested()?);
        let Some(Dialog::Quit(request)) = &desktop.app.dialog else {
            return Err("Close bypassed the warning".into());
        };
        assert!(request.previous.is_none());
        let [first, second] = request.warnings.as_slice() else {
            return Err("Expected both tabs at risk".into());
        };
        assert!(first.0.ends_with("-001") && first.1 == CloseWarning::Changed);
        assert!(second.0.ends_with("-002") && second.1 == CloseWarning::NeverExported);
    }
    let tree = app_frame(&desktop.ctx, &mut desktop.app, Vec::new())?;
    assert_eq!(tree.focus, button(&tree, "Keep Editing")?.0);
    desktop.press(Key::Escape)?;
    assert!(desktop.app.dialog.is_none());
    assert_eq!(desktop.app.active_token(), active);
    assert_eq!(
        desktop.app.tabs.first().ok_or("Lost archive")?.draft.notes,
        "New archive notes"
    );
    assert_eq!(desktop.draft()?.notes, "New second notes");
    assert!(desktop.close_requested()?);
    desktop.press(Key::Enter)?;
    assert!(desktop.app.dialog.is_none());
    assert!(!desktop.app.quit_approved);
    assert!(desktop.close_requested()?);
    desktop.click_button("Discard and Quit")?;
    assert!(desktop.app.quit_approved);
    assert!(!desktop.close_requested()?);
    assert!(desktop.app.dialog.is_none());
    Ok(())
}

#[test]
fn quit_guards_workers_failures_and_newer_edits() -> Result<()> {
    let mut desktop = Desktop::new()?;
    desktop.enable_frames();
    let (worker, sender) = Worker::pending();
    desktop.app.worker = worker;
    assert!(desktop.close_requested()?);
    assert!(desktop.app.dialog.is_none());
    drop(sender);
    assert!(desktop.close_requested()?);
    desktop.press(Key::Escape)?;
    assert!(matches!(
        desktop.app.dialog,
        Some(Dialog::Notice("Export stopped", _))
    ));
    desktop.app.dialog = None;
    let path = desktop.source.join(format!("{}.0", desktop.draft()?.title));
    let moved = desktop.source.join("unavailable");
    fs::rename(&path, &moved)?;
    assert!(desktop.export(Mode::Combined).is_err());
    assert!(desktop.close_requested()?);
    desktop.press(Key::Escape)?;
    assert!(matches!(desktop.app.dialog, Some(Dialog::Notice(..))));
    desktop.app.dialog = None;
    fs::rename(moved, path)?;
    desktop.app.mode = Mode::WordPress;
    desktop.app.export_active(&desktop.ctx);
    desktop.edit(|draft| "Newer edit".clone_into(&mut draft.notes))?;
    desktop.poll()?;
    desktop.poll()?;
    assert!(desktop.close_requested()?);
    assert!(
        matches!(&desktop.app.dialog, Some(Dialog::Quit(quit)) if quit.warnings.iter().any(|(_, w)| *w == CloseWarning::Changed))
    );
    Ok(())
}

#[test]
fn quit_keeps_retry_and_never_bypasses_a_failed_metadata_flush() -> Result<()> {
    let mut desktop = Desktop::new()?;
    desktop.enable_frames();
    let blocked = desktop.folder.join(super::bccsu::DATA);
    fs::write(&blocked, b"synthetic staging blocker")?;
    assert!(desktop.export(Mode::Combined).is_err());
    assert!(matches!(desktop.app.dialog, Some(Dialog::Partial(..))));
    assert!(desktop.close_requested()?);
    desktop.press(Key::Escape)?;
    assert!(
        matches!(&desktop.app.dialog, Some(Dialog::Partial(_, plan, _)) if plan.completed.wordpress.is_some())
    );
    let samples = desktop.app.store.data_folder().join("samples");
    let preserved = desktop.root.path().join("preserved");
    fs::rename(&samples, &preserved)?;
    desktop.edit(|draft| draft.intake.mail_in = true)?;
    assert!(desktop.close_requested()?);
    assert!(matches!(&desktop.app.dialog, Some(Dialog::Quit(quit)) if quit.error.is_some()));
    desktop.click_button("Discard and Quit")?;
    assert!(!desktop.app.quit_approved);
    assert!(matches!(&desktop.app.dialog, Some(Dialog::Quit(quit)) if quit.error.is_some()));
    fs::rename(preserved, samples)?;
    desktop.press(Key::Escape)?;
    fs::rename(blocked, desktop.root.path().join("unblocked"))?;
    desktop.click_button("Retry")?;
    desktop.poll()?;
    assert!(desktop.app.completion.is_some());
    assert_eq!(desktop.warning()?, CloseWarning::Changed);
    Ok(())
}

#[test]
fn explicitly_closed_partial_can_be_completed_by_a_separate_export() -> Result<()> {
    let mut desktop = Desktop::new()?;
    desktop.enable_frames();
    desktop.edit(|draft| draft.intake.mail_in = true)?;
    let blocked = desktop.folder.join(super::bccsu::DATA);
    fs::write(&blocked, b"synthetic staging blocker")?;
    assert!(desktop.export(Mode::Combined).is_err());
    let zip = fs::read(desktop.file("zip"))?;
    desktop.click_button("Close")?;
    assert!(desktop.app.dialog.is_none());
    assert!(desktop.warning().is_ok());
    fs::rename(blocked, desktop.root.path().join("unblocked"))?;
    desktop.export(Mode::Bccsu)?;
    assert_eq!(fs::read(desktop.file("zip"))?, zip);
    assert!(
        desktop
            .app
            .tabs
            .last()
            .and_then(Tab::close_warning)
            .is_none()
    );
    Ok(())
}

#[test]
fn cancelling_a_correction_or_switching_folders_invalidates_review() -> Result<()> {
    let mut desktop = Desktop::new()?;
    desktop.enable_frames();
    desktop.export(Mode::Combined)?;
    let original = fs::read(desktop.csv())?;
    let zip = fs::read(desktop.file("zip"))?;
    desktop.edit(|draft| draft.intake.flag_for_review = true)?;
    desktop.app.export_active(&desktop.ctx);
    desktop.poll()?;
    assert!(matches!(
        desktop.app.dialog,
        Some(Dialog::ConfirmPrepared(..))
    ));
    desktop.click_button("Cancel")?;
    assert!(desktop.app.dialog.is_none());
    assert_eq!(desktop.warning()?, CloseWarning::Changed);

    let next = desktop.root.path().join("different");
    fs::create_dir(&next)?;
    let mut prepared = desktop.prepare(Mode::Combined, &mut [desktop.draft()?.clone()])?;
    prepared.1.review.clear();
    let mut settings = desktop.app.book.settings.clone();
    assert!(settings.select_folder(next.clone(), desktop.day, desktop.day));
    desktop.app.apply_settings(settings)?;
    desktop.app.write_plan(&desktop.ctx, prepared.0, prepared.1);
    assert!(!desktop.app.worker.busy());
    assert!(fs::read_dir(next)?.next().is_none());
    assert_eq!(fs::read(desktop.csv())?, original);
    assert_eq!(fs::read(desktop.file("zip"))?, zip);
    Ok(())
}
