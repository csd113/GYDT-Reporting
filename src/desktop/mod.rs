mod archive;
mod bccsu;
#[cfg(all(target_os = "windows", target_env = "msvc"))]
mod camera_helper;
mod export;
mod model;
mod saved;
mod store;
mod ui;
mod updates;
#[cfg(target_os = "windows")]
mod webcam;
#[cfg(target_os = "windows")]
mod windows;

#[cfg(test)]
mod tests;

use std::{
    fmt::Write as _,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};

use eframe::egui::{self, Context};
use gydt_results_compiler::{Profile, WriteError};
use jiff::{Timestamp, civil::Date, tz::TimeZone};

use self::{
    export::{Event, Job, Plan, Selection, Worker},
    model::{Draft, PhotoCopy, Result, Site, parse_visit, valid_date},
    store::{Book, Record, Sequence, Settings, Store},
};

pub const APP_NAME: &str = "GYDT Sample Reporting";
#[cfg(target_os = "macos")]
const REPORTING_SIZE: [f32; 2] = [1136.0, 823.0];
#[cfg(target_os = "macos")]
const SETTINGS_SIZE: [f32; 2] = [1136.0, 553.0];
const SAVE_DELAY: Duration = Duration::from_millis(280);

pub fn run() -> Result<()> {
    let profile = Arc::new(Profile::embedded()?);
    let store = Store::open(&profile)?;
    let book = store.book(&profile)?;
    let records = store.records()?;
    let orbit = ui::orbit()?;
    let viewport = egui::ViewportBuilder::default()
        .with_drag_and_drop(true)
        .with_icon(orbit.clone());
    #[cfg(target_os = "windows")]
    let viewport = viewport
        .with_inner_size(windows::REPORTING_SIZE)
        .with_min_inner_size([620.0, 340.0])
        .with_resizable(true);
    #[cfg(target_os = "macos")]
    let viewport = viewport
        .with_inner_size(REPORTING_SIZE)
        .with_resizable(false)
        .with_fullsize_content_view(true)
        .with_titlebar_shown(false)
        .with_title_shown(false);
    let options = eframe::NativeOptions {
        viewport,
        centered: true,
        ..Default::default()
    };
    eframe::run_native(
        APP_NAME,
        options,
        Box::new(move |cc| {
            ui::configure(&cc.egui_ctx);
            #[cfg(target_os = "windows")]
            if let Some(window) = cc.winit_window()
                && let Ok(icon) =
                    winit::window::Icon::from_rgba(orbit.rgba.clone(), orbit.width, orbit.height)
            {
                use winit::platform::windows::WindowExtWindows as _;
                window.set_taskbar_icon(Some(icon));
            }
            #[cfg(target_os = "macos")]
            cc.egui_ctx
                .send_viewport_cmd(egui::ViewportCommand::SetTheme(egui::SystemTheme::Light));
            let mut app = App::new(&cc.egui_ctx, store, book, records, profile, &orbit);
            app.updates = updates::Notice::start(&cc.egui_ctx);
            Ok(Box::new(app))
        }),
    )
    .map_err(|error| error.to_string().into())
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum TabOrigin {
    Proposed,
    SameVisit,
    Recorded,
    Archive,
}

impl TabOrigin {
    const fn is_provisional(self) -> bool {
        matches!(self, Self::Proposed | Self::SameVisit)
    }
}

struct Tab {
    token: u64,
    revision: u64,
    saved: saved::Saved,
    draft: Draft,
    origin: TabOrigin,
    missing: bool,
    changed: Option<Instant>,
    thumbnail: Option<egui::TextureHandle>,
    #[cfg(target_os = "windows")]
    dropped_source: Option<PathBuf>,
    contact_source: Option<ContactSource>,
}

#[derive(Clone, Copy, Eq, PartialEq)]
struct VisitKey {
    site: Site,
    day: Date,
    visit: u32,
}

impl VisitKey {
    fn of(draft: &Draft) -> Option<Self> {
        Some(Self {
            site: draft.site,
            day: valid_date(&draft.analysis_date)?,
            visit: parse_visit(&draft.visit)?,
        })
    }
}

#[derive(Clone, Copy)]
struct ContactSource {
    id: uuid::Uuid,
    visit: VisitKey,
}

struct VisitDefaults<'a> {
    source: ContactSource,
    mail_in: bool,
    purchase_city: Option<&'a str>,
}

impl Tab {
    fn new(ctx: &Context, token: u64, draft: Draft, origin: TabOrigin) -> Self {
        let thumbnail = draft
            .photo
            .as_ref()
            .and_then(|photo| ui::thumbnail(ctx, photo));
        Self {
            token,
            revision: 0,
            saved: if origin == TabOrigin::Archive || draft.exported {
                saved::Saved::reopened(&draft)
            } else if origin.is_provisional() {
                saved::Saved::started(&draft, origin == TabOrigin::SameVisit)
            } else {
                saved::Saved::default()
            },
            draft,
            origin,
            missing: false,
            changed: None,
            thumbnail,
            #[cfg(target_os = "windows")]
            dropped_source: None,
            contact_source: None,
        }
    }

    fn edit(&mut self) {
        self.revision = self.revision.wrapping_add(1);
        self.schedule_save();
    }

    fn has_entry_data(&self) -> bool {
        // Inherited visit defaults alone don't start a new sample.
        (self.origin != TabOrigin::SameVisit || self.revision != 0) && self.draft.has_entry_data()
    }

    fn close_warning(&self) -> Option<CloseWarning> {
        let reverted = || {
            self.saved
                .matches_form(&self.draft, self.contact_source.is_some())
        };
        match self.saved.revision {
            None if self.revision == 0 => {
                self.has_entry_data().then_some(CloseWarning::NeverExported)
            }
            None => (!reverted()).then_some(CloseWarning::NeverExported),
            Some(revision) if revision != self.revision && !reverted() => {
                Some(CloseWarning::Changed)
            }
            Some(_) => self.saved.omissions(&self.draft).map(CloseWarning::Omitted),
        }
    }

    fn schedule_save(&mut self) {
        let save = match self.origin {
            TabOrigin::Proposed | TabOrigin::SameVisit => self.has_entry_data(),
            TabOrigin::Recorded => true,
            TabOrigin::Archive => false,
        };
        self.changed = save.then(Instant::now);
        self.missing &= self.draft.has_missing();
    }
}

#[derive(Debug, Eq, PartialEq)]
enum CloseWarning {
    NeverExported,
    Changed,
    Omitted(String),
}

impl CloseWarning {
    fn message(&self) -> &str {
        match self {
            Self::NeverExported => "This sample hasn’t been exported.",
            Self::Changed => "This sample has changes that haven’t been exported.",
            Self::Omitted(message) => message,
        }
    }
}

struct DiscardTab {
    token: u64,
    warning: CloseWarning,
    return_focus: Option<(u64, egui::Id)>,
    focus_default: bool,
}

struct Quit {
    warnings: Vec<(String, CloseWarning)>,
    // Keep a pending retry or export review alive behind the close prompt.
    previous: Option<Dialog>,
    return_focus: Option<(u64, egui::Id)>,
    focus_default: bool,
    error: Option<String>,
}

