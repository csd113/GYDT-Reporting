# GYDT Sample Reporting

Enter a sample once. **Export** saves a WordPress ZIP, adds the result and
spectrum to the day’s BCCSU files, or does both. Staff review and upload each
separately. The app never uploads results or sends messages.

[Download the desktop app and matching importer](https://github.com/csd113/GYDT-Reporting/releases)
· [WordPress setup and media access](wordpress/README.md)

**Development branch** — Upgrade the WordPress importer before using the
updated desktop app. Results ZIPs now include the collection method and
advanced intake answers. The local visit time stays in BCCSU. See the
[format and compatibility notes](wordpress/README.md#results-intake-on-the-development-branch)
before reopening new ZIPs on older workstations.

## Inside the app

![GYDT Sample Reporting on macOS showing sample tabs, the result form, purchase city, a placeholder photo and the Export button](docs/images/sample-reporting.png)

*GYDT Sample Reporting on macOS with a fictional sample.*

## Start the day

1. Extract the download and open `GYDT Sample Reporting.exe` on Windows x64
   or `GYDT Sample Reporting.app` on Apple Silicon. The profile is built in.
2. Choose a staff-only export folder for today in Vancouver. Use a separate
   folder for each day on the same drive as the app’s local data.
3. For BCCSU, open **Settings → Export**, choose the instrument’s source
   folder and enable **Attach OPUS spectrum to exports**. Each submission
   needs its exact file, for example `3-011-2026-12-15-001.0`. Leave originals
   in place. Never rename a rescan to make it match.

## Export a sample

Use **+** for a new sample or **New sample in this visit** to share the visit
and contact. A linked sample starts with the **Purchase city** from that
contact’s first sample and the current tab’s **Mail-in** or **At location**
selection. You can change either on the new sample without changing earlier
samples. A new visit starts **At location** with **Vancouver** as the
purchase city. Choose the testing site under
**Collection location** and where the sample was bought under **Purchase city**.
Enter a substance for every partly filled result row or clear the row.

| Destination beside Export | Files saved |
| --- | --- |
| **WordPress only** (default) | One Results ZIP per sample, a separate copy of any attached spectrum and optional client draft |
| **WordPress + BCCSU** | Both WordPress and BCCSU outputs |
| **BCCSU only** | A row in `bccsu-export-data/testresults.csv` and the matching `.0` file. No client draft or photo |

The app starts with **WordPress only**. Your choice applies to single samples
and batches until you close the app. If OPUS is off and a spectrum
is missing, **WordPress only** in the warning applies to this export once.
For a batch, choose **+ → Export open samples…**. For Results exports,
**Export** also opens the picker when another open sample matches the
active visit and contact. Check the selected count and draft type. The
picker starts with matching open samples from the same site, analysis
date and visit. Reopened ZIPs must be added individually. Each selected
sample gets its own ZIP. Two or more addressed samples share one email
or SMS draft. After fixing missing entries or choosing today's folder,
choose **Resume…** to review the same selection. **Cancel** in the
picker clears the pending batch.
Linked samples use the first sample’s contact. If contact details differ
or only some samples have a recipient, export separately or select
**Skip client draft**. If nobody has a recipient, no draft is created.

The receipt lists any unsaved entries by sample. For example, BCCSU omits
photos, medetomidine results and the lab choice. The Results ZIP keeps
the lab. BCCSU records only **Saved for confirmatory**. Choose **Go back** to edit
or export to the other destination. When closing a tab or quitting, choose
**Keep Editing** or explicitly discard the remaining entries.

Keep identifying details out of notes, code words, photos and spectra. Contact
details stay in local drafts outside both ZIPs. Review each `.eml` or `.txt`
before sending. Sample notes can appear in both exports and the client draft.
A shared draft uses the first selected submission’s filename. If a draft
with different contents already exists, the app adds a numeric suffix to
the new draft. Older files stay in place. Use the names on the receipt.

## Check and deliver

**Expected** means the expected substance’s catalogue ID appears in the
detected results. Strips, Unknown and Other cannot supply a match. The export
sets **Technician witnessed disposal** to **Yes** for every sample. Check that
this is accurate before submitting.

- **WordPress** — Upload the individual Results ZIP unchanged and check the
  draft. It contains `manifest.json`, `test_data.json` and any attached photo
  or spectrum. JPEG is the default. Enable experimental WebP only after
  checking the site can display it. Direct media links may work before publication.
- **BCCSU** — At day’s end, select **Package BCCSU Data** above Settings.
  Check the day and folder. The ZIP contains only `testresults.csv` and one
  matching spectrum per row, all at the top level. Keep `.gydt-bccsu` beside
  the staging folder for recovery. Confirm [receiver requirements](https://github.com/csd113/GYDT-Reporting/issues/6)
  before a first submission. A successful package only verifies local files.

## If an export stops

- Check which files were saved. **Retry** verifies the saved files and runs
  the unfinished destination. Review any retained originals before retrying.
- For a BCCSU correction, select the original day folder, even on a later
  date. Check the proposed changes before confirming. The visit time and
  spectrum stay the same. For a first report from an older ZIP, check the
  intake answers and confirm the sample was never reported elsewhere.
- After an interruption, choose **Package BCCSU Data** for the original day
  and folder. The app resumes a verified staged batch. For older interrupted
  batches without a staged CSV, review the affected samples before setting
  aside unfinished files. Re-enter missing results before packaging.
- For a missing or locked spectrum, check the exact name and case, then release
  the file in OPUS. Restore changed or missing staged files before packaging.
- On reopening, explicit Results answers take precedence in the form.
  A matching BCCSU row keeps its own values until you review a correction.
  Missing answers from older ZIPs stay out of WordPress re-exports until
  you select the method or edit or confirm the advanced answers.
- Drop a matching Results ZIP on the app to reopen it. **Keep original** uses
  its archived spectrum. **Use OPUS folder** reads a fresh match. **Remove
  from ZIP** leaves the separate file in place and requires WordPress only.
- Each Results ZIP is limited to 5 MiB. Split selections above 100 MiB of
  ZIPs or 32 MiB of separate spectra.

## Photos and downloads

Browse or drop a JPEG on either platform. On Windows, enable webcam capture
in Settings, choose **Camera**, then **Take Image → Use photo**. Cancel keeps
the previous photo. Reconnect a missing camera or choose another in Settings.
For a dropped Windows JPEG, **Rename original photo** is an optional step on
the receipt after the photo is exported. Review both names first. Reopening
and exporting an unchanged WebP preserves its original bytes.

For a blocked verified download, see
[Windows SmartScreen](https://learn.microsoft.com/windows/apps/package-and-deploy/smartscreen-reputation)
or [macOS Open Anyway](https://support.apple.com/en-us/102445).

## Build and test

Use the pinned Rust toolchain and run `cargo test --locked`. The approved
profile lives in `data/embedded-profile/`. Keep staff records and settings
out of this repository.

- Windows x64 (Visual C++ x64 tools, Windows SDK and clang-cl on PATH) —
  `pwsh -File ./windows/build-app.ps1 -OutputPath ./GYDT-windows-x64.zip`
- Apple Silicon — `./macos/build-app.sh ./GYDT-macos-arm64.zip`

See the [export contract tests](tests/export_contract.rs),
[release checklist](RELEASE.md) and [changelog](CHANGELOG.md).
