<?php

namespace GYDT\SampleResults;

final class Updater
{
    private const SLUG = 'gydt-sample-results-importer';
    private const PLUGIN = self::SLUG . '/' . self::SLUG . '.php';
    private const URI = 'https://github.com/csd113/GYDT-Reporting';
    private const URI_API = 'https://api.github.com/repos/csd113/GYDT-Reporting/releases';
    private const RELEASE_LIMIT = 20;
    private const CACHE = 'gydt_importer_stable_release_v3';
    // Must match the existing carried release in scripts/release_preflight.py.
    private const CARRIED_108 = 'sha256:929b0b3822814438b91a77fc501d55dff093a6e6a660b7326d7c12780828d61d';
    private const USER_AGENT = 'GYDT-Sample-Results-Importer';
    private const MAX_METADATA = 512 * 1024;
    private const MAX_PACKAGE = 8 * 1024 * 1024;
    private const VERSION = '(?:0|[1-9][0-9]{0,5})\.(?:0|[1-9][0-9]{0,5})\.(?:0|[1-9][0-9]{0,5})';

    public static function register(): void
    {
        add_filter('update_plugins_github.com', [self::class, 'available'], 10, 3);
        add_filter('upgrader_pre_download', [self::class, 'verifyDownload'], PHP_INT_MAX, 4);
    }

    public static function available(mixed $update, array $headers, string $file): mixed
    {
        if ($file !== self::PLUGIN || ($headers['UpdateURI'] ?? '') !== self::URI) {
            return $update;
        }
        $release = self::newerThan($headers['Version'] ?? '');
        if ($release === null) {
            return false;
        }
        return [
            'id' => self::URI,
            'slug' => self::SLUG,
            'version' => $release['version'],
            'url' => self::URI . '/releases/tag/v' . $release['tag'],
            'package' => self::url($release['tag'], $release['version']),
            'requires_php' => '8.1',
        ];
    }

    private static function version(mixed $version): bool
    {
        return is_string($version) && preg_match('/\A' . self::VERSION . '\z/D', $version) === 1;
    }

    private static function filename(string $version): string
    {
        return 'GYDT-Sample-Results-Importer-v' . $version . '.zip';
    }

    private static function url(string $tag, string $version): string
    {
        return self::URI . '/releases/download/v' . $tag . '/' . self::filename($version);
    }

    private static function newerThan(mixed $installed): ?array
    {
        if (!is_string($installed) || !preg_match('/\A' . self::VERSION . '(?:-dev)?\z/D', $installed)) {
            return null;
        }
        $release = self::release();
        return $release !== null && version_compare($release['version'], $installed, '>') ? $release : null;
    }

    private static function release(): ?array
    {
        $cached = get_site_transient(self::CACHE);
        if (is_array($cached)) {
            return self::validAsset($cached) ? $cached : null;
        }
        if ($cached !== false) {
            return null;
        }
        $release = self::discover();
        set_site_transient(self::CACHE, $release ?? [], $release === null ? 15 * MINUTE_IN_SECONDS : 6 * HOUR_IN_SECONDS);
        return $release;
    }

    private static function discover(): ?array
    {
        $releases = self::metadata(self::URI_API . '?per_page=' . self::RELEASE_LIMIT);
        if (!is_array($releases) || count($releases) > self::RELEASE_LIMIT) {
            return null;
        }
        // GitHub Latest and the highest desktop tag can both miss a newer plugin.
        $byTag = [];
        $best = null;
        foreach ($releases as $data) {
            $tag = $data->tag_name ?? null;
            if (!is_string($tag)) {
                continue;
            }
            if (array_key_exists($tag, $byTag)) {
                return null;
            }
            $candidate = self::parse($data);
            $byTag[$tag] = $candidate;
            if ($candidate === null) {
                continue;
            }
            $comparison = $best === null ? 1 : version_compare($candidate['version'], $best['version']);
            if ($comparison > 0 || ($comparison === 0 && version_compare($candidate['tag'], $best['tag'], '>'))) {
                $best = $candidate;
            }
        }
        if (!$best) {
            return null;
        }
        // All copies of the selected version must agree. Prefer its own stable tag.
        foreach ($byTag as $other) {
            if (($other['version'] ?? null) === $best['version'] && !self::samePackage($other, $best)) {
                return null;
            }
        }
        $originalTag = 'v' . $best['version'];
        if (array_key_exists($originalTag, $byTag)) {
            $original = $byTag[$originalTag];
            return ($original['version'] ?? null) === $best['version'] ? $original : null;
        }
        if ($best['tag'] === '1.0.8') {
            return $best; // The original digest is pinned in validAsset().
        }
        // If the original is outside the listing, look up only the selected carry.
        $original = self::parse(self::metadata(self::URI_API . '/tags/' . $originalTag));
        return $original && $original['tag'] === $best['version'] && $original['version'] === $best['version']
            && self::samePackage($original, $best) ? $best : null;
    }

