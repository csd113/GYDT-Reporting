<?php
// Exercise the production update filter with static release metadata, offline.
use GYDT\SampleResults\Updater;

require $argv[1] . '/updater.php';
const MINUTE_IN_SECONDS = 60;
const HOUR_IN_SECONDS = 3600;
const REPO = 'https://github.com/csd113/GYDT-Reporting';
const PLUGIN = 'gydt-sample-results-importer/gydt-sample-results-importer.php';
const CARRIED = 'sha256:929b0b3822814438b91a77fc501d55dff093a6e6a660b7326d7c12780828d61d';
function get_site_transient($key) { return $GLOBALS['cache']; }
function set_site_transient($key, $value, $ttl) { $GLOBALS['cache'] = $value; }
function is_wp_error($response) { return $response === null; }
function wp_remote_retrieve_response_code($response) { return 200; }
function wp_remote_retrieve_body($response) { return json_encode($response); }
function wp_safe_remote_get($url, $options) {
    return $GLOBALS['metadata'][str_replace('https://api.github.com/repos/csd113/GYDT-Reporting/releases/', '', $url)] ?? null;
}
function releaseData($tag, $version, $hash = CARRIED) {
    $name = 'GYDT-Sample-Results-Importer-v' . $version . '.zip';
    return ['tag_name'=>"v$tag", 'draft'=>false, 'prerelease'=>false, 'published_at'=>'2026-01-01',
        'assets'=>[['name'=>$name, 'state'=>'uploaded', 'digest'=>$hash, 'size'=>12000,
            'browser_download_url'=>REPO . "/releases/download/v$tag/$name"]]];
}
function expectUpdate($latest, $installed, $expected, $other = []) {
    $GLOBALS['cache'] = false;
    $GLOBALS['metadata'] = ['latest'=>$latest] + $other;
    for ($i=0; $i<2; ++$i) {
        $result = Updater::available(false, ['Version'=>$installed, 'UpdateURI'=>REPO], PLUGIN);
        if ($expected === null ? $result !== false : (($result['version'] ?? null) !== $expected
            || $result['package'] !== $latest['assets'][0]['browser_download_url'])) {
            throw new RuntimeException('Unexpected update for installed version ' . $installed);
        }
        $GLOBALS['metadata'] = []; // Same result from cache.
    }
}
$carry = releaseData('1.0.8', '1.0.7');
expectUpdate($carry, '1.0.6', '1.0.7');
expectUpdate($carry, '1.0.7', null);
expectUpdate($carry, '1.0.9-dev', null);
$bad = $carry;
$bad['assets'][] = $carry['assets'][0];
expectUpdate($bad, '1.0.6', null);
$bad = $carry;
$bad['assets'][0]['browser_download_url'] .= '?other';
expectUpdate($bad, '1.0.6', null);
$badHash = 'sha256:' . str_repeat('0', 64);
expectUpdate(releaseData('1.0.8','1.0.7',$badHash), '1.0.6', null);
expectUpdate(releaseData('1.0.9','1.0.9'), '1.0.9-dev', '1.0.9');
$next = releaseData('1.0.10','1.0.9');
expectUpdate($next, '1.0.7', null);
expectUpdate($next, '1.0.7', null, ['tags/v1.0.9'=>releaseData('1.0.9','1.0.9',$badHash)]);
expectUpdate($next, '1.0.7', '1.0.9', ['tags/v1.0.9'=>releaseData('1.0.9','1.0.9')]);
$next['prerelease'] = true;
expectUpdate($next, '1.0.7', null);
echo "Updater verified carried, stable, ambiguous, altered and unavailable release metadata offline.\n";
