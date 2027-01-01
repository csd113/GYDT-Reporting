# Standard operating procedure for GYDT sample reporting

**GYDT Sample Reporting** desktop app and **GYDT Sample Results Importer** for WordPress

| Document control | Details |
| --- | --- |
| Status and revision | **Draft 0.2 for review** · 2026-12-31 · Clarified witnessed client disposal and documented the unreleased desktop change |
| Applies to | Desktop 1.1.3 on Windows x64 and Apple Silicon macOS · Production importer 1.1.3 · Results ZIP format 1 |
| Process owner | [Name and role to be assigned] |
| Technical and privacy reviewers | [Names, roles and review dates] |
| Approved by | [Authorizing role, name, signature and date] |
| Effective date and next review | [Effective date] · [Review date or trigger] |
| Controlled copy | [Approved location and document identifier] |

This draft describes the published software. It does not establish authority to import, publish, send a message, deliver data or dispose of records. Resolve the [local decisions](#16-decisions-for-approval) before approval.

> **Keep the three handoffs separate.** Give WordPress each individual Results ZIP. Give the BCCSU recipient the checked daily package. Use only the reviewed message for the intended client. The desktop app saves files locally. It never uploads results or sends a message.

## Contents

| Part | Procedure |
| --- | --- |
| Orientation | [1. Purpose, scope and responsibilities](#1-purpose-scope-and-responsibilities) · [2. Before you start](#2-before-you-start) |
| Technician | [3. Start the day and check Settings](#3-start-the-day-and-check-settings) · [4. Start a visit and link samples](#4-start-a-visit-and-link-samples) |
| Technician | [5. Enter results and intake](#5-enter-results-and-intake) · [6. Add photos and spectra](#6-add-photos-and-spectra) |
| Technician | [7. Select destinations and export](#7-select-destinations-and-export) · [8. Check the receipt and client draft](#8-check-the-receipt-and-client-draft) |
| Technician and daily lead | [9. Reopen and correct a sample](#9-reopen-and-correct-a-sample) · [10. Package the BCCSU day](#10-package-the-bccsu-day) |
| Authorized WordPress staff | [11. Check and import Results ZIPs](#11-check-and-import-results-zips) · [12. Review and manage Test Results](#12-review-and-manage-test-results) |
| Recovery | [13. Resolve errors and interruptions](#13-resolve-errors-and-interruptions) |
| Administrators only | [14. Install and maintain the software](#14-install-and-maintain-the-software) |
| Handoff and governance | [15. Reconcile records and complete quality checks](#15-reconcile-records-and-complete-quality-checks) · [16. Decisions for approval](#16-decisions-for-approval) |
| Appendix | [17. Feature and source index](#17-feature-and-source-index) |

## 1. Purpose, scope and responsibilities

Use this procedure to record a sample and its approved findings, verify the files saved and follow each required handoff to completion. It covers new work, corrections and interrupted exports or imports. It excludes laboratory methods, interpretation of results, clinical advice and criteria for issuing alerts or selecting a confirmatory lab.

**Reading this procedure.** Bold text identifies controls, statuses or important checks. The steps describe a proposed staff workflow. Software defaults and validation limits describe what the product does. A local decision requires the responsible person to apply an approved organizational procedure. All worked examples are fictional.

| Role | Responsibility in this workflow |
| --- | --- |
| Reporting technician | Match each sample to its visit and source record, enter approved findings, verify attachments and destinations, check the receipt and flag exceptions. |
| Authorized communications staff | Confirm permission to contact, the recipient and each included sample. Review the local draft and handle any send or correction through the approved channel. |
| WordPress importer and reviewer | Use the correct site and account, check ZIPs, import and reconcile each draft against the source. Refer conflicts or missing access to the administrator. |
| Authorized publisher | Decide whether and when to publish or amend a Result under local approval rules. Confirm the resulting status and public display. |
| Daily BCCSU lead | Reconcile the day’s sample list and files, verify fixed reporting values, package the correct day and record delivery or outstanding issues. |
| Administrator and process owner | Maintain compatible software, access, storage and recovery arrangements. Resolve exceptions, assign roles and approve local rules. |

One person may hold several roles if authorized. Import access alone does not confer publishing approval.

## 2. Before you start

1. Confirm the workstation, staff account, testing site, assigned submission codes and destinations for this work. Have the approved source record and any authorized attachments available. For a new installation follow [section 14](#14-install-and-maintain-the-software) first.
2. Confirm the computer clock and time zone. The app uses **Vancouver time** to choose the analysis day and daily folder. The BCCSU visit timestamp comes from the **workstation’s local clock** at export. The collection date is entered separately.
3. Identify a writable, staff-only folder for this Vancouver day on the same drive or volume as the app’s local data. Keep it separate from the instrument source, the app’s private data and public or unapproved shared folders.
4. If WordPress is required, confirm the approved site has the matching importer, your account has the appropriate rights and JavaScript is enabled. Before importing any media, confirm the site’s visibility rules. For BCCSU, confirm the reporting arrangement in [section 10](#10-package-the-bccsu-day).
5. Obtain contact details only for an authorized purpose. Put an email address or phone number solely in **Email or phone**. Keep names, contact details and other identifiers out of submission numbers, code words, free text, photo backgrounds, labels and spectrum files.

> **Stop before disclosure** if the sample, recipient, permission or destination is uncertain. Keep the files within approved storage and refer the discrepancy to the responsible lead. A draft Result may already have reachable media URLs. A client draft contains the recipient and findings in a local file.

## 3. Start the day and check Settings

1. Open **GYDT Sample Reporting**. The profile, substance catalogue and message templates are built in. The app opens a fresh sample tab.
2. At **Choose today’s export folder**, select **Choose folder…** and pick the day folder itself. The selection is remembered for that Vancouver day. **Cancel** allows entry to continue, but export needs a folder. Yesterday’s folder is used only if deliberately chosen again.
3. Attend to the **Sample photo** prompt for the active sample or close it to attach later. Select the gear beside the tabs to open **Settings**. Check the version at the bottom.
4. Review the following settings. Select **Save** to apply edits or **Cancel** to leave them unapplied. Verify the current tab separately, especially after a default or code change.

| Section and control | What to check |
| --- | --- |
| **Location → Default collection location** | Select **East Hastings** or **Broadway** for new visits. A fresh profile starts at East Hastings. Check the actual testing site on each sample. |
| **Location → Submission codes** | Each location takes exactly three digits, including leading zeros. Both built-in codes are `011`. Use authorized assignments. Two sites with the same code can produce the same number prefix. |
| **Export → Default export folder** | Use **Choose folder…** to select or correct the day folder. Hover over a shortened path to read it. Never select `bccsu-export-data` or `.gydt-bccsu` as the day folder. |
| **Export → Attach OPUS spectrum to exports** | Off initially. For new BCCSU work, enable it and set **OPUS spectrum folder** to the instrument source. When enabled, WordPress exports also look for a match. See [section 6](#6-add-photos-and-spectra). |
| **Export → Enable webcam capture** | Windows only, initially off. Choose the intended colour camera under **Camera**. Use **Refresh** to repeat discovery, then save. |
| **Experimental → Use WebP for photos** | Off initially. JPEG is standard. WebP is lossy at quality 95 and requires support on the destination site. Leave it off unless approved and verified. |
| **Open Data Folder** | Opens local settings, numbering records and export history in Finder or File Explorer. Use for authorized support. This is separate from the export folder. |

The app checks GitHub for a newer stable desktop release at startup. **Version … available** or **Update available** links to releases. **Dismiss** closes the notice. Use the Settings version even if no notice appears. Coordinate upgrades through [section 14](#14-install-and-maintain-the-software).

## 4. Start a visit and link samples

### 4.1 Start a new visit

1. Use the untouched startup tab, **+ → New sample**, or **Next sample** on a receipt. Each starts a new sample identity and proposes a new visit. Use [4.2](#42-add-a-sample-to-the-same-visit) for an additional sample at the same visit.
2. Check **Collection location** first. Confirm the **Submission number** and **Visit number** against the source. Recheck both after changing site. The app may recalculate suggested values.
3. Enter the actual **Collection date** in `YYYY-MM-DD`. It initially matches the Vancouver analysis day. A different collection date does not change the analysis date, create a different visit or backdate BCCSU reporting.
4. Select **At location** for a walk-in or **Mail-in** for a mailed sample. The new-visit default is **At location**. Record the actual method independently of the site, purchase city and contact channel.
5. Open **Purchase city**, use **Search cities**, then select the place of purchase. The initial value is **Vancouver**. The list includes **Unknown**, **Anonymous** and **Online**. Use a special choice only when it fits the approved record. If no choice fits, consult the lead before accepting a default.
6. Set [client contact](#43-set-client-contact) if needed and begin entering the sample. Once the visit is recorded, use the same-visit action for additional samples.

**Know the numbers.** A visit groups samples by site, analysis date and positive visit number. A submission number identifies one sample. The app also assigns each new sample its own internal ID. An example submission is `3-011-2026-12-15-001`, with prefix `3`, a three-digit location code, analysis day and a serial of at least three digits. The tab may shorten this to **Sample 001**. Check the full value in the form.

**Provisional** means the visit number is still proposed. The first substantive entry records the visit claim. The counter is local to site and analysis day. The app considers local history, open tabs and available day-folder records when proposing submission numbers. Check coordination across workstations. Closing a blank tab or discarding unexported work can free a submission number without renumbering other tabs. A recorded visit claim remains. Saved ZIPs, including those written before an interruption, and BCCSU-only exports reserve numbers.

### 4.2 Add a sample to the same visit

1. Activate a started sample from today’s intake. Keep its original contact tab open. Choose **+ → New sample in this visit**. If disabled, check that the visit is valid, the first sample has been started and the active tab is from today’s intake. A reopened ZIP cannot start this link.
2. Verify the same visit, site and analysis day and a **different** submission number. The new sample starts with the purchase city from the first contact sample and the collection method from the active tab. Each can be changed independently on the new tab.
3. Check the new tab’s collection date independently. Enter its own findings, code word, strips, notes, flags and attachments. The app does not copy the previous findings or photo.
4. **Same contact as** links to the original tab. Change the shared recipient there. Linked samples resolve those details at export. To give this sample its own contact, select **Use separate contact** and complete the newly available fields.
5. Select tabs to switch samples and scroll the tab row horizontally if needed. If the original closes or the visit changes, resolve the broken link before preparing a message. Reopening a ZIP cannot recover the contact.

### 4.3 Set client contact

| **Client contact** | **Email or phone** and effect |
| --- | --- |
| **None** or initially blank | Leave the address empty. No message is produced. An address typed without a method can trigger an unsaved-contact warning. |
| **Email** | Enter one address, for example `training@example.invalid`. Omit display names, lists and extra recipients. A valid address can produce a local `.eml`. |
| **Text** | Enter one phone number with 7–15 digits. A leading `+`, spaces, hyphens, periods and parentheses are supported. Avoid extensions and line breaks. The draft is a local `.txt`. |

The address is optional. Email must be a single plain address of up to 254 bytes. The phone entry has a 40-byte limit. An empty or whitespace-only address gives no recipient even if a method is chosen. A format check cannot verify ownership or consent. Review a changed contact across all linked tabs. See the [draft decision table](#72-decide-whether-to-create-a-client-draft) before exporting.

## 5. Enter results and intake

Work from the approved record for the active submission. Scroll to see the entire form. In a narrow window, the two columns can stack. Required fields must be complete before export. Optional fields can still be required locally.

### 5.1 Identify and describe the sample

| Field | Entry and checks |
| --- | --- |
| **Submission number** · required | Use the verified full number from [section 4](#4-start-a-visit-and-link-samples). If no number appears, check today’s folder and any numbering error before entering one manually. Preserve leading zeros. |
| **Visit number** · required | Use a whole number from 1 to 2,147,483,647. Confirm that samples grouped under it really belong together. |
| **Collection date** and **Collection location** · required | Enter a real calendar date using four-digit year, two-digit month and day. Choose the testing site. Review the method and **Purchase city** on every tab. |
| **Code word** | Enter the assigned non-identifying code if known. When blank, preparation of a Results export generates a word plus four digits and returns it to the form. BCCSU-only export does not generate or carry a code. Verify the final code for each sample. |
| **Expected substance** · required | Choose the substance the sample was sold as or expected to contain. **Unknown** records an unknown identity. **Other** opens optional **Sold As details** for an unlisted entry. |
| **Sample texture** · required | Choose Blotter, Capsule, Chunk, Crystal, Flake, Granules, Liquid, Organic, Paste, Pebble, Powder, Pressed Pill, Residue, Tablet or **Other (please specify)**. Other opens optional **Texture details**. |
| **Pill Shape** · optional | Appears for **Tablet** and **Pressed Pill**. Choices are Blank, Round, Rectangle, Capsule, Tear Drop, Oval, Barrel, Cup, Heart, Star, 3-Sided through 8-Sided, Figure 8, Character, Unique and Other. Other opens **Shape details**. Switching away from a pill texture clears the shape. |
| **Sample colour** · required | Choose Black, Colourless, White, or Blue, Brown, Green, Grey, Orange, Pink, Purple, Red or Yellow in the listed standard, Light or Dark shade. **Other (please specify)** opens optional **Colour details**. |

### 5.2 Enter detected substances in reporting order

1. Open the first row under **Detected substances**. Use **Search substances** for a name, catalogue slug or numeric ID. The expected and detected pickers both support typing, scrolling, arrow keys and Enter. Check the slug and number shown beside duplicate names before choosing.
2. Select a catalogue entry, **Unknown** or **Other** as documented. **Other** opens optional **Detected substance details**. **Blank** clears the selection. A blank selection cannot supply the required result.
3. For **Percentage**, leave **Blank** if no range is reported. Presets run from `5-10%` through `95-100%` in five-point steps. **Custom…** opens **Custom percentage**. Enter two increasing whole numbers between 0 and 100, an ordinary hyphen and one final percent sign, for example `10-17%`. Omit spaces, decimals and leading zeros. Never estimate a missing value.
4. Use **+ Add substance** for each additional row, up to ten. Use the row’s **×** to remove it when multiple rows are present. A fully empty row is ignored. If a row has a range, custom mode or leftover detail, select its substance or clear the entire row. Choose **Blank** for the percentage to exit custom mode.
5. Check that one to ten results appear in the intended order. The export preserves that order. Review detail text again after changing any **Other** selection. Only applicable details are exported.

**How Expected is calculated.** WordPress **Expected** and BCCSU `EXPECTED_DRUG_PRESENT` are Yes only when the expected catalogue ID occurs in a detected row. Matching words, **Unknown**, **Other**, percentages and test strips cannot establish the match. If the derived answer looks wrong, verify the selected IDs against the source.

### 5.3 Record strips, use, adverse events and notes

| Control | Procedure |
| --- | --- |
| **Test strip results** | Review **Fentanyl**, **Benzodiazepines**, **Medetomidine** and **Lysergamide (LSD)** separately. Each offers **Blank (Not Used)**, **Positive**, **Negative** and **Invalid**. Blank exports as `Not Used`. Never substitute Negative for an unused or invalid result. |
| **Has this sample been used?** | **Yes** maps to `post`, **No** to `pre` and unanswered to `n/a`. Select the same answer again to clear it. |
| **Adverse events?** | Answer the use question first if recording **Yes** or **No** here. Select the same answer again to clear it. Unanswered maps to `na`. **Yes** opens optional **Describe the unexpected effects**. Record only authorized, non-identifying text. |
| **Sample notes** | Optional. Review the wording as it will be read by the client and by others with access to the result. Notes can appear in WordPress, the BCCSU CSV and the client draft. Use an approved separate record for internal-only remarks. |

Use plain text. Avoid angle brackets and control characters. Limits are **200 bytes** for submission number, **255 bytes** for code word and each detail field, and **2,000 bytes** for notes. Some characters occupy several bytes. Results and client drafts flatten line breaks in notes to spaces. The quoted CSV can preserve internal line breaks.

### 5.4 Expand Advanced

Review these answers even if the panel was collapsed. Apply decisions made under the relevant local procedure. An entry here records an answer. It cannot perform a notification, arrange a transfer or publish an alert.

| Control | What the setting records |
| --- | --- |
| **Alert recommended** | **No** initially, or **Yes**. A recommendation does not assign the public WordPress alert tag. |
| **Saved for confirmatory** | Initially unchecked. Check only when supported by the record. Checking selects **Substance** initially and reveals **Confirmatory lab**. Verify **Substance** or **DAS**. Unchecking clears the lab. |
| **Flag for review** | Initially unchecked. Check for a documented review requirement and route the work through the local review process. |
| **Adverse-event category** | Appears disabled after a Yes to adverse events. No category choices are available. Descriptive text can map to Other in WordPress. |

New Results exports carry the method, recommendation, review flag, confirmatory status and lab answer. Older ZIPs may lack them. Follow [section 9](#9-reopen-and-correct-a-sample) before confirming a displayed historical default.

## 6. Add photos and spectra

### 6.1 Attach or replace a sample photo

1. Confirm the full submission number on the active tab. At **Sample photo**, choose **Attach photo…** or **Close** to proceed without one. Later, click the empty photo area or drop one `.jpg` or `.jpeg` onto the app. Finish any open export dialog first.
2. Check the thumbnail against the source and check the whole image for identifiers. One photo is supported per sample. The JPEG must be readable, at most **4 MiB**, up to **4,096 pixels on either side** and at most **8,388,608 pixels** in total.
3. Click an attached photo for **Sample photo → Choose another…**, **Remove photo** or **Close**. With webcam capture enabled, use **Options…** for these controls or **Browse JPG…** to select a file. At **Replace sample photo?**, check the proposed name and select **Replace photo** or **Cancel**.
4. Check the exported image during draft review. The app removes unsupported camera metadata from the JPEG copy and preserves display orientation, re-encoding if necessary. The standard export extension is `.jpg`. An unchanged WebP reopened from a ZIP keeps its original bytes, even if the WebP setting is now off. To provide a JPEG instead, replace the photo with the approved JPEG and check the setting. Metadata removal cannot conceal visible identifying details.

**Windows camera.** After [enabling and selecting a camera](#3-start-the-day-and-check-settings), choose **Take Image** on the new-sample prompt or click the photo area. In **Sample webcam photo**, check the feed and select **Capture**. Inspect the still, then select **Retake** or **Use photo**. **Cancel** keeps any previous image. **Skip** dismisses the initial camera-enabled prompt. Use **Browse JPG…** or drop a JPEG if the camera is unavailable. Windows uses a bundled helper in local app data. The app does not silently switch to another device.

**Optional original rename on Windows.** After exporting a dropped JPEG in a Results ZIP from a new sample, the receipt can offer **Rename original photo**. Review the source path and proposed `.jpg` name. Select this only if authorized to rename the original in its current folder. The app checks the source again and refuses an occupied name. Skipping this step leaves the source name alone. The option is separate from export and is unavailable for browsed photos, camera captures and reopened ZIPs.

### 6.2 Match an OPUS spectrum

1. Confirm **Settings → Export → OPUS spectrum folder** points to the instrument source. For new spectra enable **Attach OPUS spectrum to exports** and save. Keep this source separate from both the day folder and BCCSU staging.
2. Check for a regular, nonempty file directly in that folder with the **exact full submission number plus `.0`**, including case and leading zeros. For the fictional sample above the file is `3-011-2026-12-15-001.0`. Maximum size is **4 MiB** per spectrum. A link, a similarly named file or a different scan suffix cannot substitute.
3. Leave originals in place. If a file is locked or still being written, allow it to finish and release it in OPUS before exporting. Never rename a rescan to force a match. The app checks the file identity and size. Staff must confirm it belongs to the sample.
4. Results exports include an attached spectrum inside the ZIP and as a separate `.0` copy beside it. BCCSU stages its own copy. WordPress-only work can omit spectra when permitted. Every BCCSU row requires one. See [archived spectrum choices](#92-review-historical-answers-and-spectra) for an existing ZIP.

Only a sample photo and OPUS spectrum are supported as optional Results attachments. Keep other documents outside the ZIP.

## 7. Select destinations and export

### 7.1 Choose the destination beside Export

> **Before either BCCSU export**, check whether staff saw the client dispose of each sample. Version 1.1.3 automatically reports **Yes**. If staff did not witness disposal or the observation cannot be verified, pause the affected BCCSU report and consult the daily lead. See [section 10.1](#101-verify-what-the-daily-files-represent).

| Choice | Files produced | Follow-up |
| --- | --- | --- |
| **WordPress only** | One Results ZIP per sample, any separate OPUS copy and at most one client draft for the selection. No daily row is added. | Check the receipt, review any message and import individual ZIPs. |
| **WordPress + BCCSU** | All applicable WordPress outputs plus one daily row and matching staged spectrum per sample. | Verify both outputs independently. Include the day in end-of-day packaging. |
| **BCCSU only** | Daily CSV row and staged spectrum per sample. No Results ZIP, photo or client draft. | Check daily files and any omitted entries. Package separately at day’s end. |

A Results ZIP contains `manifest.json` and `test_data.json`, plus an optional photo and optional spectrum. The manifest identifies the sample, export time, catalogue and file checksums. Client contact fields, local preferences and the BCCSU visit clock stay outside it. Keep the ZIP intact.

The app starts in **WordPress only**. The choice applies to single samples and batches until changed or the app closes. Verify it for each job. In combined mode, **BCCSU needs a spectrum** can offer **Back** or **WordPress only** when the attachment is off or excluded. The latter applies once and leaves BCCSU outstanding. BCCSU-only mode stops without a spectrum. A missing file with attachment enabled can stop preparation outright.

### 7.2 Decide whether to create a client draft

For the app to recognize a recipient, select **Email** or **Text** and supply a nonblank address. For a shared draft, **every selected sample** must have the same collection location, analysis date, visit number, contact method and address after trimming outer whitespace. Letter case and phone formatting differences can prevent a match. The collection method and purchase city can differ.

| Selection in a Results export | Expected outcome |
| --- | --- |
| One addressed sample | One individual email or SMS draft. |
| Two or more addressed samples meeting all matching conditions | One combined email or SMS draft with a numbered summary for each selected sample. Each sample still gets its own ZIP. |
| No sample has a recipient | **No client draft**, even if a method is selected without an address. |
| Some have recipients and some do not, or recipients or visits conflict | No automatic grouping or partial message. Export eligible groups separately or choose **Skip client draft** for the entire selection. |
| A linked contact cannot be resolved | Return to the original open sample, or select **Use separate contact** and verify the details. For a single export, **The visit contact is unavailable → Skip draft** proceeds without the message. |
| **Skip client draft** checked | No new email or SMS for **any** selected sample. The export bypasses contact matching and address validation. It still prepares each selected Results ZIP and any requested BCCSU files. |

**Skip client draft** is a selection option in the Results picker. It does not deselect a sample, clear its form, erase an older message, remove the code word or notes, suppress an attachment or change the WordPress draft created later. Entered contact details can remain unsaved. A pending batch can retain the choice, so recheck it on **Resume…**. BCCSU-only work never offers a client draft.

### 7.3 Check the selection and save

1. For the active tab choose **Export**. In either WordPress mode, another matching open intake tab can open **Select samples to export** automatically. With multiple tabs, use **+ → Export open samples…** for an explicit selection, including BCCSU-only batches.
2. Check every selected line against the full number, visit, site and analysis date. The Results picker normally starts with the active tab and matching non-archive tabs with the same visit and contact, including matching blank contacts. BCCSU-only starts with the active tab. Reopened ZIPs are never linked automatically. Select additional reopened samples individually.
3. Tick or untick tabs. Verify the selected count, displayed destination, number of individual ZIPs and draft summary. If only one sample is intended, leave only that tab checked. For more than **100 MiB of Results ZIPs** or **32 MiB of spectra** in a desktop selection, export smaller groups. Each Results ZIP is limited to **5 MiB** including data and attachments.
4. Select **Export** or **Re-export** in the picker. For **Missing data**, check the first affected tab, complete marked fields and review the others. Choose the day folder if prompted. Use **Resume…** when shown, check all selections again and submit. **Cancel** in the picker clears a pending selection. If a tab closed, review **Remove closed tabs from selection** and account separately for the missing work.
5. If prompted, follow [section 9](#9-reopen-and-correct-a-sample) for review and overwrite decisions. Wait for **Exporting files…** to finish. Check the receipt or [resolve an incomplete export](#131-desktop-export-interrupted).

**Worked example.** Two fictional tabs ending `001` and `002` share the same site, analysis day, visit number 7 and **Email** address `training@example.invalid`. Select both in **WordPress + BCCSU**. With valid spectra, expect two Results ZIPs, two separate spectra beside them, one combined `.eml`, and two rows with two matching spectra in daily staging. With **Skip client draft**, the same reporting files are produced without generating a message. No daily delivery ZIP is made at this step. In WordPress, import the two individual ZIPs separately through the queue: for two new valid samples, expect two distinct **Draft saved** outcomes, not one combined Result. Neither the saved export receipt nor importing those drafts sends the combined client message or publishes a Result.

## 8. Check the receipt and client draft

### 8.1 Read the receipt before leaving it

1. Confirm the heading matches what was requested. It reads **WordPress files saved**, **BCCSU files saved** or **WordPress and BCCSU files saved**. Check the folder, scroll through every path and read warnings. A listed file can be a verified existing copy.
2. Match every submission to the expected files in [7.1](#71-choose-the-destination-beside-export). Use the exact names on the receipt. A custom submission that cannot be used directly as a filename may appear as `sample-` followed by a long digest. OPUS requires an exact filename-safe number. **ZIP** and **Client draft** previews under a submission number, when shown, can differ from final batch names.
3. Read **Some entries are still unsaved** by sample. **Still missing from a WordPress ZIP** can cover a photo, Medetomidine strip, pill shape, code word, collection date, lab or changed intake answers. **Unsaved BCCSU answers include** identifies changes relative to a prior daily export. **Contact details have no matching client draft** means the current details lack a matching saved draft in this session.
4. Choose **Go back** to inspect entries, correct them or export to another authorized destination. An export to one destination leaves earlier copies elsewhere unchanged. Check the required destinations even when no warnings appear.
5. Record the outcome before leaving the receipt. **Next sample** starts a fresh visit. For another sample in this visit, return to its tab and use **+ → New sample in this visit**.

### 8.2 Review a client message locally

1. Find the exact `.eml` or `.txt` from the receipt. A shared draft uses the **first selected submission’s** filename stem, even when another tab owns the contact. An identical draft can be reused. If contents differ, the app keeps the earlier file and looks for a numbered name such as `-2.eml` or `-2.txt`. Never assume an older file is current.
2. Use an approved local viewer that lets you review without sending or syncing to an unintended account. For email, check **To**, subject **GYDT test results** and the rendered message. The file contains unsent plain-text and HTML alternatives. For SMS, verify the `To:` line separately and use only the message body below it in the approved messaging workflow.
3. Compare each code word, detected substance, range, reported strip result and note with the correct sample. Unused strips are omitted. Check the template footer or limitations link. A single sample has no numbered heading. A combined message uses **Sample 1**, **Sample 2** and so on in selection order. The template omits internal submission numbers from the body. Free text and filenames can still expose them.
4. Verify the recipient, contact permission, inclusion of **every** sample and whether an earlier message was already sent. If anything differs, hold the message, correct the source and review the newly exported version. Do not attach the staff ZIP, CSV, spectra, photo, local draft file or receipt to the client message.
5. Only authorized staff may send through the approved channel. Record the actual disposition separately. The desktop app cannot confirm sending, receipt or delivery. If a message already went to an unintended recipient, stop further distribution and invoke the local incident process.

### 8.3 Close a tab or quit

Hover over the tab and select **×**. A blank tab or unchanged saved result can close without warning. For **Discard this sample?** or **Discard unsaved work and quit?**, choose **Keep Editing** to check the listed sample, export outstanding work or return to an incomplete attempt.

**Discard and Close** or **Discard and Quit** abandons unsaved entries. Use only after resolving their disposition. Files already written remain in place. **Retry and Quit** retries a failed local save when offered. Keep the app open if saving remains unresolved.

> **Export before closing.** The app stores settings, numbering claims and export history locally. Do not expect tabs, contact links or unfinished results to return after closing. Only a compatible Results ZIP can be dropped back onto the desktop form. A BCCSU-only export provides no such ZIP.

## 9. Reopen and correct a sample

### 9.1 Choose the correct record

1. If the correct tab is still open, edit it. Otherwise drop **one original Results ZIP** onto the app. This opens a tab with its original sample ID, submission, visit and saved answers. Check that a second copy of the same sample is not also selected. The daily package, CSV, installer and message files cannot reopen a sample.
2. Verify the identity, site, analysis and collection dates, code word, findings and attachments against the source. Contacts and links do not return. Re-enter an authorized recipient only if another message is intended.
3. Establish which copies already exist locally, in WordPress, with BCCSU and with the client. If only a BCCSU record remains and the tab is closed, preserve the original day and escalate for reconciliation. A fresh tab creates another identity and cannot safely replace that row.
4. For a daily correction, reconnect and select the **original day folder** in **Settings → Export → Default export folder**, even on a later date. Select it explicitly for this session. Use the original matching spectrum. Do not mix new reports for today into an older day.

### 9.2 Review historical answers and spectra

The form gives priority to explicit answers in the ZIP. It looks for a matching BCCSU record using local history or, when no daily destination is known, the ZIP’s folder and selected export folder. Daily values may supply context for missing answers. **Results ZIP opened without BCCSU intake** means staff must check the original day before attempting BCCSU work.

- **Method missing from ZIP.** Neither method is confirmed for Results. Select **At location** or **Mail-in** only when known. Site and city do not prove the method.
- **Missing advanced answers stay out of Results unless edited or confirmed.** Edit verified answers individually. Use **Confirm displayed advanced answers** only if all displayed answers are supported. Leaving an older answer unconfirmed keeps it out of a WordPress re-export.
- **Saved for confirmatory, lab unknown.** A daily Yes does not identify the lab. Select a lab only with evidence. Confirming the other displayed answers cannot establish an unknown lab.
- A conflicting daily row keeps its prior values for fields unchanged from the reopened form. Review the actual proposed daily changes. If a required correction is absent, stop and reconcile it. Confirming a Results answer is insufficient evidence that the daily row changed.

| **Spectrum from reopened ZIP** | Effect |
| --- | --- |
| **Keep original** | Default. Retains the archived bytes when the full name still matches. Can satisfy the spectrum requirement with OPUS attachment off. |
| **Use OPUS folder** | Reads the current exact match. Enable attachment and choose the correct source. Review any replacement. An existing BCCSU row will reject different spectrum bytes. |
| **Remove from ZIP** | Omits the spectrum from the new Results ZIP. Existing separate files remain. Complete this as WordPress-only work. |

### 9.3 Review changes before writing

1. Make the authorized correction, verify the destination and choose **Re-export** or **Export** as offered. When **Review export** appears, check that the submission being re-exported represents the same sample. For BCCSU, read the day, path, original visit time and each old → new value. **No changes to the daily row** means that row will remain as recorded.
2. For **First BCCSU report here**, verify the sample has never been reported elsewhere. Check Mail-in, Alert recommended, Saved for confirmatory and Flag for review. Defaults for missing historical answers can become definite values in the CSV. Resolve uncertainty before proceeding.
3. Select **Confirm export** only if the review agrees. At **Review spectrum changes** use **Confirm changes** for a verified change. At **Review before overwriting files**, read the path, photo and spectrum summaries and **Files to overwrite**. Choose **Overwrite** only when authorized to replace those exact local files. Otherwise choose **Cancel** and investigate. A combined export may reuse matching Results files. A WordPress-only re-export can still ask to overwrite them. If the conflict list changes, review it again.
4. Read the new receipt. A corrected BCCSU row keeps its original visit timestamp, day, identity and spectrum. After work on an older day, reselect today’s folder before starting new reports.
5. Reconcile any previous handoffs. A local overwrite cannot change a WordPress post, a delivered package or a sent message. For an existing Result follow [section 12](#12-review-and-manage-test-results). For a corrected day create a new checked package and follow the receiver’s correction process before sending it.

## 10. Package the BCCSU day

### 10.1 Verify what the daily files represent

**Before the first submission**, confirm the current receiver specification, authorized destination, transfer procedure and acknowledgement requirements with the BCCSU lead. The project tracks [receiver requirements in issue 6](https://github.com/csd113/GYDT-Reporting/issues/6). Local packaging alone cannot establish acceptance.

**Witnessed client disposal.** `TECHNICIAN_WITNESS_DISPOSAL` records whether staff directly saw **the client dispose of their own sample**. Assess each sample separately, even within one visit. **Yes** requires direct observation. **No** means staff did not witness disposal and makes no claim about what the client did later.

> **Version 1.1.3 limitation.** The desktop app writes **Yes** for every new BCCSU row and offers no way to change it. An existing **Yes** from this version cannot establish that anyone witnessed disposal. Check original records and refer inaccurate or unverified entries to the daily lead, including any already delivered. Use the approved correction process. Do not edit the CSV by hand. The new control described in [section 17](#17-feature-and-source-index) is unreleased.

**Other fixed values.** Version 1.1.3 sets `COLLECTED_OFFSITE` to `False`, including for mail-ins, province to `BC` and technician to `GYDT-tech`. There are no form controls for these values. Refer discrepancies to the lead before reporting.

| Daily record | Contents and checks |
| --- | --- |
| `bccsu-export-data/testresults.csv` | One row per staged sample with 60 columns. The app writes fully quoted UTF-8 records with LF endings. Embedded note line breaks can span physical lines. Count records using a read-only CSV-aware viewer. Do not resave. |
| Identity and timing | `TITLE` is the submission number, `VISIT_ID` the visit and `VISIT_DATE` the local export-click time. New rows in one batch share the click. The staging day follows Vancouver time. The CSV does not have separate collection and analysis date fields. |
| Location and intake | East Hastings maps to `GYDT` and Broadway to `WEST`. City is the purchase city. `MAIL_IN` is `True` for Mail-in and `False` for At location. Usage, alert, disposal, confirmatory status, review flag and adverse-event answer or details use their own columns. |
| Findings | Expected name and ID, texture, colour, expected match and up to ten ordered FTIR ID/name/range groups. Unknown and Other carry no catalogue ID. Percentage ranges omit the `%` sign. Fentanyl, benzodiazepine and LSD strip results, notes and the spectrum filename follow. |
| Deliberate exclusions | No recipient, code word, photo, pill shape or Medetomidine strip. `SAVED_FOR_CONFIRMATORY` carries Yes or No. `CONFIRMATORY_LAB` stays empty. `ID`, `COLLECTON_SITE` and `ADVERSE_EVENTS_LIST` also stay empty. Preserve the supplied header spelling. |
| `bccsu-export-data/` spectra | One exact `<submission>.0` for each row. Keep only the app-generated CSV and matching spectra here. |
| `.gydt-bccsu/` | The adjacent, possibly hidden folder holds the identity index and recovery state. Keep it with the original day. It is excluded from delivery. |

### 10.2 Reconcile, package and hand off

1. Compare the approved day list with the staged rows and spectra. Resolve missing, duplicate, interrupted or corrected records first. Include any work deferred by a WordPress-only fallback. Confirm that everyone contributing to the day has finished.
2. From the reporting window choose **Package BCCSU Data** above Settings. Check **Vancouver export day** in `YYYY-MM-DD` format. Use **Choose day folder…** to select the parent containing both staging and recovery folders. Check the path even if prefilled.
3. Select **Package**. The app verifies the day, CSV, saved identities, exact file set and spectrum contents. If interrupted, follow [13.2](#132-bccsu-day-interrupted). Do not hand-assemble a substitute.
4. At **BCCSU package ready**, record the exact path. The first filename is `BCCSU-YYYY-MM-DD.zip`. Repackaging uses an available suffix such as `-2.zip` without replacing the earlier package.
5. Inspect the archive listing without changing it. Its top level must contain only `testresults.csv` and one matching `.0` per row. For 12 records, expect 13 entries. Exclude staff messages, photos, Results ZIPs, folders and recovery files. Confirm which version is current.
6. Deliver only that approved daily ZIP by the authorized process. Record the version, count and acknowledgement or pending status separately. Keep the staging and recovery folders together under local retention rules.

## 11. Check and import Results ZIPs

**Authorized WordPress importers only.** Sign in to the approved site and open **Test Results → Import Sample Results**. Confirm **Importer 1.1.3** and the displayed limits. If the menu is missing, use [14.1](#141-confirm-site-readiness-and-permissions).

> **Choose the right picker before selecting files.** At the bottom, **Choose ZIPs to check** starts a server-side check without importing. At the top, **Choose sample ZIPs** or dropping files starts a real import immediately. Both actions transfer the selected files to the site.

### 11.1 Check the files

1. From the desktop receipt select only the unchanged individual Results ZIPs for this site. Exclude the BCCSU package, installer, loose spectra and message files. Confirm that media may be uploaded and that no identifying content is present.
2. Select **up to 20 ZIPs** per batch. A larger selection processes none. Each ZIP must fit the smaller of **5 MiB** and the site’s upload limit. Each photo or spectrum must fit **4 MiB** and any lower site restrictions. The complete request for each file, including form fields, must fit the server and proxy limits.
3. Under **Check ZIPs without importing**, select **Choose ZIPs to check**. Watch each row. The server checks ZIP structure, matching headers and members, format, sample ID, timestamp, catalogue version, file sizes and checksums. It validates the answers, attachment names and image format and looks for an existing sample or submission. For new records it checks site readiness, catalogue, editor fields, permissions and applicable media rules.
4. **Checks passed** means the check created no draft. Review any existing Result or resolve errors before proceeding. Final file reservation, write permissions, upload filters and attachment validation can still prevent the import. Record the checked list before starting the next batch, which replaces the on-screen queue.

### 11.2 Import and account for every ZIP

1. Under **Upload sample ZIPs**, use **Choose sample ZIPs** or **Drop sample ZIPs here** for the approved files. The queue submits one file at a time. Do not start a second import while a request is unresolved.
2. Watch **Queued → Uploading → Processing**. Upload progress reaching 100% means the file transferred. Wait for the server outcome. For standard numbers, check the highlighted serial including leading zeros, the full submission and the ZIP filename. Check the analysis date when shown.
3. Match each outcome to the source list. A finished batch can contain failures. Earlier successful drafts remain if a later item fails.

| Queue outcome | What to do |
| --- | --- |
| **Draft saved** | Open **Review draft** in the new tab and follow [section 12](#12-review-and-manage-test-results). The importer creates an editable draft under the importing account. |
| **Already imported** | Check the existing Result and current status. A verified repeat with the same ID, data and attachments preserves staff edits. It does not reapply fields or create another draft. |
| **Needs review** | Use **Review existing Result** if available. Changed sample data or attachments under the same ID, conflicting number, different serial padding, incomplete draft or missing or changed media can cause this. Preserve both records and refer unresolved cases. |
| **In Trash** | No new draft was saved. Ask the authorized reviewer to reconcile **Test Results → Trash** with the submission before any restoration decision. |
| **Check failed** or **Failed** | Read the row detail. Correct the indicated source or site issue. Recheck the affected ZIP. Account for later rows, which may have continued. |
| **Paused**, **WordPress busy** or **Media review needed** | Keep the ZIP, record this row and the remaining queued files, then follow [13.3](#133-wordpress-queue-interrupted). |

## 12. Review and manage Test Results

### 12.1 Review the editable draft

1. Open **Review draft** from the queue or **Today’s uploads**. If unavailable, locate the full submission title in **Test Results** using an account with appropriate access. Check its current status before editing.
2. Compare the following with the approved source. Use the desktop ZIP to check historical values if necessary. Keep the original sample identity intact.

| WordPress item | Review against the sample |
| --- | --- |
| Title, visit and location | Title equals the submission number. Check visit, testing site, collection method, **City** and province. An omitted city defaults to Vancouver and province is BC. **At location** maps to `walk-in` and **Mail-in** to `mail-in`. |
| Dates | Analysis date, collection date and export timestamp are separate metadata. The draft’s publication control does not represent the BCCSU visit time. |
| Expected and detected results | Check expected substance, Sold As details, ordered detections, Other text, percentage ranges and derived **Expected**. Review the catalogue ID when names look similar. |
| Description and intake | Check colour, texture, shape and related details, sample use, adverse events, all four strip results, alert recommendation, review flag, confirmatory status and lab where supplied. Unused strips may display blank. Missing historical advanced answers remain absent. |
| Code and notes | The client field is the code word. Check that the code, findings and notes are correct and appropriate for the site’s audience. No contact address is imported. |
| Attachments | Check **Featured Image** for the correct photo and orientation and **Spectra File** for the corresponding spectrum. An internal storage name can differ from the ZIP name. Check the actual attachment and parent Result. |

3. For **Collection method unverified**, the older ZIP had no method. The importer prefers an empty or Unknown choice where available. A required selector may show a default. In the supported classic editor, choose the verified method, or tick **Confirm the displayed collection method** if shown and known to be correct. Save and recheck. Saving an untouched default leaves it unverified. If unknown, leave it unconfirmed and refer the gap.
4. Use the editor’s draft save control for authorized edits and reopen to verify. For a changed desktop ZIP after import, compare its corrections with the existing Result and have an authorized editor amend that Result. Re-uploading cannot overwrite staff edits. Reconcile associated client messages and BCCSU reporting separately.
5. Review the site preview and media access before publication. If approval is pending, leave the Result as a draft. Only an authorized publisher should select **Publish**. New imports default to immediate publication **when Publish is chosen**. Check scheduling deliberately. Existing schedules are unaffected by the importer. Verify the final status and, when authorized, the intended public view.

**Visibility limit.** The importer uses the existing Test Results editor and site theme. The project’s reference templates can show sample codes, notes and results and omit the intake flags and lab. Actual visibility depends on the installed site. Photos and new spectra enter the Media Library and direct links may work while the Result is a draft. Older private v1.0.4 imports can instead have **Legacy OPUS spectrum → Download spectrum** for authorized staff who can read and edit that Result.

### 12.2 Use Today’s uploads

- **Refresh status** retrieves current information. **Draft**, **Published**, **Pending review**, **Scheduled** and **Private** describe the WordPress record. **Review draft** appears for editable drafts. A missing link can reflect status or permissions.
- The list uses the Vancouver day when the import finished, across staff accounts, restricted to completed Results you can read. Standard sample numbers sort by highest numeric suffix first. **Next page** shows up to 25 more rows. **First page** returns to the start.
- **×** hides one upload for your account. **Clear list** hides readable uploads across all pages through the displayed snapshot for you. The count still includes hidden items. Neither action deletes a Result or media or clears another user’s view.
- A hidden, older, inaccessible or trashed Result may be absent. Use the full title in **Test Results** and check the original ZIP before assuming an import is missing. The daily list is not a permanent handoff record.

## 13. Resolve errors and interruptions

First preserve the original ZIP, source attachments and day folder. Note the affected submission, operation, destination, exact message and any listed paths or reference in the approved staff record. Keep contact details and sensitive content out of general support requests.

### 13.1 Desktop export interrupted

1. At **Export incomplete**, read which destination succeeded, which failed and any **Files already written** or **Retained originals**. A WordPress preparation problem, such as an invalid recipient or oversized photo, can leave BCCSU saved. An independent staging problem can leave WordPress files saved.
2. If offered **Retry**, keep the same day, folder and selection. After resolving the underlying access or storage problem, select **Retry**. The app verifies completed outputs and retries the unfinished destination, or verifies both again. If completed data changed, stop and reconcile the listed files before starting a fresh export.
3. **Close** ends the current retry attempt. If the app directs you to correct the issue and re-export, return to the original tabs. Correct the cause, verify prior files and choose the required destination again. Unchanged BCCSU rows keep their original time. Check the new receipt.
4. For **Review the retained originals** or a staging cleanup warning, preserve the listed `originals` folder. Have the authorized recovery lead compare old and new files and restore only to vacant names or secure the retained originals in approved private storage. Reconcile before retrying. Never assume a cleanup warning means the export failed.
5. If **Files were written. Local history still needs to be saved.** appears, verify what exists, keep the app open, restore local write access and allow the save to finish. Do not repeat an external handoff to repair local history.

### 13.2 BCCSU day interrupted

1. Use **Package BCCSU Data** with the original Vancouver export day and day folder. A verified pending batch can be completed from the staged CSV and spectra. A committed CSV awaiting its index can be reconciled. Check the resulting totals before delivery.
2. At **Set aside the interrupted batch?**, an older incomplete export lacks a staged CSV. Review the day, path and affected samples with the lead. Choose **Cancel** if uncertain. When authorized, **Set aside** moves the unfinished journal and verified new spectra into a separate review folder while preserving the committed day.
3. At **Interrupted batch set aside**, record the review path. Reconcile each missing result against its original evidence and any existing ZIPs. Re-enter only confirmed missing work through the approved correction process, then package again. Setting files aside does not complete the report.
4. If files changed, identities disagree, or a CSV, index or spectrum is missing, preserve the whole day. Have the administrator restore a verified matching set including `.gydt-bccsu`. Never edit the index, rename a substitute spectrum or remove an unexpected file just to make packaging pass.

### 13.3 WordPress queue interrupted

1. **Cancel upload** or **Stop waiting** can leave a request with an uncertain outcome. A timeout, disconnect or sign-in interruption can do the same. Before reloading, note the current ZIP and every **Queued** entry. A server write may still complete.
2. For **WordPress busy**, wait for the other import to finish. For **Media review needed**, retain the displayed `GYDT-…` reference and pause for [administrator reconciliation](#143-reconcile-a-reserved-result-or-media). A read-only check cannot prove that temporary media was removed.
3. Use **Check again** on the paused row. After leaving the page, use **Check ZIPs without importing** with the same file. Both check without making another import. If a completed Result is found, review it. Resolve conflicts or failed checks before any new attempt.
4. If no completed import was found and the check passes, verify the earlier attempt is reconciled. In a paused import, select **Import this ZIP** only when ready to submit it explicitly. A standalone check remains read-only. Use the upload panel for a separate approved import.
5. **Skip ZIP**, when offered, advances without further submission of that item. **Stop batch** marks the remaining items **Not submitted**. Neither reverses earlier saves. Record skipped and unconfirmed items for follow-up.

### 13.4 Common messages and corrective actions

| Message or symptom | Corrective action |
| --- | --- |
| **Can’t lock local records** or **An export is using this folder** | Allow the active operation to finish. Close another app instance normally and retry. Leave lock files intact. |
| **Missing data** or no suggested submission | Hover over shortened footer errors. Verify folder, site codes, full number, positive visit, date, expected substance, texture, colour and at least one detection. Resolve a BCCSU numbering error before guessing a number. |
| **Select a substance or clear this row before exporting.** | Check the numbered row for a percentage, custom mode or detail left without a substance. Complete or remove that row. |
| **Enter an increasing percentage range** or **Answer whether the sample was used first.** | Use the format in [5.2](#52-enter-detected-substances-in-reporting-order) or leave the range blank. For an effects answer, verify the use answer or clear the unsupported effects entry. |
| **A shared draft needs the same contact method and address** | Check the original contact tab, visit, method and exact address. Split the selection or deliberately skip the entire draft. |
| **Can’t attach this photo**, disconnected camera or **Original photo unchanged** | Check JPEG type, size and dimensions. For Windows use **Retry camera**, **Camera settings** or **Browse JPG…**. Check the prior and target names before any rename. |
| **BCCSU export blocked by OPUS settings**, missing or unreadable `.0` | Check source separation, exact filename and case, size, access and OPUS locks. Confirm the correct submission. Use the verified archived file if appropriate. |
| **Sample number … has already been used**, different zero padding or conflicting output names | Compare the original ID, submission, site, analysis day, open copies and prior exports. Reopen the correct ZIP for a correction. Never add zeros or create a different ID to evade a conflict. |
| **Export day changed**, changed folder or different volume | Confirm the clock, select the appropriate local day folder again and restart after reviewing saved outputs. Use the original day for an existing BCCSU correction. |
| **No staged results**, **Wrong BCCSU day**, changed CSV, extra or missing file | Verify a BCCSU destination was actually saved. Check parent folder and day, then follow [13.2](#132-bccsu-day-interrupted). |
| **Can’t open this ZIP**, unsupported fields, invalid headers, catalogue or checksum mismatch | Verify the software versions, correct site profile and original individual format-1 ZIP. Obtain the intact export or regenerate from the verified sample. Do not patch or recompress it. |
| WordPress upload exceeds limit or arrived incomplete | Check the displayed site limit and individual ZIP size. Reduce an oversized source photo if authorized and re-export. A smaller batch cannot fix an oversized individual ZIP. For an interrupted write, check first. |
| WordPress request expired, missing access, unavailable editor fields or mismatched substance | Record pending work, sign back in or reload as appropriate. Check uncertain items before resubmission. Have the administrator verify capabilities, ACF, catalogue and server configuration. Keep the correct findings intact. |

## 14. Install and maintain the software

**Administrators only.** Use the authorized maintenance, backup and recovery process. Confirm the site and deployment approval before making changes. Use synthetic samples in an isolated, representative QA environment for deployment checks.

### 14.1 Confirm site readiness and permissions

| Area | Required checks for importer 1.1.3 |
| --- | --- |
| WordPress and PHP | WordPress 6.2 or newer with database identifier support, 64-bit PHP 8.1 or newer, mysqli, SimpleXML, zlib for compressed members, GD with strict JPEG decoding and GD WebP for WebP photos. Check memory, timeouts, disk space, upload and POST limits and writable temporary and uploads directories. |
| Site configuration | Vancouver timezone (`America/Vancouver` or `Canada/Pacific`), existing `results` post type, compatible Advanced Custom Fields (ACF) setup, supported city choices and matching published substance IDs and slugs. Verify active field keys, types, choices, the writable **Expected** Yes/No control and **Spectra File** file field. BCCSU needs no extra WordPress fields. |
| Database | Transactional InnoDB posts, postmeta, terms, term taxonomy, term relationships and options tables. Require advisory locks, an idle verifiable autocommit session and no persistent external object cache. MariaDB uses session transaction state. MySQL 8 requires readable Performance Schema threads, transaction events, instruments and consumers with transaction tracking enabled. Unverifiable state stops import. |
| Import account | Signed in with the Test Results post type’s create and edit capabilities. The account must be able to edit the resulting draft. Existing-record review requires the applicable read and edit rights. History respects read access. Verify publishing rights and approval separately. |
| Media | Photo and spectrum imports require `upload_files` plus applicable Result access. Confirm site MIME, size and ACF rules, including `.0` as `application/octet-stream` for spectra. The plugin does not grant upload rights or expand the site allowlist. Confirm whether public direct media access is acceptable before use. |
| Diagnostics | On **Import Sample Results**, accounts with `manage_options` can expand **Import requirements** to inspect reported runtime settings. Plugin installation, activation and updates require the appropriate WordPress administrative rights. |

### 14.2 Install or update in the correct order

1. Obtain the matching assets and `SHA256SUMS.txt` from the [published v1.1.3 release](https://github.com/csd113/GYDT-Reporting/releases/tag/v1.1.3). Use the named release packages, never a repository source archive. Compare each exact filename and SHA-256 with its manifest entry. On macOS, for example, run `shasum -a 256 GYDT-Sample-Results-Importer-v1.1.3.zip`. On Windows use `Get-FileHash -Algorithm SHA256 -LiteralPath .\GYDT-Sample-Reporting-v1.1.3-windows-x64.zip`. Stop on missing or conflicting evidence.
2. **Install the importer first.** In **Plugins → Add New Plugin → Upload Plugin**, select the verified `GYDT-Sample-Results-Importer-v1.1.3.zip` and choose **Install Now**. For a first installation choose **Activate Plugin**. For a manual upgrade leave the existing plugin active, verify the plugin name and higher version in the replacement prompt and choose **Replace current with uploaded**. Do not delete or deactivate it first.
3. Confirm **GYDT Sample Results Importer** is active at **1.1.3** in **Plugins → Installed Plugins**. Check **Test Results → Import Sample Results** and its version using an authorized import account. Inspect the readiness information and resolve incompatibilities before workstation rollout.
4. Extract the matching desktop download on each authorized workstation. Windows x64 uses `GYDT-Sample-Reporting-v1.1.3-windows-x64.zip` and `GYDT Sample Reporting.exe`. Apple Silicon uses `GYDT-Sample-Reporting-v1.1.3-macos-arm64.zip` and `GYDT Sample Reporting.app`. Follow local software controls if the operating system blocks opening. No separate profile installation is needed.
5. Confirm **Settings** reports 1.1.3 and recheck site, codes, daily folder and attachment options. In QA, check an authorized synthetic ZIP, import it, verify the resulting draft, attachments and repeat detection. Check BCCSU packaging separately if used. Do not publish, contact clients or deliver training files.

**Future updates.** When an approved version is offered, an administrator can use **Plugins → Installed Plugins → Update now**. The updater checks up to 20 recent public releases for the highest eligible stable importer, independently of the latest desktop version. Successful lookups are cached for six hours and unsuccessful ones for 15 minutes. It verifies the package URL, size, SHA-256, identity and version. It does not enable automatic updates. If verification fails, stop and investigate. If discovery is unavailable, imports can continue and the verified manual route remains available. Older 1.1.0 and 1.1.1 updaters can miss importer-only releases.

### 14.3 Reconcile a reserved Result or media

1. Preserve the original ZIP, reported reference, queue status and previous attempts. For **Media review needed**, match the `GYDT-…` reference to the PHP error log. Check the applicable WordPress upload locations for `gydt-<sample ID>` and the temporary directory for files beginning with the reference. Photo and spectrum folders can be in different upload months.
2. Reconcile the sample ID and full submission with the original data and media fingerprint, Result status, completion marker, Featured Image and Spectra File records and files as applicable. Check for an incomplete draft, Trash, multiple claims, different padding, missing attachments and retained files without Media Library entries. WordPress may use a stable alternate storage name when it would otherwise sanitize the source name.
3. Do not delete or adopt a reserved folder, clear a marker, remove a draft or replace media on a guess. If ownership or the write outcome cannot be established, keep the item on hold for the responsible maintainer. Use authorized recovery procedures and record the findings.
4. After reconciliation, use **Check again** or the check-only picker. A passed check cannot establish that temporary files were cleaned up. Review a completed Result if found. Permit a separate import action only when no completed import exists and the reservation issue is resolved.

## 15. Reconcile records and complete quality checks

Use the approved staff record for evidence. The following is a proposed checklist for approval. Keep the minimum information needed to reconcile the work. Never use the client message or public notes as an internal log.

### Before export

- [ ] Full submission, site, visit, dates, method and purchase city match the source. Linked samples have separate identities.
- [ ] Expected substance, physical description, ordered detections, ranges, four strips, use and adverse events agree with the record.
- [ ] Advanced answers, lab and any local review actions are accounted for.
- [ ] For BCCSU, the disposal entry matches what staff witnessed for each sample. The other fixed values have been checked. Any discrepancy or uncertainty has been referred to the daily lead before reporting.
- [ ] Code words, notes, photos and spectra have been checked for accuracy and privacy. Exact spectrum names match.
- [ ] Folder, destination, selected samples, recipient and draft choice are correct.

### Before leaving the sample

- [ ] Receipt paths and counts match the intended outputs. All omissions, conflicts, incomplete saves and retained originals have a disposition.
- [ ] Each required WordPress ZIP has a recorded import outcome and Result status or is assigned for follow-up. Publication, if required, has separate authorization.
- [ ] Each client draft has been checked locally. Contact permission and actual send, hold or skip status are recorded through the approved process.
- [ ] Any correction is reconciled across desktop files, WordPress, BCCSU and prior communications. No duplicate handoff is pending.

### At day end

- [ ] Reconcile submissions by full number and destination, including BCCSU-only entries, WordPress-only fallbacks, skipped ZIPs and unresolved queue items.
- [ ] Match the CSV record count with the expected submissions and exact spectra. Check the final package day, path, version and contents.
- [ ] Record delivery and acknowledgement or name the responsible person for outstanding work. Preserve the day folder with recovery data, originals and any unresolved evidence under the approved retention rules.
- [ ] Check all open tabs before quitting. Secure local drafts, source folders, exports and the workstation. Follow the approved site sign-out procedure.

**Suggested reconciliation fields** are the day and site, submission and visit, operator or reviewer, required destinations, receipt filenames, Result reference and status, message disposition, daily package version and count, delivery evidence, exception owner and resolution date. Keep direct contact details out of this record unless specifically required and authorized.

## 16. Decisions for approval

These questions require local decisions. The software supplies no organizational approval, retention schedule or receiver agreement.

| Decision owner to assign | Questions to resolve |
| --- | --- |
| Operations lead | Who owns and approves this SOP? Which assignments, submission codes and cross-workstation numbering controls apply? Which samples require each destination, photo or spectrum? |
| Reporting and quality leads | Who confirms uncertain answers, alerts, review flags, confirmatory status and lab selection? How should staff reconcile inaccurate fixed values or incomplete records, including unverified automatic **Yes** entries for client disposal in reports already delivered? |
| Privacy and communications leads | What contact consent, identity checks, permitted viewers, accounts, channels and message approval apply? How are corrections, unintended disclosures and exposed media handled? |
| WordPress owner | Who may import, review, publish, schedule or correct a Result? Which fields and media may be visible, and what is the escalation path for reserved or conflicting records? |
| BCCSU lead | Has the receiver accepted the schema, defaults, omitted fields, spectrum rules and local timestamps? Which transfer route, deadline, acknowledgement and replacement procedure apply? |
| Records and IT leads | Where are the controlled copy, evidence, exports, drafts, originals and backups kept? Who owns restoration, access review, retention and authorized disposal? |

## 17. Feature and source index

**Version basis.** [Published v1.1.3](https://github.com/csd113/GYDT-Reporting/releases/tag/v1.1.3) is pinned to [`5367473c9541393fa52be3c93a5752f4aca18e4a`](https://github.com/csd113/GYDT-Reporting/commit/5367473c9541393fa52be3c93a5752f4aca18e4a). The release was published on 2026-12-30 UTC. The production importer ZIP inspected for this revision was 74,704 bytes with SHA-256 `4ebcd704472ec2afd30ee652810cc01ebc388048d597ba3857a46aff4807e3f5`.

**Development comparison.** The `1.1.4-dev` base commit [`9b72b9e7b41480e17e26799d72e4b33fbbdc3f3c`](https://github.com/csd113/GYDT-Reporting/commit/9b72b9e7b41480e17e26799d72e4b33fbbdc3f3c) differs from the release only in the release branch rollover workflow. The local desktop changes below are unreleased. The WordPress importer is unchanged.

### Client disposal in the unreleased desktop app only

1. Open **Advanced** on the sample tab. For **Did staff see the client dispose of this sample?**, every new sample starts at **No**. This includes **New sample in this visit**. Select **Yes** only if staff directly saw the client dispose of that sample.
2. Use **BCCSU only** or **WordPress + BCCSU** to save this answer in `testresults.csv`. The answer stays out of the Results ZIP and client messages. A WordPress-only export leaves a new **Yes** or a change to a saved daily answer unsaved. Check the receipt and resolve the warning before closing.
3. When reopening a Results ZIP, the app restores the answer from a matching daily row if it can find one. A ZIP alone opens at **No**. For a correction, make the original day available before reopening. Verify any older **Yes** against the source record. Changing the default leaves existing rows intact.
4. On re-export, verify the proposed change to `TECHNICIAN_WITNESS_DISPOSAL` and follow [section 9.3](#93-review-changes-before-writing). A local correction does not update an already delivered package.

### Published feature references

| Look up | Procedure | Published reference |
| --- | --- | --- |
| Roles, startup, settings, sites and numbering | [1–4](#1-purpose-scope-and-responsibilities) | [Staff guide](https://github.com/csd113/GYDT-Reporting/blob/v1.1.3/README.md), [embedded profile](https://github.com/csd113/GYDT-Reporting/blob/v1.1.3/data/embedded-profile/profile.json), [desktop state](https://github.com/csd113/GYDT-Reporting/blob/v1.1.3/src/desktop/mod.rs), [numbering](https://github.com/csd113/GYDT-Reporting/blob/v1.1.3/src/desktop/store.rs), [update notice](https://github.com/csd113/GYDT-Reporting/blob/v1.1.3/src/desktop/updates.rs) |
| Form choices, validation and advanced intake | [5](#5-enter-results-and-intake) | [Screen labels](https://github.com/csd113/GYDT-Reporting/blob/v1.1.3/src/desktop/ui.rs), [choices](https://github.com/csd113/GYDT-Reporting/blob/v1.1.3/src/model.rs), [form conversion](https://github.com/csd113/GYDT-Reporting/blob/v1.1.3/src/desktop/model.rs), [cities](https://github.com/csd113/GYDT-Reporting/blob/v1.1.3/data/purchase-cities.txt), [intake](https://github.com/csd113/GYDT-Reporting/blob/v1.1.3/src/reporting.rs) |
| Photo and spectrum handling | [6](#6-add-photos-and-spectra) | [JPEG and WebP](https://github.com/csd113/GYDT-Reporting/blob/v1.1.3/src/photo.rs), [Windows capture](https://github.com/csd113/GYDT-Reporting/blob/v1.1.3/src/desktop/webcam.rs), [original rename](https://github.com/csd113/GYDT-Reporting/blob/v1.1.3/src/desktop/windows.rs), [OPUS](https://github.com/csd113/GYDT-Reporting/blob/v1.1.3/src/opus.rs) |
| Destinations, contact, receipts and editing | [7–9](#7-select-destinations-and-export) | [Batch export](https://github.com/csd113/GYDT-Reporting/blob/v1.1.3/src/desktop/export.rs), [Results ZIP](https://github.com/csd113/GYDT-Reporting/blob/v1.1.3/src/package.rs), [messages](https://github.com/csd113/GYDT-Reporting/blob/v1.1.3/src/draft.rs), [unsaved entries](https://github.com/csd113/GYDT-Reporting/blob/v1.1.3/src/desktop/saved.rs), [reopening](https://github.com/csd113/GYDT-Reporting/blob/v1.1.3/src/desktop/archive.rs) |
| Daily records, corrections and recovery | [10](#10-package-the-bccsu-day), [13](#13-resolve-errors-and-interruptions) | [CSV mapping](https://github.com/csd113/GYDT-Reporting/blob/v1.1.3/src/csv_row.rs), [day and package](https://github.com/csd113/GYDT-Reporting/blob/v1.1.3/src/desktop/bccsu.rs), [day recovery](https://github.com/csd113/GYDT-Reporting/blob/v1.1.3/src/desktop/bccsu/recovery.rs), [file replacement](https://github.com/csd113/GYDT-Reporting/blob/v1.1.3/src/files.rs) |
| Import, review, permissions, media and maintenance | [11–14](#11-check-and-import-results-zips) | [Importer guide and field mapping](https://github.com/csd113/GYDT-Reporting/blob/v1.1.3/wordpress/README.md), [production changes](https://github.com/csd113/GYDT-Reporting/tree/v1.1.3/wordpress/production-patches), [release inventory](https://github.com/csd113/GYDT-Reporting/blob/v1.1.3/RELEASE.md), [release notes](https://github.com/csd113/GYDT-Reporting/blob/v1.1.3/CHANGELOG.md) |
| Quality checks and organizational approvals | [15–16](#15-reconcile-records-and-complete-quality-checks) | Proposed controls for local approval. Confirm against the organization’s current procedures. |

The [published importer package](https://github.com/csd113/GYDT-Reporting/releases/download/v1.1.3/GYDT-Sample-Results-Importer-v1.1.3.zip) is the source for the exact import page, queue and history controls (`gydt-sample-results-importer.php`, `queue.js`, `import-history.php`), validation and draft handling (`zip.php`, `contract.php`, `import.php`, `acf-contract.php`, `submission-lock.php`), media (`media.php`, `spectrum.php`) and updates (`updater.php`).

**Limits of this revision.** The review of published version 1.1.3 is based on source and documentation. It does not certify an installed workstation, live site, theme, permissions, instrument output, receiver acceptance or delivery. Older desktop readers and importers can reject the added 1.1.3 fields even though the Results format number remains 1. The importer can preserve historic Bar, Pill and Rock texture values where supported. The desktop accepts only its current texture list. Escalate incompatible archives without changing the original.

[Return to contents](#contents)
