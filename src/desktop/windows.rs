use std::os::windows::fs::MetadataExt as _;

use winsafe::{HWND, HwndPlace, POINT, RECT, SIZE, co};

// Keep normal text scaling. The Windows startup size is 75% of 1136 × 823.
pub(super) const REPORTING_SIZE: [f32; 2] = [852.0, 617.25];

fn edges(rect: RECT) -> [i32; 4] {
    [rect.left, rect.top, rect.right, rect.bottom]
}

pub(super) fn fit_to_work_area(last: &mut Option<[i32; 4]>) {
    let Some(window) = HWND::GetActiveWindow() else {
        return;
    };
    if window.GetWindowThreadProcessId().1 != std::process::id() {
        return;
    }
    let Ok(monitor) = window
        .MonitorFromWindow(co::MONITOR::DEFAULTTONEAREST)
        .GetMonitorInfo()
    else {
        return;
    };
    let work = edges(monitor.rcWork);
    if *last == Some(work) {
        return;
    }
    let Ok(bounds) = window.GetWindowRect() else {
        return;
    };
    let current = edges(bounds);
    let Some(fitted) = fit_outer_rect(current, work) else {
        return;
    };
    let [left, top, right, bottom] = fitted;
    if current == fitted
        || window
            .SetWindowPos(
                HwndPlace::None,
                POINT { x: left, y: top },
                SIZE {
                    cx: right - left,
                    cy: bottom - top,
                },
                co::SWP::NOZORDER | co::SWP::NOACTIVATE,
            )
            .is_ok()
    {
        *last = Some(work);
    }
}

fn fit_outer_rect(current: [i32; 4], work: [i32; 4]) -> Option<[i32; 4]> {
    let [left, top, right, bottom] = current;
    let [min_x, min_y, max_x, max_y] = work;
    let width = (right - left).min(max_x - min_x);
    let height = (bottom - top).min(max_y - min_y);
    if width <= 0 || height <= 0 {
        return None;
    }
    let x = left.clamp(min_x, max_x - width);
    let y = top.clamp(min_y, max_y - height);
    Some([x, y, x + width, y + height])
}

/// A single explicit action on the receipt for a successfully saved photo.
/// Neither the source path nor this permission survives the session.
pub(super) struct PhotoRename {
    pub(super) token: u64,
    pub(super) source: std::path::PathBuf,
    pub(super) name: String,
    revision: u64,
    id: uuid::Uuid,
}

impl PhotoRename {
    pub(super) fn offered(tab: &mut super::Tab, saved: &super::Draft) -> Option<Self> {
        if tab.origin == super::TabOrigin::Archive
            || tab.draft.id != saved.id
            || tab.draft.title != saved.title
            || tab.draft.photo != saved.photo
            || saved.photo.is_none()
        {
            return None;
        }
        let source = tab.dropped_source.take()?;
        let name = format!("{}.jpg", super::model::filename_stem(&saved.title));
        if source.file_name()? == name.as_str() {
            return None;
        }
        Some(Self {
            token: tab.token,
            source,
            name,
            revision: tab.revision,
            id: saved.id,
        })
    }

    pub(super) fn apply(self, tab: &mut super::Tab) -> super::model::Result<()> {
        if self.token != tab.token
            || self.revision != tab.revision
            || self.id != tab.draft.id
            || self.name != format!("{}.jpg", super::model::filename_stem(&tab.draft.title))
        {
            return Err("The sample or photo has changed since export.".into());
        }
        let photo = tab.draft.photo.as_mut().ok_or("The photo was removed.")?;
        let source = &self.source;
        let name = self.name;
        if source.symlink_metadata()?.file_attributes() & 0x400 != 0 {
            return Err("Choose a regular photo file without links.".into());
        }
        let current = super::archive::read_file(source, super::model::MAX_JPEG, "JPG/JPEG photo")
            .map_err(|error| format!("Cannot recheck the source photo. {error}"))?;
        if current != photo.bytes()? {
            return Err(
                "The source changed after selection. The source was left unchanged.".into(),
            );
        }
        let from = source.canonicalize()?;
        let to = from.with_file_name(&name);
        let source_text = from.to_str().ok_or("The original path cannot be read.")?;
        let target_text = to.to_str().ok_or("The destination path cannot be read.")?;
        winsafe::MoveFile(source_text, target_text).map_err(|error| {
            if matches!(error, co::ERROR::FILE_EXISTS | co::ERROR::ALREADY_EXISTS) {
                format!("{name} already exists. Neither original was overwritten.")
            } else {
                format!("Windows could not rename the original to {name}. {error}")
            }
        })?;
        photo.name = name;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::fit_outer_rect;

    #[test]
    fn windows_work_area_contains_decoration_and_excludes_taskbar() {
        for (current, work, expected) in [
            ([44, 20, 1330, 990], [0, 0, 1366, 720], [44, 0, 1330, 720]),
            (
                [220, 150, 1510, 1116],
                [0, 0, 1920, 1008],
                [220, 42, 1510, 1008],
            ),
            (
                [130, 220, 1210, 1028],
                [0, 52, 1920, 1080],
                [130, 220, 1210, 1028],
            ),
            (
                [-1400, 0, -40, 1000],
                [-1366, 0, -72, 712],
                [-1366, 0, -72, 712],
            ),
        ] {
            assert_eq!(fit_outer_rect(current, work), Some(expected));
        }
    }
}
