<?php

declare(strict_types=1);

use GYDT\SampleResults\Spectrum;
use GYDT\SampleResults\MediaFiles;
use GYDT\SampleResults\MediaReview;

$allowed = true;

function wp_check_filetype(string $name): array
{
    return ['type' => $GLOBALS['allowed'] && str_ends_with($name, '.0') ? 'application/octet-stream' : false];
}

function wp_doing_ajax(): bool
{
    return false;
}

require $argv[1] . '/spectrum.php';
$resolve = new ReflectionMethod(Spectrum::class, 'acceptValidatedZero');
$zero = ['ext' => '0', 'type' => 'application/octet-stream', 'proper_filename' => false];
$file = '3-990-2026-11-27-810.0';

function check(array $expected, array $actual): void
{
    if ($actual !== $expected) {
        throw new RuntimeException('Unexpected validation change for a native Spectra File.');
    }
}

check(array_replace($zero, ['ext' => '.0']), $resolve->invoke(null, $zero, $file));
check($zero, $resolve->invoke(null, $zero, $file . '.jpg'));
check($zero, Spectrum::manualZeroExtension($zero, '/not-an-http-upload', $file));
foreach ([
    ['type' => false],
    ['ext' => false],
    ['ext' => '1'],
    ['type' => 'text/html'],
    ['proper_filename' => 'alternate.0'],
] as $override) {
    $input = array_replace($zero, $override);
    check($input, $resolve->invoke(null, $input, $file));
}
$allowed = false;
check($zero, $resolve->invoke(null, $zero, $file));
fwrite(STDOUT, "The numeric compatibility fix preserves native MIME validation and site upload rules.\n");

if (($argv[2] ?? null) === '1.0.7') {
    exit(0);
}

// Exercise exclusive reservations and rollback against private synthetic files.
require $argv[1] . '/contract.php';
require $argv[1] . '/media.php';
require $argv[1] . '/import.php';
function wp_upload_dir($date, $create = true): array { return ['path'=>$GLOBALS['root'], 'url'=>'https://synthetic.invalid/']; }
function get_temp_dir(): string { return $GLOBALS['root']; }
function wp_tempnam($name): string { return tempnam(get_temp_dir(), 'part'); }

$root = sys_get_temp_dir() . '/gydt-media-' . bin2hex(random_bytes(10));
if (!mkdir($root, 0700)) {
    throw new RuntimeException('Cannot create scratch folder.');
}
$owner = new MediaFiles('00000000-0000-4000-8000-000000000001');
$owner->check('2026-11-23');
$temporary = $owner->temporary('sample.jpg');
check([true, false], [$owner->cleanupTemps(), file_exists($temporary)]);
// Model a recorded folder and handle, without connecting to a database.
$dir = $root . '/gydt-00000000-0000-4000-8000-000000000001';
mkdir($dir);
$stat = stat($dir);
(new ReflectionProperty(MediaFiles::class, 'directories'))->setValue($owner, [$dir=>[$stat['dev'], $stat['ino']]]);
try {
    $owner->check('2026-11-23');
    throw new RuntimeException('Existing reservation accepted.');
} catch (MediaReview $warning) {
    check([false, true], [str_contains($warning->getMessage(), $root), str_contains($warning->getMessage(), 'Reference GYDT-')]);
}
$file = "$dir/sample.jpg";
$stream = fopen($file, 'x+b');
$owner->created($file, $stream);
fclose($stream);
check([true], [$owner->owns($file)]);
$other = "$dir/sample-150x150.jpg";
file_put_contents($other, 'not registered');
$temp = $owner->temporary('sample.0');
rename($temp, $temp . '.original');
file_put_contents($temp, 'replacement');
$log = "$root/cleanup.log";
ini_set('error_log', $log);
check([false, false, true], [$owner->rollback(), file_exists($file), file_exists($other)]);
check(['replacement'], [file_get_contents($temp)]);
$entry = file_get_contents($log);
check([true, true, true], [
    str_contains($entry, basename($dir)), str_contains($entry, 'photo, spectrum'),
    str_contains($entry, 'reserved uploads and temporary files'),
]);
unlink($temp);
unlink($temp . '.original');
unlink($log);
unlink($other);
rmdir($dir);
rmdir($root);
echo "Media cleanup preserved the unregistered lookalike.\n";