enum Dialog {
    ExportFolder,
    Package(String, Option<PathBuf>),
    LegacyRecovery(Box<bccsu::LegacyReview>),
    DiscardTab(DiscardTab),
    Quit(Box<Quit>),
    PhotoPrompt,
    ReplacePhoto(usize, PendingPhoto),
    PhotoOptions,
    ContactUnavailable(Selection),
    MissingSpectrum(Selection),
    #[cfg(target_os = "windows")]
    Webcam(Box<webcam::Preview>),
    Batch(Selection),
    ConfirmPrepared(Job, Box<Plan>),
    Overwrite(Job, Box<Plan>),
    Partial(Job, Box<Plan>, String),
    Notice(&'static str, String),
}

impl Dialog {
    fn pending_export(&self) -> Option<&Plan> {
        match self {
            Self::Partial(_, plan, _)
            | Self::Overwrite(_, plan)
            | Self::ConfirmPrepared(_, plan) => Some(plan),
            _ => None,
        }
    }
}

struct PendingPhoto {
    copy: PhotoCopy,
    #[cfg(target_os = "windows")]
    rename_from: Option<PathBuf>,
}

struct Completion {
    mode: export::Mode,
    folder: PathBuf,
    files: Vec<PathBuf>,
    warning: Option<String>,
    omissions: Vec<String>,
    #[cfg(target_os = "windows")]
    renames: Vec<windows::PhotoRename>,
}

struct SettingsPane {
    original: Settings,
    draft: Settings,
    error: Option<String>,
    section: ui::SettingsSection,
    jump: Option<ui::SettingsSection>,
    #[cfg(target_os = "windows")]
    cameras: webcam::SettingsCameras,
}

struct App {
    store: Store,
    book: Book,
    records: Vec<Record>,
    profile: Arc<Profile>,
    options: Vec<ui::SubstanceChoice>,
    orbit: egui::TextureHandle,
    sequence: Sequence,
    tabs: Vec<Tab>,
    next_tab_token: u64,
    tab_view: Option<(u64, f32)>,
    updates: updates::Notice,
    active: Option<usize>,
    dialog: Option<Dialog>,
    quit_approved: bool,
    settings: Option<SettingsPane>,
    show_settings: bool,
    worker: Worker,
    mode: export::Mode,
    export_click: Option<export::Click>,
    pending_batch: Option<Selection>,
    completion: Option<Completion>,
    status: Option<String>,
    save_error: Option<String>,
    history_pending: bool,
    folder_prompt_day: Option<Date>,
    deferred_photo_prompt: Option<u64>,
    next_folder_check: Option<(Date, Instant)>,
    #[cfg(target_os = "windows")]
    last_work_area: Option<[i32; 4]>,
}

impl App {
    fn new(
        ctx: &Context,
        store: Store,
        book: Book,
        records: Vec<Record>,
        profile: Arc<Profile>,
        orbit: &egui::IconData,
    ) -> Self {
        let pixels = egui::ColorImage::from_rgba_unmultiplied(
            [orbit.width as usize, orbit.height as usize],
            &orbit.rgba,
        );
        let mut app = Self {
            store,
            book,
            records,
            options: ui::substances(profile.catalogue()),
            profile,
            orbit: ctx.load_texture("Indigo Orbit", pixels, egui::TextureOptions::LINEAR),
            sequence: Sequence::default(),
            tabs: Vec::new(),
            next_tab_token: 0,
            tab_view: None,
            updates: updates::Notice::default(),
            active: None,
            dialog: None,
            quit_approved: false,
            settings: None,
            show_settings: false,
            worker: Worker::default(),
            mode: export::Mode::default(),
            export_click: None,
            pending_batch: None,
            completion: None,
            status: None,
            save_error: None,
            history_pending: false,
            folder_prompt_day: None,
            deferred_photo_prompt: None,
            next_folder_check: None,
            #[cfg(target_os = "windows")]
            last_work_area: None,
        };
        app.rescan();
        app.new_tab(ctx, false);
        if let Ok(day) = analysis_day()
            && app.book.settings.today_folder(day).is_none()
            && matches!(app.dialog, Some(Dialog::PhotoPrompt))
        {
            app.deferred_photo_prompt = app
                .active
                .and_then(|index| app.tabs.get(index))
                .map(|tab| tab.token);
            app.ask_for_daily_folder(day);
        }
        app
    }

    fn ask_for_daily_folder(&mut self, day: Date) {
        self.folder_prompt_day = Some(day);
        self.dialog = Some(Dialog::ExportFolder);
    }

    fn tick_daily_folder(&mut self, ctx: &Context) {
        let now = Timestamp::now();
        let Ok(zone) = TimeZone::get("America/Vancouver") else {
            return;
        };
        let today = now.to_zoned_datetime(zone.clone()).date();
        if let Ok(tomorrow) = today.tomorrow()
            && let Ok(midnight) = tomorrow.to_zoned_datetime(zone)
        {
            let until = midnight.timestamp().as_second() - now.as_second();
            // Recheck sooner occasionally to cover system clock corrections.
            let seconds = u64::try_from(until).unwrap_or(1).clamp(1, 60);
            ctx.request_repaint_after(Duration::from_secs(seconds));
        }
        if self.dialog.is_none() && !self.show_settings && !self.worker.busy() {
            let monotonic = Instant::now();
            if self
                .next_folder_check
                .is_none_or(|(day, deadline)| today != day || monotonic >= deadline)
            {
                self.next_folder_check = Some((today, monotonic + Duration::from_secs(60)));
                if self.folder_prompt_day != Some(today)
                    && self.book.settings.today_folder(today).is_none()
                {
                    self.ask_for_daily_folder(today);
                    return;
                }
            }
            if let Some(token) = self.deferred_photo_prompt.take()
                && self
                    .active
                    .and_then(|index| self.tabs.get(index))
                    .is_some_and(|tab| tab.token == token && tab.draft.photo.is_none())
            {
                self.dialog = Some(Dialog::PhotoPrompt);
            }
        }
    }

    fn rescan(&mut self) {
        let today = analysis_day()
            .ok()
            .and_then(|day| self.book.settings.today_folder(day));
        self.sequence.scan(today);
    }

    fn new_tab(&mut self, ctx: &Context, same_visit: bool) {
        if let Err(error) = self.create_tab(ctx, same_visit) {
            self.notice("Can't open a new sample", error.to_string());
        }
    }

    fn contact_source_index(&self, index: usize) -> Option<usize> {
        let tab = self.tabs.get(index)?;
        let contact = tab.contact_source?;
        if VisitKey::of(&tab.draft) != Some(contact.visit) {
            return None;
        }
        let mut sources = self.tabs.iter().enumerate().filter(|(candidate, tab)| {
            *candidate != index
                && tab.origin != TabOrigin::Archive
                && tab.contact_source.is_none()
                && tab.draft.id == contact.id
                && VisitKey::of(&tab.draft) == Some(contact.visit)
        });
        let (source, _) = sources.next()?;
        sources.next().is_none().then_some(source)
    }

    fn visit_recipient(&self, index: usize) -> Option<(model::Channel, &str)> {
        let tab = self.tabs.get(index)?;
        let source = if tab.contact_source.is_some() {
            self.tabs.get(self.contact_source_index(index)?)?
        } else {
            tab
        };
        Some((source.draft.channel, source.draft.address.trim()))
    }

