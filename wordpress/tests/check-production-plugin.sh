#!/bin/sh
set -eu

[ "$#" -eq 1 ] || { printf 'Usage: %s path/to/production-installer.zip\n' "$0" >&2; exit 2; }
test_dir=$(cd -P "$(dirname "$0")" && pwd)
stage=$(mktemp -d "${TMPDIR:-/tmp}/gydt-plugin-check.XXXXXXXX")
trap 'rm -rf "$stage"' EXIT
trap 'exit 1' HUP INT TERM
UNZIP= UNZIPOPT= unzip -q "$1" -d "$stage"
plugin="$stage/gydt-sample-results-importer"
digest=$(shasum -a 256 < "$1")
if [ "${digest%% *}" = 929b0b3822814438b91a77fc501d55dff093a6e6a660b7326d7c12780828d61d ]; then
    version=1.0.7
    count=12
else
    version=1.1.2
    count=13
fi
[ "$(find "$plugin" -type f | wc -l | tr -d ' ')" -eq "$count" ]
[ "$(sed -n '/^ \* Version: /p' "$plugin/gydt-sample-results-importer.php")" = " * Version: $version" ]
for f in "$plugin/"*.php; do php -l "$f"; done
node --check "$plugin/queue.js"
if [ "$version" != 1.0.7 ]; then
    node "$test_dir/check-queue.js" "$plugin/queue.js"
    php "$test_dir/check-import-correctness.php" "$plugin"
    php "$test_dir/check-updater.php" "$plugin"
fi
python3 -B "$test_dir/make-production-fixtures.py" "$stage" "$plugin/substances-catalog.xml" "$version"
php "$test_dir/check-production-package.php" "$plugin" "$stage"
php "$test_dir/check-acf-contract.php" "$plugin"
php "$test_dir/check-native-spectra.php" "$plugin" "$version"
php "$test_dir/check-import-history.php" "$plugin"
for case in timeout ambient external-after-lock clear state-unknown rollback-failed dirty-release; do
    php "$test_dir/check-submission-lock.php" "$case" "$plugin" "$version"
done
