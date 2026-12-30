# Release notes

## 1.1.3

**Install the WordPress importer 1.1.3 first, then update the desktop app.** Older importers and desktop apps may reject new Results ZIPs. The updated importer still accepts older ZIPs.

### Desktop app

- Review matching samples from the same visit before exporting. The picker shows the selected count, one Results ZIP per sample and whether you’ll get an individual or combined email or SMS draft.
- Choose **Resume…** after correcting a sample or selecting the daily folder. The original selection stays together through retries. Shared drafts require the same visit, contact method and address.
- Existing drafts stay in place. If the contents differ, the new draft gets a numbered filename on the receipt.

### WordPress importer

- Both WordPress-only and combined exports now carry At location or Mail-in, Alert recommended, Flag for review, Saved for confirmatory and the selected lab. BCCSU exports are unchanged.
- Reopening a ZIP preserves its recorded answers even when a daily row differs. Missing historical methods stay unverified until confirmed. Repeat imports preserve staff corrections.
- Contact details remain outside Results ZIPs. Verify downloads against `SHA256SUMS.txt` before installing.

## 1.1.2

### Desktop app

- Start with **WordPress only** and keep the chosen export destination for the session. Sample actions stay beside the tabs. Form controls and submission number sizing have been refined.
- New samples in the same visit take the first contact sample’s purchase city and the active sample’s Mail-in setting. Each can be edited independently. A new visit starts at Vancouver and At location.
- Shared email and text drafts require the same visit, contact method and address across all selected samples. If a recipient is missing or different, export separately or select **Skip client draft**.
- Receipts identify answers and contact details still unsaved. Closing a tab or quitting warns about missing exports, edits and omitted fields. Restoring an unchanged form clears unnecessary warnings.
- BCCSU-only exports reserve sample numbers. Corrections keep the original identity, day, destination and visit time. Reviewed changes are rechecked before replacement.
- Check spectra before writing, recover verified interrupted daily batches and verify completed files before retrying an unfinished destination.
- On Windows, review and optionally rename a dropped JPEG after saving the photo. Re-exporting an unchanged archived WebP preserves its original bytes.

### WordPress importer

- Updated the upload and review layout. Today’s Uploads respects result access across counts, pages and personal hiding. Clearing the list leaves other users’ views, results and media intact.
- Flag missing collection methods as unverified until staff confirm or correct them. Existing staff corrections survive re-import.
- Pause the queue when media cleanup is incomplete. Staff receive a recovery reference and can check again before explicitly retrying.
- Find stable importer updates even when GitHub Latest points to a different desktop release. Verify the package before installation. **Visit plugin site** opens the GYDT Reporting repository.

The Results ZIP format is unchanged. If WordPress does not offer the update, verify the importer ZIP against SHA256SUMS.txt and use **Upload Plugin → Replace current with uploaded**.

## 1.1.1 — WordPress importer only

- New Test Result imports stay as drafts with no scheduled publication time.
  Review a draft and click Publish to post immediately. Deliberate scheduling
  still works. Existing scheduled results are not changed.
- The export timestamp is retained separately. Desktop app 1.1.0, the Results
  ZIP format, and BCCSU export are unchanged.

## 1.1.0

### Desktop app

- Export to WordPress, BCCSU or both. The BCCSU export records the local
  visit time when staff click Export and stages a daily CSV with matching
  OPUS spectra. Package the CSV and spectra in a flat ZIP for manual delivery.
- Retry an unfinished destination without duplicating a completed export.
  Re-exporting unchanged BCCSU data preserves the original visit time.
- Preserve JPEG display orientation when removing camera metadata. JPEG
  remains the default. WebP is available as an experimental option.
- Improve access to open tabs and check for desktop updates.

### WordPress importer

- Keep the existing Results ZIP format and editable draft workflow. BCCSU
  intake details and visit time stay out of WordPress. No new ACF fields
  are required.
- Set Expected to Yes when a detected result matches the expected catalogue
  ID. Unknown, Other and strip results do not count as matches.
- Support JPEG and WebP photos, check ZIPs before importing and let staff
  check an interrupted import before retrying.

## 1.0.8

### Desktop app

- Closing a blank sample tab or discarding an unexported draft frees its
  submission number for reuse. Other open tabs keep their numbers.
- Successfully published ZIPs keep their numbers, including ZIPs written
  before an export was interrupted. Discarding a sample still keeps its
  existing Visit number claim.

### WordPress importer

- The production importer is unchanged. The v1.0.7 installer is included
  with these downloads. Existing v1.0.7 installs do not need an update.

## 1.0.7

- Added a searchable **Purchase city** field, separate from the testing site.
  Imports use the existing **City** field on the WordPress Test Result.
  Vancouver remains the default, including for earlier ZIPs.

## 1.0.6

### Desktop app

- Closing a sample tab now warns before discarding unexported work. Keep Editing
  is the default. Blank and unchanged exported or reopened tabs close normally.
- Substance search, large tab collections, sample numbering and preparation of
  photo-heavy exports are faster.
- Export checks better protect existing numbered samples and retained originals,
  and stop publication if the Vancouver reporting day changes during staging.
  The app also checks that the OPUS source folder hasn't been replaced.
