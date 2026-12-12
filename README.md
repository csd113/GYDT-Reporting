# GYDT Sample Reporting

An offline Windows and macOS app for entering drug-checking results and exporting
one WordPress Results ZIP per sample. It can also prepare a separate email or
text-message draft. It does not upload results or send messages.

[Download the desktop app and matching WordPress importer](https://github.com/csd113/GYDT-Reporting/releases)

## Inside the app

![GYDT Sample Reporting on macOS showing sample tabs, the result form, purchase city, a placeholder photo and the Export button](docs/images/sample-reporting.png)

*The macOS app with a fictional sample. Windows uses the same reporting form.*

- **Sample tabs:** Use **+** to start a sample or add another sample to the
  same visit. Drop an exported Results ZIP onto the app to reopen the sample.
- **Results form:** Enter the submission and visit numbers, what the sample
  was sold as, what was detected, and its appearance. Add strip results, notes,
  or a JPEG if available. **Collection location** is the testing site;
  **Purchase city** is where the sample was bought.
- **Client contact:** Leave it blank for a WordPress-only export, or choose
  email or text to generate a draft. Samples from the same visit can share
  contact details without re-entering them on each tab.
- **Settings and export:** The gear opens Settings for the export folder,
  optional OPUS files, and webcam capture on Windows. Use **Export** for the
  current sample, or **+ → Export open samples…** to select multiple tabs.

## Get started

1. Download and extract the release for your platform. Open
   `GYDT Sample Reporting.exe` on Windows x64 or
   `GYDT Sample Reporting.app` on Apple Silicon. The approved reporting profile
   is built in; no separate profile file is needed.
2. Confirm an export folder for the current Vancouver work day. The app asks
   again when the work day changes.
3. Complete the form and export. Upload the Results ZIP separately using
   the [matching WordPress importer](wordpress/README.md). Review any client
   draft before sending it yourself.

If your verified download is blocked, use the platform's per-app guidance:
[Windows SmartScreen](https://learn.microsoft.com/windows/apps/package-and-deploy/smartscreen-reputation)
or [macOS Open Anyway](https://support.apple.com/en-us/102445). Keep exports
and contact drafts in locations accessible only to authorized staff.

## What the export contains

For submission `3-901-2026-11-30-001`, an export with a photo, OPUS enabled,
and a text-message draft looks like this:

```text
Export folder/
├── 3-901-2026-11-30-001.zip
│   ├── manifest.json
│   ├── test_data.json
│   ├── 3-901-2026-11-30-001.jpg
│   └── 3-901-2026-11-30-001.0
├── 3-901-2026-11-30-001.0
└── 3-901-2026-11-30-001.txt
```

| File | What it contains |
| --- | --- |
| `manifest.json` | Required. ZIP format version (`1`), the sample UUID, export timestamp in UTC, catalogue version, and a byte count and SHA-256 hash for each other file in the ZIP. |
| `test_data.json` | Required. The structured result for one sample, including the submission and visit numbers, testing site, dates, substances, appearance, strip results, and code word. |
| `<submission>.jpg` | Optional. The sample photo. The app accepts `.jpg` and `.jpeg` inputs and names the ZIP copy with the submission number and `.jpg`. |
| `<submission>.0` | New samples use the OPUS setting. Reopened ZIPs keep their archived spectrum by default. The file must match the submission number exactly. The same bytes are also saved beside the ZIP. |
| `<first-submission>.eml` or `<first-submission>.txt` | Optional, always **outside** the ZIP. The email draft includes the recipient and plain-text and HTML versions; the text draft starts with `To:` and the phone number. A batch can produce one draft for a shared contact. A single-sample draft omits the “Sample 1” heading. |

The archive is flat: all entries are at the root, and the total ZIP size is
limited to 5 MiB. Upload the ZIP as exported. Editing or renaming files inside
it can invalidate the manifest. The client's email address or phone number is
not included as a ZIP field; keep identifying details out of free-text notes
and attachments.

### How the result JSON is formatted

The app writes compact UTF-8 JSON. This fictional example has been indented
for readability:

```json
{
  "submission_number": "3-901-2026-11-30-001",
  "visit": 1,
  "site": "gydt",
  "analysis_date": "2026-11-30",
  "collection_date": "2026-11-29",
  "city": "Burnaby",
  "expected_substance": "other",
  "sold_as_other": "Demo sample",
  "results": [
    {
      "substance": "unknown",
      "percentage": "blank"
    }
  ],
  "colour": "White",
  "texture": "Powder",
  "pre_post_consumption": "pre",
  "adverse_events": "na",
  "fent_strip": "Not Used",
  "benzo": "Not Used",
  "medetomidine": "Not Used",
  "lysergamide_strip": "Not Used",
  "client": "CEDAR 0002",
  "notes": "Fictional sample for documentation."
}
```

- Dates use `YYYY-MM-DD`. `collection_date` and `analysis_date` are separate
  from the manifest's export time, which is taken from the exporting computer
  and written in UTC (for example, `2026-11-30T22:30:00Z`).
- `visit` is a number. Catalogue substances are represented by their ID as a
  string; `"unknown"` and `"other"` are also valid. The `results` array follows
  the order shown in the form. Percentage ranges are strings such as
  `"12-18%"`; an empty percentage is written as `"blank"`.
- `client` is the code word, not contact information. Optional details are
  omitted when blank or not applicable. The `city` field is omitted for the
  Vancouver default; an explicit non-default city fills the existing
  WordPress **City** field without changing the testing site.

### Export checks in development

A partly filled result row needs a substance. Select one or clear the row.
Blank rows are ignored. The desktop prepares one photo at a time and accepts
up to 100 MiB of ZIPs per selection, plus up to 32 MiB of separate OPUS files.
Split larger selections before exporting. Individual file and image quality
limits are unchanged.

When reopening a ZIP that contains a spectrum, **Keep original** uses the
verified bytes from that ZIP even if the source is unavailable. **Use OPUS
folder** requires an exact readable match in the enabled folder. **Remove
from ZIP** leaves any separate file in place. Review the photo and spectrum
summary before overwriting. Restoring a different submission number requires
a matching spectrum or explicit removal.

### OPUS spectra and the Windows camera

- **OPUS:** In Settings, choose a separate source folder and enable
  **Attach OPUS spectrum to exports**. If the file is missing or OPUS is
  blocking read access, export stops. Unload the named file if needed, then
  retry. Use the matching WordPress importer to populate the existing
  **Spectra File** field. See the [importer instructions](wordpress/README.md)
  for media access rules.
- **Windows camera:** In Settings, enable **Enable webcam capture** and choose
  **Camera**. Click the sample photo box or **Take Image** to open the preview.
  **Use photo** attaches the JPEG; **Cancel** keeps the previous photo. If the
  selected camera is disconnected, reconnect it or choose another in
  Settings. **Browse JPG…** and drag-and-drop work without the camera,
  including on macOS.

## Build and test

Use the pinned Rust toolchain and run `cargo test --locked`. The approved
desktop inputs are in `data/embedded-profile/`. Do not commit staff records or
local settings.

- Windows x64 (Visual C++ x64 tools and Windows SDK required):
  `pwsh -File ./windows/build-app.ps1 -OutputPath ./GYDT-windows-x64.zip`
- Apple Silicon: `./macos/build-app.sh ./GYDT-macos-arm64.zip`

See the [WordPress importer instructions](wordpress/README.md),
[release checklist](RELEASE.md), and [changelog](CHANGELOG.md).