    fn active_intake(&self, day: Date) -> Option<VisitDefaults<'_>> {
        let index = self.active?;
        let tab = self.tabs.get(index)?;
        let visit = VisitKey::of(&tab.draft)?;
        if tab.origin == TabOrigin::Archive || visit.day != day {
            return None;
        }
        let first = if tab.contact_source.is_some() {
            self.tabs.get(self.contact_source_index(index)?)?
        } else if !tab.origin.is_provisional() {
            tab
        } else {
            return None;
        };
        Some(VisitDefaults {
            source: ContactSource {
                id: first.draft.id,
                visit,
            },
            mail_in: tab.draft.intake.mail_in,
            purchase_city: first.draft.purchase_city.as_deref(),
        })
    }

    fn export_drafts(
        &self,
        selection: &Selection,
    ) -> std::result::Result<Vec<Draft>, &'static str> {
        selection.tabs.iter().map(|&token| {
            let index = self.tab_index(token).ok_or("Open the sample again before exporting.")?;
            let tab = self.tabs.get(index).ok_or("Open the sample again before exporting.")?;
            let mut draft = tab.draft.clone();
            if tab.contact_source.is_some() && !selection.skip_draft && selection.mode != export::Mode::Bccsu {
                let source = self.contact_source_index(index).and_then(|source| self.tabs.get(source))
                    .ok_or("The first sample is closed or its visit has changed. Open it to use its contact, detach this sample to enter contact details, or skip the client draft.")?;
                draft.channel = source.draft.channel;
                draft.address.clone_from(&source.draft.address);
            }
            Ok(draft)
        }).collect()
    }

    fn create_tab(&mut self, ctx: &Context, same_visit: bool) -> Result<()> {
        self.flush(true)?;
        let day = analysis_day()?;
        self.rescan();
        let (mut draft, origin, source) = if same_visit {
            let defaults = self
                .active_intake(day)
                .ok_or("Open a started sample from today's intake first.")?;
            let mut draft = Draft::fresh(defaults.source.visit.site, day)?;
            draft.visit = defaults.source.visit.visit.to_string();
            draft.intake.mail_in = defaults.mail_in;
            draft.purchase_city = defaults.purchase_city.map(str::to_owned);
            (draft, TabOrigin::SameVisit, Some(defaults.source))
        } else {
            let site = self.book.settings.site;
            let mut draft = Draft::fresh(site, day)?;
            draft.suggest_visit(self.book.proposed_visit(site, day, &self.records)?);
            (draft, TabOrigin::Proposed, None)
        };
        self.suggest_title(&mut draft);
        self.push_tab(ctx, draft, origin);
        if let Some(tab) = self.tabs.last_mut() {
            tab.contact_source = source;
        }
        self.dialog = Some(Dialog::PhotoPrompt);
        Ok(())
    }

    fn suggest_title(&self, draft: &mut Draft) {
        let title = valid_date(&draft.analysis_date)
            .and_then(|day| {
                let prefix = self.book.settings.prefix(draft.site, day);
                let open_titles = self
                    .tabs
                    .iter()
                    .filter(|tab| tab.draft.id != draft.id)
                    .map(|tab| tab.draft.title.as_str());
                self.sequence
                    .next(&prefix, &self.book, &self.records, open_titles)
            })
            .unwrap_or_default();
        draft.title.clone_from(&title);
        draft.suggested_title = Some(title);
    }

    fn refill_titles(&mut self) {
        for index in 0..self.tabs.len() {
            let Some(tab) = self.tabs.get(index) else {
                continue;
            };
            if tab.draft.exported
                || tab.draft.suggested_title.as_deref() != Some(&tab.draft.title)
                || (!tab.draft.title.is_empty() && (tab.revision != 0 || tab.has_entry_data()))
            {
                continue;
            }
            let mut draft = tab.draft.clone();
            self.suggest_title(&mut draft);
            if let Some(tab) = self.tabs.get_mut(index)
                && tab.draft != draft
            {
                tab.draft = draft;
                // A proposed number is not an edit made by the operator.
                tab.schedule_save();
            }
        }
    }

    fn switch_site(&mut self, index: usize, prior: Site) -> Result<()> {
        let Some(tab) = self.tabs.get(index) else {
            return Ok(());
        };
        let mut draft = tab.draft.clone();
        let repeat = tab.origin == TabOrigin::SameVisit;
        self.rescan();
        if !draft.exported
            && let Some(day) = valid_date(&draft.analysis_date)
        {
            if draft.suggested_title.is_some()
                && self.book.settings.prefix(prior, day)
                    != self.book.settings.prefix(draft.site, day)
            {
                self.suggest_title(&mut draft);
            }
            if repeat || draft.suggested_visit.is_some() {
                let visit = self.visit_for(&draft, day)?;
                draft.suggest_visit(visit);
            }
        }
        if let Some(tab) = self.tabs.get_mut(index) {
            tab.draft = draft;
            if repeat {
                tab.origin = TabOrigin::Proposed;
            }
            tab.edit();
        }
        Ok(())
    }

    fn visit_for(&self, draft: &Draft, day: Date) -> Result<u32> {
        draft.claimed_visit(draft.site).map_or_else(
            || self.book.proposed_visit(draft.site, day, &self.records),
            Ok,
        )
    }

    fn push_tab(&mut self, ctx: &Context, draft: Draft, origin: TabOrigin) {
        if origin == TabOrigin::Archive {
            self.sequence.observe_published(&draft.title);
        }
        self.tabs
            .push(Tab::new(ctx, self.next_tab_token, draft, origin));
        self.next_tab_token = self.next_tab_token.wrapping_add(1);
        self.select_tab(ctx, self.tabs.len() - 1);
    }

    fn select_tab(&mut self, ctx: &Context, index: usize) {
        self.active = Some(index);
        self.show_settings = false;
        self.completion = None;
        self.status = None;
        // A tab's text edit focus should never carry over to another record.
        ctx.memory_mut(|memory| {
            if let Some(id) = memory.focused() {
                memory.surrender_focus(id);
            }
        });
    }

    fn tab_index(&self, token: u64) -> Option<usize> {
        self.tabs.iter().position(|tab| tab.token == token)
    }

    fn active_token(&self) -> Option<u64> {
        self.active
            .and_then(|index| self.tabs.get(index))
            .map(|tab| tab.token)
    }

    fn close_tab(&mut self, ctx: &Context, index: usize) {
        if self.worker.busy() || self.dialog.is_some() {
            return;
        }
        let Some(tab) = self.tabs.get(index) else {
            return;
        };
        let token = tab.token;
        if let Some(warning) = tab.close_warning() {
            self.dialog = Some(Dialog::DiscardTab(DiscardTab {
                token,
                warning,
                return_focus: self.take_focus(ctx),
                focus_default: true,
            }));
        } else {
            self.discard_tab(ctx, token);
        }
    }

    fn take_focus(&self, ctx: &Context) -> Option<(u64, egui::Id)> {
        let tab = self.active_token()?;
        ctx.memory_mut(|memory| {
            let prior = memory.focused()?;
            memory.surrender_focus(prior);
            Some((tab, prior))
        })
    }

    fn keep_editing(&self, ctx: &Context, prior: Option<(u64, egui::Id)>) {
        if let Some((tab, focus)) = prior
            && self.active_token() == Some(tab)
        {
            ctx.memory_mut(|memory| memory.request_focus(focus));
        }
    }

    fn request_quit(&mut self, ctx: &Context) {
        if self.worker.busy() || matches!(self.dialog, Some(Dialog::Quit(_))) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            return;
        }
        let error = self.flush(true).err().map(|error| error.to_string());
        let warnings = self
            .tabs
            .iter()
            .filter_map(|tab| {
                tab.close_warning()
                    .map(|warning| (tab.draft.tab_label().to_owned(), warning))
            })
            .collect::<Vec<_>>();
        if warnings.is_empty()
            && error.is_none()
            && self
                .dialog
                .as_ref()
                .and_then(Dialog::pending_export)
                .is_none()
        {
            return;
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        self.dialog = Some(Dialog::Quit(Box::new(Quit {
            warnings,
            previous: self.dialog.take(),
            return_focus: self.take_focus(ctx),
            focus_default: true,
            error,
        })));
        ctx.request_repaint();
    }

    fn approve_quit(&mut self, ctx: &Context, mut request: Box<Quit>) {
        if let Err(error) = self.flush(true) {
            request.error = Some(error.to_string());
            request.focus_default = true;
            self.dialog = Some(Dialog::Quit(request));
            return;
        }
        self.quit_approved = true;
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    fn discard_tab(&mut self, ctx: &Context, token: u64) {
        let Some(index) = self.tab_index(token) else {
            return;
        };
        if let Err(error) = self.flush(true) {
            self.notice("Can't save the sample", error.to_string());
            return;
        }
        self.tabs.remove(index);
        if self.active == Some(index) {
            if self.tabs.is_empty() {
                self.active = None;
                self.completion = None;
            } else {
                self.select_tab(ctx, index.min(self.tabs.len() - 1));
            }
        } else if let Some(active) = self.active
            && active > index
        {
            self.active = Some(active - 1);
        }
    }

    fn persist(&mut self, draft: &Draft) -> Result<()> {
        let updated = Record::from_draft(draft, &self.book);
        self.store.save_record(&updated)?;
        if let Some(record) = self.records.iter_mut().find(|record| record.id == draft.id) {
            *record = updated;
        } else {
            self.records.push(updated);
        }
        Ok(())
    }

    fn flush(&mut self, now: bool) -> Result<()> {
        if self.history_pending {
            self.store.save_book(&self.book)?;
            self.history_pending = false;
        }
        let mut saved = false;
        for index in 0..self.tabs.len() {
            if self
                .tabs
                .get(index)
                .and_then(|tab| tab.changed)
                .is_some_and(|since| now || since.elapsed() >= SAVE_DELAY)
            {
                self.save_tab(index, analysis_day()?)?;
                saved = true;
            }
        }
        if saved {
            self.refresh_proposed_visits();
        }
        self.save_error = None;
        Ok(())
    }

    fn save_tab(&mut self, index: usize, today: Date) -> Result<()> {
        let Some(tab) = self.tabs.get(index) else {
            return Ok(());
        };
        let mut draft = tab.draft.clone();
        let provisional = tab.origin.is_provisional();
        let new_day = provisional && valid_date(&draft.analysis_date) != Some(today);
        if new_day {
            if draft.collection_date == draft.analysis_date {
                draft.collection_date = today.to_string();
            }
            draft.analysis_date = today.to_string();
        }
        let suggest_visit =
            draft.suggested_visit.is_some() || (new_day && tab.origin == TabOrigin::SameVisit);
        if new_day && draft.suggested_title.is_some() {
            self.rescan();
            self.suggest_title(&mut draft);
        }
        if suggest_visit && let Some(day) = valid_date(&draft.analysis_date) {
            draft.suggest_visit(self.visit_for(&draft, day)?);
        }
        draft.claim_visit();
        self.persist(&draft)?;
        if let Some(tab) = self.tabs.get_mut(index) {
            tab.draft = draft;
            tab.origin = TabOrigin::Recorded;
            tab.changed = None;
        }
        Ok(())
    }

    fn refresh_proposed_visits(&mut self) {
        for tab in &mut self.tabs {
            if tab.origin == TabOrigin::Proposed
                && tab.draft.suggested_visit.is_some()
                && let Some(day) = valid_date(&tab.draft.analysis_date)
                && let Ok(visit) = self.book.proposed_visit(tab.draft.site, day, &self.records)
            {
                tab.draft.suggest_visit(visit);
            }
        }
    }

    fn notice(&mut self, title: &'static str, message: impl Into<String>) {
        self.dialog = Some(Dialog::Notice(title, message.into()));
    }

    fn open_settings(&mut self) {
        let saved = &self.book.settings;
        if let Some(settings) = &mut self.settings {
            settings.draft = saved.merge_edits(&settings.original, &settings.draft);
            settings.original = saved.clone();
        } else {
            self.settings = Some(SettingsPane {
                original: saved.clone(),
                draft: saved.clone(),
                error: None,
                section: ui::SettingsSection::Location,
                jump: None,
                #[cfg(target_os = "windows")]
                cameras: webcam::SettingsCameras::new(self.store.camera_settings_root().to_owned()),
            });
        }
        self.show_settings = true;
    }

    fn save_settings(&mut self) {
        let Some(settings) = &mut self.settings else {
            return;
        };
        let next = self
            .book
            .settings
            .merge_edits(&settings.original, &settings.draft);
        if !next.codes.iter().all(|code| Settings::valid_code(code)) {
            settings.error = Some("Enter exactly three digits for each location.".into());
            return;
        }
        match self.apply_settings(next) {
            Ok(()) => self.cancel_settings(),
            Err(error) => {
                if let Some(settings) = &mut self.settings {
                    settings.error = Some(error.to_string());
                }
            }
        }
    }

    fn cancel_settings(&mut self) {
        self.settings = None;
        self.show_settings = false;
    }

    fn apply_settings(&mut self, settings: Settings) -> Result<()> {
        let mut next = self.book.clone();
        next.settings = settings;
        self.store.save_book(&next)?;
        self.book = next;
        self.history_pending = false;
        self.rescan();
        self.refill_titles();
        self.status = None;
        Ok(())
    }

    fn choose_folder(&mut self, in_settings: bool) {
        let Ok(opened) = analysis_day() else {
            return;
        };
        let settings = self
            .settings
            .as_ref()
            .filter(|_| in_settings)
            .map_or(&self.book.settings, |settings| &settings.draft);
        let mut dialog = rfd::FileDialog::new().set_title("Choose today’s export folder");
        if let Some(parent) = settings.folder.as_deref().and_then(nearest_directory) {
            dialog = dialog.set_directory(parent);
        }
        let Some(folder) = dialog.pick_folder() else {
            return;
        };
        let Ok(finished) = analysis_day() else {
            return;
        };
        if opened != finished {
            self.ask_for_daily_folder(finished);
            return;
        }
        if in_settings {
            if let Some(settings) = &mut self.settings
                && !settings.draft.select_folder(folder, opened, finished)
            {
                settings.error = Some("Choose an existing readable export folder.".into());
            }
        } else {
            let mut next = self.book.settings.clone();
            if !next.select_folder(folder, opened, finished) {
                self.ask_for_daily_folder(finished);
            } else if let Err(error) = self.apply_settings(next) {
                self.notice("Can't save the export folder", error.to_string());
            }
        }
    }

    fn choose_opus_folder(&mut self) {
        let Some(settings) = &mut self.settings else {
            return;
        };
        let mut picker = rfd::FileDialog::new().set_title("Choose OPUS spectrum folder");
        if let Some(parent) = settings
            .draft
            .opus_folder
            .as_deref()
            .and_then(nearest_directory)
        {
            picker = picker.set_directory(parent);
        }
        if let Some(folder) = picker.pick_folder() {
            settings.draft.opus_folder = Some(folder);
        }
    }

    fn open_zip(&mut self, ctx: &Context, path: &Path) {
        match archive::reopen(path, &self.profile) {
            Ok(mut draft) => {
                self.dialog = None;
                let restored = self.restore_intake(path, &mut draft);
                self.push_tab(ctx, draft, TabOrigin::Archive);
                if let Err(error) = restored {
                    self.notice(
                        "Results ZIP opened without BCCSU intake",
                        format!("Review the original day before reporting to BCCSU. {error}"),
                    );
                }
            }
            Err(error) => self.notice("Can't open this ZIP", error.to_string()),
        }
    }

    fn restore_intake(&mut self, path: &Path, draft: &mut Draft) -> Result<()> {
        let known = self
            .book
            .history
            .iter()
            .filter(|record| record.id == draft.id)
            .find_map(|record| record.daily.as_ref());
        if let Some(reference) = known {
            let folder = &reference.folder;
            if bccsu::inspect(folder)?.restore(folder, draft)?.as_ref() != Some(reference) {
                return Err(
                    format!("Restore the original BCCSU day in {}.", folder.display()).into(),
                );
            }
        } else {
            let mut found = None;
            for folder in [path.parent(), self.book.settings.folder.as_deref()]
                .into_iter()
                .flatten()
            {
                found = bccsu::inspect(folder)?.restore(folder, draft)?;
                if found.is_some() {
                    break;
                }
            }
            if let Some(reference) = found {
                self.book.record_daily(draft, &reference);
                self.history_pending = true;
            }
        }
        Ok(())
    }

    fn choose_photo(&mut self, ctx: &Context) {
        if let Some(path) = rfd::FileDialog::new()
            .set_title("Attach sample photo (.jpg or .jpeg)")
            .add_filter(
                "JPG or JPEG photos (*.jpg, *.jpeg)",
                model::PHOTO_EXTENSIONS,
            )
            .pick_file()
        {
            self.add_photo(ctx, &path, false);
        }
    }

    fn add_photo(&mut self, ctx: &Context, path: &Path, dropped: bool) {
        #[cfg(not(target_os = "windows"))]
        let _ = dropped;
        let Some(index) = self.active else {
            self.notice(
                "Open a sample first",
                "Open a sample tab, then attach the JPEG to it.",
            );
            return;
        };
        let copy = match PhotoCopy::from_path(path) {
            Ok(copy) => copy,
            Err(error) => {
                self.notice(
                    "Can't attach this photo",
                    format!("Both .jpg and .jpeg are supported. {error}"),
                );
                return;
            }
        };
        let photo = PendingPhoto {
            copy,
            #[cfg(target_os = "windows")]
            rename_from: dropped.then(|| path.to_owned()),
        };
        if self
            .tabs
            .get(index)
            .is_some_and(|tab| tab.draft.photo.is_some())
        {
            self.dialog = Some(Dialog::ReplacePhoto(index, photo));
        } else {
            self.finish_photo(ctx, index, photo);
        }
    }

    #[cfg(target_os = "windows")]
    fn webcam_target(&self) -> Option<(usize, uuid::Uuid)> {
        let index = self.active?;
        let sample = self.tabs.get(index)?.draft.id;
        self.book.settings.webcam_enabled.then_some((index, sample))
    }

    #[cfg(target_os = "windows")]
    fn open_webcam(&mut self) {
        if let Some((_, sample)) = self.webcam_target() {
            self.dialog = Some(Dialog::Webcam(Box::new(webcam::Preview::new(
                sample,
                self.book.settings.webcam_camera.clone(),
                self.store.camera_settings_root().to_owned(),
            ))));
        }
    }

    #[cfg(target_os = "windows")]
    fn attach_webcam(&mut self, ctx: &Context, sample: uuid::Uuid, photo: PhotoCopy) {
        if let Some((index, active)) = self.webcam_target()
            && sample == active
        {
            self.set_photo(ctx, index, Some(photo));
        }
    }

    #[cfg(target_os = "windows")]
    fn remember_camera(&mut self, camera: &webcam::Camera) {
        if self.book.settings.webcam_camera.as_ref() != Some(&camera.id)
            || self.book.settings.webcam_camera_name.as_ref() != Some(&camera.name)
        {
            let mut next = self.book.clone();
            webcam::set_selection(&mut next.settings, camera);
            if self.store.save_book(&next).is_ok() {
                self.book = next;
            }
        }
    }

    fn finish_photo(&mut self, ctx: &Context, index: usize, pending: PendingPhoto) {
        self.dialog = None;
        self.set_photo(ctx, index, Some(pending.copy));
        #[cfg(target_os = "windows")]
        if let Some(tab) = self.tabs.get_mut(index) {
            tab.dropped_source = pending.rename_from;
        }
    }

    #[cfg(target_os = "windows")]
    fn rename_source(&mut self, token: u64) {
        let Some(completion) = &mut self.completion else {
            return;
        };
        let Some(index) = completion
            .renames
            .iter()
            .position(|rename| rename.token == token)
        else {
            return;
        };
        let rename = completion.renames.remove(index);
        if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.token == token)
            && let Err(error) = rename.apply(tab)
        {
            self.notice("Original photo unchanged", error.to_string());
        }
    }

    fn set_photo(&mut self, ctx: &Context, index: usize, photo: Option<PhotoCopy>) {
        if let Some(tab) = self.tabs.get_mut(index) {
            #[cfg(target_os = "windows")]
            {
                tab.dropped_source = None;
            }
            tab.thumbnail = photo.as_ref().and_then(|image| ui::thumbnail(ctx, image));
            tab.draft.photo = photo;
            tab.edit();
        }
        self.completion = None;
    }

    fn dropped(&mut self, ctx: &Context) {
        if matches!(self.dialog, Some(Dialog::DiscardTab(_) | Dialog::Quit(_))) {
            return;
        }
        let drop = ctx.input(|input| input.raw.dropped_files.clone());
        if drop.is_empty() || self.worker.busy() {
            return;
        }
        if matches!(
            self.dialog,
            Some(
                Dialog::Overwrite(..)
                    | Dialog::ConfirmPrepared(..)
                    | Dialog::Partial(..)
                    | Dialog::Batch(..)
            )
        ) {
            self.status = Some("Finish the open export dialog before dropping a file.".into());
            return;
        }
        if let [file] = drop.as_slice() {
            let path = file.path();
            let ext = path
                .extension()
                .and_then(|ext| ext.to_str())
                .unwrap_or_default();
            #[cfg(target_os = "windows")]
            if matches!(self.dialog, Some(Dialog::Webcam(_))) {
                if model::PHOTO_EXTENSIONS
                    .iter()
                    .any(|photo| ext.eq_ignore_ascii_case(photo))
                {
                    self.dialog = None;
                    self.add_photo(ctx, path, true);
                }
                return;
            }
            if ext.eq_ignore_ascii_case("zip") {
                self.open_zip(ctx, path);
                return;
            }
            if ext.eq_ignore_ascii_case("jpg") || ext.eq_ignore_ascii_case("jpeg") {
                self.add_photo(ctx, path, true);
                return;
            }
        }
        self.notice(
            "Choose one JPEG or ZIP",
            "Drop one sample JPEG or one exported sample ZIP at a time.",
        );
    }
}

