<?php
// Exercise the production update filter with static release metadata, offline.
use GYDT\SampleResults\Updater;

require $argv[1] . '/updater.php';
const MINUTE_IN_SECONDS = 60;
const HOUR_IN_SECONDS = 3600;
const REPO = 'https://github.com/csd113/GYDT-Reporting';
const API = 'https://api.github.com/repos/csd113/GYDT-Reporting/releases';
const LIST_URL = API . '?per_page=20';
const PLUGIN = 'gydt-sample-results-importer/gydt-sample-results-importer.php';
const CARRIED = 'sha256:929b0b3822814438b91a77fc501d55dff093a6e6a660b7326d7c12780828d61d';

function get_site_transient($key) { return $GLOBALS['cache'][$key] ?? false; }
function set_site_transient($key, $value, $ttl) {
    if ($ttl !== ($value === [] ? 15 * MINUTE_IN_SECONDS : 6 * HOUR_IN_SECONDS)) {
        throw new RuntimeException('Unexpected metadata cache lifetime.');
    }
    $GLOBALS['cache'][$key] = $value;
}
class WP_Upgrader {}
class Plugin_Upgrader extends WP_Upgrader {}
class WP_Error {
    public function __construct(public string $code, public string $message) {}
}
function get_file_data($file, $headers) { return ['Version' => '1.1.0']; }
function wp_tempnam($name) { return $GLOBALS['temporary'] = tempnam(sys_get_temp_dir(), 'gydt-updater-'); }
function wp_delete_file($file) { unlink($file); }
function is_wp_error($response) { return $response === null || $response instanceof WP_Error; }
function wp_remote_retrieve_response_code($response) { return is_int($response) ? $response : 200; }
function wp_remote_retrieve_body($response) {
    return is_string($response) ? $response : json_encode($response, JSON_THROW_ON_ERROR);
}
function wp_safe_remote_get($url, $options) {
    if ($options['stream'] ?? false) {
        if ($url !== $GLOBALS['packageUrl'] || $options['redirection'] !== 0 || $options['decompress'] !== false
            || $options['filename'] !== $GLOBALS['temporary'] || $options['limit_response_size'] !== $GLOBALS['size'] + 1) {
            throw new RuntimeException('Unexpected package request.');
        }
        file_put_contents($options['filename'], $GLOBALS['bytes']);
        return 200;
    }
    if ($options['timeout'] > 5 || $options['redirection'] !== 0 || $options['limit_response_size'] > 512 * 1024 + 1
        || isset($options['headers']['Authorization'])) {
        throw new RuntimeException('Expected a bounded public metadata request.');
    }
    $GLOBALS['requests'][] = $url;
    return $GLOBALS['metadata'][$url] ?? null;
}

function releaseData($tag, $version, $hash = CARRIED) {
    $name = 'GYDT-Sample-Results-Importer-v' . $version . '.zip';
    return ['tag_name' => "v$tag", 'draft' => false, 'prerelease' => false, 'published_at' => '2026-01-01T00:00:00Z',
        'assets' => [
            ['name' => $name, 'state' => 'uploaded', 'digest' => $hash, 'size' => 12000,
                'browser_download_url' => REPO . "/releases/download/v$tag/$name"],
            ['name' => 'SHA256SUMS.txt', 'state' => 'uploaded'],
            ['name' => "GYDT-Sample-Reporting-v$tag-macos-arm64.zip", 'state' => 'uploaded'],
            ['name' => "GYDT-Sample-Reporting-v$tag-windows-x64.zip", 'state' => 'uploaded'],
        ]];
}

function expectUpdate($releases, $installed, $expected, $tag = null, $originals = []) {
    global $cache, $metadata, $requests, $latest;
    $cache = ['gydt_importer_latest_release_v2' => []];
    $metadata = [API . '/latest' => $latest, LIST_URL => $releases] + $originals;
    $requests = [];
    $tag ??= $expected;
    for ($i = 0; $i < 2; ++$i) {
        $result = Updater::available(false, ['Version' => $installed, 'UpdateURI' => REPO], PLUGIN);
        if ($expected === null ? $result !== false : (($result['version'] ?? null) !== $expected
            || $result['url'] !== REPO . "/releases/tag/v$tag"
            || $result['package'] !== REPO . "/releases/download/v$tag/GYDT-Sample-Results-Importer-v$expected.zip")) {
            throw new RuntimeException("Unexpected update for installed version $installed on pass $i.");
        }
        if ($requests !== [LIST_URL, ...array_keys($originals)]) {
            throw new RuntimeException('Unexpected metadata requests ' . json_encode($requests));
        }
        $metadata = []; // A second call must use the cached decision, including failures.
    }
}

$fixtures = json_decode(file_get_contents(__DIR__ . '/../../tests/release-inventories.json'), true, 12, JSON_THROW_ON_ERROR);
[$full, $only] = $fixtures['releases'];
$latest = array_column($fixtures['releases'], null, 'tag_name')[$fixtures['latest']];
$requests = [];
$headers = ['Version' => '1.1.0', 'UpdateURI' => REPO];
if (Updater::available('keep', $headers, 'other/plugin.php') !== 'keep'
    || Updater::available('keep', ['UpdateURI' => 'https://example.invalid'] + $headers, PLUGIN) !== 'keep'
    || Updater::available(false, ['Version' => 'invalid'] + $headers, PLUGIN) !== false || $requests) {
    throw new RuntimeException('Unexpected lookup or replacement for a different plugin or invalid installation.');
}
expectUpdate([$full, $only], '1.1.0', '1.1.1');
if (Updater::available(false, ['Version' => '1.1.1'] + $headers, PLUGIN) !== false || $requests !== [LIST_URL]) {
    throw new RuntimeException('A cached update was offered after installation.');
}
expectUpdate([$only, $full], '1.1.1', null);
expectUpdate([$only, $full], '1.2.0', null);
expectUpdate([$full], '1.1.0', null);
expectUpdate([$full], '1.0.8', '1.1.0');
expectUpdate([$only], '1.1.1-dev', '1.1.1');
$joint = releaseData('1.1.2', '1.1.2');
expectUpdate([$joint, $only, $full], '1.1.1', '1.1.2');
expectUpdate([$joint, $only, $full], '1.1.2', null);
$newer = releaseData('1.1.10', '1.1.10');
expectUpdate([$joint, $newer, $only], '1.1.1', '1.1.10');
expectUpdate([releaseData('2.0.0', '1.1.0', $full['assets'][2]['digest']), $only, $full], '1.1.0', '1.1.1');