- Fixed stale photo prompts and improved the export controls in narrow windows.

### WordPress importer

- The installer version matches the desktop app. Import behavior is unchanged.

## 1.0.5

### Desktop app

- Windows webcam photos preserve the camera stream’s resolution and aspect
  ratio. If you downloaded the original v1.0.5 for Windows, download it again
  to get this fix. The WordPress importer is unchanged.

- The Windows download contains one executable. Opening the webcam preview
  installs its bundled helper in local app data and checks it before launch.
  An existing helper beside the app is not used or removed.
- With webcam capture enabled, the photo box and the new-sample **Take Image**
  button open the live preview directly. Browse or drop a JPG instead, or skip
  the prompt. Cancelling a preview keeps any existing photo.
- Choose and save a named camera in Settings. If it disconnects, reconnect and
  retry or select another camera. The app never substitutes another device.
- Manual JPG attachment remains available if webcam capture is disabled or
  the bundled helper cannot start. The macOS workflow is unchanged.

### WordPress importer

- New OPUS imports add the original `.0` file to the existing **Spectra File**
  field on the Test Result. The file follows the site’s normal media access
  rules, just like a manual upload. Older private spectra remain available to
  authorized staff from their original Results.

## 1.0.4

### Desktop app

- Choose today’s export folder at the start of each Vancouver work day. The
  selection is remembered for the rest of that day. Yesterday’s folder is not
  reused unless you choose it again.
- Exports stage temporary files in local app data. Choose an export folder on
  the same drive as the app data. The app doesn’t clean up old destination files.
- OPUS export is off by default. When enabled, the app uses your saved OPUS
  source folder to copy the exact submission’s `.0` file beside and inside the
  ZIP. If access is denied, unload the file in OPUS and retry. Nothing from that
  export is saved in the destination or recorded as exported.
- JPEGs export as `.jpg` without changing the image bytes. A photo already
  saved under that name is not overwritten.
- Windows webcam capture is off by default. When enabled, choose a color camera
  by name and explicitly start its live preview. Capture, retake, or attach the
  photo as a JPEG. Where supported, switch cameras or refresh and reconnect
  without reopening the app. The app never switches cameras on its own.
- Additional samples deliberately linked to the same visit show which original
  tab holds their contact details. Select the indicator to go to that tab.
  Contact drafts use the original tab’s details without copying them to each sample.
- The local text draft shows the intended recipient on a `To:` line. Email and
  text drafts omit the sample heading for one report and keep numbered headings
  for multiple reports. The messages still omit internal submission numbers.

### WordPress importer

- Use production importer v1.0.4 with desktop v1.0.4 for ZIPs that include OPUS.
  Staff with access to edit the corresponding Test Result can download its
  spectrum. It is not added to the public Media Library.
- Today’s Uploads shows successful uploads across staff accounts, with live
  Draft or Published status and the highest numeric sample suffix first. The
  site-day count includes each successful upload once, before personal hiding.
  Remove and Clear List only hide rows for the account using them.
- Removed the Newest and Oldest controls. Check ZIP is now at the bottom of
  the page and still checks without importing.
- Replace an older installed importer with the v1.0.4 ZIP without deleting it.
  On WordPress 5.8 and newer, future verified releases can appear under
  Installed Plugins → Update now. Automatic updates are not enabled.

### Maintenance

- Retired the obsolete demo and its importer package. Production package and
  desktop regression checks still use purpose-made synthetic data.
- Require matching macOS, Windows, and production importer downloads and their
  SHA-256 checksums for every release. Branch rollover waits until all three
  packages have been verified after publication.

## 1.0.3

- Put exact substance names first in both pickers while keeping dash-insensitive search.
- Show multiple results and a scroll cue in compact windows.
- Keep the picker open when text is pasted and reset the list to the first match.
- The WordPress importer is unchanged.

## 1.0.2

- Build the approved profile into the app, so it opens without a separate folder.
- Keep the same local store, catalogue IDs, site mapping, and ZIP format for
  installations that used the approved v1.0.1 profile.
- The production WordPress importer now timestamps new drafts with the
  exporting computer's time, displayed in Vancouver local time. Collection
  and analysis dates remain separate.

## 1.0.1

- Require a separately supplied GYDT Profile for the actual desktop workflow.
  The downloads include no private catalogue, site definitions or draft
  templates. New local state is separate from earlier app stores.
- Retain the existing format-1 ZIP and JPEG export-copy behavior. Exports use
  the configured site's exact tokens and the approved catalogue digest.

## 1.0.0 · demo release withdrawn

- Client email and text draft bodies omit the internal submission number. It
  remains in local records, internal ZIP exports and local draft filenames.
- Windows starts with viewport dimensions 25% smaller and fits the monitor
  work area. The app uses the selected Indigo Orbit icon.
- JPEGs with camera metadata can be attached. The export copy removes metadata
  the existing importer does not accept without re-encoding the image or
  changing the source photo bytes.
- Public desktop packages use the reviewed synthetic catalogue and draft
  templates, show the Demo name, and use their own local data folder.
  Inherited staff data-directory settings are ignored.
- The separate local-only WordPress fixture importer now uses the normal
  WordPress draft and Featured Image lifecycle. It is not the staff plugin and
  is not intended for a real site.
