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

Leave the existing plugin active. On WordPress 6.2 or newer, use
**Plugins → Add New Plugin → Upload Plugin**, select the verified production
v1.1.1 ZIP, then choose **Replace current with uploaded**. Do not deactivate or
delete the installed plugin first. The replacement uses the same plugin folder.

After installing v1.0.4 or newer, on WordPress 5.8 or newer, an administrator can use
**Plugins → Installed Plugins → Update now** for later stable GYDT releases.
The importer checks the public GYDT GitHub repository and accepts only the
exact production ZIP and its verified release SHA-256. This does not enable
automatic updates. Sites that block outbound GitHub access can keep using the
verified manual ZIP replacement. An unavailable update service does not stop
imports.

Desktop v1.0.8 carries the byte-identical v1.0.7 importer. Check the plugin
header separately from the desktop version. Older update code can miss that
asset. The development updater pins that carry to the approved checksum and
cross-checks later carries against the original stable release before offering
the actual plugin version. An older installed updater cannot acquire this
logic until an administrator installs a version containing it.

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

Today’s uploads use the Vancouver day at finalization. **Next page** loads
up to 25 more rows. **Clear list** hides all pages for the current operator
through the displayed snapshot. It does not delete Results or media.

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