foreach (['draft' => true, 'prerelease' => true, 'published_at' => null, 'tag_name' => 'v1.1.10-rc1'] as $key => $value) {
    $bad = $newer;
    $bad[$key] = $value;
    expectUpdate([$bad, $only], '1.1.0', '1.1.1');
    expectUpdate([$bad], '1.1.0', null);
}
$page = array_map(fn($i) => releaseData("1.1.$i", "1.1.$i"), range(1, 20));
expectUpdate($page, '1.1.0', '1.1.20');
foreach ([null, 403, 500, [], $only, '{', 'null', [null], [$only, $only],
          [...$page, $full], json_encode([$only]) . str_repeat(' ', 512 * 1024)] as $invalid) {
    expectUpdate($invalid, '1.1.0', null);
}
expectUpdate([['published_at' => '2026-02-30T00:00:00Z'] + $only], '1.1.0', null);
foreach (['tag_name', 'draft', 'prerelease', 'published_at', 'assets'] as $key) {
    $bad = $only;
    unset($bad[$key]);
    expectUpdate([$bad], '1.1.0', null);
}
foreach (['name' => 'GYDT-Sample-Results-Importer-v1.1.2.zip', 'size' => '13000', 'digest' => 'sha256:invalid',
          'browser_download_url' => $only['assets'][0]['browser_download_url'] . '?other', 'state' => 'new'] as $key => $value) {
    $bad = $only;
    $bad['assets'][0][$key] = $value;
    expectUpdate([$bad], '1.1.0', null);
    unset($bad['assets'][0][$key]);
    expectUpdate([$bad], '1.1.0', null);
}
foreach ([[$only['assets'][0]], [$only['assets'][0], $only['assets'][0]],
          [...$only['assets'], $only['assets'][0]], array_slice($newer['assets'], 0, 3),
          [$newer['assets'][0], $newer['assets'][1], $newer['assets'][2], $newer['assets'][2]]] as $assets) {
    $bad = count($assets) > 2 ? $newer : $only;
    $bad['assets'] = $assets;
    expectUpdate([$bad], '1.1.0', null);
}
expectUpdate([releaseData('1.1.1', '1.1.2')], '1.1.0', null);

$carry = releaseData('1.0.8', '1.0.7');
expectUpdate([$carry], '1.0.6', '1.0.7', '1.0.8');
expectUpdate([$carry], '1.0.7', null);
expectUpdate([$carry], '1.0.9-dev', null);
$badHash = 'sha256:' . str_repeat('0', 64);
expectUpdate([releaseData('1.0.8', '1.0.7', $badHash)], '1.0.6', null);

$next = releaseData('1.0.10', '1.0.9');
$source = releaseData('1.0.9', '1.0.9');
$altered = releaseData('1.0.9', '1.0.9', $badHash);
$resized = $source;
++$resized['assets'][0]['size'];
$unpublished = $source;
$unpublished['draft'] = true;
$originalUrl = API . '/tags/v1.0.9';
foreach ([null, $altered, $resized, $unpublished, $next] as $invalid) {
    expectUpdate([$next], '1.0.7', null, null, [$originalUrl => $invalid]);
}
expectUpdate([$next], '1.0.7', '1.0.9', '1.0.10', [$originalUrl => $source]);
expectUpdate([$next, $source], '1.0.7', '1.0.9');
expectUpdate([$source, $next], '1.0.7', '1.0.9');
expectUpdate([$next, $altered], '1.0.7', null);
expectUpdate([$resized, $next], '1.0.7', null);
expectUpdate([$source, $altered], '1.0.7', null);
expectUpdate([$next, $unpublished], '1.0.7', null);
$next['assets'] = array_slice($next['assets'], 0, 2);
expectUpdate([$next], '1.0.7', null);

$packageUrl = $only['assets'][0]['browser_download_url'];
$size = $only['assets'][0]['size'];
expectUpdate([$only], '1.1.0', '1.1.1');
$temporary = null;
$result = Updater::verifyDownload(false, $packageUrl . '?other', new Plugin_Upgrader(), ['plugin' => PLUGIN]);
if (!($result instanceof WP_Error) || $temporary !== null) {
    throw new RuntimeException('Unexpected download for a different package URL.');
}
foreach ([$size, $size - 1, $size + 1] as $length) {
    $bytes = str_repeat('x', $length);
    $temporary = null;
    expectUpdate([$only], '1.1.0', '1.1.1');
    $result = Updater::verifyDownload(false, $packageUrl, new Plugin_Upgrader(), ['plugin' => PLUGIN]);
    if (!($result instanceof WP_Error) || $result->code !== 'gydt_unverified_update'
        || !is_string($temporary) || file_exists($temporary)) {
        throw new RuntimeException('An altered download was accepted or left behind.');
    }
}
echo "Updater verified stable plugin selection, cache, carries, invalid metadata and tampered downloads offline.\n";
