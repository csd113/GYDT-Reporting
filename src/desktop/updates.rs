use std::{sync::mpsc, thread, time::Duration};

use eframe::egui::{Align, Context, Layout, Ui};
use semver::Version;
use serde::Deserialize;

const LATEST: &str = "https://api.github.com/repos/csd113/GYDT-Reporting/releases/latest";
const RELEASES: &str = "https://github.com/csd113/GYDT-Reporting/releases";

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
}

fn newer_release() -> Option<Version> {
    let config = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(8)))
        .max_redirects(0)
        .build();
    let agent = ureq::Agent::new_with_config(config);
    let mut response = agent
        .get(LATEST)
        .header("User-Agent", "GYDT-Reporting")
        .header("Accept", "application/vnd.github+json")
        .call()
        .ok()?;
    if response.status().as_u16() != 200 {
        return None;
    }
    let bytes = response
        .body_mut()
        .with_config()
        .limit(256 * 1024)
        .read_to_vec()
        .ok()?;
    let release: Release = serde_json::from_slice(&bytes).ok()?;
    if release.draft || release.prerelease || release.tag_name.len() > 64 {
        return None;
    }
    let tag = release
        .tag_name
        .strip_prefix('v')
        .unwrap_or(&release.tag_name);
    let latest = Version::parse(tag).ok()?;
    let installed = Version::parse(env!("CARGO_PKG_VERSION")).ok()?;
    (latest.pre.is_empty() && latest.cmp_precedence(&installed).is_gt()).then_some(latest)
}

#[derive(Default)]
pub(super) struct Notice {
    pending: Option<mpsc::Receiver<Version>>,
    available: Option<Version>,
}

impl Notice {
    pub(super) fn start(ctx: &Context) -> Self {
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        let worker = thread::Builder::new()
            .name("release-notice".into())
            .spawn(move || {
                if let Some(version) = newer_release() {
                    let _ = tx.send(version);
                    ctx.request_repaint();
                }
            });
        Self {
            pending: worker.ok().map(|_| rx),
            available: None,
        }
    }

    pub(super) fn show(&mut self, ui: &mut Ui) {
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok(version) => {
                    self.available = Some(version);
                    self.pending = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => self.pending = None,
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        if let Some(version) = &self.available {
            let text = format!("Version {version} available");
            let label = if ui.available_width() < 310.0 || text.len() > 30 {
                "Update available"
            } else {
                &text
            };
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Dismiss").clicked() {
                    self.available = None;
                }
                ui.hyperlink_to(label, RELEASES).on_hover_text(&text);
            });
        }
    }
}
