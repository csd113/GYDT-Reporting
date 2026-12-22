# Production WordPress importer

The importer ZIP is separate from the desktop app. Download the matching
installer and checksum from [GYDT Sample Reporting Releases](https://github.com/csd113/GYDT-Reporting/releases).
Desktop v1.0.4 or newer requires production importer v1.0.4 or newer to upload ZIPs containing
OPUS spectra. Older ZIPs without spectra remain supported.

Purchase city overrides require the matching importer. It writes to the existing
**City** selector on the Test Result using the site's supported choices, not to
a new field. ZIPs that omit the city retain the Vancouver default.

Starting with v1.0.5, new OPUS imports use the existing **Spectra File** field on the Test
Result and appear in the Media Library like manual uploads. They are not
staff-only by default. Direct links to photos and spectra may work even
while the Result is a draft. Review the site's media access policy first. The importer does not
add file types to the site’s allowlist or give anyone upload permission.
For spectra previously imported by v1.0.4, the **Legacy OPUS spectrum** box
keeps the existing staff-only download available on those Results only.

## Upgrade the existing importer

**One-time manual upgrade for older installations.** The updaters shipped in
v1.1.0 and v1.1.1 check GitHub Latest. They can miss a WordPress-only release
while Latest points to the desktop app. The published
[v1.1.1 importer](https://github.com/csd113/GYDT-Reporting/releases/tag/v1.1.1)
fixes immediate publishing but still has the old updater. A site cannot use
the new discovery logic until it receives a plugin that contains it.
The development build still identifies as v1.1.1. Changed code must ship
under a distinct, higher version before it can be offered as an upgrade.

1. Choose the intended stable release on the
   [releases page](https://github.com/csd113/GYDT-Reporting/releases).
   For the discovery fix, wait for a newer release that includes it. Download
   its production importer ZIP and `SHA256SUMS.txt` from the same tag.
2. Verify the exact ZIP filename and SHA-256 against its manifest entry.
   For a WordPress-only release, run `shasum -a 256 -c SHA256SUMS.txt` in
   the directory containing the two files. For a full release, run
   `shasum -a 256 GYDT-Sample-Results-Importer-vX.Y.Z.zip` with the actual
   filename and compare the matching row. Stop on any mismatch. Maintainers
   should also run the [release preflight](../RELEASE.md).
3. On WordPress 6.2 or newer, leave the plugin active. Use
   **Plugins → Add New Plugin → Upload Plugin**, select the verified ZIP,
   confirm the plugin name and higher version, then choose
   **Replace current with uploaded**. Check the installed version afterwards.
   Do not deactivate or delete the existing plugin first.

Once the corrected updater is installed, an administrator can use
**Plugins → Installed Plugins → Update now**. The updater checks up to 20
recent public releases and selects the highest eligible stable **plugin**
version, independent of desktop Latest. A successful lookup is cached for
six hours and a failed lookup for 15 minutes. A carried plugin must match
the original stable release in size and SHA-256, with at most one additional
tag lookup. Desktop v1.0.8 carries the pinned v1.0.7 ZIP.

The updater checks the exact download URL, size, SHA-256, plugin identity
and version before handing the ZIP to WordPress. Conflicting evidence blocks
the update. This does not enable automatic updates. If GitHub is unavailable
or blocked, imports continue and the verified manual route remains available.

## Importer 1.1.0

The importer uses the established Results ZIP and existing Expected field.
It matches catalogue IDs in detected results and accepts JPEG or WebP on
supported sites. BCCSU reporting needs no WordPress fields or ACF changes.

The importer requires WordPress
6.2+, 64-bit PHP 8.1+, mysqli, SimpleXML, zlib for compressed members and GD
JPEG with strict decoding for photos. The site needs a Vancouver timezone,
the matching Results and ACF configuration, writable temporary and uploads
directories, native MIME permissions, transactional InnoDB tables, advisory
locks and no persistent external object cache. MariaDB exposes session
transaction state directly. MySQL 8 needs readable Performance Schema threads,
transaction events, instruments and consumers with transaction tracking enabled.
If the session cannot be verified, importing stops before the write.

Choose up to 20 ZIPs at a time. The smaller of 5 MiB and the WordPress limit
applies to each ZIP. Each photo and OPUS member can use up to 4 MiB. The
server must also accept the complete multipart request. Host and proxy
limits can be lower. **Check ZIPs without importing** runs the same
read-only readiness checks. Creation, exclusive reservation, upload filters
and final ACF attachment validation still run at import time.

An interrupted write pauses the queue. **Check again** sends a read-only
check. Review an existing Result or explicitly choose **Import this ZIP**
only when the check passes. Do not delete a reserved folder or an incomplete
draft on a guess. Reconcile the sample ID, submission, completion marker and
both attachment records first. New media uses a separate folder per sample
and a stable storage name when the WordPress sanitizer would change the ZIP
name. Imported titles and the original ZIP remain unchanged.

**Media review needed** pauses the batch. Keep the ZIP and give the reference
to an administrator. After a rollback, files can remain on disk without a
Media Library entry. Match the reference in the PHP error log to the
`gydt-<sample ID>` upload folder and check the WordPress temporary directory
for files beginning with the reference. Confirm ownership and reconcile the
files before using **Check again**. A successful check cannot verify that
temporary files were removed. Retrying an import always takes a separate click.

Format-1 ZIPs omit the collection method. New drafts use an empty or Unknown
choice where available. If the selector needs a default, it remains **unverified**
until staff choose a different method or explicitly confirm it. Saving an
untouched default leaves the `_gydt_collection_unverified` metadata in place.
Existing Results and manual entries are unchanged.

Today’s uploads use the Vancouver day at finalization. The count includes
all completed Results you can read, even those you hide. **Next page** loads
up to 25 more rows. **Clear list** hides readable uploads across all pages
through the displayed snapshot for you only. It does not delete Results or media.

## Build and validate a candidate locally

Download the [released production importer v1.0.2](https://github.com/csd113/GYDT-Reporting/releases/download/v1.0.2/GYDT-Sample-Results-Importer-v1.0.2.zip).
The builder verifies the exact release checksum, applies the reviewed patches
in order, and writes a new ZIP. It does not publish or install anything.

```sh
./wordpress/build-production-plugin.sh /path/to/GYDT-Sample-Results-Importer-v1.0.2.zip /path/to/GYDT-Sample-Results-Importer-v1.1.1.zip
./wordpress/tests/check-production-plugin.sh /path/to/GYDT-Sample-Results-Importer-v1.1.1.zip
```

The package check uses PHP CLI with GD, mysqli and zlib, Node.js and Python 3.
For the optional database contract, point the extracted plugin at an isolated
disposable QA database named `gydt_synthetic` using the test-only hostnames
`qa-mysql` or `qa-mariadb` on a private test network. Run
`php wordpress/tests/check-database.php /path/to/extracted/plugin qa-mysql`
and repeat for MariaDB. Full upload,
permission, and publishing checks belong on a local WordPress clone with
synthetic data. Never add site backups, staff records, or credentials to this
repository.