fn analysis_day() -> Result<Date> {
    Ok(Timestamp::now()
        .to_zoned_datetime(TimeZone::get("America/Vancouver")?)
        .date())
}

fn nearest_directory(path: &Path) -> Option<&Path> {
    path.ancestors().find(|ancestor| ancestor.is_dir())
}

impl App {
    fn package_bccsu(&mut self) {
        let settings = &self.book.settings;
        let day = settings
            .folder_day
            .clone()
            .or_else(|| analysis_day().ok().map(|day| day.to_string()))
            .unwrap_or_default();
        self.dialog = Some(Dialog::Package(day, settings.folder.clone()));
    }

    fn batch_selection(&self) -> Selection {
        if let Some(selection) = &self.pending_batch {
            return selection.clone();
        }
        let active = self.active.and_then(|index| self.tabs.get(index));
        let visit = active
            .filter(|tab| tab.origin != TabOrigin::Archive)
            .and_then(|tab| VisitKey::of(&tab.draft));
        let recipient = self.active.and_then(|index| self.visit_recipient(index));
        let tabs = self
            .tabs
            .iter()
            .enumerate()
            .filter_map(|(index, tab)| {
                let same_visit = self.mode != export::Mode::Bccsu
                    && visit.is_some()
                    && tab.origin != TabOrigin::Archive
                    && VisitKey::of(&tab.draft) == visit
                    && recipient.is_some()
                    && self.visit_recipient(index) == recipient;
                (self.active == Some(index) || same_visit).then_some(tab.token)
            })
            .collect();
        Selection {
            tabs,
            mode: self.mode,
            skip_draft: false,
        }
    }