    private static function samePackage(array $a, array $b): bool
    {
        return $a['size'] === $b['size'] && hash_equals($a['digest'], $b['digest']);
    }

    private static function metadata(string $url): mixed
    {
        $response = wp_safe_remote_get($url, [
            'timeout' => 5,
            'redirection' => 0,
            'user-agent' => self::USER_AGENT,
            'limit_response_size' => self::MAX_METADATA + 1,
            'headers' => ['Accept' => 'application/vnd.github+json'],
        ]);
        if (is_wp_error($response) || wp_remote_retrieve_response_code($response) !== 200) {
            return null;
        }
        $body = wp_remote_retrieve_body($response);
        return is_string($body) && strlen($body) <= self::MAX_METADATA ? json_decode($body, false, 12) : null;
    }

    private static function parse(mixed $data): ?array
    {
        $tag = $data->tag_name ?? null;
        $assets = $data->assets ?? null;
        $published = $data->published_at ?? null;
        if (($data->draft ?? null) !== false || ($data->prerelease ?? null) !== false
            || !is_string($published)
            || !preg_match('/\A(\d{4})-(\d\d)-(\d\d)T(?:[01]\d|2[0-3]):[0-5]\d:[0-5]\dZ\z/D', $published, $date)
            || !checkdate((int) $date[2], (int) $date[3], (int) $date[1])
            || !is_string($tag) || !str_starts_with($tag, 'v') || !self::version($release = substr($tag, 1))
            || !is_array($assets) || !in_array(count($assets), [2, 4], true)) {
            return null;
        }
        $expected = ['SHA256SUMS.txt' => true];
        $full = count($assets) === 4;
        if ($full) {
            $expected["GYDT-Sample-Reporting-$tag-macos-arm64.zip"] = true;
            $expected["GYDT-Sample-Reporting-$tag-windows-x64.zip"] = true;
        }
        $found = null;
        foreach ($assets as $asset) {
            $name = $asset->name ?? null;
            if (!is_string($name) || ($asset->state ?? null) !== 'uploaded') {
                return null;
            }
            if (isset($expected[$name])) {
                unset($expected[$name]);
                continue;
            }
            if ($found !== null || !str_starts_with($name, 'GYDT-Sample-Results-Importer-v') || !str_ends_with($name, '.zip')) {
                return null;
            }
            $version = substr($name, strlen('GYDT-Sample-Results-Importer-v'), -4);
            $item = [
                'tag' => $release,
                'version' => $version,
                'size' => $asset->size ?? null,
                'digest' => $asset->digest ?? null,
            ];
            if ((!$full && $version !== $release) || !self::validAsset($item)
                || ($asset->browser_download_url ?? null) !== self::url($release, $version)) {
                return null;
            }
            $found = $item;
        }
        return $expected ? null : $found;
    }

    private static function validAsset(array $asset): bool
    {
        return self::version($asset['tag'] ?? null) && self::version($asset['version'] ?? null)
            && version_compare($asset['version'], $asset['tag'], '<=')
            && ($asset['tag'] !== '1.0.8' || ($asset['version'] === '1.0.7' && ($asset['digest'] ?? null) === self::CARRIED_108))
            && is_int($asset['size'] ?? null)
            && $asset['size'] >= 22 && $asset['size'] <= self::MAX_PACKAGE
            && is_string($asset['digest'] ?? null)
            && preg_match('/\Asha256:[a-f0-9]{64}\z/D', $asset['digest']) === 1;
    }

    private static function ourUpgrade(array $extra): bool
    {
        return ($extra['plugin'] ?? null) === self::PLUGIN
            && ($extra['type'] ?? 'plugin') === 'plugin' && ($extra['action'] ?? 'update') === 'update';
    }