    fn export_active(&mut self, ctx: &Context) {
        let selection = self.batch_selection();
        if self.pending_batch.is_some() || selection.tabs.len() > 1 {
            self.dialog = Some(Dialog::Batch(selection));
            return;
        }
        if !selection.tabs.is_empty() {
            self.begin_export(ctx, selection);
        }
    }

    fn begin_export(&mut self, ctx: &Context, selection: Selection) {
        match export::Click::now() {
            Ok(click) => self.export_click = Some(click),
            Err(error) => {
                self.notice(
                    "Check the workstation clock and time zone",
                    error.to_string(),
                );
                return;
            }
        }
        self.resume_export(ctx, selection);
    }

    fn normalize_selection(&mut self, selection: &Selection) -> Option<usize> {
        let mut missing = None;
        for &token in &selection.tabs {
            if let Some(index) = self.tab_index(token)
                && let Some(tab) = self.tabs.get_mut(index)
            {
                let before = tab.draft.clone();
                tab.draft.normalize();
                if before != tab.draft {
                    tab.edit();
                }
                tab.missing = tab.draft.has_missing();
                if tab.missing {
                    missing.get_or_insert(index);
                }
            }
        }
        missing
    }

    fn reexport(&self, draft: &Draft) -> bool {
        let mut history = self
            .book
            .history
            .iter()
            .filter(|entry| entry.id == draft.id);
        if self.mode == export::Mode::Bccsu {
            history.any(|entry| entry.daily.is_some())
        } else {
            draft.exported || history.next().is_some()
        }
    }

    fn resume_export(&mut self, ctx: &Context, selection: Selection) {
        if self.pending_batch.is_some() || selection.tabs.len() > 1 {
            self.pending_batch = Some(selection.clone());
        }
        if selection
            .tabs
            .iter()
            .any(|&token| self.tab_index(token).is_none())
        {
            self.notice(
                "Selection changed",
                "A selected sample closed. Review the batch before exporting.",
            );
            return;
        }
        let Some(click) = self.export_click.clone() else {
            self.notice("Missing visit time", "Click Export again.");
            return;
        };
        if analysis_day().ok() != Some(click.day) {
            self.notice(
                "Export day changed",
                "Choose today's folder and click Export again.",
            );
            return;
        }
        if let Some(first) = self.normalize_selection(&selection) {
            self.select_tab(ctx, first);
            return;
        }
        if let Err(error) = self.flush(true) {
            self.notice("Can't save the sample", error.to_string());
            return;
        }
        let day = click.day;
        let Some(folder) = self.book.settings.today_folder(day).map(Path::to_owned) else {
            self.ask_for_daily_folder(day);
            return;
        };
        self.rescan();
        let Ok(drafts) = self.export_drafts(&selection) else {
            self.dialog = Some(Dialog::ContactUnavailable(selection));
            return;
        };
        if !selection.skip_draft
            && selection.mode != export::Mode::Bccsu
            && let Err(message) = export::batch_recipient(&drafts)
        {
            self.notice("Check the client draft", message);
            return;
        }
        self.prepare_selection(ctx, selection, click, folder, drafts);
    }

    fn prepare_selection(
        &mut self,
        ctx: &Context,
        selection: Selection,
        click: export::Click,
        folder: PathBuf,
        drafts: Vec<Draft>,
    ) {
        let opus_folder = match self.export_opus_folder(&drafts, &folder, selection.mode) {
            Ok(folder) => folder,
            Err(error) => {
                self.notice(
                    if selection.mode == export::Mode::WordPress {
                        "Check the OPUS folder"
                    } else {
                        "BCCSU export blocked by OPUS settings"
                    },
                    error,
                );
                return;
            }
        };
        if selection.mode != export::Mode::WordPress
            && drafts.iter().any(|draft| {
                draft.spectrum.as_ref().map_or_else(
                    || opus_folder.is_none(),
                    |original| original.choice == model::SpectrumChoice::Remove,
                )
            })
        {
            if selection.mode == export::Mode::Combined {
                self.dialog = Some(Dialog::MissingSpectrum(selection));
            } else {
                self.notice("BCCSU needs a spectrum", "Enable OPUS in Settings or keep the archived spectrum for each sample. No files were exported.");
            }
            return;
        }
        let Some(job) = self.export_job(selection) else {
            self.notice(
                "Can't prepare export",
                "Open the sample again before exporting.",
            );
            return;
        };
        self.status = None;
        if let Err(error) = self.worker.prepare(
            ctx,
            job,
            drafts,
            export::Destination {
                click,
                folder,
                app_data: Some(self.store.data_folder().to_owned()),
                use_webp: self.book.settings.use_webp,
                opus_folder,
            },
            self.book.history.clone(),
            self.profile.clone(),
        ) {
            self.notice("Can't prepare export", error.to_string());
        } else {
            self.completion = None;
        }
    }