    public static function verifyDownload(mixed $reply, string $package, \WP_Upgrader $upgrader, array $extra): mixed
    {
        if (!self::ourUpgrade($extra)) {
            return $reply;
        }
        if (is_wp_error($reply)) {
            return $reply;
        }
        $installed = get_file_data(__DIR__ . '/' . self::SLUG . '.php', ['Version' => 'Version']);
        $release = self::newerThan($installed['Version'] ?? '');
        if ($reply !== false || !$upgrader instanceof \Plugin_Upgrader || $release === null
            || $package !== self::url($release['tag'], $release['version'])) {
            return self::unverified();
        }

        $temporary = wp_tempnam(self::filename($release['version']));
        if (!$temporary) {
            return self::unverified();
        }
        $verified = false;
        try {
            $response = self::fetchPackage($package, $temporary, $release['size']);
            clearstatcache(true, $temporary);
            $verified = $response && filesize($temporary) === $release['size']
                && hash_equals($release['digest'], 'sha256:' . hash_file('sha256', $temporary))
                && self::matchesPackage($temporary, $release['version']);
            return $verified ? $temporary : self::unverified(); // Core owns a verified download.
        } finally {
            if (!$verified) {
                wp_delete_file($temporary);
            }
        }
    }

    private static function fetchPackage(string $url, string $file, int $size): bool
    {
        for ($hop = 0; $hop < 3; ++$hop) {
            $response = wp_safe_remote_get($url, [
                'timeout' => 12,
                'redirection' => 0,
                'user-agent' => self::USER_AGENT,
                'decompress' => false,
                'stream' => true,
                'filename' => $file,
                'limit_response_size' => $size + 1,
            ]);
            if (is_wp_error($response)) {
                return false;
            }
            $code = wp_remote_retrieve_response_code($response);
            if ($code === 200) {
                return true;
            }
            if (!in_array($code, [301, 302, 303, 307, 308], true)) {
                return false;
            }
            $location = wp_remote_retrieve_header($response, 'location');
            $parts = is_string($location) ? wp_parse_url($location) : false;
            if (!is_array($parts) || ($parts['scheme'] ?? null) !== 'https'
                || !in_array($parts['host'] ?? null, ['release-assets.githubusercontent.com', 'objects.githubusercontent.com'], true)
                || isset($parts['port']) || isset($parts['user']) || isset($parts['pass']) || isset($parts['fragment'])) {
                return false;
            }
            $url = $location;
        }
        return false;
    }

    private static function matchesPackage(string $file, string $version): bool
    {
        // Inspect only the verified plugin header in memory before the upgrader can
        // deactivate the current plugin. WordPress still handles unpacking/installing.
        require_once ABSPATH . 'wp-admin/includes/class-pclzip.php';
        $archive = new \PclZip($file);
        $items = $archive->listContent();
        if (!is_array($items)) {
            return false;
        }
        $main = 0;
        $seen = [];
        foreach ($items as $item) {
            $name = $item['filename'];
            if (!str_starts_with($name, self::SLUG . '/') || isset($seen[$name])
                || !preg_match('/\A[a-z0-9-]+\/[a-z0-9-]+\.(?:php|js|css|xml)\z/D', $name) || $item['folder']) {
                return false;
            }
            $seen[$name] = true;
            if ($name === self::PLUGIN) {
                if ($item['folder'] || $item['size'] < 1 || $item['size'] > 128 * 1024) {
                    return false;
                }
                ++$main;
            }
        }
        if ($main !== 1) {
            return false;
        }
        $item = $archive->extract(PCLZIP_OPT_BY_NAME, self::PLUGIN, PCLZIP_OPT_EXTRACT_AS_STRING);
        $header = $item[0]['content'] ?? null;
        if (!is_string($header)) {
            return false;
        }
        $header = substr($header, 0, 8192);
        $fields = ['Plugin Name' => 'GYDT Sample Results Importer', 'Version' => $version, 'Update URI' => self::URI];
        foreach ($fields as $field => $value) {
            if (preg_match_all('/^\s*\* ' . $field . ': ([^\r\n]+)\r?$/m', $header, $matches) !== 1
                || $matches[1][0] !== $value) {
                return false;
            }
        }
        return true;
    }

    private static function unverified(): \WP_Error
    {
        return new \WP_Error('gydt_unverified_update', 'The GYDT importer update could not be verified. Nothing was installed.');
    }
}