    fn export_opus_folder(
        &self,
        drafts: &[Draft],
        folder: &Path,
        mode: export::Mode,
    ) -> std::result::Result<Option<PathBuf>, &'static str> {
        let resolved = folder
            .canonicalize()
            .map_err(|_| "Check the export folder.")?;
        if resolved
            .ancestors()
            .filter_map(Path::file_name)
            .any(|name| {
                [bccsu::DATA, bccsu::STATE]
                    .iter()
                    .any(|reserved| name.eq_ignore_ascii_case(std::ffi::OsStr::new(reserved)))
            })
        {
            return Err("Choose the day folder above bccsu-export-data.");
        }
        if mode != export::Mode::WordPress
            && let Some(source) = &self.book.settings.opus_folder
            && [folder.join(bccsu::DATA), folder.join(bccsu::STATE)]
                .iter()
                .any(|path| {
                    source == path || same_file::is_same_file(source, path).unwrap_or(false)
                })
        {
            return Err("Keep the instrument folder separate from BCCSU staging.");
        }
        let needs_source = drafts.iter().any(|draft| {
            draft
                .spectrum
                .as_ref()
                .is_none_or(|s| s.choice == model::SpectrumChoice::Replace)
        });
        if drafts.iter().any(|draft| {
            draft
                .spectrum
                .as_ref()
                .is_some_and(|s| s.choice == model::SpectrumChoice::Keep)
        }) && self
            .book
            .settings
            .opus_folder
            .as_ref()
            .is_some_and(|source| {
                source == folder || same_file::is_same_file(source, folder).unwrap_or(false)
            })
        {
            return Err(
                "Choose a separate export folder. The archived OPUS copy would be written to the configured source folder.",
            );
        }
        if self.book.settings.attach_opus && needs_source {
            self.book
                .settings
                .opus_folder
                .clone()
                .map(Some)
                .ok_or("Choose the OPUS spectrum folder in Settings, or turn off OPUS attachment.")
        } else {
            Ok(None)
        }
    }

    fn export_job(&self, selection: Selection) -> Option<Job> {
        let revisions = selection
            .tabs
            .iter()
            .map(|token| {
                self.tabs
                    .iter()
                    .find(|tab| tab.token == *token)
                    .map(|tab| tab.revision)
            })
            .collect::<Option<_>>()?;
        Some(Job {
            selection,
            revisions,
        })
    }

    fn show_overwrite_or_write(&mut self, ctx: &Context, job: Job, plan: Box<Plan>) {
        if plan.review_spectra || plan.approved.filenames().len() > 0 {
            self.dialog = Some(Dialog::Overwrite(job, plan));
        } else {
            self.write_plan(ctx, job, plan);
        }
    }

    fn write_plan(&mut self, ctx: &Context, job: Job, plan: Box<Plan>) {
        let Ok(day) = analysis_day() else {
            self.notice(
                "Can’t check today’s date",
                "Check the computer clock and try Export again.",
            );
            return;
        };
        if day != plan.click.day
            || self.book.settings.today_folder(day).is_none_or(|folder| {
                !same_file::is_same_file(folder, plan.folder()).unwrap_or(false)
            })
        {
            if plan.completed.any() {
                self.retry_blocked(job, plan, "The day or folder changed. Review the previous outputs before starting a new export.");
            } else {
                self.ask_for_daily_folder(day);
            }
            return;
        }
        if let Err(error) = self.worker.write(ctx, job, plan, self.profile.clone(), day) {
            self.notice("Can't start the export", error.to_string());
        }
    }

    fn retain_codes(&mut self, job: &Job, drafts: &[Draft]) {
        for ((token, revision), draft) in job.targets().zip(drafts) {
            if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.token == token)
                && tab.revision == revision
                && tab.draft.code_word != draft.code_word
            {
                tab.draft.code_word.clone_from(&draft.code_word);
                // This generated code is part of the worker's captured draft.
                tab.schedule_save();
            }
        }
    }

    fn handle_export(&mut self, ctx: &Context, event: Event) {
        match event {
            Event::Packaged(Ok(path)) => {
                self.rescan();
                self.refill_titles();
                self.notice(
                    "BCCSU package ready",
                    format!("Saved for manual upload at {}.", path.display()),
                );
            }
            Event::Packaged(Err(error)) => match error.downcast::<bccsu::LegacyReview>() {
                Ok(review) => self.dialog = Some(Dialog::LegacyRecovery(review)),
                Err(error) => self.notice("Can't package BCCSU data", error.to_string()),
            },
            Event::Isolated(Ok(path)) => {
                self.rescan();
                self.refill_titles();
                self.notice("Interrupted batch set aside", format!("The committed day is unchanged. Review the files in {} and re-enter any missing results before packaging.", path.display()));
            }
            Event::Isolated(Err(error)) => {
                self.notice("Can't set aside this batch", error.to_string());
            }
            Event::Prepared(job, drafts, result) => {
                self.retain_codes(&job, &drafts);
                if let Err(error) = self.flush(true) {
                    self.notice("Can't save the sample", error.to_string());
                    return;
                }
                match result {
                    Ok(prepared) if prepared.plan.review.is_empty() => {
                        self.show_overwrite_or_write(ctx, job, prepared.plan);
                    }
                    Ok(prepared) => {
                        self.dialog = Some(Dialog::ConfirmPrepared(job, prepared.plan));
                    }
                    Err(error) => self.notice(
                        match job.selection.mode {
                            export::Mode::Combined => "WordPress and BCCSU export stopped",
                            export::Mode::WordPress => "WordPress export stopped",
                            export::Mode::Bccsu => "BCCSU export stopped",
                        },
                        error.to_string(),
                    ),
                }
            }
            Event::Written(job, mut plan, Err(WriteError::Conflicts(snapshot))) => {
                plan.approved = snapshot;
                self.show_overwrite_or_write(ctx, job, plan);
            }
            Event::Written(job, plan, result) if plan.daily.is_some() => {
                self.finish_daily(job, plan, result);
            }
            Event::Written(_, plan, Err(error)) => {
                let mut message = export::write_error(&error);
                for draft in plan.published_drafts(export::written_before_error(&error)) {
                    self.record_incomplete_write(draft);
                }
                if self.history_pending
                    && let Err(error) = self.flush(true)
                {
                    use std::fmt::Write as _;
                    let _ = write!(
                        message,
                        "\nLocal export history still needs to be saved. {error}"
                    );
                }
                self.notice("Export incomplete", message);
            }
            Event::Written(job, plan, Ok(success)) => {
                let warning = success.cleanup_warning.map(|warning| warning.to_string());
                self.complete(&job, &plan, success.written, warning);
            }
            Event::RetryBlocked(job, plan, message) => self.retry_blocked(job, plan, &message),
            Event::Blocked(message) => self.notice("Export stopped", message),
        }
    }

    fn record_incomplete_write(&mut self, draft: &Draft) {
        // A partial replacement may already have overwritten the previous export.
        for tab in self.tabs.iter_mut().filter(|tab| tab.draft.id == draft.id) {
            tab.saved.invalidate_form();
        }
        self.book.add_history(draft);
        self.history_pending = true;
    }

    fn retry_blocked(&mut self, job: Job, mut plan: Box<Plan>, reason: &str) {
        let mut message = format!("{reason}\nPreviously saved files need review.");
        plan.verification_error = Some(reason.to_owned());
        plan.completed.describe(&mut message);
        self.dialog = Some(Dialog::Partial(job, plan, message));
    }

    // Closing a partial receipt ends the retry session. A later independent
    // export can complement verified fields, but the incomplete attempt
    // itself must never advance the saved revision.
    fn remember_partial(&mut self, job: &Job, plan: &Plan) {
        if plan.verification_error.is_some() {
            return;
        }
        let mode = match (&plan.completed.wordpress, &plan.completed.daily) {
            (Some(_), None) => export::Mode::WordPress,
            (None, Some(_)) => export::Mode::Bccsu,
            _ => return,
        };
        for ((token, revision), draft) in job.targets().zip(plan.drafts()) {
            if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.token == token) {
                tab.saved.capture(draft, mode, job.selection.skip_draft);
                if mode == export::Mode::Bccsu && tab.revision == revision {
                    tab.draft.archive_answers.clone_from(&draft.archive_answers);
                }
            }
        }
    }

    fn finish_daily(
        &mut self,
        job: Job,
        mut plan: Box<Plan>,
        wordpress: std::result::Result<gydt_results_compiler::WriteSuccess, WriteError>,
    ) {
        let wp_error = match wordpress {
            Ok(success) => {
                if plan.wordpress
                    && plan.preparation_error.is_none()
                    && plan.completed.wordpress.is_none()
                {
                    plan.retain_wordpress(success);
                }
                plan.preparation_error.as_deref().map(str::to_owned)
            }
            Err(error) => {
                for draft in plan.published_drafts(export::written_before_error(&error)) {
                    self.record_incomplete_write(draft);
                }
                Some(export::write_error(&error))
            }
        };
        let daily_error = match plan.daily_result.take() {
            Some(Ok(receipt)) => {
                if let Some(batch) = &plan.daily {
                    for draft in plan.drafts() {
                        self.book.record_daily(draft, &batch.reference);
                    }
                    self.history_pending = true;
                }
                plan.completed.daily = Some(receipt);
                None
            }
            Some(Err(error)) => Some(error.to_string()),
            None if plan.completed.daily.is_some() => None,
            None => Some("No BCCSU receipt. Check the daily files.".into()),
        };
        if plan.verification_error.is_none()
            && plan.completed.daily.is_some()
            && (!plan.wordpress || plan.completed.wordpress.is_some())
        {
            let warning = plan.completed.warning.take();
            self.complete(&job, &plan, plan.completed.files(), warning);
            return;
        }
        let mut message = String::new();
        if let Some(error) = &plan.verification_error {
            let _ = writeln!(message, "Could not verify both destinations. {error}");
        }
        if plan.wordpress {
            message.push_str(&wp_error.map_or_else(
                || "WordPress files saved.\n".into(),
                |e| format!("WordPress incomplete. {e}\n"),
            ));
        }
        message.push_str(&daily_error.map_or_else(
            || "BCCSU CSV and spectra saved.".into(),
            |e| format!("BCCSU incomplete. {e}"),
        ));
        if plan.completed.any() {
            plan.completed.describe(&mut message);
            for draft in plan.drafts() {
                self.record_incomplete_write(draft);
            }
            self.rescan();
        }
        if self.history_pending
            && let Err(error) = self.flush(true)
        {
            let _ = write!(
                message,
                "\nLocal export history still needs to be saved. {error}"
            );
        }
        if plan.preparation_error.is_some() {
            self.remember_partial(&job, &plan);
            message
                .push_str("\nCorrect the issue and re-export. Unchanged BCCSU rows will be kept.");
            self.notice("Export incomplete", message);
        } else if plan.completed.any() {
            self.dialog = Some(Dialog::Partial(job, plan, message));
        } else {
            self.notice("Export incomplete", message);
        }
    }

    fn complete(&mut self, job: &Job, plan: &Plan, files: Vec<PathBuf>, warning: Option<String>) {
        let mut omissions = Vec::new();
        #[cfg(target_os = "windows")]
        let mut renames = Vec::new();
        for ((token, revision), draft) in job.targets().zip(plan.drafts()) {
            self.book.add_history(draft);
            let already_saved = self.records.iter().any(|record| record.id == draft.id);
            if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.token == token) {
                tab.saved
                    .capture(draft, job.selection.mode, job.selection.skip_draft);
                if tab.revision == revision {
                    // The exported numbers are now fixed, including in the saved form.
                    tab.draft.suggested_title = None;
                    tab.draft.suggested_visit = None;
                }
                // The worker resolves linked recipients on a copy. Compare with the
                // local form only when it still corresponds to the completed write.
                tab.saved.complete(
                    revision,
                    (tab.revision == revision).then_some(&tab.draft),
                    tab.contact_source.is_some(),
                );
                if let Some(reason) = tab.close_warning() {
                    omissions.push(format!("{} · {}", tab.draft.tab_label(), reason.message()));
                }
                if tab.revision != revision {
                    continue;
                }
                #[cfg(target_os = "windows")]
                if job.selection.mode != export::Mode::Bccsu
                    && let Some(rename) = windows::PhotoRename::offered(tab, draft)
                {
                    renames.push(rename);
                }
                tab.draft.exported = true;
                if plan.daily.is_some() && tab.origin == TabOrigin::Archive {
                    tab.draft.archive_answers.clone_from(&draft.archive_answers);
                }
                if !already_saved && tab.origin != TabOrigin::Archive {
                    tab.origin = TabOrigin::Recorded;
                }
                tab.schedule_save();
            }
        }
        self.history_pending = true;
        if let Err(error) = self.flush(true) {
            self.save_error = Some(format!(
                "Files were written. Local history still needs to be saved. {error}"
            ));
        }
        self.rescan();
        self.pending_batch = None;
        self.completion = Some(Completion {
            mode: job.selection.mode,
            folder: plan.folder().to_owned(),
            files,
            warning,
            omissions,
            #[cfg(target_os = "windows")]
            renames,
        });
    }
}

impl App {
    fn frame_logic(&mut self, ctx: &Context) {
        if self.quit_approved {
            return;
        }
        #[cfg(target_os = "windows")]
        windows::fit_to_work_area(&mut self.last_work_area);
        #[cfg(target_os = "windows")]
        if matches!(self.dialog, Some(Dialog::Webcam(_)))
            && ctx.input(|input| input.viewport().minimized == Some(true))
        {
            self.dialog = None;
        }
        self.dropped(ctx);
        if let Some(event) = self.worker.poll() {
            self.handle_export(ctx, event);
        }
        self.tick_daily_folder(ctx);
        if self.show_settings
            && self.dialog.is_none()
            && !egui::Popup::is_any_open(ctx)
            && ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            self.cancel_settings();
        }
        if ctx.input(|input| input.viewport().close_requested()) {
            #[cfg(target_os = "windows")]
            if matches!(self.dialog, Some(Dialog::Webcam(_))) {
                self.dialog = None;
            }
            self.request_quit(ctx);
        } else if self.save_error.is_none()
            && let Err(error) = self.flush(false)
        {
            self.save_error = Some(format!("Local changes still need to be saved. {error}"));
        }
        if self.save_error.is_none() && self.tabs.iter().any(|tab| tab.changed.is_some()) {
            ctx.request_repaint_after(SAVE_DELAY);
        }
    }
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.frame_logic(ctx);
    }

    #[cfg(target_os = "macos")]
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        // Last best effort for shutdown outside the normal close flow.
        if let Err(error) = self.flush(true) {
            eprintln!("{APP_NAME}: Can't save pending local data on quit. {error}");
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
}
